"""XnGine's model tests (src/modeltest.rs, tests/modeltest.rs): a segment
against a model 14A300, a sphere set against one 14AA92 and a creature's
box against a segment 14B1C7, with the geometry under them.

The models are synthetic but in the converted format the game's model
cache builds (header +0Ch radius, +1Ch/+20h planes, +30h vertices, +34h
normals; faces and planes as src/modeltest.rs's doc gives): boxes,
fans of random planar polygons, prisms, and degenerate faces (collinear
or repeated vertices, a zero normal). The port cannot yet build ARCH3D's
models itself (the model cache 85407/13FE15 is unported), so the line
carries the case's model bytes as hex (they are synthetic).

A booted session every case; the regions digested (the scratch at
[147954], the work region, the top of memory and XnGine's globals listed
in GLOBS) are first filled from the seed, then the line's writes (the
model, its reference, the segment's ends, the sphere set, the picture
record, [147954]) are made.

Ops (args hex): `seg ref a b mode` 14A300; `sph ref set mode` 14AA92;
`body at a b size four scale mode` 14B1C7. 135DE4 (the picture record)
is stubbed and logged "135de4 eax edx ebx", answering REC.

Aim block 1 (its own stream): exact contacts - axis-aligned headings
and coordinates on 100h steps so a segment runs exactly through a
vertex, along an edge, in a face's plane (parallel), or a sphere
touches a face, an edge or a vertex exactly; vertical segments (14C2AD's
second case); zero-length segments. Aim block 3 (its own stream, see case3): near-parallel faces, tangent
segments, a box's segment starting on its plane, the box's shift table's
upper half. Aim block 4 (its own stream, see case4): 14C2AD's quotient
at idiv's edges (7FFFFFFFh, 80000000h and their negative twins). Aim block 2 (its own stream):
faults - [147954] against the top of memory (the hit record's stores
straddle it), a plane list or model against the top, face counts of 80h
and up, unsorted and repeated plane lists, overflowing coordinates.

Line: n op seed args | writes a:hex ... | out res | calls | digests"""
import math
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

S = 0x3A0000
SCRATCH = (S, 0x4000)
W = 0x3B0000
WORK = (W, 0x3000)
TOP = (0x1FF0000, 0x10000)
MODEL = W
REF = W + 0x2000
SEGA = W + 0x2100
SEGB = W + 0x2110
AT = W + 0x2300
SET = W + 0x2200
REC = W + 0x2400
GLOBS = [(0x13719F, 12), (0x14A100, 0xF0), (0x14A68F, 0x24), (0x14AF0C, 0x24), (0x14B453, 8),
         (0x14BB3C, 0x24), (0x15C500, 0x24), (0x15CC2E, 8), (0x15CED6, 8), (0x15D1E9, 12)]
REGIONS = [SCRATCH, WORK, TOP] + GLOBS
AIMS = 600
AIMS2 = 300
AIMS3 = 240
AIMS4 = 24
# aim block 3: the faces' normals this long (0: 100h)
TINY = [0]


def u(v):
    return v & 0xFFFFFFFF


def s32(v):
    v &= 0xFFFFFFFF
    return v - (1 << 32) if v & 0x80000000 else v


def d32(*vs):
    return b''.join(u(v).to_bytes(4, 'little') for v in vs)


class Rot:
    """137000's matrix (python, for aiming only) and 13749E through it."""
    def __init__(self, e, a, b, c):
        def sn(x):
            return s32(e.u32(0x150200 + (x & 0x7FF) * 4))

        def cs(x):
            return s32(e.u32(0x150A00 + (x & 0x7FF) * 4))

        def r28(p):
            return s32((p + 0x8000000) >> 28)
        t1 = r28(sn(c) * sn(b))
        t2 = r28(sn(b) * cs(c))
        t3 = r28(sn(a) * cs(b))
        self.m = [r28(sn(a) * t1 + cs(c) * cs(b)), r28(-sn(c) * cs(a)), s32(r28(sn(c) * t3) - t2),
                  r28(-sn(a) * t2 + sn(c) * cs(b)), r28(cs(a) * cs(c)), s32(r28(-cs(c) * t3) - t1),
                  r28(sn(b) * cs(a)), sn(a), r28(cs(a) * cs(b))]

    def turn(self, x, y, z):
        m = self.m
        X, Y, Z = s32(x << 4), s32(y << 4), s32(z << 4)

        def h(a, b):
            return (a * b) >> 32
        return (s32(h(X, m[0]) + h(Y, m[1]) + h(Z, m[2])), s32(h(X, m[3]) + h(Y, m[4]) + h(Z, m[5])),
                s32(h(Z, m[8]) + h(X, m[6]) + h(Y, m[7])))

    def world(self, pos, p):
        t = self.turn(*p)
        return tuple(s32(((t[k] + 0x80) >> 8) + pos[k]) for k in range(3))

    def dir(self, p):
        """A model-space direction turned to the world (no rounding)."""
        return self.turn(*p)


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def sub(a, b):
    return tuple(a[k] - b[k] for k in range(3))


def unitn(v, scale=256):
    n = math.sqrt(sum(x * x for x in v))
    if n == 0:
        return (0, 0, 0)
    return tuple(int(round(x * scale / n)) for x in v)


class Model:
    def __init__(self):
        self.verts = []
        self.faces = []   # (vertex indices, normal index)
        self.normals = []
        self.planes = []  # (x, y, z, r, [face indices]) or explicit entries
        self.radius = None

    def vert(self, p):
        self.verts.append(tuple(int(x) for x in p))
        return len(self.verts) - 1

    def face(self, idx, normal=None, flip=False):
        vs = [self.verts[i] for i in idx]
        if normal is None:
            n = (0, 0, 0)
            for k in range(1, len(vs) - 1):
                c = cross(sub(vs[k], vs[0]), sub(vs[k + 1], vs[0]))
                n = tuple(n[j] + c[j] for j in range(3))
            normal = unitn(n, TINY[0] or 256)
            if flip:
                normal = tuple(-x for x in normal)
        self.normals.append(normal)
        self.faces.append((list(idx), len(self.normals) - 1))
        return len(self.faces) - 1

    def build(self, r, aim):
        """The model's bytes and each face's offset."""
        nv = len(self.verts)
        vo = 0x40
        no = vo + 12 * nv
        fo = no + 12 * len(self.normals)
        offs = []
        fb = b''
        for idx, _ in self.faces:
            offs.append(fo + len(fb))
            cnt = len(idx)
            fb += bytes([cnt & 0xFF]) + bytes(r.getrandbits(8) for _ in range(7))
            for i in idx:
                fb += d32(12 * i, r.getrandbits(32))
        po = fo + len(fb)
        pb = b''
        for pl in self.planes:
            x, y, z, rad, ents = pl
            items = []
            for ent in ents:
                if isinstance(ent, tuple):
                    items.append(ent)
                else:
                    items.append((offs[ent], 4 * self.faces[ent][1]))
            pb += d32(x, y, z, rad) + len(items).to_bytes(2, 'little')
            for off, ni in items:
                pb += d32(off) + (ni & 0xFFFF).to_bytes(2, 'little')
        rad = self.radius
        if rad is None:
            rad = max([int(math.sqrt(sum(c * c for c in v))) for v in self.verts] + [0]) + r.choice([0, 0x100, 0x800])
        head = bytearray(fill(r.getrandbits(32), 0x40))
        head[0xC:0x10] = d32(rad)
        head[0x1C:0x20] = d32(po)
        head[0x20:0x24] = d32(len(self.planes))
        head[0x30:0x34] = d32(vo)
        head[0x34:0x38] = d32(no)
        body = b''.join(d32(*v) for v in self.verts) + b''.join(d32(*n) for n in self.normals) + fb + pb
        return bytes(head) + body, offs


def sphere_of(m, faces, slack=0):
    pts = [m.verts[i] for f in faces for i in m.faces[f][0]]
    c = tuple(sum(p[k] for p in pts) // len(pts) for k in range(3))
    r = max(int(math.sqrt(sum((p[k] - c[k]) ** 2 for k in range(3)))) for p in pts) + slack
    return c + (r,)


def make_planes(r, m, aim):
    """Group the faces into planes; entries sorted by offset high to low
    (faces later in the model have higher offsets)."""
    n = len(m.faces)
    groups = []
    order = list(range(n))
    if r.random() < 0.5:
        groups = [[f] for f in order]
    else:
        k = r.randint(1, min(4, n))
        groups = [[] for _ in range(k)]
        for f in order:
            groups[r.randrange(k)].append(f)
        groups = [g for g in groups if g]
    if r.random() < 0.2 and n > 1:
        # a face in two planes: the merge drops the second
        groups.append([r.randrange(n), r.randrange(n)])
    for g in groups:
        g = sorted(set(g), reverse=True)
        if aim == 2 and r.random() < 0.3:
            r.shuffle(g)
        if aim == 2 and r.random() < 0.15:
            g = g + [g[0]]
        slack = r.choice([0x100, 0x400, 0, 0x2000]) if aim != 1 else 0x100
        x, y, z, rad = sphere_of(m, g, slack)
        if r.random() < 0.05:
            rad = r.choice([0, 1, 0x7FFFFFFF])
        m.planes.append((x, y, z, rad, g))
    r.shuffle(m.planes)


def model(r, aim):
    m = Model()
    unit = 0x100 if aim == 1 else 1
    kind = r.choice(['box', 'box', 'polys', 'polys', 'prism', 'degen'])

    def q(v):
        return v // unit * unit

    if kind == 'box':
        h = [q(r.randrange(0x400, 0x20000)) for _ in range(3)]
        c = [q(r.randrange(-0x4000, 0x4000)) for _ in range(3)]
        pts = [m.vert((c[0] + sx * h[0], c[1] + sy * h[1], c[2] + sz * h[2]))
               for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
        quads = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
        flip = r.random() < 0.5
        for qd in quads:
            if r.random() < 0.85:
                m.face([pts[i] for i in qd], flip=flip)
        if not m.faces:
            m.face([pts[i] for i in quads[0]])
    elif kind == 'prism':
        n = r.randint(3, 8)
        rad = q(r.randrange(0x800, 0x20000))
        hgt = q(r.randrange(0x400, 0x20000))
        base = [m.vert((q(int(rad * math.cos(2 * math.pi * k / n))), 0, q(int(rad * math.sin(2 * math.pi * k / n)))))
                for k in range(n)]
        topv = [m.vert((m.verts[b][0], -hgt, m.verts[b][2])) for b in base]
        m.face(base)
        m.face(list(reversed(topv)))
        for k in range(n):
            if r.random() < 0.7:
                m.face([base[k], topv[k], topv[(k + 1) % n], base[(k + 1) % n]])
    else:
        for _ in range(r.randint(1, 6)):
            nv = r.choice([3, 3, 4, 4, 5, 6, 8]) if aim != 2 else r.choice([3, 4, 6, 0x10])
            c = [q(r.randrange(-0x10000, 0x10000)) for _ in range(3)]
            rad = r.randrange(0x200, 0x10000)
            if aim == 1:
                # axis-aligned polygons, on 100h steps
                ax = r.randrange(3)
                pts = []
                for k in range(nv):
                    a = 2 * math.pi * k / nv
                    p = list(c)
                    p[(ax + 1) % 3] += q(int(rad * math.cos(a)))
                    p[(ax + 2) % 3] += q(int(rad * math.sin(a)))
                    pts.append(m.vert(p))
            else:
                nrm = unitn((r.uniform(-1, 1), r.uniform(-1, 1), r.uniform(-1, 1)), 1.0)
                if nrm == (0, 0, 0):
                    nrm = (0, 1, 0)
                t = cross(nrm, (1, 0, 0) if abs(nrm[0]) < 0.9 else (0, 1, 0))
                tl = math.sqrt(sum(x * x for x in t))
                t = tuple(x / tl for x in t)
                b = cross(nrm, t)
                pts = []
                for k in range(nv):
                    a = 2 * math.pi * k / nv
                    pts.append(m.vert(tuple(c[j] + rad * (math.cos(a) * t[j] + math.sin(a) * b[j]) for j in range(3))))
            if kind == 'degen' and r.random() < 0.6:
                d = r.choice(['line', 'repeat', 'zero', 'point'])
                if d == 'line':
                    p0, p1 = m.verts[pts[0]], m.verts[pts[1]]
                    m.verts[pts[2]] = tuple(2 * p1[j] - p0[j] for j in range(3))
                    m.face(pts)
                elif d == 'repeat':
                    m.face([pts[0]] + pts)
                elif d == 'point':
                    m.face([pts[0]] * len(pts))
                else:
                    m.face(pts, normal=(0, 0, 0))
            else:
                m.face(pts, flip=r.random() < 0.2)
    make_planes(r, m, aim)
    if aim == 2 and r.random() < 0.1:
        m.planes = []
    return m


def rand_pos(r, aim):
    if aim == 2 and r.random() < 0.1:
        return tuple(r.choice([0x7FFF0000, -0x7FFF0000, r.getrandbits(32)]) for _ in range(3))
    return tuple(r.randrange(-0x8000, 0x8000) // (0x100 if aim == 1 else 1) * (0x100 if aim == 1 else 1)
                 for _ in range(3))


def headings(r, aim):
    if aim == 1 or r.random() < 0.3:
        return tuple(r.choice([0, 0, 0x200, 0x400, 0x600]) for _ in range(3))
    return tuple(r.choice([r.randrange(0x800), r.getrandbits(32)]) if r.random() < 0.05 else r.randrange(0x800)
                 for _ in range(3))


def target(r, m, aim):
    """A model-space point on (or off) a face: its centroid, a vertex, an
    edge's middle or a random point of it."""
    if not m.faces:
        return (0, 0, 0), (0, 256, 0), None
    f = r.randrange(len(m.faces))
    idx, ni = m.faces[f]
    vs = [m.verts[i] for i in idx]
    how = r.choice(['centre', 'vertex', 'edge', 'any', 'outside'])
    if how == 'vertex':
        p = r.choice(vs)
    elif how == 'edge':
        k = r.randrange(len(vs))
        a, b = vs[k], vs[(k + 1) % len(vs)]
        p = tuple((a[j] + b[j]) // 2 for j in range(3))
    elif how == 'any':
        w = [r.random() for _ in vs]
        s = sum(w)
        p = tuple(int(sum(w[i] * vs[i][j] for i in range(len(vs))) / s) for j in range(3))
    elif how == 'outside':
        c = tuple(sum(v[j] for v in vs) // len(vs) for j in range(3))
        v = r.choice(vs)
        p = tuple(c[j] + (v[j] - c[j]) * r.choice([2, 3]) // 1 for j in range(3))
    else:
        p = tuple(sum(v[j] for v in vs) // len(vs) for j in range(3))
    return p, m.normals[ni], vs


def seg_ends(r, e, rot, pos, m, aim):
    p, n, vs = target(r, m, aim)
    w = rot.world(pos, p)
    how = r.choice(['random', 'normal', 'normal', 'parallel', 'vertical', 'zero', 'short'] +
                   (['edge'] if vs else []))
    ln = r.choice([4, 0x20, 0x100, 0x400, r.randrange(1, 0x800)])
    if how == 'normal' and n != (0, 0, 0):
        d = rot.dir(n)
        d = tuple((x * ln) // 256 for x in d)
    elif how == 'parallel' and vs and len(vs) > 1:
        d = rot.dir(sub(vs[1], vs[0]))
        dl = max(1, int(math.sqrt(sum(x * x for x in d))))
        d = tuple(x * ln // dl for x in d)
    elif how == 'edge' and vs and len(vs) > 1:
        # exactly along an edge, past both its ends
        k = r.randrange(len(vs))
        a, b = rot.world(pos, vs[k]), rot.world(pos, vs[(k + 1) % len(vs)])
        d = sub(b, a)
        return tuple(a[j] - d[j] for j in range(3)), tuple(b[j] + d[j] for j in range(3))
    elif how == 'vertical':
        d = (0, r.choice([ln, -ln]), 0)
    elif how == 'zero':
        d = (0, 0, 0)
    elif how == 'short':
        d = (r.randrange(-8, 9), r.randrange(-8, 9), r.randrange(-8, 9))
    else:
        d = (r.randrange(-ln, ln + 1), r.randrange(-ln, ln + 1), r.randrange(-ln, ln + 1))
    f0 = r.choice([1, 1, 1, 0, 2])
    f1 = r.choice([1, 1, 1, 0, 2])
    a = tuple(w[j] - d[j] * f0 for j in range(3))
    b = tuple(w[j] + d[j] * f1 for j in range(3))
    if r.random() < 0.5:
        a, b = b, a
    return a, b


def case(r, e, aim):
    m = model(r, aim)
    mb, offs = m.build(r, aim)
    pos = rand_pos(r, aim)
    hd = headings(r, aim)
    rot = Rot(e, *hd)
    op = r.choice(['seg', 'seg', 'seg', 'sph', 'sph', 'body'])
    writes = []
    sp = S
    if aim == 2 and r.random() < 0.35:
        sp = 0x2000000 - r.choice([0, 2, 4, 0x10, 0x20, 0x22, 0x40, 0x1000, 0x2000, 0x3000, 0x3004])
    mdl = MODEL
    if aim == 2 and r.random() < 0.1:
        mdl = 0x2000000 - r.choice([0x10, 0x20, 0x30, 0x36])
    writes.append((0x147954, d32(sp)))
    writes.append((MODEL, mb))
    if mdl != MODEL:
        writes.append((mdl, mb[:0x2000000 - mdl]))
    if aim == 2 and r.random() < 0.15 and m.planes:
        # a plane's list (or its face) against the top of memory
        at = MODEL + 0x1C
        writes.append((at, d32(0x2000000 - MODEL - r.choice([0x10, 0x12, 0x18, 0x1E]))))
    writes.append((REF, d32(mdl) + fill(r.getrandbits(32), 0x1C) + d32(*pos) + d32(*hd)))
    if op == 'seg':
        a, b = seg_ends(r, e, rot, pos, m, aim)
        writes.append((SEGA, d32(*a)))
        writes.append((SEGB, d32(*b)))
        mode = r.choice([0, 0, 0, 0, 0, 1, 2])
        args = [REF, SEGA, SEGB, mode]
    elif op == 'sph':
        p, n, vs = target(r, m, aim)
        w = rot.world(pos, p)
        cnt = r.choice([1, 1, 2, 3, 4]) if not (aim == 2 and r.random() < 0.1) else 0
        rad = r.choice([2, 8, 0x20, 0x80, r.randrange(1, 0x200)])
        how = r.choice(['touch', 'touch', 'near', 'random', 'vertex'])
        if how == 'touch' and n != (0, 0, 0):
            d = rot.dir(n)
            dl = max(1, int(math.sqrt(sum(x * x for x in d))))
            k = rad + r.choice([0, 0, 1, -1, 2])
            c = tuple(w[j] + d[j] * k // dl for j in range(3))
        elif how == 'vertex' and vs:
            c = rot.world(pos, r.choice(vs))
            c = tuple(c[j] + r.choice([0, rad, -rad]) for j in range(3))
        elif how == 'near':
            c = tuple(w[j] + r.randrange(-rad * 2, rad * 2 + 1) for j in range(3))
        else:
            c = tuple(pos[j] + r.randrange(-0x400, 0x400) for j in range(3))
        sh = headings(r, aim)
        set_b = d32(*c) + d32(*sh) + cnt.to_bytes(2, 'little')
        for k in range(min(cnt, 4)):
            off = (0, 0, 0) if k == 0 or aim == 1 else tuple(r.randrange(-rad, rad + 1) for _ in range(3))
            set_b += d32(*off) + d32(rad if k == 0 else r.choice([rad, rad // 2 + 1, r.randrange(1, 0x100)]))
        writes.append((SET, set_b))
        mode = r.choice([0, 0, 0, 0, 2])
        args = [REF, SET, mode]
    else:
        at = rand_pos(r, aim)
        wd = r.choice([0x10, 0x40, 0x80, r.randrange(0x10000)])
        ht = r.choice([0x10, 0x40, 0x80, r.randrange(0x10000)])
        scale = r.choice([0, 0, 0x100, 0x80, r.randrange(0x400)])
        four = r.choice([4, 4, r.randrange(0x40), r.getrandbits(32)])
        up = r.choice([0, ht * scale // 512, r.randrange(-0x40, 0x40)])
        if aim == 1:
            # a horizontal segment straight through the box's centre height
            c = (at[0], at[1] + up, at[2])
        else:
            c = (at[0] + r.randrange(-0x20, 0x21), at[1] + up, at[2] + r.randrange(-0x20, 0x21))
        ln = r.choice([0x10, 0x80, 0x200, r.randrange(1, 0x400)])
        how = r.choice(['flat', 'flat', 'random', 'vertical', 'zero'])
        if how == 'flat':
            d = (r.randrange(-ln, ln + 1), 0, r.randrange(-ln, ln + 1))
        elif how == 'vertical':
            d = (0, ln, 0)
        elif how == 'zero':
            d = (0, 0, 0)
        else:
            d = (r.randrange(-ln, ln + 1), r.randrange(-ln, ln + 1), r.randrange(-ln, ln + 1))
        a = tuple(c[j] - d[j] for j in range(3))
        b = tuple(c[j] + d[j] for j in range(3))
        writes.append((AT, d32(*at)))
        writes.append((SEGA, d32(*a)))
        writes.append((SEGB, d32(*b)))
        writes.append((REC, fill(r.getrandbits(32), 4) + wd.to_bytes(2, 'little') + ht.to_bytes(2, 'little')))
        size = r.randrange(0x8000)
        mode = r.choice([0, 0, 0, 2])
        args = [AT, SEGA, SEGB, size, u(four), scale, mode]
    return op, args, writes


def case3(r, e):
    """Aim block 3: edges the earlier blocks don't reach. 'tiny': faces
    whose normals are 1..8 long, met by short segments, so 14C2AD's
    projection lands within 8 of 0 (the near-parallel test); 'tangent':
    a segment exactly the model's radius from its position (14C904's
    answer exactly 0); 'start': a box's segment starting on the box's
    plane (14C2AD's fraction exactly 0); 'four': the box's shift table
    at entries 8..15 (four 10h..1Fh), scaled boxes."""
    kind = r.choice(['tiny', 'tiny', 'tangent', 'tangent', 'start', 'start', 'four'])
    writes = [(0x147954, d32(S))]
    pos = rand_pos(r, 0)
    hd = headings(r, 0)
    if kind in ('tiny', 'tangent'):
        TINY[0] = r.choice([1, 2, 3, 4, 8]) if kind == 'tiny' else 0
        m = model(r, 0)
        TINY[0] = 0
        if kind == 'tangent':
            R = r.randrange(8, 0x200)
            m.radius = (R + r.choice([0, 0, 0, 1, -1])) << 8
        mb, _ = m.build(r, 0)
        writes.append((MODEL, mb))
        writes.append((REF, d32(MODEL) + fill(r.getrandbits(32), 0x1C) + d32(*pos) + d32(*hd)))
        if kind == 'tiny':
            rot = Rot(e, *hd)
            p, n, vs = target(r, m, 0)
            w = rot.world(pos, p)
            d = tuple(r.randrange(-8, 9) for _ in range(3))
            a = tuple(w[j] - d[j] for j in range(3))
            b = tuple(w[j] + d[j] for j in range(3))
        else:
            L = r.randrange(R + 1, 0x4000)
            ax, up = r.choice([(0, 1), (2, 1), (0, 2), (2, 0)])
            a, b = list(pos), list(pos)
            a[ax] -= L
            b[ax] += L
            a[up] += R
            b[up] += R
            if r.random() < 0.5:
                a, b = b, a
        writes.append((SEGA, d32(*a)))
        writes.append((SEGB, d32(*b)))
        return 'seg', [REF, SEGA, SEGB, r.choice([0, 0, 0, 2])], writes
    at = pos
    wd = r.randrange(0x20, 0x400)
    ht = r.randrange(0x20, 0x400)
    scale = r.choice([0x100, 0x80, 0x200])
    four = r.choice([0x18, 0x19]) if kind == 'four' else r.choice([4, 4, 0x18])
    h = ((ht * scale) >> 8)
    cl = e.read(0x14A249 + ((four >> 1) & 0xF) * 2, 1)[0] & 31
    up = (h >> cl) - (h >> 1)
    ln = r.randrange(1, 0x200)
    d = (r.randrange(-ln, ln + 1), 0, r.randrange(-ln, ln + 1))
    if d[0] == 0 and d[2] == 0:
        d = (ln, 0, 0)
    dy = r.choice([0, 0, r.randrange(-h // 2 - 2, h // 2 + 3)])
    if kind == 'start':
        a = (at[0], at[1] + up + dy, at[2])
        b = tuple(a[j] + d[j] for j in range(3))
    else:
        c = (at[0] + r.randrange(-wd // 4, wd // 4 + 1), at[1] + up + dy, at[2] + r.randrange(-wd // 4, wd // 4 + 1))
        a = tuple(c[j] - d[j] for j in range(3))
        b = tuple(c[j] + d[j] for j in range(3))
    if r.random() < 0.3:
        a, b = b, a
    writes.append((AT, d32(*at)))
    writes.append((SEGA, d32(*a)))
    writes.append((SEGB, d32(*b)))
    writes.append((REC, fill(r.getrandbits(32), 4) + wd.to_bytes(2, 'little') + ht.to_bytes(2, 'little')))
    return 'body', [AT, SEGA, SEGB, r.randrange(0x8000), four, scale, r.choice([0, 0, 0, 2])], writes


def case4(r, k):
    """Aim block 4: 14C2AD's quotient at idiv's edges (7FFFFFFFh, 80000000h,
    -80000000h, -80000001h and their neighbours). One face, normal (1, 0,
    -1) (100h, 0, -100h once shifted), its first vertex q; headings 0, so
    the segment's ends in model space are (end - pos) << 8. With A at pos,
    num = 100h (q0 - q2) and d = 100h (B0 - B2) = 1000000h (so the divisor
    is 100h); B is picked so q - B wraps in x and the two ends lie on the
    plane's two sides (den's sign against num's)."""
    T = [0x7FFFFFFF, 0x7FFFFFFE, 0x80000000, -0x80000000, -0x7FFFFFFF, -0x80000001][k % 6]
    q0 = 0x7FFFFFFF if T > 0 else -0x80000000
    q2 = q0 - T
    pos = tuple(r.randrange(-0x4000, 0x4000) for _ in range(3))

    def w32(v):
        return s32(v)

    def side(b0, b2):
        y0, y2 = w32(q0 - b0), w32(q2 - b2)
        num = 256 * w32(q0) - 256 * w32(q2)
        den = 256 * y0 - 256 * y2
        return (num >> 32) ^ (den >> 32) < 0
    for _ in range(10000):
        # |B| < 2^27: 13749E's << 4 keeps it whole
        b2 = r.randrange(-0x7FFF0, 0x7FFF0) * 256
        b0 = b2 + 0x10000
        if side(b0, b2):
            break
    else:
        raise SystemExit('case4: no end found')
    m = Model()
    v0 = m.vert((q0, r.randrange(-0x100, 0x100), q2))
    v1 = m.vert((0, 0, 0x100))
    v2 = m.vert((0x100, 0, 0))
    m.face([v0, v1, v2], normal=(1, 0, -1))
    m.planes = [(0, 0, 0, 0x10000, [0])]
    m.radius = 0x10000 << 8
    mb, _ = m.build(r, 0)
    a = pos
    b = (pos[0] + b0 // 256, pos[1], pos[2] + b2 // 256)
    writes = [(0x147954, d32(S)), (MODEL, mb),
              (REF, d32(MODEL) + fill(r.getrandbits(32), 0x1C) + d32(*pos) + d32(0, 0, 0)),
              (SEGA, d32(*a)), (SEGB, d32(*b))]
    return 'seg', [REF, SEGA, SEGB, 0], writes


def main():
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
    r = random.Random(seed0)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    calls = []

    def pic(m):
        calls.append('135de4 %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
        m.set_reg('eax', REC)

    e.stub(0x135DE4, pic)
    snap = dos.Snapshot(e, d)
    for n in range(count + AIMS + AIMS2 + AIMS3 + AIMS4):
        aim = 0 if n < count else 1 if n < count + AIMS else 2 if n < count + AIMS + AIMS2 else \
            3 if n < count + AIMS + AIMS2 + AIMS3 else 4
        if n == count:
            r = random.Random(seed0 * 1000 + 1)
        if n == count + AIMS:
            r = random.Random(seed0 * 1000 + 2)
        if n == count + AIMS + AIMS2:
            r = random.Random(seed0 * 1000 + 3)
        if n == count + AIMS + AIMS2 + AIMS3:
            r = random.Random(seed0 * 1000 + 4)
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        for k, (a, ln) in enumerate(REGIONS):
            e.write(a, fill(seed * 16 + k, ln))
        op, args, writes = case3(r, e) if aim == 3 else case4(r, n) if aim == 4 else case(r, e, aim)
        for a, b in writes:
            e.write(a, bytes(b))
        e.uc.ctl_flush_tb()
        calls.clear()
        res = 0
        try:
            if op == 'seg':
                res = e.call(0x14A300, eax=args[0], edx=args[1], ebx=args[2], ecx=args[3], budget=20_000_000)
            elif op == 'sph':
                res = e.call(0x14AA92, eax=args[0], edx=args[1], ebx=args[2], budget=20_000_000)
            else:
                res = e.call(0x14B1C7, eax=args[0], edx=args[1], ebx=args[2], ecx=args[3], stack=args[4:7],
                             budget=20_000_000)
            out = 'ok'
        except emu.Hang:
            out = 'hang'
        except emu.Fault:
            out = 'fault'
        print('%d %s %x %s | %s | %s %x | %s | %s' % (
            n, op, seed, ' '.join('%x' % a for a in args),
            ' '.join('%x:%s' % (a, bytes(b).hex()) for a, b in writes), out, u(res),
            ' ; '.join(calls) or '-', ' '.join('%08x' % fnv(e.read(a, ln)) for a, ln in REGIONS)))


if __name__ == '__main__':
    main()
