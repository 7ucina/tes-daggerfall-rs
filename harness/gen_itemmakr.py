"""itemmakr.c, the item maker's enchantment rules (tests/itemmakr.rs):
points per enchantment 57C5F/57BAE (spell kinds via 579FC; the spell cost
3A0C0 in spells.c is stubbed), an item's total 5879B, the selection's
points and gold 57AB4/57CFB, and the checks 57E76/57EDB/58890/58A31 with
their type toggle 58AF7.

Memory per case n comes from fill() with the transforms in case_memory(),
which tests/itemmakr.rs repeats. Line: n key v p whole t kind q kind2 |
results | spell-cost calls | digests."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

BOOK, ITEM = 0x310000, 0x300000
SIDE, PRESET, PAIRS = 0x190ce4, 0x199910, 0x1998e0
CASTER = (0x19574c, 0x1b4)
SIDES = [-1, 0, 1, 2, -2, 0x7f]


def case_memory(n):
    book = fill(n * 5, 128 * 0x59)
    for i in range(128):
        e = i * 0x59
        if book[e + 0x2f] < 0x40:
            book[e + 0x2f] = 0
        book[e + 0x49] %= 24
    item = fill(n * 5 + 1, 0x80)
    for i in range(10):
        t = item[0x43 + 4 * i] % 18 - 1  # 15 (entry 0) and 16 (>= 10h) skipped
        p = item[0x45 + 4 * i] % 48
        item[0x43 + 4 * i: 0x45 + 4 * i] = (t & 0xFFFF).to_bytes(2, 'little')
        item[0x45 + 4 * i: 0x47 + 4 * i] = p.to_bytes(2, 'little')
    s = fill(n * 5 + 2, 64)
    sides = [SIDES[s[i] % 6] for i in range(10)]
    side = bytes(x & 0xFF for x in sides)
    preset = bytes(1 if s[10 + i] < 0x30 else 0 for i in range(10))
    # types within each side's table: 15 positive kinds, 11 negative
    pairs = b''.join(((s[20 + i] % (16 if sides[i] == 0 else 12) - 1) & 0xFFFF).to_bytes(2, 'little') +
                     (s[40 + i] % 48).to_bytes(2, 'little') for i in range(10))
    return book, item, side, preset, pairs


def answer(key, entry):
    return (((entry ^ key) * 0x9E3779B1) & 0xFFFFFFFF) >> 22


def main():
    e = emu.Emu(sys.argv[1])
    calls = []
    key = [0]

    def spell_cost(m):
        v = answer(key[0], m.reg('eax'))
        calls.append('%x %x=%x' % (m.reg('eax'), m.reg('edx'), v))
        m.set_reg('eax', v)
    e.stub(0x3a0c0, spell_cost)
    r = random.Random(1)
    for n in range(int(sys.argv[2]) if len(sys.argv) > 2 else 4000):
        leakcheck.case(e)
        book, item, side, preset, pairs = case_memory(n)
        e.write(BOOK, book)
        e.write(ITEM, item)
        e.write(SIDE, side)
        e.write(PRESET, preset)
        e.write(PAIRS, pairs)
        e.write(CASTER[0], bytes(CASTER[1]))
        e.w32(0x195b04, BOOK)
        key[0] = r.getrandbits(32)
        calls.clear()
        v = r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 20, 99, 99, 5, 6, 7, r.randrange(100)])
        p = r.randrange(256) if r.random() < 0.3 else r.randrange(40)
        whole = r.choice([0, 1, 0x80])
        # cost classes 5-7 are types 0-2, the only ones 185875 has spells for
        t = r.randrange(3) if 5 <= v <= 7 else r.randrange(15)
        kind = r.choice([0x19, 0xe, 0x19, 0xe, r.randrange(40)])
        q = r.choice([5, 5, r.randrange(8), r.randrange(48)])
        kind2 = r.choice([0x19, 0xe, r.randrange(40)])
        out = [e.call(0x57c5f, eax=v, edx=p, ebx=whole, ecx=t),
               e.call(0x57bae, eax=v, edx=p, ebx=whole, ecx=t),
               e.call(0x5879b, eax=ITEM),
               e.call(0x57ab4), e.call(0x57cfb), e.call(0x57e76), e.call(0x57edb),
               e.call(0x58890, eax=kind, edx=q), e.call(0x58a31, eax=kind2)]
        dig = [fnv(e.read(SIDE, 10) + e.read(PRESET, 10) + e.read(PAIRS, 40)),
               fnv(e.read(*CASTER)), fnv(e.read(ITEM, 0x80) + e.read(BOOK, 128 * 0x59))]
        print(n, '%x %x %x %x %x %x %x %x' % (key[0], v, p, whole, t, kind, q, kind2),
              '|', ' '.join('%x' % x for x in out), '|', ' ; '.join(calls),
              '|', ' '.join('%08x' % x for x in dig))


if __name__ == '__main__':
    main()
