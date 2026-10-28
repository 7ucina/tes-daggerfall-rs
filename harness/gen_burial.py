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
    # (the load/tree parts' 20057, the position settled, runs for real:
    # the terrain lookup on the session's CLIMATE)
    print('region %x | -' % region)
    return rw


def run_slice(e, start=START, end=END, ebp=AREA + 0x58, esp=AREA - 0x200):
    """start..end in a caller's frame (by default 663CC..6643F in 66352's,
    its work area at AREA)."""
    from unicorn import UcError
    from unicorn.x86_const import UC_X86_REG_EFLAGS, UC_X86_REG_EIP
    for x, v in dict(eax=0, edx=0, ebx=0, ecx=0, esi=0, edi=0, ebp=ebp, esp=esp).items():
        e.set_reg(x, v)
    e.uc.reg_write(UC_X86_REG_EFLAGS, 0x202)
    e.fault = None
    e.exited = None
    try:
        e.uc.emu_start(start, end, count=BUDGET)
    except UcError as x:
        raise emu.Fault(e.fault or str(x))
    if e.exited is not None:
        raise emu.GameExit(e.exited)
    if e.uc.reg_read(UC_X86_REG_EIP) != end:
        raise emu.Hang('budget')


# PART 'load' (gen_loadarea.py): the save loader's area load instead -
# 7A983's tree section header, 7AB25..7AC54 in its frame (FRAME; the save
# directory string at ebp-440h): the region byte noted and set to FFh,
# SAVETREE.DAT's version, position, location word and outdoors byte read
# (a header written into the DOS model each case), the position settled
# (20057, the terrain lookup, for real), then 876AD(the noted region, outdoors,
# location, 0) for real - always a change of region from FFh, so 86314
# runs and 1DF7F (stubbed) is asked - or, for location FFFFh, the camera
# (C2FF5, stubbed) and two tables cleared. Line: 'L n seed | steps | hdr |
# result | calls | digests seed', hdr = 'region out loc x y z version'.
LOAD = globals().get('PART') == 'load'
# PART 'tree' (gen_loadtreearea.py): the whole of 7A983's tree section
# (7AB25..7ACC1) on the session's own world, saved first by 7A638's tree
# part (7A71E..7A87B, as gen_loadtree.py): the header part above, 876AD for
# real, then the area object deleted, the area records, both trees and the
# links read back over the same world. The save's own steps: its path
# (S at 1903A4), no running quest (the quests' parent cleared), the area
# records (a count and an array under [195BDC]'s block), no links, the
# work buffer [147954] cleared. Line: 'T n seed | steps | region | result
# | calls (the load's) | digests seed'.
TREE = globals().get('PART') == 'tree'
QPARENT, RARRAY, RWORK = 0x5F0000, 0x5F1000, 0x5F8000


def tree_case(rr, rw, k, aim=None):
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
    steps.append(['S', '1903a4', b'save2\\\0'.hex()])
    # the world's location word as a saved location (mostly the case's)
    st('h', re.u32(0x195ac4) + 0x1b, 0 if aim == 'zero' else
       rr.choice([li] * 5 + [0xffff, 0xffff, rr.randrange(real or 1)]))
    st('w', 0x195a00, QPARENT)
    st('v', QPARENT, 0x100, 0)
    cnt = rr.choice([0, 1, 2, 3, 5])
    st('h', entercase.R_BLOCK + 0x29, cnt)
    st('w', entercase.R_BLOCK + 0x2b, RARRAY)
    st('f', RARRAY, rr.getrandbits(32), 0x1a * 8)
    st('w', 0x1a3a78, 0)
    st('w', 0x1a3a7c, 0)
    st('w', 0x147954, RWORK)
    st('v', RWORK, 0x8000, 0)
    region = rr.choice([rw.region] * 4 + [rr.randrange(62), 0xff])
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
    # the save (its calls aren't compared: the port's save_trees is tested
    # by gen_savetree/gen_loadtree)
    re.w32(0x3e0000 - 0x18, 0)
    try:
        run_slice(re, 0x7A71E, 0x7A87B, 0x3e0000, 0x3dff00)
    except (emu.Hang, emu.Fault, emu.GameExit):
        pass
    log.clear()
    # the region the load notes (and sets to FFh), the area records cleared
    re.w8(0x196268, region)
    re.write(RARRAY, bytes(0x1a * 4))
    re.write(DIR, b'save2\\\0')
    re.w32(emu.RAND_SEED, seed)
    try:
        run_slice(re, 0x7AB25, 0x7ACC1, FRAME, FRAME - 0x500)
        res = 'ok'
    except emu.Hang:
        res = 'hang'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    ds = '%s %08x' % (entercase.r_digests(rw), fnv(re.read(AREA, 0x34)))
    print('T %d %x | %s | %x | %s | %s | %s %x' % (
        k, seed, ' '.join(':'.join(s) for s in steps), region, res,
        ' ; '.join(log) or '-', ds, re.u32(emu.RAND_SEED)))
FRAME = 0x3D0000
DIR = FRAME - 0x440
SAVETREE = 'save2\\SAVETREE.DAT'


def climate_at(re, x, z):
    """The climate byte 20057 notes at (x, z), asked of the original."""
    re.call(0x20057, eax=x, edx=z)
    return re.u8(0x19627B)


def edge_position(rr, re):
    """A position whose map pixel's climate differs from the next pixel's in
    x (x + 8000h), in z (z + 8000h: the row above), or both - the settled
    position's own pixel then shows in the climate noted."""
    for _ in range(4000):
        col, row = rr.randrange(2, 998), rr.randrange(2, 499)
        x = (col - 2) << 15 | rr.getrandbits(15)
        z = (499 - row) << 15 | rr.getrandbits(15)
        c = climate_at(re, x, z)
        if c != climate_at(re, x + 0x8000, z) and c != climate_at(re, x, z + 0x8000):
            return x, z
    return x, z


def load_case(rr, rw, k, aim=None):
    re = rw.e
    seed = rr.getrandbits(32)
    edge = edge_position(rr, re) if aim == 'edge' else None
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
    region = rr.choice([rw.region] * 4 + [rr.randrange(62), 0xff])
    st('b', 0x196268, region)
    loc = rr.choice([li] * 5 + [0xffff, 0xffff, rr.randrange(real or 1), rr.getrandbits(16)])
    out = rr.choice([0, 1, 1, 2, 3, 3, rr.randrange(256)])
    pos = [rr.getrandbits(rr.choice([16, 24, 32])) for _ in range(3)]
    if edge:
        pos[0], pos[2] = edge
    version = rr.choice([0x126, 0x125, rr.getrandbits(32)])
    entercase.build(rw, steps)
    re.write(DIR, b'save2\\\0')
    hdr = version.to_bytes(4, 'little') + b''.join(v.to_bytes(4, 'little') for v in pos) + \
        loc.to_bytes(2, 'little') + bytes([out])
    rw.d.files[rw.d.key(SAVETREE)] = bytearray(hdr)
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
        run_slice(re, 0x7AB25, 0x7AC54, FRAME, FRAME - 0x500)
        res = 'ok'
    except emu.Hang:
        res = 'hang'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    ds = '%s %08x' % (entercase.r_digests(rw), fnv(re.read(AREA, 0x34)))
    print('L %d %x | %s | %x %x %x %x %x %x %x | %s | %s | %s %x' % (
        k, seed, ' '.join(':'.join(s) for s in steps), region, out, loc, pos[0], pos[1], pos[2], version, res,
        ' ; '.join(log) or '-', ds, re.u32(emu.RAND_SEED)))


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


# PART 'court' (gen_court.py): the court's way out of a building (crime.rs's
# to_court, 20D09..20D33 in 20C87): with [1789FA] = 2, 876AD(region, 1,
# the world's word +1Bh, 0) for real. Line: 'C n seed | steps | out loc
# region | result | calls | digests seed'.
COURT = globals().get('PART') == 'court'


def court_case(rr, rw, k):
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
    out = rr.choice([2, 2, 2, 2, 0, 1, 3])
    loc = rr.choice([li] * 5 + [0xffff, rr.randrange(real or 1), rr.getrandbits(16)])
    region = rr.choice([rw.region] * 5 + [rr.randrange(62), 0xff])
    st('b', 0x1789fa, out)
    st('h', re.u32(0x195ac4) + 0x1b, loc)
    st('b', 0x196268, region)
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
        run_slice(re, 0x20D09, 0x20D33, FRAME, FRAME - 0x500)
        res = 'ok'
    except emu.Hang:
        res = 'hang'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    ds = '%s %08x' % (entercase.r_digests(rw), fnv(re.read(AREA, 0x34)))
    print('C %d %x | %s | %x %x %x | %s | %s | %s %x' % (
        k, seed, ' '.join(':'.join(s) for s in steps), out, loc, region, res,
        ' ; '.join(log) or '-', ds, re.u32(emu.RAND_SEED)))


if COURT:
    rr = random.Random(seed0)
    rw = None
    k = 0
    for region in REGIONS:
        if rw is not None:
            rw.e.close()
        rw = session(region)
        for _ in range(count // len(REGIONS)):
            court_case(rr, rw, k)
            k += 1
    rw.e.close()
    sys.exit(0)

if TREE:
    rr = random.Random(seed0)
    rw = None
    k = 0
    for region in REGIONS:
        if rw is not None:
            rw.e.close()
        rw = session(region)
        for _ in range(count // len(REGIONS)):
            tree_case(rr, rw, k)
            k += 1
    # aim 1 (its own stream, after the cases above): location word 0 - a
    # real location, loaded through 876AD like any other (not the camera's
    # FFFFh path)
    ra = random.Random(seed0 * 1000 + 1)
    for region in REGIONS:
        rw.e.close()
        rw = session(region)
        for _ in range(10):
            tree_case(ra, rw, k, aim='zero')
            k += 1
    rw.e.close()
    sys.exit(0)

if LOAD:
    rr = random.Random(seed0)
    rw = None
    k = 0
    for region in REGIONS:
        if rw is not None:
            rw.e.close()
        rw = session(region)
        for _ in range(count // len(REGIONS)):
            load_case(rr, rw, k)
            k += 1
    # aim 1 (its own stream, after the cases above): the position on a
    # climate edge in x and in z, so the pixel settled is the one noted
    ra = random.Random(seed0 * 1000 + 2)
    for region in REGIONS:
        rw.e.close()
        rw = session(region)
        for _ in range(20):
            load_case(ra, rw, k, aim='edge')
            k += 1
    rw.e.close()
    sys.exit(0)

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
