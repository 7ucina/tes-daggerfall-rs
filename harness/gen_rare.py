"""The rarely reached routines of STATUS.md's round 2 (tests/rare.rs), on
one booted object session: a creature's armour values 4D195 (with 4CFA7
and 4CF37 for real), the treasure extra 614FB (614A9, 7D6AE, 8DCE3, the
item maker 5E540 and A1023 for real; magic items 60430, artifacts 6077F
and books 5F75B recorded), a climbable floor 82609, the screen shake's
sine CE6D4 and the point ahead CE70D.

Each case restores the session, makes the player (200h) and a creature
(300h) under the world, then for the armour some items (100h each) whose
fields it writes; its setup is replayed in order by the test.

Setup tokens: i (an item made under the world), ADDR:W:VALUE (a write).
Line: case seed | setup | op args | result calls | digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

MSG, PT = 0x372000, 0x3E0000
CSIZE, PSIZE, ISIZE = 0x300, 0x200, 0x100
TOP = emu.MEM_TOP

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
e.w32(0x195C44, MSG)
snap = dos.Snapshot(e, d)
calls = []
e.record(0x60430, 'M', calls, regs=('eax', 'edx'))
e.record(0x6077f, 'R', calls, regs=('eax', 'edx'))
e.record(0x5f75b, 'B', calls, regs=('eax', 'edx'))
e.fatal_box('Err', calls)


def word():
    return r.choice([0, 1, 0xFA, 0xFB, 0x100, 0x108, 0x109, 0xFFFFFFFF, 0x80000000, 0x7FFFFFFF,
                     r.randrange(0x200), r.getrandbits(32)])


def armour_setup(world, cb, setup, pre):
    items = []
    for _ in range(r.choice([0, 1, 3, 6])):
        items.append(e.call(0x8dce3, eax=world, edx=0, ebx=ISIZE))
        pre.append('i')
    pick = lambda: r.choice(items) if items and r.random() < 0.5 else 0  # noqa: E731
    last = r.random() < 0.2  # only the last slot (1Ah) holds anything
    for s in range(0x1B):
        v = pick() if r.random() < 0.6 else 0
        setup.append((cb + 0x16F + 4 * s, 4, (items[0] if items else 0) if last and s == 0x1A else 0 if last else v))
    setup.append((cb + 0x1C3, 4, pick()))
    for it in items:
        b = it + 0x47
        setup.append((b + 0x36, 1, r.choice([0, 1, 2, 5, 9, r.randrange(256)])))
        setup.append((b + 0x37, 1, r.choice([2, 2, 1, 3, 0, r.randrange(256)])))
        setup.append((b + 0x20, 2, r.choice([2, 2, 1, r.randrange(0x10000)])))
        setup.append((b + 0x22, 2, r.choice([7, 8, 9, 10, 6, 11, 0, 0xFFFF])))
        k = r.random()
        if k < 0.6:
            n = r.choice([0, 1, 3, 10, 11])
            ench = [r.choice([0xC, 0x18, 0, 3, 0xC, 0x18, r.randrange(0x40)]) if j < n else 0xFFFF
                    for j in range(11)]
        elif k < 0.8:  # ten that don't count, then one that would
            ench = [r.choice([0, 3, 0x17, 0x19, 0xB]) for _ in range(10)] + [r.choice([0xC, 0x18])]
        else:  # an end (-1, or FFFFh read signed) before one that would
            ench = [r.choice([0, 3]) for _ in range(r.randrange(0, 9))] + [0xFFFF]
            ench += [r.choice([0xC, 0x18]) for _ in range(11 - len(ench))]
        for j, v in enumerate(ench):
            setup.append((b + 0x43 + 4 * j, 2, v))


for n in range(count):
    snap.restore()
    e.write(MSG, bytes(0x100))
    e.write(PT, bytes(0x40))
    e.write(TOP - 0x10, bytes(0x10))
    seed = r.getrandbits(32)
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=PSIZE)
    cre = e.call(0x8dce3, eax=world, edx=0, ebx=CSIZE)
    pb, cb = player + 0x47, cre + 0x47
    e.write(cb, fill(n * 2, CSIZE - 0x47))
    e.write(pb, fill(n * 2 + 1, PSIZE - 0x47))
    setup, pre = [(0x195be0, 4, pb), (0x195aa4, 4, player)], []
    for off in (7, 0xB, 0xF):
        setup.append((player + off, 4, r.getrandbits(32)))
    k = r.random()
    if k < 0.45:
        armour_setup(world, cb, setup, pre)
        op = 'armour'
    elif k < 0.6:
        op = 'extra'
    elif k < 0.7:
        op = 'climb %x' % word()
    elif k < 0.85:
        ang = r.choice([r.randrange(0x800), r.randrange(0x800), r.getrandbits(32),
                        (TOP - 0x150200) // 4 + r.randrange(-2, 2) & 0xFFFFFFFF])
        op = 'sine %x %x' % (word(), ang)
    else:
        p = r.choice([PT, PT, PT + 3, TOP - 8, TOP - 4, TOP - 12])
        for i in range(3):
            if p + 4 * i + 4 <= TOP:
                setup.append((p + 4 * i, 4, r.getrandbits(32)))
        op = 'ahead %x %x %x %x' % (r.getrandbits(32), r.getrandbits(32), word(), p)
    for a, w, v in setup:
        e.write(a, v.to_bytes(w, 'little'))
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    a = op.split(' ')
    x = [int(s, 16) for s in a[1:]]
    try:
        if a[0] == 'armour':
            res = e.call(0x4d195, eax=cre)
        elif a[0] == 'extra':
            res = e.call(0x614fb, eax=cre)
        elif a[0] == 'climb':
            res = e.call(0x82609, eax=x[0])
        elif a[0] == 'sine':
            res = e.call(0xce6d4, eax=x[0], edx=x[1])
        else:
            res = e.call(0xce70d, eax=x[0], edx=x[1], ebx=x[2], ecx=x[3])
        res = '%x' % res
    except emu.GameExit:
        res = 'exit'
    except (emu.Fault, emu.Hang):
        res = 'fault'
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        (cre, CSIZE), (pb, PSIZE - 0x47), (PT, 0x40), (MSG, 0x80), (0x188a40, 0x90), (0x1000000, top - 0x1000000)))
    tail = ' '.join('%x' % e.u32(TOP - 4 * i) for i in (1, 2, 3))
    print('%d %x | %s | %s | %s %s | %s %s %x' % (
        n, seed, ' '.join(pre + ['%x:%d:%x' % (a, w, v) for a, w, v in setup]) or '-',
        op, res, ' ; '.join(calls) or '-', ds, tail, e.u32(emu.RAND_SEED)))
