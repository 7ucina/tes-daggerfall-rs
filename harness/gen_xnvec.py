"""XnGine's direction C2000 and step C2043 (src/xnvec.rs, tests/xnvec.rs).

Usage: gen_xnvec.py FALL.EXE [seed] [n]

Lines:
- dir FROM TO OUT | fx fy fz tx ty tz o0 o1 o2 | result: C2000 with the
  points planted at FROM and TO and the out buffer at OUT holding
  o0..o2; EAX, then the out buffer's three dwords (or fault).
- step DIR LEN P | dx dy dz p0 p1 p2 | result: C2043 likewise.
Addresses are mostly 300000h.., some at the top of memory (straddling)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 3000
BUF = 0x300000
TOP = emu.MEM_TOP


def word():
    k = r.random()
    if k < 0.15:
        return r.choice([0, 1, 0xFFFFFFFF, 0x7FFFFFFF, 0x80000000, 0x10000, 0xFFFF0000, 0x4000, 0xFFFFC000])
    if k < 0.5:
        return r.randrange(-0x800, 0x800) & 0xFFFFFFFF
    if k < 0.8:
        return r.randrange(-0x40000, 0x40000) & 0xFFFFFFFF
    return r.getrandbits(32)


def unitish():
    # a direction as C2000 makes them (2.14, about 4000h long) or anything
    if r.random() < 0.6:
        return [r.randrange(-0x4000, 0x4001) & 0xFFFFFFFF for _ in range(3)]
    return [word() for _ in range(3)]


def length():
    return r.choice([0, 1, 0xA0, 0x400, 0xFFFF, 0x10000, 0x10001, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF,
                     r.randrange(0x10000), r.randrange(0x10000), r.getrandbits(32)])


def place(n):
    """Three buffers of 0Ch: apart, overlapping, or at the top."""
    k = r.random()
    if k < 0.05:
        return [TOP - r.choice([4, 8, 0xC, 0x10]) for _ in range(n)]
    if k < 0.15:
        return [BUF + r.randrange(0, 0x18) for _ in range(n)]
    return [BUF + 0x40 * i for i in range(n)]


def run(f):
    try:
        return '%x' % f()
    except emu.Fault:
        return 'fault'


def dump(a):
    return ' '.join('%x' % e.u32(a + 4 * i) if a + 4 * i + 4 <= TOP else '-' for i in range(3))


def plant(a, vals):
    for i, v in enumerate(vals):
        if a + 4 * i + 4 <= TOP:
            e.w32(a + 4 * i, v)


for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(0x100))
    if r.random() < 0.5:
        frm, to, out = place(3)
        f = [word() for _ in range(3)]
        t = list(f) if r.random() < 0.1 else [word() for _ in range(3)]
        if r.random() < 0.2:  # a short way: one component apart
            t = list(f)
            t[r.randrange(3)] = (t[r.randrange(3)] + r.randrange(-3, 4)) & 0xFFFFFFFF
        o = [r.getrandbits(32) for _ in range(3)]
        plant(out, o)
        plant(frm, f)
        plant(to, t)
        got = run(lambda: e.call(0xC2000, eax=frm, edx=to, ebx=out))
        print('dir %x %x %x | %s | %s %s' % (frm, to, out, ' '.join('%x' % v for v in f + t + o), got, dump(out)))
    else:
        d, p = place(2)
        dv = unitish()
        ln = length()
        pv = [word() for _ in range(3)]
        plant(p, pv)
        plant(d, dv)
        got = run(lambda: e.call(0xC2043, eax=d, edx=ln, ebx=p))
        print('step %x %x %x | %s | %s %s' % (d, ln, p, ' '.join('%x' % v for v in dv + pv), got, dump(p)))
