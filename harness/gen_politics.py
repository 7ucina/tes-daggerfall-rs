"""Region factions and politics (tests/politics.rs): the region lookup
191DA (with its search 19234), the rulers' standing 4B7E3 (with the real
region events 13E17/13F06) and the fading of reputations 4B66E, on faction
trees built from a spec (harness/factree.py) and a region table written
into each line. Each case starts from the image's DGROUP.

Line: op case seed | spec | regions (62 x 'legal.standing', hex) | args |
result [19671C], digests of the faction area and the region table, seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
import factree  # noqa: E402
from fill import fnv  # noqa: E402

REGIONS = 0x18F08C
e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
image = e.read(0x170000, 0x46000)
for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 3000):
    leakcheck.case(e)
    e.write(0x170000, image)
    op = r.choice(['rf'] * 4 + ['pol'] * 3 + ['fade'] * 2)
    spec = factree.random_spec(r)
    factree.build(e, spec)
    regs = []
    for k in range(62):
        legal = r.choice([0, 1, -1, r.randrange(-300, 300)]) & 0xFFFF
        # 1961/2041 and 491/511 land exactly on 2000/500 after the 2% drift
        stand = r.choice([1000, 250, 4000, 2000, 2001, 499, 500, 1961, 2041, 491, 511,
                          r.randrange(0, 5000), r.getrandbits(16)])
        e.w16(REGIONS + k * 0x50 + 2, legal)
        e.w16(REGIONS + k * 0x50 + 6, stand)
        regs.append('%x.%x' % (legal, stand))
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    if op == 'rf':
        a1 = r.choice([r.randrange(62), r.randrange(256), 0xFF, 0xFFFF, 0xFFFFFFFF])
        a2 = r.choice([7, 0xE, 0xD, 1, r.randrange(16), 0x107])
        if r.random() < 0.5:  # a (region, type) some node has
            node = r.choice(spec.split(';')).split('.')
            a1, a2 = int(node[1], 16), int(node[0], 16)
    elif op == 'pol':
        a1, a2 = r.getrandbits(8), 0
    else:
        a1, a2 = r.choice([0, 0, 1]), 0
        e.w8(0x1962B0, a1)
    try:
        if op == 'rf':
            res = '%x' % e.call(0x191da, eax=a1, edx=a2)
        elif op == 'pol':
            res = '%x' % e.call(0x4b7e3, eax=a1)
        else:
            res = '%x' % e.call(0x4b66e)
    except (emu.Fault, emu.Hang):
        res = 'fault'
    print('%s %d %x | %s | %s | %x %x | %s %x %08x %08x %x' % (
        op, n, seed, spec, ' '.join(regs), a1, a2, res, e.u32(0x19671C),
        fnv(e.read(factree.BASE, factree.SIZE * factree.MAX)), fnv(e.read(REGIONS, 0x50 * 62)),
        e.u32(emu.RAND_SEED)))
