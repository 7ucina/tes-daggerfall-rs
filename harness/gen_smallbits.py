"""Small routines the Engine answered by default (src/smallbits.rs,
tests/smallbits.rs): the left-behind notice 3C4DE, an action's binding
held 42F0F, the joystick's axis split 42E8C, haggling's counter offer
687C5, the number field 8C4E4, a recipe's ingredients all
chosen 9046D and XnGine's table marks CDC99; then streams of their own
for the holiday notice 4B796 / riding sound 82487, the logbook entry
6AED1, quests-4's 405EB, 4A8B6, 4AA47 and quests-5's 4AA47 on a written
holiday list. gen_smallbits.py FALL.EXE
[seed] [count].

Stubbed and logged: 3C6F1 (its answer planned per case, given as the
case's argument), 3F09F (eax edx), 3EC2A (eax edx), 8C4E4 (eax). Each case puts DGROUP
and the work areas back, then writes its state (logged as writes); a
sixth of them aim a pointer near the top of memory.

Line: op n seed | args | writes | result eax | calls | digests: DGROUP,
the item area, the table area, the top page, 12B500.., the keys 142300.."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 1500

ITEMS, TABLE, TOP = 0x302000, 0x310000, 0x1fff000
calls = []
planned = [0]
e.record(0x3c6f1, '3c6f1', calls, regs=(), ret=lambda: planned[0])
e.record(0x3f09f, '3f09f', calls, regs=('eax', 'edx'))
e.record(0x3ec2a, '3ec2a', calls, regs=('eax', 'edx'))
e.record(0x8c4e4, '8c4e4', calls, regs=('eax',), unless=lambda ra: ra != 0x6883b)
DG = (0x170000, 0x40000)
KEEP = [DG, (0x132f00, 0x100), (0x142300, 0x100), (0x152a00, 0x40), (0x12ac00, 0x10), (0x12b500, 0x10), (0x12da40, 0x20)]
BASE = [(a, e.read(a, k)) for a, k in KEEP]
OPS = {'left': 0x3c4de, 'binding': 0x42f0f, 'axis': 0x42e8c, 'recipe': 0x9046d, 'marks': 0xcdc99, 'offer': 0x687c5, 'number': 0x8c4e4}
EDGE = [0, 1, 0xf, 0x10, 0x11, 0xfff, 0x1000, 0x7fffff, 0x800000, 0x7fffffff, 0x80000000, 0xffffffff,
        0xfffffff0, 0xffffffef, 0xff800000]


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    seed = r.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    op = r.choice(list(OPS))
    arg = 0
    if op == 'left':
        planned[0] = r.choice([0, 0, ITEMS, r.getrandbits(32)])
        arg = planned[0]
    elif op == 'binding':
        arg = r.choice([r.randrange(0x40), r.randrange(0x40), r.randrange(0x100)])
        if aim:
            arg = r.choice([0x1fff000 - 0x195eb0 + r.randrange(0x1000), 0xffffffff, r.getrandbits(32)])
        else:
            b = r.choice([r.randrange(200), 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 211,
                          212, 213, 255, r.randrange(200, 256)])
            w(0x195eb0 + arg, 1, b)
            if b < 200:
                w(0x142308 + b, 1, r.choice([0, 1, 0x80, r.getrandbits(8)]))
        for a in (0x152a30, 0x152a31):
            w(a, 1, r.choice([0, 1, r.getrandbits(8)]))
        w(0x12ac00, 1, r.getrandbits(8))
        for a in (0x152a20, 0x152a24):
            w(a, 4, r.choice(EDGE + [r.getrandbits(32)]))
    elif op == 'axis':
        arg = r.choice(EDGE + [r.getrandbits(32), r.randrange(-0x2000, 0x2000) & 0xffffffff])
    elif op == 'recipe':
        row = r.choice([r.randrange(0x30), r.randrange(0x100)])
        w(ITEMS + 0x31, 1, row)
        arg = ITEMS
        base = 0x180b3a + row * 0x6d
        kinds = []
        for i in range(0x40):
            k = e.read(base + i, 1)[0]
            if k == 0xfe:
                break
            kinds.append((e.read(base + i + 0xa, 1)[0], k))
        # the chosen-ingredients table not yet clear (its whole 20h cleared)
        for j in range(8):
            w(0x1a9bbc + 4 * j, 4, r.getrandbits(32) | 0x01010101)
        if r.random() < 0.3 and base + 0x50 < 0x1b0000:
            # a planted row, with bytes past 7Fh (never found: the words
            # are compared with the bytes sign-extended)
            kinds = []
            for i in range(r.randrange(1, 5)):
                g = r.choice([r.randrange(0x80), r.randrange(0x80, 0xfd), 0xff])
                kd = r.choice([r.randrange(0x80), r.randrange(0x80, 0xfd), 0xff])
                w(base + i, 1, kd)
                w(base + i + 0xa, 1, g)
                kinds.append((g, kd))
            w(base + len(kinds), 1, 0xfe)
        # the chosen items: some of the recipe's, some others
        n_ch = r.choice([0, 1, 2, 5, 8, 32, r.randrange(40)])
        if r.random() < 0.1:
            n_ch = r.choice([0xffffffff, 0x80000000, 0x10000])
        w(0x1aa3e4, 4, n_ch)
        for k in range(min(n_ch, 40)):
            o = ITEMS + 0x100 + 0x80 * k
            w(0x1a9bdc + 4 * k, 4, o if not (aim and k == 0) else TOP + 0xfc0 + r.randrange(0x40))
            if kinds and r.random() < 0.8:
                g, kd = r.choice(kinds)
                w(o + 0x67, 2, g if g < 0x80 or r.random() < 0.5 else g | 0xff00)
                w(o + 0x69, 2, kd if kd < 0x80 or r.random() < 0.5 else kd | 0xff00)
            if r.random() < 0.2:
                w(o + 0x67, 2, r.getrandbits(16))
        if r.random() < 0.3 and kinds:
            # all of the recipe's present, in a scrambled order
            ks = kinds[:]
            r.shuffle(ks)
            w(0x1aa3e4, 4, len(ks))
            for k, (g, kd) in enumerate(ks):
                o = ITEMS + 0x100 + 0x80 * k
                w(0x1a9bdc + 4 * k, 4, o)
                w(o + 0x67, 2, g if g < 0x80 or r.random() < 0.5 else g | 0xff00)
                w(o + 0x69, 2, kd if kd < 0x80 or r.random() < 0.5 else kd | 0xff00)
        if aim and r.random() < 0.5:
            arg = TOP + 0xfc0 + r.randrange(0x40)
    elif op == 'offer':
        buf = ITEMS + 0x200 if not aim else TOP + 0xfe0 + r.randrange(0x20)
        w(0x195c44, 4, (buf - 0xd6d8) & 0xffffffff)
        price = r.choice([0.0, 12.7, -3.5, 99.99, 1e10, -1e10, 2147483647.9, -2147483648.5, 2147483648.0,
                          r.uniform(-1e6, 1e6), r.uniform(0, 5000)])
        bits = struct.unpack('<Q', struct.pack('<d', price))[0]
        if r.random() < 0.1:
            bits = r.getrandbits(64)
        w(0x1a3ab4, 4, bits & 0xffffffff)
        w(0x1a3ab8, 4, bits >> 32)
    elif op == 'number':
        arg = r.choice(EDGE + [r.randrange(100), r.randrange(100000), r.getrandbits(32)])
        w(0x12da50, 1, r.getrandbits(8))
        w(0x142307, 1, r.getrandbits(8))
    else:
        arg = r.choice([r.randrange(8), r.randrange(0x40), r.getrandbits(32)])
        slot = 0x132f6c + 4 * (arg & 0x3f)
        if arg < 0x40:
            t = r.choice([0, TABLE, TABLE + 0x100, TOP + r.randrange(0xffe)])
            if not aim and t >= TOP:
                t = TABLE
            w(slot, 4, t)
            # a table near the top: its count (0: the `loop` runs on until a
            # write faults) walks past the top; one below the stack keeps
            # its walk clear of the stack (3F0000 down)
            if t >= TOP:
                w(t, 2, r.choice([0, 1, 0x40, 0xffff, 0x8000]))
            elif t:
                w(t, 2, r.choice([1, 2, 3, 10, 0x20, r.randrange(1, 0x40)]))
    try:
        v = e.call(OPS[op], eax=arg)
        res = '%x' % (v & 0xffffffff) if op not in ('left', 'axis', 'offer', 'number') else 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TABLE, 0x4000)), fnv(e.read(TOP, 0x1000)), fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x142300, 0x100))]
    print('%s %d %x | %x | %s | %s | %s | %s' % (
        op, n, seed, arg, ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r.random() < 1 / 6)


# defaults-9's two, on their own stream (the first lines unchanged):
# today's holiday told 4B796 and the riding sound let go 82487
e.record(0x696f9, '696f9', calls, regs=('eax',), ret=lambda: planned[0])
e.record(0x696a3, '696a3', calls, regs=('eax',))
r2 = random.Random(0xd9 ^ (int(sys.argv[2]) if len(sys.argv) > 2 else 1))
HOL_DAYS = [e.read(0x17ca24 + 2 * i, 2) for i in range(0x35)]
HOL_DAYS = [int.from_bytes(b, 'little') for b in HOL_DAYS]
HOL_REGS = [e.read(0x17ca8e + i, 1)[0] for i in range(0x35)]


def case2(n):
    leakcheck.case(e)
    del calls[:]
    seed = r2.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    op = r2.choice(['holiday', 'holiday', 'ride'])
    arg = 0
    if op == 'holiday':
        i = r2.randrange(0x35)
        reg = HOL_REGS[i]
        day = HOL_DAYS[i]
        k = r2.random()
        if k < 0.5:
            # a holiday's day, in its region (or any, for an everywhere one)
            region = (reg - 1) & 0xff if reg != 0xff else r2.getrandbits(8)
            if r2.random() < 0.2:
                region = r2.getrandbits(8)
            yd = day + r2.choice([0, 0, 0, -1, 1])
            t = (r2.randrange(0x200) * 518400 + ((yd - 1) & 0xffff) * 1440 + r2.randrange(1440)) & 0xffffffff
        else:
            region = r2.choice([r2.getrandbits(8), 0xff, 0xfe, 0])
            t = r2.choice([r2.getrandbits(32), r2.getrandbits(24), 0, 0xffffffff, 0x163 * 1440, 0x164 * 1440,
                           0x162 * 1440 + 1439])
        w(0x195bf4, 4, t)
        w(0x196268, 1, region)
        w(0x12b508, 1, r2.getrandbits(8))
    else:
        planned[0] = r2.choice([0, 0, 1, r2.getrandbits(32)])
        arg = planned[0]
        w(0x1a5ad0, 4, r2.getrandbits(32))
    try:
        e.call(0x4b796 if op == 'holiday' else 0x82487)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TABLE, 0x4000)), fnv(e.read(TOP, 0x1000)), fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x142300, 0x100))]
    print('%s %d %x | %x | %s | %s | %s | %s' % (
        op, n, seed, arg, ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count // 5):
    case2(count + n)


# defaults-9's logbook entry 6AED1 (a quest's line noted), on a stream of
# its own: the logbook block at ITEMS ([1959B0]), running quests planted
# under [195A00]'s object in TABLE, the place name at ITEMS + 3000h
r3 = random.Random(0x6aed1 ^ (int(sys.argv[2]) if len(sys.argv) > 2 else 1))


def case3(n):
    leakcheck.case(e)
    del calls[:]
    seed = r3.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    ids = ITEMS + 0x47
    w(0x1959b0, 4, ITEMS)
    root = TABLE
    w(0x195a00, 4, root)
    running = [r3.choice([r3.randrange(1, 0x100), r3.getrandbits(16)]) for _ in range(r3.randrange(6))]
    prev = root + 0x3f
    for k, q in enumerate(running):
        o = TABLE + 0x100 + 0x80 * k
        w(prev, 4, o)
        w(o, 1, r3.choice([0xe, 0xe, 0xe, 0xd]))
        w(o + 0x47, 2, q)
        prev = o + 0x37
    w(prev, 4, 0)
    full = r3.random() < 0.15
    for i in range(0x20):
        v = r3.choice([0, 0, 0] + running * 2 + [r3.getrandbits(16)])
        if full:
            v = r3.choice(running or [1]) if running else 0
        w(ids + 2 * i, 2, v)
    quest = r3.choice(running + [r3.getrandbits(8), 0] if running else [r3.getrandbits(8), 0])
    quest = r3.choice([quest & 0xff, quest & 0xff, r3.getrandbits(32)])
    msg = r3.getrandbits(32)
    slot = r3.choice([0, 3, 9, 10, 11, 19, 25, r3.randrange(10), 0xffffffff, 0x80000000])
    place = ITEMS + 0x3000
    name = bytes(r3.randrange(0x20, 0x7f) for _ in range(r3.choice([0, 5, 16, 0x1f, 0x20, 0x30])))
    e.write(place, name + b'\0')
    writes.append('name:%s' % (name.hex() or '-'))
    w(0x195bdc, 4, place if r3.random() < 0.9 else TOP + 0xff0 + r3.randrange(0x10))
    w(0x195bf4, 4, r3.getrandbits(32))
    # the memory checker on: the checked calls' values noted
    w(0x188aad, 1, r3.choice([0, 0, 1]))
    if r3.random() < 0.08:
        w(0x1959b0, 4, TOP + r3.randrange(0x1000))
    try:
        e.call(0x6aed1, eax=quest, edx=msg, ebx=slot)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TABLE, 0x4000)), fnv(e.read(TOP, 0x1000)), fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x142300, 0x100))]
    print('logadd %d %x | %x %x %x | %s | %s | %s | %s' % (
        n, seed, quest, msg, slot, ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count // 5):
    case3(count + count // 5 + n)


# quests-4's small ones, a stream of their own: the town people's range
# 405EB ([1996F0] from the world's +1Bh word), parse.c's building stub
# 4A8B6 (always 0) and holiday name 4AA47(clock, region) - their EAX the
# result (405EB's: 'ok')
r4 = random.Random(0x405eb ^ (int(sys.argv[2]) if len(sys.argv) > 2 else 1))


def case4(n):
    leakcheck.case(e)
    del calls[:]
    seed = r4.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    op = r4.choice(['range', 'zero', 'holname', 'holname'])
    args = [r4.getrandbits(32), r4.getrandbits(32)]
    if op == 'range':
        # (now and then the world's word past the top of memory: the read faults)
        world = r4.choice([ITEMS + r4.randrange(0x100), TABLE, TOP + 0xfd0 + r4.randrange(0x30)])
        w(0x195ac4, 4, world)
        if world + 0x1d <= TOP + 0x1000:
            w(world + 0x1b, 2, r4.choice([0xffff, 0xffff, 0, 1, 0x7fff, 0xfffe, r4.getrandbits(16)]))
    elif op == 'holname':
        i = r4.randrange(0x35)
        if r4.random() < 0.6:
            reg = HOL_REGS[i]
            region = (reg - 1) & 0xff if reg != 0xff else r4.getrandbits(8)
            yd = HOL_DAYS[i] + r4.choice([0, 0, -1, 1])
            t = (r4.randrange(0x200) * 518400 + ((yd - 1) & 0xffff) * 1440 + r4.randrange(1440)) & 0xffffffff
        else:
            region = r4.choice([r4.getrandbits(8), 0xff, r4.getrandbits(32)])
            t = r4.choice([r4.getrandbits(32), 0, 0x163 * 1440, 0x164 * 1440])
        args = [t, region]
    try:
        v = e.call({'range': 0x405eb, 'zero': 0x4a8b6, 'holname': 0x4aa47}[op], eax=args[0], edx=args[1])
        res = 'ok' if op == 'range' else '%x' % v
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TABLE, 0x4000)), fnv(e.read(TOP, 0x1000)), fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x142300, 0x100))]
    print('%s %d %x | %x %x | %s | %s | %s | %s' % (
        op, n, seed, args[0], args[1], ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count // 5):
    case4(count + 2 * (count // 5) + n)


# quests-5: 4AA47 on a holiday list of its own (written into the region
# bytes 17CA8E and days 17CA24 - the shipped list starts with its end,
# FFh, so it always answers 0): the region compared whole against the
# byte + 1 (a region of FFFFFFFFh meets a 0 byte), on a stream of its own
r5 = random.Random(0x4aa47 ^ (int(sys.argv[2]) if len(sys.argv) > 2 else 1))


def case5(n):
    leakcheck.case(e)
    del calls[:]
    seed = r5.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    region = r5.choice([0xffffffff, 0xffffffff, 0x1ff, 0xff, 0x100, r5.getrandbits(8), r5.getrandbits(32)])
    yd = r5.randrange(1, 0x170)
    t = (r5.randrange(0x200) * 518400 + (yd - 1) * 1440 + r5.randrange(1440)) & 0xffffffff
    k = r5.randrange(1, 7)
    for j in range(k):
        w(0x17ca8e + j, 1, r5.choice([0, (region + 1) & 0xff, r5.getrandbits(8), 0xfe]))
        w(0x17ca24 + 2 * j, 2, r5.choice([yd, yd - 1, yd + 1, 0, 0x8000, r5.getrandbits(16)]))
    if r5.random() < 0.8:
        w(0x17ca8e + k, 1, 0xff)
    args = [t, region]
    try:
        res = '%x' % e.call(0x4aa47, eax=t, edx=region)
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TABLE, 0x4000)), fnv(e.read(TOP, 0x1000)), fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x142300, 0x100))]
    print('%s %d %x | %x %x | %s | %s | %s | %s' % (
        'holname', n, seed, args[0], args[1], ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count // 5):
    case5(count + 3 * (count // 5) + n)
