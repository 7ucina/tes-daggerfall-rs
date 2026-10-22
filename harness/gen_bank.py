"""bank.c's money rules (tests/bank.rs): deposit 6BCCC, withdraw 6BD2D,
cash letters 6BE24 (with 8E3F7 and 6BDB8 for real), buy a letter 6BE5C,
repay 6BF30, loan 6C008, house/ship pages 6C0F7/6C1C9, sell 6C153/6C225,
row picks and scrolling 6C722/6C76F/6C796/6C7D2, buy 6C818/6C924, back
6C9C3, ships on offer 6B987.

Hooks stubbed with scripted answers (recorded): messages 3F09F, notice
3EC2A, amount 6CA5C, confirm 6C9E2, create object 8DCE3, make item
5E540, free object 8DA91, ship model 8523E. The money routines (can carry
7F57B, wealth 7F558, take gold 7F1E3) run for real.

Line: op case | key=value overrides | answers | calls | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

ACC, PL, NEW, OBJS, TOWN, POBJ = 0x300000, 0x300100, 0x300400, 0x301000, 0x302000, 0x302100
REGIONS = [(ACC, 0x40), (PL, 0x100), (NEW, 0x100), (OBJS, 0x1000), (TOWN, 0x40), (POBJ, 0x80),
           (0x1A3F00, 0x300), (0x195900, 0x500), (0x18DD80, 0x60), (0x188A40, 0x90)]
OPS = {'deposit': 0x6bccc, 'withdraw': 0x6bd2d, 'cash': 0x6be24, 'letter': 0x6be5c, 'repay': 0x6bf30,
       'loan': 0x6c008, 'houses': 0x6c0f7, 'sellhouse': 0x6c153, 'ships': 0x6c1c9, 'sellship': 0x6c225,
       'pickhouse': 0x6c722, 'up': 0x6c76f, 'down': 0x6c796, 'pickship': 0x6c7d2, 'buyhouse': 0x6c818,
       'buyship': 0x6c924, 'back': 0x6c9c3, 'offer': 0x6b987}

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
calls, answers = [], []


def answer():
    return answers.pop(0) if answers else 0


e.record(0x3f09f, 'M', calls, regs=('eax', 'edx'))
e.record(0x3ec2a, 'N', calls, regs=('eax', 'edx'))
e.record(0x6ca5c, 'A', calls, regs=(), ret=answer)
e.record(0x6c9e2, 'C', calls, regs=('eax',), ret=answer)
e.record(0x8dce3, 'O', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: NEW)
e.record(0x5e540, 'I', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x8da91, 'F', calls, regs=('eax',))
e.record(0x8523e, 'S', calls, regs=('eax', 'edx', 'ebx'), ret=answer)


def amount():
    return r.choice([0, 1, 50, 99, 100, 101, 5000, 49999, 50000, 50001, 1000000,
                     r.randrange(100000), 0xFFFFFFFF, 0x80000000, r.getrandbits(32)])


def tree():
    """Up to 12 objects in OBJS (40h apart) linked as the player's
    children; some letters of credit. Returns the overrides."""
    n = r.randrange(0, 12)
    objs = [OBJS + 0x100 * i for i in range(n)]
    over = []
    for i, o in enumerate(objs):
        e.w32(o + 0x37, 0)
        e.w32(o + 0x3f, 0)
        if r.random() < 0.5:
            e.w8(o, 2)
            e.w16(o + 0x47 + 0x20, r.choice([0x1b, 0x1b, 0x1a]))
            e.w16(o + 0x47 + 0x22, r.choice([2, 2, 1]))
            e.w32(o + 0x47 + 0x24, r.choice([100, 5000, r.getrandbits(32)]))
            over += ['b%x=%x' % (o, e.u8(o)), 'w%x=%x' % (o + 0x67, e.u16(o + 0x67)),
                     'w%x=%x' % (o + 0x69, e.u16(o + 0x69)), 'd%x=%x' % (o + 0x6b, e.u32(o + 0x6b))]
    # link: each object is the next sibling of a random earlier one, or a child
    first = objs[0] if objs else 0
    for i, o in enumerate(objs[1:], 1):
        p = objs[r.randrange(i)]
        field = 0x3f if r.random() < 0.3 else 0x37
        while e.u32(p + field):
            p = e.u32(p + field)
            field = 0x37
        e.w32(p + field, o)
    for o in objs:
        over += ['d%x=%x' % (o + 0x37, e.u32(o + 0x37)), 'd%x=%x' % (o + 0x3f, e.u32(o + 0x3f))]
    e.w32(POBJ + 0x3f, first)
    over.append('d%x=%x' % (POBJ + 0x3f, first))
    return over


for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 6000):
    op = r.choice(list(OPS))
    for k, (a, size) in enumerate(REGIONS[:6]):
        e.write(a, fill(n * 16 + k, size))
    e.write(0x1A3F00, fill(n * 16 + 6, 0x300))
    e.write(0x188A40, bytes(0x90))
    over = {}

    def setw(kind, a, v):
        {'b': e.w8, 'w': e.w16, 'd': e.w32}[kind](a, v)
        over['%s%x' % (kind, a)] = v

    setw('d', 0x1a41ec, ACC)
    setw('d', 0x195be0, PL)
    setw('d', 0x195aa0, POBJ)
    setw('d', 0x1959e0, r.getrandbits(32))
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
    over_t = ['t=%s' % e.read(TOWN, 40).split(b'\0')[0].hex()]
    # the money routines (7F558, 7F57B, 7F1E3) run for real: the player
    # object's inventory is a tree of letters for 'cash', empty otherwise
    setw('d', POBJ + 0x3f, 0)
    if op == 'cash':
        over_t += tree()
    answers[:] = [r.choice([amount(), 0, 1]) if k == 0 else r.choice([0, 1, r.getrandbits(32), amount()])
                  for k in range(4)]
    ans = list(answers)
    calls.clear()
    e.call(OPS[op])
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in REGIONS)
    print('%s %d |' % (op, n), ' '.join('%s=%x' % kv for kv in over.items()), ' '.join(over_t), '|',
          ' '.join('%x' % a for a in ans), '|', ' ; '.join(calls) or '-', '|', ds)
