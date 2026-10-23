"""The town guards (tests/guards.rs): sending them 40C87, a guard made
40E9D (creature 92h through 78566, run for real as in gen_creature.py),
a person stepping aside 401F1, the countdown 40F7F and the guard test
40B83, on one booted object session: the disk tables list MONSTER.BSA
and CLASS00..18.CFG, MONSTER.BSA is open, a camera object and a pool of
12 people under the world; a snapshot is restored before each case.

Stubbed and recorded besides gen_creature's (textures, pictures, the
animation state, treasure extras, magic items, books, placement 77960,
the error box): XnGine's heading C808D (answers a mix of its
arguments), 410D7, CE6E2 (writes
a point made from its arguments), the ground height 14B45B (a mix) and
4083A (a scripted free/taken answer). 62EF7 (the turn) runs for real;
half the cases face the camera so the first person is out of view by
just under, at or just over 600 (`cam:` the camera's heading word,
written after the setup).

Line: case | setup | op | result calls | digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
BOOK, TEX, MSG, REGREC = 0x330000, 0x370000, 0x372000, 0x373000
IMAGE = (0x10000, 0x1B4000 - 0x10000)

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
for a, v in ((0x1A49FC, DIRS_AREA), (0x1A49F8, DIRS_AREA), (0x1A49F4, FILES_AREA), (0x1A4A00, FILES_AREA),
             (0x1A4A08, 0)):
    e.w32(a, v)
FILES = ['MONSTER.BSA'] + ['CLASS%02d.CFG' % i for i in range(19)]
for f in FILES:
    e.write(NAME, f.encode() + b'\0')
    e.call(0x6D491, eax=NAME)
e.write(NAME, b'dummy\0')
e.call(0x6D430, eax=NAME)
e.write(NAME, b'MONSTER.BSA\0')
bsa = e.call(0x12e04, eax=NAME, edx=0, ebx=0)
e.w32(0x195AC8, bsa)
e.w32(0x195C44, MSG)
world = e.u32(0x195ac4)
# the session's objects (tests/guards.rs makes the same, in this order)
PLAYER = e.call(0x8dce3, eax=world, edx=0, ebx=0x200)
CAM = e.call(0x8dce3, eax=world, edx=0, ebx=0x80)
POOL = [e.call(0x8dce3, eax=world, edx=0, ebx=0x100) for _ in range(12)]
snap = dos.Snapshot(e, d)

calls = []
script = {'free': [], 'place': 1}


def texture():
    return TEX


def popped(key, default):
    return script[key].pop(0) if script[key] else default


e.record(0x135d00, 'T', calls, regs=('eax', 'edx', 'ebx'), ret=texture)
e.record(0x135e39, 'W', calls, regs=())
e.record(0xcdc99, 'X', calls, regs=('eax',))
e.record(0x62700, 'A', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x614fb, 'E', calls, regs=('eax',))
e.record(0x4d195, 'O', calls, regs=('eax',))
e.record(0x60430, 'M', calls, regs=('eax', 'edx'))
e.record(0x6077f, 'R', calls, regs=('eax', 'edx'))
e.record(0x5f75b, 'B', calls, regs=('eax', 'edx'))
e.fatal_box('Err', calls)
e.record(0x77960, 'P', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: script['place'])
e.record(0x410d7, 'D', calls, regs=('eax',))
e.record(0x4083a, 'S', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: popped('free', 0))


def heading(m):
    a, b, c, dd = (m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx'))
    v = (a ^ b ^ c ^ dd) & 0x7FF
    calls.append('H %x %x %x %x %x' % (a, b, c, dd, v))
    m.set_reg('eax', v)


def polar(m):
    a, rad, x, z = (m.reg(k) for k in ('eax', 'edx', 'ebx', 'ecx'))
    calls.append('C %x %x %x %x' % (a, rad, x, z))
    m.w32(x, (a - 0x400) & 0xFFFFFFFF)
    m.w32(z, (rad - a) & 0xFFFFFFFF)


def ground(m):
    x, z = m.reg('eax'), m.reg('edx')
    v = (x + z) & 0xFFFF
    calls.append('G %x %x %x' % (x, z, v))
    m.set_reg('eax', v)


e.stub(0xc808d, heading)
e.stub(0xce6e2, polar)
e.stub(0x14b45b, ground)

GUARD = 399 << 7
for n in range(count):
    snap.restore()
    for a, s in ((TEX, 0x100), (MSG, 0x100), (REGREC, 0x40)):
        e.write(a, bytes(s))
    e.write(BOOK, fill(n + 900000, 256 * 0x59))
    seed = r.getrandbits(32)
    pb = PLAYER + 0x47
    npeople = r.choice([0, 1, 3, 6, 12])
    people = [r.choice(POOL + [0]) for _ in range(npeople)]
    setup = [(pb + 0x81, 1, r.choice([1, 2, 5, 9, 15, 30])), (pb + 0x40, 2, r.choice([0, 1])),
             (0x195be0, 4, pb), (0x195aa4, 4, CAM), (0x195b04, 4, BOOK), (0x196293, 1, r.choice([0, 0, 1, 2])),
             (TEX + 0xC, 4, TEX + 0x20), (TEX + 0x36, 2, r.randrange(0x10000)),
             (CAM + 3, 2, r.randrange(0x10000)), (CAM + 7, 4, r.getrandbits(32)), (CAM + 0xF, 4, r.getrandbits(32)),
             (world + 7, 4, r.getrandbits(32)), (world + 0xF, 4, r.getrandbits(32)),
             (0x195b14, 4, r.choice([0, 0, 3, 10, 11])), (0x1789fa, 1, r.choice([0, 0, 1, 3])),
             (0x19627f, 1, r.choice([0, 1, 2, 3])), (0x12aa04, 4, r.choice([1, 18, r.getrandbits(32)])),
             (0x195bdc, 4, REGREC), (REGREC + 0x29, 2, r.choice([0, 1, 5, 30, 0xFFFF])),
             (0x196268, 1, r.randrange(62)), (0xcea24, 4, r.choice([0x60000, 0x60100, 0x40000, r.getrandbits(32)])),
             (0x17b6cd, 1, r.randrange(256)), (0x178a14, 4, r.choice([0xFFFFFFFF, 0, 0, 1, 5])),
             (0x1996f4, 4, npeople), (emu.RAND_SEED, 4, seed)]
    for i, p in enumerate(people):
        setup.append((0x199670 + 4 * i, 4, p))
    for p in POOL:
        setup += [(p + 0x1B, 2, r.choice([GUARD, GUARD | 0x45, GUARD - 0x80, GUARD + 0x80, 0x1234])),
                  (p + 0x19, 2, r.randrange(0x10000)), (p + 0x1D, 2, r.randrange(0x10000)),
                  (p + 7, 4, r.getrandbits(32)), (p + 0xB, 4, r.getrandbits(32)), (p + 0xF, 4, r.getrandbits(32))]
    for a, w, v in setup:
        e.write(a, v.to_bytes(w, 'little'))
    # the region's factions (the person takes its type-0Fh one's id)
    region = e.u8(0x196268)
    spec = factree.random_spec(r, focus=region, want=0xF) if r.random() < 0.7 else ''
    factree.build(e, spec)
    # aim the camera at the first person: out of view by just under, at
    # or just over 600 (62EF7 runs for real)
    first = next((p for p in people if p), 0)
    if first and r.random() < 0.5:
        v = (e.u32(CAM + 7) ^ e.u32(CAM + 0xF) ^ e.u32(first + 7) ^ e.u32(first + 0xF)) & 0x7FF
        t = r.choice([599, 600, 601, 0x400, 0x3FF, 0])
        e.write(CAM + 3, (((v - t) & 0x7FF) if r.random() < 0.5 else ((v + t) & 0x7FF)).to_bytes(2, 'little'))
    script['free'] = [r.choice([0, 0, 0, 1]) for _ in range(r.choice([0, 3, 12, 40]))]
    script['place'] = r.choice([1, 1, 0])
    scr = 'tree:%s cam:%x free:%s place:%x' % (spec or '-', e.u16(CAM + 3),
                                      ','.join('%x' % v for v in script['free']) or '-', script['place'])
    calls.clear()
    k = r.random()
    try:
        if k < 0.45:
            op = 'send %x' % r.choice([0, 1, 1])
            res = e.call(0x40c87, eax=int(op[5:], 16), budget=400_000_000)
        elif k < 0.6:
            op = 'count'
            res = e.call(0x40f7f, budget=400_000_000)
        elif k < 0.75:
            at = r.choice(POOL + [0])
            op = 'make %x' % at
            res = e.call(0x40e9d, eax=at, budget=100_000_000)
        elif k < 0.9:
            at = r.choice(POOL)
            op = 'aside %x' % at
            res = e.call(0x401f1, eax=at, budget=100_000_000)
        else:
            at = r.choice(POOL)
            op = 'is %x' % at
            res = e.call(0x40b83, eax=at, budget=100_000)
        res = '%x' % res
    except emu.GameExit:
        res = 'exit'
    except (emu.Fault, emu.Hang):
        res = 'fault'
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        IMAGE, (PLAYER, 0x200), (CAM, 0x80), (MSG, 0x80), (REGREC, 0x40), (0x1000000, top - 0x1000000)))
    print('%d | %s %s | %s | %s %s | %s %x' % (
        n, ' '.join('%x:%d:%x' % (a, w, v) for a, w, v in setup), scr, op, res, ' ; '.join(calls) or '-', ds,
        e.u32(emu.RAND_SEED)))
