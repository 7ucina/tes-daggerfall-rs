"""Entering and leaving areas (maplogic.c, tests/enter.rs): leaving the
area 86D37 (with 8EB52, 8EAF1/8EAA7, 92280, 4105A, 279B9, 64301 run for
real), leaving the region's 86314, re-placing the player 866B4, moving
into a location 876AD, the door check 86F50 and its lock 135E6 - on a
pool-backed world (harness/poolworld.py) restored before each case.

Each case builds its world from steps written in the line (both sides
run them in order):
  p S            the player object (poolworld.player, block S bytes)
  c P S K ID     a child of object P (index: 0 the world, then each made)
                 of S bytes, kind byte K, id ID (+1Fh)
  l A B          object A's partner link (+33h) to object B
  w/h/b AT V     a dword/word/byte at AT
  o AT I OFF     the address of object I plus OFF at AT
  f AT SEED N    N bytes of fill(SEED) at AT
  v AT N V       N bytes of V at AT
  a AT N         a heap block of N bytes (A00AF, maplogic.c line 1) at AT
  T R C          POLITIC and CLIMATE tables of region R, climate C
The hooks' answers (C2D81, 41347, 342E3, 14B45B) come with the op.

Unported callees are stubbed and logged: C2FF5, 69D36, C2D81, 4A6B5 (a
TEXT.RSC record), C3FCB, C3A60 (XnGine: a terrain quarter redone),
7CBA1, 3F09F, 69938, 70370, 41347, 40C87, 342E3, 138E4, 9A6D0, 76CF7,
the item makers 60430/6077F/5F75B, XnGine 14B45B, 1DF7F (loading a
region's tables), the fatal box ("X"), and the callees of 86B0B/86794
that gen_arrive stubs (1EC32, 35D6D, 287BD, 410D7, CE6E2, CD33A, 135E39,
4083A, C7FD9, 25BDD). The area's kept state 7FA4B, a house's front door
87281, the sky 88A68 and the dungeon's automap load 28C72 run for real
(src/keep.rs), and so do the terrain quarters 88732 with 88281 (on two
filled 100h x 100h maps), a town entered 86B0B and a dungeon loaded
86794 (src/arrive.rs). In the synthetic cases region and climate come
from synthetic POLITIC and CLIMATE tables (one run a row), and the
answers 86B0B's and 86794's callees give are FIXED.

After the synthetic cases, region-backed ones (their own stream; a
'region R' line starts each session, harness/regionworld.py with
POLITIC/CLIMATE loaded): 866B4 with the player in or near a real
location and C2D81 naming it, and 876AD into a real town, building or
dungeon - so 86B0B and 86794 run on real locations. Their lines carry
all eight answers (C2D81, 41347, 342E3, 14B45B, 9A6D0, 4083A, C7FD9,
25BDD's base).

Line: case K | steps | op args | calls | result | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402
from regionworld import RegionWorld  # noqa: E402
import entercase  # noqa: E402

SCRATCH = 0x3C0000          # synthetic tables and records (0x18000 bytes)
POLITIC, CLIMATE = 0x3C0000, 0x3C1000
LOCS = 0x3C2000             # the location table
LOCREC = 0x3C4000           # the location's map record (30h) and its
BUILDINGS = 0x3C4100        # building records (1Ah each)
SPOT_REC = 0x3C5000         # [195A98]'s record
COPYBUF = 0x3C8000          # [195C44] (the automap copy: 2804h bytes)
TERRAIN = (0x600000, 0x620000)  # XnGine's two terrain maps (C28BC, C28C0)

# which part this run prints: the synthetic cases and aim block 5
# ('synthetic', tests/vectors/enter.txt), or the region-backed blocks
# and aims 2-4 ('region', enterregion.txt - harness/gen_enterregion.py
# sets it); regen_check runs the two in parallel
PART = globals().get('PART', 'synthetic')

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500

calls = []
rets = {}


def ret_of(a):
    # 41347 runs for real: its lines of sight 23C72 answer what was drawn
    # for it
    return lambda: rets.get(0x41347 if a == 0x23c72 else a, 0)


lt_calls = [0]


def light_level():
    """XnGine 25BDD's answer (as gen_arrive's): the base plus 7 per call
    and 1 per 100h calls."""
    v = (rets.get(0x25bdd, 0) + 7 * lt_calls[0] + (lt_calls[0] >> 8)) & 0xFF
    lt_calls[0] += 1
    return v


def stubs(e):
    for a, tag, regs in entercase.STUBS:
        e.record(a, tag, calls, regs=regs)
    for a, tag, regs in entercase.ANSWERED:
        e.record(a, tag, calls, regs=regs, ret=ret_of(a))
    e.record(0x25bdd, 'LT', calls, regs=('eax',), ret=light_level)
    e.fatal_box('X', calls, regs=())


# the answers the synthetic cases give 86B0B's and 86794's callees
FIXED = {0x9a6d0: 1, 0x4083a: 1, 0xc7fd9: 0x1234, 0x25bdd: 0}
stubs(e)


def tables(reg, clim):
    """POLITIC and CLIMATE with one run a row."""
    for base, v in ((POLITIC, reg), (CLIMATE, clim)):
        e.write(base, b''.join((2000).to_bytes(4, 'little') for _ in range(500)) + bytes([0xff, 0x7f, v]))
    e.w32(0x196b00, POLITIC)
    e.w32(0x196b04, CLIMATE)


def build(steps):
    return entercase.build(pw, steps, tables)


def setup(steps):
    """A world for the case: the player and its items, the entity, the
    area's objects and people, the tables and records."""
    def st(*xs):
        steps.append([xs[0]] + ['%x' % (x & 0xFFFFFFFF) for x in xs[1:]])

    st('p', 0x300)
    n = 2
    # the player's items: some of class 100 already
    for _ in range(r.randrange(4)):
        st('c', 1, 0x6b, r.choice([2, 2, 3]), r.choice([100 << 16 | r.randrange(10000, 10010),
                                                          r.getrandbits(16) << 16 | r.getrandbits(16)]))
        n += 1
    # the area's objects: of the world's class, of others; links
    wid = r.choice([5, 7, 0x2a]) << 16 | r.getrandbits(16)
    area_objs = []
    for _ in range(r.randrange(6)):
        cls = r.choice([wid >> 16, wid >> 16, 9])
        st('c', r.choice([0] + area_objs), 0x50, r.randrange(4), cls << 16 | r.getrandbits(16))
        area_objs.append(n)
        n += 1
    if area_objs and r.random() < 0.5:
        a, b = r.choice(area_objs), r.choice(area_objs)
        st('l', a, b)
    # the entity, somewhere in the world
    st('c', r.choice([0] + area_objs), 0x60, 1, 0x30001)
    ent = n
    n += 1
    st('o', 0x195aa4, ent, 0)
    # people (trees)
    people = r.randrange(5)
    for i in range(people):
        st('c', 0, 0x40, 4, 0x80000 + i)
        st('c', n, 0x20, 2, 0x80100 + i)
        st('o', 0x199670 + 4 * i, n, 0)
        n += 2
    st('w', 0x1996f4, people)
    # the world: its location, id, link
    if area_objs and r.random() < 0.4:
        st('l', 0, r.choice(area_objs))
    # quest root
    st('w', 0x1959a8, 0)
    # tables and records
    st('w', 0x195bdc, LOCREC)
    st('f', LOCREC, r.getrandbits(32), 0x30)
    st('w', LOCREC + 0x2b, BUILDINGS)
    st('h', LOCREC + 0x29, 8)
    st('b', LOCREC + 0x22, r.choice([0, 1]))
    st('f', BUILDINGS, r.getrandbits(32), 0x1a * 8)
    st('w', 0x195a98, SPOT_REC)
    st('w', 0x195c44, COPYBUF)
    st('b', 0x1789fa, r.choice([0, 1, 2, 3, 3]))
    st('w', 0x187f28, r.choice([0, wid - 0x10000, r.getrandbits(32)]))
    st('w', 0x1a94c4, r.choice([0xFFFFFFFF, 0x12345, 0]))
    st('b', 0x196289, r.choice([0, 0, 0, 1]))
    if r.random() < 0.5:
        st('a', 0x196da4, 0x100)
    else:
        st('w', 0x196da4, r.choice([0, 0x97979797]))
    st('w', 0x196da0, 0)
    for at in (0x196a8c + 4, 0x196a8c + 8):
        if r.random() < 0.3:
            st('a', at, 0x40)
    # the location table: sorted ids
    nloc = r.randrange(1, 12)
    ids = sorted(r.sample(range(0x100, 0x1000), nloc))
    st('w', 0x196a28, nloc)
    st('w', 0x196a9c, LOCS)
    for i, lid in enumerate(ids):
        x, z = r.getrandbits(22) << 3, r.getrandbits(21) << 3
        st('w', LOCS + 0x11 * i, lid | r.getrandbits(12) << 20)
        kind = r.choice([r.randrange(14), r.randrange(32), 0])
        st('w', LOCS + 0x11 * i + 4, x | kind << 25 | r.choice([0, 0, 1]) << 31)
        st('w', LOCS + 0x11 * i + 8, z | r.randrange(1, 16) << 24 | r.randrange(1, 16) << 28)
        st('b', LOCS + 0x11 * i + 0xC, r.choice([0xff, r.randrange(19)]))
    st('w', 0x196a80, r.choice([0, LOCS + 0x11 * r.randrange(nloc)]))
    # XnGine's quarter ids, the ones last set up, the terrain maps
    for i in range(4):
        q = r.choice(ids + [0, 0x12345, ids[0]])
        st('w', 0xc2893 + 4 * i, q)
        st('w', 0x1a94a0 + 4 * i, r.choice([q, q, 0, r.choice(ids)]))
        st('w', 0x1a94b0 + 4 * i, r.choice([0, 0, 1]))
    for i, at in enumerate(TERRAIN):
        st('w', 0xc28bc + 4 * i, at)
        st('f', at, r.getrandbits(32), 0x11000)
    if r.random() < 0.35:
        aim_quarter(st, ids)
    st('b', 0x196268, r.choice([17, 23, 5]))
    return wid, ids, area_objs, ent


def aim_quarter(st, ids):
    """A quarter whose location is new and whose rectangle 88281 meets
    at an edge: a clamp exactly at 7Ch, both clamps at 1 (an edge of 0:
    the division by zero), a low z byte of 0, kinds of 10h and up, and
    the terrain flat and high (the 7Fh cap)."""
    q, i = r.randrange(4), r.randrange(len(ids))
    st('w', 0xc2893 + 4 * q, ids[i])
    st('w', 0x1a94a0 + 4 * q, 0)
    kind = r.choice([0, 0, 4, 0x10, 0x11, 0x1f, r.randrange(32)])
    inset = 1 if kind & 0x1f == 0 else 2
    w, h = r.randrange(1, 16), r.randrange(1, 16)
    wide, high = (w - inset) * 16 + 8, (h - inset) * 16 + 8
    mode = r.choice(['eqx', 'eqz', 'div0', 'both'])
    xi = r.randrange(0x80)
    zi = r.randrange(1, 0x81)
    if mode in ('eqx', 'both') and 0 <= 0x7c - wide < 0x80:
        xi = 0x7c - wide
    if mode in ('eqz', 'both') and 0 < 0x7c - high <= 0x80:
        zi = 0x7c - high
    if mode == 'div0':
        xi = zi = 0x7b
    add = 0x600 if inset == 1 else 0xe00
    x = ((xi << 8) + r.randrange(256) - add + (r.getrandbits(10) << 15)) & 0x1ffffff
    c = (h << 12) - 0x601 if inset == 1 else ((h - 1) << 12) + 0x1ff
    lb = r.choice([0, 0, r.randrange(256)])
    z = ((((0x80 - zi) & 0x7f) << 8) + lb - c + (r.getrandbits(9) << 15)) & 0xffffff
    at = LOCS + 0x11 * i
    st('w', at + 4, x | kind << 25)
    st('w', at + 8, z | w << 24 | h << 28)
    if r.random() < 0.5:
        st('v', TERRAIN[0], 0x10000, r.choice([0xff, 0x7f, 0x7e, 0xfe]))


def world_step(steps, wid, here):
    """The world's id and location (after the steps that made it)."""
    steps.append(['w', '%x' % (e.u32(0x195ac4) + 0x1f), '%x' % wid])
    steps.append(['h', '%x' % (e.u32(0x195ac4) + 0x1b), '%x' % here])


def digests():
    return '%s %08x %08x %08x' % (pw.digests(), fnv(e.read(SCRATCH, 0x6000)), fnv(e.read(0, 0x100)),
                                  fnv(e.read(TERRAIN[0], 0x40000)))


def case(k, r, quest=False):
    pw.restore()
    e.write(0, bytes(0x100))
    e.write(TERRAIN[0], bytes(0x40000))
    # (a runaway recursion in the previous case can write its stack over
    # the synthetic tables)
    e.write(SCRATCH, bytes(0x18000))
    calls.clear()
    rets.clear()
    rets.update(FIXED)
    lt_calls[0] = 0
    steps = []
    wid, ids, area_objs, ent = setup(steps)
    here = r.choice([0xFFFF, r.randrange(12), 3])
    world_step(steps, wid, here)
    steps.append(['T', '%x' % r.choice([17, 23, 5]), '%x' % r.choice([0xe0, 0xe2, 0xdf])])
    objs = build(steps)
    # the entity's position: in a location or not
    within = None
    if ids and r.random() < 0.6:
        i = within = r.randrange(len(ids))
        x = e.u32(0x3C2000 + 0x11 * i + 4) & 0x1FFFFFF
        z = e.u32(0x3C2000 + 0x11 * i + 8) & 0xFFFFFF
        pos = (x + r.randrange(0x1000), z + r.randrange(0x1000))
    else:
        pos = (r.getrandbits(25), r.getrandbits(24))
    rets[0xc2d81] = r.choice(ids + [0x12345, 0xFFFFFFFF])
    if within is not None and r.random() < 0.6:
        # the location under the player is the one it stands in
        rets[0xc2d81] = ids[within]
    rets[0x41347] = r.choice([0, 0, 1])
    rets[0x342e3] = r.choice([0, 1])
    rets[0x14b45b] = r.getrandbits(16)
    op = r.choice(['leave', 'leave', 'region', 'repos', 'relocate', 'relocate', 'enter', 'enter', 'enter',
                   'pick'])
    if quest:
        op = 'enter'
    args = []
    if op == 'leave':
        args = [r.choice([here, 0xFFFF, r.randrange(12)])]
    elif op == 'relocate':
        reg = r.choice([e.u8(0x196268), r.choice([17, 23, 5])])
        out = r.choice([1, 2, 3, 0, e.u8(0x1789fa)])
        loc = r.choice([here, r.randrange(len(ids))]) if ids else 0
        args = [reg, out, loc, r.randrange(8)]
    elif op == 'enter':
        b = 0x3C4100 + 0x1a * r.randrange(8)
        args = [b]
    elif op == 'pick':
        b = 0x3C4100 + 0x1a * r.randrange(8)
        args = [b, r.choice([r.randrange(-2, 25), 3, 12, 19, 20]), 0]
    # per-op extras written as steps (both sides)
    extra = []
    pe = e.u32(0x195aa4)
    extra.append(['w', '%x' % (pe + 7), '%x' % pos[0]])
    extra.append(['w', '%x' % (pe + 0xf), '%x' % pos[1]])
    pl = e.u32(0x195be0)
    extra.append(['f', '%x' % (pl + 0x60), '%x' % r.getrandbits(32), '%x' % 0x1c0])
    extra.append(['b', '%x' % (pl + 0x89), '%x' % r.choice([0, 0x40, 0x41])])
    extra.append(['h', '%x' % (pl + 0xeb), '%x' % r.choice([r.randrange(100), 0x30])])
    extra.append(['h', '%x' % (pl + 0xfd), '%x' % (r.randrange(-20, 120) & 0xFFFF)])
    extra.append(['b', '%x' % 0x196276, '%x' % r.choice([2, 2, 0])])
    extra.append(['b', '%x' % 0x196280, '%x' % r.choice([0, 1])])
    extra.append(['b', '%x' % 0x1962a3, '%x' % r.choice([0, 1])])
    if op in ('enter', 'pick'):
        b = args[0]
        extra.append(['b', '%x' % (b + 0x18), '%x' % r.choice([0x18, 0x11, 0x13, 0x15, 5, 2, 0x10, 0x14])])
        extra.append(['b', '%x' % (b + 0xf), '%x' % r.choice([0, 0x10, 0x12])])
        extra.append(['h', '%x' % (b + 0x12), '%x' % r.choice([0x6c, 0x2a, 0x29, 0x10])])
        extra.append(['b', '%x' % (b + 8), '%x' % r.choice([0, 3, 9, 10, 0x30])])
        if r.random() < 0.15:
            extra.append(['w', '%x' % (b + 0x14), '%x' % e.u32(pl + 0x74)])
        elif area_objs and r.random() < 0.6:
            extra.append(['w', '%x' % (b + 0x14), '%x' % e.u32(objs[r.choice(area_objs)] + 0x1f)])
        if op == 'enter' and (quest or r.random() < 0.5):
            # breaking in: none of the ways in that come first
            extra.append(['b', '%x' % (b + 0x18), '%x' % r.choice([0x15, 0x16, 0x13])])
            extra.append(['b', '%x' % (b + 0xf), '0'])
            extra.append(['h', '%x' % (b + 0x12), '10'])
            extra.append(['b', '%x' % (b + 8), '%x' % r.choice([0, 3, 9])])
            extra.append(['b', '%x' % (pl + 0x89), '%x' % r.choice([0, 1])])
            extra.append(['b', '196289', '0'])
            extra.append(['b', '196276', '2'])
            extra.append(['b', '196280', '%x' % r.choice([0, 0, 1])])
            extra.append(['h', '%x' % (pl + 0xeb), '%x' % r.choice([r.randrange(30, 100), 0x60])])
            rets[0x342e3] = 0
            rets[0x41347] = r.choice([0, 1])
        if quest:
            # the building's id, and a quest keeping it (or not)
            bid = r.getrandbits(32)
            extra.append(['w', '%x' % (b + 0x14), '%x' % bid])
            blk = QUEST + 0x47
            npeople, nplaces = r.choice([0, 1, 2]), r.choice([0, 1, 2])
            extra += [['w', '195a00', '%x' % QROOT], ['w', '%x' % (QROOT + 0x3f), '%x' % QUEST],
                      ['b', '%x' % QUEST, '%x' % r.choice([0xe, 0xe, 0xe, 0xd])],
                      ['h', '%x' % (blk + 0x24 + 8), '200'], ['h', '%x' % (blk + 0x18), '%x' % npeople],
                      ['h', '%x' % (blk + 0x24 + 6), '300'], ['h', '%x' % (blk + 0x16), '%x' % nplaces]]
            for j in range(npeople):
                rec = blk + 0x200 + 0x18 * j
                who = QPERSON + 0x80 * j
                extra += [['b', '%x' % (rec + 2), '%x' % r.choice([0, 0x40, 0x41])],
                          ['w', '%x' % (rec + 0x10), '%x' % r.choice([who, who, 0])],
                          ['w', '%x' % (who + 0x5b), '%x' % r.choice([bid, bid, bid ^ 1])]]
            for j in range(nplaces):
                rec = blk + 0x300 + 0x14 * j
                at = QPLACE + 0x100 * j
                extra += [['h', '%x' % (rec + 2), '%x' % r.choice([0, 0x4000, 0x4001])],
                          ['w', '%x' % (rec + 0xc), '%x' % at],
                          ['w', '%x' % (at + 0x47 + 0x14), '%x' % r.choice([bid, bid, bid ^ 1])]]
        if op == 'pick':
            args[2] = r.choice([pe, e.u32(0x195ac4)])
            extra.append(['h', '%x' % (args[2] + 0x19), '%x' % r.choice([0, e.u16(pl + 0xeb), 0x30])])
    build(extra)
    steps += extra
    head = 'case %x | %s | %s %s' % (k, ' '.join(':'.join(s) for s in steps), op,
                                     ' '.join('%x' % (a & 0xFFFFFFFF) for a in args))
    rets_s = ' '.join('%x' % (rets[a] & 0xFFFFFFFF) for a in (0xc2d81, 0x41347, 0x342e3, 0x14b45b))
    fn = {'leave': 0x86d37, 'region': 0x86314, 'repos': 0x866b4, 'relocate': 0x876ad, 'enter': 0x86f50,
          'pick': 0x135e6}[op]
    regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), [a & 0xFFFFFFFF for a in args]))
    try:
        res = '%x' % e.call(fn, **regs)
        if op not in ('enter', 'pick'):
            res = '-'
    except emu.Fault as x:
        # an invalid instruction: the original ran on through unrelated code
        # (a smashed return) - 'garbage', compared on the result only
        res = 'garbage' if 'Invalid instruction' in str(x) else 'fault'
        if os.environ.get('WHY'):
            sys.stderr.write('%s %s\n' % (op, x))
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    print('%s %s | %s | %s | %s' % (head, rets_s, ' ; '.join(calls) or '-', res,
                                    digests() if res not in ('hang', 'garbage') else '-'))



if PART == 'synthetic':
    for k in range(count):
        case(k, r)


if PART == 'region':
    # ---------------------------------------------------------------------
    # Region-backed cases (after the synthetic ones, from their own stream):
    # 866B4 and 876AD on a real region (harness/regionworld.py), so 86B0B (a
    # town entered) and 86794 (a dungeon loaded) run for real from them. A
    # 'region R' line starts each region's session.
    R_TERRAIN, R_WORK, R_ANSWERED = entercase.R_TERRAIN, entercase.R_WORK, entercase.R_ANSWERED


    def r_setup(rr, rw, op, loc_rec):
        return entercase.r_setup(rr, e, op, loc_rec)


    def r_digests(rw):
        return entercase.r_digests(rw)


    k = count
    rr = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
    rcount = int(sys.argv[5]) if len(sys.argv) > 5 else 300
    R_REGIONS = [17, 23, 5]
    for region in R_REGIONS:
        pw.e.close()
        pw = RegionWorld(sys.argv[1], sys.argv[2], region, tables=True)
        e = pw.e
        stubs(e)
        print('region %x | -' % region)
        locs = e.u32(0x196a9c)
        for _ in range(rcount // len(R_REGIONS)):
            op = rr.choice(['repos', 'repos', 'relocate', 'relocate', 'relocate'])
            pw.restore()
            e.write(0, bytes(0x100))
            e.write(R_WORK, bytes(0x40000))
            e.write(R_TERRAIN[0], bytes(0x40000))
            calls.clear()
            rets.clear()
            lt_calls[0] = 0
            li = rr.randrange(pw.locations) if pw.locations else 0
            loc_rec = locs + 0x11 * li if pw.locations else 0
            steps = r_setup(rr, pw, op, loc_rec)
            objs = build(steps)
            args = []
            x0, w = e.u32(loc_rec + 4) & 0x1FFFFFF, e.u32(loc_rec + 8)
            z0 = w & 0xFFFFFF
            wide, high = ((w << 4) & 0xFFFFFFFF) >> 28, w >> 28
            if rr.random() < 0.8:
                pos = (x0 + rr.randrange(max(wide << 12, 1)), z0 + rr.randrange(max(high << 12, 1)))
            else:
                pos = (rr.getrandbits(25), rr.getrandbits(24))
            rets[0xc2d81] = rr.choice([e.u32(loc_rec) & 0xFFFFF] * 4 + [0x12345])
            rets[0x41347] = rr.choice([0, 1])
            rets[0x342e3] = rr.choice([0, 1])
            rets[0x14b45b] = rr.getrandbits(16)
            rets[0x9a6d0] = rr.choice([0] + [1] * 6)
            rets[0x4083a] = rr.choice([0, 1, 1])
            rets[0xc7fd9] = rr.randrange(60000)
            rets[0x25bdd] = rr.randrange(256)
            if op == 'relocate':
                out = rr.choice([1, 1, 3, 3, 3, 2])
                reg = rr.choice([region] * 6 + [rr.choice(R_REGIONS)])
                if out == 3:
                    loc = rr.choice([rr.randrange(pw.dungeons) if pw.dungeons else 0, 0])
                else:
                    loc = li
                args = [reg, out, loc, rr.randrange(8)]
            extra = []
            pe = e.u32(0x195aa4)
            extra.append(['w', '%x' % (pe + 7), '%x' % (pos[0] & 0xFFFFFFFF)])
            extra.append(['w', '%x' % (pe + 0xf), '%x' % (pos[1] & 0xFFFFFFFF)])
            build(extra)
            steps += extra
            head = 'case %x | %s | %s %s' % (k, ' '.join(':'.join(s) for s in steps), op,
                                             ' '.join('%x' % (a & 0xFFFFFFFF) for a in args))
            rets_s = ' '.join('%x' % (rets[a] & 0xFFFFFFFF) for a in R_ANSWERED)
            fn = {'repos': 0x866b4, 'relocate': 0x876ad}[op]
            regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), [a & 0xFFFFFFFF for a in args]))
            try:
                e.call(fn, **regs)
                res = '-'
            except emu.Fault as x:
                # an invalid instruction: the original ran on through unrelated code
                # (a smashed return) - 'garbage', compared on the result only
                res = 'garbage' if 'Invalid instruction' in str(x) else 'fault'
                if os.environ.get('WHY'):
                    sys.stderr.write('%s %s\n' % (op, x))
            except emu.GameExit:
                res = 'exit'
            except emu.Hang:
                res = 'hang'
            print('%s %s | %s | %s | %s' % (head, rets_s, ' ; '.join(calls) or '-', res,
                                            r_digests(pw) if res not in ('hang', 'garbage') else '-'))
            k += 1


    # ---------------------------------------------------------------------
    # Aim 2 (its own stream): a dungeon's door clicked (click.c 7461D, on
    # building.rs's side) on the real region, the world's id one of the
    # region's dungeons: on foot it loads that dungeon (86794(-1)) and its
    # automap (28C72) for real; not on foot it says so. The door is a child
    # of the world (kind 38h, or 2Bh/6 with archive 38h/14Bh), the pick
    # record at D_PICK.
    D_PICK = 0x6c0000
    ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
    dcount = int(sys.argv[6]) if len(sys.argv) > 6 else 90
    for region in R_REGIONS:
        pw.e.close()
        pw = RegionWorld(sys.argv[1], sys.argv[2], region, tables=True)
        e = pw.e
        stubs(e)
        print('region %x | -' % region)
        locs = e.u32(0x196a9c)
        for _ in range(dcount // len(R_REGIONS)):
            pw.restore()
            e.write(0, bytes(0x100))
            e.write(R_WORK, bytes(0x40000))
            e.write(R_TERRAIN[0], bytes(0x40000))
            e.write(D_PICK, bytes(0x10))
            calls.clear()
            rets.clear()
            lt_calls[0] = 0
            li = ra.randrange(pw.locations) if pw.locations else 0
            loc_rec = locs + 0x11 * li if pw.locations else 0
            steps = r_setup(ra, pw, 'relocate', loc_rec)
            # the objects the steps make come first (world, then each p/c)
            door = 1 + sum(1 for x in steps if x[0] in ('p', 'c'))
            extra = []

            def dst(*xs):
                extra.append([xs[0]] + ['%x' % (x & 0xFFFFFFFF) for x in xs[1:]])
            dst('c', 0, 0x60, ra.choice([0x38, 0x38, 0x2b, 6]), ra.getrandbits(32))
            dst('y', door, 2, ra.choice([0x38, 0x38, 0x14b, 0x14b + 0x180]) << 7 | ra.randrange(4))
            dst('o', D_PICK + 4, door, 0)
            dst('o', 0x195dc0, door, 0)
            # on foot (player block +40h, bits 9 and 10 clear) mostly
            dst('y', 1, 0x47 + 0x40, ra.choice([0, 0, 0, 0x200, 0x400]))
            if pw.dungeons:
                dst('w', e.u32(0x195ac4) + 0x1f, ra.choice(pw.dungeon_ids[:pw.dungeons]))
            steps += extra
            build(steps)
            rets[0xc2d81] = 0x12345
            rets[0x41347] = ra.choice([0, 1])
            rets[0x342e3] = ra.choice([0, 1])
            rets[0x14b45b] = ra.getrandbits(16)
            rets[0x9a6d0] = ra.choice([0] + [1] * 8)
            rets[0x4083a] = ra.choice([0, 1, 1])
            rets[0xc7fd9] = ra.randrange(60000)
            rets[0x25bdd] = ra.randrange(256)
            head = 'case %x | %s | door %x' % (k, ' '.join(':'.join(s) for s in steps), D_PICK)
            rets_s = ' '.join('%x' % (rets[a] & 0xFFFFFFFF) for a in R_ANSWERED)
            try:
                res = '%x' % e.call(0x7461d, eax=D_PICK)
            except emu.Fault as x:
                # an invalid instruction: the original ran on through unrelated code
                # (a smashed return) - 'garbage', compared on the result only
                res = 'garbage' if 'Invalid instruction' in str(x) else 'fault'
                if os.environ.get('WHY'):
                    sys.stderr.write('door %s\n' % x)
            except emu.GameExit:
                res = 'exit'
            except emu.Hang:
                res = 'hang'
            print('%s %s | %s | %s | %s' % (head, rets_s, ' ; '.join(calls) or '-', res,
                                            r_digests(pw) if res not in ('hang', 'garbage') else '-'))
            k += 1


    # ---------------------------------------------------------------------
    # Aim 3 (its own stream): block 1's region-backed cases with the block
    # builders run for real (1EC32 a town's blocks, 35D6D each dungeon
    # block - townblock.rs and dungeonblock.rs on the test's side) rather
    # than stubbed, from 866B4 and 876AD. Their XnGine callees are answered
    # as gen_arrive.py's REAL_BLOCKS answers them: 14B45B the ground (the
    # case's base plus 13h per call), CE808 SZ (base plus 101h per call),
    # 85163 MDL (base xor the call count), 135DE4 PIC / 135D00 PD (0 for the
    # first `nils` calls, then the records at PICREC / PICD, filled by the
    # steps), C7F07 OR; the fatal box logs its message. fastobj.py's native
    # allocator and id search keep the big towns in budget (this block's
    # sessions only). A 'realregion R' line starts each region's session;
    # the answers end with the SZ and MDL bases and `nils`.
    import fastobj  # noqa: E402

    PICREC, PICD, SUB = 0x79F100, 0x7A0000, 0x7A1000
    real = {'sz': 0, 'mdl': 0, 'nils': 0, 'n': {}}


    def counted(tag):
        i = real['n'].get(tag, 0)
        real['n'][tag] = i + 1
        return i


    def real_answer(tag):
        def f():
            i = counted(tag)
            if tag == 'Y':
                return (rets.get(0x14b45b, 0) + 0x13 * i) & 0xFFFFFFFF
            if tag == 'SZ':
                return (real['sz'] + 0x101 * i) & 0xFFFFFFFF
            if tag == 'MDL':
                return (real['mdl'] ^ i) & 0xFFFFFFFF
            if i < real['nils']:
                return 0
            return PICREC if tag == 'PIC' else PICD
        return f


    def real_stubs(e):
        for a, tag, regs in entercase.STUBS:
            if a not in (0x1ec32, 0x35d6d):
                e.record(a, tag, calls, regs=regs)
        for a, tag, regs in entercase.ANSWERED:
            e.record(a, tag, calls, regs=regs, ret=real_answer('Y') if a == 0x14b45b else ret_of(a))
        e.record(0x25bdd, 'LT', calls, regs=('eax',), ret=light_level)
        for a, tag, regs in ((0xce808, 'SZ', ('eax',)), (0x85163, 'MDL', ('eax',)),
                             (0x135de4, 'PIC', ('eax', 'edx')), (0x135d00, 'PD', ('eax', 'edx', 'ebx'))):
            e.record(a, tag, calls, regs=regs, ret=real_answer(tag))
        e.record(0xc7f07, 'OR', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
        e.fatal_box('X', calls, regs=('eax',))


    rb = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 3)
    bcount = int(sys.argv[7]) if len(sys.argv) > 7 else 48
    for region in R_REGIONS:
        pw.e.close()
        pw = RegionWorld(sys.argv[1], sys.argv[2], region, tables=True)
        e = pw.e
        real_stubs(e)
        fastobj.install(e)
        print('realregion %x | -' % region)
        locs = e.u32(0x196a9c)
        for _ in range(bcount // len(R_REGIONS)):
            # mostly a move into a town or a dungeon of the region
            op = rb.choice(['repos', 'relocate', 'relocate', 'relocate'])
            pw.restore()
            e.write(0, bytes(0x100))
            e.write(R_WORK, bytes(0x40000))
            e.write(R_TERRAIN[0], bytes(0x40000))
            calls.clear()
            rets.clear()
            lt_calls[0] = 0
            real['n'] = {}
            li = rb.randrange(pw.locations) if pw.locations else 0
            loc_rec = locs + 0x11 * li if pw.locations else 0
            steps = r_setup(rb, pw, op, loc_rec)
            objs = build(steps)
            args = []
            x0, w = e.u32(loc_rec + 4) & 0x1FFFFFF, e.u32(loc_rec + 8)
            z0 = w & 0xFFFFFF
            wide, high = ((w << 4) & 0xFFFFFFFF) >> 28, w >> 28
            pos = (x0 + rb.randrange(max(wide << 12, 1)), z0 + rb.randrange(max(high << 12, 1)))
            rets[0xc2d81] = rb.choice([e.u32(loc_rec) & 0xFFFFF] * 4 + [0x12345])
            rets[0x41347] = rb.choice([0, 1])
            rets[0x342e3] = rb.choice([0, 1])
            rets[0x14b45b] = rb.getrandbits(16)
            rets[0x9a6d0] = rb.choice([0] + [1] * 6)
            rets[0x4083a] = rb.choice([0, 1, 1])
            rets[0xc7fd9] = rb.randrange(60000)
            rets[0x25bdd] = rb.randrange(256)
            if op == 'relocate':
                out = rb.choice([1, 3, 3])
                if out == 3:
                    loc = rb.randrange(pw.dungeons) if pw.dungeons else 0
                else:
                    loc = li
                args = [region, out, loc, rb.randrange(8)]
            real['sz'], real['mdl'] = rb.getrandbits(12), rb.getrandbits(32)
            real['nils'] = rb.choice([0, 0, 0, 1, 2])
            extra = [['f', '%x' % PICREC, '%x' % rb.getrandbits(32), '20'],
                     ['h', '%x' % (PICREC + 6), '%x' % rb.choice([0, 1, 0xfe, 0xff, 0x100, rb.getrandbits(16)])],
                     ['w', '%x' % (PICD + 0xc), '%x' % SUB],
                     ['f', '%x' % SUB, '%x' % rb.getrandbits(32), '40']]
            if rb.random() < 0.3:
                # a builder ends the game (gen_arrive's aim 1): a town's RMB
                # name copied from 1A5B38 ([1A5C26] set), not in BLOCKS.BSA;
                # a dungeon's RDB name formatted ".QDB" (170ABC+7) - 12FCE's
                # box inside the builder, so 86B0B / 86794 stop there
                extra += [['b', '1a5c26', '%x' % rb.choice([1, 0x80])],
                          ['f', '1a5b38', '%x' % rb.getrandbits(32), '10'], ['b', '1a5b48', '0'],
                          ['b', '%x' % (0x170abc + 7), '51']]
            pe = e.u32(0x195aa4)
            extra.append(['w', '%x' % (pe + 7), '%x' % (pos[0] & 0xFFFFFFFF)])
            extra.append(['w', '%x' % (pe + 0xf), '%x' % (pos[1] & 0xFFFFFFFF)])
            build(extra)
            steps += extra
            head = 'case %x | %s | %s %s' % (k, ' '.join(':'.join(s) for s in steps), op,
                                             ' '.join('%x' % (a & 0xFFFFFFFF) for a in args))
            rets_s = ' '.join('%x' % (rets[a] & 0xFFFFFFFF) for a in R_ANSWERED)
            rets_s += ' %x %x %x' % (real['sz'], real['mdl'], real['nils'])
            fn = {'repos': 0x866b4, 'relocate': 0x876ad}[op]
            regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), [a & 0xFFFFFFFF for a in args]))
            try:
                e.call(fn, **regs)
                res = '-'
            except emu.Fault as x:
                # an invalid instruction: the original ran on through unrelated code
                # (a smashed return) - 'garbage', compared on the result only
                res = 'garbage' if 'Invalid instruction' in str(x) else 'fault'
                if os.environ.get('WHY'):
                    sys.stderr.write('%s %s\n' % (op, x))
            except emu.GameExit:
                res = 'exit'
            except emu.Hang:
                res = 'hang'
            print('%s %s | %s | %s | %s' % (head, rets_s, ' ; '.join(calls) or '-', res,
                                            r_digests(pw) if res not in ('hang', 'garbage') else '-'))
            k += 1


    # ---------------------------------------------------------------------
    # Aim 4 (its own stream): aim 2's dungeon door on foot, with the
    # dungeon's automap file present (at%05d.amf of the world id's class,
    # planted by an F step) so 28C72 reads it and marks (28F56), and the
    # object pool filled by a last child of the world sized to leave `gap`
    # bytes of POOL_LEFT: spread so that in some cases the dungeon's load
    # still fits but the automap object (27515, 2800h bytes) doesn't, and
    # the exhausted pool's box (8DB21) ends the game inside load_automap.
    POOL_LEFT = 0x1a9b38
    AMF_NAME = 0x6cf000
    r4 = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 4)
    acount = int(sys.argv[8]) if len(sys.argv) > 8 else 45
    for region in R_REGIONS:
        pw.e.close()
        pw = RegionWorld(sys.argv[1], sys.argv[2], region, tables=True)
        e = pw.e
        stubs(e)
        print('region %x | -' % region)
        locs = e.u32(0x196a9c)
        for _ in range(acount // len(R_REGIONS)):
            if not pw.dungeons:
                break
            pw.restore()
            e.write(0, bytes(0x100))
            e.write(R_WORK, bytes(0x40000))
            e.write(R_TERRAIN[0], bytes(0x40000))
            e.write(D_PICK, bytes(0x10))
            calls.clear()
            rets.clear()
            lt_calls[0] = 0
            li = r4.randrange(pw.locations) if pw.locations else 0
            loc_rec = locs + 0x11 * li if pw.locations else 0
            steps = r_setup(r4, pw, 'relocate', loc_rec)
            door = 1 + sum(1 for x in steps if x[0] in ('p', 'c'))
            did = r4.choice(pw.dungeon_ids[:pw.dungeons])
            extra = []

            def dst(*xs):
                extra.append([xs[0]] + ['%x' % (x & 0xFFFFFFFF) for x in xs[1:]])
            dst('c', 0, 0x60, 0x38, r4.getrandbits(32))
            dst('y', door, 2, 0x38 << 7 | r4.randrange(4))
            dst('o', D_PICK + 4, door, 0)
            dst('o', 0x195dc0, door, 0)
            dst('y', 1, 0x47 + 0x40, 0)
            dst('w', e.u32(0x195ac4) + 0x1f, did)
            extra.append(['S', '%x' % AMF_NAME, ('at%05d.amf' % (did >> 16)).encode().hex() + '00'])
            dst('F', AMF_NAME, r4.getrandbits(32), r4.choice([0x2804, 0x2804, 100]))
            steps += extra
            build(steps)
            # the stubbed builders make the load itself cheap: the automap's
            # 2847h-byte block is what has to fail
            gap = r4.randrange(0x200, 0x3000)
            left = e.u32(POOL_LEFT)
            if left > gap + 0x100:
                fill_step = [['c', '0', '%x' % (left - gap - 0x59), '1', '%x' % r4.getrandbits(32)]]
                build(fill_step)
                steps += fill_step
            rets[0xc2d81] = 0x12345
            rets[0x41347] = r4.choice([0, 1])
            rets[0x342e3] = r4.choice([0, 1])
            rets[0x14b45b] = r4.getrandbits(16)
            rets[0x9a6d0] = r4.choice([0] + [1] * 8)
            rets[0x4083a] = r4.choice([0, 1, 1])
            rets[0xc7fd9] = r4.randrange(60000)
            rets[0x25bdd] = r4.randrange(256)
            head = 'case %x | %s | door %x' % (k, ' '.join(':'.join(s) for s in steps), D_PICK)
            rets_s = ' '.join('%x' % (rets[a] & 0xFFFFFFFF) for a in R_ANSWERED)
            try:
                res = '%x' % e.call(0x7461d, eax=D_PICK)
            except emu.Fault as x:
                # an invalid instruction: the original ran on through unrelated code
                # (a smashed return) - 'garbage', compared on the result only
                res = 'garbage' if 'Invalid instruction' in str(x) else 'fault'
                if os.environ.get('WHY'):
                    sys.stderr.write('door4 %s\n' % x)
            except emu.GameExit:
                res = 'exit'
            except emu.Hang:
                res = 'hang'
            print('%s %s | %s | %s | %s' % (head, rets_s, ' ; '.join(calls) or '-', res,
                                            r_digests(pw) if res not in ('hang', 'garbage') else '-'))
            k += 1


if PART == 'synthetic':
    # ---------------------------------------------------------------------
    # Aim block 5 (own stream, after everything else; a 'synthetic' line
    # goes back to the synthetic world): doors broken into with a quest in
    # the world (the kind-0Eh objects under [195A00]) whose people or places
    # do or don't keep the building, so 86F50's 342E3 finds its keeper and
    # the flag [1962A3] it leaves decides.
    QROOT, QUEST, QPERSON, QPLACE = 0x3D0000, 0x3D0100, 0x3D1000, 0x3D1100
    print('synthetic')
    # a fresh synthetic session, set up as the first one (the region blocks
    # closed it and rebound pw and e)
    pw.e.close()
    pw = PoolWorld(sys.argv[1], sys.argv[2])
    e = pw.e
    stubs(e)
    rq = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 5)
    for j in range(200):
        case(count + 0x10000 + j, rq, quest=True)
