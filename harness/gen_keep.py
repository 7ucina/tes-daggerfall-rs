"""What an area keeps between visits and a house's front door (src/keep.rs,
tests/keep.rs): support.c's 7FA4B (leaving) and 7F8AE (coming back),
automap.c's 28F56 (with 27515) and 28C72, maplogic.c's sky 88A68 and
front door 87281 (871FA with 7E3CD, 4B4A2, 97C2E, 14853, 6103A, 99D0D;
the door check 86F50 and the doors' hours 4B5CF run for real) - on a
pool-backed world (harness/poolworld.py) restored before each case.

Each case builds its world from steps written in the line (both sides
run them in order):
  p S            the player object (poolworld.player, block S bytes)
  c P S K ID     a child of object P (index: 0 the world, then each made)
                 of S bytes, kind byte K, id ID (+1Fh)
  x/y/z I OFF V  a dword/word/byte at object I + OFF
  o AT I OFF     the address of object I plus OFF at AT
  w/h/b AT V     a dword/word/byte at AT
  f AT SEED N    N bytes of fill(SEED) at AT
  F NAME SEED N  a file DAGGER\\NAME of N bytes of fill(SEED)
  N NAME HEX     a file DAGGER\\NAME of the bytes HEX
  S AT HEX       the string HEX (NUL added) at AT
then, after those: m I SEED (object I's 2800h marks from fill), s ID (a
child of the shelf 196120 with id ID), A I ([196DA0] object I, 0 none).

Unported callees are stubbed and logged: 7CBA1, 3F09F, 69D36, 76CF7,
9A6D0 (its answer in the line), 60430, 6077F, 5F75B, 342E3 and 41347
(answers in the line), 40C87, 138E4, 69938, 70370, and the fatal box 50069 ("X").

After the random cases comes an aimed block on its own stream (seed *
1000 + 1): 287BD noting a building's name on the town map ('note', and
'note2' running it twice so the second finds the name), with the hard-disk
root set and notes files made for it; those lines add the written files'
digest as a last field. A second aimed block (seed * 1000 + 2) takes the
case the first keeps out: a TEXT.RSC-named record (8000h) over old buffer
contents. 8BD50 then reads TEXT.RSC's directory from [195D6C] (0 here,
which reads nothing), so 3D412's size is its stack slot's stale word;
those lines add each 3D412 call's stale word (at 3D43Ah) as one more
field, which the test hands to the port (TextHooks::dir_stale).

Line: case K | steps | op args rets | calls | result | digests [| files]"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from unicorn import UC_HOOK_CODE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EBP  # noqa: E402

import emu  # noqa: E402
import bound  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

SCRATCH = 0x3C0000          # records and tables (0x8000 bytes, digested)
LOCREC = 0x3C0000           # the location's record (30h)
RECS = 0x3C0100             # its building records (1Ah each, up to 12)
BLOCK = 0x3C1000            # a house block's flats (42h each)
SKY = 0x1A94D4              # the sky records (83h each)
COPY = 0x3D0000             # [195C44]: 50000 bytes (digested)
CLOCK = 0x195bf4

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
# 3D412's first scan (its variants, to FEh) runs a 16-bit index over the
# record: with no FEh in the 64K bytes around it, it goes round for ever.
# The port gives up when the index comes round to 0 again - here too
# (3D5F9 with the index word [EBP-10h] repeating; a fresh set per scan).
bound.revisit(e, 0x3d5f9, lambda e: e.u16(e.reg('ebp') - 0x10), reset_at=0x3d5eb)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000

calls = []
rets = {}


def ret_of(a):
    # 41347 runs for real: its lines of sight 23C72 answer what was drawn
    # for it
    return lambda: rets.get(0x41347 if a == 0x23c72 else a, 0)


for a, tag, regs in ((0x7cba1, 'MSG', ('eax',)), (0x3f09f, 'BOX', ('eax', 'edx')), (0x69d36, 'SND', ()),
                     (0x76cf7, 'CF7', ()), (0x60430, 'MAG', ('eax', 'edx')), (0x6077f, 'ART', ('eax', 'edx')),
                     (0x5f75b, 'BOOK', ('eax', 'edx')), (0x40c87, 'G', ('eax',)), (0x138e4, 'J', ('eax',)),
                     (0x69938, 'S', ('eax', 'edx', 'ebx')), (0x70370, 'REP', ('eax', 'edx'))):
    e.record(a, tag, calls, regs=regs)
for a, tag, regs in ((0x9a6d0, 'FL', ('eax', 'edx')), (0x23c72, 'LOS', ('eax', 'edx'))):  # 342E3 runs for real
    e.record(a, tag, calls, regs=regs, ret=ret_of(a))
e.fatal_box('X', calls, regs=())


def build(steps):
    objs = [pw.world()]
    for s in steps:
        k = s[0]
        if k == 'F':
            data = bytes(fill(int(s[2], 16), int(s[3], 16)))
            pw.d.files['DAGGER\\' + s[1].upper()] = bytearray(data)
            continue
        if k == 'N':
            # a file DAGGER\\NAME of the bytes given in hex
            pw.d.files['DAGGER\\' + s[1].upper()] = bytearray(bytes.fromhex(s[2]))
            continue
        if k == 'S':
            # a NUL-terminated string (hex) at AT
            e.write(int(s[1], 16), bytes.fromhex(s[2]) + b'\0')
            continue
        a = [int(x, 16) for x in s[1:]]
        if k == 'p':
            objs.append(pw.player(a[0]))
        elif k == 'c':
            o = pw.child(objs[a[0]], a[1])
            e.w8(o, a[2])
            e.w32(o + 0x1f, a[3])
            objs.append(o)
        elif k in 'xyz':
            {'x': e.w32, 'y': e.w16, 'z': e.w8}[k](objs[a[0]] + a[1], a[2])
        elif k == 'o':
            e.w32(a[0], objs[a[1]] + a[2])
        elif k in 'whb':
            {'w': e.w32, 'h': e.w16, 'b': e.w8}[k](a[0], a[1])
        elif k == 'f':
            e.write(a[0], bytes(fill(a[1], a[2])))
    return objs


class World:
    """The steps of one case's world and the facts about it the op needs."""

    def __init__(self):
        self.steps = []
        self.n = 1
        self.ids = []

    def st(self, *xs):
        self.steps.append([xs[0]] + [x if isinstance(x, str) else '%x' % (x & 0xFFFFFFFF) for x in xs[1:]])

    def child(self, parent, size, kind, oid):
        self.st('c', parent, size, kind, oid)
        self.ids.append(oid)
        self.n += 1
        return self.n - 1


def near(t, span=3):
    """A time at or around `t` (aimed at the boundaries)."""
    return (t + r.choice([0, 0, -1, 1, -span, span, r.randrange(-0x10000, 0x10000)])) & 0xFFFFFFFF


def setup(op):
    w = World()
    clock = r.choice([r.randrange(0x400000, 0x4000000), 0x100000 + r.randrange(0x1000)])
    w.st('w', CLOCK, clock)
    w.st('p', 0x300)
    player = 1
    w.n = 2
    wcls = r.choice([5, 7, 0x2a, 0x2a, 1200, 999, 1000])
    if op in ('keep', 'restore') and r.random() < 0.25:
        # the class-1000 edge of the other holder (7FA4B, 7F8AE)
        wcls = r.choice([999, 1000])
    wid = wcls << 16 | r.randrange(10000, 10050)
    w.st('x', 0, 0x1f, wid)
    w.st('y', 0, 0x1b, r.choice([3, 0xFFFF]))
    w.st('b', 0x1789fa, r.choice([0, 1, 1, 2, 2, 3]) if op not in ('load',) else r.choice([3, 3, 3, 1]))
    # the location's record and its buildings' records
    w.st('w', 0x195bdc, LOCREC)
    w.st('f', LOCREC, r.getrandbits(32), 0x30)
    nrec = r.choice([0, 1, 3, 6, 8, 12])
    w.st('h', LOCREC + 0x29, nrec)
    w.st('w', LOCREC + 0x2b, RECS)
    w.st('h', LOCREC + 0x25, r.choice([0, 1, 7, 8, 9, 0x100, r.randrange(0x4000)]))
    w.st('f', RECS, r.getrandbits(32), 0x1a * 12)
    bids = [wcls << 16 | r.randrange(20000, 20100) for _ in range(12)]
    for i in range(12):
        rec = RECS + 0x1a * i
        w.st('b', rec + 0x18, r.choice([0xf, 0xf, 0xf, 2, 5, 0x11, 0, 1, 3, 0xd, 0xe, 0x14, 0x15]))
        w.st('b', rec + 0xf, r.choice([2, 3, 0, 0x12, 0xff]))
        w.st('w', rec + 2, near(clock) if r.random() < 0.7 else r.getrandbits(32))
        w.st('w', rec + 0x14, bids[i])
        w.st('b', rec + 0x19, r.choice([0, 3, 4, 7, 8, 0xd, 0xe, 0x11, 0x12, 0x14]))
    # buildings (kind 2Bh, +15h bit 0, +1Bh their record) under the world
    builds = []
    for i in range(r.randrange(4)):
        bi = r.randrange(12)
        b = w.child(0, 0x60, 0x2b, bids[bi])
        w.st('y', b, 0x15, r.choice([1, 1, 5, 0]))
        w.st('y', b, 0x1b, r.choice([bi, bi, 0xFFFF]))
        builds.append(b)
        # its things: items, kind-21h containers (filled or not), boxes
        for _ in range(r.randrange(5)):
            k = r.choice([2, 2, 0x21, 0x21, 4, 0x36, 6, 0x22, 0x3a, 0x40])
            o = w.child(b, 0x60, k, r.choice([wcls, 9, 100]) << 16 | r.getrandbits(16))
            if r.random() < 0.3:
                w.st('y', o, 0x15, r.choice([4, 4, 0x80, 5]))
            if k in (0x21, 4, 0x3a) and r.random() < 0.6:
                for _ in range(r.randrange(1, 3)):
                    w.child(o, 0x60, r.choice([2, 2, 0x21, 0x36]), 9 << 16 | r.getrandbits(16))
            if k == 0x36:
                w.st('x', o, 0x2b, near((clock - 0x3f480) & 0xFFFFFFFF))
    # dropped things and others among the world's children
    for _ in range(r.randrange(4)):
        k = r.choice([0x36, 0x36, 2, 6, 0x22, 0x21])
        o = w.child(0, 0x60, k, r.choice([wcls, 9]) << 16 | r.getrandbits(16))
        w.st('x', o, 0x2b, near((clock - 0x3f480) & 0xFFFFFFFF) if r.random() < 0.7 else r.getrandbits(32))
    # the holders (children of the player's object)
    holders = {}
    for at, kind in ((0x1959f4, 0x34), (0x1959f8, 0x34), (0x1959ec, 0x34), (0x1959f0, 0x34)):
        if r.random() < (0.85 if at in (0x1959f8, 0x1959f4) or (at == 0x1959f0 and wcls in (999, 1000)) else 0.5):
            h = w.child(player, 0x20, kind, 0x34 << 16 | r.getrandbits(16))
            w.st('o', at, h, 0)
            holders[at] = h
        else:
            w.st('w', at, 0)
    # the player's record: its house (+74h) and +78h
    pr_off = 0x47
    house = r.choice(bids + [wid, 0, 0, wcls << 16 | 1, 9 << 16 | 2])
    if op in ('keep', 'restore') and r.random() < 0.5:
        house = (wid & 0xFFFF0000) | r.randrange(20000, 20100)
        if builds and r.random() < 0.7:
            house = bids[r.randrange(12)]
    w.st('x', player, pr_off + 0x74, house)
    w.st('x', player, pr_off + 0x78, r.choice([0, 0, 1, 0x1234]) if wcls not in (999, 1000) else 1)
    w.st('y', player, pr_off + 0x40, r.choice([0, 1]))
    w.facts = dict(clock=clock, wid=wid, wcls=wcls, bids=bids, builds=builds, holders=holders,
                   nrec=nrec, player=player)
    return w


def restore_world(w):
    """Kept things in the holders for 7F8AE."""
    f = w.facts
    clock = f['clock']
    pool = f['bids'] + w.ids[:]
    hs = f['holders']
    if 0x1959f8 in hs:
        for _ in range(r.randrange(4)):
            o = w.child(hs[0x1959f8], 0x60, r.choice([0x36, 0x36, 2]), 100 << 16 | r.getrandbits(16))
            w.st('x', o, 0x2b, near((clock - 0x3f480) & 0xFFFFFFFF))
            w.st('x', o, 0x2f, r.choice(pool + [0x12345678]))
    if 0x1959f4 in hs:
        for _ in range(r.randrange(5)):
            k = r.choice([0x40, 0x40, 0x3a, 0x3a, 2])
            o = w.child(hs[0x1959f4], 0x60, k, 100 << 16 | r.getrandbits(16))
            if k == 0x40:
                w.st('y', o, 0x1b, r.randrange(12))
                w.st('x', o, 0x2b, r.choice(pool) if r.random() < 0.6 else near(clock))
            else:
                w.st('x', o, 0x2b, near(clock))
                w.st('x', o, 0x2f, r.choice(pool + [0x12345678]))
                if r.random() < 0.4:
                    w.child(o, 0x60, 2, 9 << 16 | r.getrandbits(16))
    for at in (0x1959ec, 0x1959f0):
        if at in hs:
            for _ in range(r.randrange(4)):
                k = r.choice([2, 2, 0x3a, 0x3a, 0x21])
                o = w.child(hs[at], 0x60, k, 100 << 16 | r.getrandbits(16))
                w.st('x', o, 0x2f, r.choice(pool + [0x12345678]))
                if k == 0x3a and r.random() < 0.6:
                    c = w.child(o, 0x60, 2, 9 << 16 | r.getrandbits(16))
                    w.st('x', c, 0x2f, r.choice(pool))


def mark_world(w):
    """Automap objects and marked things for 28F56."""
    f = w.facts
    for _ in range(r.choice([0, 1, 1, 2])):
        cls = r.choice([f['wcls'], f['wcls'], 9])
        o = w.child(f['player'], 0x2800 + 0x47, 0x33, cls << 16 | r.getrandbits(16))
        w.steps.append(['m', '%x' % o, '%x' % r.getrandbits(32)])
    w.st('w', 0x196da0, 0)
    for _ in range(r.randrange(6)):
        k = r.choice([6, 0x22, 0x22, 2, 0x21])
        w.child(r.choice([0] + f['builds']), 0x60, k, r.choice([f['wcls'], 9]) << 16 | r.randrange(0x400))


def sky_world(w):
    w.st('w', 0x1a94c8, r.choice([r.randrange(13), r.randrange(13), 0]))
    w.st('f', SKY, r.getrandbits(32), 0x83 * 13)
    for i in range(13):
        w.st('b', SKY + 0x83 * i + 2, r.choice([0x31, 0x32, 0x33, 0xff, r.randrange(256)]))
    w.st('b', 0x19627b, r.choice([0xe0, 0xe1, 0xe2, 0xe3, 0xe5, 0xe6, 0xe7, 0xe6, 0xdf, r.randrange(0xdf, 0xe9)]))
    # the clock on a month's edge (the year 7E900h minutes, a month A8C0h)
    clock = r.randrange(40) * 0x7e900 + r.choice([0, 1, 2, 10, 11]) * 0xa8c0 + r.choice([-1, 0, 1, 0x100])
    w.st('w', CLOCK, clock & 0xFFFFFFFF)
    w.st('f', 0x195e2a, r.getrandbits(32), 8)
    for i in range(8):
        w.st('b', 0x195e2a + i, r.choice([4, 5, 0x84, 0x85, 0, 3, 6]))


def door_world(w, rec):
    f = w.facts
    pr = f['player']
    # the house's area object (id the record's +14h) and its block
    house = w.child(0, 0x60, 0x2b, r.choice([0x12345, 0x777]))
    hid = r.getrandbits(16) | f['wcls'] << 16
    w.st('x', house, 0x1f, hid)
    w.st('w', rec + 0x14, hid if r.random() < 0.85 else r.choice(f['bids']))
    blk = w.child(house, 0x60, 0x10, 0x10 << 16 | r.getrandbits(16))
    nfl = r.choice([0, 1, 2, 4, 6])
    w.st('z', blk, 0x47, nfl)
    w.st('x', blk, 0x4c, BLOCK)
    for i in range(nfl):
        at = BLOCK + 0x42 * i
        w.st('h', at, r.choice([0x1a2, 0x19a, 0x19a, 0x199]))
        w.st('b', at + 2, r.choice([3, 4, 7, 8, 0x32, 0x33, 0x20, 0x26, 0x27, 0x1f, 0, 2, 5, 0xb, 0xe, 0xf, 0x11]))
    for _ in range(r.randrange(3)):
        o = w.child(house, 0x60, r.choice([0x22, 0x22, 2]), 9 << 16 | r.getrandbits(16))
        w.st('y', o, 0x1b, r.choice([0xf, 0x10, 0x2f, 0x30, 0x11, 3]))
    kind = r.choice([0, 2, 5, 0xd, 0xe, 1, 3, 0x11, 0x14, 0x15, 0xf])
    w.st('b', rec + 0x18, kind)
    w.st('b', rec + 0x19, r.choice([0, 1, 3, 4, 6, 7, 8, 0xb, 0xd, 0xe, 0x10, 0x11, 0x12, 0x14]))
    w.st('b', rec + 0xf, r.choice([0, 0x10, 0x12, 8, 0xff, 0x0c]))
    # the house is the record's building (its doors locked or not by the hours)
    if r.random() < 0.6:
        w.st('y', house, 0x15, 1)
        w.st('y', house, 0x1b, (rec - RECS) // 0x1a)
        for _ in range(r.randrange(1, 3)):
            d = w.child(house, 0x60, 8, 9 << 16 | r.getrandbits(16))
            w.st('z', d, 0x16, r.choice([0, 2, 0xff]))
            w.st('y', d, 0x15, r.choice([0, 0x800]))
            w.st('z', d, 0x26, r.choice([0, 0, 1]))
    # the kind's opening and closing hours (4B4A2's edges)
    hours = [e.u8(0x17c5b8 + 2 * kind) * 60, e.u8(0x17c5b9 + 2 * kind) * 60]
    day = r.choice([0x168, 0x169, 0x437, 0x438, 0x439, r.randrange(0x5a0)] +
                   [h + d for h in hours for d in (-1, 0, 1)]) % 0x5a0
    w.st('w', CLOCK, r.randrange(1000, 20000) * 0x5a0 + day)
    w.st('h', rec + 0x12, r.choice([0x6c, 0x2a, 0x29, 0x10]))
    w.st('b', rec + 8, r.choice([0, 3, 9, 10]))
    if r.random() < 0.3:
        w.st('x', pr, 0x47 + 0x74, hid)
    # 86F50's state
    w.st('b', 0x196289, r.choice([0, 0, 0, 1]))
    w.st('b', 0x196276, r.choice([2, 2, 0]))
    w.st('b', 0x196280, r.choice([0, 1]))
    w.st('b', 0x1962a3, r.choice([0, 1]))
    w.st('x', pr, 0x47 + 0x89, r.choice([0, 0x40, 0x41]))
    w.st('y', pr, 0x47 + 0xeb, r.choice([r.randrange(100), 0x30]))
    w.st('y', pr, 0x47 + 0xfd, r.randrange(-20, 120) & 0xFFFF)
    # the entity
    ent = w.child(0, 0x60, 1, 0x30001)
    w.st('o', 0x195aa4, ent, 0)
    w.st('w', 0x1a4c94, r.choice([0, hid]))
    w.st('w', 0x1a4c8c, r.getrandbits(32))
    # the shelf's old stock
    for _ in range(r.randrange(3)):
        w.steps.append(['s', '%x' % r.getrandbits(16)])


def digests():
    return '%s %08x %08x %08x %08x' % (pw.digests(), fnv(e.read(SCRATCH, 0x2000)), fnv(e.read(COPY, 50000)),
                                       fnv(e.read(0xc2bb8, 0x81)), fnv(e.read(0, 0x100)))


for k in range(count):
    pw.restore()
    e.write(0, bytes(0x100))
    e.write(SCRATCH, bytes(0x2000))
    e.write(COPY, bytes(50000))
    calls.clear()
    rets.clear()
    op = r.choice(['keep', 'keep', 'keep', 'restore', 'restore', 'restore', 'mark', 'mark', 'load', 'sky',
                   'door', 'door', 'door', 'grid', 'grid2', 'mark1', 'amap', 'fresh', 'shops', 'defer'])
    w = setup(op)
    args = []
    if op == 'restore':
        restore_world(w)
    elif op in ('mark', 'load'):
        mark_world(w)
        if op == 'load':
            w.st('w', 0x195c44, COPY)
            w.st('f', COPY, r.getrandbits(32), 50000)
            if r.random() < 0.7:
                w.st('F', 'at%05d.amf' % w.facts['wcls'], r.getrandbits(32), r.choice([0x2804, 100, 60000, 0]))
    elif op == 'sky':
        sky_world(w)
    elif op in ('grid', 'grid2'):
        # flats (kind 2Fh / 26h) about the world's corner
        f = w.facts
        wx, wz = r.getrandbits(24), r.getrandbits(24)
        w.st('x', 0, 7, wx)
        w.st('x', 0, 0xf, wz)
        step = 0x400 if op == 'grid' else 0x1000
        # the shift a grid of flats left (7E74E leaves it be)
        w.st('w', 0x195ce0, r.choice([0, 0x123]))
        w.st('w', 0x195ce4, r.choice([0, 0x456]))
        for _ in range(r.randrange(8)):
            o = w.child(0, 0x60, r.choice([0x2f, 0x26, 0x2f, 0x26, 2]), 9 << 16 | r.getrandbits(16))
            span = step * r.choice([1, 4, 31])
            dx = r.choice([0, -1, 1, step - 1, step, -step, -step - 1, r.randrange(-span, span)])
            dz = r.choice([0, -1, 1, step - 1, step, -step, r.randrange(-span, span)])
            w.st('x', o, 7, wx + dx)
            w.st('x', o, 0xf, wz + dz)
    elif op == 'mark1':
        f = w.facts
        mark_world(w)
        o = w.child(r.choice([0] + f['builds']), 0x60, r.choice([6, 0x22, 2]), r.choice([f['wcls'], 9]) << 16 |
                    r.randrange(0x400))
        w.st('y', o, 0x15, r.choice([0, 0x80, 1, 0x180]))
        a = w.child(f['player'], 0x2847, 0x33, f['wcls'] << 16 | 1)
        w.steps.append(['m', '%x' % a, '%x' % r.getrandbits(32)])
        w.steps.append(['A', '%x' % r.choice([0, a, a])])
        args = [o]
    elif op == 'amap':
        w.st('b', LOCREC + 0x20, r.randrange(5))
        w.st('b', LOCREC + 0x21, r.randrange(5))
    elif op == 'fresh':
        w.st('w', 0x196a9c, BLOCK)
        w.st('f', BLOCK, r.getrandbits(32), 0x11 * 12)
        args = [r.randrange(12), r.choice([0, 1, 2, 3, 0xfffffffe])]
    elif op == 'shops':
        f = w.facts
        for b in f['builds'] or [w.child(0, 0x60, 0x2b, 0x777)]:
            for _ in range(r.randrange(1, 4)):
                o = w.child(b, 0x60, r.choice([0x20, 0x20, 0x20, 2]), 9 << 16 | r.getrandbits(16))
                w.st('z', o, 0x15, r.choice([0, 0x40, 1]))
                w.st('z', o, 0x17, r.randrange(256))
        for i in range(12):
            w.st('b', RECS + 0x1a * i + 0x18, r.choice([0xa, 0xb, 0xc, 0xd, 0xe, 0xf, 0x10, 0, 0x14]))
        # a seed whose first d100 is 89, 90 or 91 (86A71 keeps the keeper under 90)
        want = r.choice([89, 90, 90, 91, None])
        seed = r.getrandbits(32)
        while want is not None and (((seed * 0x41c64e6d + 0x3039) & 0xFFFFFFFF) >> 16 & 0x7fff) % 100 != want:
            seed = r.getrandbits(32)
        w.st('w', 0x1889f0, seed)
    elif op == 'door':
        rec = RECS + 0x1a * r.randrange(12) if r.random() < 0.95 else 0
        if rec:
            door_world(w, rec)
        args = [rec]
    if op == 'defer' or (op == 'keep' and r.random() < 0.2):
        # objects listed for deletion
        f = w.facts
        dl = [w.child(f['player'], 0x40, 0x50, 0x50 << 16 | i) for i in range(r.randrange(1, 3))]
        w.st('w', 0x195d68, len(dl))
        for i, o in enumerate(dl):
            w.st('o', 0x1a51e8 + 4 * i, o, 0)
    rets[0x9a6d0] = r.choice([0, 1, 1])
    rets[0x342e3] = r.choice([0, 0, 1])
    rets[0x41347] = r.choice([0, 1])
    # build (the automap marks and shelf stock written after the plain steps)
    objs = build([s for s in w.steps if s[0] not in 'msA'])
    for s in w.steps:
        if s[0] == 'A':
            # [196DA0] the automap object (index N; 0 none) for 28E24
            n = int(s[1], 16)
            e.w32(0x196da0, objs[n] if n else 0)
        if s[0] == 'm':
            o = int(s[1], 16)
            e.write(objs[o] + 0x47, bytes(fill(int(s[2], 16), 0x2800)))
        elif s[0] == 's':
            c = pw.child(0x196120, 0x40)
            e.w32(c + 0x1f, int(s[1], 16))
    head = 'case %x | %s | %s %s %s' % (k, ' '.join(':'.join(s) for s in w.steps), op,
                                        ','.join('%x' % a for a in args) or '-',
                                        ' '.join('%x' % rets[a] for a in (0x9a6d0, 0x342e3, 0x41347)))
    fn = {'keep': 0x7fa4b, 'restore': 0x7f8ae, 'mark': 0x28f56, 'load': 0x28c72, 'sky': 0x88a68,
          'door': 0x87281, 'grid': 0x7e5c2, 'grid2': 0x7e74e, 'mark1': 0x28e24, 'amap': 0x27947,
          'fresh': 0x88213, 'shops': 0x8e3f7, 'defer': 0x7d723}[op]
    regs = dict(zip(('eax', 'edx'), args))
    if op == 'mark1':
        regs = {'eax': objs[args[0]]}
    elif op == 'shops':
        regs = {'eax': objs[0], 'edx': 0x86a71}
    try:
        e.call(fn, **regs)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    except emu.Bound:
        res = 'bound'  # where the port gives up (3D412's scan): compared
    except emu.GameExit:
        res = 'exit'
    print('%s | %s | %s | %s' % (head, ' ; '.join(calls) or '-', res,
                                 digests() if res != 'hang' else '-'))


def files_digest():
    return '%08x' % fnv('\n'.join('%s:%x:%08x' % (k, len(v), fnv(bytes(v)))
                                  for k, v in sorted(pw.d.files.items())).encode())


NOTE_NAMES = [b'Tavern', b'The Dancing Pig', b'Mages Guild', b'TAVERN', b'tavern', b'', b'Odd',
              b'The Fighters Guild']


def notes_file(clock):
    """A notes file: the clock, then notes (x, y, name), some zero ends,
    some a note whose x has a zero low byte (281AF stops there, 284DA
    goes on)."""
    out = bytearray(clock.to_bytes(4, 'little'))
    for _ in range(r.choice([0, 1, 2, 5, 12])):
        x = r.choice([r.randrange(1, 0x100), 0x100, 0x200, r.getrandbits(16) | 1])
        y = r.getrandbits(16)
        out += x.to_bytes(2, 'little') + y.to_bytes(2, 'little') + r.choice(NOTE_NAMES) + b'\0'
    out += bytes(r.choice([0, 2, 4, 8]))
    return bytes(out)


# 3D412's directory-size slot [ebp-18h] before its 2-byte read: where the
# read gives less (no TEXT.RSC open here) the original keeps this stale
# stack word; the aim-2 lines hand them to the port (TextHooks::dir_stale)
STALE = []


def _dir_stale(uc, addr, size, ud):
    ebp = uc.reg_read(UC_X86_REG_EBP)
    STALE.append(int.from_bytes(uc.mem_read(ebp - 0x18, 2), 'little'))


e.uc.hook_add(UC_HOOK_CODE, _dir_stale, begin=0x3d43a, end=0x3d43a)
e.uc.ctl_flush_tb()  # blocks translated by the random cases would miss it


def note_case(k, r, aim):
    pw.restore()
    e.write(0, bytes(0x100))
    e.write(SCRATCH, bytes(0x2000))
    e.write(COPY, bytes(50000))
    calls.clear()
    rets.clear()
    op = r.choice(['note', 'note', 'note2'])
    w = setup(op)
    f = w.facts
    w.st('w', 0x195c44, COPY)
    text_rec = r.random() < 0.05 or aim
    filled = r.random() < 0.6 and (aim or not text_rec)
    if filled:
        # old contents in the buffer (287BD clears all 50000 bytes). With
        # a TEXT.RSC-named record 8BD50 first reads TEXT.RSC's directory
        # into this buffer from [195D6C] - 0 here, which reads nothing -
        # so the old bytes are taken for the directory, and its size is
        # 3D412's stale stack slot: kept out of this block, which predates
        # capturing it; aim block 2 has them
        w.st('f', COPY, r.getrandbits(32), 50000)
    hd = r.choice([b'', b'', b'c:\\dagger\\', b'c:\\nowhere\\'])
    w.st('S', 0x1917e4, hd.hex())
    i = r.randrange(12)
    rec = RECS + 0x1a * i
    word = r.getrandbits(15) | (0x8000 if text_rec else 0)
    w.st('h', rec, word)
    if aim and filled and r.random() < 0.5:
        # the record's id (8BD50: the word's low 15 bits) in the old
        # contents taken for TEXT.RSC's directory, at an entry the stale
        # size's count reaches (6E44h / 6 = 4704 entries)
        ent = r.choice([r.randrange(4448, 4704), r.randrange(4448, 4704), r.randrange(0, 4448), 4703])
        w.st('h', COPY + 6 * ent, word & 0x7fff)
    w.st('h', rec + 0x12, r.choice([0, 0x2a, 0x6c, 0xffff, r.getrandbits(16)]))
    w.st('b', rec + 0x18, r.choice([0, 1, 2, 3, 5, 9, 0xa, 0xb, 0xc, 0xd, 0xe, 0xf, 0x14]))
    if r.random() < 0.15:
        w.st('x', f['player'], 0x47 + 0x74, f['bids'][i])
    # the block's +21h (the town's rows) and the object's place about the world's corner
    w.st('b', LOCREC + 0x21, r.choice([0, 1, 4, 8, 0xff, r.randrange(256)]))
    wx, wz = r.getrandbits(24), r.getrandbits(24)
    w.st('x', 0, 7, wx)
    w.st('x', 0, 0xf, wz)
    o = w.child(0, 0x60, 0x2b, f['bids'][i])
    w.st('x', o, 7, wx + r.choice([0, 0x3f, 0x40, -1, -0x40, r.randrange(-0x40000, 0x40000)]))
    w.st('x', o, 0xf, wz + r.choice([0, 0x3f, 0x40, -1, -0x40, r.randrange(-0x40000, 0x40000)]))
    name = 'at%05d.atf' % f['wcls']
    roll = r.random()
    if roll < 0.55:
        w.st('N', name, notes_file(f['clock']).hex())
    elif roll < 0.65:
        w.st('F', name, r.getrandbits(32), r.choice([0, 4, 100]))
    elif roll < 0.7:
        # another kind's file only
        w.st('N', 'at%05d.atf' % (f['wcls'] + 1), notes_file(f['clock']).hex())
    rets[0x9a6d0] = 0
    rets[0x342e3] = r.choice([0, 0, 1])
    rets[0x41347] = 0
    objs = build(w.steps)
    args = [o, rec]
    head = 'case %x | %s | %s %s %s' % (k, ' '.join(':'.join(s) for s in w.steps), op,
                                        ','.join('%x' % a for a in args),
                                        ' '.join('%x' % rets[a] for a in (0x9a6d0, 0x342e3, 0x41347)))
    STALE.clear()
    try:
        for _ in range(2 if op == 'note2' else 1):
            e.call(0x287bd, eax=objs[o], edx=rec)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    except emu.Bound:
        res = 'bound'  # where the port gives up (3D412's scan): compared
    except emu.GameExit:
        res = 'exit'
    line = '%s | %s | %s | %s | %s' % (head, ' ; '.join(calls) or '-', res,
                                        digests() if res != 'hang' else '-', files_digest())
    if aim:
        line += ' | ' + (','.join('%x' % v for v in STALE) or '-')
    print(line)


AIM_NOTES = 300
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for k in range(count, count + AIM_NOTES):
    note_case(k, r, False)

# aim block 2: TEXT.RSC-named records over old buffer contents (the
# combination block 1 keeps out), with 3D412's stale size words
AIM_TEXT = 120
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for k in range(count + AIM_NOTES, count + AIM_NOTES + AIM_TEXT):
    note_case(k, r, True)
