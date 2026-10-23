"""qmisc.c's routines and the offer 4C075 called directly (tests/qmisc.rs):
the world twin 310E1, the hand-over 3053E, the item icons 30A6E, the
pickpocket's give 31658, the move to a quest place 319B6, and 4C075.

The session is gen_qcom.py's (the object system, made by the original's
8DCE3 under the world root: the player, a container, 8 objects, a
membership's place, the four inventory containers), restored from a
snapshot. Each case replays its set-up ops ('f ADDR LEN SEED' fills,
'w ADDR HEX' writes), then calls one routine with set-ups aimed at its
branches. Unported callees are stubbed and logged 'ADDR args=ret';
3053E's stale [ebp-1Ch] is logged as a call of 306C5; the yes/no box
7DE23 sets mode 8 and the answer [196271], CDD81 mode 0 again.

Line: case seed | ops | op args | ok/fault | log | digests (the image,
buffers, the arena) and the seed after."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

QB, LOC, FAC, PICS, BK, WHO, BDC = 0x300000, 0x330000, 0x340000, 0x350000, 0x351000, 0x360000, 0x361000
BUFS = [(QB, 0x2000), (LOC, 0x400), (FAC, 0x100), (PICS, 0x400), (BK, 0x100), (WHO, 0x40), (BDC, 0x40)]
IMAGE = (0x10000, 0x1B4000 - 0x10000)
FACID = 0x123
STUBS = {0x70624: 2, 0x1EE84: 1, 0x1F0C5: 0, 0x7CBA1: 1, 0x1DD39: 1, 0x876AD: 4, 0x86794: 1,
         0x8661C: 2, 0x51DCF: (0, 2, 3), 0x4FF2E: 0, 0x7CD98: 0, 0x3F358: 0, 0x81425: 0, 0x3EDF4: 3,
         # 97101's (the pickpocket's give runs it for real)
         0x3F09F: 2}
REGS = ('eax', 'edx', 'ebx', 'ecx')

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
log, answers = [], random.Random(0)
e.call(0x8d8cc)
world = e.u32(0x195AC4)
PLAYER_OBJ = e.call(0x8dce3, eax=world, edx=0, ebx=0x300)
CONTAINER = e.call(0x8dce3, eax=world, edx=0, ebx=0x40)
OBJS = [e.call(0x8dce3, eax=world, edx=0, ebx=0x80) for _ in range(8)]
e.call(0x8dce3, eax=PLAYER_OBJ, edx=0, ebx=0x0D)
for k in range(4):
    e.w32(0x1959d8 + 4 * k, e.call(0x8dce3, eax=world, edx=0, ebx=0x10))
PLAYER = PLAYER_OBJ + 0x47
snap = dos.Snapshot(e, d)
answer = [0]


def stub(addr, regs):
    regs = [REGS[i] for i in regs] if isinstance(regs, tuple) else list(REGS[:regs])

    def fn(m):
        args = [m.reg(x) for x in regs]
        ret = 0
        if addr in (0x8661C, 0x1EE84):
            ret = answers.choice([0, 1, 1])
        elif addr == 0x51DCF:
            ret = answer[0]
        m.set_reg('eax', ret)
        log.append('%x %s=%x' % (addr, ','.join('%x' % v for v in args), ret))
    e.stub(addr, fn)


for a, n in STUBS.items():
    stub(a, n)


def box(m):
    log.append('7de23 %x=0' % m.reg('eax'))
    m.w8(0x196274, 8)
    m.w8(0x196271, answer[0])   # 1 yes, 2 no, 0 neither


def wait(m):
    log.append('cdd81 %x=0' % m.reg('eax'))
    m.w8(0x196274, 0)


def stale(m):
    log.append('306c5 =%x' % m.u32(m.reg('ebp') - 0x1c))
    return emu.PASS


def vga(m):
    # the offer's VGA clear (4C159) only; the ported routines' run for real
    if m.u32(m.reg('esp')) != 0x4C15E:
        return emu.PASS
    log.append('a0040 %x,%x,%x=0' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
    m.pop_args = 8


e.stub(0x7de23, box)
e.stub(0xcdd81, wait)
e.stub(0x306c5, stale)
e.stub(0xa0040, vga)


def w(ops, addr, fmt, *v):
    ops.append('w %x %s' % (addr, struct.pack(fmt, *v).hex()))


def apply(ops):
    for op in ops:
        p = op.split(' ')
        if p[0] == 'f':
            e.write(int(p[1], 16), fill(int(p[3]), int(p[2], 16)))
        else:
            e.write(int(p[1], 16), bytes.fromhex(p[2]))


def objects(ops, n):
    """The 8 objects: kinds, faction words, positions, partners."""
    for i, o in enumerate(OBJS):
        ops.append('f %x 80 %d' % (o + 0x47, n * 1000 + i))
        w(ops, o, '<B', r.choice([2, 0x12, 0x28, 0x29, 8, 0x22, 0, 0x41]))
        w(ops, o + 3, '<HH', r.randrange(0x10000), r.randrange(0x10000))
        w(ops, o + 7, '<iii', r.randrange(1 << 24), r.randrange(1 << 16), r.randrange(1 << 24))
        w(ops, o + 0x15, '<H', r.choice([0, 4, 0x800, 0x804, r.randrange(0x10000)]))
        w(ops, o + 0x1B, '<HH', r.choice([0, 0, 1, 3, 9]), r.randrange(0x10000))
        w(ops, o + 0x26, '<B', r.randrange(256))
        w(ops, o + 0x2B, '<I', r.getrandbits(32))
        w(ops, o + 0x33, '<I', r.choice([0, r.choice([x for x in OBJS if x != o])]))
        w(ops, o + 0x59, '<H', r.choice([0, FACID, 0x202, r.randrange(1, 400)]))
        w(ops, o + 0x47 + 2, '<B', r.choice([0, 0x80, 0x81, r.randrange(256)]))
        w(ops, o + 0x47 + 0x40, '<H', r.choice([0, 1, 2, 3]))
        # 97101 sorts by group; letters of credit (1Bh kind 0) aside
        w(ops, o + 0x47 + 0x20, '<HH', r.choice([0x1B, r.randrange(30)]), r.choice([0, 1, r.randrange(0x10000)]))
        w(ops, o + 0x47 + 0x43, '<h', r.choice([-1, 0, 1]))


for n in range(count):
    seed = r.getrandbits(32)
    answers.seed(n)
    ops = ['f %x %x %d' % (a, s, n * 16 + k) for k, (a, s) in enumerate(BUFS)]
    objects(ops, n)
    # the faction table (one faction) and the building kinds (504D8)
    w(ops, FAC + 0x21, '<H', r.choice([FACID, 0xF0]))
    w(ops, FAC + 0x2F, '<H', r.randrange(12))
    w(ops, FAC + 0x1D, '<h', r.randrange(-100, 101))
    w(ops, FAC + 0x36, '<B', r.choice([0, 1, 4, 5, 9]))
    w(ops, FAC + 0x38, '<' + 'I' * 9, *[r.choice([0, 0, FACID]) for _ in range(6)], 0, 0, 0)
    w(ops, 0x19672C, '<I', FAC)
    w(ops, 0x196710, '<I', 1)
    w(ops, 0x195C90, '<I', r.choice([0, 4, 12]))
    for k in range(12):
        w(ops, 0x1918D4 + 0x28 * k, '<H', k)
        w(ops, 0x1918D4 + 0x28 * k + 6, '<B', r.choice([0, 1, 3]))
    w(ops, 0x195AA4, '<I', WHO)
    w(ops, 0x195BDC, '<I', BDC)
    w(ops, 0x195BE0, '<I', PLAYER)
    w(ops, 0x195AA0, '<I', PLAYER_OBJ)
    w(ops, 0x199764, '<I', QB)
    w(ops, 0x195BF4, '<I', r.getrandbits(32))
    w(ops, 0x196274, '<B', r.choice([0, 0, 4, 8]))
    op = r.choice(['t'] * 4 + ['h'] * 3 + ['i'] * 3 + ['p'] * 4 + ['m'] * 2 + ['o'] * 3)
    args = []
    if op == 't':
        o = r.choice(OBJS)
        tgt = r.choice([0, 0] + OBJS)
        k = r.choice([2, 0x12, 0x28, 0x29, 0x29, 0x29, 0x41])
        w(ops, o, '<B', k)
        if tgt and k == 0x29:
            w(ops, tgt, '<B', r.choice([8, 0x22, 0x28, 0x28, 1]))
        if tgt and r.random() < 0.5:
            # a target whose id names another object (kind 28h's lookup)
            w(ops, tgt + 0x1F, '<I', e.u32(r.choice(OBJS) + 0x1F))
        if tgt == 0:
            # the parent: the quest-map root (27h) or one with a world twin
            w(ops, o + 0x43, '<I', r.choice([PICS, CONTAINER]))
            w(ops, PICS, '<B', r.choice([0x27, 0]))
            w(ops, PICS + 0x1F, '<I', e.u32(r.choice(OBJS) + 0x1F))
        if k in (2, 0x12) and r.random() < 0.6:
            # children to copy (6Bh-byte blocks), chained by +37h
            kids = r.sample([x for x in OBJS if x not in (o, tgt)], r.randrange(1, 3))
            w(ops, o + 0x3F, '<I', kids[0])
            for a, b in zip(kids, kids[1:] + [0]):
                w(ops, a + 0x37, '<I', b)
        if r.random() < 0.3:
            w(ops, o + 0x1B, '<H', 0)
        args = [o, tgt]
    elif op == 'h':
        a = QB + 0x100
        ops.append('w %x %s' % (QB + 6, r.choice([b'L0A01L00', b'o0a0al00', b'L0A01L01', b'M0B00Y00']).hex()))
        w(ops, QB + 2, '<h', r.choice([0, FACID, FACID, 0xF0]))
        w(ops, QB + 0x24, '<h', 0x400)
        w(ops, QB + 0x10, '<h', r.choice([0, 1, 3, 8]))
        for k in range(1, 5):
            w(ops, a + 15 * k + 0xD, '<i', r.choice([-1, 0, 1]))
            w(ops, a + 15 * k + 0x11, '<I', r.choice(OBJS + [OBJS[0], 0]))
        for k in range(8):
            w(ops, QB + 0x400 + 0x13 * k + 7, '<I', r.getrandbits(32))
            w(ops, QB + 0x400 + 0x13 * k + 0xB, '<I', r.choice(OBJS + [0]))
        w(ops, 0x195B20, '<I', r.choice([CONTAINER, PLAYER_OBJ]))
        args = [QB, a]
    elif op == 'i':
        o = r.choice(OBJS)
        w(ops, o, '<B', r.choice([0x12, 2, 2]))
        w(ops, o + 0x59, '<H', r.choice([0x202, 0x202, 0, 0x203]))
        used = r.choice([0, 0, 1, 3, 9, 10])
        for k in range(11):
            w(ops, 0x195A14 + 10 * k + 2, '<I', (r.getrandbits(32) | 1) if k < used else 0)
        w(ops, 0x195D04, '<5I', *[PICS + 0x40 * k for k in range(5)])
        for k in range(16):
            w(ops, PICS + 0x40 * (k // 4) + 0x10 * (k % 4) + 0xA, '<H', r.choice([0, 4, 0x14, r.randrange(0x30)]))
        args = [o, r.choice([0, 1]), r.choice([0, 1, 5]), r.getrandbits(32)]
    elif op == 'p':
        a = QB + 0x100
        o = r.choice(OBJS)
        w(ops, a + 2, '<H', r.choice([0, 0, 2, 4]))
        w(ops, a + 0x20, '<I', o)
        w(ops, a + 0x51, '<H', 0xFFFF)
        fail = r.choice([None, None, None, 0, 1, 2, 3, 4, 5, 6, 7, 8])
        clock = r.getrandbits(32)
        vals = [(0x19629E, '<B', 0), (0x195B14, '<I', 0), (0x1962A8, '<B', 0), (0x196274, '<B', 0),
                (0x1789FA, '<B', 1), (BDC + 0x22, '<B', r.choice([0, 1, 2, 3, 5, 6, 8, 9]))]
        for i, (at, f, v) in enumerate(vals):
            if fail == i:
                v = {0x1789FA: 0, BDC + 0x22: r.choice([4, 7, 10, 0x80])}.get(at, 1)
            w(ops, at, f, v)
        # the race (+43h; 8 a vampire) against 196280
        race = r.choice([8, 0, 0])
        w(ops, PLAYER + 0x43, '<B', race)
        w(ops, 0x196280, '<B', int(race != 8) if fail != 6 else int(race == 8))
        ops.append('w %x %s' % (0x195BF4, struct.pack('<I', clock).hex()))
        w(ops, a + 0x53, '<I', clock if fail == 7 else (clock - r.choice([1, 2, 60])) & 0xFFFFFFFF)
        w(ops, PLAYER + 0x16F, '<27I', *[0] * 27)
        w(ops, 0x1959D8, '<' + 'I' * 40, *([CONTAINER, PLAYER_OBJ] * 20))
        args = [QB, a, r.choice([0, 0, 0, 1])]
    elif op == 'm':
        a = QB + 0x100
        w(ops, 0x196268, '<B', r.randrange(62))
        w(ops, a + 0x2B, '<I', r.randrange(62))
        w(ops, 0x196A9C, '<I', LOC)
        cnt = r.choice([0, 3, 20, 40])
        w(ops, 0x196A28, '<i', cnt)
        for i in range(40):
            w(ops, LOC + 0x11 * i, '<I', r.randrange(8) | r.choice([0, 0x80000]) | (r.randrange(4096) << 20))
        w(ops, a + 0x3A, '<I', r.choice([r.randrange(8), r.randrange(8), 0x80000 | r.randrange(8), 99]))
        w(ops, a + 0x20, '<I', r.choice(OBJS))
        w(ops, 0x195A98, '<I', r.choice(OBJS))
        args = [a]
    else:
        ops.append('w %x %s' % (QB + 6, r.choice(['T', 'u', 'Z', '9', '1', 'A', 'm', 'S']).encode().hex()))
        w(ops, QB + 0xB, '<B', ord(r.choice('YyNA')))
        w(ops, 0x1850E5, '<' + 'I' * 16, *[r.getrandbits(32) for _ in range(16)])
        answer[0] = r.choice([0, 1, 1, 2])
        args = [QB, answer[0]]
    snap.restore()
    for a, s in BUFS:
        e.write(a, bytes(s))
    apply(ops)
    e.w32(emu.RAND_SEED, seed)
    log.clear()
    addr = {'t': 0x310E1, 'h': 0x3053E, 'i': 0x30A6E, 'p': 0x31658, 'm': 0x319B6, 'o': 0x4C075}[op]
    regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), args[:4] if op != 'o' else args[:1]))
    try:
        v = e.call(addr, budget=20_000_000, **regs)
        res = 'ok %x' % v if op in 'to' else 'ok'
    except (emu.Fault, emu.Hang):
        res = 'fault'
    top = d.arena
    ds = ['%08x' % fnv(e.read(*IMAGE))] + ['%08x' % fnv(e.read(a, s)) for a, s in BUFS]
    ds.append('%08x' % fnv(e.read(0x1000000, top - 0x1000000)))
    print('%d %x | %s | %s %s | %s | %s | %s %x' % (n, seed, ' ; '.join(ops), op, ' '.join('%x' % x for x in args),
                                                res, ' ; '.join(log) or '-', ' '.join(ds), e.u32(emu.RAND_SEED)))
