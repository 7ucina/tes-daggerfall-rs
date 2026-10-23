"""damage.c 2D62F, one blow: a weapon strike or a creature's natural
attacks, with the to-hit roll, damage dice, race/level/strength/material
terms, backstab, enchantment bonus and the monster specials all running
for real (tests/blow.rs), and so do damage 2E914 (and the death it can
bring, 2ECBE), the strike enchantments 2E2CF and the kind-12h strike-back
2FC03 - their callees stubbed as gen_death.py's (harness/dmgstubs.py,
scripted answers in the line). Everything else reaching other systems is
stubbed and recorded: splash, wear, and the disease/effect calls of
2F02C. A coated weapon's poison 65A8C (disease.rs catch_special) and the
coating's deletion 8DA4D run for real: the cases run on a pool-backed
session (harness/poolworld.py, restored each case), the coating made by
8DCE3 under the weapon. The skill tally 3D01C and the reveal 5B828 (effect::reveal) run for real. The objects' tree links are cleared and
the slots a blow does not wield from hold the weapon or nothing, so a
death walks only these objects.

The player's bare-handed blow adds to a stack word it never initialises
(ebp-2Ch); each case plants a value there, passed to the port as `stale`."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dmgstubs  # noqa: E402
from poolworld import PoolWorld  # noqa: E402
import emu  # noqa: E402
from fill import Bufs, fnv  # noqa: E402

A0, T0, W, P, O, Q = 0x300000, 0x301000, 0x302000, 0x303000, 0x304000, 0x305000
SIZES = (0x400, 0x400, 0x100, 0x100, 0x400, 0x20)
ADDRS = (A0, T0, W, P, O, Q)
STALE = emu.STACK_TOP - 0x34
BUDGET = int(os.environ.get("BUDGET", 5_000_000))
# globals: address, size
GLOBALS = [(0x195aa0, 4), (0x195be0, 4), (0x195aa4, 4), (0x196274, 1), (0x1a4b7c, 2), (0x1a4b7a, 2),
           (0x18dddc, 4), (0x195a08, 4), (0x195abc, 4), (0x195bec, 4), (0x19628e, 1), (0x19629c, 1)]


def tame_block(b, r, k, natural):
    """Game-range fields in object k's block (+47h)."""
    o = 0x47
    for s in range(0x23):
        b.set(k, o + 0x9d + 6 * s, 2, r.randrange(101))
    for off in range(0x20, 0x30, 2):
        b.set(k, o + off, 2, r.randrange(101))
    mx = r.randrange(1, 400)
    b.set(k, o + 0x7e, 2, mx)
    b.set(k, o + 0x7c, 2, r.randrange(mx + 1))
    b.set(k, o + 0x234, 2, r.choice([0, 4]))
    b.set(k, o + 0x1fb, 2, r.randrange(-5, 10))
    b.set(k, o + 0x81, 1, r.randrange(1, 31))
    b.set(k, o + 0x82, 1, r.randrange(0, 5))
    b.set(k, o + 0x23a, 1, r.choice([0, 0, r.getrandbits(8)]))
    for p in range(16):
        b.set(k, o + 0x44 + p, 1, r.randrange(-5, 10))
    if natural:
        for i in range(5):
            lo = r.choice([0, r.randrange(1, 15)])
            b.set(k, o + 0x1dd + 4 * i, 2, lo)
            b.set(k, o + 0x1df + 4 * i, 2, lo + r.randrange(0, 30))


def main():
    pw = PoolWorld(sys.argv[1], sys.argv[2])
    e = pw.e
    calls = []
    hq = []
    answers = {'guards': 0, 'infected': 0, 'faction': 0}

    def pop(q):
        return lambda: q.pop(0) if q else 0

    # damage's callees (69938 sound, 7CBA1 message and 5AAE4, which 2F02C
    # calls too, among them)
    dmgstubs.install(e, calls, answers)
    e.record(0x2f72f, 'K', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
    e.record(0x601ed, 'W', calls, regs=('eax', 'edx'))
    # 2F02C's callees
    e.record(0x65937, 'Z', calls, regs=('eax', 'edx'))
    e.record(0x5b772, 'H', calls, regs=('eax', 'edx'), ret=pop(hq))
    e.record(0x2f369, 'B', calls, regs=('eax',))
    # A1079 is the C library's memchr. It reloads ES from DS, which unicorn
    # in our selector-less flat mode mishandles (the return runs off into
    # low memory and poisons later cases), so it runs as Python here.
    def memchr(m):
        p, ch, n = m.reg('eax'), m.reg('edx') & 0xFF, m.reg('ebx')
        i = m.read(p, n).find(bytes([ch])) if n else -1
        m.set_reg('eax', p + i if i >= 0 else (p if n == 0 else 0))

    e.stub(0xa1079, memchr)
    r = random.Random(4)
    start = int(os.environ.get("START", 0))
    for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 6000):
        b = Bufs(n * 6, SIZES)
        realistic = r.random() < 0.85
        armed = r.random() < 0.6
        who = r.choice([0, 1, 4, 4]) if r.random() < 0.5 else 0  # player: attacker half the time
        player = ADDRS[who]
        if realistic:
            tame_block(b, r, 0, not armed)
            tame_block(b, r, 1, False)
            if who == 4:
                tame_block(b, r, 4, False)
        b.set(0, 0, 1, r.choice([0x12, 2, 5, r.getrandbits(8)]))
        b.set(0, 0x47 + 0x43, 1, r.choice([1, 3, 5, r.randrange(0x2b), r.randrange(0x2b, 0x50),
                                            r.choice([0, 3, 6, 9, 10, 14, 19, 20, 28, 30])]))
        b.set(1, 0x47 + 0x43, 1, r.choice([0xf, r.randrange(0x2b), r.randrange(0x2b, 0x50)]))
        b.set(1, 0x47 + 0x1fa, 1, r.choice([200, r.randrange(0x30), r.getrandbits(8)]))
        b.set(1, 0x47 + 0x42, 1, r.choice([0, 0, 1, 2, r.randrange(10)]))
        b.set(1, 0x2d5, 1, r.choice([0x39] + [r.getrandbits(8)] * 9))
        b.set(1, 0x2d6, 1, r.choice([0, 1, 2, 3, 4, r.getrandbits(8)]))
        pb = 0x47
        b.set(who, pb + 0x43, 1, r.choice([8, 9, 10, r.randrange(8), r.getrandbits(8)]))
        b.set(who, pb + 0x40, 2, r.getrandbits(16))
        slot = r.choice([0, 1, 0, 1, r.randrange(4)])
        for k in (0, 1):  # every weapon slot either attacker might use: W or empty
            for sl in range(4):
                b.set(k, 0x47 + 0x16f + 4 * sl, 4, r.choice([0, W]))
        for k in (0, 1, 4):  # the rest (armour, rings...): W or empty too
            for sl in range(4 if k != 4 else 0, 0x1b):
                b.set(k, 0x47 + 0x16f + 4 * sl, 4, r.choice([0, 0, W]))
            for link in (0x37, 0x3b, 0x3f, 0x43):  # no tree around them
                b.set(k, link, 4, 0)
        b.set(0, 0x47 + 0x16f + 4 * slot, 4, W if armed else r.choice([0, 0, W]))
        for k in (0, 1):  # an active spell (kind 9) at +330h for 5B828 to find
            if r.random() < 0.4:
                sp = ADDRS[k] + 0x330
                b.set(k, 0x3f, 4, sp)
                b.set(k, 0x330, 1, r.choice([9, 9, 9, 2]))
                for link in (0x33, 0x37, 0x3b, 0x3f):  # no partner, siblings or children
                    b.set(k, 0x330 + link, 4, 0)
                b.set(k, 0x330 + 0x43, 4, ADDRS[k])
                # a jmem block header, so the spell's deletion (8DA91) frees it
                b.set(k, 0x330 - 0x12, 4, 0x69696969)
                for off in (0xe, 0xa):  # no neighbours
                    b.set(k, 0x330 - off, 4, 0)
                b.set(k, 0x330 - 6, 4, 0xa0)
                b.set(k, 0x330 - 2, 2, 1)
                for j in range(3):  # the revealing types, others, or none
                    b.set(k, 0x330 + 0x47 + 2 * j, 1, r.choice([0xd, 0x17, 0x18, 0xff, 0xff, r.randrange(0x30)]))
                    b.set(k, 0x330 + 0x48 + 2 * j, 1, r.choice([0, 0, 0, 1]))
                b.set(k, 0xd0, 2, r.choice([0x3004, 4, 0x1000, 0x2000, r.getrandbits(16)]))
        b.set(2, 0x47 + 0x20, 2, r.choice([3, 3, 3, r.getrandbits(16)]))
        b.set(2, 0x47 + 0x22, 2, r.choice([r.randrange(0x12), r.randrange(0x20)]))
        b.set(2, 0x47 + 0x36, 1, r.choice([0, 1, 2, r.randrange(10)]))
        b.set(2, 0x47 + 0x2a, 2, r.choice([0, 0x10, r.getrandbits(16)]))
        k = r.random()
        if k < 0.55:
            b.set(2, 0x47 + 0x43, 2, 0xffff)  # no enchantments
        elif k < 0.85:  # the ones damage acts on: cast, heal, drain, kill,
            # transform, strike back (W is also what the target wears)
            pairs = [r.choice([(2, r.randrange(0x60)), (6, 1), (0x1a, 1), (0x1a, 2), (0x1a, 6), (0x1a, 7),
                               (0x1a, 7), (r.randrange(0x20), r.randrange(10))]) for _ in range(r.randrange(1, 4))]
            for j, (t, a) in enumerate(pairs):
                b.set(2, 0x47 + 0x43 + 4 * j, 2, t)
                b.set(2, 0x47 + 0x45 + 4 * j, 2, a)
            b.set(2, 0x47 + 0x43 + 4 * len(pairs), 2, 0xffff)
        b.set(2, 0x3f, 4, 0)
        coated = r.choice([0, 0, 1])
        coat_kind = r.getrandbits(8)
        b.set(5, 0xd, 1, r.choice([0, r.getrandbits(8)]))
        g = [player, player + 0x47, r.getrandbits(32), r.choice([0, 0, 0x15]),
             r.choice([0, r.randrange(-3, 6)]), r.choice([0, r.randrange(-10, 10)]),
             r.choice([0, r.randrange(-10, 10)]), r.choice([0, r.randrange(-5, 10)]),
             r.getrandbits(32), Q, r.choice([0, 1]), r.choice([0, 0, 0, 1])]
        stale = r.choice([0, 0, r.randrange(1, 50), r.getrandbits(32)])
        if r.random() < 0.3:  # a target near death, so the blow can kill
            b.set(1, 0x47 + 0x7c, 2, r.choice([1, 2, 5, r.randrange(1, 20)]))
        hq[:] = [r.choice([0, 1]) for _ in range(6)]
        answers['guards'] = r.choice([0, 0, 1])
        answers['infected'] = r.choice([0, 1])
        ans = '%x.%x/' % (answers['guards'], answers['infected']) + \
            ','.join('%x' % v for v in hq) + '/%x.%x' % (coated, coat_kind)
        seed = r.getrandbits(32)
        pw.restore()
        for a, buf in zip(ADDRS, b.b):
            e.write(a, buf)
        if coated:  # the coating: a pool object under the weapon
            coat = pw.child(W, 0x40)
            e.w8(coat + 0x47, coat_kind)
        for (a, s), v in zip(GLOBALS, g):
            e.write(a, (v & ((1 << 8 * s) - 1)).to_bytes(s, 'little'))
        e.w32(0x195b14, 0)
        e.w8(0x19628d, 0)  # damage's once-only flags, so cases stay apart
        e.w8(0x1970c4, 0)
        e.w32(STALE, stale)
        e.w32(emu.RAND_SEED, seed)
        calls.clear()
        attacker, target = (T0, A0) if r.random() < 0.1 else (A0, T0)
        if n < start:
            continue
        try:
            e.call(0x2d62f, eax=attacker, edx=target, ebx=slot, budget=BUDGET)
            out = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in zip(ADDRS, SIZES))
            out += ' %x %d %s' % (e.u32(0x195aa8), e.u32(emu.RAND_SEED), pw.digests())
        except emu.Hang as x:
            out = "hang %s" % x
        except emu.Fault as x:
            out = "fault %s" % x
        print(n, '%x %x %x %x %x' % (seed, stale, slot, attacker, target),
              ' '.join('%x' % (v & ((1 << 8 * s) - 1)) for (a, s), v in zip(GLOBALS, g)),
              ans, b, '|', out, '|', ' ; '.join(calls), flush=False)


if __name__ == '__main__':
    main()
