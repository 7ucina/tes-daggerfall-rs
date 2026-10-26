"""The ambient loops and the camera's trail (src/ambient.rs, tests/ambient.rs):
69B7F (the frame's loops), 69A62 (a looping sound), 69D36 / 69DAA (all
sounds off, the channels let go) and 76CF7 (the trail).

Usage: gen_ambient.py FALL.EXE [seed] [n]

Lines:
  OP ARGS | pokes | answers | calls | result | state
- OP: frame, loop SAMPLE OBJ, off, release, trail.
- pokes: `addr:size:value` (hex) written before the call, in order.
- answers: what the routines asked by address give back, in the order
  asked (85A51, 68F5E, A2460 take the next; 696A3 and A2687 none).
- calls: what was asked (`;` separated) or `-`.
- result: ok EAX (loop) / ok, or fault.
- state: the outputs' bytes (OUT), hex."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
BUF = 0x300000
TOP = emu.MEM_TOP

OUT = [(0x1A3F20, 0xC), (0x1A3F08, 4), (0x1A5AD0, 4)] + [(0x1A3BD8 + 0x10C * i, 4) for i in range(4)] + \
      [(0x1A4CA0, 0x180), (0x1A4E20, 0x180), (0x1A4FB8, 4), (0x1A4FC8, 0x10)]
AREA, CLIMATE, CLASSES, CLIMATES = 0x1789FA, 0x19627B, 0x179D74, 0x195E2A
CAMERA = 0x195AA4


def word():
    k = r.random()
    if k < 0.3:
        return r.choice([0, 1, 0xFFFFFFFF, 0x12345678, 2, 3, 300, 299, 0x12C, 0x80000000])
    if k < 0.6:
        return r.randrange(0x400)
    return r.getrandbits(32)


def handle():
    return r.choice([0x12345678, 0x12345678, word()])


answers = []
calls = []


def take():
    return answers.pop(0) if answers else 0


def hook(addr, regs, gives):
    def fn(m):
        calls.append(' '.join(['%x' % addr] + ['%x' % m.reg(x) for x in regs]))
        if gives:
            m.set_reg('eax', take())
    e.stub(addr, fn)


hook(0x85A51, ('eax',), True)
hook(0x68F5E, ('eax', 'edx', 'ebx', 'ecx'), True)
hook(0x696A3, ('eax',), False)
hook(0xA2460, ('eax', 'edx'), True)
hook(0xA2687, ('eax', 'edx'), False)


def state():
    return ''.join(e.read(a, n).hex() for a, n in OUT)


for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(0x100))
    e.write(0x1A4CA0, bytes(0x340))   # the trail and its counts
    pokes =[(a, 4, word()) for a, n_ in OUT if n_ == 4]
    pokes += [(a, 4, r.choice([0, 0, word()])) for a in (0x1A3F20, 0x1A3F24, 0x1A3F28)]
    pokes += [(a, 4, r.getrandbits(32)) for a in (0x1A4FB8, 0x1A4FC8, 0x1A4FCC, 0x1A4FD0, 0x1A4FD4)]
    pokes += [(0x1A3BD8 + 0x10C * i, 4, handle()) for i in range(4)]
    pokes += [(0x1A3F5D, 1, r.choice([0, 1, 1, 0x80])), (0x195CB4, 4, word()), (0x18DD60, 4, word()),
              (0x1A3F18, 4, word()), (0x1A3F1C, 4, word()), (0x1A3EFC, 4, handle())]
    pokes += [(AREA, 1, r.choice([1, 1, 2, 3, 0])), (0x196280, 1, r.choice([0, 0, 1]))]
    cl = r.randrange(0x100)
    pokes += [(CLIMATE, 1, cl), (CLASSES + cl, 1, r.randrange(0x10))]
    pokes += [(CLIMATES + i, 1, r.choice([4, 0x84, 0, 1, 2, 0x81, r.getrandbits(8)])) for i in range(0x10)]
    cam = BUF + r.randrange(0x80) if r.random() < 0.95 else TOP - r.randrange(0, 0x14)
    pokes += [(CAMERA, 4, cam)]
    pokes += [(cam + 7 + 4 * k, 4, word()) for k in range(3) if cam + 0xB + 4 * k <= TOP]
    answers[:] = [r.choice([0, 1, 2, 3, 0xFFFFFFFF, 0x10000, 0xFFFF0000, r.getrandbits(32), r.getrandbits(16)])
                  for _ in range(8)]
    ans = list(answers)
    k = r.random()
    if k < 0.45:
        op, args = 'frame', ()
    elif k < 0.6:
        op, args = 'loop', (r.choice([0xF2, 0x177, 0x181, word()]), word())
    elif k < 0.75:
        op, args = 'off', ()
    elif k < 0.88:
        op, args = 'release', ()
    else:
        op, args = 'trail', ()
    for a, size, v in pokes:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    calls.clear()
    try:
        if op == 'frame':
            e.call(0x69B7F)
            res = 'ok'
        elif op == 'loop':
            res = 'ok %x' % (e.call(0x69A62, eax=args[0], edx=args[1], ebx=0x64) & 0xFFFFFFFF)
        elif op == 'off':
            e.call(0x69D36)
            res = 'ok'
        elif op == 'release':
            e.call(0x69DAA)
            res = 'ok'
        else:
            e.call(0x76CF7)
            res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('%s | %s | %s | %s | %s | %s' % (
        ' '.join([op] + ['%x' % a for a in args]),
        ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in pokes),
        ','.join('%x' % a for a in ans), ';'.join(calls) or '-', res, state()))
