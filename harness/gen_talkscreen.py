"""talk.c's conversation screen: its frame 14EA8 with the drawing 15176
(the face 16B5A, the log 16E61, the heading 16F74) and the scrolls 160D0 /
1612F, on a booted machine (src/talkscreen.rs, tests/talkscreen.rs):
gen_talkscreen.py FALL.EXE GAME_DIR [seed] [count].

TEXT.RSC is opened once (9DC59, binary) before the cases. Every case: the
game's fonts (one current), the screen random, the clip rectangle the
whole screen; the conversation's pictures on the heap (TALK01I0.IMG the
background, TALK02I0.IMG the tones, TALK03I0.IMG the pages, a face from
TFAC00I0.RCI, the kept screen random); the log laid out from random texts
(17055, then 16B91 per text, for real); the faction talked to (kind 4: its
own name; else the person's, 8B48B stubbed), a faction tree with some of
the news's factions, a world block of building records, a topic list; the
mode (0Ch mostly), the redraw flag, the page, category, tone, the list's
window and choice, the answers flag, the arrows' keys, escape, enter, the
mouse (often on a button or its edges), [196279], [1940D4] and the refusal.
Then 30 cases (their own stream) each clicking one of talk.c's own
buttons for sure.

Stubbed and logged: 8B48B (a name, NAME), 69938, 12B136 (the buttons let
go: [12AC00] cleared), the buttons' handlers talk.c doesn't keep (15F1E,
15F4E, 17348, 1625D) when called from the frame's button loop (directly -
15F4E - it runs for real; the rest of the handlers, talkscreen::button,
always run), the quest symbol 2CE9E. The spins on escape (15F5C, 14FCE) are code hooks that
let it go and log "spin addr". 50069 ends the game ('exit').

Line: talkscreen n seed font flag | writes | calls | result | digests: the
screen, DGROUP, the colours, the scan codes, the heap, the mouse, the
font's state, the scratch block, the case area. flag: U where the original
ran a text handler the port lacks.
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
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 700
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, FONTBASE, AREA, SCR, DIRBUF = 0x1E00000, 0x1E50000, 0x1E70000, 0x1E80000, 0x1EA0000
NAME, NAMEP, TEXT, QSTR = AREA, AREA + 0x40, AREA + 0x100, AREA + 0x800
OBJ, PB, WB, RECS, TOPICS, FACS, QOBJ = (AREA + 0x1000, AREA + 0x1400, AREA + 0x1800, AREA + 0x1900,
                                         AREA + 0x2000, AREA + 0x3000, AREA + 0x6000)
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
PICS = [open(os.path.join(ARENA2, n), 'rb').read() for n in ('TALK01I0.IMG', 'TALK02I0.IMG', 'TALK03I0.IMG')]
FACES = os.path.join(ARENA2, 'TFAC00I0.RCI')
NFACES = os.path.getsize(FACES) // 0x1000
KEYS = 0x142308
BUTTONS = [struct.unpack('<4hI', e.read(0x179b78 + 0xc * i, 0xc)) for i in range(0x13)]
# talkscreen::button's handlers run for real; the rest are logged
OWN = {0x15cf9, 0x15bca, 0x15e1e, 0x15e58, 0x15e88, 0x15eb8, 0x15ee8, 0x160d0, 0x1612f,
       0x16192, 0x161c1, 0x161fa, 0x16228}
HANDLERS = sorted({b[4] for b in BUTTONS} - OWN)
# the button loop's calls (the frame's own calls of 160D0, 1612F and 15F4E
# run them for real)
LOOP_RETS = (0x150bc, 0x15167)
NEWS_IDS = [e.u16(0x179d55 + 2 * k) for k in range(0x22)]

calls = []
for a in HANDLERS:
    e.record(a, '%x' % a, calls, regs=('eax',), unless=lambda ret: ret not in LOOP_RETS)
e.record(0x8b48b, '8b48b', calls, regs=('eax',), ret=lambda: NAMEP)
e.record(0x69938, '69938', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x2ce9e, 'Q', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: QSTR)
e.fatal_box('E', calls)


def mouse(m):
    calls.append('12b136')
    m.w8(0x12ac00, 0)


e.stub(0x12b136, mouse)


def spin(uc, a, size, _):
    if e.u8(KEYS + 1) != 0:
        e.flush_logs()   # (native logging stubs' lines first)
        calls.append('spin %x' % a)
        e.w8(KEYS + 1, 0)


for a in (0x15f5c, 0x14fce):
    e.uc.hook_add(emu.UC_HOOK_CODE, spin, begin=a, end=a)

# a text handler the port lacks ran (gen_textrsc's flag U)
HERE = os.path.dirname(os.path.abspath(__file__))
PORTED = set(open(os.path.join(HERE, '..', 'src', 'text_ported.txt')).read().split())
PORTED |= set(open(os.path.join(HERE, '..', 'src', 'text_talk_ported.txt')).read().split())
hit = [0]


def dispatch(uc, a, size, _):
    if '%x' % e.u32(e.reg('eax') + 5) not in PORTED:
        hit[0] = 1


e.uc.hook_add(emu.UC_HOOK_CODE, dispatch, begin=0x46625, end=0x46625)

# TEXT.RSC, opened once
e.write(NAME, b'ARENA2\\TEXT.RSC\0')
e.w32(0x195d78, e.call(0x9dc59, stack=[NAME, 0x200, 0]))


def near(lo, hi):
    """A coordinate on an edge of [lo, hi], one inside it, or within."""
    inner = r.randrange(min(lo, hi), max(lo, hi) + 1)
    return r.choice([lo, lo + 1, hi - 1, hi, inner, inner, inner]) & 0xffff


def printable(n, high=False):
    lo = 0x20 if not high else 0x20
    hi = 0x7f if not high else 0x100
    return bytes(r.choice([r.randrange(lo, hi), r.randrange(0x61, 0x7b), 0x20]) for _ in range(n))


def case(n, aim=False, button=None):
    del calls[:]
    leakcheck.fresh(e, d)
    hit[0] = 0
    seed = r.getrandbits(32)
    font = r.choice([4, 4, 3, r.randrange(5)])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(AREA, bytes(0x10000))
    # (random: the news entry chosen past the list reads what is there)
    e.write(SCR, bytes(fill(seed ^ 7, 0x20000)))
    e.write(DIRBUF, bytes(0x14000))
    e.write(KEYS, bytes(0x100))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=font)
    e.w32(0x143550, SCREEN)
    e.w32(0x195c44, DIRBUF)
    e.w32(0x147954, SCR)
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def text(at, b):
        e.write(at, b)
        writes.append('text:%x:%s' % (at, b.hex()))

    # the pictures, the face and the kept screen on the heap
    face = r.randrange(NFACES)
    writes.append('pics:%x:%x' % (face, seed))
    blocks = []
    for size in (64000, 4280, 2140, 0x1000, 64000):
        blocks.append(e.call(0xa00af, eax=size, edx=0x1703f0, ebx=0x30))
    for p, b in zip(PICS, blocks):
        e.write(b, p)
    with open(FACES, 'rb') as f:
        f.seek(face * 0x1000)
        e.write(blocks[3], f.read(0x1000))
    e.write(blocks[4], bytes(fill(seed ^ 5, 64000)))
    for at, b in zip((0x195be8, 0x1965e4, 0x1965f8, 0x1965ec, 0x19658c), blocks):
        e.w32(at, b)
    # the log: 17055, then each text laid out (16B91, 0BEh..12Eh)
    if r.random() < 0.85:
        e.call(0x17055)
        writes.append('log')
        for _ in range(r.choice([0, 1, 2, 3, 5, 8])):
            k = r.choice([5, 20, 40, 80, 150, r.randrange(1, 300)])
            b = printable(k, high=r.random() < 0.3)
            if r.random() < 0.3:
                b = bytes([r.randrange(0x80, 0x100)]) + b
            text(TEXT, b + b'\0')
            e.call(0x16b91, eax=TEXT, edx=0xbe, ecx=0x12e, stack=[0x2d])
            writes.append('say')
        lines = e.u32(0x1965a8)
        w(0x1965b4, 4, r.choice([e.u32(0x1965b4), 0, r.randrange(lines + 2), lines]))
    # the person, the faction tree (the news's factions among others)
    text(NAMEP, printable(r.choice([0, 5, 12, 25])) + b'\0')
    w(0x1965e0, 4, OBJ)
    nf = r.choice([0, 3, 8, 16])
    ids = r.sample(NEWS_IDS, min(nf, len(NEWS_IDS))) + [r.randrange(1, 1000)]
    for i, fid in enumerate(ids):
        f = FACS + 0x5C * i
        w(f, 1, r.choice([4, 4, 1, 2, 7, 0xE]))
        text(f + 3, printable(r.choice([3, 10, 20])) + b'\0')
        w(f + 0x21, 2, fid)
        w(f + 0x50, 4, FACS + 0x5C * (i + 1) if i + 1 < len(ids) else 0)
        w(f + 0x54, 4, 0)
    w(0x19672c, 4, FACS)
    talked = FACS + 0x5C * r.randrange(len(ids))
    w(0x196590, 4, talked)
    w(0x196594, 4, talked)
    w(0x195d34, 4, r.choice([-10, 0, 5, 20, 40]))
    w(0x195be0, 4, PB)
    w(0x195a84, 4, PB + 0x200)
    w(0x195a00, 4, QOBJ)
    # the world block's buildings and the topic list
    nrec = r.choice([0, 1, 3, 6, 12])
    w(0x195bdc, 4, WB)
    w(WB + 0x29, 2, nrec)
    w(WB + 0x2B, 4, RECS)
    for i in range(nrec):
        a = RECS + 0x1A * i
        w(a, 2, r.choice([0x8000 | r.randrange(0x1c2b, 0x1c42), r.getrandbits(15)]))
        w(a + 0x12, 2, r.choice([0, 1, 2, 5, r.getrandbits(16)]))
        w(a + 0x18, 1, r.choice([0, 1, 2, 5, 7, 0xC, 0xF, 0x10, 0x11, 0x14, 0x20, r.randrange(256)]))
    w(0x196268, 1, r.choice([0, 1, 2, r.randrange(64)]))
    nt = r.choice([0, 0, 2, 5, 10])
    w(0x196598, 4, TOPICS)
    w(0x196574, 4, nt)
    subject = r.choice([0xE, 0xE, 0, 1, 2, 5])
    for i in range(nt):
        a = TOPICS + 0x13 * i
        w(a, 1, r.choice([subject, subject, r.randrange(16)]))
        w(a + 3, 4, RECS + 0x1A * r.randrange(nrec) if nrec and r.random() < 0.8 else 0)
    w(0x1966b5, 1, subject)
    # the conversation's state
    w(0x19626f, 1, r.choice([0, 0, 0, 0xC]))
    w(0x196274, 1, r.choice([0xC, 0xC, 0xC, 0xC, 8, 0, r.getrandbits(8)]))
    w(0x1966b3, 1, r.choice([1, 1, 1, 0]))
    w(0x1966b0, 1, r.choice([0, 0, 1]))
    w(0x1966ae, 1, r.choice([0, 1, 1, 1, 2]))
    w(0x1966b1, 1, r.choice([0, 0, 0, 1, 2, 3]))
    w(0x1966b2, 1, r.choice([0, 1, 2]))
    w(0x1966ba, 1, r.choice([0, 0, 0, 0, 1]))
    w(0x1965c8, 4, r.getrandbits(32))
    first = r.choice([0, 0, 1, 3, 10])
    w(0x1965f4, 4, first)
    w(0x1965f0, 4, r.choice([first + 0xD, first + 0xD, r.randrange(30)]))
    w(0x1965b8, 4, r.choice([0, 2, 14, 30, r.randrange(40)]))
    w(0x1965e8, 4, r.choice([0, 0, 1, 2, 5, r.randrange(40), r.randrange(0x30, 0x80)]))
    w(0x1966b8, 1, r.choice([0, 1, 2]))
    # the keys, the mouse
    w(KEYS + 1, 1, 1 if r.random() < 0.25 else 0)
    for k in (0x50, 0x48, 0x49, 0x51, 0x1c):
        w(KEYS + k, 1, 1 if r.random() < 0.1 else 0)
    w(0x196279, 1, r.choice([0, 0, 0, 1]))
    w(0x12ac00, 1, r.choice([0, 1, 1, 1, 2]))
    w(0x1940d4, 1, r.getrandbits(8) & r.choice([0xfb, 0xff]))
    b = r.choice(BUTTONS)
    if r.random() < 0.8:
        x, y = near(b[0], b[2]), near(b[1], b[3])
    else:
        x, y = r.randrange(320), r.randrange(200)
    w(0x12ac04, 2, x)
    w(0x12ac06, 2, y)
    if aim:
        k = r.random()
        if k < 0.3:
            # a picture freed or never loaded, drawn afresh while talking
            w(r.choice([0x1965e4, 0x1965ec, 0x1965ec, 0x1965f8]), 4, r.choice([0, 0x97979797]))
            w(0x19626f, 1, 0)
            w(0x196274, 1, 0xc)
            w(0x1966b3, 1, 1)
        elif k < 0.65:
            # enter with no click: only the list's button (0Fh) answers
            w(0x12ac00, 1, r.choice([0, 0, 1]))
            w(0x196279, 1, 1)
            w(KEYS + 0x1c, 1, 1)
            b = BUTTONS[r.choice([0xe, 0xf, 0xf, r.randrange(0x13)])]
            w(0x12ac04, 2, near(b[0], b[2]))
            w(0x12ac06, 2, near(b[1], b[3]))
        elif k < 0.75:
            # the log's first line shown past 7FFFFFFFh (a signed compare)
            w(0x1965b4, 4, r.choice([0xffffffff, 0xfffffffe, 0x80000000]))
            w(0x19626f, 1, 0)
            w(0x196274, 1, 0xc)
            w(0x1966b3, 1, 1)
        elif k < 0.8:
            # page 0 with a news entry past the list chosen: its first word
            # 0 and its second not
            c = r.randrange(0x30, 0x80)
            w(0x1966ae, 1, 0)
            w(0x1966b1, 1, 0)
            w(0x1966b3, 1, 1)
            w(0x196274, 1, 0xc)
            w(0x19626f, 1, 0)
            w(0x1965e8, 4, c)
            w(SCR + 0x4000 + 6 * c, 2, 0)
            w(SCR + 0x4000 + 6 * c + 2, 2, r.choice([0, 1, r.getrandbits(16)]))
        elif k < 0.9:
            # the list's window past 7FFFFFFFh (signed compares)
            first = r.choice([0x7ffffff0, 0x7ffffff3, 0xfffffff0, 0xfffffffe, 0x80000000])
            w(0x1965f4, 4, first)
            w(0x1965f0, 4, (first + r.choice([0xd, 0xd, 0])) & 0xffffffff)
            w(0x1965b8, 4, r.choice([0, 5, 0x7fffffff, 0x80000005, 0xfffffff8]))
            w(KEYS + r.choice([0x50, 0x48, 0x49, 0x51]), 1, 1)
            w(0x1966b1, 1, r.choice([1, 2]))
        else:
            # the log's first-line arrows (buttons 10h / 11h: 161FA, 16228)
            # clicked with the first line at their edges
            lines = r.choice([0, 0x11, 0x12, 0x13, 0x20, 0x80000011, r.randrange(0x40)])
            w(0x1965a8, 4, lines)
            w(0x1965b4, 4, r.choice([0, 1, (lines - 0x13) & 0xffffffff, (lines - 0x12) & 0xffffffff,
                                     (lines - 0x11) & 0xffffffff, 0xffffffff, 0x7fffffff]))
            w(0x19626f, 1, 0)
            w(0x196274, 1, 0xc)
            w(0x12ac00, 1, 1)
            w(KEYS + 1, 1, 0)
            b = BUTTONS[r.choice([0x10, 0x11])]
            w(0x12ac04, 2, near(b[0], b[2]))
            w(0x12ac06, 2, near(b[1], b[3]))
    if button is not None:
        # a click on button `button`, inside it, taken (no refusal, no
        # escape, not held, [1940D4] bit 2 clear, the conversation's mode)
        b = BUTTONS[button]
        w(0x19626f, 1, 0)
        w(0x196274, 1, 0xc)
        w(0x1966ba, 1, 0)
        w(KEYS + 1, 1, 0)
        w(0x196279, 1, 0)
        w(0x12ac00, 1, 1)
        w(0x1940d4, 1, r.getrandbits(8) & 0xfb)
        w(0x12ac04, 2, (b[0] + b[2]) // 2)
        w(0x12ac06, 2, (b[1] + b[3]) // 2)
    try:
        e.call(0x14ea8)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(0x12ac00, 0x10)),
           fnv(e.read(0x12da00, 0x100)), fnv(e.read(SCR, 0x20000)), fnv(e.read(AREA, 0x10000))]
    return '%s %d %x %d %s | %s | %s | %s | %s' % (
        'talkscreen', n, seed, font, 'U' if hit[0] else '-', ' '.join(writes), ' ; '.join(calls) or '-', res,
        ' '.join('%08x' % x for x in dig))


for n in range(count):
    print(case(n, aim=n >= count - count // 5))
# then talk.c's own handlers, each clicked for sure (15E1E and 15EB8, the
# categories 0 and 3, are rare in the random cases), on a stream of their own
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for k, i in enumerate([0, 1, 2, 3, 4, 5, 6, 7, 8, 0xb, 0xc, 0xd, 0xe, 0x10, 0x11] * 2):
    print(case(count + k, button=i))
