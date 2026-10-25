"""click.c's building flows (tests/building.rs): entering a shop or house
(74C81, 74ECA, through 7499C too) with its shelf's stock (74AF2, 76A32,
74C10, the book list 75172 and pick 74ABA), talking to a person (751DB,
756C6, 4CD80), the screens (758F0, 767A6, 75B7A), a door (7461D) and the
activate dispatcher (74024).

Each case restores a pool-backed world (harness/poolworld.py) with the
player and its containers, fills the fixed buffers from fill(case*16+k) and applies
overrides ('addr:width:value', z = zero a span, s = a string, c = a pool
child made there: the shelf's old contents, the player's memberships).
Callees outside the
flows (and the ported ones with worlds of their own: guild halls 6DC35,
talk 15674, the quest loader 4BDB7) are stubbed (the item window 922F6/
926AD runs for real: only its drawing 92349 is stubbed) and logged as 'addr regs';
the ones whose value is used answer from per-address queues in the line.
The object library, item making 5E540/45A1D, the faction lookups, the
memberships, the quest-file pick 4C274, the quest events 4BBD8, opening
hours 4B28C, the building lock 135E6, treasure 5FA0E, the book files
(6CD6E, read, close), the shelf's stock 5EE0C, the town map's note 287BD
and the look from outside 7653C (75E7B, 76503) run for real. After the
random cases come aimed blocks, each on its own stream (see the end).

Line: case op seed | overrides (with 'parent:c:size' creations, in order)
| answers | args | result | calls | digests: the buffers, DGROUP, the arena, the arena top, the seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import missilestubs  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

A, STOCK, RECS, NPC, BLD, CAM, PICK, DOOR, FAC, LIST, BUF, WB = (
    0x300000, 0x301000, 0x302000, 0x303000, 0x304000, 0x305000, 0x306000, 0x306800, 0x307000,
    0x309000, 0x30A000, 0x30C000)
BUFS = [(A, 0x100), (STOCK, 0x600), (RECS, 0x100), (NPC, 0x100), (BLD, 0x80), (CAM, 0x100),
        (PICK, 0x10), (DOOR, 0x100), (FAC, 0x5C * 12), (LIST, 0x200), (BUF, 0x1400), (WB, 0x40)]
SHELF = 0x1960d9
OPS = ['shop', 'shop', 'house', 'house', 'enter', 'restock', 'putback', 'visited', 'title', 'book',
       'talk', 'talk', 'talk', 'person', 'first', 'screen', 'door', 'door', 'activate']
# stubbed callees: the registers they take
STUBS = {0x7d24f: 1, 0x92349: 0, 0x5f75b: 2, 0x60430: 2, 0x6077f: 2, 0x59b7b: 1,
         0x12b136: 0, 0x6cb53: 2, 0x4bdb7: 1, 0x59973: 1, 0x31843: 3, 0x2c406: 1, 0x4cb5d: 1,
         0x15674: 1, 0x6dc35: 1, 0x7cba1: 1,
         0x873de: 0, 0x3f09f: 2, 0x64589: 2,
         0x75e08: 2, 0x75ea2: 2, 0x75f48: 2,
         0x75fff: 2, 0x76460: 2, 0x76088: 2, 0x762b6: 2, 0x763c6: 2,
         # 5EE0C (the shelf's stock), 287BD (the town map's note) and the look
         # 7653C (75E7B, 76503) run for real: 7653C's 1D739, 8BD50's 2CE9E
         0x1d739: 0, 0x2ce9e: 3,
         0x3ec2a: 2, 0x69938: 3, 0x70370: 2, 0x614fb: 1, 0x4d195: 1,
         # a dungeon's door loads it for real (86794, src/arrive.rs) with its
         # automap (28C72), a house's front door runs (87281, src/keep.rs):
         # their unported callees (gen_enter's list)
         0x69d36: 0, 0x76cf7: 0, 0x9a6d0: 2, 0x35d6d: 1, 0x410d7: 1, 0xce6e2: 4, 0xcd33a: 3,
         0x135e39: 0, 0x1ec32: 0, 0x40c87: 1, 0x4083a: 3, 0xc7fd9: 4, 0x25bdd: 1, 0x14b45b: 2,
         0x23c72: 2, 0xc2d81: 2, 0x1df7f: 1, 0x138e4: 1, 0xc2ff5: 0}
REGS = ('eax', 'edx', 'ebx', 'ecx')
ANSWERED = (0x59973, 0x31843, 0x2c406, 0x6cb53, 0x9a6d0)
# the books there are (books\bokNNNNN.txt)
BOOKS = sorted(int(f[3:8]) for f in os.listdir(os.path.join(sys.argv[2], 'ARENA2', 'BOOKS'))
               if f.upper().startswith('BOK'))

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
calls, queues, state = [], {}, {'yes': 0}


# the held spell's routines (5BCDE..5CB47, src/missile.rs) take XnGine's
# distance C7FD9 for real (the port's attack::across)
MISSILES = (0x5bcde, 0x5cb47)


def stub(addr, n):
    def fn(m):
        if addr == 0xc7fd9 and MISSILES[0] <= m.u32(m.reg('esp')) < MISSILES[1]:
            return emu.PASS
        calls.append(' '.join(['%x' % addr] + ['%x' % m.reg(x) for x in REGS[:n]]))
        if addr == 0x12b136:  # the wait: the flag clears
            m.w8(0x12ac00, 0)
        if addr == 0x3f09f and m.reg('edx') == 5:  # the question's box answers
            m.w8(0x196271, state['yes'])
        q = queues.get(addr)
        m.set_reg('eax', q.pop(0) if q else 0)
    return fn


for a, n in STUBS.items():
    e.stub(a, stub(a, n))
# the held spell (74024: 5C6A2 and 7D7BA, or 5BCDE) runs for real
# (src/missile.rs): its XnGine callees as harness/missilestubs.py stubs
# them - 23EC2 and 219B8 answered from the case's queues (aim 7 only), what
# met [195C48] = MET_VAL; 23C72, 69938 and 64589 stay the stubs above;
# knock-back 2F72F runs
MET_VAL = 0x1234
mq = {'sight': [], 'way': [], 'col': [], 'met': MET_VAL}
missilestubs.install(e, calls, mq, 0, skip=(0x23c72, 0x69938, 0x64589, 0x2f72f))
e.fatal_box('50069', calls)


class Over:
    def __init__(self):
        self.ops = []

    def w(self, a, width, v):
        v &= (1 << (8 * width)) - 1
        e.write(a, v.to_bytes(width, 'little'))
        self.ops.append('%x:%d:%x' % (a, width, v))

    def c(self, parent, size):
        """8DCE3(parent, 0, size), replayed in order."""
        self.ops.append('%x:c:%x' % (parent, size))
        return pw.child(parent, size)

    def s(self, a, b):
        e.write(a, b)
        self.ops.append('%x:s:%s' % (a, b.hex()))

    def z(self, a, n):
        e.write(a, bytes(n))
        self.ops.append('%x:z:%x' % (a, n))


def link(o, a, kind, parent, nxt, prev=0):
    o.w(a, 1, kind)
    o.w(a + 0x37, 4, nxt)
    o.w(a + 0x3B, 4, prev)
    o.w(a + 0x33, 4, 0)
    o.w(a + 0x3F, 4, 0)
    o.w(a + 0x43, 4, parent)


def exhaust(o):
    """The pool exhausted: its head (195E18+4) one in-use block with no
    successor, so the next object made (8DB21) finds no room and reports
    it in the fatal box (50069 176E70h)."""
    for at, width, v in ((0, 4, 0x69696969), (4, 4, 0), (8, 4, 0), (0xC, 4, 0), (0x10, 2, 1)):
        o.w(0x30E000 + at, width, v)
    o.w(0x195E1C, 4, 0x30E000)


cur = [r]  # the stream the case draws from


def pick(*vals):
    return cur[0].choice(vals)


def case(n, r, aim=None):
    """One case from stream r (aim: the front-door block's overrides)."""
    cur[0] = r
    if True:
        pw.restore()
        player = pw.player()
        o = Over()
        for k, (a, size) in enumerate(BUFS):
            e.write(a, fill(n * 16 + k, size))
        op = r.choice(OPS)
        if aim:
            op = 'door' if aim != 'pool' else pick('shop', 'house')
            if aim == 'held':
                op = 'activate'
            if aim == 'misc':
                op = ('door', 'door', 'shop', 'door')[n % 4]  # by the case number: no draw
            if aim in ('look', 'keeper'):
                op = 'activate'
        # the shelf, blank, maybe with old contents (pool objects)
        o.z(SHELF, 0x47)
        for _ in range(pick(0, 0, 1, 3)):
            c = o.c(SHELF, 0x6b)
            o.w(c, 1, 2)
        # the player's memberships (kind 0Ah children: +49h guild, +4Ah faction)
        for _ in range(pick(0, 1, 2, 3)):
            c = o.c(player, 0x60)
            o.w(c, 1, 0xA)
            o.w(c + 0x47, 1, pick(0, 3, 6, 9, r.randrange(256)))
            o.w(c + 0x49, 1, pick(0, 1, 2, 3, 0x80, 0x81, r.randrange(256)))
            o.w(c + 0x4A, 2, pick(0, 0x2A, 0x6C, 0x29, r.randrange(0x400)))
        pl = player + 0x47
        o.w(pl + 0x40, 2, pick(0, 0, 0x200, 1, r.randrange(0x10000)))
        o.w(pl + 0x81, 1, pick(1, 5, 10, 30, r.randrange(256)))
        o.w(pl + 0x89, 1, pick(0, 0x40, r.randrange(256)))
        o.w(pl + 0xEB, 2, pick(5, 50, 95, r.randrange(0x10000)))
        o.w(pl + 0x21E, 1, r.randrange(256))
        # the camera, its area, the world block
        o.w(0x195aa4, 4, CAM)
        camp = pick(CAM + 0x80, 0)
        o.w(CAM + 0x43, 4, camp)
        o.w(CAM + 0x80, 1, pick(1, 1, 0x2B, 0))
        o.w(CAM + 0x80 + 0x43, 4, 0)
        o.w(0x195ac4, 4, e.u32(0x195ac4))
        # building records: the world block's ([195BDC]) list (+2Bh) at RECS,
        # 1Ah each
        for i in range(6):
            rc = RECS + 0x1A * i
            o.w(rc + 0x18, 1, pick(*range(16), r.randrange(256)))
            o.w(rc + 0x19, 1, pick(0, 1, 2, 5, 12, 20, r.randrange(256)))
            o.w(rc + 0x12, 2, pick(0x2A, 0x6C, 0x29, 0x28, 0x1A2, r.randrange(0x400)))
            o.w(rc + 0x14, 4, r.getrandbits(32))
            o.w(rc + 8, 1, pick(0, 5, 10, r.randrange(256)))
        rec = RECS + 0x1A * r.randrange(6)
        o.w(0x196280, 1, pick(0, 1))
        o.w(0x1940d7, 1, r.randrange(256))
        o.w(0x1940d9, 1, r.randrange(256))
        # the building (A), its stock (kind 24h children)
        pic = pick(0x1234, 0x4A80, r.randrange(0x10000))
        ns = pick(0, 1, 3, 6)
        link(o, A, 0x2B, 0, 0)
        o.w(A + 0x3F, 4, STOCK if ns else 0)
        link(o, DOOR, 0x2B, 0, 0)
        for i in range(ns):
            s = STOCK + 0x100 * i
            link(o, s, pick(0x24, 0x24, 0x24, 2), A, STOCK + 0x100 * (i + 1) if i + 1 < ns else 0,
                 STOCK + 0x100 * (i - 1) if i else 0)
            o.w(s + 0x1B, 2, pick(pic, pic, pic, r.randrange(0x10000)))
            o.w(s + 0x67, 2, pick(7, 7, 0x17, r.randrange(30)))
            o.w(s + 0x8A, 2, pick(0xFFFF, 0, r.randrange(0x10000)))
            o.w(s + 0x86, 2, r.choice(BOOKS) if r.random() < 0.85 else r.randrange(0x10000))
            o.w(s + 0x15, 1, r.randrange(256))
        # the visit's list
        nv = pick(0, 0, 1, 3)
        o.w(0x1a4c8c, 4, nv)
        for i in range(max(nv, 1)):  # (an empty list's first slot too)
            o.w(0x1a4b80 + 4 * i, 4, pick(pic, r.randrange(0x10000)))
        for i in range(4):  # the book list's ids (74ABA)
            o.w(0x190444 + 2 * i, 2, pick(r.randrange(0x8000), 0x8000 + r.randrange(0x8000)))
        o.w(0x1961f5, 1, pick(0, 0, 1))
        o.w(0x195c44, 4, BUF)
        # the data roots (books, quest files): the CD's and the hard disk's
        o.s(0x191834, b'd:\\dagger\\arena2\\\0' if r.random() < 0.9 else b'd:\\nowhere\\\0')
        o.s(0x1917e4, b'c:\\dagger\\arena2\\\0')
        o.w(0x195aec, 4, pick(A, DOOR))
        o.w(0x195f58, 2, r.randrange(0x10000))
        # factions: a little tree at FAC (12 records; TREE the first)
        o.w(0x19672c, 4, FAC)
        for i in range(12):
            f = FAC + 0x5C * i
            o.w(f, 1, pick(7, 7, 8, 0, 1, 0xE, 0xF, r.randrange(16)))
            o.w(f + 1, 1, pick(0xFF, 0, 1, 5, r.randrange(62)))
            o.w(f + 0x21, 2, pick(0x2A, 0x6C, 0x354, 0x1FE, 0x29, i + 0x100, r.randrange(0x400)))
            o.w(f + 0x50, 4, FAC + 0x5C * (i + 1) if i % 4 != 3 and i + 1 < 12 else 0)
            o.w(f + 0x54, 4, FAC + 0x5C * (i + 1) if i % 4 == 3 and i + 1 < 12 else 0)
            o.w(f + 0x58, 4, pick(0, 0, FAC + 0x5C * r.randrange(12)))
        o.w(0x196268, 1, pick(0, 1, 5, r.randrange(62)))
        o.w(FAC + 0x5C * r.randrange(12) + 1, 1, e.u8(0x196268))  # a faction of the region
        # the [195A00] list (7667A)
        o.w(0x195a00, 4, LIST)
        nl = pick(0, 1, 3)
        o.w(LIST + 0x3F, 4, LIST + 0x40 if nl else 0)
        for i in range(nl):
            a = LIST + 0x40 * (i + 1)
            o.w(a + 0x37, 4, LIST + 0x40 * (i + 2) if i + 1 < nl else 0)
            o.w(a + 0x49, 2, pick(0x2A, 0x6C, 0x354, r.randrange(0x400)))
        if op == 'talk':
            base = 0x18f061 + 0x50 * e.u8(0x196268)
            for i in range(0x1D):
                o.w(base + i, 1, pick(0, 0, 0, 1) if r.random() < 0.8 else 0)
        # the person, standing in building BLD (kind 2Bh, +15h bit 0, its record
        # index +1Bh) or not
        o.w(NPC, 1, pick(8, 8, 0x35, 2))
        o.w(NPC + 0x26, 1, pick(0, 0, 0, 1, r.randrange(256)))
        o.w(NPC + 0x43, 4, pick(BLD, BLD, 0))
        o.w(NPC + 0x47, 2, pick(0x354, 0x2A, 0x6C, 0x1FE, 0, 0xFFFF, 0x100 + r.randrange(12), r.randrange(0x400)))
        o.w(NPC + 0x49, 1, pick(0, 8, 0x80, 0x88, r.randrange(256)))
        o.w(BLD, 1, 0x2B)
        o.w(BLD + 0x15, 2, pick(1, 1, 0))
        o.w(BLD + 0x1B, 2, pick(0, 1, 2, 3, 4, 5, 0xFFFF))
        o.w(BLD + 0x43, 4, 0)
        o.w(0x195bdc, 4, WB)
        o.w(WB + 0x2B, 4, RECS)
        o.w(0x1997ae, 1, pick(0, 0, 1))
        o.w(0x196274, 1, pick(0, 0x1A, 0x1B, 0x1C, r.randrange(256)))
        o.w(0x12ac00, 1, pick(0, 0, 1))
        # the door and its pick record; the door's picture
        o.w(PICK + 4, 4, DOOR)
        o.w(DOOR, 1, pick(6, 0x2B, 0x38, 0x2B, 2, 8, 0x12, 0x20, 0x21, 0x22, 0x2C, 0x35, r.randrange(256)))
        o.w(DOOR + 0x43, 4, pick(BLD, BLD, 0))
        o.w(DOOR + 0x19, 2, pick(0, e.u16(pl + 0xEB), r.randrange(0x10000)))
        o.w(0x195dc0, 4, DOOR)
        o.w(DOOR + 2, 2, pick(0x38, 0x47, 0x48, 0x4A, 0x51, 0x5F, 0x14B, 0x4A + 100, r.randrange(0x200)) << 7
            | pick(0, 1, 3, 4, r.randrange(128)))
        o.w(0x195d54, 4, pick(pic, r.randrange(0x10000)))
        o.w(0x1959e8, 4, pick(0, 1))
        o.w(0x195b40, 4, pick(0, 0, 0, DOOR + 0x80))
        o.w(DOOR + 0x80 + 0x4E, 1, pick(3, 1))
        if aim == 'held':
            # a spell held for release: the fill under the door, or a fresh
            # pool object (zeroed) with its type, element, spell record
            # words and caster planted
            held = DOOR + 0x80
            if pick(0, 1):
                held = o.c(SHELF, 0x90)
                for off, width, v in [(0x4E, 1, pick(3, 3, 1, 2, 0)), (0x4F, 1, pick(0, 1, 2, 3, 4, 5)),
                                      (0x47, 4, r.getrandbits(32)), (0x50, 4, pick(0, CAM, DOOR)),
                                      (0x54, 2, r.randrange(0x40)), (0x56, 2, pick(0, 0x800, r.randrange(0x10000))),
                                      (0x7, 4, r.getrandbits(32)), (0xB, 4, r.getrandbits(32)),
                                      (0xF, 4, r.getrandbits(32))]:
                    o.w(held + off, width, v)
            else:
                o.w(held + 0x4E, 1, pick(3, 1, 2))
            o.w(0x195b40, 4, held)
        o.w(0x120290, 4, pick(0, 0x80, 0x81, r.randrange(0x200)))
        o.w(0x196a88, 4, r.getrandbits(32))
        for k in range(0x15):
            o.w(0x187644 + 2 * k, 2, e.u16(0x187644 + 2 * k))
        k = n // len(OPS)
        if op == 'talk' and r.random() < 0.6:
            # aim at the building kinds' arms: no quest, in a building with a
            # record of each kind, a faction of the person's word that is not
            # a daedra's, serving or not; every third a guild hall's faction
            o.w(NPC + 0x26, 1, 1)
            o.w(NPC + 0x43, 4, BLD)
            o.w(BLD + 0x15, 2, 1)
            i = k % 6
            o.w(BLD + 0x1B, 2, i)
            o.w(RECS + 0x1A * i + 0x18, 1, k % 17)
            f = FAC + 0x5C * (k % 12)
            o.w(f, 1, pick(0, 1, 7))
            o.w(f + 0x58, 4, pick(0, 0, FAC + 0x5C * ((k + 5) % 12)))
            o.w(f + 0x21, 2, pick(0x2A, 0x6C, 0x29, 0x100 + k % 12, 0x100 + k % 12))
            o.w(NPC + 0x47, 2, e.u16(f + 0x21) | pick(0, 8) if e.u16(f + 0x21) >= 0x100 else e.u16(f + 0x21))
            o.w(NPC + 0x49, 1, pick(0, 8, 0x88))
            o.w(0x196274, 1, 0)
        if op == 'talk' and r.random() < 0.1:  # an unknown faction word: low memory's byte read
            o.w(NPC + 0x26, 1, 1)
            o.w(NPC + 0x47, 2, pick(0xFFFF, 0))
            o.w(0, 1, pick(8, 0))
        if op in ('door', 'activate') and r.random() < 0.6:
            # aim at the doors: a building's or a dungeon's, each picture
            # archive and record, on foot in a town
            o.w(DOOR, 1, pick(6, 0x2B, 0x38))
            o.w(DOOR + 0x43, 4, pick(BLD, BLD, 0))
            o.w(BLD + 0x15, 2, 1)
            i = k % 6
            o.w(BLD + 0x1B, 2, i)
            arch = (0x38, 0x47, 0x48, 0x4A, 0x51, 0x5F, 0x14B, 0x4A + 100, 0x4B)[k % 9]
            o.w(DOOR + 2, 2, arch << 7 | pick(3, 3, 0, 1, 4, 5))
            if arch == 0x5F:
                # leaving the dungeon (86D37) from an area the world is in: its
                # index +1Bh by the case number (no draw), FFFFh none
                o.w(e.u32(0x195ac4) + 0x1B, 2, (0, 1, 2, 0xFFFF)[n % 4])
            o.w(pl + 0x40, 2, pick(0, 0, 0x200))
            o.w(CAM + 0x80, 1, pick(1, 1, 0))
            o.w(0x120290, 4, pick(0, 0x80))
            o.w(0x195b40, 4, 0)
            o.w(0x1959e8, 4, pick(1, 1, 0))
            if r.random() < 0.3:  # a closed house picked open (135E6 at 13h)
                o.w(DOOR + 2, 2, 0x48 << 7 | 3)
                o.w(DOOR + 0x43, 4, BLD)
                o.w(pl + 0x89, 1, 0)
                o.w(pl + 0xEB, 2, pick(90, 95, 100, 0x5F + 0x13 * 5, r.randrange(200)))
                o.w(RECS + 0x1A * i + 8, 1, 0)
                o.w(RECS + 0x1A * i + 0x12, 2, 0x100)
                o.w(RECS + 0x1A * i + 0x18, 1, pick(0x10, 0x10, 5))
            if r.random() < 0.2:  # a house's door whose kind is 187644's table's last
                o.w(DOOR + 2, 2, 0x4A << 7 | 3)
                o.w(DOOR + 0x43, 4, BLD)
                o.w(pl + 0x40, 2, 0)
                o.w(CAM + 0x43, 4, CAM + 0x80)
                o.w(CAM + 0x80, 1, 1)
                o.w(RECS + 0x1A * i + 0x12, 2, e.u16(0x187644 + 2 * pick(0x14, 0x14, 9, 0x15)))
        want = None
        if op == 'house' and r.random() < 0.3:
            # a house not yet stocked: the extra item's roll (1..100 under 25)
            # set on its boundary
            o.w(rec + 0x18, 1, 0)
            o.w(A + 0x3F, 4, 0)
            o.w(0x1a4c8c, 4, 0)
            want = pick(24, 25, 26)
        if op == 'activate' and r.random() < 0.5:
            # each kind's handler: out of reach, nothing held
            o.w(0x195b40, 4, 0)
            o.w(0x120290, 4, 0x81)
            o.w(DOOR, 1, (2, 6, 8, 0x12, 0x20, 0x21, 0x22, 0x23, 0x2B, 0x2C, 0x35, 0x38, 0x37)[k % 13])
        if op in ('shop', 'house') and n % 5 == 0:
            # a bad weapon pointer: the shelf's window (922F6) faults in 98F7A
            # (by the case number, no draw)
            o.w(pl + 0x1BB, 4, 0xF1000000)
        if aim == 'leavebad':
            # a dungeon's exit door answered no (1959E8 = 0 sets [196271] to
            # 2): the area is left (86D37), whose 4105A deletes the people;
            # the one person's pool header is spoiled in two of three, so
            # 6A0D4 reports the bad pointer in the fatal box (50069) and the
            # game ends
            o.w(DOOR, 1, pick(6, 0x2B, 0x38))
            o.w(DOOR + 0x43, 4, 0)  # no building: the exit door's arm
            o.w(DOOR + 2, 2, 0x5F << 7 | pick(3, 0, 1, 4))
            o.w(e.u32(0x195ac4) + 0x1B, 2, pick(0, 1, 2))
            o.w(pl + 0x40, 2, 0)
            o.w(CAM + 0x80, 1, 1)
            o.w(0x120290, 4, 0)
            o.w(0x195b40, 4, 0)
            o.w(0x1959e8, 4, 0)
            # the player's entity moves to the world (8E005 unlinks it): clean
            # sibling links
            ent = e.u32(0x195aa4)
            o.w(ent + 0x37, 4, 0)
            o.w(ent + 0x3B, 4, 0)
            person = o.c(e.u32(0x195ac4), pick(0x10, 0x40))
            o.w(0x1996f4, 4, 1)
            o.w(0x199670, 4, person)
            spoil = pick('magic', 'flags', 'none')
            if spoil == 'magic':
                o.w(person - 0x12, 4, pick(0x69696968, 0, 0x96969696))
            elif spoil == 'flags':
                o.w(person - 2, 2, pick(3, 0x8001, 2))
        if aim == 'pool':
            exhaust(o)
        if aim == 'misc' and n % 4 == 0:
            # a house's door indoors (the camera's area not kind 1): 873DE
            # and [196263] cleared - set first so the clearing shows
            i = r.randrange(6)
            o.w(DOOR, 1, 0x2B)
            o.w(DOOR + 0x43, 4, BLD)
            o.w(BLD + 0x15, 2, 1)
            o.w(BLD + 0x1B, 2, i)
            o.w(DOOR + 2, 2, 0x4A << 7 | pick(3, 0, 1))
            o.w(pl + 0x40, 2, 0)
            o.w(CAM + 0x43, 4, CAM + 0x80)
            o.w(CAM + 0x80, 1, pick(0, 2, 0x2B))
            o.w(0x196263, 1, pick(1, 0xFF))
            o.w(0x120290, 4, 0)
            o.w(0x195b40, 4, 0)
        if aim == 'misc' and n % 4 == 1:
            # a closed house picked open (48h record 3, 135E6 at 13h) with a
            # sure lockpick: the treasure (5FA0E 0Eh) for a player whose
            # +40h word has bit 0 (female), bit 1 or bit 8 set
            i = r.randrange(6)
            o.w(DOOR, 1, 0x2B)
            o.w(DOOR + 0x43, 4, BLD)
            o.w(BLD + 0x15, 2, 1)
            o.w(BLD + 0x1B, 2, i)
            o.w(DOOR + 2, 2, 0x48 << 7 | 3)
            o.w(pl + 0x40, 2, pick(1, 0x101, 0x100, 2, 3, 0))
            o.w(pl + 0x89, 1, 0)
            o.w(pl + 0xEB, 2, pick(190, 255, 100))
            o.w(RECS + 0x1A * i + 8, 1, 0)
            o.w(RECS + 0x1A * i + 0x12, 2, 0x100)
            # kind 9 makes enter_house's own two objects (and 0, on a roll)
            o.w(RECS + 0x1A * i + 0x18, 1, pick(0x10, 5, 0, 9, 9))
            o.w(RECS + 0x1A * i + 0x19, 1, pick(0, 0, 1, 5, 12, 20))
            o.w(0x120290, 4, 0)
            o.w(0x195b40, 4, 0)
            o.w(0x1a4c8c, 4, 0)  # not visited this trip: enter_house stocks it
            room = pick(0, 1, 2)
            if room == 1:
                # no room in the pool: the treasure's first item ends the
                # game in the box
                exhaust(o)
            elif room == 2:
                # room for one 6Bh object (a free block of exactly the C4h
                # 69F8A needs): the treasure's gold takes it, and the house's
                # own stock (enter_house) finds none
                exhaust(o)
                o.w(0x30E000 + 0xC, 4, 0xC4)
                o.w(0x30E000 + 0x10, 2, 0)
        if aim == 'misc' and n % 4 == 2:
            # a bookshop (record kind 0Ah, 0Bh, 0Eh) with a book on the
            # shelf, and the disk tables' directory list ([1A49F8]) moved to
            # the top of memory: 6D13E's walk for the book's file (75172)
            # runs off the address space
            o.w(rec + 0x18, 1, pick(0xA, 0xB, 0xE))
            # the building's stock one book of this picture (group 7), which
            # 74AF2 moves onto the shelf
            book = r.choice(BOOKS)
            link(o, STOCK, 0x24, A, 0)
            o.w(A + 0x3F, 4, STOCK)
            o.w(STOCK + 0x1B, 2, pic)
            o.w(STOCK + 0x67, 2, 7)
            o.w(STOCK + 0x8A, 2, 0xFFFF)
            o.w(STOCK + 0x86, 2, book)
            # a one-entry file table naming the book's file, so the walk
            # starts; the directory list at the top of memory, or a real
            # one-entry list (its limit past the entry)
            o.s(0x30E100, b'BOK%05d.TXT\0' % book)
            o.w(0x1A4A00, 4, 0x30E100)
            o.w(0x1A4A08, 4, 1)
            o.s(0x30E200, b'\0' + (0x7FFFFFFF).to_bytes(4, 'little'))
            o.w(0x1A49F8, 4, pick(0x1FFFFFE, 0x1FFFFFC, 0x30E200))
        if aim == 'misc' and n % 4 == 3:
            # a shop's door (47h, 51h; record under 4) on foot: 7499C enters
            # the building by its record's kind, whose first object finds
            # the pool exhausted in two of three
            i = r.randrange(6)
            o.w(DOOR, 1, 0x2B)
            o.w(DOOR + 0x43, 4, BLD)
            o.w(BLD + 0x15, 2, 1)
            o.w(BLD + 0x1B, 2, i)
            o.w(DOOR + 2, 2, pick(0x47, 0x51) << 7 | pick(0, 1, 3))
            o.w(RECS + 0x1A * i + 0x18, 1, pick(5, 10, 0, 2, 3, 6))
            o.w(pl + 0x40, 2, 0)
            o.w(0x120290, 4, 0)
            o.w(0x195b40, 4, 0)
            if pick(0, 1, 1):
                exhaust(o)
        if aim in ('look', 'keeper'):
            # a block's object looked at from outside (75E7B/76503 -> 7653C):
            # its parent a block (kind 26h) under a building with a record
            # (7DF35), the record's kind (17h passed over; 1 and 0Eh on not
            # told their hours) and, for kind 38h, the screen and the model
            i = r.randrange(6)
            blk = DOOR + 0x90
            o.w(DOOR, 1, pick(6, 6, 0x38))
            o.w(DOOR + 0x43, 4, pick(blk, blk, blk, BLD))
            o.w(blk, 1, 0x26)
            o.w(blk + 0x43, 4, BLD)
            o.w(BLD, 1, 0x2B)
            o.w(BLD + 0x15, 2, pick(1, 1, 1, 0))
            o.w(BLD + 0x1B, 2, pick(i, i, i, 0xFFFF))
            o.w(0x195bdc, 4, WB)
            o.w(WB + 0x2B, 4, RECS)
            o.w(RECS + 0x1A * i, 2, pick(0x10, 0x1234, 0x7FFF))
            o.w(RECS + 0x1A * i + 0x18, 1, pick(0, 1, 2, 5, 9, 0xD, 0xE, 0xF, 0x17))
            o.w(0x196276, 1, pick(0, 3, 4, 5))
            o.w(PICK + 0xE, 2, pick(0x1A1, 0x1A1, 0x1A2, 0))
            o.w(PICK + 0x10, 2, pick(0x27, 0x27, 0x28))
            o.w(0x195b40, 4, 0)
            o.w(0x120290, 4, 0x81)
        if aim == 'keeper':
            # the look's building named through 8BD50's default arm (kinds 4,
            # 11h on, not 17h): its keeper (342E3) a running quest's person
            # (+5Bh) or place (block +14h, the same offset) - or nobody
            i = e.u16(BLD + 0x1B) if e.u16(BLD + 0x1B) < 6 else 0
            o.w(BLD + 0x1B, 2, i)
            o.w(BLD + 0x15, 2, 1)
            o.w(DOOR, 1, 6)
            o.w(DOOR + 0x43, 4, DOOR + 0x90)
            rec = RECS + 0x1A * i
            o.w(rec, 2, pick(0x10, 0x1234, 0x7FFF))
            o.w(rec + 0x12, 2, pick(0x354, 0x100, 0x6C, 0x2A, 0))
            bid = r.getrandbits(32)
            if bid == e.u32(player + 0x74):
                bid ^= 1
            o.w(rec + 0x14, 4, bid)
            o.w(rec + 0x18, 1, pick(4, 0x11, 0x12, 0x13, 0x14, 0x16, 0x18, 0x1A))
            q = LIST + 0x80  # not +40h: its kind byte would land in LIST's +3Fh dword
            blk = q + 0x47
            o.w(LIST + 0x3F, 4, q)
            o.w(q, 1, pick(0xE, 0xE, 0xE, 0xD))
            o.w(q + 0x37, 4, 0)
            npeople, nplaces = pick(1, 2, 3), pick(0, 1, 2)
            o.w(blk + 0x18, 2, npeople)
            o.w(blk + 0x16, 2, nplaces)
            o.w(blk + 0x24 + 2 * 4, 2, 0x40)
            o.w(blk + 0x24 + 2 * 3, 2, 0x90)
            who = pick('person', 'person', 'place', 'none')
            hit = r.randrange(npeople)
            for j in range(npeople):
                at = blk + 0x40 + 0x18 * j
                o.w(at + 2, 1, pick(0, 0x40, r.randrange(256)))
                o.w(at + 0x10, 4, NPC if who == 'person' and j == hit else pick(0, A))
            for j in range(nplaces):
                at = blk + 0x90 + 0x14 * j
                o.w(at + 2, 2, pick(0, 0x4000, r.randrange(0x10000)))
                o.w(at + 0xC, 4, A if who == 'place' and j == nplaces - 1 else CAM)
            o.w(A + 0x5B, 4, bid if who == 'place' else bid ^ 0x100)
            o.w(CAM + 0x5B, 4, bid ^ 0x200)
            o.w(NPC + 0x5B, 4, bid if who == 'person' else bid ^ 0x400)
            o.w(NPC, 1, pick(8, 0x29, 0x35))
            o.w(NPC + 0x15, 1, pick(0, 4, r.randrange(256)))
            o.w(NPC + 0x2B, 4, r.getrandbits(32))
        if aim == 'frontdoor':
            # a house's front door (87281) on foot, outdoors, its record of a
            # kind under 11h (86F50 asks 4B28C whether it is open): the
            # camera's parent chain runs on to a bad pointer in half, so
            # 4B28C's guarded walk faults inside the front door
            i = r.randrange(6)
            o.w(DOOR, 1, 0x2B)
            o.w(DOOR + 0x43, 4, BLD)
            o.w(BLD + 0x15, 2, 1)
            o.w(BLD + 0x1B, 2, i)
            o.w(DOOR + 2, 2, 0x4A << 7 | 3)
            o.w(pl + 0x40, 2, 0)
            o.w(CAM + 0x43, 4, CAM + 0x80)
            o.w(CAM + 0x80, 1, 1)
            o.w(CAM + 0x80 + 0x43, 4, pick(0xF2000000, 0xF2000000, 0))
            o.w(RECS + 0x1A * i + 0x18, 1, pick(0, 5, 0x10, 0x11))
            o.w(RECS + 0x1A * i + 0x12, 2, pick(0x100, 0x1A2, 0x29))
            o.w(0x120290, 4, 0)
            o.w(0x195b40, 4, 0)
        state['yes'] = pick(1, 0, 2)
        queues.clear()
        for a in ANSWERED:
            queues[a] = [pick(0, 0, 1, r.getrandbits(16)) for _ in range(3)]
        ansline = '%x ' % state['yes'] + ' '.join('%x=%s' % (a, ','.join('%x' % v for v in queues[a]))
                                                 for a in ANSWERED)
        mq['way'], mq['col'] = [], []
        if aim == 'held':
            # the missile's way blocked (23EC2) and its moves (219B8)
            mq['way'] = [pick(0, 0, 1, 2) for _ in range(4)]
            mq['col'] = [pick(0, 0, 2, 8, 1) for _ in range(4)]
            ansline += ' 23ec2=%s 219b8=%s' % (','.join('%x' % v for v in mq['way']),
                                                ','.join('%x' % v for v in mq['col']))
        seed = r.getrandbits(32)
        while want is not None and ((seed * 0x41C64E6D + 0x3039) >> 16 & 0x7FFF) % 100 + 1 != want:
            seed = r.getrandbits(32)
        e.w32(emu.RAND_SEED, seed)
        calls.clear()
        args = []
        try:
            if op in ('shop', 'house', 'enter'):
                args = [A, rec, pic]
                res = e.call({'shop': 0x74c81, 'house': 0x74eca, 'enter': 0x7499c}[op], eax=A, edx=rec, ebx=pic)
            elif op == 'restock':
                args = [A, pick(7, 0xFFFFFFFF, 0x17), pic]
                res = e.call(0x74af2, eax=args[0], edx=args[1], ebx=args[2])
            elif op == 'putback':
                res = e.call(0x74c10)
            elif op == 'visited':
                args = [pick(pic, r.randrange(0x10000))]
                res = e.call(0x76a32, eax=args[0])
            elif op == 'title':
                args = [BUF, r.choice(BOOKS) if r.random() < 0.8 else pick(99999, r.randrange(0x10000))]
                res = e.call(0x75172, eax=BUF, edx=args[1])
            elif op == 'book':
                args = [r.randrange(4)]
                res = e.call(0x74aba, eax=args[0])
            elif op == 'talk':
                args = [NPC]
                res = e.call(0x751db, eax=NPC)
            elif op == 'person':
                args = [NPC]
                res = e.call(0x756c6, eax=NPC)
            elif op == 'first':
                args = [NPC + 0x47]
                res = e.call(0x4cd80, eax=NPC + 0x47)
            elif op == 'screen':
                args = [pick(0x758f0, 0x767a6, 0x75b7a), pick(0, 1, 0x17628f)]
                res = e.call(args[0], eax=args[1])
            elif op == 'door':
                args = [PICK]
                res = e.call(0x7461d, eax=PICK)
            else:
                args = [PICK, DOOR]
                res = e.call(0x74024, eax=PICK, edx=DOOR)
            res = '%x' % res
        except (emu.Fault, emu.Hang) as x:
            if os.environ.get('WHY'):
                sys.stderr.write('%d %s %s\n' % (n, op, x))
            res = 'fault'
        except emu.GameExit:
            res = 'exit'
        ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in BUFS) + ' %s %x' % (
            pw.digests(), e.u32(emu.RAND_SEED))
        print('%d %s %x | %s | %s | %s | %s | %s | %s' % (
            n, op, seed, ' '.join(o.ops), ansline, ' '.join('%x' % v for v in args) or '-',
            res, ' ; '.join(calls) or '-', ds))


for n in range(count):
    case(n, r)

# aim 1 (its own stream, after the random cases): the front door's
# guarded callee (4B28C's walk) faulting - see case()
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 60):
    case(n, ra, aim='frontdoor')

# aim 2 (its own stream, after aim 1): leaving the dungeon at its exit
# door with a spoiled person in the area's list - see case()
rb = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(count + 60, count + 120):
    case(n, rb, aim='leavebad')

# aim 3 (its own stream, after aim 2): a shop or house entered with the
# object pool exhausted - see case()
rc = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 3)
for n in range(count + 120, count + 160):
    case(n, rc, aim='pool')

# aim 4 (its own stream, after aim 3): an indoor house door, a picked-open
# house's treasure by the player's +40h bits, a bookshop whose book walk
# runs off memory - see case()
rd = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 4)
for n in range(count + 160, count + 280):
    case(n, rd, aim='misc')

# aim 5 (its own stream, after aim 4): looking at a block's object from
# outside (7653C: the town map's note, the name, the hours) - see case()
re_ = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 5)
for n in range(count + 280, count + 400):
    case(n, re_, aim='look')

# aim 6 (its own stream, after aim 5): the look's building named by its
# keeper (342E3 through 8BD50's default arm) - see case()
rf = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 6)
for n in range(count + 400, count + 520):
    case(n, rf, aim='keeper')

# aim 7 (its own stream, after aim 6): activating with a spell held for
# release ([195B40]): an area spell (type 3) going off at the camera with
# its hits cast, or a missile let go at the cursor - run for real
# (src/missile.rs); see case()
rg = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 7)
for n in range(count + 520, count + 640):
    case(n, rg, aim='held')
