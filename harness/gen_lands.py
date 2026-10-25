"""runspell.c 5B408, whether a spell lands (tests/lands.rs): absorption,
reflection, resistance and the saving throw, with the real cost, lookups,
dice and sunlight check; the messages (7CBA1) are stubbed and recorded.

The original reads the reflection/resistance chance from a stack word
that only some paths write; the generator plants the case's `stale` value
there (EBP-1Ch = STACK_TOP-24h for a call without stack arguments).

Line: case args | overrides | result seed [target] FOUND_OBJECT FOUND_SLOT
digests | messages."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import Bufs, fnv  # noqa: E402

SPELL, TARGET, CASTER, PTR, LIST_T, LIST_C = 0x330000, 0x331000, 0x332000, 0x333000, 0x334000, 0x336000
AT = [SPELL, TARGET, CASTER, LIST_T, LIST_C]
SIZES = [0x100, 0x400, 0x400, 0x1000, 0x1000]

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
kinds = e.read(0x17b202, 0x100)
valid = [t for t in range(0xff) if 1 <= kinds[t] <= 7]
msgs = []
e.record(0x7cba1, 'M', msgs, regs=('eax',))


def spell_list(b, k, base):
    """Up to four active spells, some with absorb/reflect/resist effects."""
    count = r.randrange(0, 5)
    nodes = [base + 0x200 * (j + 1) for j in range(min(count, 7))]
    for i, p in enumerate(nodes):
        o = p - base
        b.set(k, o + 0x37, 4, nodes[i + 1] if i + 1 < len(nodes) else 0)
        b.set(k, o, 1, r.choice([9, 9, 9, 2]))
        for j in range(3):
            b.set(k, o + 0x47 + 2 * j, 1, r.choice([0x14, 0x15, 0x16, r.randrange(256), 0xff]))
            b.set(k, o + 0x47 + 0x56 + j, 1, r.choice([0, 100, r.randrange(101), r.randrange(256)]))
    return nodes[0] if nodes else 0


for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 5000):
    leakcheck.case(e)
    b = Bufs(n * 8, SIZES)
    rec = 0x47
    for i in range(3):
        if r.random() < 0.3:
            b.set(0, rec + 2 * i, 1, 0xff)
            continue
        b.set(0, rec + 2 * i, 1, r.choice(valid))
        b.set(0, rec + 2 * i + 1, 1, r.choice([0xff, r.randrange(12)]))
        for o in (0xe + 3 * i, 0x17 + 3 * i, 0x20 + 5 * i):
            for k in range(5 if o >= 0x20 else 3):
                b.set(0, rec + o + k, 1, r.randrange(-5, 30))
        for o in (0x10 + 3 * i, 0x19 + 3 * i, 0x24 + 5 * i, 0xf + 3 * i):
            if r.random() < 0.99:
                b.set(0, rec + o, 1, r.randrange(1, 20))
    b.set(0, rec + 6, 1, r.choice([0, 1, 2, 3, 4, 5, r.randrange(256)]))
    b.set(0, rec + 7, 1, r.choice([0, 1, 2, 3, 3, 4, r.randrange(256)]))
    selfcast = r.random() < 0.15
    b.set(0, 0x2f, 4, TARGET if selfcast else CASTER)
    for k in (1, 2):
        b.set(k, 0x47 + 0x8a, 1, r.choice([0, 2, 4, 8, 6, 0xe, r.randrange(256)]))
        b.set(k, 0x47 + 0x239, 1, r.choice([0, 1, 2, 4, 3, r.randrange(256)]))
        b.set(k, 0x47 + 0x81, 1, r.randrange(1, 30))
        b.set(k, 0xc8, 1, r.randrange(1, 30))
        pts = r.randrange(-10, 200)
        b.set(k, 0x47 + 0x8d, 2, pts)
        b.set(k, 0x47 + 0x8f, 2, pts + r.choice([0, 5, 50, 300, r.randrange(-50, 50)]))
        b.set(k, 0x47 + 0x43, 1, r.choice([0, 1, 2]))
        if r.random() < 0.7:
            for s in range(0x23):
                b.set(k, 0x47 + 0x9d + 6 * s, 2, r.randrange(0, 101))
    b.set(1, 0x3f, 4, spell_list(b, 3, LIST_T) if r.random() < 0.7 else 0)
    b.set(2, 0x3f, 4, spell_list(b, 4, LIST_C) if r.random() < 0.7 else 0)
    time = r.choice([r.getrandbits(32), 0x5a0 * r.randrange(1 << 20) + r.choice([0x167, 0x168, 0x438, 0x439])])
    outdoors = r.choice([0, 1, 1, 2])
    bonus = r.choice([0, r.randrange(-20, 20)]) & 0xffffffff
    seed, stale = r.getrandbits(32), r.choice([0, 50, 100, r.randrange(101), r.getrandbits(32)])
    for a, x in zip(AT, b.b):
        e.write(a, x)
    e.w32(PTR, TARGET)
    e.w32(0x195bf4, time)
    e.w8(0x1789fa, outdoors)
    e.w32(0x18ddd8, bonus)
    e.w32(emu.RAND_SEED, seed)
    e.write(0x195b50, bytes(4))
    e.w16(0x195f30, 0)
    e.w32(emu.STACK_TOP - 0x24, stale)
    msgs.clear()
    args = '%d %x %x %x %x %x' % (n, time, outdoors, bonus, seed, stale)
    try:
        v = e.call(0x5b408, eax=SPELL, edx=PTR, budget=200000)
        out = '%x %x %x %x %x %s' % (v, e.u32(emu.RAND_SEED), e.u32(PTR), e.u32(0x195b50), e.u16(0x195f30),
                                     ' '.join('%08x' % fnv(e.read(a, s)) for a, s in zip(AT, SIZES)))
    except (emu.Fault, emu.Hang):
        out = 'fault'
    print(args, '|', b, '|', out, '|', ' ; '.join(msgs))
