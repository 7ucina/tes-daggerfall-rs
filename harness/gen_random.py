"""srand then a run of rand calls, on the original (tests/random.rs)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu

e = emu.Emu(sys.argv[1])
r = random.Random(1)
for n in range(200):
    seed = r.choice([0, 1, 0xFFFFFFFF, 0x80000000, r.getrandbits(32), r.getrandbits(16)])
    e.call(emu.SRAND, eax=seed)
    outs = [e.call(emu.RAND) for _ in range(r.randint(1, 20))]
    print(seed, '|', ' '.join(map(str, outs)), '|', e.u32(emu.RAND_SEED))
