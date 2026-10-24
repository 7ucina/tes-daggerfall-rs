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

Aimed (the generator reads the area first, then restores): a town's
world corner and size, so the player stands inside or on 8661C's edges,
and its building records' kinds (people put in buildings of kinds 0Bh,
0Eh, 1, 10h on and others for 4C8EB); a dungeon's class and corner, so
the player keeps an automap object of that class (27515 finds it, 28E24
marks it) and a tower's start marker sits on the area grid. CLASSED
and TOWERS name the dungeons with the classes 86794/4CA9D test and with
tower blocks, BIG the large towns, EDGE towns of kinds 7 and 9. The climate and its weather bytes (195E2A, zero after boot) are
set; the clock's day is often one whose first roll is on 4C8EB's odds;
the faction tree has tops with and without guild ids. 25BDD's answer is
the case's base plus 7 per call and 1 per 100h calls (the two light
tables differ); [136911] is digested.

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
REGIONS = [17, 23, 44, 5, 20, 26]
# dungeons (MAPDITEM index) whose world class 86794 and 4CA9D test
# (C36Bh, C36Dh, C371h, C35Fh), and those with a tower block (W0000009:
# at (0, 0) - 5/10, 5/114, 26/2, 26/35 - or beside it: 5/130, 17/227,
# 23/17)
CLASSED = {17: [242], 23: [132], 20: [2], 26: [13]}
TOWERS = {17: [227], 23: [17], 26: [2, 35], 5: [10, 114, 130]}
# towns of kind 0 whose block is 16 squares or more (4037E's count passes
# 1Eh before the clamp)
BIG = {17: [4, 37, 413, 439], 23: [42, 100, 108], 44: [21, 97], 5: [12, 60, 408], 20: [6, 20, 229]}
# towns of kinds 7 and 9 (4037E's kind tests)
EDGE = {17: [13, 29, 83, 118], 23: [4, 32, 31, 44], 44: [4, 105], 5: [11, 16, 6, 7], 20: [94, 0, 9],
        26: [2, 8]}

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


lt_calls = [0]


def light_level():
    """XnGine 25BDD's answer: the case's base plus 7 per call and 1 per
    100h calls, so the two light tables 263D0 rolls differ."""
    v = (rets.get(0x25bdd, 0) + 7 * lt_calls[0] + (lt_calls[0] >> 8)) & 0xFF
    lt_calls[0] += 1
    return v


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
        e.record(a, tag, calls, regs=regs, ret=light_level if a == 0x25bdd else ret_of(a))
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


def faction_spec():
    """A random tree plus aimed nodes for 4C8EB: tops whose id is a guild's
    (6Ch, 2Ah, 28h, 29h) or not, with children of types 2, 4, 0Ch and
    others; returns the spec and the ids the quest people may carry."""
    spec = factree.random_spec(r, n=r.randrange(1, 20), want=r.choice([2, 4, 0xc]))
    nodes = spec.split(';')
    ids = [int(nd.split('.')[6], 16) for nd in nodes]
    aimed = []
    for _ in range(r.randrange(1, 6)):
        if len(nodes) >= factree.MAX - 2:
            break
        top = len(nodes)
        tid = r.choice([0x6c, 0x2a, 0x28, 0x29] + [r.randrange(0x30, 0x60)] * 8)
        ttype = r.choice([2, 4, 0xc, 7])
        nodes.append('%x.0.0.ffff.0.0.%x.0' % (ttype, tid))
        aimed.append(tid)
        for _ in range(r.randrange(3)):
            cid = r.randrange(0x100, 0x400)
            nodes.append('%x.0.0.%x.0.0.%x.0' % (r.choice([2, 4, 0xc, 4, 4, 0xc, 7, 0xe]), top, cid))
            aimed.append(cid)
    # mostly the aimed nodes' ids
    return ';'.join(nodes), aimed * 4 + ids


def setup(e, op, info):
    steps = []

    def st(*xs):
        steps.append([xs[0]] + ['%x' % (x & 0xFFFFFFFF) for x in xs[1:]])

    st('p', 0x300)
    # the player entity, a world child
    st('c', 0, 0x60, 1, 0x30001)
    st('o', 0x195aa4, 2, 0)
    n = 3
    # the player's guild memberships (kind 0Ah children: +49h guild, +4Ah
    # faction; 28D1A asks guilds 0 and 3)
    for _ in range(r.choice([0, 0, 1, 2])):
        st('c', 1, 0x60, 0xa, r.getrandbits(32))
        st('z', n, 0x49, r.choice([0, 3, 0, 3, 1, 0x80]))
        st('y', n, 0x4a, r.choice([0, 0, r.randrange(1, 0x400)]))
        n += 1
    # the world's id and the area it is in
    wcls = r.choice([5, 7, 0x2a, 0xc35f, 0xc36b, 0xc36d, 0xc371, 0xc360])
    st('w', e.u32(0x195ac4) + 0x1f, wcls << 16 | r.getrandbits(16))
    st('h', e.u32(0x195ac4) + 0x1b, r.choice([0xffff, 0xffff, r.randrange(8)]))
    spec, fids = faction_spec() if r.random() < 0.8 else ('', [])
    # objects of the area: people with factions (some in buildings),
    # shop keepers, models, markers, lights in blocks
    objs = [0]
    blocks = []
    buildings = []
    nb = r.choice([0, 1, 2, 3, 3])
    for i in range(nb + r.randrange(20)):
        # the buildings first, so people can stand in them
        kind = 0x2b if i < nb else r.choice([8, 8, 8, 8, 0x20, 0x20, 0x22, 0x22, 0x22, 0x2f, 0x2b, 0x26, 2, 0x36])
        if kind == 0x22 and not blocks:
            # a light stands in a block (2631D walks up to one, forever)
            kind = 0x20
        if kind == 0x22:
            parent = r.choice(blocks)
        elif kind == 8 and buildings and r.random() < 0.95:
            parent = r.choice(buildings)
        else:
            parent = r.choice(objs)
        st('c', parent, r.choice([0x60, 0x80]), kind,
           r.choice([wcls << 16 | r.getrandbits(16), r.getrandbits(32), 100 << 16 | r.randrange(10000, 10020)]))
        if kind == 8:
            fw = r.choice(fids) if fids and r.random() < 0.75 else r.choice([0, r.randrange(1, 0x400), 0x1fe])
            st('y', n, 0x47, fw)
            st('y', n, 0x49, r.choice([0, 0x80, 0x10]))
        if kind == 0x2b:
            # a building (+15h bit 0) and its record's index (+1Bh)
            st('y', n, 0x15, r.choice([1, 1, 1, 0, 3]))
            kinds = info.get('kinds') or []
            # a record of each telling kind: 0Bh/0Eh, 1, 10h on, others
            want = r.choice([[0xb, 0xe], [0xe], [0xe], [1], list(range(0x10, 0x100)), [0, 2, 3, 5, 0xf],
                             [0, 2, 3, 5, 0xf]])
            pick = [i for i, kd in enumerate(kinds) if kd in want]
            idx = r.choice(pick) if pick and r.random() < 0.8 else \
                r.choice([r.randrange(4), r.randrange(0x10), r.randrange(0x30), 0xffff])
            st('y', n, 0x1b, idx)
            st('z', n, 0x48, 0)
            buildings.append(n)
        if kind in (0x20, 0x22):
            y = r.choice([-0x500, -0x4b0, -0x4af, -0x515, -0x514, r.randrange(-0x2000, 0x2000)])
            st('x', n, 0xb, y)
            st('x', n, 7, r.getrandbits(20))
            st('x', n, 0xf, r.getrandbits(20))
            st('y', n, 0x1b, r.choice([0xf, 0xf, 0x2f, 0x1f, 0x3f, 0x638a, 0x638b, 0x6392, 0x638f, r.getrandbits(16)]))
            st('y', n, 0x13, r.randrange(0x100))
            if kind == 0x22 and parent in blocks and r.random() < 0.6:
                # the light's height about its block's floor
                st('y', parent, 0x19, r.choice([y, y - 1, y + 1, y + 0x10000, y - 0x100, y + 0x100]))
        if kind == 0x2f:
            st('y', n, 0x19, r.choice([r.randrange(0x10000), r.randrange(0xf800, 0x10000), r.randrange(0x800)]))
            blocks.append(n)
        objs.append(n)
        n += 1
    if 'corner' in info and r.random() < 0.7:
        # what 35D6D would have built for a tower: a block holding the
        # start marker (kind 8, on the area grid from the dungeon's
        # corner) and models at the door's height (461A3)
        cx, cz = info['corner']
        st('c', 0, 0x60, 0x2f, wcls << 16 | r.getrandbits(16))
        blk = n
        st('y', n, 0x19, r.randrange(0x10000))
        n += 1
        for i in range(r.choice([1, 1, 2])):
            st('c', blk, 0x60, 0x22, r.getrandbits(32))
            st('y', n, 0x1b, 0x638a)
            st('x', n, 7, cx + r.randrange(0x8000))
            st('x', n, 0xf, cz + r.randrange(0x8000))
            n += 1
        for i in range(r.randrange(4)):
            st('c', r.choice([0, blk]), 0x60, 0x20, r.getrandbits(32))
            st('x', n, 0xb, r.choice([-0x515, -0x514, -0x500, -0x4b0, -0x4af, -0x4ae]))
            n += 1
    if info.get('dclass') is not None and r.random() < 0.6:
        # an automap object already kept for the dungeon (27515 finds it;
        # 28E24 marks it unless +15h bit 7 is set)
        st('c', 1, 0x2800, 0x33, info['dclass'] << 16 | r.getrandbits(16))
        st('y', n, 0x15, r.choice([0, 0, 0x80, 0x7f]))
        st('y', n, 0x1b, r.randrange(0x400))
        n += 1
    steps.append(['F', spec])
    # the climate (DFh..E9h; kinds 0..5) and its weather bytes (filled at
    # run time in the game; zero in the booted session)
    st('b', 0x19627b, r.choice([0, r.randrange(0xdf, 0xea), r.randrange(0xdf, 0xea)]))
    for t in range(6):
        st('b', 0x195e2a + t, r.choice([0, 1, 2, 2, 3, 4, 5, 0x82]))
    # the player's record
    st('w', 0x195bdc, BLOCK)
    st('f', BLOCK, r.getrandbits(32), 0x30)
    st('b', 0x1789fa, r.choice([1, 1, 1, 1, 1, 0, 2, 3] if op == 'town' else [1, 1, 0, 2, 3]))
    st('b', 0x196289, r.choice([0, 0, 0, 1]))
    st('w', 0x187f2c, r.choice([0, 0, 1]))
    st('w', 0x195b14, r.choice([0, 0, 0, 0, 0, 3]))
    st('w', 0x199808, r.choice([1, 1, 0]))
    st('w', 0x1996f4, 0)
    # the clock: its day seeds 4CA9D's rolls; often a day whose first roll
    # sits on 4C8EB's odds (25, 50) or just past them
    clock = r.getrandbits(28)
    if r.random() < 0.6:
        want = r.choice([25, 26, 50, 51, 51, 51, 24, 49])
        day = clock // 0x5a0
        while (((day * 0x41C64E6D + 0x3039) & 0xFFFFFFFF) >> 16 & 0x7FFF) % 100 != want:
            day += 1
        clock = (day * 0x5a0 + r.randrange(0x5a0)) & 0xFFFFFFFF
    st('w', 0x195bf4, clock)
    st('w', 0x195cf4, HAZE)
    st('w', 0x196da4, 0)
    st('w', 0x196da0, 0)
    st('w', 0x1959a8, 0)
    st('b', 0x136911, r.choice([0, 1, 0xff]))
    # the start marker 9A6D0 would leave (28E24 marks it)
    if r.random() < 0.6:
        st('o', 0x195af4, r.randrange(1, n), 0)
    else:
        st('w', 0x195af4, 0)
    st('q', 1, 0x47, r.getrandbits(32), 0x2b0)
    st('z', 1, 0x47 + 0x43, r.choice([0, 3, 8, 8, 8, 8, 8, 9, 20]))
    for at, v in ((0x14b45b, r.getrandbits(16)), (0x9a6d0, r.choice([0] + [1] * 9)),
                  (0x4083a, r.choice([0, 1, 1])), (0xc7fd9, r.randrange(60000)), (0x25bdd, r.randrange(256)),
                  (0xc2d81, 0)):
        rets[at] = v
    return steps


def digests(e, d):
    return '%08x %08x %x %08x %08x' % (fnv(e.read(*DGROUP)), fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena,
                                       fnv(e.read(SCRATCH, 0x40000)), fnv(e.read(0, 0x100))) + \
        ' %x' % e.u8(0x136911)


k = 0
per = count // len(REGIONS)
for region in REGIONS:
    e, d, snap, dungeon_ids = session(region)
    print('region %x | -' % region)
    nloc, ndun = e.u32(0x196a28), e.u32(0x196a84)
    corners = {}
    classes = {}
    for _ in range(per):
        op = r.choice(['town', 'town', 'dungeon'])
        info = {}
        wid = None
        if op == 'town':
            arg = r.randrange(nloc) if nloc else 0
            x = r.random()
            if region in BIG and x < 0.2:
                arg = r.choice(BIG[region])
            elif x > 0.8:
                arg = r.choice(EDGE[region])
            if arg not in corners:
                # the town's world corner and block size as 1E3D3 reads
                # them (the location table's corner is not quite it), and
                # its building records' kinds (+18h)
                snap.restore()
                e.call(0x1e3d3, eax=0x196a88, edx=arg)
                o, b = e.u32(0x196a88 + 0xc), e.u32(0x196a88 + 0x10)
                kinds = [e.u8(e.u32(b + 0x2b) + 0x1a * i + 0x18) for i in range(e.u16(b + 0x29))]
                corners[arg] = (e.u32(o + 7), e.u32(o + 0xf), e.u8(b + 0x20), e.u8(b + 0x21), kinds)
            info['kinds'] = corners[arg][4]
        else:
            arg = r.choice([r.randrange(ndun) if ndun else 0, r.randrange(ndun) if ndun else 0, 0, 0xFFFFFFFF])
            x = r.random()
            if region in CLASSED and x < 0.3:
                arg = r.choice(CLASSED[region])
            elif region in TOWERS and x > 0.75:
                arg = r.choice(TOWERS[region])
            if arg == 0xFFFFFFFF and dungeon_ids and r.random() < 0.8:
                # a dungeon the world's id names
                wid = r.choice(dungeon_ids)
            key = wid if arg == 0xFFFFFFFF else arg
            if key is not None and key not in classes:
                # the dungeon's world class as 1E0C6 / 1E1F1 read it
                snap.restore()
                try:
                    if arg == 0xFFFFFFFF:
                        e.call(0x1e1f1, eax=0x196a88, edx=wid)
                    else:
                        e.call(0x1e0c6, eax=0x196a88, edx=arg)
                    o = e.u32(0x196a88 + 0xc)
                    classes[key] = (e.u32(o + 0x1f) >> 16, e.u32(o + 7), e.u32(o + 0xf))
                except (emu.Fault, emu.Hang, emu.GameExit):
                    classes[key] = None
            if classes.get(key):
                info['dclass'], info['corner'] = classes[key][0], classes[key][1:]
        snap.restore()
        e.write(0, bytes(0x100))
        e.write(SCRATCH, bytes(0x40000))
        calls.clear()
        rets.clear()
        lt_calls[0] = 0
        steps = setup(e, op, info)
        objs = build(e, steps)
        if op == 'town':
            loc = e.u32(0x196a9c) + 0x11 * arg
            e.w32(0x196a80, loc)
            steps.append(['w', '196a80', '%x' % loc])
            # the player in or out of the town's rectangle: inside, or on
            # 8661C's edges (the corner, the far side at size x 1000h)
            x, z, wd, ht, _ = corners[arg]
            if r.random() < 0.85:
                def at(size):
                    far = size << 12
                    return r.choice([0, 1, far - 1, far, far + 1, -1] + [r.randrange(1, max(far, 2))] * 8)
                x, z = (x + at(wd)) & 0xFFFFFFFF, (z + at(ht)) & 0xFFFFFFFF
            else:
                x, z = r.getrandbits(25), r.getrandbits(24)
            pe = e.u32(0x195aa4)
            e.w32(pe + 7, x)
            e.w32(pe + 0xf, z)
            steps.append(['w', '%x' % (pe + 7), '%x' % x])
            steps.append(['w', '%x' % (pe + 0xf), '%x' % z])
            fn = 0x86b0b
        else:
            if wid is not None:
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
