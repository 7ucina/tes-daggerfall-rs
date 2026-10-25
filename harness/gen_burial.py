"""Vectors for becoming a vampire's burial (663CC..6643F in 66352,
disease.rs's burial) on real regions: the region's dungeon of a random
rank read into the work area (1E34D), the player put there (876AD),
the world's kind-9 marker 0 (9A0A0) cleared if found (9A6D0, XnGine,
stubbed) and the area let go (86397) - all but 9A6D0 for real.

    gen_burial.py FALL.EXE GAME_DIR [SEED [COUNT]]

The slice runs in 66352's frame (its work area [ebp-58h] at AREA), on
regionworld sessions (POLITIC/CLIMATE loaded) with 876AD's unported
callees stubbed as gen_enter stubs them (harness/entercase.py; the block
builders too), logged 'ADDR args=ret'. A 'region R' line starts each
session; a case's line is 'B n seed | steps | count | result | calls |
digests seed' with entercase's world steps; 'count' is [196A30] (the
locations 66352 draws from). Faults compare state and calls up to the
faulting access; a spent budget is 'hang' (result only)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from regionworld import RegionWorld  # noqa: E402
import entercase  # noqa: E402

AREA = emu.STACK_TOP - 0x400   # 66352's [ebp-58h]
START, END = 0x663CC, 0x6643F
BUDGET = 50_000_000
REGIONS = [17, 23, 5]
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 150
log = []
rets = {}
light = [0]


def r_stub(re, addr, regs, answer=None):
    def fn(m):
        args = [m.reg(x) for x in regs]
        ret = answer() if answer else 0
        m.set_reg('eax', ret)
        log.append('%x %s=%x' % (addr, ','.join('%x' % v for v in args), ret))
    re.stub(addr, fn)


def r_box(m):
    log.append('50069 %x=0' % m.reg('eax'))
    m.w32(0x187CAD, 0)
    if m.u8(0x1962AA) == 0:
        m.exited = 10
        m.uc.emu_stop()


def r_light():
    v = (rets[0x25bdd] + 7 * light[0] + (light[0] >> 8)) & 0xFF
    light[0] += 1
    return v


def session(region):
    rw = RegionWorld(sys.argv[1], sys.argv[2], region, tables=True)
    re = rw.e
    for a, _, regs in entercase.STUBS:
        r_stub(re, a, regs)
    for a, _, regs in entercase.ANSWERED:
        r_stub(re, a, regs, (lambda a=a: rets[a]))
    r_stub(re, 0x25bdd, ('eax',), r_light)
    re.stub(0x50069, r_box)
    re.stub(0x1dc12, lambda m: emu.PASS)
    print('region %x | -' % region)
    return rw


def run_slice(e):
    """663CC..6643F in 66352's frame, its work area at AREA."""
    from unicorn import UcError
    from unicorn.x86_const import UC_X86_REG_EFLAGS, UC_X86_REG_EIP
    esp = AREA - 0x200
    for x, v in dict(eax=0, edx=0, ebx=0, ecx=0, esi=0, edi=0, ebp=AREA + 0x58, esp=esp).items():
        e.set_reg(x, v)
    e.uc.reg_write(UC_X86_REG_EFLAGS, 0x202)
    e.fault = None
    e.exited = None
    try:
        e.uc.emu_start(START, END, count=BUDGET)
    except UcError as x:
        raise emu.Fault(e.fault or str(x))
    if e.exited is not None:
        raise emu.GameExit(e.exited)
    if e.uc.reg_read(UC_X86_REG_EIP) != END:
        raise emu.Hang('budget')


def case(rr, rw, k, aim=None):
    re = rw.e
    seed = rr.getrandbits(32)
    rw.restore()
    entercase.r_clear(re)
    log.clear()
    light[0] = 0
    real = re.u32(0x196a28)
    locs = re.u32(0x196a9c)
    li = rr.randrange(real) if real else 0
    loc_rec = locs + 0x11 * li if real else 0
    steps = entercase.r_setup(rr, re, 'relocate', loc_rec)

    def st(*xs):
        steps.append([xs[0]] + ['%x' % (x & 0xFFFFFFFF) for x in xs[1:]])
    if aim == 'mark':
        # the world's kind-9 markers 9A0A0 looks for: kind 22h, word
        # C7h << 7 | (9 + 2) (bits 5-6 free), some near misses, some under
        # a block; one or two of them
        n_obj = 1 + sum(1 for x in steps if x[0] in ('p', 'c'))
        for _ in range(rr.choice([1, 1, 2])):
            parent = 0
            if rr.random() < 0.3:
                st('c', 0, 0x60, 0x2f, rr.getrandbits(32))
                parent = n_obj
                n_obj += 1
            st('c', parent, 0x60, 0x22, rr.getrandbits(32))
            st('y', n_obj, 0x1b, rr.choice([0x638b, 0x638b, 0x63ab, 0x63eb, 0x638a, 0x638c, 0x678b]))
            n_obj += 1
    # the work area: the stack's old bytes there
    st('f', AREA, rr.getrandbits(32), 0x34)
    dungeons = re.u32(0x196a84)
    n = rr.choice([dungeons, dungeons, dungeons, 1, 2, 0, real, 0xfffffffd, rr.randrange(1, 0x40)])
    if aim == 'none':
        n = 0
    st('w', 0x196a30, n)
    entercase.build(rw, steps)
    rets.clear()
    rets[0xc2d81] = rr.choice([re.u32(loc_rec) & 0xFFFFF if loc_rec else 0x12345, 0x12345])
    rets[0x41347] = rr.choice([0, 1])
    rets[0x342e3] = rr.choice([0, 1])
    rets[0x14b45b] = rr.getrandbits(16)
    rets[0x9a6d0] = rr.choice([0] + [1] * 6)
    rets[0x4083a] = rr.choice([0, 1, 1])
    rets[0xc7fd9] = rr.randrange(60000)
    rets[0x25bdd] = rr.randrange(256)
    re.w32(emu.RAND_SEED, seed)
    try:
        run_slice(re)
        res = 'ok'
    except emu.Hang:
        res = 'hang'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    ds = '%s %08x' % (entercase.r_digests(rw), fnv(re.read(AREA, 0x34)))
    print('B %d %x | %s | %x | %s | %s | %s %x' % (k, seed, ' '.join(':'.join(s) for s in steps), n, res,
                                                 ' ; '.join(log) or '-', ds, re.u32(emu.RAND_SEED)))


rr = random.Random(seed0)
rw = None
k = 0
for region in REGIONS:
    if rw is not None:
        rw.e.close()
    rw = session(region)
    for _ in range(count // len(REGIONS)):
        case(rr, rw, k)
        k += 1
# Aim 1 (its own stream, after the cases above): the world holds kind-9
# markers (9A0A0 finds one, 9A6D0 clears it), and the locations' count at
# its edges.
ra = random.Random(seed0 * 1000 + 1)
for region in REGIONS:
    rw.e.close()
    rw = session(region)
    for _ in range((int(sys.argv[5]) if len(sys.argv) > 5 else 120) // len(REGIONS)):
        case(ra, rw, k, aim='mark')
        k += 1
rw.e.close()
