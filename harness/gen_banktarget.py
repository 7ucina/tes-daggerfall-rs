"""The bank's offers listed (src/objwalk.rs, tests/banktarget.rs): 6B7EE
(a building object on sale listed, 8523E stubbed: it answers a model
record whose +0Ch the case sets) and 8523E (the model's id; 85163
stubbed, answering the id).

Usage: gen_banktarget.py FALL.EXE [seed] [n]

Lines:
  op | pokes | calls | result | digest
- op: `target OBJ` or `id KIND N VARIANT` (hex).
- pokes: `addr:size:value` (hex) written before the call, in order.
- calls: 8523E's arguments and answer, or 85163's id (`;` separated).
- result: ok (EAX for `id`), or fault.
- digest: fnv of the buffer 300000..304000 and the list 1A3FAC..1A41F4."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1200
BUF, SIZE = 0x300000, 0x4000
TOP = emu.MEM_TOP
LIST, LIST_END = 0x1A3FAC, 0x1A41F4
MODELS = BUF + 0x3000

calls = []
answers = []


real = [False]


def model(m):
    if real[0]:
        return emu.PASS
    v = answers.pop(0) if answers else 0
    calls.append('8523e %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), v))
    m.set_reg('eax', v)


def lookup(m):
    calls.append('85163 %x' % m.reg('eax'))


e.stub(0x8523E, model)
e.stub(0x85163, lookup)


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


def target(p):
    """A building object, its location record, its block's parts."""
    obj = BUF + r.randrange(0, 0x100)
    if r.random() < 0.03:
        obj = TOP - r.randrange(1, 0x60)
    p.append((obj, 1, r.choice([0x2B] * 8 + [0x2A, 0x2C, 0])))
    p.append((obj + 0x3F, 4, r.choice([1, 1, 1, 1, 0, 0x10000])))
    p.append((0x1A41F3, 1, r.choice([0, 1, 5, 0x13, 0x14, 0x15, 0xFF])))
    loc = BUF + 0x400
    p.append((0x195BDC, 4, loc))
    recs = BUF + 0x500
    p.append((loc + 0x2B, 4, recs))
    k = r.randrange(0x20)
    p.append((obj + 0x1B, 2, k if r.random() < 0.95 else r.choice([0x8000, 0xFFFF, 0x100])))
    rec = recs + 0x1A * k
    oid = r.getrandbits(32)
    p.append((obj + 0x1F, 4, oid))
    p.append((rec + 0x14, 4, oid if r.random() < 0.85 else oid ^ r.choice([1, 0x100, 0x10000, 0x80000000])))
    p.append((rec + 0x18, 1, r.choice([1, 1, 1, 1, 0, 2, 0x101 & 0xFF])))
    if r.random() < 0.05:
        # the word FFFFh: a matching record where a signed index would
        # put it (one record before), none where the original reads
        p.append((obj + 0x1B, 2, 0xFFFF))
        p.append((recs - 0x1A + 0x14, 4, oid))
        p.append((recs - 0x1A + 0x18, 1, 1))
    b = obj + 0x47
    n = r.choice([0, 1, 2, 3, 5, 8, 0x80, 0x81])
    p.append((b, 1, n))
    part = BUF + 0x1000 + r.randrange(0x40)
    if r.random() < 0.03:
        part = TOP - r.randrange(1, 0x80)
    p.append((b + 5, 4, part))
    p.append((part + 0x34, 4, r.getrandbits(32)))
    region = r.randrange(0x40)
    p.append((0x196268, 1, region))
    p.append((0x195E2A + region, 1, r.getrandbits(8)))
    p.append((0x19627B, 1, r.getrandbits(8)))
    del answers[:]
    for i in range(min(n, 0x30)):
        at = part + 0x42 * i
        if at + 6 < TOP:
            p.append((at, 2, r.getrandbits(16)))
            p.append((at + 2, 1, r.getrandbits(8)))
        mrec = MODELS + 0x10 * (i % 0x80)
        answers.append(mrec if r.random() < 0.97 else TOP - r.randrange(1, 0x10))
        p.append((mrec + 0xC, 4, r.choice([0, 1, 0x100, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, r.getrandbits(32),
                                          r.randrange(0x1000)])))
    return 'target %x' % obj, 0x6B7EE, (obj,)


for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(SIZE))
    e.write(LIST, bytes(LIST_END - LIST))
    e.write(TOP - 0x100, bytes(0x100))
    pokes = []
    calls.clear()
    if r.random() < 0.25:
        kind = r.choice([4, 4, 4, 0, 1, 3, 5, 0x100, r.getrandbits(32)])
        nn = r.choice([0x2E, 0x2F, 0x2E, 0x2D, 0x30, 0, r.getrandbits(32)])
        var = r.choice([0, 1, 0x20, r.getrandbits(32)])
        pokes.append((0x196280, 2, r.choice([0, 1, 0x80, 0x100, 0x8000])))
        op, addr, args = 'id %x %x %x' % (kind, nn, var), 0x8523E, (kind, nn, var)
        real[0] = True
    else:
        op, addr, args = target(pokes)
    for a, size, v in pokes:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    try:
        eax = e.call(addr, *args)
        res = 'ok %x' % eax if addr == 0x8523E else 'ok'
    except emu.Fault:
        res = 'fault'
    real[0] = False
    d = fnv(e.read(BUF, SIZE) + e.read(LIST, LIST_END - LIST))
    print('%s | %s | %s | %s | %08x' % (op, ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in pokes),
                                       ';'.join(calls) or '-', res, d))
