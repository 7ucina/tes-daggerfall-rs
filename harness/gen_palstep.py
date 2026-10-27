"""main's palette step 4FF11 and the game's palette back 4FF2E
(enginedraw.rs `palette_step`, `palette_back`; tests/palstep.rs,
docs/rounds/final-9.md). 12D851 (the palette to the DAC after the retrace,
the hardware's) is stubbed and logged.

Usage: gen_palstep.py FALL.EXE [seed] [n]

Lines: ADDR P F | [1940D7] | the 12D851 calls (EAX each)
- ADDR: 4ff11 or 4ff2e; P: [1997F4], the game's palette; F: [1940D7]
  before.
Then 40 lines of main's tables 4BA70 (shutdown.rs `main_tables`), the ten
words at 199788 planted at random first: 4ba70 PLANTED 0 | the 20
bytes after | - (bytes in hex)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 300
calls = []
e.stub(0x12D851, lambda m: calls.append('%x' % m.reg('eax')))

for n in range(N):
    leakcheck.case(e)
    del calls[:]
    addr = r.choice([0x4FF11, 0x4FF2E])
    p = r.choice([0, 0xFFFFFFFF, r.randrange(1 << 32), r.randrange(0x100000, 0x200000)])
    f = r.randrange(256)
    e.w32(0x1997F4, p)
    e.w8(0x1940D7, f)
    e.call(addr)
    print('%x %x %x | %x | %s' % (addr, p, f, e.u8(0x1940D7), ' '.join(calls) or '-'))

# main's tables 4BA70: its own stream, after the palette's cases
rt = random.Random((int(sys.argv[2]) if len(sys.argv) > 2 else 1) * 1000 + 1)
for n in range(40):
    leakcheck.case(e)
    del calls[:]
    planted = bytes(rt.choice([0, 0xFF, rt.randrange(256)]) for _ in range(20))
    e.write(0x199788, planted)
    e.call(0x4BA70)
    print('4ba70 %s 0 | %s | %s' % (planted.hex(), e.read(0x199788, 20).hex(), ' '.join(calls) or '-'))
