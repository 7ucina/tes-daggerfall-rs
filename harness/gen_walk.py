"""Walking (tests/walk.rs): the speed and steering 81EF4 with the direction
handlers CAE00 dispatches to (80727..80A22), a step 820AF, up or down
8227A, gravity 80CF9, the lean 80EA4 and its levelling 80F2F, the hooves
82376, on a pool-backed world (harness/poolworld.py).

Each case makes the player (a world child: [195AA0], block [195BE0]), a
camera object ([195AA4]) and a vehicle object ([195A98]), and writes the
case's state over them: positions near the map's edges (4000h,
1F3C000h, F9C000h in 1/32 steps), headings, the player's +40h/+89h/+8Ah,
the water's level, the floor, the fall, the frame's step and speed, the
steering factors and region, the cursor, the mouse buttons, the key
direction, the ticks, the sounds' handles.

Stubbed (the answers drawn per case, listed in the line): 234EB (moving
with collisions), 69938, 69AB8, 696A3, 696F9 (sounds), 80A72 (a click).
The last block calls climbing's end 824C1 itself (op climbend; it runs
there, a stub elsewhere).

Line: case op | objects | writes addr:width:value | args | answers |
result calls | digests: DGROUP, the arena, its top | XnGine's lean
[C5400]"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

CAMERA, VEHICLE = 0x195aa4, 0x195a98

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
calls = []
answers = []


def answer():
    return answers.pop(0) if answers else 0


NAMES = [False]
# (the edge frames, op frameb) 234EB moves the object to the target it is
# given, as a world with nothing in the way would: rise and step then move
THROUGH = [False]
# (the steering frames, op framec) 81343, 804C8 and 80A72 run for real, with
# XnGine's cursor and mouse calls and the pick stubbed
REAL = [False]
# (the climbing ends, op climbend) 824C1 called itself runs for real
CLIMB = [False]


def stub_234eb(m):
    v = answer()
    calls.append('234eb %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), v))
    if NAMES[0] and v & 0x10:
        # (the aimed frames) a move that met named objects
        e.w32(0x195cd8, 0x3e0200)
        e.w32(0x195cd4, 0x3e0220)
    if THROUGH[0]:
        obj, to = m.reg('eax'), m.reg('ebx')
        for off, k in ((7, 0), (0xb, 4), (0xf, 8)):
            m.write(obj + off, m.read(to + k, 4))
    m.set_reg('eax', v)


e.stub(0x234eb, stub_234eb)
for addr, tag, regs, ret in [
    (0x69938, '69938', ('eax', 'edx', 'ebx'), None),
    (0x69ab8, '69ab8', ('eax', 'edx', 'ebx'), answer),
    (0x696a3, '696a3', ('eax',), None),
    (0x696f9, '696f9', ('eax',), answer),
]:
    e.record(addr, tag, calls, regs=regs, ret=ret)


def pick(*vals):
    return r.choice(vals)


def stub_81343(m):
    if REAL[0]:
        return emu.PASS
    d, rx, ry = answer(), answer(), answer()
    m.write(m.reg('ebx'), (rx & 0xffffffff).to_bytes(4, 'little'))
    m.write(m.reg('ecx'), (ry & 0xffffffff).to_bytes(4, 'little'))
    calls.append('81343 %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), d, rx, ry))
    m.set_reg('eax', d)


e.stub(0x81343, stub_81343)
for addr in (0x804c8, 0x80a72):
    e.record(addr, '%x' % addr, calls, regs=('eax',), unless=lambda ret: REAL[0])


def _stack(m, k):
    return m.u32(m.reg('esp') + 4 + 4 * k)


def stub_xn(tag, nstack):
    """XnGine's cursor calls (framec only; else the real routine): regs and
    stack arguments logged, the stack arguments popped (callee-cleans)."""
    def fn(m):
        if not REAL[0]:
            return emu.PASS
        parts = [tag] + ['%x' % m.reg(r) for r in ('eax', 'edx', 'ebx', 'ecx')]
        parts += ['%x' % _stack(m, k) for k in range(nstack)]
        calls.append(' '.join(parts))
        m.pop_args = 4 * nstack
    return fn


e.stub(0x144e84, stub_xn('144e84', 2))
e.stub(0x144fb4, stub_xn('144fb4', 1))


def stub_simple(tag, regs, pick_buf=False):
    def fn(m):
        if not REAL[0]:
            return emu.PASS
        calls.append(' '.join([tag] + ['%x' % m.reg(r) for r in regs]))
        if pick_buf:
            # the pick's result from the case's planted words at 3E0310
            buf = m.reg('ebx')
            m.write(buf, m.read(0x3e0310, 8))
    return fn


e.stub(0x12b47e, stub_simple('12b47e', ('eax', 'edx')))
e.stub(0x13f4b, stub_simple('13f4b', ('eax', 'edx'), pick_buf=True))
e.stub(0x74024, stub_simple('74024', ('edx',)))
e.stub(0x5bcde, stub_simple('5bcde', ('eax',)))
for addr, regs, ret in [ (0x5da1d, (), answer), (0x12b136, (), None), (0x7eed8, (), None),
    (0x152d00, (), None), (0x64589, ('eax', 'edx'), None), (0x657b2, ('eax',), answer),
    (0x82609, ('eax',), answer), (0xc7fd9, ('eax', 'edx', 'ebx', 'ecx'), answer), (0x7cba1, ('eax',), None),
    (0x3d01c, ('eax', 'edx'), None), (0x824c1, (), answer), (0x7242f, ('eax',), None),
    (0x4a3ec, ('eax',), answer), (0x2e914, ('eax', 'edx', 'ebx'), None),
]:
    e.record(addr, '%x' % addr, calls, regs=regs, ret=ret,
             unless=(lambda ra: CLIMB[0]) if addr == 0x824c1 else None)

# the movement actions and the scan codes bound to them (keyboard codes)
MOVES = [0, 1, 2, 3, 4, 5, 6, 7, 8, 0xa, 0x12, 0x16, 0x17, 0x21]


def case(n, r, aim=False, walk=False, walk_aim=False, extra=None, dry=False):
    pw.restore()
    w = []

    def st(a, width, v):
        v &= (1 << (8 * width)) - 1
        e.write(a, v.to_bytes(width, 'little'))
        w.append('%x:%d:%x' % (a, width, v))

    op = r.choice(['step', 'step', 'rise', 'gravity', 'gravity', 'lean', 'level', 'ride', 'ride',
                   'steer', 'steer', 'speed', 'speed', 'speed'])
    world = pw.world()
    player = pw.player()
    body = player + 0x47
    cam = pw.child(world, 0x47)
    veh = pw.child(world, 0x47)
    e.w32(CAMERA, cam)
    e.w32(VEHICLE, veh)
    objs = 'p c v'
    for off, edges in ((7, (0x4000, 0x1f3c000)), (0xf, (0x4000, 0xf9c000))):
        lo, hi = edges
        st(cam + off, 4, pick(lo, lo + 1, hi, hi - 1, lo - 1, hi + 1, r.randrange(lo, hi),
                              r.randrange(lo, hi), r.getrandbits(32)))
    st(cam + 0xb, 4, pick(0, 0x100, -0x200, 0x7d0, r.randrange(-0x1000, 0x1000), r.getrandbits(32)))
    for off in (1, 3, 5):
        st(cam + off, 2, pick(0, 0x200, 0x400, 0x7ff, 0x800, 0xfff8, r.randrange(0x10000)))
    st(veh + 5, 2, pick(0, 8, 7, 0x3f8, 0x3ff, 0x400, 0x7f8, 0x7ff, 0x800, 0xfff8, r.randrange(0x10000)))
    st(body + 0x40, 2, pick(0, 0, 0x200, 0x400, 0x600, r.randrange(0x10000)))
    st(body + 0x89, 1, pick(0, 0, 0, 1, 8, 9, r.randrange(256)))
    st(body + 0x8a, 1, pick(0, 0, 0x40, r.randrange(256)))
    st(0x1940db, 1, pick(0, 0, 4, 0x20, 0x24, r.randrange(256)))
    st(0x12de00, 4, pick(10000, 10000, 0, 0x100, r.randrange(-0x800, 0x800)))
    st(0x195c74, 4, pick(0, 0x100, r.randrange(-0x800, 0x800)))
    st(0x195ab8, 4, pick(0, 0, 0x3c00, -1, -0x1000, r.randrange(-0x10000, 0x10000)))
    st(0x195ab0, 4, pick(0, 1, 55, 57, 100, r.randrange(101), 0xffffffff))
    st(0x19627d, 1, pick(0, 0, 1))
    st(0x195f4e, 2, pick(0, 1, 2, 3, 0x50, 0x100, 0x7fff, 0x8000, r.randrange(0x10000)))
    st(0x178a01, 2, pick(0, 2, 3, 0x50, 0xffff, r.randrange(0x10000)))
    for a in (0x1a5b24, 0x1a5b26, 0x1a5b2c, 0x1a5b2e):
        st(a, 2, pick(0, 0x80, 0x100, 0xff, 0xff00, r.randrange(0x10000)))
    st(0x1a5afc, 4, pick(0, 1, 8, 0x14, 0xffffffff, r.randrange(0x40)))
    st(0x1788cf, 4, pick(4, 8, 0x14, 0x104, r.randrange(0x200)))
    st(0x1a5ae8, 4, pick(0, r.getrandbits(32)))
    st(0x46c, 4, pick(0, 0x14, r.getrandbits(32)))
    st(0x1a5b28, 2, pick(0, 1, 0x6b, 0x40, r.randrange(0x10000)))
    st(0x1a5b2a, 2, pick(0, 1, 0x30, 0x40, r.randrange(0x10000)))
    st(0x12ac04, 2, pick(0, 0x6b, 0xa0, r.randrange(0x140)))
    st(0x12ac06, 2, pick(0, 0x30, 0x64, r.randrange(0xc8)))
    st(0x12ac00, 1, pick(0, 0, 1, 2, 3))
    st(0x195e7a, 1, pick(0, 0, 1, 2))
    st(0x1a5b32, 2, pick(0xffff, 0xffff, 0, 1, 4, 7, 8))
    st(0x1a5b08, 4, pick(0, 0x200, 0x400, 0xfffffe00))
    st(0x1a5a64, 4, pick(0, 0x1f, r.getrandbits(32)))
    st(0x1a5a60, 4, pick(0, 0x1f, r.getrandbits(32)))
    st(0x196d64, 2, pick(0, 4, 8, 0xc, 0x10, r.randrange(0x10000)))
    st(0x1a5b34, 1, pick(0, 0, 1))
    st(0x1a5ad0, 4, pick(0xffffffff, 0xffffffff, 3, 0))
    st(0x1a5adc, 4, pick(0x16d, 0x16e, 0x174, 0))
    st(0xc5400, 4, pick(0, 8, r.getrandbits(32)))
    if aim:
        # the edges the random cases miss
        op = r.choice(['gravity', 'gravity', 'level', 'ride', 'speed', 'speed'])
        if op == 'gravity':
            water = r.randrange(-0x400, 0x400)
            st(0x12de00, 4, pick(water, 10000))
            st(cam + 0xb, 4, pick(water + 0x33, water + 0x32, water + 0x100))
            fl = e.u32(cam + 0xb) - 0x50
            st(0x195c74, 4, pick(fl, fl, fl - 1, fl + 1) & 0xffffffff)
            st(0x195ab8, 4, pick(-0x100, -1, 0x7fffff, 0x40000000, r.getrandbits(32)))
            st(0x195ab0, 4, pick(55, 100, 99, 1))
            st(0x1940db, 1, pick(0, 0x20))
            st(body + 0x89, 1, pick(0, 0))
        elif op == 'level':
            st(veh + 5, 2, pick(0x7f7, 0x7f8, 0x3f8, 8, 7))
        elif op == 'ride':
            fs = r.randrange(4, 0x200)
            st(0x195f4e, 2, fs)
            st(body + 0x40, 2, pick(0x200, 0x600))
        else:
            st(0x12ac04, 2, pick(0xfff0, 0x8000, 0xffff, r.randrange(0x140)))
            st(0x12ac00, 1, pick(0, 1))
            st(0x1a5af4, 4, pick(0x40, 0xffffffc0, r.getrandbits(32)))
            st(0x1a5b32, 2, pick(0xffff, 1))
    if walk:
        op = 'frame'
        codes = r.sample(range(2, 0x58), len(MOVES))
        for a, k in zip(MOVES, codes):
            st(0x195eb0 + a, 1, k)
            st(0x142308 + k, 1, 0)
            st(0x190484 + k, 1, 0)
        for a, k in zip(MOVES, codes):
            if r.random() < (0.5 if a in (0, 2, 4) else 0.12):
                st(0x142308 + k, 1, 1)
                if r.random() < 0.3:
                    st(0x190484 + k, 1, 1)
        st(0x195db8, 4, pick(0, 0, 0, 0, 1, 2))
        st(0x196277, 1, pick(1, 1, 1, 0))
        st(0x196272, 1, pick(0, 0, 0, 0, 1))
        st(0x196274, 1, pick(0, 0, 0, 1))
        st(0x1940d4, 1, pick(0, 0, 0, 0x24, 4))
        st(0x1940da, 1, pick(0, 0, 0, 0x40))
        st(0x1940d5, 1, pick(0, 0, 0, 2))
        st(0x195e7b, 1, pick(0, 0x80, 0x10, r.randrange(256)))
        st(0x195e7f, 1, pick(0, 0, 1))
        st(0x196279, 1, pick(0, 1, 2, 3))
        st(0x195f64, 2, pick(0, 1, 3, 0xfffd, 0xfffe, r.randrange(0x10000)))
        st(0x195f66, 2, pick(0, 3, 0xfffd, r.randrange(0x10000)))
        st(0x1959b8, 4, pick(0, 0x100, 0xffffff00, r.randrange(-0x300, 0x300)))
        st(0x1959bc, 4, pick(0, 0x200, 0xfffffe00, r.randrange(-0x300, 0x300)))
        st(0x187ca4, 4, pick(0, 0x14, 0x50, -0x10, r.randrange(0x100)))
        st(0x195cb8, 4, pick(0, 0, cam))
        st(0x195c70, 4, pick(0, 0, cam))
        st(0x195f5a, 2, pick(0, 10000, r.randrange(0x10000)))
        st(0x1a5ae4, 4, pick(0, e.u32(0x46c), (e.u32(0x46c) - 0xe) & 0xffffffff, (e.u32(0x46c) - 0xf) & 0xffffffff))
        st(0x195bf4, 4, pick(0, 0x1000, r.getrandbits(32)))
        st(0x1a5b00, 4, pick(0, e.u32(0x195bf4), (e.u32(0x195bf4) - 1) & 0xffffffff, (e.u32(0x195bf4) - 2) & 0xffffffff))
        st(body + 0x109, 2, pick(0, 0x32, 0x64, 0xfff6))
        st(body + 0x43, 1, pick(0, 6))
        st(body + 0x8b, 1, pick(0, 1, 2, 3))
        st(0x195a8c, 4, pick(0, 0x1800, 0x2000, r.randrange(0x4000)))
        st(0x195bec, 4, pick(0x3e0100, 0x3e0100))
        st(0x3e0104, 2, pick(0, 2))
        st(0x1789fa, 1, pick(1, 2, 3))
        st(0x196d60, 4, pick(0, 0x400, r.randrange(-0x800, 0x800)))
        st(0x1a5ad0, 4, 0xffffffff)
        answers.clear()
        answers.extend([pick(0, 0, 0, 0, 1), r.randrange(9), pick(0, 0x6b, r.randrange(0x140)),
                        pick(0, 0x30, r.randrange(0xc8))])
        if walk_aim:
            op = 'frameb' if THROUGH[0] else 'framea'
            ticks, mins = e.u32(0x46c), e.u32(0x195bf4)
            st(0x196d64, 2, pick(2, 2, 3, 0x12, 6))
            st(0x1a5b30, 2, pick(0, 0, 0, 1))
            st(0x1a5ae4, 4, pick((ticks - 0xe) & 0xffffffff, (ticks - 0xf) & 0xffffffff, ticks))
            st(0x1a5b00, 4, pick((mins - 1) & 0xffffffff, (mins - 2) & 0xffffffff))
            st(body + 0x89, 1, pick(0, 0, 0, 1, 8))
            st(body + 0x40, 2, pick(0, 0, 0, 0x200))
            st(body + 0x109, 2, pick(0x5f, 0x60, 0x32, 0, 0x64))
            st(0x1940db, 1, pick(0, 0x20, 0, 4))
            st(0x1940d7, 1, pick(0xff, 0x10, 0x20, 0))
            st(0x1940d6, 1, pick(0, 0x40))
            st(0x19628e, 1, pick(0, 1))
            st(0x195cd4, 4, pick(0, 0x3e0220))
            st(0x1a5af4, 4, pick(0, 0x40, 0xffffffc0))
            st(0x196277, 1, pick(1, 1, 0))
            st(0x19627d, 1, pick(0, 0, 1))
            st(0x12ac00, 1, pick(3, 3, 2, 0, 1))
            st(0x196279, 1, pick(1, 0, 2, 3))
            st(0x195e7a, 1, pick(0, 1, 2))
            st(0x195e7f, 1, pick(0, 0, 1))
            st(0x195f64, 2, pick(2, 3, 0xfffe, 0xfffd, 0))
            st(0x195ab0, 4, pick(55, 100, 1))
            fl = (e.u32(cam + 0xb) - 0x64) & 0xffffffff
            st(0x195c74, 4, pick(fl, (fl - 1) & 0xffffffff, (fl + 0x1) & 0xffffffff, (fl + 0x1d) & 0xffffffff))
            water = (e.u32(cam + 0xb) - pick(0x32, 0x33, 0x4c, 0x4d, 0x100)) & 0xffffffff
            st(0x12de00, 4, pick(water, water, 10000))
            st(0x196d60, 4, pick((e.u32(cam + 0xb) + 0x400) & 0xffffffff, (e.u32(cam + 0xb) + 0x401) & 0xffffffff))
            f = pick(0x11800, 0x11801, 0x14000, 0x13fff, 0x16800, 0x30000, 0xffffff00, 0)
            st(0x195ab8, 4, f)
            st(0x3e0200, 4, 0x6c6c6157)
            st(0x3e0220, 4, 0x726f6f44)
            pitch = pick(0xff00, 0xfeff, 0x100, 0x101, 0xfeff)
            st(cam + 1, 2, pitch)
            st(0x3e021d, 1, 0x41)
            st(0x195f66, 2, pick(0, 0, 1))
            fl2 = (e.u32(cam + 0xb) - 0x63) & 0xffffffff
            if r.random() < 0.3:
                st(0x195c74, 4, fl2)
            v = pick(1, 2, 0xfa, 0xfb, 0x12, 5, 4)
            answers.extend([v] * 12)
        else:
            answers.extend(pick(0, 0, 0, 1, 2, 4, 5, 0xa, 0x10, 0xfb, 0x100, r.getrandbits(32)) for _ in range(12))
        if REAL[0]:
            op = 'framec'
        if extra:
            extra(st, cam, body)
        ans = ' '.join('%x' % a for a in answers)
        args = []
        addr = 0x81425
        calls.clear()
        try:
            res = '%x' % e.call(addr, budget=40_000_000)
        except emu.GameExit:
            res = 'exit'
        except emu.Fault:
            res = 'fault'
        except emu.Hang:
            res = 'hang'
        if dry:
            return res
        tail = ' | %x' % e.u32(0x12ac04) if op == 'framec' else ''   # the cursor (XnGine's)
        print('%d %s | %s | %s | %s | %s | %s %s | %s | %x%s' % (
            n, op, objs, ' '.join(w), '-', ans or '-', res,
            ' ; '.join(calls) or '-', pw.digests(), e.u32(0xc5400), tail))
        return
    answers.clear()
    answers.extend(pick(0, 0, 1, 2, 0xa, r.getrandbits(32)) for _ in range(3))
    ans = ' '.join('%x' % a for a in answers)
    args = []
    if op == 'step':
        args = [pick(0, 0, 1, 5, 10, 0x50, 0x100, r.randrange(0x400), 0xffffffff)]
        addr = 0x820af
    elif op == 'rise':
        args = [pick(0, 1, -1 & 0xffffffff, 0x20, r.getrandbits(32))]
        addr = 0x8227a
    elif op == 'gravity':
        args = [cam, pick(body, body, body, cam)]
        addr = 0x80cf9
    elif op == 'lean':
        args = [pick(0, 1, -1 & 0xffffffff, 8, -8 & 0xffffffff, 0x20, -0x20 & 0xffffffff, r.getrandbits(32))]
        addr = 0x80ea4
    elif op == 'level':
        addr = 0x80f2f
    elif op == 'ride':
        fs = e.u16(0x195f4e)
        fs = fs - 0x10000 if fs >= 0x8000 else fs
        edge = (fs - (fs >> 2)) & 0xffffffff
        args = [pick(0, 0, 1, 0x3c, 0x50, 0x100, r.randrange(0x200), edge, edge + 1)]
        addr = 0x82376
    elif op == 'steer':
        args = [r.randrange(9)]
        addr = 0xcae00
    else:
        args = [e.u16(0x195f4e), r.randrange(9), pick(0, 0x6b, r.randrange(0x140)), pick(0, 0x30, r.randrange(0xc8))]
        addr = 0x81ef4
    calls.clear()
    try:
        res = '%x' % e.call(addr, **dict(zip(('eax', 'edx', 'ebx', 'ecx'), args)), budget=20_000_000)
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    print('%d %s | %s | %s | %s | %s | %s %s | %s | %x' % (
        n, op, objs, ' '.join(w), ' '.join('%x' % a for a in args) or '-', ans or '-', res,
        ' ; '.join(calls) or '-', pw.digests(), e.u32(0xc5400)))


for n in range(count):
    case(n, r)
# the aimed block: its own stream, after the random cases
seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
ra = random.Random(seed * 1000 + 1)
for k in range(400):
    case(count + k, ra, aim=True)
# the walking frame 81425: its own stream, after the aimed block
rw = random.Random(seed * 1000 + 2)
for k in range(1200):
    case(count + 400 + k, rw, walk=True)
# the aimed frames: their own stream (climbing, jumping, swimming, the
# fall's damage, the met objects' names, the mouse-look edges)
NAMES[0] = True
rv = random.Random(seed * 1000 + 3)
for k in range(1200):
    case(count + 1600 + k, rv, walk=True, walk_aim=True)
# the edge frames (movement-2): their own stream. Each case is drawn from its
# own seed, run once dry with probes at 81425's compares, and printed when
# it lands on the edge it aims at (else its last attempt). The climbing
# rolls and the splash are the frame's first rand() draws, so the planted
# seed [1889F0] decides them: found by search.
from unicorn import UC_HOOK_CODE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EDX, UC_X86_REG_EBP  # noqa: E402

PROBE = {}


def _probe(uc, addr, size, data):
    rd = lambda a: int.from_bytes(uc.mem_read(a, 4), 'little')  # noqa: E731
    eax, edx, ebp = uc.reg_read(UC_X86_REG_EAX), uc.reg_read(UC_X86_REG_EDX), uc.reg_read(UC_X86_REG_EBP)
    if addr == 0x818a5:
        PROBE['r1'] = eax
    elif addr == 0x818bb:
        PROBE['r2'] = (eax, rd(ebp - 0x20))
    elif addr == 0x81ad6:
        PROBE['held'] = (edx, rd(rd(0x195aa4) + 0xb))
    elif addr == 0x81b45:
        PROBE['wt'] = eax
    elif addr == 0x81a19:
        PROBE['boots'] = 1
    elif addr == 0x81ca3:
        # y - 63h against the floor, and whether the rise moved y off y0
        # ([ebp-2Ch]): at the edge the mutant puts y back to y0
        PROBE['fl'] = (eax, rd(0x195c74), (eax + 0x63) & 0xffffffff != rd(ebp - 0x2c))
    elif addr == 0x81ece:
        PROBE['sp'] = eax


for a in (0x818a5, 0x818bb, 0x81ad6, 0x81b45, 0x81a19, 0x81ca3, 0x81ece):
    e.uc.hook_add(UC_HOOK_CODE, _probe, begin=a, end=a)
e.uc.ctl_flush_tb()


def draws(s, k):
    out = []
    for _ in range(k):
        s = (s * 0x41C64E6D + 0x3039) & 0xffffffff
        out.append((s >> 16) & 0x7fff)
    return out


def seed_for(rr, ok):
    while True:
        s = rr.getrandbits(32)
        if ok(draws(s, 2)):
            return s


def key(st, action, down):
    st(0x142308 + e.u8(0x195eb0 + action), 1, 1 if down else 0)


def setup(target, rr, s32):
    """The overrides for one aimed frame (applied after the frame's draws)."""
    def extra(st, cam, body):
        y = e.u32(cam + 0xb)
        st(0x195db8, 4, 0)
        st(0x196272, 1, 0)
        st(0x1940da, 1, 0)
        st(0x1940d5, 1, 0)
        st(0x1a5b30, 2, 0)
        key(st, 0x16, False)
        st(body + 0x40, 2, 0)
        st(body + 0x89, 1, 0)
        answers[0] = 0
        if target in ('r1', 'r2', 'r2b', 'r1e', 'r2c'):
            st(0x1a5ae4, 4, (e.u32(0x46c) - 0xf) & 0xffffffff)
            st(0x1a5b00, 4, (e.u32(0x195bf4) - 2) & 0xffffffff)
            st(body + 0x8b, 1, rr.choice([0, 1]))
            st(body + 0x109, 2, 0x32)
            st(body + 0x43, 1, 6 if target in ('r2b', 'r2c') else 0)
            st(0x12de00, 4, 10000)
            answers[4:] = [2] * 12
            if target == 'r1':
                s = seed_for(rr, lambda d: 1 + d[0] % 100 == 0x60)
            elif target == 'r2':
                s = seed_for(rr, lambda d: 1 + d[0] % 100 > 0x5f and 1 + d[1] % 100 == 0x32)
            elif target == 'r2b':
                s = seed_for(rr, lambda d: 1 + d[0] % 100 > 0x5f and 1 + d[1] % 100 == 0x32 + 0x1f)
            elif target == 'r1e':
                s = seed_for(rr, lambda d: 1 + d[0] % 100 == 0x5f)
            else:
                s = seed_for(rr, lambda d: 1 + d[0] % 100 > 0x5f and 1 + d[1] % 100 == 0x32 + 0x1e)
            st(0x1889f0, 4, s)
        elif target in ('held', 'wt'):
            st(0x19627d, 1, 1)
            st(0x12de00, 4, (y - 0x100) & 0xffffffff)
            st(0x195c74, 4, (y - 0x200) & 0xffffffff)
            st(0x1789fa, 1, 1)
            st(0x196d60, 4, (y + 0x400) & 0xffffffff)
            key(st, 6, target == 'held')
            key(st, 7, False)
            st(body + 0x8b, 1, 0)
            if target == 'wt':
                answers[4:] = [0xfa] * 12
            else:
                answers[4:] = [rr.choice([0, 2, 4])] * 12
        elif target in ('boots', 'fl'):
            key(st, 8, True)
            st(0x196277, 1, 1)
            st(body + 0x8b, 1, rr.choice([0, 1]))
            st(0x3e0104, 2, 2)
            st(0x195ab8, 4, 0)
            st(0x12de00, 4, 10000)
            base = rr.choice([0x2000, 0x1800, -0x2000, -0x1800]) if target == 'boots' else rr.choice([-0x2000, -0x1800, -0x3000])
            st(0x195a8c, 4, base & 0xffffffff)
            answers[4:] = [rr.choice([0, 4])] * 12
            if target == 'fl' and s32 is not None:
                st(0x195c74, 4, s32)
        else:  # 'sp': the splash's rand() at exactly 100
            st(0x12de00, 4, (y - 0x100) & 0xffffffff)
            st(0x1a5ae4, 4, e.u32(0x46c))
            answers[4:] = [rr.choice([0, 4])] * 12
            st(0x1889f0, 4, seed_for(rr, lambda d: d[0] == 100))
    return extra


def landed(target):
    p = PROBE
    if target == 'r1':
        return p.get('r1') == 0x60
    if target == 'r1e':
        return p.get('r1') == 0x5f
    if target in ('r2', 'r2b', 'r2c'):
        v = p.get('r2')
        return v is not None and (v[0] == v[1] if target != 'r2b' else v[0] == v[1] + 1)
    if target == 'held':
        v = p.get('held')
        return v is not None and v[0] == v[1]
    if target == 'wt':
        return p.get('wt') == 0xfa
    if target == 'boots':
        return p.get('boots') == 1 and e.u32(0x195ab8) != 0
    if target == 'fl':
        v = p.get('fl')
        return v is not None and v[0] == v[1] and v[2]
    return p.get('sp') == 100


THROUGH[0] = True
TARGETS = ['r1', 'r2', 'r2b', 'held', 'wt', 'boots', 'fl', 'sp']
EDGE = 160
for k in range(EDGE):
    target = TARGETS[k % len(TARGETS)]
    n = count + 2800 + k
    for j in range(80):
        base_seed = (seed * 1000 + 4) * 100000 + k * 100 + j
        fl = None
        good = False
        for _ in range(3 if target == 'fl' else 1):
            PROBE.clear()
            r = random.Random(base_seed)
            case(n, random.Random(base_seed + 1), walk=True, walk_aim=True,
                 extra=setup(target, random.Random(base_seed + 2), fl), dry=True)
            good = landed(target)
            if good or target != 'fl' or 'fl' not in PROBE:
                break
            fl = PROBE['fl'][0]
        if good:
            break
    r = random.Random(base_seed)
    case(n, random.Random(base_seed + 1), walk=True, walk_aim=True,
         extra=setup(target, random.Random(base_seed + 2), fl))
    print('edge %s %s' % (target, 'landed' if good else 'missed'), file=sys.stderr)
# the steering frames (movement-2): their own stream; 81343, 804C8 and 80A72
# run for real (op framec): the regions' edges with the cursor on and
# beside them, the cursor list walked, the arrow's modes, clicks with and
# without a hit or a held spell, and the key's click at the view's centre.
THROUGH[0] = False
REAL[0] = True



def steering(rr, middle=False):
    def extra(st, cam, body):
        def pk(*v):
            return rr.choice(v)
        b = [pk(0x30, 0x40, 0), pk(0x8c, 0x90, 0x30), pk(0x6b, 0x50, 0), pk(0xd4, 0xe0, 0x6b)]
        for a, v in zip((0x1a5b1c, 0x1a5b1e, 0x1a5b20, 0x1a5b22), b):
            st(a, 2, v)
        st(0x142940, 2, pk(0, 0x10, 0xfff0, rr.randrange(0x10000)))
        st(0x142944, 2, pk(0, 0x10, 0xfff0, rr.randrange(0x10000)))
        st(0x12ac04, 2, pk(b[2] - 1, b[2], b[3] - 1, b[3], rr.randrange(0x140), 0xfffa, 0x8000))
        st(0x12ac06, 2, pk(b[0] - 1, b[0], b[1] - 1, b[1], rr.randrange(0xc8), 0xfffa, 0x8000))
        # the cursor pictures: nine records (+4 w, +6 h, +0Ah the data's size)
        p = 0x3e0400
        st(0x1a5b18, 4, p)
        for _ in range(9):
            sz = pk(0, 1, 0x10, 0x64, rr.randrange(0x80))
            st(p + 4, 2, rr.randrange(0x40))
            st(p + 6, 2, rr.randrange(0x40))
            st(p + 0xa, 2, sz)
            p += sz + 0xc
        st(0x195be4, 4, pk(0x3e0700, rr.getrandbits(32)))
        st(0x1940d5, 1, pk(0, 0, 0, 4, 6))
        st(0x196272, 1, pk(0, 0, 0, 0, 1))
        st(0x1940d4, 1, pk(0, 0, 0, 4, 0x24))
        st(0x195e7a, 1, pk(0, 0, 1, 2))
        st(0x195e7f, 1, pk(0, 1))
        st(0x195f64, 2, pk(0, 3, 0xfffd))
        st(0x195f66, 2, pk(0, 2, 0xfffe))
        # the clicks: on, the buttons pressed anew or held, the key's click
        st(0x187ca8, 1, pk(1, 1, 1, 0))
        st(0x12ac00, 1, pk(0, 1, 2, 3, 3))
        st(0x196279, 1, pk(0, 0, 1, 2))
        st(0x1940d6, 1, pk(0, 0, 0x40))
        key(st, 0x12, rr.random() < 0.3)
        key(st, 0x16, False)
        st(0xcea30, 2, pk(0xa0, 0x9f, rr.randrange(0x10000)))
        st(0xcea34, 2, pk(0x64, 0x50, rr.randrange(0x10000)))
        st(0x195b40, 4, pk(0, 0, 0x3e0500))
        st(0x3e0310, 4, pk(0, 1, 3, 2, rr.getrandbits(32)))
        st(0x3e0314, 4, pk(0, 0x3e0600, rr.getrandbits(32)))
        st(0x195db8, 4, 0)
        st(0x1940da, 1, 0)
        answers[:] = [0] + [rr.choice([0, 1, 2, 4])] * 12
        if middle:
            # the middle region (steer's click with button 1), mouse-look on
            # and off, clicks on as other values, the key's click
            for a, v in zip((0x1a5b1c, 0x1a5b1e, 0x1a5b20, 0x1a5b22), (0x30, 0x8c, 0x6b, 0xd4)):
                st(a, 2, v)
            st(0x12ac04, 2, pk(0x80, 0x6b, 0xd3))
            st(0x12ac06, 2, pk(0x60, 0x30, 0x8b))
            st(0x12ac00, 1, pk(1, 1, 3))
            st(0x195e7a, 1, pk(1, 1, 0))
            st(0x195e7f, 1, pk(0, 0, 1))
            st(0x196272, 1, 0)
            st(0x1940d5, 1, 0)
            st(0x1940d4, 1, 0)
            st(0x187ca8, 1, pk(1, 2, 0x80, 0xff, 0))
            st(0x196277, 1, 1)
            st(body + 0x89, 1, 0)
            st(0x1a5b32, 2, 0xffff)
            key(st, 0x12, rr.random() < 0.4)
    return extra


STEER = 200
for k in range(STEER):
    base_seed = (seed * 1000 + 5) * 100000 + k
    r = random.Random(base_seed)
    case(count + 2800 + EDGE + k, random.Random(base_seed + 1), walk=True, extra=steering(random.Random(base_seed + 2)))
# the steering frames' aimed part: its own stream
STEER2 = 80
for k in range(STEER2):
    base_seed = (seed * 1000 + 6) * 100000 + k
    r = random.Random(base_seed)
    case(count + 2800 + EDGE + STEER + k, random.Random(base_seed + 1), walk=True,
         extra=steering(random.Random(base_seed + 2), middle=True))
# 8036E (the steering regions from the view's size): its own stream
REAL[0] = False
rg = random.Random(seed * 1000 + 7)
for k in range(100):
    pw.restore()
    w = []
    world = pw.world()          # the objects every line makes (as tests/walk.rs)
    pw.player()
    e.w32(CAMERA, pw.child(world, 0x47))
    e.w32(VEHICLE, pw.child(world, 0x47))

    def st(a, width, v):
        v &= (1 << (8 * width)) - 1
        e.write(a, v.to_bytes(width, 'little'))
        w.append('%x:%d:%x' % (a, width, v))
    for a in (0x1789fd, 0x1789ff):
        st(a, 2, rg.choice([0x140, 0xc8, 0x92, 0, 1, 2, 3, 5, 0xfffd, 0xfffe, 0x8000, 0x7fff, rg.randrange(0x10000)]))
    for a in (0x142940, 0x142944):
        st(a, 2, rg.choice([0, 0x10, 0xfff0, 0x7fff, 0x8000, rg.randrange(0x10000)]))
    calls.clear()
    try:
        res = '%x' % e.call(0x8036e, budget=1_000_000)
    except emu.Fault:
        res = 'fault'
    print('%d regions | - | %s | - | - | %s %s | %s | %x' % (
        count + 2800 + EDGE + STEER + STEER2 + k, ' '.join(w), res, ' ; '.join(calls) or '-', pw.digests(), e.u32(0xc5400)))
# 824C1 (climbing ends) called itself: its own stream, after the regions
CLIMB[0] = True
NAMES[0] = False            # 234EB's answer only answers here
rc =random.Random(seed * 1000 + 8)
for k in range(150):
    pw.restore()
    w = []
    world = pw.world()
    pw.player()
    cam = pw.child(world, 0x47)
    e.w32(CAMERA, cam)
    e.w32(VEHICLE, pw.child(world, 0x47))

    def st(a, width, v):
        v &= (1 << (8 * width)) - 1
        e.write(a, v.to_bytes(width, 'little'))
        w.append('%x:%d:%x' % (a, width, v))
    for off in (7, 0xb, 0xf):
        st(cam + off, 4, rc.choice([0, 0x4000, 0x1f3c000, 1, 0x7fffffff, 0x80000000, 0xffffffff,
                                    rc.randrange(0x4000, 0x1f3c000), rc.getrandbits(32)]))
    for off in (1, 3, 5):
        st(cam + off, 2, rc.choice([0, 0x200, 0x400, 0x7ff, 0x800, 0xfff8, rc.randrange(0x10000)]))
    st(0x1a5b08, 4, rc.choice([0, 0, 0x200, 0x400, 0x600, 0x7ff, 0xfffffe00, rc.getrandbits(32)]))
    for a in (0x1a5a64, 0x1a5a60):
        st(a, 4, rc.choice([0, 0x1f, 0x10, 0xffffffe1, rc.randrange(0x20), rc.getrandbits(32)]))
    st(0x1940db, 1, rc.choice([0, 4, 0x20, 0x24, 0xdb, 0xff, rc.randrange(256)]))
    st(0x196d64, 1, rc.choice([0, 4, 0xfb, rc.randrange(256)]))
    answers.clear()
    answers.append(rc.choice([0, 1, 2, 0x10, 0x11, rc.getrandbits(32)]))
    ans = '%x' % answers[0]
    calls.clear()
    try:
        res = '%x' % e.call(0x824c1, budget=1_000_000)
    except emu.Fault:
        res = 'fault'
    print('%d climbend | - | %s | - | %s | %s %s | %s | %x' % (
        count + 2800 + EDGE + STEER + STEER2 + 100 + k, ' '.join(w), ans, res, ' ; '.join(calls) or '-',
        pw.digests(), e.u32(0xc5400)))
# the climbing rolls' other edges (fin-G): roll 1 exactly 5Fh, and with
# kind 6 roll 2 exactly the skill + 1Eh: their own stream, after 824C1's
CLIMB[0] = False
NAMES[0] = True
THROUGH[0] = True
EDGE2 = 40
for k in range(EDGE2):
    target = ['r1e', 'r2c'][k % 2]
    n = count + 2800 + EDGE + STEER + STEER2 + 100 + 150 + k
    for j in range(80):
        base_seed = (seed * 1000 + 9) * 100000 + k * 100 + j
        PROBE.clear()
        r = random.Random(base_seed)
        case(n, random.Random(base_seed + 1), walk=True, walk_aim=True,
             extra=setup(target, random.Random(base_seed + 2), None), dry=True)
        good = landed(target)
        if good:
            break
    r = random.Random(base_seed)
    case(n, random.Random(base_seed + 1), walk=True, walk_aim=True,
         extra=setup(target, random.Random(base_seed + 2), None))
    print('edge %s %s' % (target, 'landed' if good else 'missed'), file=sys.stderr)
