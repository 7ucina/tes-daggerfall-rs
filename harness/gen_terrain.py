"""XnGine's outdoor ground pass 13E600 (src/terrain.rs, tests/terrain.rs):
the grid of 32 x 32 cells around the camera, the tiles' flats and the
cells' triangles and quads into the S-buffer, the kind-8 lights into the
light list.

The session is a booted one with XnGine's init run (harness/xninit.py):
the projections' patched immediates and the ground's drawer [12A019] are
the original's (the first line: `init` and their values, which the test,
booting without the init, writes). Each case restores it, fills the
regions the pass reads or writes from its seed (the three 64 KB maps at
MAPS, the vertex arrays, the surfaces, the grid's tables, the rings, the
lights, the flats queue, the light list, the top of memory), runs the
real span reset 12A4F0 and writes its set-up through W() - every such
dword goes into the line, so the test writes the same: the camera, the
view matrix (a rotation in 4.28), the height levels, the projection's
scales, the near and far planes, the texture scales, the flats' kind and
the texture file, the lights. 135D00 is stubbed: it answers a record by
its arguments, with the carry on the first call when the case says so
(the pass then stops before the cells' polygons and the lights).

Self-modifying code: the pass keeps its corner positions in the
immediates of the instructions it runs (13E984 patches 13E98A's
neighbours inside one block), as do the walker and 1585C0. Plain unicorn
follows guest writes to code; STEP=1 runs one instruction per emu_start
with the translations flushed after each (the check that it does).

Line: n seed | the heights' style and base | writes a=v ... | outcome (ok, ok:carry, fault, hang) |
calls: 135D00's count and the fnv of its log ('file index ffffffff' each,
' ; ' joined) | digests: the vertex arrays, surfaces, S-buffer (heads and
span pool), light list, grid tables, the lights, the pass's code (its
patched immediates), the clipper's rings and 1585C0's immediates, the
walker's immediates, the flats queue, the top of memory, the globals"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import xninit  # noqa: E402
from fill import fill, fnv  # noqa: E402
from unicorn import UcError  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EFLAGS, UC_X86_REG_EIP  # noqa: E402

VERTS = (0xCEAC0, 0x9000)
SURF = (0xDB320, 0x186C0)
SBUF = (0xF39E0, 0x232A0)
LIST = (0x116C80, 0x400)
GRID = (0x137900, 0xC00)        # the height levels along y (x, y, z, twice)
CORNERS = (0x138578, 0x6000)    # the corners' x and y before the scale
LIGHTS = (0x136540, 0x3A0)
CODE = (0x13E600, 0x1060)
RINGS = (0x158EA0, 0x400)
CLIPG = (0x158200, 0x14)
CLIPIMM = (0x158600, 0x30)
WALKER = (0x15B9C0, 0xE0)
FLATQ = (0x153C44, 0x1008)
EDGE = (0x12028C, 0x14)
TOP = (0x1FF0000, 0x10000)
GLOB = [0xC28DC, 0xC28E4, 0xCEA60, 0xCEA64, 0xCEA68, 0x15B980, 0x15B984] + \
    [0x136E48 + 4 * i for i in range(18)] + [0x138500 + 4 * i for i in range(14)]
MAPS = 0x1D00000                # heights, tiles, rotations (64 KB each)
RECS = 0x1D30000

INIT = [0x13EA75, 0x13EA7D, 0x13EA8D, 0x13EA95, 0x158608, 0x158610, 0x15861E, 0x158626, 0x12A019]
CAM_X, CAM_Y, CAM_Z, ORIGIN_Z = 0xC23C4, 0xC23C8, 0xC23CC, 0xC23D4
HEIGHTS, TILES, ROTATIONS, LEVELS = 0xC28BC, 0xC28C0, 0xC28C4, 0xC29B8
FLAT_KIND, FILE = 0xC287D, 0xC287F
MATRIX = 0x136E00
NEAR, FAR = 0xCEA20, 0xCEA24
COUNT = 0x13690D
# the divisions the pass reaches (added when functions.tsv's sweep lacks
# them): its own, 13758A/13749E, the clipper and 1585C0, the walker
RANGES = [(0x13E600, 0x13F4CB), (0x1585C0, 0x158BA0), (0x15B9A0, 0x15BC80), (0x13749E, 0x137657)]


def divisions(e):
    import capstone
    from unicorn import UC_HOOK_CODE
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    md.detail = True
    for lo, hi in RANGES:
        for ins in md.disasm(e.read(lo, hi - lo), lo):
            if ins.mnemonic in ('div', 'idiv') and ins.address not in emu._SITES:
                emu._SITES[ins.address] = emu.Division(ins)
                e.uc.hook_add(UC_HOOK_CODE, e._division, begin=ins.address, end=ins.address)


def run(e, addr, budget):
    """emu.call, or with STEP=1 one emu_start per instruction (the check
    that unicorn's translations follow the pass's self-modified code)."""
    if not os.environ.get('STEP'):
        e.call(addr, budget=budget)
        return
    esp = emu.STACK_TOP - 4
    e.w32(esp, emu.RET_MAGIC)
    for r in ('eax', 'edx', 'ebx', 'ecx', 'esi', 'edi', 'ebp'):
        e.set_reg(r, 0)
    e.set_reg('esp', esp)
    e.uc.reg_write(UC_X86_REG_EFLAGS, 0x202)
    e.fault = None
    e.exited = None
    e.begin_bound()
    pc = addr
    for _ in range(budget):
        try:
            e.uc.emu_start(pc, emu.RET_MAGIC, count=1)
        except UcError as x:
            raise emu.Fault(e.fault or str(x))
        if e.bounded is not None:
            raise emu.Bound(e.bounded)
        e.uc.ctl_flush_tb()
        pc = e.uc.reg_read(UC_X86_REG_EIP)
        if pc == emu.RET_MAGIC:
            return
    raise emu.Hang('stopped at %x' % pc)


class Case:
    def __init__(self, e):
        self.e = e
        self.writes = []

    def w(self, a, v):
        v &= 0xffffffff
        self.e.w32(a, v)
        self.writes.append((a, v))


def s32(v):
    v &= 0xffffffff
    return v - (1 << 32) if v & 0x80000000 else v


def rotation(r):
    """A view rotation: yaw any way, pitch within 70 degrees, roll mostly
    small (rows: the view's x, y, z in world terms)."""
    yaw = r.uniform(-math.pi, math.pi)
    pitch = r.choice([r.uniform(-1.2, 1.2), r.uniform(-0.4, 0.2), r.uniform(-0.4, 0.2), 0.0])
    roll = r.choice([0.0, 0.0, r.uniform(-0.2, 0.2), r.uniform(-math.pi, math.pi)])
    cy, sy, cp, sp, cr, sr = (math.cos(yaw), math.sin(yaw), math.cos(pitch), math.sin(pitch),
                              math.cos(roll), math.sin(roll))
    ry = [[cy, 0, -sy], [0, 1, 0], [sy, 0, cy]]
    rp = [[1, 0, 0], [0, cp, -sp], [0, sp, cp]]
    rr = [[cr, -sr, 0], [sr, cr, 0], [0, 0, 1]]

    def mul(a, b):
        return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]
    return mul(rr, mul(rp, ry))


def maps(seed, r):
    """The three maps: heights smooth with steps (bit 7 now and then: the
    two-triangle cells), tiles and rotations random."""
    h = bytearray(fill(seed ^ 0x48484848, 0x10000))
    style = r.choice(['flat', 'hills', 'hills', 'noise', 'steep'])
    base = r.randrange(0x60)
    for z in range(256):
        for x in range(256):
            if style == 'flat':
                v = base
            elif style == 'hills':
                v = base + int(20 * math.sin(x / 7.0) + 20 * math.cos(z / 5.0)) + 40
            elif style == 'steep':
                v = (base + 37 * ((x ^ z) & 3)) & 0x7F
            else:
                v = h[z * 256 + x] & 0x7F
            v = max(0, min(0x7F, v))
            if h[z * 256 + x] < 0x30:
                v |= 0x80                       # (the fill's byte decides)
            h[z * 256 + x] = v
    return (style, base), bytes(h), bytes(fill(seed ^ 0x54545454, 0x10000)), bytes(fill(seed ^ 0x52525252, 0x10000))


def prepare(e, seed, r, c, init):
    e.write(VERTS[0], bytes(fill(seed ^ 0x11, VERTS[1])))
    e.write(SURF[0], bytes(fill(seed ^ 0x77, SURF[1])))
    e.write(SBUF[0], bytes(fill(seed, SBUF[1])))
    e.write(LIST[0], bytes(fill(seed ^ 0x44, LIST[1])))
    e.write(GRID[0], bytes(fill(seed ^ 0x22, GRID[1])))
    e.write(CORNERS[0], bytes(fill(seed ^ 0x33, CORNERS[1])))
    e.write(LIGHTS[0], bytes(fill(seed ^ 0x35353535, LIGHTS[1])))
    e.write(RINGS[0], bytes(fill(seed ^ 0x98, RINGS[1])))
    e.write(CLIPG[0], bytes(fill(seed ^ 0x55, CLIPG[1])))
    e.write(FLATQ[0], bytes(fill(seed ^ 0x66, FLATQ[1])))
    e.write(EDGE[0], bytes(fill(seed ^ 0x12, EDGE[1])))
    e.write(TOP[0], bytes(fill(seed ^ 0x3C3C3C3C, TOP[1])))
    c.style, hm, tm, rm = maps(seed, r)
    e.write(MAPS, hm)
    e.write(MAPS + 0x10000, tm)
    e.write(MAPS + 0x20000, rm)
    e.w32(0x142934, 200)
    e.w32(0x142948, 0x140)
    e.w32(0x142930, 0x140)
    e.call(0x12a4f0, budget=1_000_000)
    for a, v in zip(INIT, init):
        c.w(a, v)


def levels(e, seed, step, jitter):
    """The 128 height levels: i x step plus the fill's byte (masked by
    jitter) less 8 when there is jitter."""
    j = fill(seed ^ 0x4C4C4C4C, 128)
    for i in range(128):
        e.w32(LEVELS + 4 * i, (i * step + ((j[i] & jitter) - 8 if jitter else 0)) & 0xffffffff)


def lattice(e, r, c):
    """The outcode's ties: an identity view at scale 4000h (so view x = x),
    the camera on the cell grid, flat levels, the far plane on a multiple
    of 10000h: corners land on x = +-z, y = z, z = far, and (the camera's
    z low byte 2Ch) z = -12C00h exactly."""
    for i in range(3):
        for j in range(3):
            c.w(MATRIX + 4 * (3 * i + j), (1 << 28) if i == j else 0)
    c.w(CAM_X, r.getrandbits(16) << 8)
    c.w(CAM_Z, r.getrandbits(16) << 8 | r.choice([0x2C, 0x2C, 0x2D, 0x2B, 0, 0, 0]))
    c.w(CAM_Y, 0x100 * r.choice([r.randrange(-0x40, 0x40), -r.randrange(1, 0x11)]) - r.choice([0, 0, 1]))
    c.writes.append((0, 0))
    levels(e, c.seed, 0, 0)
    c.w(0xCEA78, 0x4000)
    c.w(0xCEA80, 0x4000)
    c.w(FAR, 0x10000 * r.randrange(1, 0x11) + r.choice([0, 0, 1, -1]))
    c.w(NEAR, r.choice([0xA00, 0x10000 * r.randrange(1, 4)]))


def setup(e, r, c, aim):
    """The case's set-up through c.w."""
    c.w(CAM_X, r.getrandbits(24))
    c.w(CAM_Z, r.getrandbits(24))
    c.w(ORIGIN_Z, r.getrandbits(24))
    c.w(CAM_Y, r.choice([r.randrange(-0x400, 0x40), r.randrange(-0x100, 0), -0x80, r.randrange(-0x3000, 0x100),
                         r.getrandbits(32) if aim else -0x40]))
    step = r.choice([0, 1, 1, 2, 2, 4, 8, r.randrange(64)])
    jitter = r.choice([0, 0, 0, 0xF])
    c.writes.append((0, step | jitter << 16))    # the levels, for the test
    levels(e, c.seed, step, jitter)
    R = rotation(r)
    scale = 1 << 28
    for i in range(3):
        for j in range(3):
            c.w(MATRIX + 4 * (3 * i + j), int(R[i][j] * scale) if r.random() > 0.01 else r.getrandbits(32))
    c.w(HEIGHTS, MAPS)
    c.w(TILES, MAPS + 0x10000)
    c.w(ROTATIONS, MAPS + 0x20000)
    c.w(0xCEA78, r.choice([0x5000, 0x5000, 0x5000, r.randrange(0x1000, 0x10000)]))
    c.w(0xCEA80, r.choice([0x959C, 0x959C, 0x959C, r.randrange(0x1000, 0x10000)]))
    c.w(NEAR, r.choice([0xA00, 0xA00, 0xA00, r.randrange(1, 0x8000)]))
    c.w(FAR, r.choice([0x60000, 0x60000, r.randrange(0x8000, 0x200000)]))
    c.w(0xCEA38, r.choice([0xC8, 0xC8, r.randrange(0x40, 0x400), 0]))
    c.w(0xCEA40, r.choice([0xB4, 0xB4, r.randrange(0x40, 0x400), 0]))
    c.w(0xCEA3C, r.choice([0x51EB851E, 0x51EB851E, r.getrandbits(32)]))
    c.w(0x138500, r.choice([0xF800000, 0xF800000, 0xF800000, r.getrandbits(28)]))
    kind = r.choice([0, 1, 2, 3, r.randrange(0x200)])
    c.w(FLAT_KIND, kind | r.randrange(0x200) << 16)      # and the file (C287F)
    if r.random() < 0.15:
        c.w(0x154C48, r.choice([0x1F0, 0x1FF, 0x200, 0x7FFFFFF0]))
    if aim and r.random() < 0.4:
        lattice(e, r, c)
    elif aim and r.random() < 0.25:
        # 13F3C1's rounding of the z steps (+400h, sar 11): with the scale
        # 1000000h the step is m >> 4 = v << 8: 400h in its low 11 bits
        # when v is 4 mod 8 (or one off)
        c.w(0x138500, 0x1000000)
        for at in (6, 8):
            v = 4 + 8 * r.randrange(0x200, 0x2000) + r.choice([0, 0, 1, -1])
            c.w(MATRIX + 4 * at, v << 12)
    # the lights: count, kinds (8 the ones 13E63C keeps)
    n = r.choice([0, 0, 1, 3, 8, 32, 40, r.randrange(33)])
    if aim and r.random() < 0.1:
        n = 0x100000000 - r.randrange(1, 4)      # negative: the walk runs on to the top
    c.w(COUNT, n)
    for i in range(32):
        rec = LIGHTS[0] + 0x1D * i
        k = r.choice([8, 8, 0, 4, r.getrandbits(32)])
        c.w(rec + 0x18, k)
    if aim and r.random() < 0.3:
        what = r.choice(['heights', 'tiles', 'rotations', 'surface', 'list', 'flatq', 'matrix'])
        top = 0x2000000
        if what == 'heights':
            c.w(HEIGHTS, top - r.randrange(1, 0x10000))
        elif what == 'tiles':
            c.w(TILES, top - r.randrange(1, 0x10000))
        elif what == 'rotations':
            c.w(ROTATIONS, top - r.randrange(1, 0x10000))
        elif what == 'surface':
            c.w(0xCEA64, top - r.randrange(0x64, 0x4000))
        elif what == 'list':
            c.w(0xCEA68, top - r.randrange(1, 0x100))
        elif what == 'flatq':
            c.w(0x154C44, top - r.randrange(1, 0x400))
        else:
            # the levels' table sits in the matrix's way: a matrix past the
            # top isn't reachable (ECX is fixed); a wild level instead
            c.w(LEVELS + 4 * r.randrange(128), r.getrandbits(32))



def main():
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 300
    r = random.Random(seed0)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    xninit.init(e)
    divisions(e)
    init = [e.u32(a) for a in INIT]
    snap = dos.Snapshot(e, d)
    print('init %s' % ' '.join('%x' % v for v in init))
    aimed = count // 5
    for n in range(count + aimed):
        if n == count:
            r = random.Random(seed0 * 1000 + 1)
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        one(e, r, n, seed, init, n >= count)


def one(e, r, n, seed, init, aim):
    c = Case(e)
    c.seed = seed
    prepare(e, seed, r, c, init)
    setup(e, r, c, aim)
    fail = r.random() < 0.05
    calls = []

    def pic(m):
        calls.append('%x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
        fl = m.uc.reg_read(UC_X86_REG_EFLAGS) & ~1
        carry = (fail and len(calls) == 1) or (len(calls) > 1 and m.reg('edx') & 7 == 7)
        m.set_reg('eax', RECS + 0x20 * ((m.reg('edx') + m.reg('eax')) & 3))
        m.uc.reg_write(UC_X86_REG_EFLAGS, fl | (1 if carry else 0))
    e.stub(0x135d00, pic)
    c.writes.append((1, 1 if fail else 0))
    e.uc.ctl_flush_tb()
    try:
        run(e, 0x13e600, 30_000_000)
        out = 'ok:carry' if fail else 'ok'
    except emu.Fault:
        out = 'fault'
    except (emu.Hang, emu.Bound):
        out = 'hang'
    log = ' ; '.join(calls)
    glob = b''.join(e.read(a, 4) for a in GLOB)
    digs = ' '.join('%08x' % fnv(e.read(*a)) for a in (
        VERTS, SURF, SBUF, LIST, GRID, CORNERS, LIGHTS, CODE, RINGS, CLIPG, CLIPIMM, WALKER, FLATQ, EDGE, TOP))
    print('%d %x%s | %s %x | %s | %s | %d %08x | %s %08x' % (
        n, seed, ' a' if aim else '', c.style[0], c.style[1], ' '.join('%x=%x' % (a, v) for a, v in c.writes), out,
        len(calls), fnv(log.encode()), digs, fnv(glob)), flush=True)


if __name__ == '__main__':
    main()
