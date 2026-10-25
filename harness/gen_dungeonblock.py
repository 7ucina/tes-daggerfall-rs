"""A dungeon's blocks (src/dungeonblock.rs, tests/dungeonblock.rs): fs2df.c
35D6D with 36233, 367E5, 361B7, 369A0, 36A41, 36AA7, 36C6F, 36DC9, 36F18
and XnGine's 135E90 - on regionworld's session (a real region loaded,
MAPS.BSA open, the object system started), restored before each case.

Each case first reads dungeon D of the region's list as 86794 does (1E0C6
into 196A88, its object and block copied over the world and [195BDC]) and
opens BLOCKS.BSA ([196AA0]); then
  block D I      35D6D(19676C + 4 I)
  blocks D I N   35D6D for blocks I .. I+N-1 in turn (the action records'
                 count carries on from one to the next)
Steps (after the read, before the call): w/h/b AT V, f AT SEED N (fill
bytes), P SEED (135D00's answers: 16 picture records at PICS, 20h apart,
each +0Ch pointing to its 40h-byte part at SUB, SUB filled from SEED).

Set every case: XnGine's texture cache (133F6C, 400h; 134BFA, 8 bytes)
filled, so 135E90's clearing shows.

Stubbed (answers): 135D00 PIC (0 for the case's first K calls, else
PICS + 20h x ((file x 31 + frame) & 15)), 135E39 TW, C7F07 OR, and the
fatal box X. The calls go into the line as their count and FNV digest.

The object system's pool allocator and find-by-id run natively
(harness/fastobj.py): same results, half the time.

Line: case K | op args | steps | K | ncalls digest | result | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import bound  # noqa: E402
import fastobj  # noqa: E402
from fill import fill, fnv  # noqa: E402
from regionworld import RegionWorld  # noqa: E402

BLOCK = 0x630000            # [195BDC] (the location's block copy)
PICS, SUB = 0x620000, 0x621000
WORK = (0x600000, 0x10000)  # [195C44] (the RDB; 361B7 patches it)
CACHE = (0x133F6C, 0x400)
CACHE_WORDS = (0x134BFA, 8)
NAME = 0x3F0000
CURRENT = 0x196a88

exe, game = sys.argv[1], sys.argv[2]
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 400
REGIONS = [17, 23, 5, 26]
# dungeons with a tower block (gen_arrive's TOWERS)
TOWERS = {17: [227], 23: [17], 26: [2, 35], 5: [10, 114, 130]}

calls = []
st = {'nils': 0, 'n': 0}


def pic(uc=None):
    e = st['e']
    a, d = e.reg('eax'), e.reg('edx')
    i = st['n']
    st['n'] += 1
    v = 0 if i < st['nils'] else PICS + 0x20 * ((a * 31 + d) & 15)
    return v & 0xFFFFFFFF


def session(region):
    rw = RegionWorld(exe, game, region)
    e = rw.e
    st['e'] = e
    e.record(0x135d00, 'PIC', calls, regs=('eax', 'edx', 'ebx'), ret=pic)
    e.record(0x135e39, 'TW', calls, regs=())
    e.record(0xc7f07, 'OR', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
    e.fatal_box('X', calls, regs=('eax',))
    fastobj.install(e)
    # 36AA7's chain goes round for ever on a record of another type (the
    # link kept) or a cycle of links; the port gives up at the first link
    # met twice at the loop's top - here too (36B43, the link [EBP-18h]),
    # a fresh set for each chain (36AA7's entry)
    bound.revisit(e, 0x36b43, lambda e: e.u32(e.reg('ebp') - 0x18), reset_at=0x36aa7)
    return rw


def read_dungeon(e, dn):
    """1E0C6 and 86794's copies, BLOCKS.BSA opened; the block count."""
    e.call(0x1e0c6, eax=CURRENT, edx=dn)
    o, b = e.u32(CURRENT + 0xc), e.u32(CURRENT + 0x10)
    e.write(e.u32(0x195ac4), e.read(o, 0x37))
    e.w32(0x195bdc, BLOCK)
    e.write(BLOCK, e.read(b, 0x30))
    e.write(NAME, b'BLOCKS.BSA\0')
    e.w32(0x196aa0, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    return e.u8(0x196ab3)


def build(e, steps):
    for s in steps:
        k = s[0]
        a = [int(x, 16) for x in s[1:]]
        if k == 'w':
            e.w32(a[0], a[1])
        elif k == 'h':
            e.w16(a[0], a[1])
        elif k == 'b':
            e.w8(a[0], a[1])
        elif k == 'f':
            e.write(a[0], bytes(fill(a[1], a[2])))
        elif k == 'P':
            for i in range(16):
                e.w32(PICS + 0x20 * i + 0xc, SUB + 0x40 * i)
            e.write(SUB, bytes(fill(a[0], 0x400)))


def common_steps(steps):
    steps.append(['f', '%x' % CACHE[0], '%x' % r.getrandbits(32), '%x' % CACHE[1]])
    steps.append(['f', '%x' % CACHE_WORDS[0], '%x' % r.getrandbits(32), '8'])
    steps.append(['P', '%x' % r.getrandbits(32)])


def digests(rw):
    e = rw.e
    return '%s %08x %08x %08x' % (rw.digests(), fnv(e.read(*WORK)), fnv(e.read(*CACHE) + e.read(*CACHE_WORDS)),
                                  fnv(e.read(0, 0x100)))


def run(rw, k, op, args, steps):
    e = rw.e
    calls.clear()
    st['n'] = 0
    st['nils'] = r.choice([0, 0, 0, 1, 2])
    build(e, steps)
    head = 'case %x | %s %s | %s | %x' % (k, op, ' '.join('%x' % a for a in args),
                                         ' '.join(':'.join(s) for s in steps) or '-', st['nils'])
    try:
        if op == 'block':
            e.call(0x35d6d, eax=0x19676c + 4 * args[1], budget=1_000_000_000)
        elif op == 'list':
            # 36233 then 367E5 on a synthetic record list (aim block 2)
            parent = e.call(0x8dce3, eax=e.u32(0x195ac4), edx=0, ebx=0)
            e.call(0x36233, eax=parent, edx=WORK[0] + args[1], ebx=args[2], budget=1_000_000)
            e.call(0x367e5, eax=parent, edx=WORK[0] + args[1], ebx=args[2], budget=1_000_000)
        else:
            for i in range(args[1], args[1] + args[2]):
                e.call(0x35d6d, eax=0x19676c + 4 * i, budget=1_000_000_000)
        res = '-'
    except emu.Fault as x:
        res = 'fault'
        if os.environ.get('LOG'):
            sys.stderr.write('fault %s\n' % x)
    except emu.GameExit:
        res = 'exit'
    except emu.Hang as x:
        res = 'hang'
        if os.environ.get('LOG'):
            sys.stderr.write('hang %s\n' % x)
    except emu.Bound:
        res = 'bound'  # where the port gives up: compared like a fault line
    log = ' ; '.join(calls)
    if os.environ.get('LOG'):
        sys.stderr.write('%x %s %s %s: %s\n' % (k, op, args, res, log[:300]))
    print('%s | %x %08x | %s | %s' % (head, len(calls), fnv(log.encode()), res,
                                       digests(rw) if res != 'hang' else '-'))


def pick_dungeon(rw, region):
    if region in TOWERS and r.random() < 0.25:
        return r.choice(TOWERS[region])
    return r.randrange(rw.dungeons)


k = 0
per = count // len(REGIONS)
for region in REGIONS:
    rw = session(region)
    print('region %x | -' % region)
    for _ in range(per):
        rw.restore()
        e = rw.e
        # outside the snapshot: low memory and the work buffer
        e.write(0, bytes(0x100))
        e.write(WORK[0], bytes(WORK[1]))
        dn = pick_dungeon(rw, region)
        nb = read_dungeon(e, dn)
        steps = []
        common_steps(steps)
        if nb == 0:
            continue
        if r.random() < 0.8:
            op, args = 'block', [dn, r.randrange(nb)]
        else:
            i = r.randrange(nb)
            op, args = 'blocks', [dn, i, min(nb - i, r.choice([2, 2, 3]))]
        run(rw, k, op, args, steps)
        k += 1
    rw.e.close()


def w_(steps, k, at, v):
    steps.append([k, '%x' % at, '%x' % (v & 0xFFFFFFFF)])


# RDBs holding what the region's dungeons rarely reach (scanned from
# BLOCKS.BSA): people (S...), the 6392h 'F' 416Bh flat (S161), start
# markers and empty quarters (M...), 2BFh/2C0h models and every marker
# kind (N...), doors 226h (B...), the one number of 200h or more (S999)
NAMED = [('S', n) for n in (20, 40, 41, 70, 80, 81, 160, 180, 205)] + [('S', 161)] * 3 + \
    [('M', n) for n in range(9)] + [('N', n) for n in (0, 1, 2, 3, 14, 15, 21, 37, 63)] + \
    [('B', n) for n in (0, 1, 2)] + [('S', 999)] * 3
LETTERS = 'NWLSBM'


def actions_area(steps):
    """The action records filled (so a short clear shows) and their count
    not 0."""
    steps.append(['f', '199d78', '%x' % r.getrandbits(32), '1000'])
    w_(steps, 'w', 0x1a3a78, r.choice([0, 0, 1, 5, 0x20]))


def aim1(rw):
    """Aim block 1: 35D6D on chosen RDBs (the block record's letter and
    number rewritten), the record's place at the corner or not, its flag
    4 set or not; a letter past NWLSBM or a number not in BLOCKS.BSA (the
    fatal box, sometimes with an error already reported)."""
    e = rw.e
    dn = r.randrange(rw.dungeons)
    nb = read_dungeon(e, dn)
    steps = []
    common_steps(steps)
    actions_area(steps)
    i = r.randrange(max(nb, 1))
    at = 0x19676c + 4 * i
    x = r.random()
    if x < 0.08:
        word = r.choice([6, 7]) << 11 | r.randrange(0x400)
    elif x < 0.14:
        word = r.randrange(6) << 11 | r.choice([998, 0x3ff, 0x1ff])
    else:
        letter, num = r.choice(NAMED)
        word = LETTERS.index(letter) << 11 | num
    # bit 10 (the byte at +3's bit 2) makes the start marker; 14 and 15
    # are not read
    w_(steps, 'h', at + 2, word | r.choice([0, 0x400, 0x400, 0xc000, 0xc400]))
    if r.random() < 0.5:
        w_(steps, 'b', at, r.choice([0, 0, 1, 0xff, 0x80]))
        w_(steps, 'b', at + 1, r.choice([0, 0, 1, 0xff, 0x7f]))
    w_(steps, 'b', 0x1962aa, r.choice([0, 0, 0, 0, 1]))
    return 'block', [dn, i], steps


def aim2(rw, extra=False):
    """Aim block 2: 36233 and 367E5 directly on a synthetic record list in
    the work buffer (the RDB's model list at +14h, an action-data list at
    +233Ch, records at +3000h, their resources at +5000h, action records
    at +7000h): what the shipped RDBs never hold - type bytes with high
    bits, action offsets of 0, a list ending in a link of 0, flags and
    colours with the sign bit, marker frames over 1Fh, picture frames of
    40h on, lights and unknown types in chains, more than 200h objects
    made. With `extra` (aim block 3): links of 1, stale entries past the
    count in the list of objects made (offsets with high bits too), and
    people of faction 0 (845F1 gives them the region's)."""
    e = rw.e
    dn = r.randrange(rw.dungeons)
    read_dungeon(e, dn)
    steps = []
    common_steps(steps)
    actions_area(steps)
    B = WORK[0]
    w_(steps, 'w', B + 4, r.choice([2, 4, 8]))
    for i in range(8):
        mid = r.choice([b'703', b'704', b'550', b'123', b'000', b'999', b'7a3'])
        look = r.choice([b'01', b'99', b'0x', b'  '])
        for j, ch in enumerate(mid + look + b'XYZ'):
            w_(steps, 'b', B + 0x14 + 8 * i + j, ch)
    # the action-data list 361B7 walks
    w_(steps, 'w', B + 0x233c, 0x2400)
    ne = r.randrange(1, 5)
    for i in range(ne):
        p = B + 0x2400 + 0x10 * i
        w_(steps, 'w', p, 0x2400 + 0x10 * (i + 1))
        w_(steps, 'h', p + 4, 0 if i == ne - 1 else r.choice([1, 0x100, 0x8000, 0xffff]))
        # an action of its own, ending (shared actions would make cycles:
        # the original then writes action records forever)
        w_(steps, 'w', p + 6, r.choice([0x7800 + 0x10 * i, 0xffffffff]))
        q = B + 0x7800 + 0x10 * i
        steps.append(['f', '%x' % q, '%x' % r.getrandbits(32), '10'])
        w_(steps, 'w', q + 5, r.choice([0xffffffff, 0]))
        w_(steps, 'b', q + 9, r.choice([0, 1, 2, 3, 7, 8, 9]))
        w_(steps, 'h', p + 0xa, r.choice([0, 0x10, 0x100, 0x8010, r.getrandbits(16)]))
        w_(steps, 'b', p + 0xc, r.getrandbits(8))
    n = r.randrange(1, 12)

    def rec(j):
        return 0x3000 + 0x20 * j

    def res(j):
        return 0x5000 + 0x20 * j

    def link(i):
        # forward only (no cycles): a later record, or an end
        return r.choice([rec(j) for j in range(i + 1, n)] + [0xffffffff, 0xffffffff, 0] + ([1] if extra else []))
    for i in range(n):
        p = B + rec(i)
        w_(steps, 'w', p, rec(i + 1) if i < n - 1 else r.choice([0xffffffff, 0, 0xfffffff0]))
        for o in (8, 0xc, 0x10):
            w_(steps, 'w', p + o, r.choice([r.getrandbits(16), -r.getrandbits(16)]))
        # types 1..3 (0x43, 0x83: high bits, read as 3); 0x21, 0 and 4
        # are no type - not first: the original's object there is a stack
        # slot earlier calls left (later ones repeat the record before)
        ty = r.choice([1, 1, 2, 2, 3, 3, 3, 3, 0x43, 0x83] * 3 + ([0x21, 0, 4] if i else []))
        w_(steps, 'b', p + 0x14, ty)
        w_(steps, 'w', p + 0x15, res(i))
        q = B + res(i)
        steps.append(['f', '%x' % q, '%x' % r.getrandbits(32), '20'])
        if ty & 0x3f == 1:
            w_(steps, 'h', q + 0xc, r.choice([0, 1, 2, 7, 0xffff]))
            w_(steps, 'h', q + 0xe, r.choice([0, 0, 0x10, 0x8010, 0x100, 0x7ff0, 0xfff0]))
            w_(steps, 'w', q + 0x13, r.choice([0x7000 + 0x10 * i, 0x7000 + 0x10 * i, 0, 0xffffffff]))
            # its action: linking forward only
            a = B + 0x7000 + 0x10 * i
            steps.append(['f', '%x' % a, '%x' % r.getrandbits(32), '10'])
            w_(steps, 'w', a + 5, link(i))
            w_(steps, 'b', a + 9, r.choice([0, 1, 2, 3, 7, 8, 9]))
        elif ty & 0x3f == 2:
            w_(steps, 'w', q + 4, link(i))
        elif ty & 0x3f == 3:
            t = r.choice([0x6380 | r.choice([0xa, 0xa, 0xf, 0xf, 0x10, 0x10, 0x2a, 0x2f, 0x30, 0x12, 0x5a]),
                          0x6392, 0x6390, 0x638a, r.getrandbits(16), 0x6340 | r.randrange(0x40)])
            w_(steps, 'h', q, t)
            w_(steps, 'h', q + 2, r.choice([0, 0, 0x10, 0x20, 0x30, 0x8000, 0xffe0, r.getrandbits(16)]))
            if t == 0x6392 and r.random() < 0.7:
                w_(steps, 'b', q + 4, 0x46)
                w_(steps, 'w', q + 6, 0x416b)
                w_(steps, 'b', q + 0xa, r.choice([5, 5, 4]))
            else:
                w_(steps, 'w', q + 6, link(i))
                kind = r.choice([0x1d, 0x1d, 5, r.getrandbits(8)])
                w_(steps, 'b', q + 0xa, kind)
                if extra and kind == 0x1d and r.random() < 0.5:
                    w_(steps, 'h', q + 4, 0)
    # the 6392h flat's link 416Bh: a light ending the chain
    w_(steps, 'b', B + 0x416b + 0x14, 2)
    w_(steps, 'w', B + 0x416b + 0x15, 0x5800)
    steps.append(['f', '%x' % (B + 0x5800), '%x' % r.getrandbits(32), '10'])
    w_(steps, 'w', B + 0x5804, 0xffffffff)
    # the block record (not the corner: 2BFh/2C0h deleted) and the
    # objects made so far
    p = 0x19676c
    w_(steps, 'w', 0x199608, p)
    w_(steps, 'b', p, r.choice([0, 0, 1]))
    w_(steps, 'b', p + 1, r.choice([0, 0, 1]))
    w_(steps, 'b', p + 3, r.choice([0, 4]))
    w_(steps, 'w', 0x1995e8, B)
    w_(steps, 'w', 0x199604, B)
    w_(steps, 'w', 0x199614, r.choice([0] * 14 + [3, 0x1fe, 0x1ff, 0x200, 0x201]))
    if extra:
        # stale entries past the count: what 36A41 must not read. A start
        # marker of frame 2Ah (k 8, but not 638Ah) under a clear flag is
        # not made yet starts a chain, so its offset is looked up and not
        # found - the stale entries name it.
        j = r.randrange(n)
        w_(steps, 'b', B + rec(j) + 0x14, 3)
        q = B + res(j)
        w_(steps, 'h', q, 0x63aa)
        w_(steps, 'h', q + 2, r.choice([1, 0x10, r.getrandbits(16) | 1]))
        w_(steps, 'w', q + 6, link(j))
        w_(steps, 'b', p + 3, 0)
        w_(steps, 'w', 0x199614, 0)
        for i in range(24):
            w_(steps, 'w', 0x1985d4 + 8 * i, rec(j) | r.choice([0, 0, 0, 0x10000, 0x80000000]))
            w_(steps, 'w', 0x1985d8 + 8 * i, r.getrandbits(32))
    w_(steps, 'b', 0x1962aa, r.choice([0, 0, 1]))
    return 'list', [dn, rec(0), r.randrange(10)], steps


# aimed blocks: after every random case, each from its own stream, so the
# lines above stay as they were
for blk, (fn, n_) in enumerate([(aim1, 120), (aim2, 160), (lambda rw: aim2(rw, True), 100)], 1):
    r = random.Random(int(sys.argv[3]) * 1000 + blk if len(sys.argv) > 3 else 1000 + blk)
    region = REGIONS[blk % len(REGIONS)]
    rw = session(region)
    print('region %x | -' % region)
    for _ in range(n_):
        rw.restore()
        e = rw.e
        e.write(0, bytes(0x100))
        e.write(WORK[0], bytes(WORK[1]))
        op, args, steps = fn(rw)
        run(rw, k, op, args, steps)
        k += 1
    rw.e.close()
