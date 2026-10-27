"""The FLC player pflc.c (tests/flc.rs): gen_flc.py FALL.EXE GAME_DIR
[seed] [count].

The game's 16 movies (ARENA2\\*.FLC) and a set of made-up ones (built
here, put in the DOS model as written files: the real ones hold only
palette 4, byte-run 0Fh, word-delta 7 and thumbnail 12h chunks; the
made-up ones every kind 5247B knows - 4, 0Bh, 7, 0Ch, 0Dh, 0Fh, 10h -
and others it skips, in small sizes, a position chunk F100h or not) are
opened once (9DC59, binary); their handles and the made-up files' bytes
are printed first for the test.

Each case: a record at REC (flags 10h / 80h, the passes, buffers given or
left to the open), the screen filled; 5209D opens a movie (6CD6E answers
the case's handle, rewound to 0 first), then 523C1 steps up to its frames
+ 1 (the ring frame), each step's result and digests (the screen, the
frame buffer, the palette's 802h, the record) noted, then 522B7. The
VGA's palette read 12D887, the palette sent CD33A, the close 9DEA7 are
recorded; the copies, fills, allocations, reads (the DOS model) and the
picture copy 144F68 run for real.

Then (a stream of its own) the decoders on their own (527D6 both ways,
528FB, 529FA, 52B50) on random chunks with random sizes, the frame
buffer sometimes near the top of memory.

Then 51DCF whole (a stream of its own): a movie played with its text
(4A6B5 / 4A748 answer by writing lines into 190FE4), the mouse read
12B136 advancing the BIOS ticks and pressing the button by a script,
escape / space, the copies to the VGA (A1023 to A0000h) recorded, the
lines drawn in the game's fonts (7CA85).

Then the questionnaire's film 51B3E (a stream of its own): a movie on a
record cleared with the flags 10h (or random flags and passes), the
mouse script as above, a key down at [142307] or not; XnGine's wait for
the keys to be let go CE92C recorded.

Line: flc n seed kind ... | pokes | calls | result | digests.
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 300
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')
TOP = emu.MEM_TOP

SCREEN, FONTBASE, REC, CHUNK, PAL, FRAME, NAME, DATA = (
    0x1E00000, 0x1E10000, 0x1E30000, 0x1E40000, 0x1E60000, 0x1E70000, 0x1E81000, 0x1E90000)
TEXTS = 0x1EA0000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
# the C runtime keeps 20 handles (5 on are the game's): four movies, eleven
# made-up ones
REAL = sorted(n for n in os.listdir(ARENA2) if n.upper().endswith('.FLC'))[::4][:4]


def chunk(kind, body):
    return struct.pack('<IH', len(body) + 6, kind) + body


def made_up(r, i):
    """A small movie: header, maybe a position chunk, frames of chunks."""
    w = r.choice([r.randrange(1, 40), 16, 32, r.randrange(1, 9)])
    h = r.choice([r.randrange(1, 30), 8, 20, r.randrange(1, 5)])
    frames = r.randrange(1, 6)
    body = b''
    if r.random() < 0.6:
        sub = struct.pack('<hhh', r.choice([3, 3, 3, 2]), r.randrange(-50, 400), r.randrange(-50, 250))
        body += struct.pack('<IH', 6 + len(sub) + 2, 0xF100) + sub + b'\0\0'
    first = 0x80 + len(body)
    offs = []
    for f in range(frames + 1):
        offs.append(0x80 + len(body))
        subs = []
        for _ in range(r.randrange(0, 5)):
            k = r.choice([4, 0xB, 7, 0xC, 0xD, 0xF, 0x10, 0x12, 1, 0x20])
            if k in (4, 0xB):
                n = r.randrange(0, 4)
                b = struct.pack('<H', r.choice([n, n, 0xffff if r.random() < .1 else n]))
                for _ in range(n):
                    c = r.choice([0, 1, 2, r.randrange(256)])
                    b += bytes([r.randrange(8), c]) + bytes(r.getrandbits(8) for _ in range(3 * (c or 256)))
            elif k == 0xF:
                b = b''
                for y in range(h):
                    b += b'\1'
                    x = 0
                    while x < w:
                        if r.random() < .5:
                            n = r.randrange(1, min(127, w - x) + 1) if r.random() < .9 else r.randrange(1, 128)
                            b += bytes([n, r.getrandbits(8)])
                            x += n
                        else:
                            n = r.randrange(1, min(128, w - x) + 1) if r.random() < .9 else r.randrange(1, 129)
                            b += bytes([256 - n]) + bytes(r.getrandbits(8) for _ in range(n))
                            x += n
            elif k == 0xC:
                y0, n = r.randrange(h), r.randrange(0, h + 1)
                b = struct.pack('<hh', y0, n)
                for _ in range(n):
                    pk = r.choice([0, 1, 2, 3])
                    b += bytes([pk, r.randrange(max(1, w))])
                    if pk == 0:
                        b = b[:-1]
                    for _ in range(pk):
                        c = r.randrange(1, 6)
                        if r.random() < .5:
                            b += bytes([256 - c, r.getrandbits(8)])
                        else:
                            b += bytes([c]) + bytes(r.getrandbits(8) for _ in range(c))
            elif k == 7:
                n = r.randrange(0, h + 1)
                b = struct.pack('<H', n)
                for _ in range(n):
                    op = r.random()
                    if op < .15:
                        b += struct.pack('<H', 0x10000 - r.randrange(1, 4))
                    if op < .25:
                        b += struct.pack('<H', 0x8000 | r.getrandbits(8))
                    if op < .35:
                        b += struct.pack('<H', 0)
                        continue
                    pk = r.randrange(1, 4)
                    b += struct.pack('<H', pk) + bytes([r.randrange(max(1, w // 2))])
                    for j in range(pk):
                        c = r.randrange(1, 4)
                        if r.random() < .5:
                            b += bytes([256 - c]) + bytes(r.getrandbits(8) for _ in range(2))
                        else:
                            b += bytes([c]) + bytes(r.getrandbits(8) for _ in range(2 * c))
                        if j < pk - 1:
                            b += bytes([r.randrange(3)])
            elif k == 0x10:
                b = bytes(r.getrandbits(8) for _ in range(w * h))
            elif k == 0xD:
                # 5247B reads nothing of a black chunk: a body would put
                # the reads out of step
                b = b''
            else:
                b = bytes(r.getrandbits(8) for _ in range(r.randrange(0, 20)))
            subs.append(chunk(k, b))
        if r.random() < .15:
            body += chunk(0x1234, bytes(r.randrange(4)))   # a chunk the search skips
            offs[-1] = 0x80 + len(body)
        fr = struct.pack('<H', len(subs)) + bytes(8) + b''.join(subs)
        body += struct.pack('<IH', len(fr) + 6, 0xF1FA) + fr
    hdr = bytearray(0x80)
    struct.pack_into('<IHHHHHHI', hdr, 0, 0x80 + len(body), 0xAF12, frames, w, h, 8, 3,
                     r.choice([0, 55, 70, 214, r.getrandbits(32)]))
    struct.pack_into('<II', hdr, 0x50, first, offs[1] if len(offs) > 1 else first)
    return bytes(hdr) + body


rm = random.Random(seed0 * 31 + 5)
MADE = [made_up(rm, i) for i in range(9)]


def aimed_made(kind):
    """'big': a frame with a skipped chunk past 64K (5247B skips by the whole
    size); 'three': no position chunk and a first frame of three chunks
    (5209D's re-read finds the count 3 where a position chunk's kind is)."""
    w, h = 16, 8
    subs = [chunk(0xD, b''), chunk(0x10, bytes(range(w * h)))]
    if kind == 'big':
        subs.insert(1, chunk(0x30, bytes(0x10010)))
    else:
        subs.append(chunk(0xD, b''))
    # the reserved words: a 3 where a position chunk's kind would be read,
    # and an x (5247B skips them)
    fr = struct.pack('<H', len(subs)) + bytes([0, 0, 3, 0, 0, 0, 5, 0]) + b''.join(subs)
    frame = struct.pack('<IH', len(fr) + 6, 0xF1FA) + fr
    body = frame + frame
    hdr = bytearray(0x80)
    struct.pack_into('<IHHHHHHI', hdr, 0, 0x80 + len(body), 0xAF12, 1, w, h, 8, 3, 70)
    struct.pack_into('<II', hdr, 0x50, 0x80, 0x80 + len(frame))
    return bytes(hdr) + body


MADE += [aimed_made('big'), aimed_made('three')]
FILES = []
for name in REAL:
    e.write(NAME, b'ARENA2\\' + name.encode() + b'\0')
    FILES.append((name, e.call(0x9dc59, stack=[NAME, 0x200, 0]), open(os.path.join(ARENA2, name), 'rb').read()))
for i, data in enumerate(MADE):
    name = 'MADE%02d.FLC' % i
    d.files[d.key(name)] = bytearray(data)
    e.write(NAME, name.encode() + b'\0')
    FILES.append((name, e.call(0x9dc59, stack=[NAME, 0x200, 0]), data))
print('handles %s' % ' '.join('%x' % f[1] for f in FILES), flush=True)
for i, data in enumerate(MADE):
    print('made %d %s' % (i, data.hex()), flush=True)

calls = []
CUR = {'h': 0, 'script': [], 'text': b''}
e.record(0x6cd6e, 'o', calls, regs=('eax',), ret=lambda: CUR['h'])
e.record(0x9dea7, 'c', calls, regs=('eax',))
e.record(0x12d887, 'd', calls, regs=('eax',))
e.record(0xcd33a, 'p', calls, regs=('eax', 'edx', 'ebx'))
e.fatal_box('F', calls)
e.record(0xce92c, 'k', calls, regs=())


def a1023(m):
    if m.reg('eax') != 0xA0000:
        return emu.PASS
    m.flush_logs()
    calls.append('v %x' % m.stack_arg(0))
    m.pop_args = 8


e.stub(0xa1023, a1023)


def mouse(m):
    # the case's script of button states; past it the button goes up and
    # down and escape is held (a movie loops until it is clicked away)
    s = CUR['script']
    if s:
        v = s.pop(0)
    else:
        v = 1 - (m.u8(0x12ac00) & 1)
        m.w8(0x14231d, 1)
    m.w8(0x12ac00, v & 0xff)
    m.w32(0x46c, m.u32(0x46c) + 1)
    m.flush_logs()
    calls.append('m')


e.stub(0x12b136, mouse)


def text_record(m):
    m.flush_logs()
    calls.append('t %x' % m.reg('eax'))
    m.write(0x190fe4, CUR['text'])


def quest_message(m):
    m.flush_logs()
    calls.append('q %x %x' % (m.reg('eax'), m.reg('edx')))
    m.write(0x190fe4, CUR['text'])


e.stub(0x4a6b5, text_record)
e.stub(0x4a748, quest_message)


def setup_screen(seed):
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.w32(0x143550, SCREEN)


def run(fn):
    try:
        v = fn()
        return 'ok', v
    except emu.Fault:
        return 'fault', None
    except emu.Hang:
        return 'hang', None
    except emu.GameExit:
        return 'exit', None


def rec_digest():
    w = e.u16(REC + 0x12)
    h = e.u16(REC + 0x14)
    ws = (w - 0x10000 if w & 0x8000 else w) * (h - 0x10000 if h & 0x8000 else h)
    fbuf = e.u32(REC + 0x1e)
    pal = e.u32(REC + 0x1a)
    fd = fnv(e.read(fbuf, ws)) if 0 < ws <= 0x20000 and 0x1000 <= fbuf and fbuf + ws <= TOP else 0
    pd = fnv(e.read(pal, 0x802)) if 0x1000 <= pal and pal + 0x802 <= TOP else 0
    return '%08x %08x %08x %08x' % (fnv(e.read(SCREEN, 64000)), fd, pd, fnv(e.read(REC, 0x2c)))


def tail_digests():
    return '%08x %08x' % (fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x1000000, d.arena - 0x1000000)))


def fresh():
    # one site for every kind of case (the test's fresh_case is one too)
    leakcheck.fresh(e, d)


def frames_case(n, r):
    fresh()
    seed = r.getrandbits(32)
    fi = r.randrange(len(FILES)) if r.random() < .5 else r.randrange(len(REAL), len(FILES))
    name, h, data = FILES[fi]
    e.call(0xa006e, eax=h, edx=0, ebx=0)
    setup_screen(seed)
    e.write(CHUNK, bytes(fill(seed ^ 2, 0x10000)))
    e.write(PAL, bytes(fill(seed ^ 3, 0x1000)))
    e.write(FRAME, bytes(fill(seed ^ 4, 0x10000)))
    e.write(REC, bytes(fill(seed ^ 5, 0x2c)))
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    w, hh = struct.unpack_from('<HH', data, 8)
    poke(2, REC, r.choice([0, 0, 0x10, 0x80, 0x90, r.getrandbits(16) & 0xffb8]))
    given = r.random() < .5
    for off, buf in ((0x16, CHUNK), (0x1a, PAL), (0x1e, FRAME)):
        poke(4, REC + off, buf if given and w * hh <= 0x10000 and r.random() < .9 else 0)
    poke(1, REC + 0x2b, r.choice([0, 1, 2, 0xff]))
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    frames = struct.unpack_from('<H', data, 6)[0]
    steps = r.choice([1, 2, frames, frames + 1, r.randrange(1, frames + 2)])
    CUR['h'] = h
    calls.clear()
    e.write(NAME, name.encode() + b'\0')
    res, v = run(lambda: e.call(0x5209d, eax=NAME, edx=REC))
    outs = ['%s %s' % (res, '%x' % v if v is not None else '-')]
    digs = [rec_digest()]
    if res == 'ok' and v:
        for _ in range(steps):
            res, v = run(lambda: e.call(0x523c1, eax=REC, budget=200_000_000))
            outs.append('%s %s' % (res, '%x' % (v & 0xffffffff) if v is not None else '-'))
            digs.append(rec_digest())
            if res != 'ok':
                break
        if res == 'ok':
            res, v = run(lambda: e.call(0x522b7, eax=REC))
            outs.append(res)
    e.flush_logs()
    print('flc %d %x frames %d %d | %s | %s | %s | %s ; %s' % (
        n, seed, fi, steps, ' '.join('%x:%x:%x' % p for p in pokes), ' ; '.join(calls) or '-',
        ' , '.join(outs), ' , '.join(digs), tail_digests()), flush=True)


def decoder_case(n, r):
    fresh()
    seed = r.getrandbits(32)
    kind = r.choice(['c0', 'c1', 'f', 'c', '7', 'x'])
    w = r.choice([r.randrange(1, 64), 320, r.randrange(-3, 3), 0x8001 if r.random() < .05 else 8,
                  0x7ff0 if kind == 'f' else 16])
    h = r.choice([r.randrange(1, 40), 200, r.randrange(-3, 3), 4])
    fbuf = r.choice([FRAME, FRAME, TOP - r.choice([1, 100, 2000, r.randrange(1, 0x4000)])])
    # what a runaway decoder reads or writes past the buffers is clear
    e.write(PAL, bytes(TOP - 0x4000 - PAL))
    e.write(REC, bytes(fill(seed ^ 5, 0x2c)))
    e.w16(REC + 0x12, w & 0xffff)
    e.w16(REC + 0x14, h & 0xffff)
    e.w32(REC + 0x1e, fbuf)
    e.write(FRAME, bytes(fill(seed ^ 4, 0x10000)))
    e.write(TOP - 0x4000, bytes(fill(seed ^ 6, 0x4000)))
    e.write(PAL, bytes(fill(seed ^ 3, 0x1000)))
    raw = bytearray(fill(seed ^ 7, 0x4000))
    sel = fill(seed ^ 8, 0x4000)
    # small counts most of the time (else a chunk's random words run far):
    # the words written over the fill printed, the masks drawn from `sel`
    ovr = []
    if kind in ('c0', 'c1'):
        ovr.append((0, r.choice([0, 1, 2, 3, r.getrandbits(16)])))
    elif kind == 'c':
        ovr += [(0, r.randrange(-2, 10) & 0xffff), (2, r.choice([0, 1, 2, 5, r.getrandbits(16)]))]
        for i in range(4, len(raw), 3):
            if sel[i] < 179:
                raw[i] &= 0x87
    elif kind == '7':
        ovr.append((0, r.choice([0, 1, 2, 5, r.getrandbits(16)])))
        for i in range(2, 64, 2):
            if r.random() < .5:
                ovr.append((i, r.choice([0, 1, 2, 0x8000 | r.getrandbits(8), 0x10000 - r.randrange(1, 4),
                                         r.getrandbits(16)])))
    elif kind == 'f':
        for i in range(len(raw)):
            if sel[i] < 153:
                raw[i] &= 0x87
    for o, v in ovr:
        struct.pack_into('<H', raw, o, v)
    data = r.choice([DATA, DATA, TOP - r.choice([2, 50, 0x800])])
    e.write(DATA, bytes(raw))
    if data != DATA:
        e.write(data, bytes(raw[:TOP - data]))
    calls.clear()
    pal = PAL + r.choice([0, 0x10, 0x800])
    if kind == 'x':
        # 522B7 on a record whose buffers are none or already freed
        # (the pokes printed where a chunk's words go)
        ovr = [(2, REC, r.getrandbits(16)), (2, REC + 2, r.choice([0xc, 0xffff, 7]))]
        ovr += [(4, REC + off, r.choice([0, 0x97979797])) for off in (0x16, 0x1a, 0x1e)]
        for sz, a, v in ovr:
            {2: e.w16, 4: e.w32}[sz](a, v)
        res, _ = run(lambda: e.call(0x522b7, eax=REC))
    elif kind in ('c0', 'c1'):
        res, _ = run(lambda: e.call(0x527d6, eax=pal, edx=data, ebx=int(kind == 'c1')))
    else:
        addr = {'f': 0x528fb, 'c': 0x529fa, '7': 0x52b50}[kind]
        res, _ = run(lambda: e.call(addr, eax=data, edx=REC, budget=50_000_000))
    e.flush_logs()
    print('flc %d %x dec %s %x %x %x %x %x | %s | %s | %s | %08x %08x %08x ; %s' % (
        n, seed, kind, w & 0xffff, h & 0xffff, fbuf, data, pal, ' '.join(':'.join('%x' % v for v in o) for o in ovr) or '-',
        ' ; '.join(calls) or '-', res,
        fnv(e.read(FRAME, 0x10000)), fnv(e.read(TOP - 0x4000, 0x4000)), fnv(e.read(PAL, 0x1000)),
        tail_digests()), flush=True)


def fonts():
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=4)


def play_case(n, r):
    fresh()
    seed = r.getrandbits(32)
    fi = r.randrange(len(REAL), len(FILES)) if r.random() < .75 else r.randrange(len(REAL))
    name, h, data = FILES[fi]
    e.call(0xa006e, eax=h, edx=0, ebx=0)
    setup_screen(seed)
    fonts()
    lines = [b'Line %d of the movie' % i for i in range(r.choice([0, 1, 3, 4, 5, 9]))]
    text = bytearray(b'\0'.join(lines) + b'\0\0')
    if r.random() < .3:
        for i in range(len(text) - 2):
            if text[i] and r.random() < .05:
                text[i] |= 0x80
    CUR['text'] = bytes(text)
    script = [r.choice([0, 0, 0, 1]) for _ in range(r.randrange(0, 300))]
    CUR['script'] = list(script)
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    poke(4, 0x199764, r.choice([0, 0, 0x1EB0000]))
    poke(1, 0x14231d, r.choice([0, 0, 0, 1]))
    poke(1, 0x142339, r.choice([0, 0, 0, 1]))
    poke(1, 0x12ac00, r.choice([0, 1]))
    poke(4, 0x46c, r.getrandbits(32))
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    CUR['h'] = h
    calls.clear()
    e.write(NAME, name.encode() + b'\0')
    textid = r.getrandbits(16)
    skip = r.choice([0, 1])
    res, v = run(lambda: e.call(0x51dcf, eax=NAME, edx=REC, ebx=textid, ecx=skip, budget=400_000_000))
    e.flush_logs()
    print('flc %d %x play %d %x %x %s %s | %s | %s | %s %s | %08x %08x ; %s' % (
        n, seed, fi, textid, skip, bytes(text).hex(), ''.join('%d' % b for b in script) or '-',
        ' '.join('%x:%x:%x' % p for p in pokes), ' ; '.join(calls) or '-',
        res, '%x' % v if v is not None else '-', fnv(e.read(SCREEN, 64000)), fnv(e.read(REC, 0x2c)),
        tail_digests()), flush=True)


def film_case(n, r):
    fresh()
    seed = r.getrandbits(32)
    fi = r.randrange(len(REAL), len(FILES)) if r.random() < .75 else r.randrange(len(REAL))
    name, h, data = FILES[fi]
    e.call(0xa006e, eax=h, edx=0, ebx=0)
    setup_screen(seed)
    script = [r.choice([0, 0, 0, 0, 0, 1, 2]) for _ in range(r.randrange(0, 200))]
    if r.random() < .5:
        # long enough for a pass or two to run out
        script = [0] * r.choice([400, 3000])
    CUR['script'] = list(script)
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    e.write(REC, bytes(0x2c))
    poke(2, REC, r.choice([0x10, 0x10, 0, 0x80, r.getrandbits(16) & 0xffb8]))
    poke(1, REC + 0x2b, r.choice([0, 0, 1, 2, 0xff]))
    poke(1, 0x142307, r.choice([0, 0, 0, 0, 0, 0x1c]))
    poke(1, 0x12ac00, r.choice([0, 0, 0, 1, 2]))
    poke(4, 0x46c, r.getrandbits(32))
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    CUR['h'] = h if r.random() < .95 else 0
    calls.clear()
    e.write(NAME, name.encode() + b'\0')
    res, v = run(lambda: e.call(0x51b3e, eax=NAME, edx=REC, budget=400_000_000))
    e.flush_logs()
    print('flc %d %x film %d %x %s | %s | %s | %s %s | %08x %08x ; %s' % (
        n, seed, fi, CUR['h'], ''.join('%d' % b for b in script) or '-',
        ' '.join('%x:%x:%x' % p for p in pokes), ' ; '.join(calls) or '-',
        res, '%x' % v if v is not None else '-', fnv(e.read(SCREEN, 64000)), fnv(e.read(REC, 0x2c)),
        tail_digests()), flush=True)


r = random.Random(seed0)
n = 0
for _ in range(count):
    frames_case(n, r)
    n += 1
rd = random.Random(seed0 * 7919 + 1)
for _ in range(count * 2):
    decoder_case(n, rd)
    n += 1
rp = random.Random(seed0 * 7919 + 2)
for _ in range(count // 4):
    play_case(n, rp)
    n += 1
rf = random.Random(seed0 * 7919 + 3)
for _ in range(count // 4):
    film_case(n, rf)
    n += 1
