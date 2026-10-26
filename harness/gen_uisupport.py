"""Small interface routines (src/uisupport.rs, tests/uisupport.rs): the
message line 7CB4F, the saved views 7E0FB / 7E14E, the trail's step back
784EE, the light toggle 5D486, the debug keys 45F25 / 45F8F and the guild
box 7DE23. gen_uisupport.py FALL.EXE [seed] [count].

Stubbed and logged: 69938 (eax edx ebx), 7CBA1 (eax), 3EDF4 (eax edx ebx).
Each case writes its state (logged as writes) on a fresh machine; a sixth
of them aim a pointer near the top of memory.

Line: op n seed | args | writes | result | calls | digests: DGROUP, the
camera area, the player area, the records, the keys, the colours, the
memory checker's state."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 1500

CAMERA, PLAYER, RECORDS, TEXT, HELD = 0x302000, 0x303000, 0x304000, 0x308000, 0x309000
calls = []
e.record(0x69938, '69938', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x7cba1, '7cba1', calls, regs=('eax',))
e.record(0x3edf4, '3edf4', calls, regs=('eax', 'edx', 'ebx'))
# what the routines write outside the filled areas, put back each case
KEEP = [(0x170000, 0x40000), (0x142300, 0x100), (0x12b500, 0x10), (0x46c, 4)]
BASE = [(a, e.read(a, k)) for a, k in KEEP]
OPS = {'message': 0x7cb4f, 'keep': 0x7e0fb, 'restore': 0x7e14e, 'trail': 0x784ee, 'light': 0x5d486,
       'records': 0x45f25, 'skills': 0x45f8f, 'guild': 0x7de23}


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    seed = r.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((CAMERA, 0x100, 1), (PLAYER, 0x400, 2), (RECORDS, 0x4000, 3), (TEXT, 0x800, 4),
                    (HELD, 0x100, 5), (0x18de14, 0x300, 6), (0x1a4e20, 0x180, 7), (0x1fff000, 0x1000, 8)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    op = r.choice(list(OPS))
    args = []
    w(0x195aa4, 4, CAMERA)
    w(0x195be0, 4, PLAYER)
    w(0x46c, 4, r.getrandbits(32))
    for a in (0x1940d5, 0x1940d6, 0x142314, 0x142315):
        w(a, 1, r.getrandbits(8))
    if op == 'message':
        t = bytes(r.randrange(1, 256) for _ in range(r.choice([0, 1, 10, 80, r.randrange(300)])))
        for k, c in enumerate(t + b'\0'):
            w(TEXT + k, 1, c)
        args = [TEXT if not aim else 0x1ffff00 + r.randrange(0x100)]
    elif op in ('keep', 'restore'):
        args = [r.choice([0, 1, 2, 9, r.randrange(64), r.getrandbits(32)])]
        if aim:
            w(0x195aa4, 4, 0x1ffff00 + r.randrange(0x100))
    elif op == 'trail':
        w(0x1a4fc8, 4, r.choice([0, 1, 0x1f, 0x20, r.randrange(0x20), r.getrandbits(32)]))
        if aim:
            w(0x195aa4, 4, 0x1ffff00 + r.randrange(0x100))
    elif op == 'light':
        w(PLAYER + 0x1bb, 4, r.choice([0, HELD, HELD]) if not aim else 0x1ffff00 + r.randrange(0x100))
        kind = r.choice([0, 1, 2, 3, r.randrange(32), r.getrandbits(16)])
        w(HELD + 0x47 + 0x22, 2, kind)
        if r.random() < 0.3:
            # a sound id past 7FFFh (a negative word)
            w(0x188208 + 2 * kind, 2, r.choice([0x8000, 0xffff, 0x8123]))
    elif op == 'records':
        w(0x19672c, 4, RECORDS if not aim else 0x1fff000 + r.randrange(0x1000))
        w(0x196710, 4, r.choice([0, 1, 5, 0x30, r.randrange(0x60), r.getrandbits(32)]))
        for k in range(8):
            w(RECORDS + k * 0x5c + 0x1d, 2, r.choice([0x5a, 0x5b, 0x50, 0xfff6, 0x8000, r.getrandbits(16)]))
    elif op == 'skills':
        if aim:
            w(0x195be0, 4, 0x1ffff00 + r.randrange(0x100))
        for k in range(0x23):
            if r.random() < 0.3:
                w(PLAYER + 0x9d + 6 * k, 2, r.choice([0x63, 0x64, 0x65, 0xffff, r.getrandbits(16)]))
    else:
        w(0x199764, 4, r.getrandbits(32))
        args = [r.choice([0, 1, 0x7fff, 0x8000, r.getrandbits(32)])]
    regs = dict(zip(('eax', 'edx'), args))
    try:
        e.call(OPS[op], **regs)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(0x170000, 0x40000)), fnv(e.read(CAMERA, 0x100)), fnv(e.read(PLAYER, 0x400)),
           fnv(e.read(RECORDS, 0x4000)), fnv(e.read(0x142300, 0x100)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x18de14, 0x300))]
    print('%s %d %x | %s | %s | %s | %s | %s' % (
        op, n, seed, ' '.join('%x' % a for a in args) or '-', ' '.join(writes), res,
        ' ; '.join(calls) or '-', ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r.random() < 1 / 6)
