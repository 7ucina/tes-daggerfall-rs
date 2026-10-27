"""tavern.c and objcode.c's markers (tests/tavern.rs): the tavern screen's
open 1EE84, frame 1EF2E and close 1F0C5, its buttons (room 1F15D, back to
talk 1F4FE, food 1F3BC, the empty 1F4E6), the day count 1F1C2, paying
1F32D, a meal 1F40E, the room (rented 1F5FD, days left 1F653, extended
1F6BB, booked 1F592, used 1F525); the markers' finds 9A022, 9A0A0, 9A139
(their visit 99D75) and the grid square 9A915.

Each case restores a pool-backed world (harness/poolworld.py) with the
player, fills the fixed buffers from fill(case*16+k) and applies
overrides ('addr:width:value'; 'addr:c:size' a pool child; 'addr:a:size'
a heap block, A00AF, its address written at addr). Callees outside these
(and talk's start 15674 behind 756C6) are stubbed and logged as 'addr
regs'; the ones whose value is used answer from per-address queues in the
line. The haggle (9784E, 97A85, 97B2A), the question box 7DDC9, the
knights' test 71331, the holidays 4A98C, the plain talk 756C6 (its quest
events 4BBD8) and the heap run for real.

Line: case op seed | overrides | answers | args | result | calls |
digests: the buffers, DGROUP, the arena, the arena top, the seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from unicorn import UC_HOOK_CODE  # noqa: E402
import emu  # noqa: E402
from fill import fill  # noqa: E402
from fill import fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

REC, CAM, AREA, MK, LST, WORLD, NPC, FAC = (0x300000, 0x301000, 0x301800, 0x302000, 0x304000, 0x305000,
                                           0x305800, 0x306000)
BUFS = [(REC, 0x40), (CAM, 0x100), (AREA, 0x100), (MK, 0x1000), (LST, 0x400), (WORLD, 0x40), (NPC, 0x100),
        (FAC, 0x5C * 6)]
OPS = ['frame'] * 8 + ['open', 'close', 'room', 'rent', 'rent', 'rent', 'pay', 'pay', 'food', 'buy', 'buy',
                       'talk', 'rented', 'left', 'extend', 'book', 'use', 'first', 'nth', 'nth', 'random',
                       'random', 'grid']
STUBS = {0x12b136: 0, 0x42f0f: 1, 0x6cb53: 2, 0x142790: 0, 0x8c4e4: 1, 0x3f09f: 2, 0x3ec2a: 2, 0x7d3ca: 1,
         0x7d5d9: 0, 0x144f68: 4, 0x69938: 3, 0x12db50: 1, 0x59973: 1, 0x31843: 3, 0x2c406: 1, 0x4cb5d: 1,
         0x15674: 1}
REGS = ('eax', 'edx', 'ebx', 'ecx')
ANSWERED = (0x42f0f, 0x6cb53, 0x7d5d9)
BUTTONS = 0x179e24
TAVERN_C = 0x170569

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
calls, queues, state = [], {}, {'yes': 0}


def stub(addr, n):
    def fn(m):
        regs = ['%x' % m.reg(x) for x in REGS[:n]]
        if addr == 0x144f68:  # its fifth argument on the stack (ret 4)
            regs.append('%x' % m.u32(m.reg('esp') + 4))
            m.pop_args = 4
        calls.append(' '.join(['%x' % addr] + regs))
        if addr == 0x12b136:  # the wait: the flag clears
            m.w8(0x12ac00, 0)
        if addr == 0x3f09f and m.reg('edx') == 5:  # the question's box answers
            m.w8(0x196271, state['yes'])
        q = queues.get(addr)
        m.set_reg('eax', q.pop(0) if q else 0)
    return fn


for a, n in STUBS.items():
    e.stub(a, stub(a, n))


# The original spins at 1F107 until the key byte [142309] clears and at
# 1F1AA until [142324] does - the keyboard interrupt's work, absent here:
# a code hook at the spin is that interrupt letting the key go (logged as
# the spinning address; the port calls BuildingHooks::call there).
def key_release(key):
    def fn(uc, addr, size, data):
        if e.u8(key) != 0:
            e.flush_logs()
            calls.append('%x' % addr)
            e.w8(key, 0)
    return fn


e.uc.hook_add(UC_HOOK_CODE, key_release(0x142309), begin=0x1f107, end=0x1f107)
e.uc.hook_add(UC_HOOK_CODE, key_release(0x142324), begin=0x1f1aa, end=0x1f1aa)

# clocks falling on holidays 1 (free) and 25h (half price), for regions 0..3
pw.restore()
HOLIDAY = {}
for day in range(360):
    for reg in range(4):
        h = e.call(0x4a98c, eax=day * 1440 + 600, edx=reg)
        if h in (1, 0x25):
            HOLIDAY.setdefault(h, []).append((day * 1440 + 600, reg))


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

    def f(self, at, size, seed):
        """fill(seed, size) written at `at`."""
        e.write(at, fill(seed, size))
        self.ops.append('%x:f:%x:%x' % (at, size, seed))

    def a(self, at, size):
        """A00AF(size, tavern.c, 1): a heap block, its address at `at`."""
        p = e.call(0xa00af, eax=size, edx=TAVERN_C, ebx=1)
        e.w32(at, p)
        self.ops.append('%x:a:%x' % (at, size))
        return p


def pick(*vals):
    return r.choice(vals)


def marker_word(kind):
    """An editor flat's record word: archive C7h, record 2 + kind."""
    return 0xC7 << 7 | ((kind + 2) & 0x1F) | pick(0, 0x20, 0x40)


far = [0]


def markers(o, aim):
    """The area's objects at MK: flats (22h), blocks with lists (2Bh, at
    LST), a dungeon block (38h) and others, linked as siblings; their
    positions near the world object's so the grid read stays inside."""
    n = pick(0, 1, 3, 5, 7) if not aim else pick(3, 5, 7)
    o.w(AREA + 0x3F, 4, MK if n else 0)
    wx, wz = e.u32(WORLD + 7), e.u32(WORLD + 0xF)
    for i in range(n):
        a = MK + 0x200 * i
        kind = pick(0x22, 0x22, 0x2B, 0x38, 0x2A, 0x2C, 2) if not aim else pick(0x22, 0x22, 0x2B, 0x38)
        o.w(a, 1, kind)
        o.w(a + 0x37, 4, MK + 0x200 * (i + 1) if i + 1 < n else 0)
        o.w(a + 0x3F, 4, 0)
        o.w(a + 0x15, 2, pick(0, 0, 1))
        o.w(a + 0x1F, 4, r.getrandbits(32))
        o.w(a + 7, 4, wx + r.randrange(0, 0x7C00) if r.random() < (0.95 - far[0]) else r.getrandbits(32))
        o.w(a + 0xF, 4, wz + r.randrange(0, 0x7C00))
        o.w(a + 0xB, 4, r.getrandbits(32))
        if kind == 0x22:
            o.w(a + 0x1B, 2, marker_word(pick(2, 2, 1, 3)) if r.random() < 0.85 else r.randrange(0x10000))
        elif kind == 0x2B:
            cnt = pick(0, 1, 3, 6)
            o.w(a + 0x48, 1, cnt)
            lst = LST + 0x80 * (i % 8)
            o.w(a + 0x50, 4, lst)
            for j in range(cnt):
                ent = lst + 0x11 * j
                o.w(ent, 4, wx + r.randrange(0, 0x7C00) if r.random() < (0.95 - far[0]) else r.getrandbits(32))
                o.w(ent + 4, 4, r.getrandbits(32))
                o.w(ent + 8, 4, wz + r.randrange(0, 0x7C00))
                o.w(ent + 0xC, 2, marker_word(pick(2, 2, 0)) if r.random() < 0.8 else r.randrange(0x10000))
        elif kind == 0x38:
            cnt = pick(0, 1, 2, 4)
            o.w(a + 0x17, 2, cnt)
            sel = pick(0, 0, 1)
            o.w(a + 0x1B, 2, sel)
            base = a + 0x47 + sel * 0x42
            for j in range(cnt):
                ent = base + 0x11 * j
                if ent + 0x11 > a + 0x200:
                    break
                o.w(ent, 4, wx + r.randrange(0, 0x7C00) if r.random() < (0.95 - far[0]) else r.getrandbits(32))
                o.w(ent + 4, 4, r.getrandbits(32))
                o.w(ent + 8, 4, wz + r.randrange(0, 0x7C00))
                o.w(ent + 0xC, 2, marker_word(pick(2, 2, 3)) if r.random() < 0.8 else r.randrange(0x10000))
    return n


for n in range(count):
    pw.restore()
    player = pw.player(0x300)
    o = Over()
    for k, (a, size) in enumerate(BUFS):
        e.write(a, fill(n * 16 + k, size))
    op = r.choice(OPS)
    k = n // len(OPS)
    aim = r.random() < 0.6
    # the eve of Heart's Day, one night, no knight: a stay ending on the day
    eve = aim and op in ('rent', 'frame') and r.random() < 0.2
    pl = player + 0x47
    clock = pick(r.getrandbits(32), r.randrange(0, 518400 * 3), 45 * 1440 + r.randrange(-2880, 2880),
                 r.randrange(0, 518400))
    region = pick(0, 1, 2, 3, r.randrange(62))
    if aim and r.random() < 0.5 and op in ('buy', 'frame', 'rent'):
        clock, region = r.choice(HOLIDAY[pick(1, 0x25)])
    o.w(0x195bf4, 4, clock)
    o.w(0x196268, 1, region)
    # the player's record: gold, fatigue and its most, the last meal
    o.w(pl + 0x85, 4, pick(0, 1, 3, 7, 14, 50, 1000, r.getrandbits(32)))
    mx = pick(10, 100, 300, r.randrange(0x10000))
    o.w(pl + 0x7E, 2, mx)
    o.w(pl + 0x7C, 2, pick(0, mx, mx - 1, mx - 3, r.randrange(0x10000)))
    o.w(pl + 0x205, 4, clock - pick(0, 0xEF, 0xF0, 0xF1, 5000, r.getrandbits(32)))
    o.w(pl + 0xF1, 2, pick(5, 50, 95, r.randrange(101)))  # mercantile
    o.w(pl + 0x2A, 2, pick(5, 50, 95, r.randrange(101)))  # personality
    # the knightly order: a membership (kind 0Ah, guild bit 40h) of a faction
    # here or elsewhere, by rank
    o.w(0x19672c, 4, FAC)
    for i in range(6):
        f = FAC + 0x5C * i
        o.w(f, 1, pick(0, 1, 7))
        o.w(f + 1, 1, pick(region, region, (region + 1) & 0xFF))
        o.w(f + 0x21, 2, 0x100 + i)
        o.w(f + 0x50, 4, FAC + 0x5C * (i + 1) if i + 1 < 6 else 0)
        o.w(f + 0x54, 4, 0)
        o.w(f + 0x58, 4, 0)
    for _ in range(0 if eve else pick(0, 0, 1, 2)):
        c = o.c(player, 0x60)
        o.w(c, 1, 0xA)
        o.w(c + 0x47, 1, pick(0, 2, 3, 4, 9))
        o.w(c + 0x49, 1, pick(0x40, 0x40, 1, 0x41, r.randrange(256)))
        o.w(c + 0x4A, 2, 0x100 + pick(0, 1, 2, 3, 4, 5, 9))
    # the tavern's record (its room), the shop's quality for the haggle
    o.w(0x195a9c, 4, REC)
    o.w(0x195af0, 4, pick(REC, REC, REC, 0))
    o.w(REC + 0xF, 1, pick(0, 2, 3, 6, 0xFF, r.randrange(256)))
    o.w(REC + 2, 4, clock + pick(-1, 0, 1, 0x5A0, 0x5A1, 0x59F, 0x5A0 * 349, 0x5A0 * 350, r.randrange(-0x10000, 0x10000)))
    o.w(REC + 7, 1, pick(0, 1, 2, 3, r.randrange(256)))
    o.w(REC + 0x19, 1, pick(1, 10, 20, r.randrange(256)))
    o.w(0x195d38, 4, pick(0, 2, 4))
    o.w(0x195d2c, 4, pick(0, 7, 100, r.getrandbits(16)))
    o.w(0x1aa5f7, 1, pick(0, 1))
    o.w(0x1940db, 1, pick(0, 0, 0x80))
    # the camera, its area's objects (the markers) and the grid
    o.w(0x195aa4, 4, CAM)
    o.w(CAM + 0x43, 4, pick(AREA, AREA, AREA, 0))
    o.w(0x195ac4, 4, WORLD)
    o.w(WORLD + 7, 4, pick(0, 0x10000, r.getrandbits(20)))
    o.w(WORLD + 0xF, 4, pick(0, 0x10000, r.getrandbits(20)))
    o.w(0x195ce0, 4, pick(0, 0x400, 0x3FF, r.randrange(0x8000)))
    o.w(0x195ce4, 4, pick(0, 0x400, 0x3FF, r.randrange(0x8000)))
    # every marker off the grid (the grid read in 9A0A0 then faults)
    far[0] = 0.95 if op == 'nth' and r.random() < 0.25 else 0
    markers(o, aim)
    # the grid (zero in the booted session) and the scratch flat filled
    if r.random() < 0.7:
        o.f(0x1940e4, 0x1000, n * 16 + 9)
    if r.random() < 0.7:
        o.f(0x195f6a, 0x47, n * 16 + 10)
    # the screen's state
    o.w(0x19626f, 1, pick(0, 0x14, 0x14, 8))
    o.w(0x196274, 1, pick(0x14, 0x14, 0x14, 8, 0, 0x13, 0x15, 0x20))
    o.w(0x190d23, 1, pick(0, 0, 1, 2, 3, 0xFF))
    o.w(0x1940d4, 1, pick(0, 0, 4, 1, 5, r.randrange(256)))
    o.w(0x12ac00, 1, pick(0, 1, 1))
    o.w(0x196279, 1, pick(0, 0, 1))
    o.w(0x142309, 1, pick(0, 0, 0, 0, 1))
    o.w(0x142324, 1, pick(0, 0, 0, 1))
    o.w(0x195b8c, 4, pick(0, 1, 2, 3, 7, 30, 350, 351, 0x10001, 0xFFFF8000, 0xFFFFFFFF, 0xFFFF0003,
                          r.getrandbits(32)))
    o.w(0x195d30, 4, pick(0, 7, 13, 100, r.getrandbits(32)))
    o.w(0x196271, 1, pick(0, 1, 2))
    pic = pick(0, 0x97979797, 1, 1, 1)
    if pic == 1:
        pic = o.a(0x196ac0, 0x40)
    else:
        o.w(0x196ac0, 4, pic)
    # the person behind the screen (756C6, through 1F4FE)
    o.w(0x195ce8, 4, NPC)
    o.w(NPC, 1, pick(8, 8, 2))
    o.w(NPC + 0x26, 1, pick(0, 1))
    o.w(NPC + 0x47, 2, pick(0, 0x100, r.randrange(0x400)))
    o.w(NPC + 0x49, 1, pick(0, 0x80))
    o.w(0x195a00, 4, 0)
    o.w(0x1961f5, 1, pick(0, 1))
    # the mouse at a button (or not)
    b = BUTTONS + 0xC * (k % 4)
    x0, y0, x1, y1 = (e.u16(b + 2 * i) for i in range(4))
    if aim and op == 'frame':
        mx_, my_ = pick((x0 + 1, y0 + 1), (x1 - 1, y1 - 1), (x0, y0 + 1), (x1, y1 - 1), (x0 + 1, y0),
                        (x1 - 1, y1), ((x0 + x1) // 2, (y0 + y1) // 2))
        o.w(0x12ac00, 1, 1)
        o.w(0x196279, 1, pick(0, 0, 0, 1))
        o.w(0x142309, 1, 0)
        o.w(0x142324, 1, 0)
        o.w(0x1940d4, 1, pick(0, 0, 0, 4, 5))
        o.w(0x190d23, 1, pick(0, 0, 0, 0, 0, 1, 2))
        o.w(0x196274, 1, 0x14)
    else:
        mx_, my_ = r.randrange(320), r.randrange(200)
    o.w(0x12ac04, 2, mx_)
    o.w(0x12ac06, 2, my_)
    if aim and op in ('rent', 'frame'):
        # the day count against the days left (350 in all) and Heart's Day
        o.w(0x195b8c, 4, pick(1, 1, 2, 3, 5, 350, 349, 351, 0))
        o.w(0x195bf4, 4, pick(44, 45, 46, 47, r.randrange(360)) * 1440 + r.randrange(1440)
            + 518400 * r.randrange(3))
        if r.random() < 0.25:  # a night on Heart's Day itself: nothing to pay
            o.w(0x195b8c, 4, 1)
            o.w(0x195bf4, 4, 45 * 1440 + r.randrange(1440) + 518400 * r.randrange(3))
        if eve:
            o.w(0x195b8c, 4, 1)
            o.w(0x195bf4, 4, 44 * 1440 + r.randrange(1440) + 518400 * r.randrange(3))
        o.w(REC + 2, 4, e.u32(0x195bf4) + pick(0, 1, 0x5A0, 0x5A0 * 5 + 1))
        o.w(REC + 0xF, 1, pick(2, 0, 3))
    if aim and op == 'pay':
        g = e.u32(pl + 0x85)
        o.w(0x195d30, 4, pick(g, g + 1, g - 1, 0))
        o.w(0x196271, 1, pick(0, 1, 2))
    if op == 'pay':
        # (a side stream, so the main one stays put) the days paid for, a
        # negative word among them: the stay's minutes are signed
        side = random.Random(n)
        o.w(0x190d64, 2, side.choice([1, 3, 0x8000, 0xFFFF, 0xFFF0]))
        o.w(0x195d30, 4, side.choice([0, 0, e.u32(pl + 0x85)]))
        o.w(0x196271, 1, side.choice([0, 1]))
    state['yes'] = pick(1, 0, 2)
    queues.clear()
    queues[0x42f0f] = [pick(0, 0, 1) for _ in range(2)] + [0]
    queues[0x6cb53] = [r.getrandbits(24)]
    queues[0x7d5d9] = [pick(0, 1, 2, 3, 4, 5, 0xFFFFFFFF, 0xFFFFFFFE, 73, 74, 81, 85, r.randrange(30))]
    ansline = '%x ' % state['yes'] + ' '.join('%x=%s' % (a, ','.join('%x' % v for v in queues[a]))
                                             for a in ANSWERED)
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    args = []
    addr = {'open': 0x1ee84, 'frame': 0x1ef2e, 'close': 0x1f0c5, 'room': 0x1f15d, 'rent': 0x1f1c2,
            'pay': 0x1f32d, 'food': 0x1f3bc, 'buy': 0x1f40e, 'talk': 0x1f4fe, 'rented': 0x1f5fd,
            'left': 0x1f653, 'extend': 0x1f6bb, 'book': 0x1f592, 'use': 0x1f525, 'first': 0x9a022,
            'nth': 0x9a0a0, 'random': 0x9a139, 'grid': 0x9a915}[op]
    if op == 'open':
        args = [pick(0, 1, 0x10000, 0x10001)]
    elif op == 'buy':
        # past the table (unchecked) the bytes run up to 108
        args = [pick(0, 1, 2, 3, 4, 5, 73, 74, 81, 85, r.randrange(40))]
    elif op in ('extend', 'book'):
        args = [pick(0x5A0, 0, 0x5A0 * 7, r.getrandbits(32))]
    elif op == 'first':
        args = [MK, pick(2, 2, 1, 3, 0)]
    elif op == 'nth':
        args = [MK, pick(2, 2, 0, 3), pick(0, 0, 1, 2, 3, 5)]
    elif op == 'random':
        args = [MK, pick(2, 2, 0, 3)]
    elif op == 'grid':
        args = [e.u32(WORLD + 7) + r.randrange(-0x400, 0x8000), e.u32(WORLD + 0xF) + r.randrange(-0x400, 0x8000)]
        if r.random() < 0.6:
            # just west or south of the world's corner, no offsets: the
            # division by 1024 rounds towards zero (to 0), a shift to -1
            e.w32(0x195ce0, 0)
            e.w32(0x195ce4, 0)
            o.ops += ['195ce0:4:0', '195ce4:4:0']
            o.f(0x1940e4 - 0x100, 0x1100, n * 16 + 11)
            args = [e.u32(WORLD + 7) - pick(1, 0x200, 0x3FF, 0, 0x400), e.u32(WORLD + 0xF) - pick(1, 0x3FF, 0, 0x400, 0x200)]
    args = [a & 0xFFFFFFFF for a in args]
    regs = dict(zip(('eax', 'edx', 'ebx'), args))
    try:
        res = '%x' % e.call(addr, **regs, budget=5_000_000)
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    print('%d %s %x | %s | %s | %s | %s | %s | %s %s %x' % (
        n, op, seed, ' '.join(o.ops), ansline, ' '.join('%x' % v for v in args) or '-', res,
        ' ; '.join(calls) or '-', ' '.join('%08x' % fnv(e.read(a, s)) for a, s in BUFS), pw.digests(),
        e.u32(emu.RAND_SEED)))
