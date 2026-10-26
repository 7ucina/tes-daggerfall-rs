"""The journey's "Days left" 9D986 (src/travel.rs `days_left`,
tests/daysleft.rs): the map copied back over the screen, the days printed
and drawn (7CA1F, by address), the frame shown (CDD81).

Usage: gen_daysleft.py FALL.EXE [seed] [n]

Line: minutes screen map seed | calls | result | fnv of LOW..TOP | the
buffer 1903A4 (20h bytes, hex) | [MC_FILE] [MC_LINE]
- screen: [143550]; map: [1AA690]; the region LOW..TOP is filled with
  (seed + i * 5) & FFh;
- result: ok, or fault (the copy past memory)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 300
TOP = emu.MEM_TOP
LOW = TOP - 0x30000
log = []


def text(m):
    log.append('7ca1f %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                        m.u32(m.reg('esp') + 4)))
    m.pop_args = 4


e.stub(0x7CA1F, text)
e.record(0xCDD81, 'cdd81', log, regs=('eax',))


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


for n in range(N):
    leakcheck.case(e)
    log.clear()
    seed = r.getrandbits(8)
    e.write(LOW, bytes((seed + i * 5) & 0xFF for i in range(TOP - LOW)))
    e.write(0x1903A4, bytes(0x20))
    minutes = r.choice([r.randrange(0x5A0 * 3), r.randrange(0x5A0 * 400), r.getrandbits(32), 0x5A0 * r.randrange(50)])
    k = r.random()
    if k < 0.75:
        screen, mp = LOW + r.randrange(0x10000), LOW + 0x10000 + r.randrange(0x10000)
    else:
        screen, mp = LOW + r.randrange(0x10000), TOP - 0xFA00 + r.randrange(1, 0x4000)
    e.w32(0x143550, screen)
    e.w32(0x1AA690, mp)
    try:
        e.call(0x9D986, eax=minutes)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('%x %x %x %x | %s | %s | %08x | %s | %x %x' % (
        minutes, screen, mp, seed, ','.join(log), res, fnv(e.read(LOW, TOP - LOW)),
        e.read(0x1903A4, 0x20).hex(), e.u32(0x188A9B), e.u32(0x188A9F)))
