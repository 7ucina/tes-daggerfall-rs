"""The player's ongoing effects, the room notice and the footsteps
(src/ongoing.rs, src/ambient.rs; tests/ongoing.rs): 67D4F (the turn's
effects), 680DD (one effect), 80051 (the room notice's countdown), 76B50
(a footstep) and 76DB9 (a step of the trail).

Usage: gen_ongoing.py FALL.EXE [seed] [n]

Lines:
  OP ARGS | pokes | answers | calls | result | state
- OP: minute, effect BLOCK KIND ARG, notice, step, trail.
- pokes: `addr:size:value` (hex) written before the call, in order.
- answers: what 67A1D adds to [1A3AA4], in the order asked.
- calls: what was asked by address (`;` separated) or `-`: 2E914, 60270,
  96F95, 8E3F7, 67A1D, 4B796, 8BD50 (answers NAME), 7CBA1, 69938.
- result: ok, or fault.
- state: the globals (hex), then the digests of the work area and the
  trails."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 2000
TOP = emu.MEM_TOP
BUF = 0x300000
WORK = 0x1800
P, CLIM, ITEMS, PO, CAM, BLDG = BUF, BUF + 0x300, BUF + 0x400, BUF + 0xC00, BUF + 0xD00, BUF + 0xE00
DUN, RECS, WORLD, BLOCK, NAME = BUF + 0xF00, BUF + 0x1000, BUF + 0x1200, BUF + 0x1300, BUF + 0x1400
TRAILS = (0x1A4CA0, 0x1A4FE0)
TEXT = 0x1903A4
# (address, size) of the globals in the state, in order
GLOBALS = [(0x1A3AA8, 4), (0x1A3AA4, 4), (0x195B08, 4), (0x195B44, 4), (0x195AA8, 4), (0x195B84, 4),
           (0x1A59D4, 4), (0x195AF0, 4), (0x188A9B, 0xC), (0x1889F0, 4), (0x1940D7, 1), (0x1A4FBC, 4),
           (0x1A4FC4, 4), (TEXT, 0x50)]


def word():
    k = r.random()
    if k < 0.3:
        return r.choice([0, 1, 2, 3, 0xFFFFFFFF, 0x7FFFFFFF, 0x80000000, 0x64, 0x65, 0x190, 0x5A0])
    if k < 0.6:
        return r.randrange(0x400)
    return r.getrandbits(32)


def near_top(n):
    return TOP - r.randrange(1, n)


answers = []
calls = []


def take():
    return answers.pop(0) if answers else 0


def hook(addr, regs, fn=None):
    def stub(m):
        calls.append(' '.join(['%x' % addr] + ['%x' % m.reg(x) for x in regs]))
        if fn is not None:
            fn(m)
    e.stub(addr, stub)


def bonus(m):
    m.w32(0x1A3AA4, (m.u32(0x1A3AA4) + take()) & 0xFFFFFFFF)


hook(0x2E914, ('eax', 'edx', 'ebx'), lambda m: m.set_reg('eax', 0))
hook(0x60270, ('eax', 'edx'))
hook(0x96F95, ('eax',))
hook(0x8E3F7, ('eax', 'edx'))
hook(0x67A1D, ('eax', 'edx'), bonus)
hook(0x4B796, ())
hook(0x8BD50, ('eax',), lambda m: m.set_reg('eax', NAME))
hook(0x7CBA1, ('eax',))
hook(0x69938, ('eax', 'edx', 'ebx'))


def state():
    g = ''.join(e.read(a, n).hex() for a, n in GLOBALS)
    return '%s %08x %08x' % (g, fnv(e.read(BUF, WORK)), fnv(e.read(TRAILS[0], TRAILS[1] - TRAILS[0])))


def short(v):
    return r.choice([0xFFFF, 0, 1, 3, 5, 6, 7, 8, 0xA, 0xB, 0x10, 0x11, 0x15, 2, 4, 9, 0x12, r.getrandbits(16)])


def effects():
    """An item's list of (kind, arg) words: the kinds that do something,
    an argument mostly 0..2 or one of the condition kinds 7..10."""
    out = []
    for _ in range(r.randrange(0, 11)):
        kind = r.choice([1, 3, 5, 6, 8, 0x10, 0x11, 0x15, 3, 5, 0x10, r.getrandbits(16), 0, 2, 4])
        arg = r.choice([0, 1, 2, 0, 1, 2, 7, 8, 9, 10, 6, 11, 3, r.getrandbits(16), 0xFFFF])
        out.append((kind, arg))
    return out


for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(WORK))
    e.write(TRAILS[0], bytes(TRAILS[1] - TRAILS[0]))
    e.write(TEXT, bytes(0x50))
    e.write(0x188A9B, bytes(0xC))   # the memory checker's call site
    e.write(TOP - 0x200, bytes(0x200))   # the records planted near the top
    pokes = []

    def poke(a, size, v):
        pokes.append((a, size, v))

    minutes = r.getrandbits(32) if r.random() < 0.3 else r.randrange(0x5A0 * 400)
    poke(0x195BF4, 4, minutes)
    k = r.random()
    if k < 0.5:
        last = (minutes - r.choice([0, 1, 3, 4, 5, 8, 12, 99, 100, 101, 103, 200])) & 0xFFFFFFFF
    else:
        last = word()
    poke(0x195B44, 4, last)
    poke(0x195B08, 4, r.choice([0, 1, 2, 3, 4, 0x30, word()]))
    poke(0x1A3AA8, 4, word())
    poke(0x1A3AA4, 4, word())
    poke(0x195B84, 4, word())
    poke(0x1889F0, 4, r.getrandbits(32))
    for a in (0x19627D, 0x1962A0, 0x196277, 0x19627C):
        poke(a, 1, r.choice([0, 0, 1, 2]))
    poke(0x1789FA, 1, r.choice([1, 1, 2, 3, 3]))
    poke(0x12DE00, 4, r.choice([10000, 10000, r.randrange(-0x200, 0x200) & 0xFFFFFFFF, word()]))
    poke(0x1940D7, 1, r.getrandbits(8))
    # the player's record, its slots of items and their enchantments
    p = near_top(0x1E0) if r.random() < 0.02 else P
    poke(0x195BE0, 4, p)
    for off in (0x7C, 0x7E, 0x8D, 0x8F, 0x40):
        if p + off + 2 <= TOP:
            poke(p + off, 2, short(0) if off == 0x40 else r.choice([0, 1, 0x40, 0x7FFF, 0x8000, 0xFFFF, r.getrandbits(16),
                                                                       r.randrange(0x100)]))
    if p + 0x201 <= TOP:
        poke(p + 0x1FD, 4, (minutes - r.choice([0, 0x5A0, 0x5A1, 0x2760, 0x2761, r.getrandbits(32)])) & 0xFFFFFFFF)
    for i in range(0x1B):
        if p + 0x16F + 4 * i + 4 > TOP:
            break
        if r.random() < 0.15:
            item = ITEMS + 0x100 * r.randrange(8)
            poke(p + 0x16F + 4 * i, 4, item)
    for j in range(8):
        item = ITEMS + 0x100 * j
        es = effects()
        for t, (kind, arg) in enumerate(es):
            poke(item + 0x47 + 0x43 + 4 * t, 2, kind)
            poke(item + 0x47 + 0x45 + 4 * t, 2, arg)
        if len(es) < 10:
            poke(item + 0x47 + 0x43 + 4 * len(es), 2, 0xFFFF)
        poke(item + 0x47 + 0x2C, 2, r.choice([0, 1, 2, 3, 0x10, 0x7FFF, 0xFFFF, r.getrandbits(16)]))
    # the climate's record
    c = near_top(0x10) if r.random() < 0.02 else CLIM
    poke(0x195BEC, 4, c)
    if c + 8 <= TOP:
        poke(c + 4, 2, r.choice([0, r.getrandbits(16), 0x10, 0x20, 0x40, 0x80, 0x100, 0x200, 0x3F0]))
        poke(c + 7, 1, r.choice([0, r.getrandbits(4), 1, 2, 4, 8, 0xF]))
    poke(0x195AA0, 4, PO)
    poke(PO + 0x3F, 4, word())
    poke(0x195AA8, 4, r.choice([0, ITEMS, word()]))
    poke(0x195DB4, 4, word())
    poke(0x195D90, 4, r.choice([0, 0x7F, 0x80, 0xFFFFFFFF, word()]))
    # the camera, the object it is in, the location and its buildings
    cam = near_top(0x50) if r.random() < 0.02 else CAM
    poke(0x195AA4, 4, cam)
    for off in (7, 0xB, 0xF):
        if cam + off + 4 <= TOP:
            poke(cam + off, 4, r.choice([r.randrange(0x8000), word(), r.randrange(-0x100, 0x400) & 0xFFFFFFFF]))
    if cam + 0x47 <= TOP:
        poke(cam + 0x43, 4, r.choice([BLDG, BLDG, 0, word()]))
    poke(BLDG, 1, r.choice([0x2B, 0x2B, 1, 5]))
    poke(BLDG + 0x15, 2, r.choice([1, 1, 0]))
    poke(BLDG + 0x1B, 2, r.choice([0, 1, 2, 3, 0xFFFF]))
    d = near_top(0x30) if r.random() < 0.02 else DUN
    poke(0x195BDC, 4, d)
    if d + 0x2F <= TOP:
        poke(d + 0x20, 1, r.randrange(0x10))
        poke(d + 0x21, 1, r.randrange(0x10))
        poke(d + 0x22, 1, r.choice([0, 4, 9, 10, 2, r.getrandbits(8)]))
        poke(d + 0x29, 2, r.choice([0, 1, 2, 3, 5, r.choice([0x7FFF, 0xFFFF]) if r.random() < 0.03 else 4]))
        poke(d + 0x2B, 4, RECS)
    for i in range(6):
        b = RECS + 0x1A * i
        poke(b + 0x18, 1, r.choice([0xF, 0xF, 0xE, 0xE, 0xE, 0, r.getrandbits(8)]))
        poke(b + 0xF, 1, r.choice([2, 2, 0, 3]))
        poke(b + 2, 4, (minutes + r.choice([0, 1, 0x3C, 0x3D, 0x5A0, -5, r.getrandbits(16)])) & 0xFFFFFFFF)
    poke(0x195AC4, 4, WORLD)
    poke(WORLD + 7, 4, r.randrange(0x4000))
    poke(WORLD + 0xF, 4, r.randrange(0x4000))
    poke(WORLD + 0x1B, 2, r.choice([0, 0xFFFF, 1]))
    poke(0x195AF0, 4, word())
    poke(0x1A59D4, 4, r.choice([0, 0, 0, 0, 1, 2, 0xFFFFFFFF, 0x80000000, word()]))
    for i, ch in enumerate(b'Inn of Testing\0'):
        poke(NAME + i, 1, ch)
    # the footsteps: where the last was, the trails' indices, the block,
    # the climate
    poke(0x1A4FBC, 4, r.choice([r.randrange(0x8000), word()]))
    poke(0x1A4FC4, 4, r.choice([r.randrange(0x8000), word()]))
    for a in (0x1A4FB8, 0x1A4FC8):
        poke(a, 4, r.choice([0, 1, 0x1F, 0x20, 5, 0xFFFFFFFF, r.randrange(0x20)]) if r.random() < 0.98 else word())
    for a in (0x1A4FCC, 0x1A4FD4):
        poke(a, 4, word())
    blk = near_top(8) if r.random() < 0.02 else BLOCK
    poke(0x195AB4, 4, blk)
    if blk + 5 <= TOP:
        poke(blk + 4, 1, r.choice([0, 1, 2, 3, 4, 5, 0xFF, 0x80]))
    cl = r.randrange(0x100)
    poke(0x19627B, 1, cl)
    poke(0x179D74 + cl, 1, r.randrange(0x10))
    for i in range(0x10):
        poke(0x195E2A + i, 1, r.choice([5, 0x85, 4, 0, r.getrandbits(8)]))
    answers[:] = [r.choice([0, 0x4B, 0x4B, 1, 0xFFFFFFFF]) for _ in range(12)]
    ans = list(answers)
    k = r.random()
    if k < 0.3:
        op, args = 'minute', ()
    elif k < 0.6:
        item = ITEMS + 0x100 * r.randrange(8)
        block = r.choice([item + 0x47, item + 0x47, 0, near_top(0x30)])
        kind = r.choice([1, 3, 5, 6, 8, 0x10, 0x11, 0x15, 0, 2, 4, 7, 0x12, r.getrandbits(32)])
        arg = r.choice([0, 1, 2, 7, 8, 10, 11, 6, 3, 0xFFFFFFFF, r.getrandbits(32)])
        op, args = 'effect', (block, kind, arg)
        if block == 0:   # the condition word an item's block has at +2Ch
            poke(0x2C, 2, r.choice([0, 1, 0x40, r.getrandbits(16)]))
    elif k < 0.78:
        op, args = 'notice', ()
        if r.random() < 0.5 and cam + 0x13 <= TOP:   # inside the town's rectangle
            wx, wz = r.randrange(0x4000), r.randrange(0x4000)
            poke(WORLD + 7, 4, wx)
            poke(WORLD + 0xF, 4, wz)
            poke(cam + 7, 4, wx + r.choice([1, 0x800, 0x3000]))
            poke(cam + 0xF, 4, wz + r.choice([1, 0x800, 0x3000]))
            poke(WORLD + 0x1B, 2, 0)
            poke(0x1789FA, 1, 1)
            if d + 0x23 <= TOP:
                poke(d + 0x20, 1, r.choice([4, 8, 0xF]))
                poke(d + 0x21, 1, r.choice([4, 8, 0xF]))
                poke(d + 0x22, 1, r.choice([0, 3, 4, 8, 9, 10]))
    elif k < 0.93:
        op, args = 'step', ()
        if cam + 0x13 <= TOP:
            x, z = r.randrange(0x8000), r.randrange(0x8000)
            poke(cam + 7, 4, x)
            poke(cam + 0xF, 4, z)
            if r.random() < 0.4:   # the footstep's distance exactly at 100
                dx = r.choice([99, 100, 101])
                poke(0x1A4FBC, 4, x - dx)
                poke(0x1A4FC4, 4, z)
            if r.random() < 0.4:   # the camera at the floor
                fl = r.choice([r.randrange(-0x200, 0x200), -0x7FFFFF00, 0x7FFFFF00])
                poke(0x12DE00, 4, fl & 0xFFFFFFFF)
                poke(cam + 0xB, 4, (fl + r.choice([-1, 0, 1, 0x80000000])) & 0xFFFFFFFF)
            if r.random() < 0.3:
                poke(0x196277, 1, 1)
                poke(0x19627D, 1, 0)
                poke(0x1962A0, 1, 0)
                if p + 0x42 <= TOP:
                    poke(p + 0x40, 2, r.choice([0, 0x200, 0x400, 0x600, 0x1FF]))
                if blk + 5 <= TOP:
                    poke(blk + 4, 1, r.choice([3, 4, 5]))
    else:
        op, args = 'trail', ()
    for a, size, v in pokes:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    calls.clear()
    try:
        if op == 'minute':
            e.call(0x67D4F)
        elif op == 'effect':
            e.call(0x680DD, eax=args[0], edx=args[1], ebx=args[2])
        elif op == 'notice':
            e.call(0x80051)
        elif op == 'step':
            e.call(0x76B50)
        else:
            e.call(0x76DB9)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('%s | %s | %s | %s | %s | %s' % (
        ' '.join([op] + ['%x' % a for a in args]),
        ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in pokes),
        ','.join('%x' % a for a in ans), ';'.join(calls) or '-', res, state()))
