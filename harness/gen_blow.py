"""damage.c 2D62F, one blow: a weapon strike or a creature's natural
attacks, with the to-hit roll, damage dice, race/level/strength/material
terms, backstab, enchantment bonus and the monster specials all running
for real (tests/blow.rs). Everything reaching other systems is stubbed
and recorded: skill tally, damage dealt (2E914, answers from a queue),
sounds, messages, reveal, splash, poison, wear, strike enchantments, the
kind-12h special, and the disease/effect calls of 2F02C.

The player's bare-handed blow adds to a stack word it never initialises
(ebp-2Ch); each case plants a value there, passed to the port as `stale`."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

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
    e = emu.Emu(sys.argv[1])
    calls = []
    dq, hq = [], []

    def pop(q):
        return lambda: q.pop(0) if q else 0

    e.record(0x3d01c, 'S', calls)
    e.record(0x2e914, 'D', calls, regs=('eax', 'edx', 'ebx'), ret=pop(dq))
    e.record(0x69938, 'N', calls, regs=('eax', 'edx', 'ebx'))
    e.record(0x7cba1, 'M', calls, regs=('eax',))
    e.record(0x5b828, 'R', calls, regs=('eax',))
    e.record(0x2f72f, 'K', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
    e.record(0x65a8c, 'P', calls, regs=('eax', 'edx'))
    e.record(0x8da4d, 'F', calls, regs=('eax',))
    e.record(0x2e2cf, 'E', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
    e.record(0x2fc03, 'X', calls, regs=('eax', 'edx', 'ebx'))
    e.record(0x601ed, 'W', calls, regs=('eax', 'edx'))
    # 2F02C's callees
    e.record(0x65937, 'Z', calls, regs=('eax', 'edx'))
    e.record(0x5b772, 'H', calls, regs=('eax', 'edx'), ret=pop(hq))
    e.record(0x5aae4, 'A', calls, regs=('eax', 'edx', 'ebx'))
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
    for n in range(int(sys.argv[2]) if len(sys.argv) > 2 else 8000):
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
        b.set(0, 0x47 + 0x16f + 4 * slot, 4, W if armed else r.choice([0, 0, W]))
        b.set(2, 0x47 + 0x20, 2, r.choice([3, 3, 3, r.getrandbits(16)]))
        b.set(2, 0x47 + 0x22, 2, r.choice([r.randrange(0x12), r.randrange(0x20)]))
        b.set(2, 0x47 + 0x36, 1, r.choice([0, 1, 2, r.randrange(10)]))
        b.set(2, 0x47 + 0x2a, 2, r.choice([0, 0x10, r.getrandbits(16)]))
        if r.random() < 0.8:
            b.set(2, 0x47 + 0x43, 2, 0xffff)  # no enchantments
        b.set(2, 0x3f, 4, r.choice([0, 0, P]))
        b.set(3, 0x47, 1, r.getrandbits(8))
        b.set(5, 0xd, 1, r.choice([0, r.getrandbits(8)]))
        g = [player, player + 0x47, r.getrandbits(32), r.choice([0, 0, 0x15]),
             r.choice([0, r.randrange(-3, 6)]), r.choice([0, r.randrange(-10, 10)]),
             r.choice([0, r.randrange(-10, 10)]), r.choice([0, r.randrange(-5, 10)]),
             r.getrandbits(32), Q, r.choice([0, 1]), r.choice([0, 0, 0, 1])]
        stale = r.choice([0, 0, r.randrange(1, 50), r.getrandbits(32)])
        dq[:] = [r.choice([0, r.randrange(1, 40), r.randrange(1, 40), r.getrandbits(32)]) for _ in range(6)]
        hq[:] = [r.choice([0, 1]) for _ in range(6)]
        answers = ','.join('%x' % v for v in dq) + '/' + ','.join('%x' % v for v in hq)
        seed = r.getrandbits(32)
        for a, buf in zip(ADDRS, b.b):
            e.write(a, buf)
        for (a, s), v in zip(GLOBALS, g):
            e.write(a, (v & ((1 << 8 * s) - 1)).to_bytes(s, 'little'))
        e.w32(0x195b14, 0)
        e.w32(STALE, stale)
        e.w32(emu.RAND_SEED, seed)
        calls.clear()
        attacker, target = (T0, A0) if r.random() < 0.1 else (A0, T0)
        if n < start:
            continue
        try:
            e.call(0x2d62f, eax=attacker, edx=target, ebx=slot, budget=BUDGET)
            out = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in zip(ADDRS, SIZES))
            out += ' %x %d' % (e.u32(0x195aa8), e.u32(emu.RAND_SEED))
        except emu.Hang as x:
            out = "hang %s" % x
        except emu.Fault as x:
            out = "fault %s" % x
        print(n, '%x %x %x %x %x' % (seed, stale, slot, attacker, target),
              ' '.join('%x' % (v & ((1 << 8 * s) - 1)) for (a, s), v in zip(GLOBALS, g)),
              answers, b, '|', out, '|', ' ; '.join(calls), flush=False)


if __name__ == '__main__':
    main()
