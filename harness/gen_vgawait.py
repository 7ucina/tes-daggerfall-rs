"""XnGine's VGA retrace waits CD308 / CD31A (src/xnvga.rs), tests/vgawait.rs.

Each case feeds the routine's reads of 3DAh from a list of status bytes
(an IN hook; a read past the list's end answers the bit the routine
waits for) and records how many it took and the registers after.

Usage: gen_vgawait.py FALL.EXE [seed] [n]

Lines:
  WAIT EAX EDX EBX ECX | <status bytes> | reads N | eax .. edx .. ebx .. ecx .. esi .. edi .. ebp ..
    WAIT is retrace (CD308) or display (CD31A); the registers' values
    after the call (the routine pushes and pops AX and DX)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from unicorn import UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_IN  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 600
feed = {'list': [], 'at': 0, 'want': 8, 'other': 0}


def vga_in(uc, port, size, _):
    if port != 0x3DA:
        return 0
    i = feed['at']
    feed['at'] += 1
    if i < len(feed['list']):
        return feed['list'][i]
    return feed['want']


e.uc.hook_add(UC_HOOK_INSN, vga_in, None, 1, 0, UC_X86_INS_IN)

WAITS = [('retrace', 0xCD308, 8), ('display', 0xCD31A, 0)]
for n in range(N):
    leakcheck.case(e)
    name, addr, want = WAITS[n % 2]
    k = r.choice([0, 0, 1, 2, 3, r.randrange(4, 20)])
    # bytes that don't satisfy the wait (bit 3 the other way), other bits
    # random; then perhaps one that does mid-list
    status = [(r.randrange(256) & ~8) | (8 - want) for _ in range(k)]
    if k and r.random() < 0.3:
        status.insert(r.randrange(len(status) + 1), (r.randrange(256) & ~8) | want)
    feed.update({'list': status, 'at': 0, 'want': (r.randrange(256) & ~8) | want})
    regs = {x: r.getrandbits(32) for x in ('eax', 'edx', 'ebx', 'ecx')}
    e.call(addr, **regs)
    out = ' '.join('%s %x' % (x, e.out[x]) for x in ('eax', 'edx', 'ebx', 'ecx', 'esi', 'edi', 'ebp'))
    print('%s %x %x %x %x | %s | reads %d | %s' % (name, regs['eax'], regs['edx'], regs['ebx'], regs['ecx'],
                                                 ' '.join('%x' % b for b in status) or '-', feed['at'], out))
