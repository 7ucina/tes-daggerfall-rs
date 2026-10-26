"""Small object routines (src/objwalk.rs, tests/objwalk.rs): 7E31C (an
object shown), 96ECC (one item repaired), 8E3F7 (a routine on every
object of a tree: 96ECC run for real, or a routine stubbed that logs its
object).

Usage: gen_objwalk.py FALL.EXE [seed] [n]

Lines:
  op | pokes | calls | result | digest
- op: `show OBJ`, `repair OBJ`, `walk FIRST ROUTINE` (hex).
- pokes: `addr:size:value` (hex) written before the call, in order.
- calls: the stubbed routine's objects (`;` separated), or `-`.
- result: ok, or fault.
- digest: fnv of the buffer 300000..304000 and the repair's strength
  [195B84] after (the original's at its fault)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
BUF, SIZE = 0x300000, 0x4000
TOP = emu.MEM_TOP
REPAIR, CHEAT, CLOCK = 0x195B84, 0x195DBC, 0x1343C0
STUB = 0x6B7EE

calls = []


def logged(m):
    calls.append('%x' % m.reg('eax'))


e.stub(STUB, logged)


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


def word16():
    return r.choice([0, 1, 0xFFFF, 0x7FFF, 0x8000, r.getrandbits(16), r.randrange(0x100)])


def item(p, o):
    """An object's repair fields: kind, group/kind words, id, condition
    and its maximum (near each other, equal, over)."""
    p.append((o, 1, r.choice([2, 2, 2, 0, 1, 3, r.getrandbits(8)])))
    b = o + 0x47
    if r.random() < 0.2:
        p.append((b + 0x20, 2, 3))
        p.append((b + 0x22, 2, r.choice([0x12, 0x12, 0x11, 0x13, 0x112, 0xFF12])))
    else:
        p.append((b + 0x20, 2, r.choice([3, 2, 4, word16()])))
        p.append((b + 0x22, 2, r.choice([0x12, 0, word16()])))
    p.append((b + 0x43, 2, r.choice([0xFFFF, 0xFFFF, 0, 1, 0xFFFE, word16()])))
    mx = word16()
    k = r.random()
    cur = mx if k < 0.2 else (mx - r.randrange(1, 0x40)) & 0xFFFF if k < 0.6 else word16()
    p.append((b + 0x2E, 2, mx))
    p.append((b + 0x2C, 2, cur))


def obj_at():
    if r.random() < 0.05:
        return TOP - r.randrange(0, 0x90)
    return BUF + r.randrange(0, SIZE - 0x100)


def strengths(p):
    p.append((REPAIR, 4, r.choice([0, 1, 5, 0x10, 0xFFFF, 0x10000, 0x8000, r.getrandbits(32), r.randrange(0x40)])))
    p.append((CHEAT, 4, r.choice([0, 0, 0, 1, 0x100, 0x10000])))


def tree(p, n):
    """n objects at distinct places in the buffer, linked as a random
    forest (next +37h, first child +3Fh), no cycles; the first root."""
    slots = r.sample(range(SIZE // 0x90), n)
    objs = [BUF + s * 0x90 for s in slots]
    if r.random() < 0.05:
        objs[-1] = TOP - r.randrange(0, 0x50)
    nxt = {o: 0 for o in objs}
    child = {o: 0 for o in objs}
    # each object after the first hangs off an earlier one, as its next or
    # its first child
    tails = {objs[0]: objs[0]}
    for i, o in enumerate(objs[1:], 1):
        par = objs[r.randrange(i)]
        if r.random() < 0.5 and child[par] == 0:
            child[par] = o
        else:
            # appended at the end of par's list
            t = par
            while nxt[t]:
                t = nxt[t]
            nxt[t] = o
    for o in objs:
        if o + 0x43 <= TOP:
            p.append((o + 0x37, 4, nxt[o]))
            p.append((o + 0x3F, 4, child[o]))
        else:
            p.append((o + 0x37, 4, nxt[o]))
        if r.random() < 0.8:
            item(p, o)
    return objs[0]


for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(SIZE))
    e.write(TOP - 0x200, bytes(0x200))
    pokes = []
    k = r.random()
    if k < 0.15:
        o = obj_at()
        strengths(pokes)
        pokes.append((o + 0x17, 2, r.choice([0, 1, 0xFFFF, r.getrandbits(16)])))
        pokes.append((CLOCK, 4, r.choice([0, 0x1F, 0x20, 0xFFFFFFE0, 0x80000000, r.getrandbits(32)])))
        op, addr, args = 'show %x' % o, 0x7E31C, (o,)
    elif k < 0.45:
        o = obj_at()
        strengths(pokes)
        item(pokes, o)
        op, addr, args = 'repair %x' % o, 0x96ECC, (o,)
    else:
        strengths(pokes)
        first = 0 if r.random() < 0.03 else tree(pokes, r.randrange(1, 30))
        routine = 0x96ECC if r.random() < 0.6 else STUB
        op, addr, args = 'walk %x %x' % (first, routine), 0x8E3F7, (first, routine)
    for a, size, v in pokes:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    calls.clear()
    try:
        e.call(addr, *args)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    d = fnv(e.read(BUF, SIZE) + e.read(TOP - 0x200, 0x200) + e.read(REPAIR, 4))
    print('%s | %s | %s | %s | %08x' % (op, ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in pokes),
                                       ';'.join(calls) or '-', res, d))
