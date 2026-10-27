"""XnGine's last small leftovers (tests/xnleft.rs, docs/rounds/final-5-6.md):
the BIOS clock C9F08 (xninit.rs `bios_clock`), the 8-bit palette quartered
CD367 (enginedraw.rs `quarter`; its tail jump to 12D851 stubbed, logged:
the DAC's retrace waits are the hardware's) and the interrupt vectors'
check CE8D5 (xninit.rs `vectors_check`; the fatal box 50069 logged).

Usage: gen_xnleft.py FALL.EXE [seed] [n]

Lines:
  clock V | eax
  quarter SEED P | ok/fault | fnv of LOW..TOP | the 12D851 calls ('-' none)
  vectors KIND SEED W [I:X ...] | ok | [CDE2F] | fnv of 0..400h | fnv of
      the copy | box
- SEED: LOW..TOP (or the 400h bytes of vectors, at 0 and at CDE4F) is
  harness/fill.py's fill(SEED); P: the palette, in LOW..TOP (some near
  TOP: the shift faults past it); W: [CDE2F] before;
- KIND: same (the vectors as kept), allowed (only vectors 0, 1, 8
  differ), other (some other vector differs too); I:X: vector I at 0
  xored with X; box: the fatal box's message, or '-'."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import fill  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 600
TOP = emu.MEM_TOP
LOW = TOP - 0x2000
COPY = 0xCDE4F
calls = []
e.stub(0x12D851, lambda m: calls.append('%x' % m.reg('eax')))
e.stub(0x50069, lambda m: calls.append('box %x' % m.reg('eax')))


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


for n in range(N):
    leakcheck.case(e)
    del calls[:]
    part = n % 3
    if part == 0:
        v = r.choice([0, 0xFFFFFFFF, r.randrange(1 << 32), r.randrange(0x200000)])
        e.w32(0x46C, v)
        print('clock %x | %x' % (v, e.call(0xC9F08)))
    elif part == 1:
        seed = r.randrange(1 << 32)
        e.write(LOW, bytes(fill.fill(seed, TOP - LOW)))
        p = r.choice([LOW + r.randrange(0x1000), LOW, TOP - r.randrange(1, 0x300)])
        try:
            e.call(0xCD367, eax=p)
            res = 'ok'
        except emu.Fault:
            res = 'fault'
        print('quarter %x %x | %s | %08x | %s' % (seed, p, res, fnv(e.read(LOW, TOP - LOW)), ' '.join(calls) or '-'))
    else:
        seed, w = r.randrange(1 << 32), r.randrange(1 << 32)
        vec = bytes(fill.fill(seed, 0x400))
        e.write(0, vec)
        e.write(COPY, vec)
        e.w32(0xCDE2F, w)
        kind = r.choice(['same', 'allowed', 'other', 'other'])
        xors = []
        if kind != 'same':
            xors += r.sample([0, 1, 8], r.randrange(1, 4))
        if kind == 'other' and r.random() < 0.25:
            xors.append(0xFF)                   # the last vector alone
        elif kind == 'other':
            xors += r.sample([i for i in range(0x100) if i not in (0, 1, 8)], r.choice([1, 1, 2, 5]))
        xors = [(i, 1 << r.randrange(32)) for i in xors]
        for i, x in xors:
            e.w32(4 * i, e.u32(4 * i) ^ x)
        e.call(0xCE8D5)
        kind = ' '.join([kind, '%x' % seed, '%x' % w] + ['%x:%x' % ix for ix in xors])
        print('vectors %s | ok | %x | %08x | %08x | %s' % (kind, e.u32(0xCDE2F), fnv(e.read(0, 0x400)),
                                                         fnv(e.read(COPY, 0x400)), ' '.join(calls) or '-'))
