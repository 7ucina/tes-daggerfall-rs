"""XnGine's VID player and intro.c's movies (src/vid.rs,
tests/vid.rs): gen_vid.py FALL.EXE GAME_DIR [seed] [count].

Needs the CD's movies: GAME_DIR's parent's ARENA2 (ESdagger/arena2:
ANIM0000..0015.VID, DAG2.VID). Both DOS models find them there as
C:\\ARENA2\\*.VID; the intro's bare names (6D13E leaves them bare, opened
in the current directory) find copies of ANIM0000/0001/0011 and DAG2
written into the model's \\DAGGER first. Made-up movies (every chunk kind
the decoder knows, versions below 2, the header's keep-open flag, small
sizes, one past the stream buffer) are written as \\VID\\Sn.VID; their bytes
are printed first ("file NAME HEX") for the test.

int 21h is the DOS model's, BX the handle (the player loads BX alone; the
model looked the whole EBX up). The palette goes out on ports 3C8h/3C9h:
each 300h bytes sent are logged as their digest.

Kinds of case (one line each):
- step: C1654 opens a movie at x, y; then per step its ticks (C1CDC run
  that many times), maybe SOS's end-of-buffer call (C1D00 on a structure
  at REQ), then C17D6; the step's digests chained; then C1844 unless done.
- play: C1500 whole: the shown screen (14395C) digested and the step's
  ticks run (the timer's 60 Hz), SOS's call every few shows with sound;
  the mouse (12B136) pressed and a key (1427A8) by a script.
- intro: 3A325 or 3AF3F whole, likewise.

Line: kind params | calls (count, digest, first 40) | result | digests.
VID_DEBUG=1 prints the whole call log instead.
"""
import os
import random
import struct
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402
from unicorn import UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_OUT  # noqa: E402

GAME = sys.argv[2]
e, d, _, _ = dos.boot(sys.argv[1], GAME, ['Z.CFG'])
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 300
DEBUG = bool(os.environ.get('VID_DEBUG'))

ROOT = os.path.dirname(os.path.realpath(GAME))
CD = next((os.path.join(ROOT, n) for n in os.listdir(ROOT) if n.upper() == 'ARENA2'), None)
if CD is None:
    sys.exit('gen_vid: no ARENA2 beside %s (the CD\'s movies)' % GAME)
REAL = sorted(n.upper() for n in os.listdir(CD) if n.upper().endswith('.VID'))
if not REAL:
    sys.exit('gen_vid: no .VID in %s' % CD)

SCREEN, STREAM, REQ, NAME = 0x1E00000, 0x1E20000, 0x1E40000, 0x1E41000
DIGI_DRIVER, DIGI = 0x18DD5C, 0x18DD60
MOUSE = 0x12AC00

# DOS takes the handle from BX
_int21 = d._int21


def int21(ah, al, eax):
    if ah in (0x3E, 0x3F, 0x40, 0x42, 0x44):
        e.set_reg('ebx', e.reg('ebx') & 0xFFFF)
    return _int21(ah, al, eax)


d._int21 = int21

calls = []
dac = bytearray()


def onout(uc, port, size, value, _):
    if port == 0x3C9:
        dac.append(value & 0xFF)
        if len(dac) == 0x300:
            calls.append('dac %08x' % fnv(bytes(dac)))
            dac.clear()


e.uc.hook_add(UC_HOOK_INSN, onout, None, 1, 0, UC_X86_INS_OUT)

CUR = {}


def regs(*rs):
    return ' '.join('%x' % e.reg(r) for r in rs)


def logged(addr, tag, rs=('eax',), ret=None, pop=0, after=None):
    def fn(m):
        s = tag + (' ' + regs(*rs) if rs else '')
        if ret is not None:
            v = ret() & 0xFFFFFFFF
            m.set_reg('eax', v)
            s += ' %x' % v
        calls.append(s)
        if after is not None:
            after()
        m.pop_args = pop
    e.stub(addr, fn)


def tick():
    """C1CDC's work (the play cases' timer)."""
    w = (e.u16(0xC1466) - 1) & 0xFFFF
    e.w16(0xC1466, w)
    if e.u16(0xC146A):
        lead = (e.u16(0xC1468) - 1) & 0xFFFF
        e.w16(0xC1468, lead)
        if lead == 0:
            e.w16(0xC146A, 0)


def block_end(s):
    """C1D00's work (SOS's call in the play cases)."""
    if e.u8(0xC1123) == 1:
        e.w8(0xC1124, 1)
        return
    if e.u8(0xC1100) == 0:
        b, n = e.u32(0xC111A), e.u32(0xC111E)
    else:
        b, n = e.u32(0xC1112), e.u32(0xC1116)
    e.w32(s, b)
    e.w32(s + 0xC, n)
    e.w8(0xC1123, 1)


def show():
    calls[-1] += ' %08x %s' % (fnv(e.read(SCREEN, 64000)), e.read(0x142940, 0x10).hex())
    CUR['shows'] += 1
    for _ in range(CUR['ticks']):
        tick()
    every = CUR['every']
    if every and CUR['shows'] % every == 0:
        block_end(REQ)


def mouse():
    i = CUR['reads']
    CUR['reads'] += 1
    e.w8(MOUSE, 1 if i == CUR['press'] else 0)


def key():
    i = CUR['keys']
    CUR['keys'] += 1
    return 0x1C if i == CUR['key'] else 0


def sample():
    calls[-1] += ' %08x' % fnv(e.read(0xC100F, 0x60))


logged(0x994F0, 'l', ('eax', 'edx'))
logged(0x9957D, 'u')
logged(0x69B0E, 't', ('eax', 'edx'), ret=lambda: CUR['timer'])
logged(0x69B53, 'r')
logged(0x14395C, 'v', after=show)
logged(0x12B136, 'm', (), after=mouse)
logged(0x1427A8, 'k', (), ret=key)
logged(0x12D851, 'p')
logged(0xA2504, 'S', ('eax', 'edx'), ret=lambda: CUR['handle'], after=sample)
logged(0xA2687, 'X', ('eax', 'edx'))
logged(0x4FF2E, 'g', ())


def vga(addr, tag):
    """A0040 to the VGA's A0000h (game code in this flat memory):
    logged; elsewhere the real routine."""
    def fn(m):
        if m.reg('eax') != 0xA0000:
            return emu.PASS
        calls.append('%s %s %x %x' % (tag, regs('eax', 'edx', 'ebx', 'ecx'), m.stack_arg(0), m.stack_arg(1)))
        m.pop_args = 8
    e.stub(addr, fn)


vga(0xA0040, 'z')


# --- made-up movies
def packets(r, w, h, kind, version):
    out = bytearray()
    left = w * h
    while left > 0:
        if kind != 3 and r.random() < 0.02:
            out.append(0)
            return out
        if r.random() < 0.04:
            out.append(r.choice([0x80, 0]) if kind == 3 else 0x80)
            continue
        n = r.randrange(1, min(127, left) + 1)
        if r.random() < 0.5:
            out.append(0x80 | n)
            if kind == 3:
                out.append(r.getrandbits(8))
        else:
            out.append(n)
            out += bytes(r.getrandbits(8) for _ in range(n))
        left -= n
    if kind != 3 and version >= 2:
        out.append(r.getrandbits(8))
    return out


def synth(r, big):
    w = r.choice([1, 2, 3, 7, 16, 33, 64, 100, 127, 128, 200]) if not big else 64
    h = r.randrange(1, 40) if not big else 32
    version = r.choice([0, 1, 2, 2, 3])
    flags = r.choice([0xE, 0xF, 0, 1, 0xFFFF])
    delay = r.randrange(0, 6)
    body = bytearray()
    frames = 0
    target = 70000 if big else r.randrange(200, 6000)
    end_unknown = r.random() < 0.25
    while len(body) < target:
        k = r.choices([0, 1, 4, 3, 2, 0x7C, 0x7D], [3, 4, 3, 4, 1, 1, 2])[0]
        if k in (0, 1, 3, 4):
            body.append(k)
            body += struct.pack('<H', r.choice([0, 1, 2, 5, r.getrandbits(16)]) & 0xFFFF if r.random() < 0.1 else r.randrange(0, 6))
            if k == 0:
                body += bytes(r.getrandbits(8) for _ in range(w * h))
            elif k == 4:
                s = r.randrange(1, h + 1)
                body += struct.pack('<H', s)
                if s < h:
                    body += packets(r, w, h - s, 4, version)
            else:
                body += packets(r, w, h, k, version)
            frames += 1
        elif k == 2:
            body.append(2)
            body += bytes(r.getrandbits(8) for _ in range(0x300))
        else:
            body.append(k)
            if k == 0x7C:
                body += struct.pack('<HB', r.choice([0, 0, 1, 2, 3]), r.getrandbits(8))
            n = r.choice([1, 2, 3, 0x100, r.randrange(1, 0x3000)])
            body += struct.pack('<H', n) + bytes(r.getrandbits(8) for _ in range(n))
    if end_unknown:
        body.append(r.choice([5, 0x40, 0x7B, 0x7E, 0x90, 0xFF]))
        body += bytes(0x100)
        hframes = frames + r.randrange(1, 4)
    else:
        hframes = max(1, frames - r.randrange(0, 3))
    hdr = b'VID\0' + bytes([version]) + struct.pack('<HHHHH', hframes, w, h, delay, flags)
    return hdr + bytes(body)


def header(version, frames, w, h, delay, flags):
    return b'VID\0' + bytes([version]) + struct.pack('<HHHHH', frames, w, h, delay, flags)


def filler(n):
    """n bytes of sound blocks (7Dh, at most 3000h each)."""
    out = bytearray()
    while n > 0x3003 + 3:
        out += b'\x7d' + struct.pack('<H', 0x3000) + bytes((i * 7) & 0xFF for i in range(0x3000))
        n -= 0x3003
    assert n >= 3
    out += b'\x7d' + struct.pack('<H', n - 3) + bytes((i * 3) & 0xFF for i in range(n - 3))
    return out


def ones(r, w, h, version):
    """A delta frame of one-pixel skips (one byte a packet)."""
    return b'\x01' + struct.pack('<H', 2) + b'\x81' * (w * h) + (bytes([r.getrandbits(8)]) if version >= 2 else b'')


def aimed(r):
    """Made-up movies placed at the stream buffer's edges (FA00h read;
    the refill mark at F97Fh), with the sound's lead-ins, a width past the
    pitch, an unknown kind FEh after a frame."""
    k1 = lambda w, h: b'\x01' + struct.pack('<H', 1) + packets(r, w, h, 1, 2)  # noqa: E731
    out = []
    # a block exactly the rest of the buffer (F9FDh: refilled, then 4000h
    # at a time), a frame after
    out.append(header(2, 1, 64, 32, 1, 0xE) + b'\x7d' + struct.pack('<H', 0xF9FD) +
               bytes((i * 5) & 0xFF for i in range(0xF9FD)) + k1(64, 32))
    # sound headers with lead-ins between frames; FEh at the end
    # (each header straight after a frame: decoded in the same step, its
    # lead-in still counting)
    body = bytearray()
    for n in (3, 0, 1, 2, 1, 0, 3, 1):
        body += b'\x7c' + struct.pack('<HB', n, r.getrandbits(8)) + struct.pack('<H', 0x100) + bytes(0x100)
        body += k1(32, 8)
    out.append(header(2, 30, 32, 8, 1, 0xE) + k1(32, 8) + bytes(body) + b'\xfe' + bytes(0x40))
    # a delta frame of one-byte packets across the mark (one at it)
    out.append(header(2, 2, 64, 32, 1, 0xE) + filler(0xF57F) + ones(r, 64, 32, 2) + k1(64, 32))
    # a delta frame starting past the mark
    out.append(header(2, 2, 64, 32, 1, 0xE) + filler(0xF97F) + ones(r, 64, 32, 2) + k1(64, 32))
    # a whole frame crossing the buffer's end: row 10 at end - width,
    # refilled at row 11 (the rows after copy BX = the handle's bytes)
    out.append(header(2, 2, 64, 32, 1, 0xE) + filler(0xF73D) + b'\x00' + struct.pack('<H', 1) +
               bytes((i * 11) & 0xFF for i in range(64 * 32)) + k1(64, 32))
    # a palette at end - 2FFh
    out.append(header(2, 1, 64, 32, 1, 0xE) + filler(0xF700) + b'\x02' + bytes((i * 13) & 0xFF for i in range(0x300)) +
               k1(64, 32))
    # wider than the pitch (400): the row skip's 16-bit wrap
    out.append(header(1, 3, 400, 4, 1, 0xE) + b'\x00' + struct.pack('<H', 1) + bytes((i * 17) & 0xFF for i in range(1600)) +
               k1(400, 4) + b'\x03' + struct.pack('<H', 1) + packets(r, 400, 4, 3, 1))
    return out


rs = random.Random(seed0 ^ 0x51D)
SYNTH = [synth(rs, i == 0) for i in range(6)] + aimed(rs)
FILES = ['C:\\ARENA2\\' + n for n in REAL] + ['C:\\VID\\S%d.VID' % i for i in range(len(SYNTH))]
for i, b in enumerate(SYNTH):
    d.files[d.key('C:\\VID\\S%d.VID' % i)] = bytearray(b)
    print('file S%d %s' % (i, b.hex()))
# the intro's bare names: copies in the current directory
for n in ('ANIM0000.VID', 'ANIM0001.VID', 'ANIM0011.VID', 'DAG2.VID'):
    d.files[d.key(n)] = bytearray(open(os.path.join(CD, next(x for x in os.listdir(CD) if x.upper() == n)), 'rb').read())

e.w32(0x147954, STREAM)
e.w32(0x143550, SCREEN)
e.w32(0x142930, 320)
for y in range(200):
    e.w32(0x142950 + 4 * y, y * 320)


def fresh():
    leakcheck.fresh(e, d)
    for h in [h for h in d.handles if h >= 5]:
        del d.handles[h]
    dac.clear()
    calls.clear()


def digests():
    return '%08x %08x %08x %08x %08x %s' % (
        fnv(e.read(SCREEN, 0x10000)), fnv(e.read(0xC1000, 0x4F1)), fnv(e.read(STREAM, 0xFA00)),
        fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x1000000, d.arena - 0x1000000)), e.read(0x142940, 0x10).hex())


def run(f):
    try:
        return 'ok', f()
    except emu.Fault:
        return 'fault', None
    except emu.Hang:
        return 'hang', None


def setup(r, audio):
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed, 0x10000)))
    e.write(STREAM, bytes(fill(seed ^ 1, 0xFA00)))
    e.write(REQ, bytes(fill(seed ^ 2, 0x60)))
    e.w32(DIGI_DRIVER, 0 if audio else 0xFFFFFFFF)
    CUR['digi'] = r.getrandbits(8)
    e.w32(DIGI, CUR['digi'])
    CUR.update(timer=r.choice([7, 7, 7, 0, 0xFFFFFFFF if r.random() < .1 else 3]), handle=r.getrandbits(8),
               shows=0, reads=0, keys=0, rounds=0)
    return '%x %x %x %x' % (seed, CUR['digi'], CUR['timer'], CUR['handle'])


def calls_field():
    if DEBUG:
        return ' '.join(calls).replace('|', '/')
    return '%d %08x %s' % (len(calls), fnv('\n'.join(calls).encode()), ','.join(calls[:40]))


def step_case(n, r):
    fresh()
    fi = r.randrange(len(FILES))
    audio = r.random() < .4
    seed = setup(r, audio)
    w, h = struct.unpack_from('<HH', (SYNTH[fi - len(REAL)] if fi >= len(REAL) else
                                      open(os.path.join(CD, next(x for x in os.listdir(CD) if x.upper() == REAL[fi])), 'rb').read(15)), 7)
    x = r.randrange(0, max(1, 321 - w))
    y = r.randrange(0, max(1, 201 - h)) if r.random() < .95 else r.randrange(0, 200)
    e.write(NAME, FILES[fi].encode() + b'\0')
    steps = r.choice([r.randrange(1, 40), r.randrange(40, 120), 3000])
    plan = ''
    for _ in range(steps):
        t = r.choice([0, 1, 1, 2, 3, 4, 6])
        plan += chr((ord('A') if audio and r.random() < .5 else ord('0')) + t)
    chain = 0x811C9DC5
    res, _ = run(lambda: e.call(0xC1654, eax=x, edx=y, ebx=NAME, budget=500_000_000))
    done = 0
    for c in plan:
        if res != 'ok' or e.u8(0xC1453) == 1:
            break
        t = ord(c) - (ord('A') if c >= 'A' else ord('0'))
        for _ in range(t):
            e.call(0xC1CDC)
        if c >= 'A':
            e.call(0xC1D00, stack=[REQ])
            calls.append('q %08x' % fnv(e.read(REQ, 0x10)))
        res, _ = run(lambda: e.call(0xC17D6, budget=500_000_000))
        done += 1
        chain = fnv(struct.pack('<III', chain, fnv(e.read(SCREEN, 64000)), fnv(e.read(0xC1000, 0x4F1))))
    if res == 'ok' and e.u8(0xC1453) != 1:
        res, _ = run(lambda: e.call(0xC1844, budget=10_000_000))
    print('step %d %x %x %x %d %s %s | %s | %s %d %08x | %s' % (
        n, fi, x, y, audio, seed, plan, calls_field(), res, done, chain, digests()))


def play_case(n, r):
    fresh()
    kind = r.random()
    audio = r.random() < .4
    seed = setup(r, audio)
    if kind < .1:
        name = r.choice(['C:\\ARENA2\\NONE.VID', 'ANIM0002.VID', 'C:\\VID\\S9.VID'])
        fi = -1
    else:
        fi = r.randrange(len(FILES))
        name = FILES[fi]
    x, y = r.randrange(0, 64), r.randrange(0, 8)
    skip = r.choice([0, 1, 1, 0xFFFFFFFF])
    CUR.update(ticks=r.choice([1, 2, 3, 5, 8]), every=r.choice([1, 2, 3]) if audio else 0,
               press=r.choice([-1, -1, r.randrange(0, 30), r.randrange(0, 300)]),
               key=r.choice([-1, -1, r.randrange(0, 40)]))
    e.write(NAME, name.encode() + b'\0')
    res, v = run(lambda: e.call(0xC1500, eax=NAME, edx=x, ebx=y, ecx=skip, budget=1_500_000_000))
    print('play %d %x %x %x %x %d %s %x %x %x %x %s | %s | %s %s | %s' % (
        n, fi & 0xFFFFFFFF, x, y, skip, audio, seed, CUR['ticks'], CUR['every'],
        CUR['press'] & 0xFFFFFFFF, CUR['key'] & 0xFFFFFFFF, name, calls_field(), res,
        '%x' % v if v is not None else '-', digests()))


def intro_case(n, r):
    fresh()
    audio = r.random() < .3
    seed = setup(r, audio)
    which = r.choice([0x3A325, 0x3AF3F])
    CUR.update(ticks=r.choice([2, 4, 8]), every=r.choice([1, 2]) if audio else 0,
               press=r.choice([r.randrange(0, 20), r.randrange(0, 60), 2000]), key=-1)
    e.w8(MOUSE, r.choice([0, 0, 1]))
    m0 = e.u8(MOUSE)
    res, _ = run(lambda: e.call(which, budget=1_500_000_000))
    print('intro %d %x %d %s %x %x %x %x | %s | %s | %s' % (
        n, which, audio, seed, CUR['ticks'], CUR['every'], CUR['press'] & 0xFFFFFFFF,
        m0, calls_field(), res, digests()))


r = random.Random(seed0)
for n in range(count):
    t0 = time.time()
    k = n % 10
    if k < 4:
        step_case(n, r)
    elif k < 7:
        play_case(n, r)
    elif k < 8:
        intro_case(n, r)
    else:
        step_case(n, r)
    sys.stdout.flush()
    if os.environ.get('VID_TIME'):
        print('case %d %.1fs' % (n, time.time() - t0), file=sys.stderr)
