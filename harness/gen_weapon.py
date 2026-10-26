"""The hands' pictures (src/weapon.rs, tests/weapon.rs): 728D2 (both hands
again), 73EDB (both freed) and 72916 (one hand).

Usage: gen_weapon.py FALL.EXE [seed] [n]

Lines:
  OP ARGS | pokes | answers | calls | result | state
- OP: pictures, free, hand ITEM SIDE.
- pokes: `addr:size:value` (hex) written before the call, in order.
- answers: what 6CB53 gives back, in the order asked.
- calls: 6CB53 NAME FLAG / A0024 P FILE LINE asked (`;`), or `-`.
- result: ok, or fault.
- state: the outputs' bytes (OUT), hex, then the name buffer's string."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1200
BUF = 0x300000
TOP = emu.MEM_TOP
PLAYER, NAME = 0x195BE0, 0x1903A4
# the hands' objects, pictures, frames and scripts; the checker's site
OUT = [(0x1A4A30, 8), (0x1A4A58, 8), (0x1A4A60, 8), (0x1A4A68, 8), (0x188A9B, 8)]

answers = []
calls = []


def load(m):
    calls.append('6cb53 %x %x' % (m.reg('eax'), m.reg('edx')))
    m.set_reg('eax', answers.pop(0) if answers else 0)


def release(m):
    calls.append('a0024 %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))


e.stub(0x6CB53, load)
e.stub(0xA0024, release)


def item(p):
    """An item at p: its type +67h (3: a weapon), kind +69h, name +8Ah."""
    p.append((it_at[0] + 0x67, 2, r.choice([3, 3, 3, 2, 0, r.getrandbits(16)])))
    p.append((it_at[0] + 0x69, 2, r.choice([r.randrange(0x20), 0x10, 0x11, r.getrandbits(16)])))
    p.append((it_at[0] + 0x8A, 2, r.choice([0xFFFF, 0, r.getrandbits(16)])))


it_at = [0]


def an_item(p):
    k = r.random()
    if k < 0.15:
        return 0
    if k < 0.2:
        return TOP - r.randrange(0, 0x90)
    a = BUF + 0x100 + r.randrange(0, 0x200)
    it_at[0] = a
    item(p)
    return a


for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(0x500))
    e.write(NAME, bytes(0x20))
    pokes = [(a + 4 * i, 4, r.choice([0, 0x97979797, r.getrandbits(32)])) for a, k in OUT for i in range(k // 4)]
    pl =BUF if r.random() < 0.97 else TOP - r.randrange(0, 0x1C8)
    pokes.append((PLAYER, 4, pl))
    if pl + 0x1C7 <= TOP:
        pokes.append((pl + 0x43, 1, r.choice([0, 1, 7, 8, 9, 10, r.getrandbits(8)])))
        pokes.append((pl + 0x1C3, 4, an_item(pokes)))
        pokes.append((pl + 0x1BB, 4, an_item(pokes)))
    answers[:] = [r.getrandbits(32) for _ in range(2)]
    ans = list(answers)
    k = r.random()
    if k < 0.45:
        op, args = 'pictures', ()
    elif k < 0.6:
        op, args = 'free', ()
    else:
        op, args = 'hand', (an_item(pokes), r.choice([0, 1]))
    pokes = [p for p in pokes if p[1]]
    for a, size, v in pokes:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    calls.clear()
    try:
        if op == 'pictures':
            e.call(0x728D2)
        elif op == 'free':
            e.call(0x73EDB)
        else:
            e.call(0x72916, eax=args[0], edx=args[1])
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    st = ''.join(e.read(a, k).hex() for a, k in OUT) + ' ' + e.read(NAME, 0x20).split(b'\0')[0].decode('latin-1')
    print('%s | %s | %s | %s | %s | %s' % (
        ' '.join([op] + ['%x' % a for a in args]),
        ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in pokes),
        ','.join('%x' % a for a in ans), ';'.join(calls) or '-', res, st))
