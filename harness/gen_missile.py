"""Spells in the world (tests/missile.rs): a missile's launch 5C1CA, the
player's held missile let go 5BCDE, a frame of flight 5C448, an area
spell going off 5C6A2, a hit 5C856, the casting picture 5C897/5C8CA,
naming a spell 5CA87 (with 5CA28), the hit queue 7D774/7D7BA and a
creature's flash 2F490.

A pool-backed world (harness/poolworld.py), made in this order every
case: the player (300h) and its containers, the camera (80h), three
creatures (300h) under the world, a spellbook item (5E540 group 1Bh
kind 0) under the player with three spells (A0h) under it, then the
spell (A0h) under the player or the world and its picture child (30h).
The bodies of the player and creatures get fill(seed) bytes; then the
case's writes. The spellbook's records ([195B04], 80h of 59h bytes) are
at 3A1000h, the view object at 3A0040h, the status flags at 3A0080h,
the bar at 3A00C0h and the picture record 135DE4 answers at 3A0000h.
73F5D, C808D, CE70D, C7FD9/C7FF4, 8DD46, 8DCE3, 8EB88, 8E6C5, 8E3F7
and the checked memset/strcpy run for real.

The missile's other callees are stubbed as harness/missilestubs.py does
(135DE4 answers 3A0000h).

The first 120 cases are aimed at boundaries: the camera 800h (+-1) from
a flying spell, the only listed creature 78h (+-1) from it, and for an
area spell of strength FAh (reach 1F8h) the creature or the camera at
1F8h (+-1); the frame length 0, so the step adds nothing.

Line: n op args | writes | answers | result calls | digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import missilestubs  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
BUDGET = 20_000_000
SCR = 0x3A0000
BOOK = SCR + 0x1000
LOW = e.read(0, 0x10000)
AIMED = 120

calls = []
q = {}
missilestubs.install(e, calls, q, SCR, skip={0x2f72f})


def near(writes, o, base, spread):
    for k, v in zip((7, 0xb, 0xf), base):
        writes.append((o + k, 4, (v + r.randrange(-spread, spread + 1)) & 0xFFFFFFFF))


for n in range(count):
    pw.restore()
    e.write(0, LOW)
    player = pw.player(size=0x300)
    world = pw.world()
    cam = pw.child(world, 0x80)
    crs = [pw.child(world, 0x300) for _ in range(3)]
    book = pw.item(player, 0x1b, 0)
    bspells = [pw.child(book, 0xa0) for _ in range(3)]
    under = r.choice([player, player, world])
    spell = pw.child(under, 0xa0)
    pic = pw.child(spell, 0x30)
    for k, o in enumerate([player] + crs):
        e.write(o + 0x47, fill(n * 8 + k, 0x300 - 0x47))
    e.write(SCR, bytes(0x4000))
    w = []
    base = [r.randrange(-5000, 5000), r.randrange(-500, 500), r.randrange(-5000, 5000)]
    spread = r.choice([5, 40, 100, 400, 0x300, 0x900])
    for o in [player, cam, spell] + crs:
        near(w, o, base, spread)
        w += [(o + 1, 2, r.randrange(0x10000)), (o + 3, 2, r.randrange(0x10000)), (o + 5, 2, r.randrange(0x10000))]
    for c in crs:
        w += [(c, 1, r.choice([0x12, 0x12, 0x12, 2])), (c + 0x8a, 1, r.choice([0, 1, 3, 5, r.randrange(0x2b)])),
              (c + 0x1b, 2, r.getrandbits(16)), (c + 0x47 + 0x1fa, 1, r.choice([0, 0x7f, 0x80, 0xff])),
              (c + 0xc8, 1, r.randrange(256))]
    eid = r.randrange(256)
    w += [(spell, 1, 9), (spell + 0x4d, 1, r.choice([0, 1, 2, 3, 4, 5])), (spell + 0x4e, 1, r.choice([0, 1, 2, 2, 3, 4, 4])),
          (spell + 0x8f, 1, r.choice([0, 1, 50, 0xf9, 0xfa, 0xff])), (spell + 0x2f, 4, r.choice(crs + [player])),
          (spell + 0x90, 1, eid), (spell + 0x17, 2, r.choice([0, 1, 0x40, 0x41, r.getrandbits(16)])),
          (spell + 0x1d, 2, r.choice([0, 0x8000, 0x8fff, 0x8ffe])), (spell + 0x16, 1, r.getrandbits(8)),
          (pic + 0x17, 2, r.getrandbits(16))]
    for i in range(3):
        w.append((spell + 0x76 + 4 * i, 4, r.randrange(-0x400, 0x400) & 0xFFFFFFFF))
    # the spellbook's records (fill bytes): some not in use, some naming
    # the spell's id
    e.write(BOOK, fill(n * 16 + 5, 0x80 * 0x59))
    match = r.random()
    for i in range(0x80):
        a = BOOK + 0x59 * i
        if r.random() >= (0.97 if match > 0.3 else 0.5):
            w.append((a + 0x2f, 1, 0))
        else:
            w += [(a + 0x2f, 1, r.randrange(0x41, 0x5b)),
                  (a + 0x49, 1, eid if (match < 0.5 and r.random() < 0.05) else (eid + 1 + r.randrange(255)) & 0xFF)]
    for k, b in enumerate(bspells):
        e.write(b + 0x47, fill(n * 16 + 8 + k, 0xa0 - 0x47))
        w += [(b, 1, r.choice([9, 9, 2])), (b + 0x90, 1, r.choice([eid, eid, (eid + 1) & 0xff]))]
    w += [(0x195b04, 4, BOOK)]
    if r.random() < 0.03:
        # nothing in use: the search runs on through memory
        w.append((0x195b04, 4, 0x1ff0000))
    ncr = r.choice([0, 1, 2, 3, 3])
    for i in range(ncr):
        w.append((0x190504 + 4 * i, 4, crs[i]))
    nh = r.choice([0, 0, 1, 2, 3])
    for i in range(nh):
        w += [(0x1a4fe8 + 8 * i, 4, r.choice([spell] + bspells)), (0x1a4fec + 8 * i, 4, r.choice(crs + [player]))]
    w += [(0x195aa4, 4, cam), (0x195b14, 4, ncr), (0x195d5c, 4, nh), (0x195ab0, 4, r.choice([0, 1, 30, 60, 100, 1000, 9000])),
          (0x153408, 1, r.choice([0, 0, 1])), (0x12ac04, 2, r.randrange(320)), (0x12ac06, 2, r.randrange(200)),
          (0xcea30, 2, r.randrange(320)), (0xcea34, 2, r.randrange(200)), (0x195a98, 4, SCR + 0x40),
          (SCR + 0x41, 2, r.getrandbits(16)), (SCR + 0x43, 2, r.getrandbits(16)),
          (0x15340d, 4, r.getrandbits(32)), (0x153411, 2, r.getrandbits(16)),
          (0x1959b8, 4, r.getrandbits(32)), (0x1959bc, 4, r.getrandbits(32)),
          (0x1789f8, 2, r.choice([0xffff, 0x8000, 0, 5, 6, 0x16, 0x26, 0x56, r.randrange(0x70)])),
          (0x195bf8, 4, SCR + 0x80), (SCR + 0x80, 2, r.getrandbits(16)),
          (0x195b68, 4, SCR + 0xc0), (SCR + 0xc6, 2, r.getrandbits(16)),
          (0x195da0, 2, r.getrandbits(16)), (SCR + 6, 2, r.getrandbits(16)),
          (0x196d64, 1, r.getrandbits(8)), (emu.RAND_SEED, 4, r.getrandbits(32))]
    for i in range(7):
        w.append((0x195cbc + 4 * i, 4, r.getrandbits(32)))
    # the aimed head: distances right at the boundaries (flight's 800h
    # from the camera, the nearest creature's 78h, an area's reach 1F8h
    # for a creature and for the camera), one either side
    aim = n % 4 if n < AIMED else None
    if aim is not None:
        off = 0x800 if aim == 0 else 0x78 if aim == 1 else 0x1f8
        off += (n // 4) % 3 - 1
        sx, sy, sz = base
        far = (sx + 0x40000) & 0xFFFFFFFF
        w += [(spell + 7, 4, sx & 0xFFFFFFFF), (spell + 0xb, 4, sy & 0xFFFFFFFF), (spell + 0xf, 4, sz & 0xFFFFFFFF),
              (spell + 0x17, 2, 0x40), (spell + 0x8f, 1, 0xfa), (spell + 0x4e, 1, r.choice([0, 1, 3, 4])),
              (0x195b14, 4, 1), (0x190504, 4, crs[0]), (0x195ab0, 4, 0), (spell + 0x76, 4, 0)]
        for o in [player] + crs:
            w.append((o + 7, 4, far))
        cx = (sx + off) if aim in (0, 3) else sx if aim == 1 else far
        w += [(cam + 7, 4, cx & 0xFFFFFFFF), (cam + 0xb, 4, sy & 0xFFFFFFFF), (cam + 0xf, 4, sz & 0xFFFFFFFF)]
        if aim in (1, 2):
            w += [(crs[0] + 7, 4, (sx + off) & 0xFFFFFFFF), (crs[0] + 0xb, 4, sy & 0xFFFFFFFF),
                  (crs[0] + 0xf, 4, sz & 0xFFFFFFFF), (crs[0], 1, 0x12)]
    for a, s, v in w:
        e.write(a, v.to_bytes(s, 'little'))
    q.update(sight=[1] * 6 if aim is not None else [r.choice([0, 1, 1]) for _ in range(6)], way=[r.choice([0, 0, 1])],
             col=[0] * 3 if aim is not None else [r.choice([0, 0, 1, 2, 8, 0xa, 0x10]) for _ in range(3)],
             met=r.choice([crs[0], crs[1], player, cam, 0]))
    ans = 'sight:%s way:%s col:%s met:%x under:%d' % tuple(
        [','.join('%x' % v for v in q[k]) for k in ('sight', 'way', 'col')] + [q['met'], under == world])
    calls.clear()
    k = r.random()
    if aim is not None:
        args = [spell]
        op, addr = ('fly', 0x5c448) if aim < 2 else ('area', 0x5c6a2)
    elif k < 0.15:
        args = [spell, r.choice(crs + [player]), r.choice(crs + [player, cam])]
        op, addr = 'launch', 0x5c1ca
    elif k < 0.3:
        args = [spell]
        op, addr = 'letgo', 0x5bcde
    elif k < 0.48:
        args = [spell]
        op, addr = 'fly', 0x5c448
    elif k < 0.6:
        args = [spell]
        op, addr = 'area', 0x5c6a2
    elif k < 0.66:
        args = [spell, r.choice(crs + [player, cam])]
        op, addr = 'hit', 0x5c856
    elif k < 0.72:
        args = [spell + 0x47]
        op, addr = 'name', 0x5ca87
    elif k < 0.75:
        args = [r.randrange(8)]
        op, addr = 'cpic', 0x5c897
    elif k < 0.8:
        args = []
        op, addr = 'pframe', 0x5c8ca
    elif k < 0.83:
        args = [spell, r.choice(crs)]
        op, addr = 'queue', 0x7d774
    elif k < 0.88:
        args = []
        op, addr = 'drain', 0x7d7ba
    else:
        args = [r.choice(crs + [player]), r.choice([0, 3, 0x7f]), r.choice([3, 2, 0xFFFFFFFF, 0x50])]
        op, addr = 'flash', 0x2f490
    regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), args))
    try:
        res = '%x' % e.call(addr, budget=BUDGET, **regs)
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    except emu.Fault:
        res = 'fault'
    print('%d %s %s | %s | %s | %s %s | %s %08x %d' % (
        n, op, ' '.join('%x' % a for a in args), ' '.join('%x:%d:%x' % t for t in w), ans,
        res, ' ; '.join(calls) or '-', pw.digests(), fnv(e.read(SCR, 0x4000)), e.u32(emu.RAND_SEED)))
