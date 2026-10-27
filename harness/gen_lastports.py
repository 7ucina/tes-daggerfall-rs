"""The game's last small routines (src/lastports.rs, tests/lastports.rs):
custom.c's attribute buttons 53F1D / 53F61 / 53FE9 (53E83 run for real)
and reputation sliders 54371 / 54393 / 543B5 (5425C for real), talk.c's
tongue check 164CD, the number box 7CAEB (A0DD9 for real), a recipe's
ingredients chosen 90572, the resistance sum 5B6AE, the list popup's
set-up 7D62B, the lock wrapper 13438, the menu's Talk button 769C6 and
the spell flag 390AD. gen_lastports.py FALL.EXE [seed] [count].

Stubbed and logged: 7CA85 (its text, then edx ebx ecx and the stack
argument), 8F89A (eax), 12B136 (lets the mouse go after the case's
planned number of calls), 3F09F (eax edx), 1345E (eax; answers the
case's planned value), 76952, 756C6 (eax). Each case puts DGROUP and the
work areas back, then writes its state (logged as writes); a sixth of
them aim a pointer near the top of memory.

Line: op n seed | args | writes | result eax | calls | digests: DGROUP,
the item area, the table area, the top page, 12B500.., the keys 142300.."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 1200

ITEMS, TABLE, TOP = 0x302000, 0x310000, 0x1fff000
calls = []
planned = [0, 0]


def text(m):
    a = m.reg('eax')
    s = b''
    while len(s) < 0x40:
        c = m.read(a + len(s), 1)[0]
        if c == 0:
            break
        s += bytes([c])
    calls.append('7ca85 %s %x %x %x %x' % (s.hex() or '-', m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
    m.pop_args = 4


def mouse(m):
    calls.append('12b136')
    planned[1] -= 1
    if planned[1] <= 0:
        m.write(0x12ac00, b'\0')


e.stub(0x7ca85, text)
e.stub(0x12b136, mouse)
e.record(0x8f89a, '8f89a', calls, regs=('eax',))
e.record(0x3f09f, '3f09f', calls, regs=('eax', 'edx'))
e.record(0x1345e, '1345e', calls, regs=('eax',), ret=lambda: planned[0])
e.record(0x76952, '76952', calls, regs=())
e.record(0x756c6, '756c6', calls, regs=('eax',))
DG = (0x170000, 0x40000)
KEEP = [DG, (0x132f00, 0x100), (0x142300, 0x100), (0x152a00, 0x40), (0x12ac00, 0x10), (0x12b500, 0x10), (0x12da40, 0x20)]
BASE = [(a, e.read(a, k)) for a, k in KEEP]
OPS = {'attr1': 0x53f1d, 'attr3': 0x53f61, 'attr7': 0x53fe9, 'rep1': 0x54371, 'rep2': 0x54393, 'rep3': 0x543b5,
       'speaks': 0x164cd, 'number': 0x7caeb, 'recipe': 0x90572, 'resist': 0x5b6ae, 'popup': 0x7d62b,
       'lock': 0x13438, 'talk': 0x769c6, 'flag': 0x390ad}
EDGE = [0, 1, 0x7f, 0x80, 0xff, 0x7fff, 0x8000, 0xffff, 0x10000, 0x7fffffff, 0x80000000, 0xffffffff, 0xffff8000]


def word():
    return r.choice(EDGE + [r.getrandbits(16), r.getrandbits(32), r.randrange(-0x200, 0x200) & 0xffffffff])


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    seed = r.getrandbits(32)
    for a, b in BASE:
        e.write(a, b)
    for a, k, s in ((ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    op = r.choice(list(OPS))
    args = [r.getrandbits(32) for _ in range(7)]
    if op.startswith('attr'):
        w(0x190d70, 2, r.getrandbits(16))
    elif op.startswith('rep'):
        w(0x195be0, 4, TOP + 0xff0 + r.randrange(0x10) if aim else ITEMS + r.randrange(0x100))
        w(0x12ac06, 2, r.choice([0x51, 0x50, 0x52, 0x56, 0x4c, 0, 0x7fff, 0x8000, 0xffff, r.getrandbits(16)]))
    elif op == 'number':
        args = [word() for _ in range(7)]
    elif op == 'recipe':
        row = r.choice([r.randrange(0x30), r.randrange(0x100)])
        w(ITEMS + 0x31, 1, row)
        args[0] = ITEMS
        base = 0x180b3a + row * 0x6d
        kinds = []
        for i in range(0x40):
            k = e.read(base + i, 1)[0]
            if k == 0xfe:
                break
            kinds.append((e.read(base + i + 0xa, 1)[0], k))
        if r.random() < 0.3 and base + 0x50 < 0x1b0000:
            # a planted row, with bytes past 7Fh (never found: the words
            # are compared with the bytes sign-extended)
            kinds = []
            for i in range(r.randrange(1, 5)):
                g = r.choice([r.randrange(0x80), r.randrange(0x80, 0xfd), 0xff])
                kd = r.choice([r.randrange(0x80), r.randrange(0x80, 0xfd), 0xff])
                w(base + i, 1, kd)
                w(base + i + 0xa, 1, g)
                kinds.append((g, kd))
            w(base + len(kinds), 1, 0xfe)
        n_ch = r.choice([0, 1, 2, 5, 8, 32, r.randrange(40)])
        if r.random() < 0.1:
            n_ch = r.choice([0xffffffff, 0x80000000])
        w(0x1aa3e4, 4, n_ch)
        for k in range(min(n_ch, 40)):
            o = ITEMS + 0x100 + 0x80 * k
            w(0x1a9bdc + 4 * k, 4, o if not (aim and k == 0) else TOP + 0xfc0 + r.randrange(0x40))
            if kinds and r.random() < 0.8:
                g, kd = r.choice(kinds)
                w(o + 0x67, 2, g if g < 0x80 or r.random() < 0.5 else g | 0xff00)
                w(o + 0x69, 2, kd if kd < 0x80 or r.random() < 0.5 else kd | 0xff00)
    elif op == 'resist':
        args[0] = TOP + 0xff8 if aim and r.random() < 0.5 else ITEMS + r.randrange(0x100)
        args[1] = TOP + r.randrange(0x400, 0xf00) if aim else TABLE + r.randrange(0x100)
        if args[0] < TOP:
            for i in range(3):
                w(args[0] + 2 * i, 1, r.choice([0xff, r.randrange(0x80), r.getrandbits(8)]))
                w(args[0] + 2 * i + 8, 2, r.choice([0, 1, 100, 0x7fff, 0x8000, 0xffff, r.getrandbits(16)]))
    elif op == 'popup':
        args = [word() for _ in range(7)]
        w(0x12ac00, 1, r.choice([0, 0, 1, 2, r.getrandbits(8)]))
        planned[1] = r.randrange(1, 4)
        w(0x196271, 1, r.getrandbits(8))
        w(0x1940d4, 1, r.getrandbits(8))
    elif op == 'lock':
        planned[0] = r.choice([0, 1, r.getrandbits(32)])
    elif op == 'talk':
        w(0x1a4c84, 4, r.getrandbits(32))
    elif op == 'flag':
        w(0x1940d5, 1, r.getrandbits(8))
        w(0x19962e, 1, r.getrandbits(8))
    try:
        v = e.call(OPS[op], eax=args[0], edx=args[1], ebx=args[2], ecx=args[3], stack=args[4:])
        res = '%x' % v if op in ('speaks', 'resist', 'lock') else 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TABLE, 0x4000)), fnv(e.read(TOP, 0x1000)), fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x142300, 0x100))]
    print('%s %d %x | %s | %s | %s | %s | %s' % (
        op, n, seed, ' '.join('%x' % a for a in args), ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, n % 6 == 5)
