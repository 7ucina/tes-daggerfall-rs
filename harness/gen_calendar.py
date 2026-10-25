"""Calendar routines (tests/calendar.rs): clock fields 4B0C3, a month
passing 44F3A, the date string 4AA7D (through the real sprintf), holiday
lookups 4A8DB/4A98C, the weather roll 3522C (1FFF1 stubbed).

Lines: split T | fields ; date T | text(hex) checker-digest ;
hindex T R | result ; htoday T R | result ; weather SEED T REGION | bytes seed"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

CLOCK, BUF, MC = 0x195bf4, 0x300000, (0x188a40, 0x90)
e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
region = [0]
e.record(0x1fff1, 'R', [], regs=(), ret=lambda: region[0])
days = [struct.unpack_from('<h', e.read(0x17ca24 + 2 * i, 2))[0] for i in range(0x35)]
regions = [e.u8(0x17ca8e + i) for i in range(0x35)]


def clock():
    k = r.random()
    if k < 0.3:  # a holiday's day, give or take
        d = r.choice(days) + r.choice([-1, 0, 0, 1]) - 1
        return (r.randrange(0, 300) * 518400 + max(d, 0) * 1440 + r.randrange(1440)) & 0xFFFFFFFF
    if k < 0.4:
        return r.choice([0, 1, 1439, 1440, 43199, 43200, 518399, 518400, 0xFFFFFFFF, 0x80000000,
                         355 * 1440, 354 * 1440 + 1439, 356 * 1440])
    return r.getrandbits(32) if k < 0.6 else r.randrange(0, 518400 * 50)


for _ in range(2000):
    leakcheck.case(e)
    t = clock()
    e.w32(CLOCK, t)
    e.call(0x4b0c3)
    f = [e.u32(a) for a in (0x195b24, 0x195b38, 0x195b28, 0x195b4c, 0x195b3c)] + [e.u8(0x195f24), e.u8(0x195f25)]
    e.call(0x44f3a)
    print('split %x |' % t, ' '.join('%x' % x for x in f), e.u32(CLOCK))
for _ in range(2000):
    leakcheck.case(e)
    t = clock()
    e.write(BUF, bytes(64))
    e.write(MC[0], bytes(MC[1]))
    got = e.call(0x4aa7d, eax=t, edx=BUF)
    text = e.read(BUF, 64).split(b'\0')[0]
    print('date %x | %x %s %08x' % (t, got, text.hex(), fnv(e.read(*MC))))
for _ in range(4000):
    leakcheck.case(e)
    t = clock()
    reg = r.choice([r.randrange(0, 70), r.randrange(0, 5), 0xFFFFFFFF, 0xFE])
    if r.random() < 0.5:  # a holiday's own day and region, give or take
        i = r.randrange(0x35)
        d = days[i] + r.choice([-1, 0, 0, 1]) - 1
        t = r.randrange(0, 300) * 518400 + max(d, 0) * 1440 + r.randrange(1440)
        reg = (regions[i] - 1) & 0xFFFFFFFF if regions[i] != 0xFF else r.randrange(0, 70)
    if r.random() < 0.05:  # the days past the holiday search's cut-off
        t = r.randrange(0, 300) * 518400 + r.choice([354, 355, 356, 359]) * 1440
    for name, addr in (('hindex', 0x4a8db), ('htoday', 0x4a98c)):
        print('%s %x %x | %x' % (name, t, reg, e.call(addr, eax=t, edx=reg)))
for _ in range(3000):
    leakcheck.case(e)
    t, seed = clock(), r.getrandbits(32)
    region[0] = r.randrange(0, 8)
    e.w32(CLOCK, t)
    e.w32(emu.RAND_SEED, seed)
    e.write(0x195e2a, bytes(8))
    e.call(0x3522c)
    print('weather %x %x %x | %s %x' % (seed, t, region[0], e.read(0x195e2a, 6).hex(), e.u32(emu.RAND_SEED)))
