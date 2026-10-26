"""XnGine's polygon pass (src/poly.rs, tests/poly.rs): the queue sort
15810E and the queue walk 12A7D0, the model polygon loop 1403AF with its
vertex step 1404FA, and 158420's projecting branch with the clipper
158678.

The session is a booted one with XnGine's init run (harness/xninit.py):
the drawer table 12A009 and the projections' patched immediates are the
original's. Each case restores it, then writes what it sets up through
W() - every such dword goes into the line (`a=v` pairs), so the test,
which boots without the init, writes the same - fills the digested
regions from the seed and runs the real span reset 12A4F0 (heads, width
in the line), as gen_spans does.

Kinds of line (field 0: case seed kind):
- s: the sort 15810E on N entries at 13F784 (EAX the array, EDX 0, EBX
  the last entry's offset); keys sorted, reversed, tied or random.
- q: the walk 12A7D0 with 140284 stubbed (logged 'o ESI EDI', the carry
  scripted: it stops the walk).
- m: a model through 1403AF: vertices, normals and polygons in the
  scratch, the per-object immediates (translation, matrix, eye
  direction, gradient factors, object) written as 140284 would, 135D00
  stubbed ('p EAX EDX EBX', answering a record whose +10h picks the
  drawer, or the carry).
- c: one polygon straight into 158420 with its view-space vertices and
  outcodes planted (EBX: BL the AND, BH the OR) - the clipper's edges.

Line: n seed kind [a] | heads width | writes | outcome (ok:carry, ok,
fault, hang) | calls | digests: heads, surfaces, the vertex arrays
CEAC0..D7AC0, the rings, the clipper's globals, the globals, the patched
code 140400..140540, the walker's code, scratch, top of memory, queue."""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
import gen_flatpoly  # noqa: E402
import xninit  # noqa: E402
from fill import fill, fnv  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EFLAGS  # noqa: E402

HEADS = (0xF39E0, 0x10000)
SURF = (0xDB320, 0x2000)
VERTS = (0xCEAC0, 0x9000)
RINGS = (0x158EA0, 0x400)
CLIPG = (0x158200, 0x14)
GLOB = [0x15B980, 0x15B984, 0xCEA60, 0xCEA64, 0xCEA4C]
PATCH = (0x140400, 0x140)
WALKER = (0x15B9C0, 0xE0)
SCRATCH = (0x3A0000, 0x10000)
TOP = (0x1FF0000, 0x10000)
QUEUE = (0x13F784, 0x400)
CLEAR = (0x140A28, 0x1808)
MODEL = 0x3A0000
MATRIX = 0x3A8000
RECS = 0x3A9000
THUNK = 0x3B0000

NEAR, FAR = 0xCEA20, 0xCEA24
IMMS = dict(vx=0x14051C, tx=0x14052D, ty=0x140533, tz=0x140539, mat=0x14053E,
            ex=0x14040B, ey=0x140412, ez=0x140419, gx=0x140446, gy=0x14044D,
            gz=0x140454, obj=0x140497)
PROJ_IMMS = [0x1405B4, 0x1405BC, 0x1405CC, 0x1405D4, 0x1584AD, 0x1584B5, 0x1584C3, 0x1584CB]


def s32(v):
    v &= 0xffffffff
    return v - (1 << 32) if v & 0x80000000 else v


def outcode(x, y, z, near, far):
    """The frustum outcode as 1404FA and the clippers compute it."""
    x, y, z, near, far = s32(x), s32(y), s32(z), s32(near), s32(far)
    c = 0x3f
    if not z < near:
        c ^= 0x10
    if not z > far:
        c ^= 0x20
    if not x > z:
        c ^= 2
    if not y > z:
        c ^= 4
    nz = s32(-z)
    if not x < nz:
        c ^= 1
    if not y < nz:
        c ^= 8
    return c


class Case:
    def __init__(self, e):
        self.e = e
        self.writes = []

    def w(self, a, v):
        v &= 0xffffffff
        self.e.w32(a, v)
        self.writes.append((a, v))


PART = globals().get('PART', 'poly')


def main():
    if PART == 'obj':
        return obj_main()
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
    r = random.Random(seed0)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    xninit.init(e)
    proj = [e.u32(a) for a in PROJ_IMMS]
    drawers = [e.u32(0x12A009 + 4 * i) for i in range(16)]
    snap = dos.Snapshot(e, d)
    print('init %s | %s' % (' '.join('%x' % v for v in proj), ' '.join('%x' % v for v in drawers)))
    for n in range(count + 400 + 200):
        aim = 0 if n < count else 1 if n < count + 400 else 2
        if n == count:
            r = random.Random(seed0 * 1000 + 1)
        if n == count + 400:
            r = random.Random(seed0 * 1000 + 2)
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        kind = r.choice('sqmmmmcc' if not aim else 'sqmmmmmccccc' if aim == 1 else 'qmmmmccc')
        one(e, r, n, seed, kind, proj, aim)


def prepare(e, c, seed, heads, width, proj, r, aim):
    e.write(HEADS[0], bytes(fill(seed, HEADS[1])))
    e.write(SURF[0], bytes(fill(seed ^ 0x77, SURF[1])))
    e.write(VERTS[0], bytes(fill(seed ^ 0x11, VERTS[1])))
    e.write(RINGS[0], bytes(fill(seed ^ 0x98, RINGS[1])))
    e.write(CLIPG[0], bytes(fill(seed ^ 0x55, CLIPG[1])))
    e.write(TOP[0], bytes(fill(seed ^ 0x3C3C3C3C, TOP[1])))
    e.write(SCRATCH[0], bytes(fill(seed ^ 0x5A5A5A5A, SCRATCH[1])))
    e.write(QUEUE[0], bytes(fill(seed ^ 0x66, QUEUE[1])))
    e.w32(0x142934, heads)
    e.w32(0x142948, width)
    e.w32(0x142930, 0x140)
    e.call(0x12a4f0, budget=1_000_000)
    for a, v in zip(PROJ_IMMS, proj):
        c.w(a, v)
    c.w(NEAR, r.choice([0xa00, 0xa00, 0xa00, r.randrange(1, 0x2000)]))
    c.w(FAR, r.choice([0x60000, 0x60000, r.randrange(0x2000, 0x100000)]))


TRACE_N = [None]


def trace(e):
    """POLY_TRACE=n: log the clipper's passes and loop heads (stderr)."""
    from unicorn import UC_HOOK_CODE
    left = [int(os.environ.get("POLY_TRACE_N", "400"))]

    def hook(uc, addr, size, _):
        if left[0] <= 0:
            return
        left[0] -= 1
        g = lambda r: e.reg(r)
        print('T %x esi=%x edi=%x ebx=%x ebp=%x src=%x dst=%x end=%x fl=%04x' % (
            addr, g('esi'), g('edi'), g('ebx'), g('ebp'), e.u32(0x158200), e.u32(0x158204),
            e.u32(0x158208), e.u32(0x158210) & 0xffff), file=sys.stderr)
    for a in (0x1587d4, 0x158800, 0x15880d, 0x158842, 0x15882b, 0x15849a, 0x158678):
        e.uc.hook_add(UC_HOOK_CODE, hook, begin=a, end=a)
    e.uc.ctl_flush_tb()


def one(e, r, n, seed, kind, proj, aim):
    TRACE_N[0] = n
    c = Case(e)
    # the projection always maps onto 320x200: a narrower view sends spans
    # past the row's width, round the sentinel for ever (hang lines)
    odd = r.random() < (0.3 if kind in 'sq' else 0.04)
    heads = r.randrange(1, 201) if odd else 200
    width = r.randrange(8, 0x141) if odd else 0x140
    prepare(e, c, seed, heads, width, proj, r, aim)
    log = []
    try:
        if kind == 's':
            out = sort_case(e, c, r)
        elif kind == 'q':
            out = queue_case(e, c, r, log, aim)
        elif kind == 'm':
            out = model_case(e, c, r, log, aim)
        else:
            out = clip_case(e, c, r, aim)
    except emu.Fault:
        out = 'fault'
    except emu.Hang:
        out = 'hang'
    except emu.Bound:
        out = 'bound'
    digs = ' '.join('%08x' % fnv(e.read(*a)) for a in (HEADS, SURF, VERTS, RINGS, CLIPG)) + ' %08x ' % fnv(
        b''.join(e.read(a, 4) for a in GLOB)) + ' '.join('%08x' % fnv(e.read(*a)) for a in (
            PATCH, WALKER, SCRATCH, TOP, QUEUE, CLEAR))
    print('%d %x %s%s | %x %x | %s | %s | %s | %s' % (
        n, seed, kind, ' a' if aim == 1 else ' b' if aim else '', heads, width,
        ' '.join('%x=%x' % (a, v) for a, v in c.writes) or '-', out, ' ; '.join(log) or '-', digs))


def carry(e):
    return e.uc.reg_read(UC_X86_REG_EFLAGS) & 1


def sort_case(e, c, r):
    k = r.choice([1, 2, 3, r.randrange(1, 9), r.randrange(1, 40), r.randrange(40, 128)])
    pat = r.choice(['rand', 'rand', 'ties', 'sorted', 'reversed', 'equal'])
    keys = [r.choice([r.getrandbits(32), r.randrange(-50, 50) & 0xffffffff]) for _ in range(k)]
    if r.random() < 0.3:
        # the signed compares' ends: 7FFFFFFFh, 80000000h, -1, 0
        keys = [r.choice([0x7fffffff, 0x80000000, 0xffffffff, 0, 1, keys[i]]) for i in range(k)]
        k = min(k, 128)
    if pat == 'ties':
        keys = [r.choice(keys[:3]) for _ in range(k)]
    elif pat == 'sorted':
        keys.sort(key=s32)
    elif pat == 'reversed':
        keys.sort(key=s32, reverse=True)
    elif pat == 'equal':
        keys = [keys[0]] * k
    for i, key in enumerate(keys):
        c.w(QUEUE[0] + 8 * i, key)
        c.w(QUEUE[0] + 8 * i + 4, r.getrandbits(32))
    c.writes.append((0, 8 * (k - 1)))      # the last entry's offset, for the test
    e.call(0x15810e, eax=QUEUE[0], edx=0, ebx=8 * (k - 1), budget=5_000_000)
    return 'ok'


def queue_case(e, c, r, log, aim=False):
    k = r.choice([0, 1, 2, r.randrange(1, 12), r.randrange(1, 40)])
    c.w(0x13F76C, r.choice([1, 1, 1, 0, 0xffffffff]) if aim != 2 else r.choice([2, 0x100, 1, 0]))
    c.w(0x13F780, QUEUE[0] + 8 * k)
    for i in range(k):
        c.w(QUEUE[0] + 8 * i, r.choice([r.getrandbits(32), r.randrange(-9, 9) & 0xffffffff]))
        c.w(QUEUE[0] + 8 * i + 4, r.getrandbits(32))
    # the carry on the stop-th call (an empty queue walks 2^29 entries:
    # always stopped within 50)
    stop = r.choice([None, None, r.randrange(1, 6)]) if k else r.randrange(1, 50)
    calls = [0]

    def obj(m):
        calls[0] += 1
        log.append('o %x %x' % (m.reg('esi'), m.reg('edi')))
        fl = m.uc.reg_read(UC_X86_REG_EFLAGS) & ~1
        m.uc.reg_write(UC_X86_REG_EFLAGS, fl | (1 if calls[0] == stop else 0))
    e.stub(0x140284, obj)
    c.writes.append((0, stop or 0))       # the stop, for the test
    e.call(0x12a7d0, budget=5_000_000)
    return 'ok'


def rotation(r):
    a, b, g = (r.uniform(-math.pi, math.pi) for _ in range(3))
    ca, sa, cb, sb, cg, sg = math.cos(a), math.sin(a), math.cos(b), math.sin(b), math.cos(g), math.sin(g)
    return [[cb * cg, -cb * sg, sb],
            [sa * sb * cg + ca * sg, -sa * sb * sg + ca * cg, -sa * cb],
            [-ca * sb * cg + sa * sg, ca * sb * sg + sa * cg, ca * cb]]


def model_case(e, c, r, log, aim):
    """A model of a few polygons placed in view space, as 140284 leaves
    the immediates; then 1403AF."""
    R = rotation(r) if r.random() < 0.8 else [[1, 0, 0], [0, 1, 0], [0, 0, 1]]
    scale = r.choice([1 << 28, 1 << 28, 1 << 27, 1 << 29])
    for i in range(3):
        for j in range(3):
            c.w(MATRIX + 4 * (3 * i + j), int(R[i][j] * scale) if r.random() > 0.02 else r.getrandbits(32))
    f = scale / float(1 << 28)
    near, far = s32(e.u32(NEAR)), s32(e.u32(FAR))
    # vertices: view-space points mostly in front of the camera, some
    # straddling the frustum's planes, some behind
    nv = r.choice([3, 4, 6, 8, r.randrange(3, 24)])
    view = []
    for _ in range(nv):
        z = r.choice([r.randrange(near + 1, near + 0x4000), r.randrange(near, min(far, near + 0x40000)),
                      r.randrange(-0x2000, near + 0x100), r.randrange(far - 0x1000, far + 0x4000), near, far])
        lim = max(abs(z), 1)
        x = r.choice([r.randrange(-lim, lim + 1), r.randrange(-2 * lim - 9, 2 * lim + 9), z, -z])
        y = r.choice([r.randrange(-lim, lim + 1), r.randrange(-2 * lim - 9, 2 * lim + 9), z, -z])
        view.append((x, y, z))
    tx, ty, tz = (r.choice([0, 0, r.randrange(-0x4000, 0x4000)]) for _ in range(3))
    c.w(IMMS['tx'], tx)
    c.w(IMMS['ty'], ty)
    c.w(IMMS['tz'], tz)
    c.w(IMMS['mat'], MATRIX)
    # model space: R^T (view / (4 f)) - T (view = R (model + T) x 4f / 4)
    model = []
    for (x, y, z) in view:
        v = [x / f, y / f, z / f]
        mv = [sum(R[k][i] * v[k] for k in range(3)) for i in range(3)]
        model.append((int(round(mv[0])) - tx, int(round(mv[1])) - ty, int(round(mv[2])) - tz))
    np_ = r.choice([1, 2, 3, r.randrange(1, 8)])
    polys = []
    for _ in range(np_):
        k = r.choice([3, 3, 4, r.randrange(3, min(nv, 12) + 1)])
        vs = r.sample(range(nv), min(k, nv))
        if aim and r.random() < 0.1:
            vs = vs[:1] * len(vs)         # degenerate: one vertex over again
        polys.append(vs)
    voff, noff = 0x40, 0x40 + 12 * nv
    poff = noff + 12 * np_
    nvert = r.choice([nv, nv, nv, r.randrange(0, 0x40)])
    if aim and r.random() < 0.15:
        # the flag clear's ends: 3FFh, 400h (the ret at 142228), more
        nvert = r.choice([0x3ff, 0x400, 0x401, 0x555, 0])
    c.w(MODEL + 4, nvert)
    c.w(MODEL + 8, np_)
    c.w(MODEL + 0x30, voff)
    c.w(MODEL + 0x34, noff)
    c.w(MODEL + 0x3C, poff)
    for i, (x, y, z) in enumerate(model):
        c.w(MODEL + voff + 12 * i, x)
        c.w(MODEL + voff + 12 * i + 4, y)
        c.w(MODEL + voff + 12 * i + 8, z)
    ex, ey, ez = (r.choice([r.randrange(-0x400, 0x400), r.randrange(-0x40, 0x40)]) for _ in range(3))
    c.w(IMMS['ex'], ex)
    c.w(IMMS['ey'], ey)
    c.w(IMMS['ez'], ez)
    for key in ('gx', 'gy', 'gz'):
        c.w(IMMS[key], r.choice([r.randrange(-0x10000, 0x10000), r.randrange(-0x100, 0x100), 0]))
    c.w(IMMS['obj'], r.getrandbits(32))
    high = aim == 2 and r.random() < 0.4
    stale = aim == 2 and not high and r.random() < 0.6
    if high:
        # vertex offsets with a high half (FFFF0000h + 12 i): the model's
        # vertices copied to match; the texture id's EAX keeps that half
        for i, (x, y, z) in enumerate(model):
            b = (MODEL + voff + 12 * i - 0x10000) & 0xffffffff
            c.w(b, x)
            c.w(b + 4, y)
            c.w(b + 8, z)
            # its flag word too (C4AC0 on: outside the filled regions, where
            # the init session's memory and the test's boot state differ)
            c.w((0xD4AC0 + 12 * i - 0x10000) & 0xffffffff, 0)
    if stale:
        # vertices already done this model with a stale outcode of 80h
        # (and some low bits): the AND test's high bit
        c.w(MODEL + 4, 0)
        for vi in range(nv):
            a_ = 0xD4AC0 + 12 * vi
            c.w(a_, 1 | ((0x80 | r.choice([0, 0, 0, 0x10, 0x02])) << 16))
    at = MODEL + poff
    for i, vs in enumerate(polys):
        nx, ny, nz = (r.choice([r.randrange(-0x4000, 0x4000), r.randrange(-0x40, 0x40)]) for _ in range(3))
        c.w(MODEL + noff + 12 * i, nx)
        c.w(MODEL + noff + 12 * i + 4, ny)
        c.w(MODEL + noff + 12 * i + 8, nz)
        facing = s32(nx * ex + ny * ey + nz * ez)
        dd = r.choice([-facing - r.randrange(1, 0x10000), -facing - r.randrange(1, 0x100),
                       -facing + r.randrange(0, 0x100), r.getrandbits(32)])
        if aim and r.random() < 0.3:
            # the backface test's edge: facing exactly 0, -1, 1; and a sum
            # that overflows (the jge reads the exact sum's sign)
            dd = r.choice([-facing, -facing - 1, -facing + 1, 0x7fffffff - facing + r.randrange(1, 9)])
        tex = r.randrange(0x10000)
        c.w(at, len(vs) | (r.getrandbits(8) << 8) | (tex << 16))
        c.w(at + 4, r.getrandbits(32))
        for j, vi in enumerate(vs):
            c.w(at + 8 + 8 * j, (12 * vi + (0xFFFF0000 if high else 0)) & 0xffffffff)
            c.w(at + 12 + 8 * j, r.getrandbits(32))
        c.w(at + 0x14, dd)
        at += 8 + 8 * len(vs)
    # the picture records: +10h a drawer index (x4); one stub answer each
    for i in range(4):
        c.w(RECS + 0x20 * i + 0x10, 4 * r.randrange(16))
    fail = r.random() < (0.05 if not aim else 0.15)
    if aim and r.random() < 0.25:
        # faults: the vertex array, the matrix or a picture record's drawer
        # index against or past the top of memory
        what = r.choice(['verts', 'matrix', 'drawer', 'normals'])
        if high and what == 'verts':
            what = 'matrix'     # the high half's vertices would sit below TOP
        if what == 'verts':
            c.w(MODEL + 0x30, 0x2000000 - MODEL - r.randrange(1, 24))
        elif what == 'matrix':
            c.w(IMMS['mat'], 0x2000000 - r.randrange(1, 36))
        elif what == 'drawer':
            for i in range(4):
                c.w(RECS + 0x20 * i + 0x10, 0x2000000 - 0x12A009 - r.randrange(0, 4))
        else:
            c.w(MODEL + 0x34, 0x2000000 - MODEL - r.randrange(1, 12))
    if aim and r.random() < 0.2:
        # a gradient whose division overflows (idiv's #DE: 0)
        for key in ('gx', 'gy', 'gz'):
            c.w(IMMS[key], r.choice([0x7fffffff, 0x40000000, -0x40000000]))

    def pic(m):
        log.append('p %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
        fl = m.uc.reg_read(UC_X86_REG_EFLAGS) & ~1
        if fail and len(log) >= 2:
            m.uc.reg_write(UC_X86_REG_EFLAGS, fl | 1)
            return
        m.set_reg('eax', RECS + 0x20 * ((m.reg('edx') + m.reg('eax')) & 3))
        m.uc.reg_write(UC_X86_REG_EFLAGS, fl)
    e.stub(0x135d00, pic)
    c.writes.append((0, 1 if fail else 0))   # the picture stub's mode, for the test
    e.write(THUNK, b'\x8b\x35' + (THUNK + 0x10).to_bytes(4, 'little') + b'\xe9'
            + ((0x1403af - (THUNK + 11)) & 0xffffffff).to_bytes(4, 'little'))
    e.w32(THUNK + 0x10, MODEL)
    e.call(THUNK, budget=15_000_000)
    return 'ok:%d' % carry(e)


def clip_case(e, c, r, aim):
    """One polygon into 158420 with view-space vertices and outcodes
    planted; BH (the OR) not 0 sends it through the clipper."""
    near, far = s32(e.u32(NEAR)), s32(e.u32(FAR))
    k = r.choice([3, 3, 4, 5, r.randrange(3, 12), r.randrange(3, 40)])
    if aim and r.random() < 0.3:
        k = r.choice([14, 16, 20, 24, 28])
    offs = r.sample(range(0, 0x100), k)
    big = r.random() < 0.1
    codes = []
    for i, o in enumerate(offs):
        z = r.choice([r.randrange(near - 0x800, near + 0x2000), r.randrange(-0x4000, 0x4000), near, far,
                      r.randrange(far - 0x400, far + 0x400), r.randrange(near, far)])
        lim = max(abs(z), 1)
        x = r.choice([r.randrange(-2 * lim, 2 * lim + 1), z, -z, z + 1, -z - 1, r.randrange(-lim, lim + 1)])
        y = r.choice([r.randrange(-2 * lim, 2 * lim + 1), z, -z, z - 1, -z + 1, r.randrange(-lim, lim + 1)])
        if big:
            x, y, z = r.getrandbits(32), r.getrandbits(32), r.getrandbits(32)
        if aim:
            pick = r.random()
            if pick < 0.3:
                # exactly on a plane (or one off it)
                z = r.choice([near, far, near - 1, far + 1, r.randrange(near, far)])
                x = r.choice([z, -z, z + 1, -z - 1, x])
                y = r.choice([z, -z, z - 1, -z + 1, y])
            elif pick < 0.5:
                # round the frustum's corners: many crossings per polygon
                a_ = 6.283 * i / k
                z = r.choice([near + 0x40, (near + far) // 2, far - 0x40])
                x = int(z * 2.2 * math.cos(a_))
                y = int(z * 2.2 * math.sin(a_))
        a = 0xCEAC0 + 12 * o
        c.w(a, x)
        c.w(a + 4, y)
        c.w(a + 8, z)
        oc = outcode(x, y, z, near, far)
        if r.random() < 0.03:
            oc = r.getrandbits(8)            # a stale outcode
        codes.append(oc)
        c.w(0xD4AC0 + 12 * o, (e.u32(0xD4AC0 + 12 * o) & 0xff00ffff) | (oc << 16))
    if aim == 2 and r.random() < 0.5:
        # every vertex inside with a stale outcode 40h; BH says near (10h):
        # the pass keeps them all and the AND and OR are 40h
        for o in offs:
            c.w(0xD4AC0 + 12 * o, (e.u32(0xD4AC0 + 12 * o) & 0xff00ffff) | (0x40 << 16))
            z = r.randrange(near + 0x100, near + 0x4000)
            c.w(0xCEAC0 + 12 * o, r.randrange(-z // 2, z // 2))
            c.w(0xCEAC0 + 12 * o + 4, r.randrange(-z // 2, z // 2))
            c.w(0xCEAC0 + 12 * o + 8, z)
        codes = [0x40] * len(offs)
    andc, orc = 0xff, 0
    for oc in codes:
        andc &= oc
        orc |= oc
    if r.random() < 0.05:
        orc = r.getrandbits(8)
    if aim == 2:
        orc = r.choice([0x10, 0x10, 0x80, 0x90, orc])
    poly = 0x3A2000
    c.w(poly, k if r.random() > 0.03 else r.choice([0, 1, 2, 0x21]))
    for i, o in enumerate(offs):
        c.w(poly + 8 + 8 * i, 12 * o)
    s_ = e.u32(0xCEA64)
    grad = r.choice([0, r.randrange(-0x400, 0x400) & 0xffffffff])
    c.w(s_ + 0x5C, grad)
    c.w(0x15B980, grad)
    ebx = (orc << 8) | andc
    c.writes.append((0, ebx))
    e.write(THUNK + 0x20, b'\x8b\x35' + (THUNK + 0x30).to_bytes(4, 'little') + b'\xe9'
            + ((0x158420 - (THUNK + 0x2b)) & 0xffffffff).to_bytes(4, 'little'))
    e.w32(THUNK + 0x30, poly)
    # a ring that never meets its end runs the projection loop to the top
    # of memory (about 40M instructions): a fault, given the budget; the
    # span insert's endless lists spend it (a hang line)
    if os.environ.get('POLY_TRACE') == str(TRACE_N[0]):
        trace(e)
    e.call(THUNK + 0x20, ebx=ebx, budget=50_000_000)
    return 'ok:%d' % carry(e)

# --- PART 'obj' (harness/gen_objpass.py -> tests/vectors/objpass.txt): the
# object pass 140284 on a queued object - the S-buffer occlusion test
# 140910, the object's matrix 137000 x the view's by 137804, the frame
# 14037A with the planes 140790, the model's polygons (1403AF), the lights
# 140606 and the scaled matrix 1406D6. Line as poly's, kind 'o'; params in
# the writes with addresses below 10h: 1 the picture stub's mode, 2..7 the
# planted cover spans (depth, start, end, first row, rows, gradient).
OBJ = 0x3AE000
SLOT = 0x3AA000
LSLOT = 0x3AC000
COVER = 0x3A4000
COVER_SURF = 0x3A5000
OBJ_REGIONS = [(0x136540, 0x200), (0x136E00, 0x48), (0x13F740, 0x50), (0x137190, 0x20),
               (0x13FDC0, 0x20), (0x140300, 0x10), (0x140600, 0x140), (0xCEA20, 0x60), (0xC23C0, 0x10)]
SENTINEL = 0xF39E0


def plant_cover(e, depth, start, end, first, rows, grad, step=3, lead=None):
    """Spans covering rows first..first+rows-1 from start to end (one per
    row, then the sentinel), all of one surface with gradient `grad`; the
    depth rises by `step` a row (param 8 when not 3). `lead` (params 9:
    start | end << 16 and 10: its depth) puts one more span before each."""
    e.w32(COVER_SURF + 0x5C, grad)
    for y in range(first, first + rows):
        sp = COVER + 16 * y
        e.w32(0xF39F0 + 16 * y, sp)
        if lead is not None:
            ld = 0x3A6000 + 16 * y
            e.w32(0xF39F0 + 16 * y, ld)
            e.w32(ld, sp)
            e.w32(ld + 4, lead[0])
            e.w32(ld + 8, lead[1])
            e.w32(ld + 0xC, COVER_SURF)
        e.w32(sp, SENTINEL)
        e.write(sp + 4, (end & 0xffff).to_bytes(2, 'little') + (start & 0xffff).to_bytes(2, 'little'))
        e.w32(sp + 8, (depth + y * step) & 0xffffffff)
        e.w32(sp + 0xC, COVER_SURF)


def obj_main():
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 300
    r = random.Random(seed0 * 1000 + 7)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    xninit.init(e)
    proj = [e.u32(a) for a in PROJ_IMMS]
    drawers = [e.u32(0x12A009 + 4 * i) for i in range(16)]
    snap = dos.Snapshot(e, d)
    # what the init left in the digested regions (light records' defaults,
    # the view globals): the test, which boots without it, loads them
    print('init %s | %s | %s' % (' '.join('%x' % v for v in proj), ' '.join('%x' % v for v in drawers),
                                 ' '.join(e.read(a, k).hex() for a, k in OBJ_REGIONS)))
    for n in range(count + 240 + 160 + 200 + 120):
        if n == count + 240 + 160:
            # block 4, whole frames: its own stream
            r = random.Random(seed0 * 1000 + 10)
            # the port's stops: render.rs's call landing at address 0 (a
            # drawer of 0), flatpoly.rs's and flatdraw.rs's (gen_flatpoly)
            bound.count(e, 0, 0)
            gen_flatpoly.bounds(e)
        if n == count + 240 + 160 + 200:
            # block 5, frames with real flats: its own stream
            r = random.Random(seed0 * 1000 + 11)
        if n >= count + 240 + 160:
            snap.restore()
            e.uc.ctl_flush_tb()
            frame_one(e, r, n, r.getrandbits(32), proj, n >= count + 240 + 160 + 200)
            continue
        if n == count:
            # the aim blocks: their own streams, the earlier lines unchanged
            r = random.Random(seed0 * 1000 + 8)
        if n == count + 240:
            r = random.Random(seed0 * 1000 + 9)
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        obj_one(e, r, n, seed, proj, 0 if n < count else 1 if n < count + 240 else 2)


def obj_one(e, r, n, seed, proj, aim=False):
    c = Case(e)
    heads, width = 200, 0x140
    prepare(e, c, seed, heads, width, proj, r, 0)
    log = []
    try:
        out = obj_case(e, c, r, log, aim)
    except emu.Fault:
        out = 'fault'
    except emu.Hang:
        out = 'hang'
    except emu.Bound:
        out = 'bound'
    if os.environ.get('OBJ_DUMP') == str(n):
        # OBJ_DUMP=n: case n's object regions (stderr), to compare by hand
        for a, k in OBJ_REGIONS + [(0x3AA000, 0x30), (0x3AC000, 0x60), (0x3AE000, 0x40)]:
            print('D %x %s' % (a, e.read(a, k).hex()), file=sys.stderr)
    digs = ' '.join('%08x' % fnv(e.read(*a)) for a in (HEADS, SURF, VERTS, RINGS, CLIPG)) + ' %08x ' % fnv(
        b''.join(e.read(a, 4) for a in GLOB)) + ' '.join('%08x' % fnv(e.read(*a)) for a in (
            PATCH, WALKER, SCRATCH, TOP, QUEUE, CLEAR)) + ' ' + ' '.join(
                '%08x' % fnv(e.read(*a)) for a in OBJ_REGIONS)
    print('%d %x o | %x %x | %s | %s | %s | %s' % (
        n, seed, heads, width, ' '.join('%x=%x' % (a, v) for a, v in c.writes) or '-', out,
        ' ; '.join(log) or '-', digs))


FSCREEN = (0x3C0000, 0x10000)
SHADE = 0x3A7000               # every surface's shade table (+14h) in a frame
OBJ2 = 0x3AE100
# a stand-in for an unported drawer (no drawer of the port's claims it;
# 12A700, the first stand-in, is rendertex.rs's set-up drawer now)
STAND_IN = 0x12A6F8
FRAME_DRAWERS = [0x155820] * 4 + [0x155800, 0x12A860, STAND_IN]
# block 5's flats: the records, their frame headers, the drawers' own
# reciprocal table (gen_flatdraw's; tests/objpass.rs writes the same) and
# the immediates XnGine's init patches that the flats read
FLATS = 0x3AF000
HDRS = 0x3AF800
RECIP = 0x1C00000
RECIP_SITES = [0x15762E, 0x15780E, 0x157B2E, 0x157E2E]
FLAT_IMMS = [0x1583AF, 0x1583B7, 0x1583C5, 0x1583CD, 0x1550ED, 0x1550F7, 0x157622, 0x157802, 0x157B22, 0x157E22]


def frame_view(e, seed):
    """Block 4's screen (rows of 140h from FSCREEN), its colour-dword
    table 149980 and per-row table 1218C0, and the surface pool's shade
    tables (the polygon pass leaves +14h to the set-up drawers, stood in
    for by the solid ones here) - tests/objpass.rs lays out the same."""
    for i in range(200):
        e.w32(0x142950 + 4 * i, 0x140 * i)
    e.w32(0x143550, FSCREEN[0])
    e.write(FSCREEN[0], bytes(fill(seed ^ 0x2468ACE, FSCREEN[1])))
    t = fill(seed ^ 0x1234567, 0x400 + 0x1000)
    e.write(0x149980, bytes(t[:0x400]))
    e.write(0x1218C0 - 0x800, bytes(t[0x400:]))
    for i in range(SURF[1] // 0x64):
        e.w32(SURF[0] + 0x64 * i + 0x14, SHADE)
    t = bytearray(0x40000)
    for i in range(1, 0x10000):
        t[4 * i:4 * i + 4] = (0x1000000 // i).to_bytes(4, 'little')
    t[0:4] = (0x1054028).to_bytes(4, 'little')
    e.write(RECIP, bytes(t))


def flats(e, c, r):
    """Block 5's flats queue: one to four flats at FLATS in view (+0 the
    picture, +14h the kind - mostly facing or upright - +44h the scale,
    +50h.. the position), their records' +0Ah shade index and +0Ch frame
    header (HDRS: size, texels in the scratch), a sane view (heading, the
    view's scales), the init's immediates and the drawers' reciprocal
    table, the shade base [155636] (12A4F0's, overwritten), lights' limit
    and the fog in the scratch."""
    k = r.choice([1, 2, 3, 4])
    c.w(0x154C48, 1)
    c.w(0x154C44, 0x153C44 + 8 * k)
    for i in range(k):
        f = FLATS + 0x60 * i
        c.w(0x153C44 + 8 * i, r.getrandbits(32))
        c.w(0x153C48 + 8 * i, f)
        kind = r.choice([0, 1, 4, 5, 6, 7] * 4 + [2, 9, 16, r.randrange(17, 32)])
        c.w(f, r.getrandbits(32))
        c.w(f + 0x14, (r.getrandbits(32) & ~0x1F & ~(0x20 if r.random() < 0.7 else 0)) | kind)
        c.w(f + 0x44, (r.getrandbits(16) << 16) | r.choice([r.randrange(0x10, 0x100), r.randrange(0x100, 0x400)]))
        z = r.choice([r.randrange(0x1000, 0x10000), r.randrange(0xA00, 0x40000)])
        c.w(f + 0x50, r.randrange(-z, z + 1))
        c.w(f + 0x54, r.randrange(-z, z + 1))
        c.w(f + 0x58, z)
    for i in range(4):
        c.w(RECS + 0x20 * i + 8, (r.randrange(0x40) << 16) | r.getrandbits(16))
        c.w(RECS + 0x20 * i + 0xC, HDRS + 0x20 * i)
        c.w(HDRS + 0x20 * i + 4, (r.randrange(1, 0x80) << 16) | r.randrange(1, 0x80))
        # the texels at the scratch's start: a texel index reaches 0FFFFh
        c.w(HDRS + 0x20 * i + 0xE, SCRATCH[0] - (HDRS + 0x20 * i))
        c.w(HDRS + 0x20 * i + 0x18, r.choice([0, r.randrange(0x40)]) | (r.getrandbits(16) << 16))
    for i in range(0x40):
        # a blend table's index reaches 0FFFFh too
        c.w(0x136921 + 4 * i, 0 if r.random() < 0.8 else SCRATCH[0])
    c.w(0xC23B8, r.getrandbits(32))
    c.w(0xCEA78, 0x4000 + r.randrange(-0x800, 0x800))
    c.w(0xCEA80, 0x4000 + r.randrange(-0x800, 0x800))
    c.w(0xCEA99, r.randrange(0x10000000, 0x80000000))
    c.w(0xCEA9D, r.randrange(0x10000000, 0x80000000))
    c.w(0x154C60, (r.getrandbits(32) & ~0xFF) | r.choice([0x64, 0]))
    for a in FLAT_IMMS:
        c.w(a, e.u32(a))
    for a in RECIP_SITES:
        c.w(a, RECIP)
    c.w(0x155636, SCRATCH[0] + r.randrange(0x100))
    c.w(0x13691D, r.choice([0x7FFFFFFF, SCRATCH[0] + 0xFF00]))
    c.w(0x14CC10, r.choice([0x7FFFFFFF, 0x7FFFFFFF, r.randrange(0x400)]))
    c.w(0x14CC14, r.choice([0, 1, 2]))
    c.w(0x14CC0C, SCRATCH[0] + 0x8000 + r.randrange(0x100))


def frame_case(e, c, r, log, seed, real_flats=False):
    """Block 4: a frame - one to four queue entries (the case's object or
    a moved copy of it at OBJ2) and 12A870 run for real: 12A7D0's walk
    through 140284 and the polygon pass, the background fill and the span
    loop, then the flats' queue and 154E20 (block 4: the entries'
    flats random pointers; block 5: real flats, `flats`). The drawer table
    is solid colours, span ends and one unported drawer (STAND_IN, stubbed
    and logged the way tests/render.rs's hook logs it). A span whose
    surface names a drawer of 0 (a garbage row head's span) calls address
    0, from where the original never returns (it runs through low memory
    into the int3 loop at 10000h): stopped on arriving there (bound.count),
    as render.rs stops. Param 11 is 12A870's mode."""
    obj_case(e, c, r, log, aim=r.choice([0, 2, 2]), frame=True)
    for i in range(16):
        c.w(0x12A009 + 4 * i, r.choice(FRAME_DRAWERS))
    # most polygons turned to face the eye (the backface test's +14h)
    at = MODEL + e.u32(MODEL + 0x3C)
    for _ in range(e.u32(MODEL + 8)):
        if r.random() < 0.7:
            c.w(at + 0x14, -r.randrange(0x1000000, 0x20000000) & 0xffffffff)
        at += 8 + 8 * e.u8(at)
    for k in range(16):
        v = e.u32(OBJ + 4 * k)
        if 8 <= k < 11:
            v = (v + r.randrange(-0x100, 0x100)) & 0xffffffff
        c.w(OBJ2 + 4 * k, v)
    k = r.choice([1, 1, 2, 2, 3, 4])
    for i in range(k):
        c.w(QUEUE[0] + 8 * i, r.choice([r.getrandbits(32), r.randrange(-9, 9) & 0xffffffff]))
        c.w(QUEUE[0] + 8 * i + 4, r.choice([OBJ, OBJ2]))
    c.w(0x13F76C, r.choice([1, 1, 1, 1, 0]))
    c.w(0x13F780, QUEUE[0] + 8 * k)
    # the flats' queue (12A814 and 154E20 for real): sometimes on, its
    # globals written as the boot has none of the init's
    k = r.choice([0, 0, 1, 2, 3])
    c.w(0x154C48, 1 if k else 0)
    c.w(0x154C44, 0x153C44 + 8 * k)
    for i in range(k):
        c.w(0x153C44 + 8 * i, r.getrandbits(32))
        c.w(0x153C48 + 8 * i, r.getrandbits(32))
    for a in (0xC23B8, 0xCEA78, 0xCEA80, 0xCEA99, 0xCEA9D, 0x154C60):
        c.w(a, r.getrandbits(32))
    c.w(0x13690D, r.randrange(0, 4))
    c.w(COVER_SURF + 0x3C, r.choice(FRAME_DRAWERS))
    c.w(COVER_SURF + 0x14, SHADE)
    frame_view(e, seed)
    # rows top..2 x centre - top: mostly within the 200 row heads
    top = e.u32(0x142944)
    if e.u32(0xCEA34) < top or (2 * e.u32(0xCEA34) - top > 200 and r.random() < 0.9):
        c.w(0xCEA34, r.choice([0x4D, 0x64, top + r.randrange(0, 40)]))
    c.w(0x12B504, (e.u32(0x12B504) & ~0xff) | r.getrandbits(8))
    c.w(0x12B508, (e.u32(0x12B508) & ~0xff) | r.getrandbits(8))
    c.w(0x12A931, r.choice([0, 0, r.randrange(0x140), r.getrandbits(32)]))
    c.w(0x132F58, (e.u32(0x132F58) & ~0xff) | (1 if r.random() < 0.04 else 0))
    c.w(0xCEA58, 0x14D300)
    mode = r.choice([0, 0, 2])
    c.writes.append((11, mode))
    if real_flats:
        flats(e, c, r)

    def marker(m):
        log.append('6a319 %x' % m.reg('eax'))

    def drawer(m):
        log.append('%x %x %x %x %x %x' % ((STAND_IN,) + tuple(m.reg(x) for x in ('eax', 'esi', 'edi', 'ebp', 'ebx'))))
    e.stub(0x6a319, marker)
    e.stub(STAND_IN, drawer)
    eax = e.call(0x12a870, eax=mode, budget=50_000_000)
    return 'ok %x' % (eax & 0xffffffff)


def frame_one(e, r, n, seed, proj, real_flats=False):
    c = Case(e)
    prepare(e, c, seed, 200, 0x140, proj, r, 0)
    log = []
    try:
        out = frame_case(e, c, r, log, seed, real_flats)
    except emu.Fault:
        out = 'fault'
    except emu.Hang:
        out = 'hang'
    except emu.Bound:
        out = 'bound'
    digs = ' '.join('%08x' % fnv(e.read(*a)) for a in (HEADS, SURF, VERTS, RINGS, CLIPG)) + ' %08x ' % fnv(
        b''.join(e.read(a, 4) for a in GLOB)) + ' '.join('%08x' % fnv(e.read(*a)) for a in (
            PATCH, WALKER, SCRATCH, TOP, QUEUE, CLEAR)) + ' ' + ' '.join(
                '%08x' % fnv(e.read(*a)) for a in OBJ_REGIONS + [FSCREEN])
    print('%d %x %s | %x %x | %s | %s | %s | %s' % (
        n, seed, 'F' if real_flats else 'f', 200, 0x140, ' '.join('%x=%x' % (a, v) for a, v in c.writes) or '-', out,
        ' ; '.join(log) or '-', digs))


def obj_aim(e, c, r):
    """The aim block's edges: a dry run of 140981 (the object's square and
    1/z, its writes put back) places the clip rectangle, the view's size
    and the cover spans exactly on the square's edges and 1/z; or a frame
    count with its top bit set."""
    def plant(depth, start, end, first, rows, grad, step):
        c.writes.append((8, step))
        for a, v in zip(range(2, 8), (depth, start, end, first, rows, grad)):
            c.writes.append((a, v & 0xffffffff))
        plant_cover(e, depth & 0xffffffff, start, end, first, rows, grad & 0xffffffff, step)
    kind = r.choice(['clip', 'clip', 'size', 'span', 'span', 'span', 'frames'])
    sq = None
    if kind != 'frames':
        keep = e.read(0x13FDC5, 16)
        try:
            # mov esi, [model]; mov edi, [object]; jmp 140981
            t = THUNK + 0x60
            e.write(t, b'\x8b\x35' + (t + 0x20).to_bytes(4, 'little') + b'\x8b\x3d'
                    + (t + 0x24).to_bytes(4, 'little') + b'\xe9'
                    + ((0x140981 - (t + 17)) & 0xffffffff).to_bytes(4, 'little'))
            e.w32(t + 0x20, e.u32(OBJ))
            e.w32(t + 0x24, OBJ)
            e.call(t, budget=200_000)
            if not carry(e):
                sq = [s32(e.reg(x)) for x in ('eax', 'edx', 'ebx', 'ecx', 'edi')]
        except (emu.Fault, emu.Hang):
            pass
        e.write(0x13FDC5, keep)
    if sq is None:
        c.w(MODEL + 0x10, r.choice([0x80000000, 0xFFFFFFFF, 0x80000001, 0xFFFFFFFE]))
        c.w(OBJ + 0x38, r.choice([0, 1, 2, 0x7f, 0xff]))
        return
    l, t, rr, b, w = sq
    if kind == 'clip':
        d = r.choice([0, 1, 2])
        edge = r.choice(['r=l', 'l=r', 'b=t', 't=b', 'cl', 'cr', 'ct', 'cb'])
        a, v = {'r=l': (0x142948, l + min(d, 1)), 'l=r': (0x142940, rr - min(d, 1)),
                'b=t': (0x14294C, t + min(d, 1)), 't=b': (0x142944, b - min(d, 1)),
                'cl': (0x142940, l + d), 'cr': (0x142948, rr - d),
                'ct': (0x142944, t + d), 'cb': (0x14294C, b - d)}[edge]
        c.w(a, v)
    cl, ct, cr, cb = (s32(e.u32(0x142940 + 4 * k)) for k in range(4))
    L, T, R, B = max(l, cl), max(t, ct), min(rr, cr), min(b, cb)
    if kind == 'size':
        c.w(0x142934, (B - T + r.choice([0, 1])) & 0xffffffff)
        c.w(0x142930, (R - L + r.choice([0, 1])) & 0xffffffff)
    if T < 0 or B > 200 or B <= T or L >= R:
        return
    if kind == 'span':
        start = r.choice([L, L, L + 1, L - 1, max(L - 3, 0)])
        end = r.choice([R, R, R - 1, R + 1, L])
        depth = r.choice([w, w, w - 1, w + 1, w | 0x80000000, w + 0x10, 0x80000000])
        grad = r.choice([0, 0, r.randrange(1, 0x40), 0xffffffff])
        plant(depth, start & 0xffff, end & 0xffff, T, B - T, grad, r.choice([0, 0, 3]))
    else:
        plant(w + 0x100000, max(L - 1, 0), R + 1, T, B - T, 0, 0)


def dry_square(e):
    """140981 on the object (a thunk loads ESI and EDI), its writes put
    back: [left, top, right, bottom, 1/z] or None (behind the near plane,
    or a fault)."""
    keep = e.read(0x13FDC5, 16)
    sq = None
    try:
        t = THUNK + 0x60
        e.write(t, b'\x8b\x35' + (t + 0x20).to_bytes(4, 'little') + b'\x8b\x3d'
                + (t + 0x24).to_bytes(4, 'little') + b'\xe9'
                + ((0x140981 - (t + 17)) & 0xffffffff).to_bytes(4, 'little'))
        e.w32(t + 0x20, e.u32(OBJ))
        e.w32(t + 0x24, OBJ)
        e.call(t, budget=200_000)
        if not carry(e):
            sq = [s32(e.reg(x)) for x in ('eax', 'edx', 'ebx', 'ecx', 'edi')]
    except (emu.Fault, emu.Hang):
        pass
    e.write(0x13FDC5, keep)
    return sq


def obj_aim2(e, c, r):
    """The second aim block: each edge 140910 tests, met exactly - a clip
    side on the square's opposite side, the clamp's left and top equal to
    the square's (a span starting there whose depth is 1/z less one
    gradient step; the top row left open), the view's width equal to the
    square's, and a span ending exactly at the square's left before the
    one that covers it."""
    def plant(depth, start, end, first, rows, grad, step, lead=None):
        c.writes.append((8, step))
        if lead is not None:
            c.writes.append((9, lead[0]))
            c.writes.append((10, lead[1]))
        for a, v in zip(range(2, 8), (depth, start, end, first, rows, grad)):
            c.writes.append((a, v & 0xffffffff))
        plant_cover(e, depth & 0xffffffff, start, end, first, rows, grad & 0xffffffff, step, lead)
    # an object whose square lies inside the view: in front, near the
    # middle, a modest radius, the standard centre and scales
    for a, v in ((0xCEA30, 0xA0), (0xCEA34, 0x64), (0xCEA38, 0xC8), (0xCEA40, 0xB4)):
        c.w(a, v)
    near = s32(e.u32(NEAR))
    vz = r.randrange(near + 0x2000, near + 0x20000)
    vx, vy = r.randrange(-vz // 3, vz // 3), r.randrange(-vz // 4, vz // 4)
    R = [[s32(e.u32(0x136E00 + 4 * (3 * i + j))) / float(1 << 28) for j in range(3)] for i in range(3)]
    cam = [s32(e.u32(0xC23C4 + 4 * k)) for k in range(3)]
    for k in range(3):
        c.w(OBJ + 0x20 + 4 * k, cam[k] + int(round(sum(R[i][k] * (vx, vy, vz)[i] for i in range(3)) / 256)))
    c.w(e.u32(OBJ) + 0xC, vz // r.choice([6, 8, 12, 16, 24]))
    sq = dry_square(e)
    if sq is None:
        return
    l, t, rr, b, w = sq
    if not (0 <= l < rr <= 0x140 and 0 <= t < b <= 200):
        return
    hide = (w + 0x100000) & 0xffffffff
    kind = r.choice(['e0', 'e1', 'e2', 'e3', 'cl', 'cl', 'ct', 'ct', 'cols', 'lead', 'lead'])
    if kind[0] == 'e':
        a, v = [(0x142948, l), (0x142940, rr), (0x14294C, t), (0x142944, b)][int(kind[1])]
        c.w(a, v)
        plant(hide, 0, 0x140, t, b - t, 0, 0)
        return
    # the rest want the square wholly inside the clip rectangle
    c.w(0x142940, 0)
    c.w(0x142944, 0)
    c.w(0x142948, 0x140)
    c.w(0x14294C, 200)
    if kind == 'cl':
        c.w(0x142940, l)
        g = r.randrange(1, 0x40)
        plant(w - g, l, rr + 1, t, b - t, g, 0)
    elif kind == 'ct':
        # the clamp moves the top down to ct (row ct left open, the rows
        # under it covered): one row lower would find it hidden
        d = r.randrange(1, 4)
        c.w(0x142944, t + d)
        if b - t - d >= 2:
            plant(hide, 0, 0x140, t + d + 1, b - t - d - 1, 0, 0)
    elif kind == 'cols':
        c.w(0x142934, 0x1000)
        c.w(0x142930, rr - l)
        plant(hide, 0, 0x140, t, b - t, 0, 0)
    elif l >= 1:
        k = r.randrange(1, min(l, 4) + 1)
        lead = (l | ((l - k) << 16), r.choice([0, (w - 0x100000) & 0xffffffff, w - 1]))
        plant(hide, l, rr + 1, t, b - t, 0, 0, lead)


def obj_case(e, c, r, log, aim=False, frame=False):
    near = s32(e.u32(NEAR))
    plain = r.random() < 0.6           # identity matrices, zero headings
    # the view: camera, its matrix and the derived one (4.28)
    for k in range(3):
        c.w(0xC23C4 + 4 * k, r.randrange(-0x100000, 0x100000))
    R = [[1, 0, 0], [0, 1, 0], [0, 0, 1]] if plain else rotation(r)
    for i in range(3):
        for j in range(3):
            c.w(0x136E00 + 4 * (3 * i + j), int(R[i][j] * (1 << 28)))
    D = [[1, 0, 0], [0, 1, 0], [0, 0, 1]] if plain or r.random() < 0.5 else rotation(r)
    for i in range(3):
        for j in range(3):
            c.w(0x136E24 + 4 * (3 * i + j), int(D[i][j] * (1 << 28)) if r.random() > 0.02 else r.getrandbits(32))
    # the view's set-up values (the round-3 doc's), sometimes others
    c.w(0x14030A, r.choice([0x4189374, 0x4189374, r.getrandbits(32)]))
    c.w(0x1406DD, r.choice([0x66666666, r.getrandbits(32)]))
    c.w(0x1406E2, r.choice([0x147AE147, r.getrandbits(32)]))
    c.w(0x14072A, r.choice([0x36C1846C, r.getrandbits(32)]))
    c.w(0x14072F, r.choice([0x2D82D82, r.getrandbits(32)]))
    c.w(0xCEA30, r.choice([0xA0, 0xA0, r.randrange(0, 0x140)]))
    c.w(0xCEA34, r.choice([0x4D, 0x64, r.randrange(0, 0xC8)]))
    c.w(0xCEA38, r.choice([0xC8, 0xC8, r.randrange(1, 0x400)]))
    c.w(0xCEA40, r.choice([0xB4, 0xB4, r.randrange(1, 0x400)]))
    c.w(0x142940, r.choice([0, 0, r.randrange(0, 0x40)]))
    c.w(0x142944, r.choice([0, 0, r.randrange(0, 0x40)]))
    c.w(0x14294C, r.choice([0xC8, 0xC8, r.randrange(0x40, 0xC9)]))
    c.w(0xCEA70, SLOT)
    c.w(0xCEA68, LSLOT)
    c.w(0x13F770, r.getrandbits(32))
    # where the object sits in view space
    vz = r.choice([r.randrange(near + 0x100, near + 0x8000), r.randrange(near, near + 0x40000), near,
                   near - r.randrange(0, 0x800), r.randrange(0x40, 0x100)])
    lim = max(abs(vz), 1)
    vx = r.choice([r.randrange(-lim // 2, lim // 2 + 1), r.randrange(-2 * lim, 2 * lim + 1), 0])
    vy = r.choice([r.randrange(-lim // 2, lim // 2 + 1), r.randrange(-2 * lim, 2 * lim + 1), 0])
    cam = [s32(e.u32(0xC23C4 + 4 * k)) for k in range(3)]
    # world - camera = R^T (view) / 256
    w = [sum(R[k][i] * (vx, vy, vz)[k] for k in range(3)) / 256 for i in range(3)]
    for k in range(3):
        c.w(OBJ + 0x20 + 4 * k, cam[k] + int(round(w[k])))
    rad = r.choice([max(1, lim // r.choice([2, 4, 8, 16])), r.randrange(1, 0x4000), 0])
    # the model: polygons, radius, frames
    nv = r.choice([3, 4, 6, 8, r.randrange(3, 16)])
    spn = max(rad, 0x40)
    verts = [(r.randrange(-spn, spn), r.randrange(-spn, spn), r.randrange(-spn, spn)) for _ in range(nv)]
    np_ = r.choice([1, 3, 5, 5, 6, 8, r.randrange(1, 12)]) if not aim else r.choice([5, 6, 8, 9])
    polys = []
    for _ in range(np_):
        k = r.choice([3, 3, 4, r.randrange(3, min(nv, 8) + 1)])
        polys.append(r.sample(range(nv), min(k, nv)))
    frames = r.choice([0, 0, 1, 2, 3])
    voff, noff = 0x40, 0x40 + 12 * nv
    alt = noff + 12 * np_                     # a second vertex set for frames
    poff = alt + 12 * nv
    ftab = poff + 8 + sum(8 + 8 * len(p) for p in polys)
    pbase = ftab + 16 * max(frames, 1)
    c.w(MODEL + 4, nv)
    c.w(MODEL + 8, np_)
    c.w(MODEL + 0xC, rad)
    c.w(MODEL + 0x10, frames)
    c.w(MODEL + 0x14, ftab)
    c.w(MODEL + 0x18, pbase)
    c.w(MODEL + 0x30, voff)
    c.w(MODEL + 0x34, noff)
    c.w(MODEL + 0x3C, poff)
    for i, (x, y, z) in enumerate(verts):
        for k, v in enumerate((x, y, z)):
            c.w(MODEL + voff + 12 * i + 4 * k, v)
            c.w(MODEL + alt + 12 * i + 4 * k, v + r.randrange(-8, 9))
    for f in range(frames):
        c.w(MODEL + ftab + 16 * f, r.choice([voff, alt]))
        c.w(MODEL + ftab + 16 * f + 4, noff)
        c.w(MODEL + ftab + 16 * f + 8, pbase + r.choice([0, 0x200]))
    at = MODEL + poff
    for i, vs in enumerate(polys):
        nx, ny, nz = (r.choice([r.randrange(-0x4000, 0x4000), r.randrange(-0x40, 0x40)]) for _ in range(3))
        c.w(MODEL + noff + 12 * i, nx)
        c.w(MODEL + noff + 12 * i + 4, ny)
        c.w(MODEL + noff + 12 * i + 8, nz)
        c.w(at, len(vs) | (r.getrandbits(8) << 8) | (r.randrange(0x10000) << 16))
        c.w(at + 4, r.getrandbits(32))
        for j, vi in enumerate(vs):
            c.w(at + 8 + 8 * j, 12 * vi)
            c.w(at + 12 + 8 * j, r.getrandbits(32))
        c.w(at + 0x14, r.choice([r.randrange(-0x10000, 0x10000), r.getrandbits(32)]))
        at += 8 + 8 * len(vs)
    # the object: model, its translation (into object space by 137514),
    # headings, frame, flags
    c.w(OBJ, MODEL)
    for k, v in enumerate((vx, vy, vz)):
        c.w(OBJ + 0x14 + 4 * k, v if r.random() < 0.8 else r.randrange(-0x4000, 0x4000))
    for k in range(3):
        c.w(OBJ + 0x2C + 4 * k, 0 if plain else r.choice([r.randrange(0x800), r.getrandbits(32)]))
    if r.random() < 0.5:
        c.w(OBJ + 0x38, r.getrandbits(32))
    else:
        c.w(OBJ + 0x38, r.choice([0, 1, 2, 3, 0xff]) | (r.getrandbits(8) << 8))
    # lights: 0..5 records of 1Dh, then one whose +0Ch isn't above 0
    nl = r.choice([0, 1, 2, 3, r.randrange(0, 6)])
    ow = [s32(e.u32(OBJ + 0x20 + 4 * k)) for k in range(3)]
    for i in range(nl + 1):
        b = 0x136540 + 0x1D * i
        for k in range(3):
            c.w(b + 4 * k, ow[k] + r.choice([r.randrange(-0x40, 0x41), r.randrange(-0x2000, 0x2001), 0]))
        c.w(b + 0xC, r.randrange(1, 0x10000) if i < nl else r.choice([0, 0xffffffff, 0x80000000]))
        c.w(b + 0x14, r.choice([r.randrange(0, 0x4000), r.randrange(0, 0x400000), 0]))
        c.w(b + 0x18, r.choice([8, 8, 0, 1, 7, 9]))
    # cover spans over some rows: nearer (hidden) or farther (visible)
    if not aim and r.random() < 0.5:
        z_est = vz & 0xffffffff
        wv = ((0x100 << 32) // z_est) & 0xffffffff if 0x100 < z_est < 0x80000000 else 0
        depth = r.choice([wv + r.randrange(1, 0x1000), wv * 2, wv, wv - 1, wv // 2, r.getrandbits(32)]) & 0xffffffff
        start = r.choice([0, 0, r.randrange(0, 0x20)])
        end = r.choice([0x140, 0x140, r.randrange(0x40, 0x141)])
        first = r.choice([0, 0, r.randrange(0, 40)])
        rows = r.choice([200 - first, 200 - first, r.randrange(1, 200 - first + 1)])
        grad = r.choice([0, 0, r.randrange(-0x40, 0x40) & 0xffffffff])
        for a, v in zip(range(2, 8), (depth, start, end, first, rows, grad)):
            c.writes.append((a, v))
        plant_cover(e, depth, start, end, first, rows, grad)
    if aim == 1:
        obj_aim(e, c, r)
    elif aim == 2:
        obj_aim2(e, c, r)
    for i in range(4):
        c.w(RECS + 0x20 * i + 0x10, 4 * r.randrange(16))
    fail = r.random() < 0.08
    if r.random() < 0.06:
        # faults: the model or its vertices against the top of memory
        what = r.choice(['model', 'verts', 'slot'])
        if what == 'model':
            c.w(OBJ, 0x2000000 - r.randrange(1, 0x40))
        elif what == 'verts':
            c.w(MODEL + 0x30, 0x2000000 - MODEL - r.randrange(1, 24))
        else:
            c.w(0xCEA70, 0x2000000 - r.randrange(1, 0x30))

    def pic(m):
        log.append('p %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
        fl = m.uc.reg_read(UC_X86_REG_EFLAGS) & ~1
        if fail and len(log) >= 2:
            m.uc.reg_write(UC_X86_REG_EFLAGS, fl | 1)
            return
        m.set_reg('eax', RECS + 0x20 * ((m.reg('edx') + m.reg('eax')) & 3))
        m.uc.reg_write(UC_X86_REG_EFLAGS, fl)
    e.stub(0x135d00, pic)
    c.writes.append((1, 1 if fail else 0))
    if frame:
        return None
    e.write(THUNK + 0x40, b'\x8b\x3d' + (THUNK + 0x50).to_bytes(4, 'little') + b'\xe9'
            + ((0x140284 - (THUNK + 0x4b)) & 0xffffffff).to_bytes(4, 'little'))
    e.w32(THUNK + 0x50, OBJ)
    e.call(THUNK + 0x40, budget=20_000_000)
    return 'ok:%d' % carry(e)


if __name__ == '__main__':
    main()
