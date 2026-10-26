"""The view's own routines one at a time (src/view.rs, tests/viewparts.rs),
on the scene session (harness/scene.py, Privateer's Hold; Engine::scene):
the sphere test 15CF18, a light 136AD8, a model into the object queue
1401D4, a flat into the flats queue 154D00, the noise C5280, the arcsine
1371D5, a model record's headings C7F14 / C7F98, a model's bottom CE808
and the sun's light outdoors 34EC1 (its count [19857C] and offset
[1985C8].. set by the case: the scenes' are 0). Whole frames (gen_view) rarely land on these routines' edges:
here the counts start just below and at their limits, and half the cases
replace the view matrix [136E24] with the identity (2.30 diagonal 2^20:
a view coordinate is then the camera-relative one), so positions sit
exactly on the near and far planes and the frustum's sides.

Each case restores the session, sets the case's state (the matrix, the
counts of lights [13690D], objects [13F76C] and flats [154C48], the
headings' or [C5404]) and its records in the scratch at 1F00000, calls
the routine, and prints EAX (where the routine returns one), the carry
(15CF18) and digests of XnGine's state C0000..160000 (the DOS model's last
read length [C0BA8] as 0) and of the scratch.

    gen_viewparts.py FALL.EXE GAME_DIR [seed [count]]

Lines:
  case N | OP a0 a1 a2 a3 a4 a5 a6 | ident lights objects flats or | ok | eax E cf C xn X buf B
OP: sphere, light, model, flat, noise, arcsine, heading, plus, bottom,
sun."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EFLAGS  # noqa: E402

BUDGET = 5_000_000
VIEW = 0x136E24
CAMERA = 0xC23C4
NEAR, FAR = 0xCEA20, 0xCEA24
LIGHTS, OBJECTS, HEADING_OR = 0x13690D, 0x13F76C, 0xC5404
BUF = 0x1F00000
BUF_LEN = 0x400
XN, XN_END = 0xC0000, 0x160000
OPS = ['sphere', 'light', 'model', 'flat', 'noise', 'arcsine', 'heading', 'plus', 'bottom', 'sun']
SUN, SUN_AT = 0x19857C, 0x1985C8
U = 0xFFFFFFFF


def s32(v):
    v &= U
    return v - (1 << 32) if v >> 31 else v


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 900
    rng = random.Random(seed)
    s = Scene(exe, game)
    e = s.e
    near, far = s32(e.u32(NEAR)), s32(e.u32(FAR))
    flats_on = 0x154C48
    sine = [s32(e.u32(0x150200 + 4 * i)) for i in range(0x800)]
    cam = [s32(e.u32(CAMERA + 4 * i)) for i in range(3)]
    view = e.read(VIEW, 36)
    sun, sun_at = e.read(SUN, 4), e.read(SUN_AT, 12)
    c = e.u32(0x195AA4)
    cam_obj = [e.u32(c + 7), e.u32(c + 0xB), e.u32(c + 0xF)]

    def tie():
        """A view depth on or about one of the planes, or anywhere."""
        k = rng.randrange(6)
        if k == 0:
            return near + rng.choice((-1, 0, 0, 1))
        if k == 1:
            return far + rng.choice((-1, 0, 0, 1))
        return rng.randint(-0x400, far + 0x400)

    def side(z):
        """A view x or y on or about a side (+-z), or anywhere."""
        k = rng.randrange(4)
        if k == 0:
            return z + rng.choice((-1, 0, 0, 1))
        if k == 1:
            return -z + rng.choice((-1, 0, 0, 1))
        return rng.randint(-abs(z) - 0x200, abs(z) + 0x200)

    def place():
        """A camera-relative position (x, y, z) in view terms."""
        z = tie()
        return side(z), side(z), z

    for n in range(count):
        s.restore()
        op = OPS[n % len(OPS)]
        ident = rng.randrange(2)
        lights = rng.choice((0, rng.randrange(0x20), 0x1E, 0x1F, 0x20))
        objects = rng.choice((0, rng.randrange(0xC8), 0xC6, 0xC7, 0xC8))
        flats = rng.choice((0, rng.randrange(0x200), 0x1FF, 0x200, 0x201))
        hor = rng.choice((0, 0, 3))
        a = [0] * 7
        if op == 'sphere':
            x, y, z = place()
            r = rng.choice((0, rng.randrange(0x100000), rng.randrange(0x100)))
            a[:4] = [(x << 8) & U, (y << 8) & U, (z << 8) & U, r]
        elif op == 'light':
            x, y, z = place()
            cnt = rng.choice((rng.randint(-2, 0x24), 0x20, 0x21, 0, 1))
            lvl = rng.choice((rng.randrange(0x300), 0x200, 0x201, 0xFF))
            kind = rng.choice((0, 0, 8))
            a[:6] = [(x + cam[0]) & U, (y + cam[1]) & U, (z + cam[2]) & U, cnt & U, lvl, kind]
        elif op == 'model':
            x, y, z = place()
            r = rng.choice((0, rng.randrange(0x4000), rng.randrange(0x100000)))
            a[:5] = [rng.randrange(0x100), (x + cam[0]) & U, (y + cam[1]) & U, (z + cam[2]) & U, r]
        elif op == 'flat':
            x, y, z = place()
            if rng.randrange(3) == 0:
                z = rng.choice((0, 1, -1, far, far - 1, far + 1))
            a[:7] = [(x + cam[0]) & U, (y + cam[1]) & U, (z + cam[2]) & U, rng.randrange(0x10000),
                     rng.choice((U, rng.randrange(8))), rng.randrange(0x40), rng.randrange(1 << 24)]
        elif op == 'noise':
            a[:2] = [rng.randrange(1 << 32), rng.randrange(1 << 32)]
            if rng.randrange(2):
                a[0] &= 0xFFFF
                a[1] &= 0xFFFF
        elif op == 'arcsine':
            k = rng.randrange(4)
            if k == 0:
                v = sine[rng.randrange(0x800)] + rng.choice((-1, 0, 1))
            elif k == 1:
                # between two neighbours' sines, at their midpoint (the ties)
                i = rng.randrange(0x7FF)
                v = (sine[i] + sine[i + 1]) // 2 + rng.choice((0, 1))
            elif k == 2:
                v = rng.choice((0x10000000, 0x0FFFFFFF, 0x10000001, -0x10000000, -0x10000001))
            else:
                v = rng.randint(-0x12000000, 0x12000000)
            a[0] = v & U
        elif op == 'heading':
            own = [rng.randrange(0x10000) if rng.randrange(3) else rng.randrange(0x800) for _ in range(3)]
            turn = [rng.randrange(0x800) if rng.randrange(3) else rng.randint(-0x800, 0x800) & U for _ in range(3)]
            a[:6] = own + turn
        elif op == 'plus':
            a[:4] = [rng.randrange(0x10000) for _ in range(3)] + [rng.randint(-0x8000, 0x8000) & U]
        elif op == 'sun':
            a[0] = rng.choice((0, rng.randint(1, 0x30), 0x20, 0x21))
            a[1:4] = [rng.randint(-0x40000, 0x40000) & U for _ in range(3)]
            if rng.randrange(4) == 0:
                # the camera's place cancelled: a zero vector
                a[1:4] = [(-v) & U for v in cam_obj]
        else:
            nv = rng.randint(1, 6)
            a[:7] = [nv] + [rng.randint(-0x30000, 0x30000) & U if rng.randrange(4) else 0xFFFE7960 + rng.choice((-1, 0, 1)) & U
                            for _ in range(6)]
        head = 'case %d | %s %s | %d %d %d %d %d' % (n, op, ' '.join(str(v) for v in a), ident, lights, objects, flats, hor)
        # the state (the scratch and the matrix written here are reset
        # here: the restore doesn't track the harness's own writes)
        e.write(BUF, bytes(BUF_LEN))
        e.write(VIEW, view)
        e.write(SUN, sun)
        e.write(SUN_AT, sun_at)
        if ident:
            for i in range(9):
                e.w32(VIEW + 4 * i, 1 << 20 if i in (0, 4, 8) else 0)
        e.w32(LIGHTS, lights)
        e.w32(OBJECTS, objects)
        e.w32(flats_on, flats)
        e.w32(HEADING_OR, hor)
        eax = None
        try:
            if op == 'sphere':
                e.call(0x15CF18, eax=a[0], edx=a[1], ebx=a[2], ecx=a[3], budget=BUDGET)
                eax = e.out['eax']
            elif op == 'light':
                eax = e.call(0x136AD8, eax=a[0], edx=a[1], ebx=a[2], ecx=a[3], stack=(a[4], a[5]), budget=BUDGET)
            elif op == 'model':
                rec, model = BUF, BUF + 0x100
                e.w32(rec, model)
                e.w32(model + 0xC, a[4])
                for i in range(3):
                    e.w32(rec + 0x20 + 4 * i, a[1 + i])
                e.call(0x1401D4, eax=rec, edx=a[0], budget=BUDGET)
            elif op == 'flat':
                eax = e.call(0x154D00, eax=a[0], edx=a[1], ebx=a[2], ecx=a[3], stack=(a[4], a[5], a[6]), budget=BUDGET)
            elif op == 'noise':
                eax = e.call(0xC5280, eax=a[0], edx=a[1], budget=BUDGET)
            elif op == 'arcsine':
                eax = e.call(0x1371D5, eax=a[0], budget=BUDGET)
            elif op == 'heading':
                rec = BUF
                for i in range(3):
                    e.w16(rec + 2 + 2 * i, a[i])
                e.call(0xC7F14, eax=rec, edx=a[3], ebx=a[4], ecx=a[5], budget=BUDGET)
            elif op == 'plus':
                rec = BUF
                for i in range(3):
                    e.w16(rec + 2 + 2 * i, a[i])
                e.call(0xC7F98, eax=rec, edx=a[3], budget=BUDGET)
            elif op == 'sun':
                e.w32(SUN, a[0])
                for i in range(3):
                    e.w32(SUN_AT + 4 * i, a[1 + i])
                e.call(0x34EC1, budget=BUDGET)
            else:
                model = BUF
                verts = BUF + 0x40
                e.w32(model + 4, a[0])
                e.w32(model + 0x30, 0x40)
                for i in range(a[0]):
                    e.w32(verts + 0xC * i + 4, a[1 + i])
                eax = e.call(0xCE808, eax=model, budget=BUDGET)
        except (emu.Fault, emu.Hang) as x_:
            print('%s | %s %s' % (head, 'fault' if isinstance(x_, emu.Fault) else 'hang', x_), flush=True)
            continue
        cf = e.uc.reg_read(UC_X86_REG_EFLAGS) & 1 if op == 'sphere' else 0
        xn = bytearray(e.read(XN, XN_END - XN))
        xn[0xC0BA8 - XN:0xC0BAC - XN] = bytes(4)
        print('%s | ok | eax %s cf %d xn %08x buf %08x' % (
            head, '-' if eax is None else '%08x' % (eax & U), cf, fnv(bytes(xn)), fnv(e.read(BUF, BUF_LEN))), flush=True)


if __name__ == '__main__':
    main()
