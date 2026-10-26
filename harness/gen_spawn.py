"""Passing time's random encounters (src/spawn.rs, tests/spawn.rs): the
minute's roll 26565 and its spawns 266C7 and 2675D, with 25BDD's
creature, 8661C, the object pool, new ids 8EB88 and the creature 78566
run for real - on gen_guards.py's booted object session (MONSTER.BSA
and CLASS00..18.CFG on the disk tables, a player and a camera under the
world); a snapshot is restored before each case.

Stubbed and recorded (as gen_guards.py): the textures, pictures, the
animation state, treasure extras, magic items, books, the error box,
placement 77960 (`place:` its scripted answer), CE6E2 (a point made from
its arguments) and the ground height 14B45B (a mix). 25BDD's draw loop
is bounded at encounter::DRAWS visits of 25BFC.

Half the rolls take a seed whose next rand passes the roll (0 mod 24 or
36), so the spawns run; minutes sit on the twelfths and the day's 6:00
and 18:00 edges.

Line: case | setup | op | result calls | digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
TEX, MSG, REGREC, LOCREC, SETS = 0x370000, 0x372000, 0x373000, 0x374000, 0x374100
IMAGE = (0x10000, 0x1B4000 - 0x10000)
DRAWS = 0x400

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
# the session's objects (tests/spawn.rs makes the same, in this order)
PLAYER = e.call(0x8dce3, eax=world, edx=0, ebx=0x200)
CAM = e.call(0x8dce3, eax=world, edx=0, ebx=0x80)
snap = dos.Snapshot(e, d)
bound.count(e, 0x25BFC, DRAWS, reset_at=0x25BDD)

calls = []
script = {'place': 1}

e.record(0x135d00, 'T', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: TEX)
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


e.stub(0xce6e2, polar)
e.stub(0x14b45b, ground)


def lcg(s):
    return (s * 0x41C64E6D + 0x3039) & 0xFFFFFFFF


def passing(mod):
    """A seed whose next rand is 0 mod `mod`."""
    while True:
        s = r.getrandbits(32)
        if ((lcg(s) >> 16) & 0x7FFF) % mod == 0:
            return s


def minute():
    k = r.random()
    if k < 0.5:   # a twelfth, near the day's edges
        base = r.choice([0x168, 0x438, 0, 0x5A0, 0x2D0])
        t = base + 12 * r.randrange(-3, 4)
    elif k < 0.7:
        t = r.choice([0x167, 0x168, 0x169, 0x437, 0x438, 0x439, 0x16C, 0x434, 0x444])
    else:
        t = r.getrandbits(32) if r.random() < 0.3 else 12 * r.getrandbits(20)
    return (t + 0x5A0 * r.randrange(0, 1000)) & 0xFFFFFFFF


KINDS = list(range(0x2B)) + [0x80, 0x84, 0x8A, 0x90, 0x92, 0xFFFFFFFF]

for n in range(count):
    snap.restore()
    for a, s in ((TEX, 0x100), (MSG, 0x100), (REGREC, 0x400), (LOCREC, 0x200)):
        e.write(a, bytes(s))
    pb = PLAYER + 0x47
    area = r.choice([1, 1, 1, 3, 3, 0, 2])
    inside = r.random() < 0.5
    wx, wz = r.getrandbits(31), r.getrandbits(31)
    sx, sz = r.choice([0, 1, 4, 8, 0x20, 0xFF]), r.choice([0, 1, 4, 8, 0x20, 0xFF])
    if inside and sx and sz:
        cx, cz = wx + 1 + r.randrange((sx << 12) - 1 or 1), wz + 1 + r.randrange((sz << 12) - 1 or 1)
    else:
        cx, cz = r.getrandbits(32), r.getrandbits(32)
    if r.random() < 0.1:   # on an edge
        cx = r.choice([wx, wx + 1, wx + (sx << 12), wx + (sx << 12) - 1])
        cz = r.choice([wz, wz + 1, wz + (sz << 12), wz + (sz << 12) - 1])
    setup = [(0x195be0, 4, pb), (pb + 0x81, 1, r.choice([1, 2, 5, 9, 15, 30])), (0x195aa4, 4, CAM),
             (0x1789fa, 1, area), (0x1962a0, 1, r.choice([0, 0, 0, 0, 1])),
             (0x196294, 1, r.choice([0, 0, 0, 1])), (0x196274, 1, r.choice([0x10, 0x10, 0, 3, 0x11])),
             (0x196299, 1, 0), (0x195bdc, 4, REGREC), (REGREC + 0x20, 1, sx), (REGREC + 0x21, 1, sz),
             (REGREC + 0x22, 1, r.randrange(0x13)), (REGREC + 0x2B, 4, 0),
             (world + 7, 4, wx), (world + 0xF, 4, wz), (world + 0x1B, 2, r.choice([0, 0, 3, 0xFFFF])),
             (CAM + 3, 2, r.randrange(0x10000)), (CAM + 7, 4, cx & 0xFFFFFFFF), (CAM + 0xF, 4, cz & 0xFFFFFFFF),
             (0x196a80, 4, r.choice([0, LOCREC])), (LOCREC + 4, 4, r.getrandbits(32)),
             (LOCREC + 8, 4, r.getrandbits(32)),
             (0x19627b, 1, r.choice([r.randrange(0x100), 0xE8, 0x34, 0xA9, 0x65])),
             (0x199808, 4, r.choice([0, 0, 1])), (0x195bf8, 4, SETS), (SETS, 2, r.choice([0, 0, 0x10])),
             (0x196280, 1, r.choice([0, 0, 1])), (0x195b14, 4, r.choice([0, 0, 3, 11])),
             (TEX + 0xC, 4, TEX + 0x20), (TEX + 0x36, 2, r.randrange(0x10000))]
    if r.random() < 0.3:
        setup += [(0x1951ed + i, 1, r.choice(KINDS[:0x2B])) for i in range(6)]
    k = r.random()
    if k < 0.75:
        t = minute()
        now = r.choice([0, 0, 0, 1])
        op = 'roll %x %x' % (t, now)
        mod = 24 if r.random() < 0.5 else 36
        seed = passing(mod) if r.random() < 0.6 else r.getrandbits(32)
    else:
        kind = r.choice(KINDS)
        op = '%s %x' % (r.choice(['placed', 'ahead']), kind)
        seed = r.getrandbits(32)
    setup.append((emu.RAND_SEED, 4, seed))
    for a, w, v in setup:
        e.write(a, v.to_bytes(w, 'little'))
    script['place'] = r.choice([1, 1, 0])
    scr = 'place:%x' % script['place']
    calls.clear()
    w = op.split(' ')
    try:
        if w[0] == 'roll':
            e.call(0x26565, eax=int(w[1], 16), edx=int(w[2], 16), budget=200_000_000)
        elif w[0] == 'placed':
            e.call(0x266c7, eax=int(w[1], 16), budget=200_000_000)
        else:
            e.call(0x2675d, eax=int(w[1], 16), budget=200_000_000)
        res = 'ok'
    except emu.GameExit:
        res = 'exit'
    except emu.Bound:
        res = 'bound'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        IMAGE, (PLAYER, 0x200), (CAM, 0x80), (MSG, 0x80), (REGREC, 0x40), (0x1000000, top - 0x1000000)))
    print('%d | %s %s | %s | %s %s | %s %x' % (
        n, ' '.join('%x:%d:%x' % (a, w_, v) for a, w_, v in setup), scr, op, res, ' ; '.join(calls) or '-', ds,
        e.u32(emu.RAND_SEED)))
