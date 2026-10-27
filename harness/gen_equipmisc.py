"""What equip.c and inven.c had left (src/equipmisc.rs,
tests/equipmisc.rs), on a pool-backed world (harness/poolworld.py)
restored per case: the guild shops' stock 5F1BD / 5F401 and the
ingredient 61326, a container's random item 60100, the map shop 61398,
the paintings 5F5E7 / 5F50B, the inventory's pictures 92349 / 92476,
the transport menu 98651 with its buttons 98941, the ship 98A15 and
98B20, and 77960's dungeon placer 777B8 with 77639, 773BE and 76F3D.

Run for real: 8DCE3, 8EB88, 5E540 / 5E450 (the magic item, artifact and
book makers 60430, 6077F, 5F75B stubbed: MAG, ART, BOOK), 614A9, rand,
7D6AE, the checker's site and sprintf, 9D39E, C7FD9 / C7FF4, 9A915,
8E767, 8E3F7, 76E98 with C808D.

Stubbed and logged ("tag regs..." hex): the file loads 6CB53 (L: a
picture made at the case's next picture slot, its address answered),
6CD6E (O, handle 7), A006E (S), A00CB (R: the case's 28h-byte record
written into the buffer), 9DEA7 (C), A0024 (F), 144F68 (P with its stack
argument), 3F09F (B), 7CBA1 (M), 876AD (E), 9A6D0 (J), 82487 (H),
8059B (D), 12B136 (K: the case's next mouse state written), CDD81 (V:
the FRAMES-th stops the run, a bound line), 23C72 (G: the case's next
answer), 2257C (W: the move's words but +1Ch, and the case's next
flags into [196D64]); 76E98's argument's +3 word is logged (Y) on each
call, as 77639's stand-in object holds it from the stack.

Line: case op args | setup writes | script | result | calls | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402
from poolworld import PoolWorld  # noqa: E402
import bound  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500

FRAMES = 6
PICS = 0x3A0000
REC = 0x3B0000
DUNG = 0x3B1000
calls = []
script = {'pics': [], 'rec': b'', 'mouse': [], 'sight': [], 'flags': [], 'frames': 0}

for a, tag in ((0x60430, 'MAG'), (0x6077f, 'ART'), (0x5f75b, 'BOOK')):
    e.record(a, tag, calls, regs=('eax', 'edx'))
e.fatal_box('X', calls, regs=())
# 61326's re-roll: the port gives up after 1000h (per call)
bound.count(e, 0x61355, 0x1000, reset_at=0x61326)


def rec(addr, tag, regs, ret=None, extra=None):
    def fn(m):
        parts = [tag] + ['%x' % m.reg(x) for x in regs]
        if extra:
            parts += extra(m)
        v = ret(m) if ret else None
        if v is not None:
            parts.append('%x' % v)
            m.set_reg('eax', v)
        calls.append(' '.join(parts))
    e.stub(addr, fn)


def load(m):
    p = script['pics'].pop(0) if script['pics'] else 0
    return p


def read_rec(m):
    buf, n = m.reg('edx'), m.reg('ebx')
    m.write(buf, script['rec'][:n])
    return n


def mouse(m):
    st = script['mouse'].pop(0) if script['mouse'] else (0, 0, 0)
    m.w8(0x12ac00, st[0])
    m.w16(0x12ac04, st[1] & 0xFFFF)
    m.w16(0x12ac06, st[2] & 0xFFFF)


def frame(m):
    script['frames'] += 1
    if script['frames'] >= FRAMES:
        e.bounded = 'cdd81'
        m.uc.emu_stop()


def sight(m):
    return script['sight'].pop(0) if script['sight'] else 0


def move(m):
    mv = m.reg('ebx')
    words = [m.u32(mv + k) for k in (0, 4, 8, 0xC, 0x10, 0x14, 0x18, 0x20, 0x24, 0x28)]
    f = script['flags'].pop(0) if script['flags'] else 0
    m.w16(0x196d64, f)
    # (as the real routine does) the two values 76F3D puts back after
    m.w8(0x196277, m.u8(0x196277) ^ 0x55)
    m.w32(0x195c74, (m.u32(0x195c74) + 1) & 0xFFFFFFFF)
    return ['%x' % w for w in words] + ['%x' % f]


rec(0x6cb53, 'L', ('eax', 'edx'), ret=load)
rec(0x6cd6e, 'O', ('eax',), ret=lambda m: 7)
rec(0xa006e, 'S', ('eax', 'edx', 'ebx'), ret=lambda m: 0)
rec(0xa00cb, 'R', ('eax', 'edx', 'ebx'), ret=read_rec)
rec(0x9dea7, 'C', ('eax',), ret=lambda m: 0)
rec(0xa0024, 'F', ('eax', 'edx', 'ebx'))
rec(0x144f68, 'P', ('eax', 'edx', 'ebx', 'ecx'), extra=lambda m: ['%x' % m.stack_arg(0)])
rec(0x3f09f, 'B', ('eax', 'edx'))
rec(0x7cba1, 'M', ('eax',))
rec(0x876ad, 'E', ('eax', 'edx', 'ebx', 'ecx'))
rec(0x9a6d0, 'J', ('eax', 'edx'))
rec(0x82487, 'H', ())
rec(0x8059b, 'D', ('eax',))
rec(0x12b136, 'K', (), extra=lambda m: [mouse(m) or ''][:0])
rec(0xcdd81, 'V', ('eax',), extra=lambda m: [frame(m) or ''][:0])
rec(0x23c72, 'G', ('eax',), ret=sight,
    extra=lambda m: ['stack %x %x %x' % tuple(m.u32(m.reg('edx') + k) for k in (7, 0xb, 0xf))
                     if m.reg('edx') >= 0x3e0000 else '%x' % m.reg('edx')])
rec(0x2257c, 'W', ('eax', 'edx', 'ecx'), extra=move)


def seen(m):
    calls.append('Y %x' % m.u16(m.reg('eax') + 3))


e.uc.hook_add(UC_HOOK_CODE, lambda uc, a, s, _: seen(e), begin=0x76e98, end=0x76e98)

OPS = ['guild', 'recharge', 'ingredient', 'content', 'maps', 'painting', 'show', 'invload', 'invfree',
       'choose', 'ship', 'onship', 'menu', 'dungeon', 'row', 'crowded', 'fits']


def case(n, op, aim=None, variant=None):
    pw.restore()
    calls.clear()
    writes = []

    def w(a, size, v):
        v &= (1 << (8 * size)) - 1
        writes.append('%x:%d:%x' % (a, size, v))
        e.write(a, v.to_bytes(size, 'little'))

    def child(parent, size):
        c = pw.child(parent, size)
        writes.append('c:%x:%x:%x' % (parent, size, c))
        return c

    def item(parent, g, k):
        c = pw.item(parent, g, k)
        writes.append('i:%x:%x:%x:%x' % (parent, g, k, c))
        return c

    pw.player()
    player = e.u32(0x195aa0)
    world = pw.world()
    w(world + 0x1f, 4, r.choice([5, 9, 0x3e0, 0x3e1, 0x3e8, 0x3e7, 0x2a]) << 16 | r.randrange(0x10000))
    cam = child(world, 0x60)
    w(0x195aa4, 4, cam)
    for k in (7, 0xb, 0xf):
        w(cam + k, 4, r.choice([r.getrandbits(32), r.randrange(0x20000), -r.randrange(0x2000) & 0xffffffff]))
    w(cam + 3, 2, r.randrange(0x800))
    w(0x195a9c, 4, DUNG)
    w(DUNG + 0x19, 1, r.choice([0, 1, 2, 3, 5, 10, 0x1f, 0xff, r.randrange(0x100)]))
    w(0x1789fa, 1, r.choice([1, 1, 1, 2, 3, 0]))
    w(emu.RAND_SEED, 4, r.getrandbits(32))
    w(0x1940d7, 1, r.choice([0, 2]))
    script['pics'] = []
    script['mouse'] = []
    script['sight'] = [r.choice([0, 1, 1]) for _ in range(40)]
    script['flags'] = [r.choice([0, 0, 2, 8, 0xa, 1, 4]) for _ in range(40)]
    script['frames'] = 0
    script['rec'] = bytes(r.choice([0xff, r.randrange(0x40), r.randrange(0x40)]) for _ in range(0x28))
    args = []
    def picture(slot, pw_, ph):
        """A picture header (x, y, w, h words) at the slot."""
        a = PICS + slot * 0x1000
        for k, v in enumerate((r.randrange(0x140), r.randrange(0xC8), pw_, ph)):
            w(a + 2 * k, 2, v)
        return a

    if op in ('guild', 'recharge', 'ingredient', 'maps'):
        shelf = child(world, 0x60)
        args = [shelf]
        if op == 'guild':
            args += [r.choice([0, 1, 0x80]), r.choice([0, 1, 7])]
    elif op == 'content':
        o = child(world, 0x60)
        for k in (7, 0xb, 0xf):
            w(o + k, 4, r.getrandbits(32))
        args = [o]
    elif op == 'painting':
        it = item(player, 0x1b, 0)
        w(it + 0x47 + 0x3f, 2, r.getrandbits(16))
        w(0x195c44, 4, REC)
        args = [it + 0x47]
    elif op == 'show':
        w(0x195c44, 4, REC)
        w(0x195dc4, 2, r.choice([r.randrange(0xb4), r.randrange(0x10000)]))
        # the file's pictures: a chain of sizes
        for i in range(9):
            a = REC + 0x100 * i
            for k, v in enumerate((r.randrange(0x140), r.randrange(0xC8), r.choice([0, 1, 0x40, 0x140, 0xffff]),
                                   r.randrange(0xc8), 0, 0x100 - 0xC)):
                w(a + 2 * k, 2, v)
    elif op in ('invload', 'invfree'):
        w(0x195d38, 4, r.choice([0, 0, 1, 2, 7, 0x80000000]))
        script['pics'] = [r.choice([PICS + 0x1000 * i, 0, 0x97979797]) for i in range(12)]
        if op == 'invfree':
            for i, v in enumerate((0x1aa41c, 0x1aa420, 0x1aa424, 0x1aa428, 0x1aa42c, 0x1aa430, 0x1aa434,
                                   0x1aa438, 0x1aa43c, 0x1aa440)):
                w(v, 4, r.choice([0, 0x97979797, PICS + 0x1000 * i, PICS + 0x1000 * i]))
    elif op in ('choose', 'ship', 'onship', 'menu'):
        # the player's transports: a horse (17h/0) and a cart (17h/1) now and then
        for g, k in ((0x17, 0), (0x17, 1)):
            if r.random() < 0.5:
                item(player, g, k)
        pb = e.u32(0x195be0)
        w(pb + 0x41, 1, r.getrandbits(8))
        w(pb + 0x78, 4, r.choice([0, 0x3e00001, 0x3e10002, r.getrandbits(32)]))
        w(0x1940db, 1, r.getrandbits(8))
        w(0x196268, 1, r.getrandbits(8))
        w(0x195a98, 4, player)
        for k in (0x1aa540, 0x1aa544, 0x1aa580):
            w(k, 4, r.getrandbits(32) if r.random() < 0.3 else r.randrange(0x40))
        args = [r.choice([0, 1, 2, 3, 4, 0xffffffff])] if op == 'choose' else []
        if op == 'menu':
            script['pics'] = [picture(0, r.choice([0x40, 0x7a, 0]), r.choice([0x10, 0x30])),
                              picture(1, r.choice([0x7a, 0x20]), 0x30)]
            # mouse states: presses on the buttons' boxes, their edges, elsewhere
            boxes = [(99, 51, 220, 59), (99, 60, 220, 68), (99, 69, 220, 77), (99, 78, 220, 86),
                     (139, 89, 181, 103)]
            for _ in range(FRAMES):
                b = r.choice(boxes)
                x = r.choice([r.randrange(b[0] + 1, b[2]), b[0], b[2], b[0] + 1, b[2] - 1, r.randrange(320)])
                y = r.choice([r.randrange(b[1] + 1, b[3]), b[1], b[3], b[1] + 1, b[3] - 1, r.randrange(200)])
                script['mouse'].append((r.choice([0, 1, 1, 2]), x, y))
    else:
        # the dungeon placers: the camera's block, its map object (kind
        # 3Ch, 9 rows of 64 cells from +47h), kind-12h things about, the ring
        o = child(world, 0x60)
        w(o + 3, 2, r.randrange(0x800))
        block = child(world, 0x200)
        mp = child(block, 0x240)
        w(mp, 1, 0x3c)
        bx, bz = (r.randrange(-0x4000, 0x4000) & 0xffffffff for _ in range(2))
        w(mp + 7, 4, bx)
        w(mp + 0xf, 4, bz)
        dens = r.choice([0, 0.05, 0.3, 1])
        for i in range(0x240):
            w(mp + 0x47 + i, 1, 1 if r.random() < dens else 0)
        w(world + 7, 4, r.randrange(0x10000))
        w(world + 0xf, 4, r.randrange(0x10000))
        w(0x195ce0, 4, r.randrange(0x400))
        w(0x195ce4, 4, r.randrange(0x400))
        # the camera inside the block's cell of the grid, the grid's entry the block
        cx = (bx + r.randrange(0x800)) & 0xffffffff
        cz = (bz + r.randrange(0x800)) & 0xffffffff
        w(cam + 7, 4, cx)
        w(cam + 0xf, 4, cz)
        w(cam + 0xb, 4, r.choice([0, -0x100, -0x250, -0x3ff, 0x80, -r.randrange(0x1000)]) & 0xffffffff)
        wx, wz = e.u32(world + 7), e.u32(world + 0xf)
        dx = ((cx - wx + e.u32(0x195ce0)) & 0xffffffff)
        dz = ((cz - wz + e.u32(0x195ce4)) & 0xffffffff)
        sdx = dx - (1 << 32) if dx >> 31 else dx
        sdz = dz - (1 << 32) if dz >> 31 else dz
        gi = int(sdx / 1024) + (int(sdz / 1024) << 5)
        ga = (0x1940e4 + 4 * gi) & 0xffffffff
        if 0x170000 <= ga < 0x1b0000 and r.random() < 0.9:
            w(ga, 4, block)
        for _ in range(r.choice([0, 1, 3, 6])):
            t = child(world, 0x60)
            w(t, 1, r.choice([0x12, 0x12, 2]))
            for k, base in ((7, cx), (0xb, e.u32(cam + 0xb)), (0xf, cz)):
                w(t + k, 4, (base + r.choice([0, 0x20, 0x3f, 0x40, 0x41, 0x100, -0x30, r.randrange(-0x800, 0x800)]))
                  & 0xffffffff)
        w(0x1a4fb8, 4, r.choice([0, 19, 20, 32, 0x7fffffff]))
        for i in range(0x20):
            for k, base in ((0, cx), (4, 0), (8, cz)):
                w(0x1a4ca0 + 0xc * i + k, 4, (base + r.randrange(-0x1000, 0x1000)) & 0xffffffff)
        lo = r.choice([0, 0x80, 0x100, r.randrange(0x400)])
        hi = lo + r.choice([0x200, 0xb98, 0x800, r.randrange(0x1000), 0])
        if op == 'dungeon':
            args = [o, lo, hi]
        elif op == 'row':
            args = [o, r.choice([0, 1, 2, 7, 8, 9, 0xffffffff]), lo, hi]
        else:
            args = [o]
        w(0x196277, 1, r.getrandbits(8))
        w(0x195c74, 4, r.getrandbits(32))
        w(0x196d64, 2, r.getrandbits(16))
    addr = {'guild': 0x5f1bd, 'recharge': 0x5f401, 'ingredient': 0x61326, 'content': 0x60100, 'maps': 0x61398,
            'painting': 0x5f5e7, 'show': 0x5f50b, 'invload': 0x92349, 'invfree': 0x92476, 'choose': 0x98941,
            'ship': 0x98a15, 'onship': 0x98b20, 'menu': 0x98651, 'dungeon': 0x777b8, 'row': 0x77639,
            'crowded': 0x773be, 'fits': 0x76f3d}[op]
    regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), args))
    if op == 'guild':
        regs = {'eax': args[0], 'edx': 0, 'ebx': args[1], 'ecx': args[2]}
    elif op == 'dungeon':
        regs = {'eax': args[0], 'edx': args[1], 'ebx': args[2]}
    elif op == 'row':
        regs = {'eax': args[0], 'edx': args[1], 'ebx': args[2], 'ecx': args[3]}
    scr = 'sight:%s flags:%s rec:%s mouse:%s pics:%s' % (
        ','.join('%x' % v for v in script['sight']), ','.join('%x' % v for v in script['flags']),
        script['rec'].hex(), ','.join('%x.%x.%x' % s for s in script['mouse']) or '-',
        ','.join('%x' % v for v in script['pics']) or '-')
    if aim is not None and variant is None:
        # the aimed block: a pointer the routine reads put at the top of
        # memory (the read past it faults), or the ingredient table all 0
        TOP = 0x2000000
        if op in ('guild', 'recharge', 'maps'):
            k = aim.choice(['dung', 'dung', 'cam'])
            if k == 'dung':
                w(0x195a9c, 4, TOP - 0x19 - aim.choice([0, 0, 1, 2]))
            else:
                w(0x195aa4, 4, TOP - aim.choice([7, 0xb, 0xf, 0x11]))
        elif op == 'ingredient':
            for i in range(0x2b):
                w(0x187966 + 4 * i, 4, 0)
        elif op == 'show':
            w(0x195c44, 4, TOP - aim.choice([4, 6, 8, 0xa, 0xc, 0x10]))
            w(0x195dc4, 2, aim.choice([0, 8, 1]))
        elif op == 'menu':
            w(0x1789fa, 1, 1)
            script['pics'][0] = TOP - aim.choice([2, 4, 6, 8])
        elif op in ('row', 'dungeon', 'crowded', 'fits'):
            w(0x195aa4, 4, TOP - aim.choice([7, 0xb, 0xf, 0x11]))
        elif op == 'invload':
            w(0x195d38, 4, aim.choice([1, 0x40000000, 0xffffffff]))
    if variant is not None:
        cam = e.u32(0x195aa4)
        cx, cy, cz = (e.u32(cam + k) for k in (7, 0xb, 0xf))

        def dist(x, z):
            return e.call(0xc7fd9, eax=cx, edx=cz, ebx=x, ecx=z)
        if variant == 'saved':
            # the camera's record kept at 195FB1 (37h bytes) and the camera
            for i in range(0x37):
                w(0x195fb1 + i, 1, aim.getrandbits(8))
            for i in range(0x37):
                if i not in range(7, 0x13):
                    w(cam + i, 1, aim.getrandbits(8))
        elif variant == 'near':
            # the object where the camera is (the things about it at 3Fh,
            # 40h, 41h...; some of kind 13h), and one thing 3Fh across and
            # 3 or 4 up (the height's quarter tips it to 40h)
            for k in (7, 0xb, 0xf):
                w(args[0] + k, 4, e.u32(cam + k))
            world = e.u32(0x195ac4)
            t = child(world, 0x60)
            w(t, 1, 0x12)
            w(t + 7, 4, (cx + 0x3f) & 0xffffffff)
            w(t + 0xb, 4, (cy + aim.choice([3, 4, -3, -4])) & 0xffffffff)
            w(t + 0xf, 4, cz)
        elif variant == 'headings':
            for k in (1, 3, 5):
                w(args[0] + k, 2, aim.getrandbits(16))
        elif variant in ('rowtie', 'row7', 'rowpos', 'ringtie'):
            # the map object: the block's first child of kind 3Ch
            mp = next(int(x.split(':')[3], 16) for x in writes if x.startswith('c:') and x.split(':')[2] == '240')
            bx, bz = e.u32(mp + 7), e.u32(mp + 0xf)
            if variant == 'row7':
                for i in range(0x240):
                    w(mp + 0x47 + i, 1, 1 if 7 * 64 <= i < 8 * 64 and aim.random() < 0.5 else 0)
                w(cam + 0xb, 4, aim.choice([0, -0x100, -0x200]) & 0xffffffff)
            elif variant == 'rowpos':
                for i in range(0x240):
                    w(mp + 0x47 + i, 1, 1 if i < 128 and aim.random() < 0.5 else 0)
                w(cam + 0xb, 4, aim.choice([0x80, 0xff, 0x1, 0x7f]))
            elif variant == 'ringtie':
                for i in range(0x240):
                    w(mp + 0x47 + i, 1, 0)
                w(0x1a4fb8, 4, 0x20)
                d = aim.choice([args[1], args[2], args[1] + 1, args[2] - 1])
                for i in range(0x20):
                    w(0x1a4ca0 + 0xc * i, 4, (cx + d) & 0xffffffff)
                    w(0x1a4ca0 + 0xc * i + 8, 4, cz)
            else:
                # lo or hi exactly a marked cell's distance
                row = args[1] if args[1] < 9 else 0
                cells = [i for i in range(0x40) if e.u8(mp + 0x47 + (row << 6) + i)]
                if cells:
                    i = aim.choice(cells)
                    d = dist((((i % 8) << 8) + bx + 0x80) & 0xffffffff, (((i // 8) << 8) + bz + 0x80) & 0xffffffff)
                    if aim.random() < 0.5:
                        args[2] = d
                    else:
                        args[3] = d
                    args[2], args[3] = args[2], args[3]
        if op == 'row':
            regs = {'eax': args[0], 'edx': args[1], 'ebx': args[2], 'ecx': args[3]}
        elif op == 'dungeon':
            regs = {'eax': args[0], 'edx': args[1], 'ebx': args[2]}
    if aim is not None:
        scr = 'sight:%s flags:%s rec:%s mouse:%s pics:%s' % (
            ','.join('%x' % v for v in script['sight']), ','.join('%x' % v for v in script['flags']),
            script['rec'].hex(), ','.join('%x.%x.%x' % s for s in script['mouse']) or '-',
            ','.join('%x' % v for v in script['pics']) or '-')
    try:
        v = e.call(addr, budget=100_000_000, **regs)
        res = 'ok %x' % v
    except emu.Bound:
        res = 'bound'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    ret = res.split()[1] if res.startswith('ok') else ''
    keep_ret = op in ('onship', 'row', 'crowded', 'fits', 'dungeon')
    if res.startswith('ok') and not keep_ret:
        res = 'ok'
    _ = ret
    print('case %x %s %s | %s | %s | %s | %s | %s' % (
        n, op, ' '.join('%x' % a for a in args) or '-', ' '.join(writes), scr, res,
        ' ; '.join(calls) or '-', pw.digests() if res != 'hang' else '-'), flush=True)


for n in range(count):
    case(n, r.choice(OPS))

# Aimed block (its own stream, seed * 1000 + 1): faults at the top of
# memory and the ingredient table's endless re-roll (a bound line).
AIM = 300
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
AIMED = ['guild', 'recharge', 'maps', 'ingredient', 'show', 'menu', 'row', 'dungeon', 'crowded', 'fits', 'invload']
for n in range(count, count + AIM):
    case(n, ra.choice(AIMED), ra)

# Second aimed block (seed * 1000 + 2): ties and states the first draws
# miss: the camera's record at 195FB1, the object where the camera is
# (the things about at 40h), its headings past 7FFFh, a row's lo / hi
# exactly a marked cell's distance, only row 7 marked, the camera just
# above the floor, the ring's points all at lo or hi.
rb = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
VARIANTS = [('ship', 'saved'), ('choose', 'saved'), ('crowded', 'near'), ('fits', 'near'), ('fits', 'headings'),
            ('dungeon', 'near'), ('row', 'rowtie'), ('dungeon', 'row7'), ('dungeon', 'rowpos'), ('dungeon', 'ringtie')]
for n in range(count + AIM, count + 2 * AIM):
    op, v = rb.choice(VARIANTS)
    case(n, op, rb, v)
