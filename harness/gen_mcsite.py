"""The checker's call-site note A0ED9 in full (src/heap.rs `site_call`),
tests/mcsite.rs.

Each case sets the checker's state - its hook [18D754] and the hook's
busy flag [18D758] (dwords), on [188ACB], nesting [188ACC] and depth
[188AAD] (bytes), the kept site [188AA4] / [188AA8] - and calls A0ED9
with LINE and FILE on the stack; the hook A8DB9 (ret 4) is stubbed and
logged with its stack argument.

Usage: gen_mcsite.py FALL.EXE [seed] [n]

Lines:
  HOOK BUSY ON NEST DEPTH KEPT_FILE KEPT_LINE LINE FILE | calls <..> |
      <[188A9B] [188A9F] [188AA4] [188AA8] [188AAD]>"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
calls = []


def hook_call(m):
    calls.append('a8db9 %x' % m.u32(m.reg('esp') + 4))
    m.set_reg('eax', 0)
    m.pop_args = 4      # ret 4


e.stub(0xA8DB9, hook_call)


def word():
    return r.choice([0, 0, 1, r.getrandbits(32)])


for n in range(N):
    leakcheck.case(e)
    hook, busy = word(), word()
    on, nest, depth = r.choice([0, 1, r.randrange(256)]), r.choice([0, 0, 1, r.randrange(256)]), r.randrange(256)
    line, file = r.getrandbits(r.choice([8, 16, 32])), r.getrandbits(32)
    e.w32(0x18D754, hook)
    e.w32(0x18D758, busy)
    e.w8(0x188ACB, on)
    e.w8(0x188ACC, nest)
    e.w8(0x188AAD, depth)
    for a in (0x188A9B, 0x188A9F):
        e.w32(a, r.getrandbits(32))
    kept = (r.getrandbits(32), r.getrandbits(32))
    e.w32(0x188AA4, kept[0])
    e.w32(0x188AA8, kept[1])
    calls.clear()
    e.call(0xA0ED9, stack=(line, file))
    print('%x %x %x %x %x %x %x %x %x | calls %s | %x %x %x %x %x' % (
        hook, busy, on, nest, depth, kept[0], kept[1], line, file, ', '.join(calls) or '-',
        e.u32(0x188A9B), e.u32(0x188A9F), e.u32(0x188AA4), e.u32(0x188AA8), e.u8(0x188AAD)))
