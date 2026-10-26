"""The random encounter's creature 25BDD (src/encounter.rs, tests/encounter.rs).

Usage: gen_encounter.py FALL.EXE [seed] [n]

A line: `enc ANY | STATE | PARENTS | BUILDING-KINDS | result seed`:
STATE is area, dungeon type, [195BDC], the dungeon's +2Bh, [196A80],
the location's +4 and +8, [195AA4], the camera's x and z and +43h,
[195BE0], the level, the climate, night, [195BF8], its word, [196280]
and the rand seed; PARENTS the camera's parent chain (at 300400h, 50h
apart) as kind:flags:index:next ("-" for none); BUILDING-KINDS the +18h
of the eight building records at 300700h; the result is the creature
(hex), fault or bound, then the rand seed after.

The case's state lives in a scratch block at 300000h (every global the
routine reads points into it, or at the top of memory, or is 0); the
encounter tables 17A780 and the climates' classes 179D74 are the game's
own. The loop's head 25BFC is bounded at encounter::DRAWS visits."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
DRAWS = 0x400
bound.count(e, 0x25BFC, DRAWS, reset_at=0x25BDD)

BUF = 0x300000
TOP = emu.MEM_TOP
DUNGEON, LOCATION, CAMERA, PLAYER, SETTINGS = BUF, BUF + 0x100, BUF + 0x200, BUF + 0x300, BUF + 0x3C0
CHAIN = BUF + 0x400  # parents, 50h apart
GLOBALS = dict(area=0x1789FA, dungeon=0x195BDC, location=0x196A80, camera=0x195AA4, player=0x195BE0,
               climate=0x19627B, night=0x199808, settings=0x195BF8, town=0x196280)


def wild(p):
    """A pointer mostly as given, sometimes at the top of memory or 0."""
    k = r.random()
    if k < 0.02:
        return TOP - r.choice([1, 2, 4, 0x10, 0x20])
    if k < 0.03:
        return 0
    return p


for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(0x800))
    seed = r.getrandbits(32)
    e.w32(0x1889F0, seed)
    area = r.choice([3, 3, 3, 1, 1, 0, 2, r.randrange(0x100)])
    dtype = r.randrange(0x13) if r.random() < 0.9 else r.randrange(0x100)
    any_ = 1 if r.random() < 0.3 else (0 if r.random() < 0.9 else r.getrandbits(32))
    # the location's map: west edge, south edge, width and depth in 1000h
    west, south = r.randrange(0x1000000), r.randrange(0x1000000)
    wd, dp = r.randrange(16), r.randrange(16)
    w4 = west | (r.getrandbits(7) << 25)
    w8 = south | (wd << 24) | (dp << 28)
    if r.random() < 0.3:
        w4 |= 0x80000000  # +7 bit 80h: flagged
    # 0, a low pointer (its map read from low memory), or the record
    loc = 0 if r.random() < 0.2 else (r.choice([1, 4, 8]) if r.random() < 0.04 else wild(LOCATION))
    inside = r.random() < 0.6
    if inside and wd and dp:
        cx = west + r.randrange(wd * 0x1000)
        cz = south + r.randrange(dp * 0x1000)
    else:
        cx, cz = r.getrandbits(32), r.getrandbits(32)
    if r.random() < 0.1:  # on an edge
        cx, cz = r.choice([west, west + wd * 0x1000 - 1, west + wd * 0x1000]), \
            r.choice([south, south + dp * 0x1000 - 1, south + dp * 0x1000])
    cx, cz = cx & 0xFFFFFFFF, cz & 0xFFFFFFFF
    # the camera's parents: none, the world, buildings with and without
    # their flag and index, others
    chain = []
    for i in range(r.choice([0, 1, 1, 2, 3, 4])):
        kind = r.choice([0x2B, 0x2B, 0x2B, 1, 0x2F, 0x22, r.randrange(0x100)])
        flags = r.choice([0, 1, 1, r.getrandbits(16)])
        idx = r.choice([0xFFFF, r.randrange(8), r.randrange(8), r.getrandbits(16)])
        chain.append([kind, flags, idx, 0])
    first = CHAIN if chain else r.choice([0, 0, 0x96969696, TOP - 4])
    btab = BUF + 0x700 if r.random() < 0.9 else r.choice([TOP - 0x20, r.getrandbits(32)])
    bkinds = [r.choice([0xB, 0xB, 0xC, 0xE, 0x10, 0x11, 0x12, 0x13, r.randrange(0x20)]) for _ in range(8)]
    level = r.choice([r.randrange(1, 25), 0, 1, 2, 3, 5, 6, 16, 17, 0x13, 0x14, 0xFF])
    # the climates of every class (1FFF1: 2 is 34h ADh E3h, 4 A9h E5h, 5 65h E6h E7h)
    climate = r.choice([r.randrange(0x100), 0xE8, r.randrange(0x40), 0x34, 0xAD, 0xA9, 0xE5, 0x65, 0xE6, 0x35])
    night = r.choice([0, 0, 1, r.getrandbits(32)])
    setw = r.choice([0, 4, r.getrandbits(16)])
    town = r.choice([0, 0, 1, r.randrange(0x100)])

    e.w8(GLOBALS['area'], area)
    e.w32(GLOBALS['dungeon'], wild(DUNGEON))
    e.w8(DUNGEON + 0x22, dtype)
    e.w32(DUNGEON + 0x2B, btab)
    e.w32(GLOBALS['location'], loc)
    e.w32(LOCATION + 4, w4)
    e.w32(LOCATION + 8, w8)
    e.w32(GLOBALS['camera'], wild(CAMERA))
    e.w32(CAMERA + 7, cx)
    e.w32(CAMERA + 0xF, cz)
    e.w32(CAMERA + 0x43, first)
    for i, c in enumerate(chain):
        c[3] = CHAIN + 0x50 * (i + 1) if i + 1 < len(chain) else r.choice([0, 0, 0, TOP - 2])
        o = CHAIN + 0x50 * i
        e.w8(o, c[0])
        e.w16(o + 0x15, c[1])
        e.w16(o + 0x1B, c[2])
        e.w32(o + 0x43, c[3])
    if btab == BUF + 0x700:
        for i, k in enumerate(bkinds):
            e.w8(btab + 0x1A * i + 0x18, k)
    e.w32(GLOBALS['player'], wild(PLAYER))
    e.w8(PLAYER + 0x81, level)
    e.w8(GLOBALS['climate'], climate)
    e.w32(GLOBALS['night'], night)
    e.w32(GLOBALS['settings'], wild(SETTINGS))
    e.w16(SETTINGS, setw)
    e.w8(GLOBALS['town'], town)

    try:
        got = '%x' % e.call(0x25BDD, eax=any_)
    except emu.Fault:
        got = 'fault'
    except emu.Bound:
        got = 'bound'
    parents = ' '.join('%x:%x:%x:%x' % tuple(c) for c in chain) or '-'
    state = [area, dtype, e.u32(GLOBALS['dungeon']), btab, loc, w4, w8, e.u32(GLOBALS['camera']), cx, cz, first,
             e.u32(GLOBALS['player']), level, climate, night, e.u32(GLOBALS['settings']), setw, town, seed]
    print('enc %x | %s | %s | %s | %s %x' % (any_, ' '.join('%x' % v for v in state), parents,
                                             ' '.join('%x' % k for k in bkinds), got, e.u32(0x1889F0)))
