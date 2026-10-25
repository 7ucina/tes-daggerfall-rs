"""equip.c item making (tests/itemgen.rs): 5DE74 make an item from a
template, 5E37F item of a group in a kind range, 5E450 random item of a
group, 5E540 item of a group and kind. Magic items 60430, artifacts 6077F
and books 5F75B are stubbed and recorded.

Line: case op args seed loc forced | player overrides | result | hooks |
digests of the item and the globals, seed after."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

PLAYER, DUNGEON, ITEM = 0x302000, 0x303000, 0x304000
PSIZE, DSIZE, ISIZE = 0x200, 0x40, 0x80
GLOBALS = [(0x190cf2, 1), (0x19626d, 2), (0x195f28, 2), (0x1962ab, 1), (0x188a40, 0x90)]
OPS = {'make': 0x5de74, 'range': 0x5e37f, 'random': 0x5e450, 'kind': 0x5e540}

e = emu.Emu(sys.argv[1])
calls = []
e.record(0x60430, 'M', calls, regs=('eax', 'edx'))
e.record(0x6077f, 'A', calls, regs=('eax', 'edx'))
e.record(0x5f75b, 'B', calls, regs=('eax', 'edx'))
e.fatal_box('E', calls)

r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
GROUPS = list(range(29))
n = 0
count = int(sys.argv[3]) if len(sys.argv) > 3 else 6000
while n < count:
    leakcheck.case(e)
    seed = r.getrandbits(32)
    loc = r.choice([0, 1, 2, 2])
    forced = r.choice([0] * 6 + [r.randrange(1, 11)])
    player = fill(n * 3, PSIZE)
    over = {}
    over[0x40] = r.randrange(256)
    over[0x43] = r.choice(range(10))
    over[0x81] = r.choice([1, 5, 10, 15, 20, 30, r.randrange(256)])
    over[0x1f2] = r.randrange(8)
    for k, v in over.items():
        player[k] = v
    op = r.choice(['make', 'make', 'range', 'random', 'kind'])
    if op == 'make':
        args = [r.randrange(0x120), r.choice(GROUPS + [r.randrange(-2, 40) & 0xFFFFFFFF]),
                r.choice([r.randrange(0, 25), 0x12, 4, 5, 0xB, r.getrandbits(16)]), ITEM]
    elif op == 'range':
        g = r.choice(GROUPS)
        lo = r.randrange(0, 4)
        args = [g, lo, lo + r.choice([0, 0, 1, 3]), ITEM]
    elif op == 'random':
        args = [r.choice(GROUPS), ITEM]
    else:
        args = [r.choice(GROUPS), r.randrange(0, 4), ITEM]
    e.write(PLAYER, player)
    e.write(DUNGEON, fill(n * 3 + 1, DSIZE))
    e.write(ITEM, fill(n * 3 + 2, ISIZE))
    for a, k in GLOBALS:
        e.write(a, bytes(k))
    e.w32(0x195be0, PLAYER)
    e.w32(0x195a9c, DUNGEON)
    e.w8(0x1789fa, loc)
    e.w8(0x1962ab, forced)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    regs = dict(zip(['eax', 'edx', 'ebx', 'ecx'], args))
    try:
        e.call(OPS[op], **regs, budget=2_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.GameExit:
        result = 'exit'  # the fatal error box 50069 ended the game
    except emu.Hang:
        # a material walk that never ends: compared as a hang line (the
        # port gives None). It takes the case number of the next case,
        # as before, so every other line keeps its fill and its text.
        print(n, op, ' '.join('%x' % a for a in args), '%x %x %x' % (seed, loc, forced),
              '|', ' '.join('%x=%x' % kv for kv in over.items()), '| hang')
        continue
    print(n, op, ' '.join('%x' % a for a in args), '%x %x %x' % (seed, loc, forced),
          '|', ' '.join('%x=%x' % kv for kv in over.items()),
          '|', result, '|', ' ; '.join(calls),
          '| %08x %08x %x' % (fnv(e.read(ITEM, ISIZE)), fnv(b''.join(e.read(a, k) for a, k in GLOBALS)),
                              e.u32(emu.RAND_SEED)))
    n += 1
