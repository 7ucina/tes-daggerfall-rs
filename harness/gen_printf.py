"""sprintf (A0F5C) on a booted machine: random formats over the whole
grammar (flags, widths and precisions literal or *, h l w N F L sizes,
d i o u x X c s S p P n %, unknown conversions, %hF fixed point) with
edge-case arguments, strings in memory, null and far pointers
(tests/printf.rs). Floating conversions are left out (not ported).

Line: case | fmt (hex) | args (hex; sNN = address of string NN) | strings
(hex, ';') | return | output (hex) | digest of the %n area"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
from fill import fnv  # noqa: E402

BUF, FMT, STRS, NAREA = 0x300000, 0x310000, 0x320000, 0x330000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
INTS = [0, 1, 7, 9, 10, 15, 16, 99, 255, 256, 0x7FFF, 0x8000, 0xFFFF, 0x10000, 0x7FFFFFFF,
        0x80000000, 0xFFFFFFFF, 0xFFFFFFFE, 0xFFFF8000, 12345, 0xDEADBEEF]


def spec(strings, args):
    s = '%'
    flags = list('-#+ 0')
    r.shuffle(flags)
    for f in flags:
        if r.random() < 0.15:
            s += f
    k = r.random()
    if k < 0.3:
        s += str(r.choice([0, 1, 2, 5, 8, 12, 20]))
    elif k < 0.4:
        s += '*'
        args.append(r.choice([0, 3, 10, -4 & 0xFFFFFFFF, -20 & 0xFFFFFFFF]))
    k = r.random()
    if k < 0.25:
        s += '.' + str(r.choice([0, 1, 3, 6, 10]))
    elif k < 0.3:
        s += '.*'
        args.append(r.choice([0, 2, 5, -1 & 0xFFFFFFFF, -7 & 0xFFFFFFFF]))
    elif k < 0.33:
        s += '.'
    conv = r.choice('diouxXcspPn%' * 4 + 'diuxs' * 4 + 'SqkFZ')
    size = r.choice(['', '', '', '', 'h', 'l', 'w', 'N', 'L'] + (['F'] if conv in 'spPn' else []))
    if conv == 'F':
        size = 'h'
    s += size + conv
    far = size == 'F'
    if conv in 'diouxXcF':
        v = r.choice(INTS + [r.getrandbits(32), r.getrandbits(16), r.getrandbits(8)])
        if conv == 'F':
            v = r.choice([v, r.getrandbits(32), 0x0009FFFF, 0x0000FFFF, 0x00098000, 0xFFFF0000])
        args.append(v)
    elif conv in 'sS':
        # a null wide string reads stack garbage after the empty string's
        # NUL byte (not reproducible; the port gives None)
        if r.random() < 0.15 and size not in ('l', 'w'):
            args.append(0)
            if far:
                args.append(0)
        else:
            text = ''.join(r.choice('abcXYZ 019-%') for _ in range(r.choice([0, 1, 3, 8, 30])))
            strings.append(text)
            args.append(('s', len(strings) - 1))
            if far:
                args.append(0x10)
    elif conv in 'pP':
        args.append(r.getrandbits(32))
        if far:
            args.append(r.getrandbits(16))
    elif conv == 'n':
        args.append(NAREA + 4 * r.randrange(16))
        if far:
            args.append(0x10)
    return s


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 3000):
    strings, args, fmt = [], [], ''
    for _ in range(r.randrange(1, 6)):
        if r.random() < 0.5:
            fmt += ''.join(r.choice('ab .:-=\t') for _ in range(r.randrange(0, 4)))
        fmt += spec(strings, args)
    if r.random() < 0.05:
        fmt += '%'
    e.write(FMT, fmt.encode() + b'\0')
    addrs, at = [], STRS
    for s in strings:
        addrs.append(at)
        e.write(at, s.encode() + b'\0')
        at += len(s) + 1
    flat = [addrs[a[1]] if isinstance(a, tuple) else a for a in args]
    e.write(BUF, bytes(0x400))
    e.write(NAREA, b"\xaa" * 64)  # not zero, so %hn and %n differ
    got = e.call(0xa0f5c, stack=[BUF, FMT] + flat)
    out = e.read(BUF, got + 1)
    print(n, '|', fmt.encode().hex(), '|', ' '.join('s%d' % a[1] if isinstance(a, tuple) else '%x' % a for a in args),
          '|', ';'.join(s.encode().hex() for s in strings), '| %x |' % got, out.hex(),
          '| %08x' % fnv(e.read(NAREA, 64)))
