"""A shelf's stock (src/itemgen.rs, tests/stock.rs): equip.c's 5EE0C (a
shelf filled by shelf kind and quality from the lists at 186483) and its
books 5F0E8, on a pool-backed world (harness/poolworld.py) restored per
case. Each case makes the player (its +40h, the sex bit, set), a camera
object [195AA4] at a place and a shelf object, sets [1940D7], the world's
id kind and the dice, then calls 5EE0C(shelf, kind, quality) or
5F0E8(shelf, quality). The item makers 60430 (MAG), 6077F (ART) and
5F75B (BOOK) are stubbed and recorded, as is the fatal box 50069 (X);
5E540 runs for real. The digests take in DGROUP whole: 5EE0C turns the
lists' groups 6 and 0Ch about for good.

Line: case K op kind quality | sex flags seed world-kind x y z | result |
calls | digests (DGROUP, the arena, its top) [| the aimed block's writes]"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500

calls = []
for a, tag in ((0x60430, 'MAG'), (0x6077f, 'ART'), (0x5f75b, 'BOOK')):
    e.record(a, tag, calls, regs=('eax', 'edx'))
e.fatal_box('X', calls, regs=())

SHELF_KINDS = list(range(0x20, 0x35))
for k in range(count):
    pw.restore()
    calls.clear()
    op = r.choice(['shelf'] * 5 + ['books'])
    kind = r.choice(SHELF_KINDS * 4 + [0xFFFFFFFF, 0x1F, 0x35, r.randrange(0x20)])
    q = r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 14, 16, 17, 18, 20, 21, 22, 0x20, 0xFF,
                  r.randrange(256)])
    sex = r.choice([0, 1, 2, 3])
    flags = r.choice([0, 2, 0xFF, 0xFD])
    seed = r.getrandbits(32)
    wkind = r.choice([5, 9, 0x2A, 1200])
    place = [r.getrandbits(32) for _ in range(3)]
    pw.player()
    e.w16(e.u32(0x195be0) + 0x40, sex)
    e.w8(0x1940d7, flags)
    world = pw.world()
    e.w32(world + 0x1f, wkind << 16 | 0x1234)
    cam = pw.child(world, 0x60)
    for off, v in zip((7, 0xb, 0xf), place):
        e.w32(cam + off, v)
    e.w32(0x195aa4, cam)
    shelf = pw.child(world, 0x60)
    e.w32(0x1889f0, seed)
    try:
        if op == 'shelf':
            e.call(0x5ee0c, eax=shelf, edx=kind, ebx=q)
        else:
            e.call(0x5f0e8, eax=shelf, edx=q)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    except emu.GameExit:
        res = 'exit'
    print('case %x %s %x %x | %x %x %x %x %x %x %x | %s | %s | %s' % (
        k, op, kind, q, sex, flags, seed, wkind, place[0], place[1], place[2], res,
        ' ; '.join(calls) or '-', pw.digests() if res not in ('fault', 'hang') else '-'))

# Aimed block (its own stream, seed * 1000 + 1): a synthetic stock list
# put in the table for the case's shelf kind (0 among them), with chances
# from 80h on, groups without an item list (where words at address 0 are
# set, so a walk of a list at 0 would make items) and now and then a
# synthetic item list for a group with indexes from 8000h on. The writes
# are given after the line's fields as 'w ADDR HEX' entries.
AIM = 300
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
SLIST, GLIST = 0x3C0000, 0x3C0100
for k in range(count, count + AIM):
    pw.restore()
    calls.clear()
    kind = ra.choice([0, 0, 0x20, 0x24, 0x29, 0x2C, 0x30, 1, 0x7F])
    q = ra.choice([0, 3, 7, 12, 17, 20, 21, 0xFF, ra.randrange(256)])
    sex = ra.choice([0, 1])
    flags = ra.choice([0, 2])
    seed = ra.getrandbits(32)
    wkind = ra.choice([5, 9])
    place = [ra.getrandbits(32) for _ in range(3)]
    writes = []
    pairs = bytearray()
    for _ in range(ra.randrange(1, 6)):
        g = ra.choice([0, 2, 3, 4, 5, 6, 0xB, 0xC, 0xD, 0xE, 0x19, 0x1A, 0x1F, 7, 1, 8])
        pairs += bytes([g, ra.choice([0x80, 0x9C, 0xC8, 0xFF, 50, 100, ra.randrange(256)])])
    pairs += b'\xff'
    writes.append((SLIST, bytes(pairs)))
    writes.append((0x186483 + 4 * kind, SLIST.to_bytes(4, 'little')))
    if ra.random() < 0.5:
        g = ra.choice([0x1A, 0x1F, 0x1B])
        idx = [ra.choice([0x8000, 0xFFF0, 0x9000, 3, 0x20, 0x11F]) for _ in range(ra.randrange(1, 4))]
        writes.append((GLIST, b''.join(i.to_bytes(2, 'little') for i in idx) + b'\xff\xff'))
        writes.append((0x185f88 + 4 * g, GLIST.to_bytes(4, 'little')))
        pairs[0] = g
        writes[0] = (SLIST, bytes(pairs))
    low = [ra.choice([3, 0x10, 0x20, 0x11F]) for _ in range(ra.randrange(0, 3))] + [0xFFFF]
    writes.append((0, b''.join(i.to_bytes(2, 'little') for i in low)))
    pw.player()
    e.w16(e.u32(0x195be0) + 0x40, sex)
    e.w8(0x1940d7, flags)
    world = pw.world()
    e.w32(world + 0x1f, wkind << 16 | 0x1234)
    cam = pw.child(world, 0x60)
    for off, v in zip((7, 0xb, 0xf), place):
        e.w32(cam + off, v)
    e.w32(0x195aa4, cam)
    shelf = pw.child(world, 0x60)
    e.w32(0x1889f0, seed)
    for a, b in writes:
        e.write(a, b)
    try:
        e.call(0x5ee0c, eax=shelf, edx=kind, ebx=q)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    except emu.GameExit:
        res = 'exit'
    print('case %x shelf %x %x | %x %x %x %x %x %x %x | %s | %s | %s | %s' % (
        k, kind, q, sex, flags, seed, wkind, place[0], place[1], place[2], res,
        ' ; '.join(calls) or '-', pw.digests() if res not in ('fault', 'hang') else '-',
        ' '.join('w %x %s' % (a, b.hex()) for a, b in writes)))
