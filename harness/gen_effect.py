"""runspell.c's effect runtime on booted object sessions (tests/effect.rs):
add effect 5AAE4 (with 5B107 dispatch), cast 5ABE6, start 5AFD5, the
minute tick 5A72F/5A7D5/8A90C, end 8A4E4/8A550, scale 5BA28, stacking
8B1CC and a disease record's drift 8AC9B.

Stubbed and recorded: sound 69938, casting picture 5C897, flash 2F490,
apply 5B9DF, missile 5C1CA, special 67027, area 5C6A2/7D7BA, the type-1
and type-12h ticks 89035/89757, messages 7CBA1. Landing 5B408, cost,
saving throw, the object library and the dice run for real. 5B408's stale
stack word (see spell.rs) is planted at its entry.

Each case restores one booted session (boot + 8D8CC) and builds its state
with a setup script both sides replay: C P SIZE (child of object P or W
the world), F ADDR SEED N (fill), X ADDR HEX (bytes), Z ADDR N (zeros),
b/h/d ADDR VALUE; addresses oN+X are object N plus X.

Line: case | setup | op args | result calls | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

BOOK, LISTEN, REC = 0x380000, 0x390000, 0x392000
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
tflags = [e.u8(0x17a94b + 0xC * t) for t in range(0x100)]

calls = []
for addr, tag, regs in [(0x69938, 'S', ('eax', 'edx', 'ebx')), (0x5c897, 'P', ('eax',)),
                        (0x2f490, 'F', ('eax', 'edx', 'ebx')), (0x5b9df, 'A', ('eax', 'edx', 'ebx')),
                        (0x5c1ca, 'M', ('eax', 'edx', 'ebx')), (0x67027, 'X', ('eax',)),
                        (0x5c6a2, 'R', ('eax',)), (0x7d7ba, 'Q', ()),
                        (0x89035, 'T', ('eax', 'edx', 'ebx')), (0x89757, 'U', ('eax', 'edx', 'ebx')),
                        (0x7cba1, 'G', ('eax',)),
                        # inventory's own callees, for the equip cases
                        (0x96f95, 'K', ('eax',)), (0x3f09f, 'L', ('eax', 'edx')),
                        # the equipped event 4BBD8 runs; its message callees
                        (0x3edf4, 'E', ('eax', 'edx', 'ebx')), (0x7de23, 'W', ('eax',))]:
    e.record(addr, tag, calls, regs=regs)
stale = [0]
# the records 3A0C0 prices (watched, not stubbed): an equip case whose spell
# has a type outside the seven cost formulas sends the original through
# XnGine's dispatch table past its end (into unrelated code that happens
# to return); the port gives None there - 'garbage'
priced = []
e.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, sz, _: priced.append(e.reg('eax')), begin=0x3a0c0, end=0x3a0c0)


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
        b[2 * i] = r.choice(pool or VALID) if i < effects else 0xFF
        b[2 * i + 1] = r.choice([0, 1, 2, 3, r.randrange(8)])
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
    s.put('b', b(0x43), r.randrange(0, 3))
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


for n in range(count):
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
    s.put('b', 0x195ae8, r.choice([0, 0, 0x80]))
    s.put('b', 0x196291, r.choice([0, 0, 1]))
    s.put('b', 0x196292, r.choice([0, 0, 0, 1]))
    s.put('b', 0x1940d6, r.randrange(256))
    s.put('d', 0x195bf4, r.randrange(0, 518400 * 3))
    s.put('b', 0x1789fa, r.choice([0, 1]))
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
            elif k < 0.8:
                c = s.create(who, 0x20)
                s.put('b', (c, 0), 0x13)
                s.put('h', (c, 0x1D), r.choice([0, 1, 2, r.randrange(10)]))
            else:
                c = s.create(who, 0x20)
                s.put('b', (c, 0), r.choice([2, 8, 0xA]))
    s.zero((P, 0x47 + 0x16F), 27 * 4)
    for slot in range(27):
        if r.random() < 0.15:
            it = s.create(P, 0x70)
            s.put('h', (it, 0x8A), r.choice([0xFFFF, 1, 5]))
            s.put('d', (P, 0x47 + 0x16F + 4 * slot), (it, 0))
    s.put('d', emu.RAND_SEED, r.getrandbits(32))
    stale[0] = r.choice([0, 50, 100, r.randrange(256)])
    s.put('d', 0x3e8000, 0)  # the port's landing slot, outside compared memory

    op = r.choice(['add', 'add', 'cast', 'cast', 'start', 'tick', 'tick', 'end', 'scale', 'stack', 'drain',
                   'fx', 'fx', 'unfx'])
    objs = s.objs
    calls.clear()
    res = 'ok'
    who = lambda: r.choice([P, M])  # noqa: E731
    try:
        if op == 'add' and used:
            c, t, sid = who(), who(), r.choice(used)
            args = 'o%d o%d %x %x' % (c, t, sid, stale[0])
            v = e.call(0x5aae4, eax=objs[c], edx=objs[t], ebx=sid)
        elif op in ('cast', 'start') or (op == 'add' and not used):
            op = op if op != 'add' else 'cast'
            sp = s.create('W', 0x59)
            s.put('b', (sp, 0), 9)
            spell_record(s, (sp, 0x47), n * 5 + 3)
            s.put('d', (sp, 0x2F), (r.choice([P, M]), 0))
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
        res, v = 'fault', 0
    digs = [fnv(e.read(*DGROUP)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
            fnv(e.read(BOOK, 0x59 * BOOK_N)), fnv(e.read(REC, 0x80)), fnv(e.read(LISTEN, 0x40))]
    print(n, '|', ' ; '.join(s.ops), '|', op, args, '|', res, '%x' % (v & 0xFFFFFFFF), ' ; '.join(calls) or '-',
          '|', ' '.join('%08x' % x for x in digs), '%x' % d.arena)
