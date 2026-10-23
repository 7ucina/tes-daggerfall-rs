"""bank.c's money rules (tests/bank.rs): deposit 6BCCC, withdraw 6BD2D,
cash letters 6BE24 (with 8E3F7 and 6BDB8 for real), buy a letter 6BE5C,
repay 6BF30, loan 6C008, house/ship pages 6C0F7/6C1C9, sell 6C153/6C225,
row picks and scrolling 6C722/6C76F/6C796/6C7D2, buy 6C818/6C924, back
6C9C3, ships on offer 6B987.

Hooks stubbed with scripted answers (recorded): messages 3F09F, notice
3EC2A, amount 6CA5C, confirm 6C9E2, the 3D object load 85163 (8523E, a
ship's model, runs for real; op model calls it on the dwords at 3F0000h).
The money routines
(can carry 7F57B, wealth 7F558, take gold 7F1E3) and the objects run for
real, on a pool-backed world (harness/poolworld.py): the player object
and its containers are pool objects, letters of credit are made by 8DCE3
and 5E540 under the container at 1959E0, and cashed ones deleted by
8DA91.

Line: op case | key=value overrides | answers | calls | digests: the
buffers, then DGROUP, the arena, the arena top. A 'cash' case's tree is
the t= tokens: parent index (-1 the player) : kind : group : sub : value,
objects made in order (blocks of 6Bh; items get +67/+69/+6B)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

ACC, PL, TOWN = 0x300000, 0x300100, 0x302000
REGIONS = [(ACC, 0x40), (PL, 0x100), (TOWN, 0x40)]
OPS = {'deposit': 0x6bccc, 'withdraw': 0x6bd2d, 'cash': 0x6be24, 'letter': 0x6be5c, 'repay': 0x6bf30,
       'loan': 0x6c008, 'houses': 0x6c0f7, 'sellhouse': 0x6c153, 'ships': 0x6c1c9, 'sellship': 0x6c225,
       'pickhouse': 0x6c722, 'up': 0x6c76f, 'down': 0x6c796, 'pickship': 0x6c7d2, 'buyhouse': 0x6c818,
       'buyship': 0x6c924, 'back': 0x6c9c3, 'offer': 0x6b987, 'model': 0x8523e}
# 8523E's arguments for 'model' (the dwords at ARGS)
ARGS = 0x3f0000

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
calls, answers = [], []


def answer():
    return answers.pop(0) if answers else 0


e.record(0x3f09f, 'M', calls, regs=('eax', 'edx'))
e.record(0x3ec2a, 'N', calls, regs=('eax', 'edx'))
e.record(0x6ca5c, 'A', calls, regs=(), ret=answer)
e.record(0x6c9e2, 'C', calls, regs=('eax',), ret=answer)
e.record(0x85163, 'S', calls, regs=('eax',), ret=answer)


def amount():
    return r.choice([0, 1, 50, 99, 100, 101, 5000, 49999, 50000, 50001, 1000000,
                     r.randrange(100000), 0xFFFFFFFF, 0x80000000, r.getrandbits(32)])


def tree(player):
    """Up to 12 pool objects under the player, each under the player or
    an earlier one; about half items (letters of credit mostly). Returns
    the t= tokens."""
    objs, toks = [], []
    for i in range(r.randrange(0, 12)):
        pi = r.randrange(-1, i) if r.random() < 0.3 else -1
        o = pw.child(player if pi < 0 else objs[pi], 0x6b)
        kind = r.choice([2, 2, 0, r.randrange(256)])
        g = r.choice([0x1b, 0x1b, 0x1a])
        sub = r.choice([2, 2, 1])
        v = r.choice([100, 5000, r.getrandbits(32)])
        e.w8(o, kind)
        e.w16(o + 0x67, g)
        e.w16(o + 0x69, sub)
        e.w32(o + 0x6b, v)
        objs.append(o)
        toks.append('t=%d:%x:%x:%x:%x' % (pi, kind, g, sub, v))
    return toks


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 6000):
    op = r.choice(list(OPS))
    pw.restore()
    player = pw.player()
    for k, (a, size) in enumerate(REGIONS):
        e.write(a, fill(n * 16 + k, size))
    e.write(0x1A3F00, fill(n * 16 + 6, 0x300))
    e.write(0x188A40, bytes(0x90))
    over = {}

    def setw(kind, a, v):
        {'b': e.w8, 'w': e.w16, 'd': e.w32}[kind](a, v)
        over['%s%x' % (kind, a)] = v

    setw('d', 0x1a41ec, ACC)
    setw('d', 0x195be0, PL)
    setw('d', ACC, r.choice([0, 1, -5 & 0xFFFFFFFF, 99, 500, 100000, 10 ** 7, r.getrandbits(32)]))
    setw('d', ACC + 4, r.choice([0, 0, 110, 5000, r.getrandbits(32)]))
    setw('d', ACC + 8, r.choice([0, 0, r.getrandbits(32)]))
    setw('b', ACC + 0xc, r.choice([0, 0, 1, r.randrange(256)]))
    setw('d', PL + 0x74, r.choice([0, 0, r.getrandbits(32)]))
    setw('d', PL + 0x78, r.choice([0, 0, r.getrandbits(32)]))
    setw('b', PL + 0x81, r.choice([0, 1, 2, 10, 30, r.randrange(256)]))
    setw('d', PL + 0x85, r.choice([0, 50, 1000, 100000, r.getrandbits(32)]))
    setw('d', 0x195bf4, r.getrandbits(32))
    setw('d', 0x1959a4, r.choice([0, 1000, 100000, r.getrandbits(32)]))
    setw('d', 0x1959a0, r.choice([0, 100000, 200000, r.getrandbits(32)]))
    setw('b', 0x1a41f3, r.choice([0, 1, 5, 11, 12, 20, r.randrange(256)]))
    setw('b', 0x1a41f0, r.choice([0, 2, r.randrange(256)]))
    setw('b', 0x1a41f2, r.choice([0, 1, 4, r.randrange(20)]))
    setw('d', 0x1a413c, r.choice([0, 1, 5, 9, r.randrange(30)]))
    setw('w', 0x12ac06, r.choice([0, 0x26, 0x2c, 0x2d, 0x60, 0x99, r.randrange(0x10000)]))
    setw('b', 0x1968bb, r.choice([0, 1]))
    setw('b', 0x196268, r.randrange(62))
    setw('b', 0x19627b, r.randrange(3))
    setw('d', 0x195bdc, TOWN)
    for i in range(6):
        setw('b', 0x195e2a + i, r.randrange(8))
    e.write(TOWN, bytes(r.choice(b'abcdefgh XYZ') for _ in range(r.randrange(0, 30))) + b'\0')
    over_t = ['s=%s' % e.read(TOWN, 40).split(b'\0')[0].hex()]
    # the money routines (7F558, 7F57B, 7F1E3) run for real: the player
    # object's inventory is a tree of letters for 'cash', empty otherwise
    if op == 'cash':
        over_t += tree(player)
    answers[:] = [r.choice([amount(), 0, 1]) if k == 0 else r.choice([0, 1, r.getrandbits(32), amount()])
                  for k in range(4)]
    if op == 'letter' and r.random() < 0.6:
        # an affordable letter: the pool makes it
        setw('d', ACC, r.choice([100000, 10 ** 7]))
        answers[0] = r.choice([100, 101, 5000, 50000])
    if op == 'model':
        setw('b', 0x196280, r.choice([0, 1]))
        setw('d', ARGS, r.choice([4, 4, 4, 0x19f, 3, 5, r.getrandbits(16)]))
        setw('d', ARGS + 4, r.choice([0x2e, 0x2f, 0x2d, 0x30, 6, 8, r.getrandbits(16)]))
        setw('d', ARGS + 8, r.choice([0, 1, 7, r.getrandbits(8)]))
    ans = list(answers)
    calls.clear()
    if op == 'model':
        e.call(OPS[op], eax=e.u32(ARGS), edx=e.u32(ARGS + 4), ebx=e.u32(ARGS + 8))
    else:
        e.call(OPS[op])
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in REGIONS) + ' ' + pw.digests()
    print('%s %d |' % (op, n), ' '.join('%s=%x' % kv for kv in over.items()), ' '.join(over_t), '|',
          ' '.join('%x' % a for a in ans), '|', ' ; '.join(calls) or '-', '|', ds)
