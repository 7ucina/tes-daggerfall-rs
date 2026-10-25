"""Spell rules (tests/spell.rs): spell-point cost 3A0C0 with its seven
formulas, the saving throw 8ADC3, and the active-spell lookups 5B772
(has_effect) and 5B905 (find_effect) over generated object lists.

Lines: KIND case args | buffer overrides | results."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import Bufs, fnv  # noqa: E402

REC, CASTER, TARGET, RESIST, ARENA, OUT = 0x300000, 0x301000, 0x302000, 0x303000, 0x310000, 0x320000
SIZES = {'cost': [0x80, 0x400], 'save': [0x400, 0x10], 'list': [0x2000]}
MC = [(0x188a9b, 9), (0x188aba, 4)]

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
kinds = e.read(0x17b202, 0x100)
valid = [t for t in range(0xff) if 1 <= kinds[t] <= 7]


def mc():
    return fnv(b''.join(e.read(a, n) for a, n in MC))


def cost(n):
    b = Bufs(n * 4, SIZES['cost'])
    for i in range(3):
        if r.random() < 0.25:
            b.set(0, 2 * i, 1, 0xff)
            continue
        b.set(0, 2 * i, 1, r.choice(valid))
        b.set(0, 2 * i + 1, 1, r.choice([0xff, 0xff, r.randrange(12), r.randrange(256)]))
        for o in (0xe + 3 * i, 0x17 + 3 * i, 0x20 + 5 * i):
            if r.random() < 0.7:
                for k in range(5 if o >= 0x20 else 3):
                    b.set(0, o + k, 1, r.randrange(-20, 60))
        for o in (0x10 + 3 * i, 0x19 + 3 * i, 0x24 + 5 * i, 0xf + 3 * i):
            if r.random() < 0.97 and b.b[0][o] == 0:
                b.set(0, o, 1, r.randrange(1, 30))
    b.set(0, 7, 1, r.choice([0, 1, 2, 3, 4, r.randrange(256)]))
    if r.random() < 0.7:
        for s in range(0x23):
            b.set(1, 0x9d + 6 * s, 2, r.randrange(-5, 101))
    slot, aad = r.getrandbits(16), r.choice([0, 0, 1])
    for a, x in zip((REC, CASTER), b.b):
        e.write(a, x)
    e.w16(0x195f30, slot)
    e.w8(0x188aad, aad)
    e.write(0x188a9b, bytes(9))
    e.write(0x188aba, bytes(4))
    try:
        v = '%x' % e.call(0x3a0c0, eax=REC, edx=CASTER, budget=100000)
        out = ' %x %x %s %08x %08x %08x' % (e.u32(0x178a0a), e.u16(0x195f30), e.read(0x19961c, 8).hex(), mc(),
                                           fnv(e.read(REC, 0x80)), fnv(e.read(CASTER, 0x400)))
    except (emu.Fault, emu.Hang):
        v, out = 'fault', ''
    return 'cost %d %x %x | %s | %s%s' % (n, slot, aad, b, v, out)


def save(n):
    b = Bufs(n * 4, SIZES['save'])
    element = r.choice([0, 1, 2, 3, 4, 5, r.randrange(16)])
    if r.random() < 0.7:
        b.set(0, 0x89, 4, r.choice([0, 0xffffffff, 1 << r.randrange(8), r.getrandbits(32)]))
    if r.random() < 0.7:
        b.set(0, 0x43, 1, r.choice([0, 1, 2, 3]))
    if r.random() < 0.5:
        b.set(0, 0x22b + element, 1, r.randrange(0, 120))
    flags = r.choice([0, 1, 2, 4, 8, 0x10, r.randrange(256), r.getrandbits(32)])
    for k in range(4):
        if r.random() < 0.6:
            b.set(1, k, 1, r.choice([0, 0, 1 << r.randrange(8), r.randrange(256)]))
    resist = r.choice([0, RESIST, RESIST])
    modifier = r.choice([0, r.randrange(-60, 60), r.getrandbits(32)]) & 0xffffffff
    bonus = r.choice([0, 0, r.randrange(-30, 30)]) & 0xffffffff
    seed = r.getrandbits(32)
    for a, x in zip((TARGET, RESIST), b.b):
        e.write(a, x)
    e.w32(0x18ddd8, bonus)
    e.w32(emu.RAND_SEED, seed)
    v = e.call(0x8adc3, eax=element, edx=flags, ebx=TARGET, ecx=resist, stack=[2, modifier])
    return 'save %d %x %x %x %x %x %x | %s | %x %x' % (n, element, flags, resist, modifier, bonus, seed, b,
                                                       v, e.u32(emu.RAND_SEED))


def lists(n, find):
    b = Bufs(n * 4, SIZES['list'])
    count = r.randrange(0, 7)
    nodes = [ARENA + 0x200 * (k + 1) for k in range(count)]
    r.shuffle(nodes)
    b.set(0, 0x3f, 4, nodes[0] if nodes else 0)
    for i, p in enumerate(nodes):
        o = p - ARENA
        b.set(0, o + 0x37, 4, nodes[i + 1] if i + 1 < count else 0)
        b.set(0, o, 1, r.choice([9, 9, 9, 3, r.randrange(256)]))
        b.set(0, o + 0x90, 1, r.randrange(1, 4))
        b.set(0, o + 0x8f, 1, r.randrange(0, 3))
        for k in range(3):
            b.set(0, o + 0x47 + 2 * k, 1, r.choice([r.randrange(1, 5), 0xff]))
    e.write(ARENA, b.b[0])
    e.write(OUT, bytes(8))
    e.write(0x195b50, bytes(4))
    e.w16(0x195f30, 0)
    if find:
        eff = r.randrange(0, 6)
        pc, pp = r.choice([0, OUT]), r.choice([0, OUT + 4])
        v = e.call(0x5b905, eax=ARENA, edx=eff, ebx=pc, ecx=pp)
        return 'find %d %x %x %x | %s | %x %s %x %x' % (n, eff, pc, pp, b, v, e.read(OUT, 8).hex(),
                                                        e.u32(0x195b50), e.u16(0x195f30))
    sid, kind = r.randrange(0, 5), r.choice([0, 0, 1, 2])
    v = e.call(0x5b772, eax=ARENA, edx=sid, ebx=kind)
    return 'has %d %x %x | %s | %x' % (n, sid, kind, b, v)


for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 8000):
    leakcheck.fresh(e)
    k = n % 4
    print(cost(n) if k == 0 else save(n) if k == 1 else lists(n, k == 3))
