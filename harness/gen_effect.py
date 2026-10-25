"""runspell.c's effect runtime on booted object sessions (tests/effect.rs):
add effect 5AAE4 (with 5B107 dispatch), cast 5ABE6, start 5AFD5, the
minute tick 5A72F/5A7D5/8A90C, end 8A4E4/8A550, scale 5BA28, stacking
8B1CC, a disease record's drift 8AC9B, and the per-type appliers 5B9DF
(through CAE0E; op 'apply' calls it alone, cast reaches it).

Stubbed and recorded: the change of shape's (67027, run for real) message
box 3EC2A, paper doll 58E15 and hands 728D2, the appliers' presentation (pick list 7D3CA, sound
channel 82487, inventory 926AD, question 7D62B, text 1D739, equipment
94E25/94F31), and damage's and death's callees as dmgstubs.py records
them (sound 69938, messages 7CBA1/3F09F, flash 2F490 ...). Damage 2E914,
death 2ECBE, the disease cure 8AF3E, landing 5B408, cost, saving throw,
the object library and the dice run for real; so do the casting picture
5C897, the casting flash 2F490 (from 5ABE6/5B107), missiles 5C1CA and area
spells 5C6A2/7D7BA (missile.rs), their own callees stubbed as
harness/missilestubs.py does with the answers in setup op M. 5B408's
stale stack word (see spell.rs) is planted at its entry. Effect types from 34h run past
the appliers' table into unrelated code: stopped at CAE0E, 'garbage'.

Each case restores one booted session (boot + 8D8CC) and builds its state
with a setup script both sides replay: C P SIZE (child of object P or W
the world), F ADDR SEED N (fill), X ADDR HEX (bytes), Z ADDR N (zeros),
b/h/d ADDR VALUE, A GUARDS INFECTED (the damage answers), M KEY:LIST..
(the missile stubs' answers); addresses oN+X
are object N plus X.

Line: case | setup | op args | result calls | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dmgstubs  # noqa: E402
import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
import missilestubs  # noqa: E402
from fill import fill, fnv  # noqa: E402

BOOK, LISTEN, REC, NAMES = 0x380000, 0x390000, 0x392000, 0x3a0000
BOOK_N, ENT = 6, 0x300
DGROUP = (0x170000, 0x44000)

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
SNAP_TOP = d.arena
SNAP = [(0x170000, e.read(0x170000, 0x46000)), (0x1000000, e.read(0x1000000, SNAP_TOP - 0x1000000))]
kinds = e.read(0x17b202, 0x100)
VALID = [t for t in range(0xFF) if 1 <= kinds[t] <= 7]
# kinds 4 and 5 (chance or magnitude only) survive 96CCF zeroing a held
# spell's durations, which the other cost formulas divide by
SAFE = [t for t in range(0xFF) if kinds[t] in (4, 5)]
# the appliers' table has 34h entries (types past it run unrelated code)
REAL = [t for t in VALID if t < 0x34]
banished = list(e.read(0x187fb8, 14))
tflags = [e.u8(0x17a94b + 0xC * t) for t in range(0x100)]

calls = []
ANS = {'guards': 0, 'infected': 0}
# damage and death run (the appliers reach them); their callees, sound
# 69938, messages 7CBA1/3F09F, item breaks 96F95 and the casting flash
# 2F490 as gen_death.py records them. 5AAE4 is the add op's own routine.
dmgstubs.install(e, calls, ANS, skip={0x5aae4, 0x2f490, 0x5a9f8})
# the player's weapon casting 5A9F8 as damage reaches it, but run for real
# when the aimed block calls it
e.record(0x5a9f8, 'cast', calls, regs=('eax', 'edx'), unless=lambda ra: ra == emu.RET_MAGIC)
# the casting flash 2F490 runs for real from the cast and the dispatch
# (5ABE6, 5B107); damage's hurt effect stays recorded
e.record(0x2f490, 'hurt', calls, regs=('eax', 'edx', 'ebx'), unless=lambda ra: 0x5abe6 <= ra < 0x5b206)
# the missiles (5C1CA..), the area spells (5C6A2, 7D7BA casting the hits
# through 5ABE6 again) and the casting picture 5C897 run for real; their
# own callees as harness/missilestubs.py stubs them (135DE4 answering
# NAMES), sound 69938 as dmgstubs records it
MQ = {'sight': [], 'way': [], 'col': [], 'met': 0}
missilestubs.install(e, calls, MQ, NAMES, skip={0x69938, 0x5abe6, 0x2f72f})
for addr, tag, regs in [(0x3ec2a, 'notice', ('eax', 'edx')), (0x58e15, 'doll', ()), (0x728d2, 'hands', ()),
                        # the appliers' presentation
                        (0x7d3ca, 'pick', ('eax',)), (0x82487, 'chan', ()),
                        # type 28h opens the item window (926AD, run for
                        # real): its drawing
                        (0x92349, 'win', ()),
                        (0x1d739, 'stray', ()),
                        # the create-item pick's: items made elsewhere (972C7, the
                        # arrows' stack, runs for real)
                        (0x60430, 'mitem', ('eax', 'edx')), (0x6077f, 'art', ('eax', 'edx')),
                        (0x5f75b, 'book', ('eax', 'edx'))]:
    e.record(addr, tag, calls, regs=regs)


def input_read(m):
    """12B136, the window's input read: the waiting event taken."""
    calls.append('input')
    m.w8(0x12ac00, 0)


e.stub(0x12b136, input_read)


def ask(m):
    calls.append('ask %x %x %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                                m.stack_arg(0), m.stack_arg(1), m.stack_arg(2)))
    m.pop_args = 12


e.stub(0x7d62b, ask)
# types from 34h run on into the next table (unrelated routines, then
# address 0): stop there - 'garbage', the port gives None
stray = [False]


def dispatch(m):
    if m.reg('eax') < 0x34:
        return emu.PASS
    stray[0] = True
    m.uc.emu_stop()


e.stub(0xcae0e, dispatch)
stale = [0]
# the records 3A0C0 prices (watched, not stubbed): an equip case whose spell
# has a type outside the seven cost formulas sends the original through
# XnGine's dispatch table past its end (into unrelated code that happens
# to return); the port gives None there - 'garbage'
priced = []
e.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, sz, _: priced.append(e.reg('eax')), begin=0x3a0c0, end=0x3a0c0)
# the same records' type bytes as they are when priced (5A9F8 deletes its
# spell object afterwards, filling the record with 96h)
priced_types = []
e.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, sz, _: priced_types.append(e.read(e.reg('eax'), 6)),
              begin=0x3a0c0, end=0x3a0c0)


def plant(uc, a, s, _):
    e.w32(e.reg('esp') - 0x20, stale[0])


e.uc.hook_add(emu.UC_HOOK_CODE, plant, begin=0x5b408, end=0x5b408)


class Setup:
    def __init__(self):
        self.objs, self.ops = [], []

    def addr(self, a):
        if isinstance(a, tuple):
            return self.objs[a[0]] + a[1], 'o%d+%x' % a
        return a, '%x' % a

    def create(self, parent, size):
        p = e.u32(0x195ac4) if parent == 'W' else self.objs[parent]
        o = e.call(0x8dce3, eax=p, edx=0, ebx=size)
        self.objs.append(o)
        self.ops.append('C %s %x' % (parent, size))
        return len(self.objs) - 1

    def fill(self, a, seed, n):
        a, t = self.addr(a)
        e.write(a, fill(seed, n))
        self.ops.append('F %s %x %x' % (t, seed, n))

    def bytes(self, a, b):
        a, t = self.addr(a)
        e.write(a, bytes(b))
        self.ops.append('X %s %s' % (t, bytes(b).hex()))

    def zero(self, a, n):
        a, t = self.addr(a)
        e.write(a, bytes(n))
        self.ops.append('Z %s %x' % (t, n))

    def put(self, w, a, v):
        a, t = self.addr(a)
        if isinstance(v, tuple):
            v, vt = self.addr(v)
        else:
            vt = '%x' % v
        {'b': e.w8, 'h': e.w16, 'd': e.w32}[w](a, v)
        self.ops.append('%s %s %s' % (w, t, vt))


def small(lo, hi):
    return r.randrange(lo, hi) & 0xFF


def spell_record(s, at, n, pool=None):
    """A spellbook-like record at `at` (address expr) for case n, written
    as one X op."""
    b = bytearray(fill(n * 16 + 9, 0x59))
    effects = r.randrange(1, 4)
    for i in range(3):
        b[2 * i] = r.choice(pool or (REAL if r.random() < 0.97 else VALID)) if i < effects else 0xFF
        b[2 * i + 1] = r.choice([0, 1, 2, 3, r.randrange(8), 8, 9, 10, r.randrange(256)])
        # durations: base (sometimes -1), add, per (rarely 0)
        b[0xE + 3 * i] = r.choice([0xFF, 1, 2, 5, small(0, 30)])
        b[0xF + 3 * i] = r.choice([0, 1, 2, small(0, 10)])
        b[0x10 + 3 * i] = r.choice([1, 1, 2, 4, small(1, 20), 0xFE] + ([0] if r.random() < 0.05 else []))
        b[0x17 + 3 * i] = small(0, 60)
        b[0x18 + 3 * i] = small(0, 6)
        b[0x19 + 3 * i] = r.choice([1, 2, 3, 5, small(1, 10)] + ([0] if r.random() < 0.05 else []))
        lo1, lo2 = small(0, 10), small(0, 5)
        b[0x20 + 5 * i] = lo1
        b[0x21 + 5 * i] = lo1 + small(0, 10)
        b[0x22 + 5 * i] = lo2
        b[0x23 + 5 * i] = lo2 + small(0, 5)
        b[0x24 + 5 * i] = r.choice([1, 1, 2, 3, small(1, 8)] + ([0] if r.random() < 0.05 else []))
    # the bytes add_effect prices as effect types (record +12h/+14h/+16h)
    for k in (0x12, 0x14, 0x16):
        b[k] = r.choice(VALID + [0xFF])
    b[6] = r.randrange(0, 6)
    b[7] = r.choice([0, 1, 1, 2, 3, 3, 4, 5])
    b[0x48] = r.choice([0, 5, 0x40, 0xC7, 0xC8 + r.randrange(27), 0xFA, 0xFB])
    b[0x49] = n & 0xFF
    s.bytes(at, b)


def entity(s, n, k, level):
    o = s.create('W', ENT)
    s.fill((o, 0x47), n * 16 + k, ENT)
    b = lambda x: (o, 0x47 + x)  # noqa: E731
    s.put('b', b(0x81), level)
    s.put('d', b(0x89), r.choice([0, 0, 0, r.getrandbits(32)]))
    s.put('b', b(0x8A), r.choice([0, 0, 0, 2, 4, 8, r.randrange(256)]))
    s.put('h', b(0x8D), r.randrange(0, 200))
    s.put('h', b(0x8F), r.randrange(0, 300))
    s.put('d', b(0x230), r.choice([0, 0, r.getrandbits(32)]))
    s.put('b', b(0x239), r.choice([0, 0, 0, 1, 2, 4]))
    s.put('b', b(0x43), r.choice([0, 1, 2, 4]))
    # creature kind: humanoid below 80h; the dispel groups' kinds
    s.put('b', b(0x1FA), r.choice(banished + [r.randrange(256), 0x80, 0x10]))
    attrs = bytearray()
    for _ in range(16):
        attrs += r.randrange(0, 100).to_bytes(2, 'little')
    s.bytes(b(0x20), attrs)
    return o


def active(s, parent, n):
    """An active spell (kind 9) under `parent`, its values cast already."""
    o = s.create(parent, 0x59)
    s.put('b', (o, 0), 9)
    spell_record(s, (o, 0x47), n * 7 + o)
    # active spells are not priced: favour the types the tick and the end
    # treat specially
    for i in range(3):
        if r.random() < 0.7:
            s.put('b', (o, 0x47 + 2 * i), r.choice([1, 1, 0x12, 0x12, 0x27, 0, 7, 8, 9, 0xB, 0xD, 0x10, 0x12,
                                                     0x13, 0x17, 0x1A, 0x1B, 0x20, 0x23, 0x27, 0x2A, 0x2C,
                                                     0x2E, 0x2F, 0x21, 0xFF]))
    for i in range(3):
        s.put('h', (o, 0x47 + 0x4A + 2 * i), r.choice([0, 1, 2, 5, r.randrange(100), 0xFFFF]))
        s.put('h', (o, 0x47 + 0x50 + 2 * i), r.randrange(0, 50))
    s.put('d', (o, 0x2F), r.choice([0, (0, 0), (1, 0)]))
    return o


def case(n, r, aim=None):
    for a, b in SNAP:
        e.write(a, b)
    if d.arena > SNAP_TOP:
        e.write(SNAP_TOP, bytes(d.arena - SNAP_TOP))
    d.arena = SNAP_TOP
    s = Setup()
    s.zero(REC, 0x80)  # outside the restored snapshot
    P = entity(s, n, 0, r.randrange(1, 31))
    M = entity(s, n, 1, r.randrange(1, 31))
    s.put('d', 0x195aa0, (P, 0))
    s.put('d', 0x195be0, (P, 0x47))
    s.put('d', 0x195b04, BOOK)
    s.put('d', 0x195aa4, LISTEN)
    s.fill(LISTEN, n * 16 + 5, 0x40)
    s.put('b', 0x195ae8, r.choice([0, 0, 0x80, 0x40, 0x20]))
    s.put('b', 0x196291, r.choice([0, 0, 1]))
    s.put('b', 0x196292, r.choice([0, 0, 0, 1]))
    s.put('b', 0x1940d6, r.randrange(256))
    s.put('d', 0x195bf4, r.randrange(0, 518400 * 3))
    s.put('b', 0x1789fa, r.choice([0, 1]))
    # the appliers': dispel's name buffer, the player's paralysis guard
    # byte, type 28h's spell points, the creatures about
    s.zero(NAMES, 0x400)
    s.put('d', 0x195c44, NAMES)
    s.put('d', 0x195bec, LISTEN + 0x10)
    s.put('b', LISTEN + 0x11, r.choice([0, 1, 2, 3]))
    # the player's item containers (97101 puts created items in them)
    boxes = [s.create('W', 0x60) for _ in range(2)]
    for i in range(4):
        s.put('d', 0x1959d8 + 4 * i, (r.choice(boxes), 0))
    s.put('h', 0x195f62, r.choice([0, 5, 0xFFF0, r.randrange(0x10000)]))
    ANS['guards'], ANS['infected'] = r.choice([0, 0, 1]), r.choice([0, 1])
    s.ops.append('A %x %x' % (ANS['guards'], ANS['infected']))
    MQ.update(sight=[r.choice([0, 1, 1]) for _ in range(4)], way=[r.choice([0, 0, 1])],
              col=[r.choice([0, 0, 2, 8, 0xa]) for _ in range(3)], met=r.choice([0, LISTEN]))
    s.ops.append('M sight:%s way:%s col:%s met:%x' % tuple(
        [','.join('%x' % v for v in MQ[k]) for k in ('sight', 'way', 'col')] + [MQ['met']]))
    ids = list(range(1, 40))
    r.shuffle(ids)
    used = []
    for i in range(BOOK_N):
        at = BOOK + 0x59 * i
        spell_record(s, at, ids[i], SAFE if r.random() < 0.5 else None)
        inuse = r.random() < 0.8
        s.put('b', at + 0x2F, 1 if inuse else 0)
        if inuse:
            used.append(ids[i])
    # active spells, kind-13h counters, other children, held items
    for who in (P, M):
        for _ in range(r.randrange(0, 4)):
            k = r.random()
            if k < 0.6:
                active(s, who, n)
            elif k < 0.75:
                c = s.create(who, 0x20)
                s.put('b', (c, 0), 0x13)
                s.put('h', (c, 0x1D), r.choice([0, 1, 2, r.randrange(10)]))
            elif k < 0.9:  # a disease (below 64h) or poison (from 80h)
                c = s.create(who, 0x40)
                s.fill((c, 0x47), n * 16 + 13 + c, 0x40)
                s.put('b', (c, 0), 0xB)
                s.put('b', (c, 0x47), r.choice([0x10, 0x63, 0x64, 0x65, 0x66, 0x80, 0x90, 0xFF]))
                for i in range(8):
                    s.put('h', (c, 0x47 + 0x1F + 2 * i), r.choice([0, 1, 5, r.randrange(0x10000)]))
            else:
                c = s.create(who, 0x20)
                s.put('b', (c, 0), r.choice([2, 8, 0xA]))
    s.zero((P, 0x47 + 0x16F), 27 * 4)
    for slot in range(27):
        if r.random() < 0.15:
            it = s.create(P, 0x70)
            s.put('h', (it, 0x8A), r.choice([0xFFFF, 1, 5]))
            s.put('d', (P, 0x47 + 0x16F + 4 * slot), (it, 0))
    X = entity(s, n, 2, r.randrange(1, 31))
    about = [r.choice([M, X, X, P]) for _ in range(r.choice([0, 1, 2, 3]))]
    s.put('d', 0x195b14, len(about))
    for i, c in enumerate(about):
        s.put('d', 0x190504 + 4 * i, (c, 0))
    s.put('d', emu.RAND_SEED, r.getrandbits(32))
    stale[0] = r.choice([0, 50, 100, r.randrange(256)])
    stray[0] = False
    s.put('d', 0x3e8000, 0)  # the port's landing slot, outside compared memory

    if aim is None:
        op = r.choice(['add', 'add', 'cast', 'cast', 'start', 'tick', 'tick', 'end', 'scale', 'stack', 'drain',
                       'fx', 'fx', 'unfx', 'apply', 'apply', 'apply', 'apply', 'dpick', 'cpick'])
    else:
        op = aim
    objs = s.objs
    calls.clear()
    res = 'ok'
    who = lambda: r.choice([P, M])  # noqa: E731
    try:
        if op == 'apply':
            # one effect of an active spell straight to 5B9DF
            sp = s.create(r.choice(['W', P, M]), 0x59)
            s.put('b', (sp, 0), 9)
            spell_record(s, (sp, 0x47), n * 5 + 3)
            k = r.randrange(3)
            # half the cases on the types with arithmetic and edges
            ty = r.choice([0, 3, 4, 6, 7, 9, 0xA, 0xB]) if r.random() < 0.5 else \
                r.randrange(0x34) if r.random() < 0.95 else r.randrange(0x34, 0x100)
            sub = r.choice([0, 0, 1, 1, 2, 2, 3, 8, 9, 10, r.randrange(8), r.randrange(256)])
            if ty == 6 and r.random() < 0.7:  # banish undead or daedra
                sub = r.choice([1, 2])
                # creatures near the player's level, a chance mid-range
                for c in (M, X):
                    s.put('b', (c, 0x47 + 0x81), max(0, e.u8(objs[P] + 0x47 + 0x81) + r.randrange(-6, 7)))
                    s.put('b', (c, 0x47 + 0x1FA), r.choice(banished))
                s.put('b', (sp, 0x47 + 0x56 + k), r.choice([20, 40, 60]))
            s.put('b', (sp, 0x47 + 2 * k), ty)
            s.put('b', (sp, 0x48 + 2 * k), sub)
            if ty == 0x28:
                # the item window type 28h opens refuses above 8 (its box
                # 3EC2A): the player's +43h by the case number, no draw
                s.put('b', (P, 0x47 + 0x43), (0, 9, 4, 0x20)[n % 4])
            t = r.choice([P, M, X])
            tb = objs[t] + 0x47
            # magnitudes that meet the target's values exactly (drain to 0
            # or 1, fortify to 100, fatigue to 0)
            near = [e.u16(tb + 0x20 + 2 * (sub & 7)), e.u16(tb + 0x20 + 2 * (sub & 7)) - 1,
                    100 - e.u16(tb + 0x20 + 2 * (sub & 7)), e.u16(tb + 0x9B)]
            s.put('h', (sp, 0x47 + 0x4A + 2 * k), r.choice([0, 1, 30, r.randrange(0x10000)]))
            s.put('h', (sp, 0x47 + 0x50 + 2 * k), r.choice([0, 1, 5, 30, 100, r.randrange(0x10000)] + near * 2)
                  & 0xFFFF)
            if r.random() < 0.3:  # small fatigue
                s.put('h', (t, 0x47 + 0x9B), r.choice([0, 1, 5, 30]))
            if not (ty == 6 and sub in (1, 2)):
                s.put('b', (sp, 0x47 + 0x56 + k), r.choice([0, 50, 100, r.randrange(256)]))
            s.put('d', (sp, 0x2F), (who(), 0))
            if ty in (3, 0x1A) and sub in (2, 0) or r.random() < 0.2:
                # a paralysis among the target's spells, in any slot
                a = active(s, t, n)
                for j in range(3):
                    s.put('b', (a, 0x47 + 2 * j), r.choice([0, 0xFF, 0xFF, 5]))
                s.put('b', (t, 0xD0), e.u8(objs[t] + 0xD0) | r.choice([0, 1, 1]))
            if ty == 3 and sub == 1:  # poisons (from 80h) to cure
                for _ in range(r.randrange(1, 3)):
                    c = s.create(t, 0x40)
                    s.fill((c, 0x47), n * 16 + 15 + c, 0x40)
                    s.put('b', (c, 0), 0xB)
                    s.put('b', (c, 0x47), r.choice([0x7F, 0x80, 0x81, 0x40]))
            args = 'o%d %x o%d' % (sp, k, t)
            e.call(0x5b9df, eax=objs[sp], edx=k, ebx=objs[t])
            v = 0
        elif op == 'dpick':
            # the dispel list's pick: listed spells, the dispelling record
            # (its chance at +56h + [1A99F4h])
            own = [i for i in range(len(objs)) if e.u8(objs[i]) == 9]
            if not own:
                own = [active(s, who(), n)]
            for i in range(4):
                s.put('d', 0x190ee4 + 4 * i, (r.choice(own), 0))
            s.put('d', 0x178a0a, REC)
            s.fill(REC, n * 16 + 7, 0x60)
            s.put('d', 0x1a99f4, r.randrange(3))
            k = r.randrange(4)
            args = '%x' % k
            e.call(0x891e6, eax=k)
            v = 0
        elif op == 'cpick':
            s.put('d', 0x1a99f4, r.getrandbits(32))
            s.put('d', 0x195b10, r.choice([2, 3, 7, 0x16, r.randrange(0x1C)]))
            if r.random() < 0.5:  # a stack of arrows the player already has (972C7 adds to it)
                c = s.create(P, 0x6B)
                s.put('b', (c, 0), r.choice([2, 2, 2, 3]))
                s.put('h', (c, 0x1D), r.choice([0x3E6, 0x3E6, 0x3E6, 0x3E5]))
                s.put('h', (c, 0x1B), r.choice([0, 0, 0, 1]))
                s.put('b', (c, 0x78), r.choice([1, 99, 150, 199, r.getrandbits(8)]))
            k = r.choice([r.randrange(29), 26])  # 26: arrows (3/12h), to 972C7
            args = '%x' % k
            e.call(0x88c0e, eax=k)
            v = 0
        elif op in ('strike', 'strike2', 'strike3'):
            op = 'strike'
            # 5A9F8: the player's weapon casts; the new spell goes under the
            # listener's parent (+43h)
            s.put('d', LISTEN + 0x43, (r.choice([P, M, X]), 0))
            t = who()
            # an id not in use sends the search on past the book into
            # whatever follows (the emulator's stack): only ids in use
            if aim == 'strike3':
                # an id no entry in use has: the search runs on past the
                # book through whatever follows - here the generator's own
                # blocks and the pool arena, which the port holds alike, or
                # off the end of memory (a fault). It also crosses this
                # emulator's stack, which the port has not got; no case has
                # stopped there (the frames live then are a few hundred
                # bytes), and one that did would fail its line, not pass.
                sid = r.choice([x for x in ids[:BOOK_N] if x not in used] + ids[BOOK_N:BOOK_N + 4])
                k = 0
            else:
                if not used:
                    s.put('b', BOOK + 0x2F, 1)
                    used.append(ids[0])
                sid = r.choice(used)
                k = [e.u8(BOOK + 0x59 * i + 0x49) for i in range(BOOK_N)].index(sid)
            if aim == 'strike2' and r.random() < 0.4:
                # effect 2 none and a nonzero last byte (its chance, which
                # scale then leaves as copied)
                s.put('b', BOOK + 0x59 * k + 4, 0xFF)
                s.put('b', BOOK + 0x59 * k + 0x58, r.choice([0x5A, 1, 0xFF]))
            if k > 0 and r.random() < 0.3:
                # an entry not in use with the same id ahead of it
                j = r.randrange(k)
                s.put('b', BOOK + 0x59 * j + 0x2F, 0)
                s.put('b', BOOK + 0x59 * j + 0x49, sid)
            args = 'o%d %x %x' % (t, sid, stale[0])
            priced_types.clear()
            v = e.call(0x5a9f8, eax=sid, edx=objs[t], budget=50_000_000)
            # a record copied from past the book can hold types outside
            # the seven cost formulas: priced through XnGine's table past
            # its end, as the equip cases' (the port: None)
            if any(not 1 <= kinds[ts[2 * k]] <= 7 for ts in priced_types for k in range(3) if ts[2 * k] != 0xFF):
                res, v = 'garbage', 0
        elif op == 'add' and used:
            c, t, sid = who(), who(), r.choice(used)
            args = 'o%d o%d %x %x' % (c, t, sid, stale[0])
            v = e.call(0x5aae4, eax=objs[c], edx=objs[t], ebx=sid)
        elif op in ('cast', 'start') or (op == 'add' and not used):
            op = op if op != 'add' else 'cast'
            sp = s.create('W', 0x59)
            s.put('b', (sp, 0), 9)
            spell_record(s, (sp, 0x47), n * 5 + 3)
            s.put('d', (sp, 0x2F), (r.choice([P, M]), 0))
            if op == 'start' and r.random() < 0.3:  # the special spell: a werebeast's change of shape
                s.put('b', (sp, 0x47 + 0x49), 0x5C)
                s.put('b', (P, 0x47 + 0x43), r.choice([0, 7, 9, 10]))
                s.put('b', (P, 0x47 + 0x1F2), r.choice([0, 7]))
                s.put('d', (P, 0x47 + 0x201), (e.u32(0x195bf4) - r.choice([0, 0x4AF, 0x4B0, 5000])) & 0xFFFFFFFF)
                if r.random() < 0.6:
                    c = s.create(P, 0x40)
                    s.put('b', (c, 0), 0xB)
                    s.put('b', (c, 0x47), r.choice([0x65, 0x66]))
            t = who()
            own = [o for o in objs if e.u8(o) == 9 and e.u32(o + 0x43) == objs[t]]
            if own and r.random() < 0.4:  # an effect the target already has: stacking
                src = r.choice(own)
                i, j = r.randrange(3), r.randrange(3)
                ty = e.u8(src + 0x47 + 2 * j)
                if ty in VALID:
                    s.put('b', (sp, 0x47 + 2 * i), ty)
                    s.put('b', (sp, 0x47 + 2 * i + 1), e.u8(src + 0x47 + 2 * j + 1))
                    s.put('b', (sp, 0x47 + 0x48), r.choice([0xFA, 0xFA, 5, 0xC9]))
            if op == 'cast':
                forced = r.choice([0, 0, 1])
                args = 'o%d o%d %x %x' % (sp, t, forced, stale[0])
                e.call(0x5abe6, eax=objs[sp], edx=objs[t], ebx=forced)
                v = 0
            else:
                args = 'o%d o%d %x' % (sp, t, stale[0])
                v = e.call(0x5afd5, eax=objs[sp], edx=objs[t])
        elif op in ('fx', 'unfx'):
            # a held item with enchantments, in the player's slot `sl`
            it = s.create(P, 0x70)
            ib = lambda x: (it, 0x47 + x)  # noqa: E731
            s.put('b', (it, 0), 2)
            s.put('h', ib(0x2C), r.choice([1, 5, 50, 1000, r.randrange(0x8000)]))
            s.put('h', ib(0x2E), 1000)
            s.put('b', ib(0x30), r.choice([0, 3, 10]))
            sl = r.randrange(27)
            ench = []
            for _ in range(r.randrange(0, 5)):
                t = r.choice([1, 1, 1, 3, 5, 9, 10, 2])
                prm = (r.choice(used) if used and r.random() < 0.9 else r.randrange(256)) if t == 1 else \
                    r.randrange(0, 35) if t == 10 else r.randrange(4)
                ench.append((t, prm))
            for i in range(10):
                t, prm = ench[i] if i < len(ench) else (0xFFFF, 0)
                s.put('h', ib(0x43 + 4 * i), t)
                s.put('h', ib(0x45 + 4 * i), prm)
            if op == 'unfx':
                # the player already holds the item's spell from that slot
                for t, prm in ench:
                    if t == 1 and r.random() < 0.7:
                        a = active(s, P, n)
                        s.put('b', (a, 0x47 + 0x48), 0xC8 + sl)
                        s.put('b', (a, 0x47 + 0x49), prm)
            args = 'o%d %x %x' % (it, sl, stale[0])
            priced.clear()
            e.call(0x96ccf if op == 'fx' else 0x96b77, eax=objs[it], edx=sl, budget=5_000_000)
            v = 0
            if any(not 1 <= kinds[e.u8(rec + 2 * k)] <= 7 for rec in priced for k in range(3)
                   if e.u8(rec + 2 * k) != 0xFF):
                res = 'garbage'
        elif op == 'tick':
            t = who()
            args = 'o%d' % t
            e.call(0x5a72f, eax=objs[t])
            v = 0
        elif op == 'end':
            spells = [i for i in range(len(objs)) if e.u8(objs[i]) == 9 and e.u32(objs[i] + 0x43) in (objs[P], objs[M])]
            if not spells:
                op, args, v = 'none', '-', 0
            else:
                sp = r.choice(spells)
                args = 'o%d' % sp
                e.call(0x8a4e4, eax=objs[sp])
                v = 0
        elif op == 'scale':
            spell_record(s, REC, n)
            lv, share = r.choice([0, 1, 5, 12, 30, r.randrange(0x10000)]), r.choice([0, 5, 50, 100, r.randrange(101)])
            args = '%x %x' % (lv, share)
            v = e.call(0x5ba28, eax=REC, edx=lv, ebx=share) & 0
        elif op == 'stack':
            spell_record(s, REC, n)
            t, i = who(), r.randrange(3)
            if r.random() < 0.5:  # aim at a type the target has
                own = [o for o in objs if e.u8(o) == 9 and e.u32(o + 0x43) == objs[t]]
                if own:
                    src = r.choice(own)
                    j = r.randrange(3)
                    s.put('b', REC + 2 * i, e.u8(src + 0x47 + 2 * j))
                    s.put('b', REC + 2 * i + 1, e.u8(src + 0x47 + 2 * j + 1))
            s.put('h', REC + 0x4A + 2 * i, r.randrange(0x10000))
            args = 'o%d %x' % (t, i)
            v = e.call(0x8b1cc, eax=objs[t], edx=REC, ebx=i)
        else:
            op = 'drain'
            s.fill(REC, n * 16 + 11, 0x40)
            s.put('h', REC + 0x1B, r.choice([0xFE, 0xFE, 0xFE, 5]))
            for k in range(8):
                s.put('h', REC + 1 + 2 * k, r.choice([0, 0, 1, 0xFFFF, r.randrange(0x10000)]))
                s.put('h', REC + 0x1F + 2 * k, r.choice([0, 0, 1, 3]))
            args = '-'
            v = e.call(0x8ac9b, eax=REC)
    except (emu.Fault, emu.Hang):
        res, v = 'garbage' if stray[0] else 'fault', 0
    if stray[0] and res == 'ok':
        # stopped at a type from 34h without a fault: still 'garbage'
        res, v = 'garbage', 0
    digs = [fnv(e.read(*DGROUP)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
            fnv(e.read(BOOK, 0x59 * BOOK_N)), fnv(e.read(REC, 0x80)), fnv(e.read(LISTEN, 0x40)),
            fnv(e.read(NAMES, 0x400))]
    print(n, '|', ' ; '.join(s.ops), '|', op, args, '|', res, '%x' % (v & 0xFFFFFFFF), ' ; '.join(calls) or '-',
          '|', ' '.join('%08x' % x for x in digs), '%x' % d.arena)


for n in range(count):
    leakcheck.case(e)
    case(n, r)
# aimed: the player's weapon casting (5A9F8), on its own stream
r_aim = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
aims = int(sys.argv[5]) if len(sys.argv) > 5 else 600
for n in range(count, count + aims):
    leakcheck.case(e)
    case(n, r_aim, 'strike')
# aimed 2: effect 2 none and a nonzero last record byte (its own stream)
r_aim = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(count + aims, count + aims + 300):
    leakcheck.case(e)
    case(n, r_aim, 'strike2')
# aimed 3: weapon casting of an id no spellbook entry in use has (its own
# stream)
r_aim = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 3)
for n in range(count + aims + 300, count + aims + 500):
    # no leakcheck.case here: the search past the book reads whatever
    # earlier cases left after it, by construction - alone, each case's
    # search ran to its step budget through the picture's memory
    case(n, r_aim, 'strike3')
