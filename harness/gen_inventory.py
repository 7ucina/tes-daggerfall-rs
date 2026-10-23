"""Inventory and equipment rules (tests/inventory.rs): wear 60270 and the
weapon's wear 601ED, the repair top-up 96ECC, the one-handed test 968F8,
class restrictions 98CE4, enchantments leaving 96B77 and entering 96CCF a
slot, and the slot operations 96847/96782/967F9.

Stubbed and recorded: the item breaking 96F95, messages 3F09F, the
equipped event's quest messages 3EDF4/7DE23, ending an effect 8A4E4,
starting a spell 5AFD5. The dice, has_effect 5B772, the spell's cost
3A0C0, the checked memcpy and the held spell's new object 8DCE3 run for
real, on a pool-backed world (harness/poolworld.py: the spell object is
a child of the real world object). The NEWOBJ buffer is still filled and
digested (the stubbed 8DCE3 used to hand it out).

Line: OP case seed args | buffer overrides | globals | result calls |
digests of the buffers and checker variables, the globals after, then
DGROUP, the arena and the arena top."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import Bufs, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

PLAYER, CLASS, ITEM, OLD, NEWOBJ, BOOK, ENT, EFF = (
    0x300000, 0x301000, 0x302000, 0x303000, 0x304000, 0x305000, 0x306000, 0x307000)
AT = [PLAYER, CLASS, ITEM, OLD, NEWOBJ, BOOK, ENT, EFF]
SIZES = [0x400, 0x40, 0x100, 0x100, 0x100, 0x200, 0x100, 0x100]
MC = [(0x188a9b, 9), (0x188aba, 4), (0x188aa3, 1), (0x188acc, 1)]
GLOBALS = [(0x195bf4, 4), (0x195b84, 4), (0x195dbc, 4), (0x195b44, 4)]

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 6000
kinds = e.read(0x17b202, 0x100)
valid = [t for t in range(0xff) if 1 <= kinds[t] <= 7]
# kinds 4 and 5 (chance or magnitude only) survive 96CCF zeroing the
# duration, which the other formulas divide by
safe = [t for t in range(0xff) if kinds[t] in (4, 5)]
calls = []
e.record(0x96f95, 'B', calls, regs=('eax',))
e.record(0x3f09f, 'M', calls, regs=('eax', 'edx'))
e.record(0x3edf4, 'P', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x7de23, 'T', calls, regs=('eax',))
e.record(0x8a4e4, 'X', calls, regs=('eax',))
e.record(0x5afd5, 'S', calls, regs=('eax',))
IDS = [3, 0x11, 0x2a, 0x40]


def item(b, k, n):
    """An item object in buffer k: kind 2, a group/kind, condition, and an
    enchantment list ending at a random point."""
    b.set(k, 0, 1, r.choice([2, 2, 2, 0x32, r.randrange(256)]))
    blk = 0x47
    g = r.choice([2, 3, 2, 3, r.randrange(30)])
    b.set(k, blk + 0x20, 2, g)
    b.set(k, blk + 0x22, 2, r.choice([0, 3, 6, 7, 8, 10, 11, 0x12, r.randrange(0x20)]))
    mx = r.choice([0, 1, 50, 1000, 0xffff, r.randrange(0x10000)])
    b.set(k, blk + 0x2e, 2, mx)
    b.set(k, blk + 0x2c, 2, r.choice([0, 1, mx, max(mx - 3, 0), r.randrange(0x10000)]))
    b.set(k, blk + 0x2a, 2, r.choice([0, 4, r.getrandbits(16)]))
    b.set(k, blk + 0x30, 1, r.choice([0, 5, 200, r.randrange(256)]))
    b.set(k, blk + 0x36, 1, r.choice([0, 2, 5, r.randrange(12), r.randrange(256)]))
    b.set(k, blk + 0x37, 1, r.choice([0, 1, 2, r.randrange(256)]))
    n_ench = r.choice([0, 0, 1, 2, 4, 10])
    for i in range(10):
        if i == n_ench:
            b.set(k, blk + 0x43 + 4 * i, 2, 0xffff)
            break
        t = r.choice([1, 1, 3, 5, 9, 10, 10, 2, 4, 6, r.randrange(30)])
        if t == 1:
            p = r.choice(IDS)
        elif t == 10:
            p = r.randrange(0x23)
        else:
            p = r.getrandbits(16)
        b.set(k, blk + 0x43 + 4 * i, 2, t)
        b.set(k, blk + 0x45 + 4 * i, 2, p)


def case(n):
    pw.restore()
    b = Bufs(n * 16, SIZES)
    op = r.choice(['wear', 'wwear', 'repair', 'onehand', 'forbid', 'forbid', 'unfx', 'fx', 'fx',
                   'slot', 'slot', 'pair', 'unslot'])
    item(b, 2, n)
    item(b, 3, n)
    # spellbook: four castable spells with known ids
    pool = safe if r.random() < 0.6 and safe else valid
    for s in range(4):
        base = s * 0x59
        for i in range(3):
            if i and r.random() < 0.4:
                b.set(5, base + 2 * i, 1, 0xff)
                continue
            b.set(5, base + 2 * i, 1, r.choice(pool))
            b.set(5, base + 2 * i + 1, 1, r.choice([0xff, r.randrange(12)]))
            for o in (0xe + 3 * i, 0x17 + 3 * i, 0x20 + 5 * i):
                for kk in range(5 if o >= 0x20 else 3):
                    b.set(5, base + o + kk, 1, r.randrange(1, 40))  # the formulas divide by these
        b.set(5, base + 7, 1, r.choice([0, 1, 2, 3, 4]))
        b.set(5, base + 0x49, 1, IDS[s])
    for sk in range(0x23):
        if r.random() < 0.8:
            b.set(0, 0x9d + 6 * sk, 2, r.randrange(-5, 101))
    # class restrictions
    b.set(1, 0xb, 2, r.choice([0, 0, r.getrandbits(16), 1 << r.randrange(12)]))
    b.set(1, 0xe, 2, r.choice([0, 0, r.getrandbits(16), 1 << r.randrange(16)]))
    # slots: empty, the other item, or this item
    for s in range(27):
        b.set(0, 0x16f + 4 * s, 4, r.choice([0, 0, 0, OLD, ITEM]))
    # the player's active spells: one child of the entity
    b.set(6, 0x3f, 4, r.choice([0, EFF]))
    b.set(7, 0, 1, r.choice([9, 9, 2]))
    b.set(7, 0x37, 4, 0)
    sl = r.randrange(27)
    b.set(7, 0x8f, 1, r.choice([0xc8 + sl, 0xc8 + sl, 0xc8 + r.randrange(27), r.randrange(256)]))
    b.set(7, 0x90, 1, r.choice(IDS + [r.randrange(256)]))
    # spell points: sometimes exactly what a type-3 enchantment takes off
    b.set(0, 0x8d, 2, r.choice([0, 3, 100, r.getrandbits(16), b.b[2][0x47 + 0x30], b.b[3][0x47 + 0x30]]))
    for a, x in zip(AT, b.b):
        e.write(a, x)
    g = [r.getrandbits(32), r.choice([0, 0, 5, 100, 0x10005, r.getrandbits(32)]), r.choice([0, 1]),
         r.getrandbits(32)]
    for (a, size), v in zip(GLOBALS, g):
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little'))
    e.w32(0x195be0, PLAYER)
    e.w32(0x195bec, CLASS)
    e.w32(0x195aa0, ENT)
    e.w32(0x195b04, BOOK)
    e.write(0x188a9b, bytes(9))
    e.write(0x188aba, bytes(4))
    e.w8(0x188aa3, 0)
    e.w8(0x188acc, 0)
    seed = r.getrandbits(32)
    if op == 'wwear' and r.random() < 0.3:
        # a seed whose first dice roll (1..100) lands on 20 or 19, the
        # weapon's 1-in-5 wear boundary
        want = r.choice([19, 20])
        while 1 + (((seed * 0x41C64E6D + 0x3039) & 0xFFFFFFFF) >> 16 & 0x7FFF) % 100 != want:
            seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    it = r.choice([ITEM, ITEM, OLD, 0]) if op in ('wear', 'onehand') else ITEM
    if op == 'wear':
        args = [it, r.choice([0, 1, 5, 50, 1000, r.randrange(0x10000), 0xFFFFFFFF])]
        addr, regs = 0x60270, args
    elif op == 'wwear':
        args = [it, r.choice([0, 1, 4, 5, 6, 15, 100, r.randrange(1000), 0xFFFFFFF0])]
        addr, regs = 0x601ed, args
    elif op == 'repair':
        args = [it]
        addr, regs = 0x96ecc, args
    elif op == 'onehand':
        args = [it]
        addr, regs = 0x968f8, args
    elif op == 'forbid':
        args = [it + 0x47]
        addr, regs = 0x98ce4, args
    elif op == 'unfx':
        args = [r.choice([ITEM, OLD]), sl]
        addr, regs = 0x96b77, args
    elif op == 'fx':
        args = [ITEM, sl]
        addr, regs = 0x96ccf, args
    elif op == 'slot':
        args = [ITEM, sl]
        addr, regs = 0x96847, args
    elif op == 'pair':
        args = [ITEM, r.randrange(26), r.choice([1, 2])]
        addr, regs = 0x96782, args
    else:
        args = [sl]
        addr, regs = 0x967f9, args
    regs = regs + [0] * (4 - len(regs))
    try:
        v = '%x' % e.call(addr, eax=regs[0], edx=regs[1], ebx=regs[2], ecx=regs[3], budget=2_000_000)
        ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in zip(AT, SIZES))
        ds += ' %08x %s %x' % (fnv(b''.join(e.read(a, s) for a, s in MC)),
                                ' '.join(e.read(a, s)[::-1].hex() for a, s in GLOBALS), e.u32(emu.RAND_SEED))
        ds += ' ' + pw.digests()
        res = '%s %s | %s' % (v, ' ; '.join(calls) or '-', ds)
    except (emu.Fault, emu.Hang):
        res = 'fault'
    return '%s %d %x %s | %s | %s | %s' % (op, n, seed, ' '.join('%x' % a for a in args), b,
                                           ' '.join('%x' % v for v in g), res)


for n in range(count):
    print(case(n))
