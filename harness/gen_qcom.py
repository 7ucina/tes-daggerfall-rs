"""The quest interpreter 29958 (qcom.c) on synthetic quests (tests/qcom.rs).

Each case is a list of setup ops both sides replay ('f ADDR LEN SEED'
fills with fill(), 'w ADDR HEX' writes), then one pass of the
interpreter. Every callee src/qcom.rs leaves unported is stubbed and
logged as 'ADDR args=ret'; the port's hook replays that log.

Line: case seed | ops | ok/fault | log | digests (DGROUP, buffers, the
XnGine byte 12B508) and the seed after."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

QB, TASKREC, OBJS, LOC, FAC, PLAYER, WHO, BDC, LAST = (
    0x300000, 0x310000, 0x320000, 0x330000, 0x340000, 0x350000, 0x360000, 0x361000, 0x362000)
BUFS = [(QB, 0x2000), (TASKREC, 0x100), (OBJS, 0x800), (LOC, 0x400), (FAC, 0x100), (PLAYER, 0x200),
        (WHO, 0x40), (BDC, 0x40), (LAST, 0x40)]
DGROUP = (0x170000, 0x46000)
ACT, CLK, SEC9 = QB + 0x100, QB + 0x1000, QB + 0x1800

# stubs: address -> registers read; returns per address
STUBS = {
    0x340A2: 2, 0x7212B: 0, 0x3EDF4: 3, 0x3053E: 2, 0x192EE: 1, 0x1B470: 2, 0x1D766: 4,
    0x4CE24: 2, 0x1D8AD: 0, 0x4BCA6: 1, 0x4BDB7: 1, 0x295BE: 2, 0x29670: 2, 0x292C5: 2, 0x33764: 2, 0x6AED1: 3, 0x6B072: 2, 0x30854: 1, 0x889DD: 2, 0x340F3: 2, 0x30275: 2, 0x3009A: 2, 0x3077F: 2, 0x341E7: 2,
    0x13E17: 2, 0x13F06: 2, 0x290DD: 2, 0x4C874: 2, 0x4C835: 2, 0x4C8CF: 2, 0x4C890: 2,
    0x8AF3E: 2, 0x12B136: 0, 0x6D13E: 1, 0xC1500: 4, 0xA0040: 3, 0x4FF2E: 0, 0x30A6E: 4,
    0x6691F: 0, 0x67309: 0, 0x69938: 3, 0x30F63: 2, 0x30FEF: 2, 0x297BA: 2, 0x65937: 4,
    0x8661C: 2, 0x9B2E2: 1, 0x31658: 3, 0x3F09F: 2, 0x7DE23: 1, 0x922F6: 3, 0x2C5ED: 3,
    0x319B6: 1,
}
POPS = {0xA0040: 8}  # the checked memset's two stack arguments
REGS = ('eax', 'edx', 'ebx', 'ecx')

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
pristine = e.read(*DGROUP)
xbyte = e.u8(0x12B508)
log, answers = [], random.Random(0)


def stub(addr, n):
    def fn(m):
        args = [m.reg(x) for x in REGS[:n]]
        if addr == 0x192EE:
            ret = FAC
        elif addr in (0x290DD, 0x297BA, 0x8661C):
            ret = answers.choice([0, 1, 1])
        elif addr == 0x6D13E:
            ret = answers.getrandbits(32)
        else:
            ret = 0
        m.set_reg('eax', ret)
        m.pop_args = POPS.get(addr, 0)
        log.append('%x %s=%x' % (addr, ','.join('%x' % v for v in args), ret))
    e.stub(addr, fn)


for a, n in STUBS.items():
    stub(a, n)


def apply(ops):
    for op in ops:
        p = op.split(' ')
        if p[0] == 'f':
            e.write(int(p[1], 16), fill(int(p[3]), int(p[2], 16)))
        else:
            e.write(int(p[1], 16), bytes.fromhex(p[2]))


def w(ops, addr, fmt, *v):
    ops.append('w %x %s' % (addr, struct.pack(fmt, *v).hex()))


NUMS = [-1, -2, 0, 1, 2, 3, 5, 9, 10, 50, 99, 100, 101, 0x8000, 360, 1439]
TYPES = list(range(0x58)) + [6, 7, 0x10, 0x1F, 0x1D, 0x25, 0x34, 0x35, 0x43, 0x4D, 0x4F, 0x52, 0x54,
                             0x13, 0x39, 0x3E, 0x41, 0x50, 0x2A, 0x8]

for n in range(count):
    seed = r.getrandbits(32)
    answers.seed(n)
    ops = ['f %x %x %d' % (a, size, n * 16 + k) for k, (a, size) in enumerate(BUFS)]
    nact = r.randrange(0, 12)
    nclk, n9 = r.randrange(0, 5), r.randrange(0, 7)
    # quest header and the record-size table
    w(ops, QB, '<hh', r.randrange(0, 300), r.choice([0, 0, r.randrange(1, 400)]))
    w(ops, QB + 0xF, '<B', r.choice([0, 2, r.randrange(256)]))
    w(ops, QB + 0x1C, '<h', nclk)
    w(ops, QB + 0x20, '<hh', nact, n9)
    # sections: items 0, places 3, people 4, clocks 6, actions 8, tasks 9
    w(ops, QB + 0x24, '<h', 0x400)
    w(ops, QB + 0x24 + 6, '<hh', 0x700, 0xA00)
    w(ops, QB + 0x24 + 12, '<h', 0x1000)
    w(ops, QB + 0x24 + 16, '<hh', 0x100, 0x1800)
    w(ops, 0x199788, '<h', 0x13)
    w(ops, 0x199788 + 6, '<hh', 0x14, 0x18)
    w(ops, 0x199788 + 12, '<h', 0x21)
    w(ops, 0x199788 + 16, '<hh', 0x57, 8)
    for i in range(nact):
        a = ACT + 0x57 * i
        ty = r.choice(TYPES)
        flags = r.choice([0, 0, 0, 1, 2, 6, r.randrange(0x10000)])
        w(ops, a, '<HH', ty, flags)
        for k in range(5):
            s = a + 6 + 15 * k
            ptr = r.choice([0, TASKREC + 4 * r.randrange(64), TASKREC + 4 * r.randrange(64)])
            w(ops, s, '<BI', r.randrange(256), ptr)
            w(ops, s + 7, '<i', r.choice(NUMS + [r.randrange(-5, 400)]))
        w(ops, a + 0x20, '<I', r.choice([0, OBJS + 0x100 * r.randrange(8)]))
        w(ops, a + 0x2F, '<I', r.choice([0, OBJS + 0x100 * r.randrange(8)]))
        w(ops, a + 0x51, '<H', r.choice([0xFFFF, r.randrange(0x400), 0x8000 | r.randrange(0x400)]))
        if r.random() < 0.4:  # small record indices for hide/show, clocks
            for o in (0x1C, 0x2B, 0x3A):
                w(ops, a + o, '<i', r.choice([-1, 0, 1, 2, 3, 5]))
        if r.random() < 0.3:  # type 54h's period / 19h's countdown
            w(ops, a + 0x2B, '<i', r.choice([0, 1, 2, 7, 60, 1440]))
    for i in range(nclk):
        c = CLK + 0x21 * i
        w(ops, c + 2, '<H', r.choice([0, 2, 0x40, 0x42, 0x82, r.randrange(0x10000)]))
        w(ops, c + 0x1D, '<I', r.randrange(6))
    for i in range(n9):
        s = SEC9 + 8 * i
        w(ops, s + 2, '<BBI', r.choice([0, 0, 1]), r.randrange(256), r.randrange(6))
    for i in range(8):
        o = OBJS + 0x100 * i
        w(ops, o, '<B', r.choice([0x41, 0, r.randrange(256)]))
        w(ops, o + 0x19, '<h', r.choice([0, r.randrange(1, 400)]))
        w(ops, o + 0x59, '<h', r.choice([0, r.randrange(1, 400)]))
        w(ops, o + 0x1B, '<H', r.randrange(12))
        w(ops, o + 0x33, '<I', r.choice([0, OBJS + 0x100 * r.randrange(8)]))
        w(ops, o + 0x71, '<H', r.choice([0, 0x200, r.randrange(0x10000)]))
    for i in range(40):
        w(ops, LOC + 0x11 * i + 0xC, '<B', r.choice([0xFF, 0, 1]))
    w(ops, FAC + 0x1D, '<h', r.randrange(-100, 101))
    w(ops, FAC + 0x36, '<B', r.choice([0, 1, 4, 5, 9]))
    w(ops, PLAYER + 0x81, '<B', r.randrange(1, 40))
    w(ops, 0x1952EC, '<' + 'B' * 32, *[r.choice([0, 0, 1, r.randrange(256)]) for _ in range(32)])
    w(ops, 0x195BF4, '<I',
      r.choice([r.getrandbits(32), r.randrange(0, 518400 * 3), 1440 * r.randrange(400)]))
    w(ops, 0x196274, '<B', r.choice([0, 0, 4, 0x10, 0x13]))
    w(ops, 0x196268, '<B', r.choice([r.randrange(62), 0x1F]))
    w(ops, 0x196298, '<B', r.choice([0, 1]))
    w(ops, 0x196271, '<B', r.randrange(5))
    w(ops, 0x1940DA, '<B', r.choice([0, 0x20, r.randrange(256)]))
    w(ops, 0x199768, '<I', r.choice([0, LAST]))
    w(ops, LAST + 0x3F, '<I', r.choice([0, 1]))
    w(ops, 0x195AA4, '<I', WHO)
    w(ops, 0x195BDC, '<I', BDC)
    w(ops, 0x195BE0, '<I', PLAYER)
    w(ops, 0x196A9C, '<I', LOC)
    w(ops, 0x196A28, '<i', r.choice([0, 3, 20, 40]))
    w(ops, 0x12AC00, '<B', 0)
    e.write(DGROUP[0], pristine)
    e.w8(0x12B508, xbyte)
    apply(ops)
    e.w32(emu.RAND_SEED, seed)
    log.clear()
    try:
        e.call(0x29958, eax=QB, budget=20_000_000)
        res = 'ok'
    except (emu.Fault, emu.Hang):
        res = 'fault'
    ds = ['%08x' % fnv(e.read(*DGROUP))] + ['%08x' % fnv(e.read(a, s)) for a, s in BUFS]
    print('%d %x | %s | %s | %s | %s %x %x' % (n, seed, ' ; '.join(ops), res, ' ; '.join(log) or '-',
                                              ' '.join(ds), e.u8(0x12B508), e.u32(emu.RAND_SEED)))
