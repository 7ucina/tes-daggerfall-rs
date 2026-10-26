"""The info screen 4F3F6 (src/charsheet.rs `info_screen`,
tests/infoscreen.rs): its calls, [1940D8] and the picture [195BE8].

Usage: gen_infoscreen.py FALL.EXE [seed] [n]

Line: flags pic answer | calls | flags pic
- flags, pic: [1940D8] (byte) and [195BE8] before; answer: 6CB53's (0,
  97979797h or a pointer);
- calls: "addr args" by address, comma separated;
- after: the two again."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 300
log = []
answer = [0]
e.record(0x6A54B, '6a54b', log, regs=('eax',))
e.record(0x6CB53, '6cb53', log, regs=('eax', 'edx'), ret=lambda: answer[0])
e.record(0xCB552, 'cb552', log, regs=('eax',))
e.record(0x58E15, '58e15', log, regs=('eax', 'edx'))
e.record(0x143914, '143914', log, regs=('eax',))
e.record(0xA0024, 'a0024', log, regs=('eax', 'edx', 'ebx'))

for n in range(N):
    leakcheck.case(e)
    log.clear()
    flags = r.getrandbits(8)
    pic = r.choice([0, 0x97979797, r.getrandbits(32)])
    answer[0] = r.choice([0, 0x97979797, 0x300000 + r.randrange(0x10000), r.getrandbits(32)])
    e.w8(0x1940D8, flags)
    e.w32(0x195BE8, pic)
    e.call(0x4F3F6)
    print('%x %x %x | %s | %x %x' % (flags, pic, answer[0], ','.join(log), e.u8(0x1940D8), e.u32(0x195BE8)))
