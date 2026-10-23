"""Arriving in an area (src/arrive.rs, tests/arrive.rs): a town entered
86B0B and a dungeon loaded 86794 with their state callees run for real
(people.c 3FC4B/4037E/405EB/8661C and 401F1, 4CA9D/4C8EB, 28D1A, 1478F,
461E9/461A3/46114, 263D0/2631D, 9A663; and the ported 1E3D3, 1E0C6,
1E1F1, 86D37, 7F8AE, 4C759, 27947, 88213, 7E74E, 7E5C2, 4105A, 86A71,
64228, 28EAA, 28E24, 28F56, 6CB53, 12E04/12F27) - on a pool-backed
session with a real region loaded: booted, the data paths and disk
tables set, MAPS.BSA open, the object system started (8D8CC) and region
R's tables read by 1DD39, then restored before each case. One session
per region (the 'region R' lines).

Each case builds its world from steps (both sides run them in order):
  p S            the player object (block S bytes)
  c P S K ID     a child of object P (0 the world, then each made) of S
                 bytes, kind K, id ID
  w/h/b AT V     a dword/word/byte at AT
  x/y/z I OFF V  a dword/word/byte at object I + OFF
  q I OFF SEED N N bytes of fill(SEED) at object I + OFF
  o AT I OFF     the address of object I plus OFF at AT
  f AT SEED N    N bytes of fill(SEED) at AT
  F SPEC         a faction tree (harness/factree.py)

Unported callees are stubbed and logged (answers in the line where they
give one): 69D36, C2FF5, 14B45B, 1EC32 (the town's blocks), 35D6D (a
dungeon block), 76CF7, 9A6D0, 4A6B5, 7CBA1, 287BD, 410D7, CE6E2, 4083A,
C7FD9, 25BDD, CD33A, 135E39, the item makers, and the fatal box ("X").

Line: case K | steps | op arg rets | calls | result | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
SCRATCH = 0x600000          # the case's buffers (0x80000 bytes)
WORK = 0x600000             # [195C44]
NAMEBUF = 0x610000          # [147954]
HAZE = 0x620000             # [195CF4] (HAZE.000: 4000h bytes)
BLOCK = 0x630000            # [195BDC] (the location's block copy)
SPARE = 0x3A0000            # an area read once per session
MAPLOGIC_C = 0x176c94
DGROUP = (0x170000, 0x1B4000 - 0x170000)

exe, game = sys.argv[1], sys.argv[2]
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1200
REGIONS = [17, 23, 44, 5]

calls = []
rets = {}


def session(region):
    """The booted session with region `region` loaded, and its snapshot."""
    e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
    e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    e.w32(0x1A49FC, DIRS_AREA)
    e.w32(0x1A49F8, DIRS_AREA)
    e.w32(0x1A49F4, FILES_AREA)
    e.w32(0x1A4A00, FILES_AREA)
    e.w32(0x1A4A08, 0)
    for fn, s in ((0x6D491, 'MAPS.BSA'), (0x6D491, 'BLOCKS.BSA'), (0x6D491, 'HAZE.000'), (0x6D430, 'dummy')):
        e.write(NAME, s.encode() + b'\0')
        e.call(fn, eax=NAME)
    e.write(0x1a5b88, b'MAPSAVE.SAV\0')
    e.w32(0x195c44, WORK)
    e.w32(0x147954, NAMEBUF)
    e.write(NAME, b'MAPS.BSA\0')
    e.w32(0x196aac, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    e.call(0x8d8cc)
    log = []
    e.record(0x1dc12, 'S', log, regs=('eax',))
    e.record(0xc2d81, 'C', log, regs=('eax', 'edx'), ret=lambda: 0)
    e.w8(0x196268, region)
    e.call(0x1dd39, eax=region)
    # the region's dungeon ids (MAPDITEM's list, left in the work buffer
    # by a read into a spare area)
    e.call(0x1e0c6, eax=SPARE, edx=0)
    ids = [e.u32(WORK + 8 * i + 4) for i in range(min(e.u32(0x196a84), 0x200))]
    stubs(e)
    return e, d, dos.Snapshot(e, d), ids


def ret_of(a):
    return lambda: rets.get(a, 0)


def stubs(e):
    for a, tag, regs in ((0x69d36, 'SND', ()), (0xc2ff5, 'CAM', ()), (0x1ec32, 'BLK', ()),
                         (0x35d6d, 'DB', ('eax',)), (0x76cf7, 'CF7', ()), (0x4a6b5, 'TXT', ('eax', 'edx', 'ebx')),
                         (0x7cba1, 'MSG', ('eax',)), (0x287bd, 'MAP', ('eax', 'edx')), (0x410d7, 'DR', ('eax',)),
                         (0xce6e2, 'PO', ('eax', 'edx', 'ebx', 'ecx')), (0xcd33a, 'PAL', ('eax', 'edx', 'ebx')),
                         (0x135e39, 'TW', ()), (0x60430, 'MAG', ('eax', 'edx')), (0x6077f, 'ART', ('eax', 'edx')),
                         (0x5f75b, 'BOOK', ('eax', 'edx')), (0x1dc12, 'S', ('eax',))):
        e.record(a, tag, calls, regs=regs)
    for a, tag, regs in ((0x14b45b, 'Y', ('eax', 'edx')), (0x9a6d0, 'FL', ('eax', 'edx')),
                         (0x4083a, 'FS', ('eax', 'edx', 'ebx')), (0xc7fd9, 'DI', ('eax', 'edx', 'ebx', 'ecx')),
                         (0x25bdd, 'LT', ('eax',)), (0xc2d81, 'C', ('eax', 'edx'))):
        e.record(a, tag, calls, regs=regs, ret=ret_of(a))
    e.fatal_box('X', calls, regs=())


ANSWERED = (0x14b45b, 0x9a6d0, 0x4083a, 0xc7fd9, 0x25bdd, 0xc2d81)


def build(e, steps):
    objs = [e.u32(0x195ac4)]
    for s in steps:
        k = s[0]
        if k == 'F':
            factree.build(e, s[1] if len(s) > 1 else '')
            continue
        a = [int(x, 16) for x in s[1:]]
        if k == 'p':
            p = e.call(0x8dce3, eax=objs[0], edx=0, ebx=a[0])
            for j in range(4):
                e.w32(0x1959d8 + 4 * j, e.call(0x8dce3, eax=objs[0], edx=0, ebx=0x10))
            e.w32(0x195aa0, p)
            e.w32(0x195be0, p + 0x47)
            objs.append(p)
        elif k == 'c':
            o = e.call(0x8dce3, eax=objs[a[0]], edx=0, ebx=a[1])
            e.w8(o, a[2])
            e.w32(o + 0x1f, a[3])
            objs.append(o)
        elif k == 'w':
            e.w32(a[0], a[1])
        elif k == 'h':
            e.w16(a[0], a[1])
        elif k == 'b':
            e.w8(a[0], a[1])
        elif k == 'x':
            e.w32(objs[a[0]] + a[1], a[2])
        elif k == 'y':
            e.w16(objs[a[0]] + a[1], a[2])
        elif k == 'o':
            e.w32(a[0], objs[a[1]] + a[2])
        elif k == 'f':
            e.write(a[0], bytes(fill(a[1], a[2])))
        elif k == 'q':
            e.write(objs[a[0]] + a[1], bytes(fill(a[2], a[3])))
        elif k == 'z':
            e.w8(objs[a[0]] + a[1], a[2])
    return objs


def setup(e, op):
    steps = []

    def st(*xs):
        steps.append([xs[0]] + ['%x' % (x & 0xFFFFFFFF) for x in xs[1:]])

    st('p', 0x300)
    # the player entity, a world child
    st('c', 0, 0x60, 1, 0x30001)
    st('o', 0x195aa4, 2, 0)
    n = 3
    # the world's id and the area it is in
    wcls = r.choice([5, 7, 0x2a, 0xc35f, 0xc36b, 0xc36d, 0xc371, 0xc360])
    st('w', e.u32(0x195ac4) + 0x1f, wcls << 16 | r.getrandbits(16))
    st('h', e.u32(0x195ac4) + 0x1b, r.choice([0xffff, 0xffff, r.randrange(8)]))
    # objects of the area: people with factions, shop keepers, models, lights
    objs = [0]
    blocks = []
    for _ in range(r.randrange(8)):
        kind = r.choice([8, 8, 0x20, 0x22, 0x2f, 0x26, 2, 0x36])
        # a light stands in a block (2631D walks up to one, forever)
        parent = r.choice(blocks) if kind == 0x22 and blocks else r.choice(objs)
        if kind == 0x22 and not blocks:
            kind = 0x20
        st('c', parent, r.choice([0x60, 0x80]), kind,
           r.choice([wcls << 16 | r.getrandbits(16), r.getrandbits(32), 100 << 16 | r.randrange(10000, 10020)]))
        if kind == 8:
            st('y', n, 0x47, r.choice([0, r.randrange(1, 0x400), 0x1fe]))
            st('y', n, 0x49, r.choice([0, 0x80, 0x10]))
        if kind in (0x20, 0x22):
            st('x', n, 0xb, r.choice([-0x500, -0x4b0, -0x4af, -0x515, -0x514, r.randrange(-0x2000, 0x2000)]))
            st('x', n, 7, r.getrandbits(20))
            st('x', n, 0xf, r.getrandbits(20))
            st('y', n, 0x1b, r.choice([0xf, 0xf, 0x2f, r.getrandbits(16)]))
            st('y', n, 0x13, r.randrange(0x100))
        if kind == 0x2f:
            st('y', n, 0x19, r.randrange(0x10000))
            blocks.append(n)
        objs.append(n)
        n += 1
    steps.append(['F', factree.random_spec(r, want=r.choice([2, 4, 0xc])) if r.random() < 0.7 else ''])
    # the player's record
    st('w', 0x195bdc, BLOCK)
    st('f', BLOCK, r.getrandbits(32), 0x30)
    st('b', 0x1789fa, r.choice([1, 1, 0, 2, 3]))
    st('b', 0x196289, r.choice([0, 0, 0, 1]))
    st('w', 0x187f2c, r.choice([0, 0, 1]))
    st('w', 0x195b14, r.choice([0, 0, 0, 3]))
    st('w', 0x199808, r.choice([1, 1, 0]))
    st('w', 0x1996f4, 0)
    st('w', 0x195bf4, r.getrandbits(28))
    st('w', 0x195cf4, HAZE)
    st('w', 0x196da4, 0)
    st('w', 0x196da0, 0)
    st('w', 0x1959a8, 0)
    st('q', 1, 0x47, r.getrandbits(32), 0x2b0)
    st('z', 1, 0x47 + 0x43, r.choice([0, 3, 8, 9, 20]))
    for at, v in ((0x14b45b, r.getrandbits(16)), (0x9a6d0, r.choice([0] + [1] * 9)),
                  (0x4083a, r.choice([0, 1, 1])), (0xc7fd9, r.randrange(60000)), (0x25bdd, r.randrange(256)),
                  (0xc2d81, 0)):
        rets[at] = v
    return steps


def digests(e, d):
    return '%08x %08x %x %08x %08x' % (fnv(e.read(*DGROUP)), fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena,
                                       fnv(e.read(SCRATCH, 0x40000)), fnv(e.read(0, 0x100)))


k = 0
per = count // len(REGIONS)
for region in REGIONS:
    e, d, snap, dungeon_ids = session(region)
    print('region %x | -' % region)
    nloc, ndun = e.u32(0x196a28), e.u32(0x196a84)
    for _ in range(per):
        snap.restore()
        e.write(0, bytes(0x100))
        e.write(SCRATCH, bytes(0x40000))
        calls.clear()
        rets.clear()
        op = r.choice(['town', 'town', 'dungeon'])
        steps = setup(e, op)
        objs = build(e, steps)
        if op == 'town':
            arg = r.randrange(nloc) if nloc else 0
            loc = e.u32(0x196a9c) + 0x11 * arg
            e.w32(0x196a80, loc)
            steps.append(['w', '196a80', '%x' % loc])
            # the player in or out of the town's rectangle (its corner from
            # the location table)
            x, z = e.u32(loc + 4) & 0x1ffffff, e.u32(loc + 8) & 0xffffff
            if r.random() < 0.7:
                x, z = x + r.randrange(1, 0x4000), z + r.randrange(1, 0x4000)
            else:
                x, z = r.getrandbits(25), r.getrandbits(24)
            pe = e.u32(0x195aa4)
            e.w32(pe + 7, x)
            e.w32(pe + 0xf, z)
            steps.append(['w', '%x' % (pe + 7), '%x' % x])
            steps.append(['w', '%x' % (pe + 0xf), '%x' % z])
            fn = 0x86b0b
        else:
            arg = r.choice([r.randrange(ndun) if ndun else 0, r.randrange(ndun) if ndun else 0, 0, 0xFFFFFFFF])
            if arg == 0xFFFFFFFF and dungeon_ids and r.random() < 0.8:
                # a dungeon the world's id names
                wid = r.choice(dungeon_ids)
                e.w32(e.u32(0x195ac4) + 0x1f, wid)
                steps.append(['w', '%x' % (e.u32(0x195ac4) + 0x1f), '%x' % wid])
            fn = 0x86794
        head = 'case %x | %s | %s %x %s' % (
            k, ' '.join(':'.join(s) for s in steps), op, arg,
            ' '.join('%x' % (rets[a] & 0xFFFFFFFF) for a in ANSWERED))
        try:
            e.call(fn, eax=arg)
            res = '-'
        except emu.Fault as x:
            res = 'fault'
            if os.environ.get('WHY'):
                low = e.read(0, 0x100)
                sys.stderr.write('%s %s %s\n' % (op, x, [(i, low[i]) for i in range(0x100) if low[i]][:12]))
        except emu.GameExit:
            res = 'exit'
        except emu.Hang:
            res = 'hang'
        print('%s | %s | %s | %s' % (head, ' ; '.join(calls) or '-', res,
                                     digests(e, d) if res not in ('fault', 'hang') else '-'))
        k += 1
    e.close()
