"""sprintf (A0F5C) on a booted machine: random formats over the whole
grammar (flags, widths and precisions literal or *, h l w N F L sizes,
d i o u x X c s S p P n %, unknown conversions, %hF fixed point) with
edge-case arguments, strings in memory, null and far pointers
(tests/printf.rs). Floating conversions (e E f g G, F without h) take
doubles from edge sets (zeros, rounding halves, powers of ten and their
neighbours, extremes, denormals, inf, nan) and random bit patterns.

Line: case | fmt (hex) | args (hex; sNN = address of string NN) | strings
(hex, ';') | return | output (hex) | digest of the %n area"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

BUF, FMT, STRS, NAREA = 0x300000, 0x310000, 0x320000, 0x330000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
INTS = [0, 1, 7, 9, 10, 15, 16, 99, 255, 256, 0x7FFF, 0x8000, 0xFFFF, 0x10000, 0x7FFFFFFF,
        0x80000000, 0xFFFFFFFF, 0xFFFFFFFE, 0xFFFF8000, 12345, 0xDEADBEEF]


FLOATS = [0.0, -0.0, 0.5, 1.5, 2.5, -2.5, 3.5, 0.125, 1 / 3, 2 / 3, -1 / 3, 0.05, 0.15, 0.25, 0.35,
          0.45, 9.5, 99.5, 999.5, 9.95, 0.995, 0.9999995, 9.999999, 9999999.5, 123456.789,
          -123456.789, 1e-4, 1e-5, 1.23e-4, 9.9999e-5, 1e-6, 100.0, 1e6, 1e15, 1e16, 1e17,
          1e20, 1e22, 1e37, 1e38, 1e39, 1e40, 1e100, -1e100, 1e300, 1.7976931348623157e308,
          -1.7976931348623157e308, 2.2250738585072014e-308, 1e-300, 1e-310, 5e-324,
          float('inf'), float('-inf'), float('nan'), 2.0 ** 52, 2.0 ** 53 + 2, 2.0 ** 63, 2.0 ** 64,
          4503599627370496.5, 0.1, 0.2, 0.3, 1.0, 10.0, 1000.0, 0.001]


def double():
    k = r.random()
    if k < 0.06:  # a denormal (frexp's exponent is then -1022)
        v = struct.unpack('<d', struct.pack('<Q', r.getrandbits(52) | 1))[0]
    elif k < 0.16:  # a whole number (the formatter's whole-number branch)
        v = float(r.randrange(1, 100) * 10 ** r.randrange(0, 17))
    elif k < 0.45:
        v = r.choice(FLOATS)
    elif k < 0.6:  # a power of ten and its neighbours
        e = r.randrange(-30, 31)
        v = 10.0 ** e
        b = struct.unpack('<q', struct.pack('<d', v))[0] + r.choice([-1, 0, 0, 1])
        v = struct.unpack('<d', struct.pack('<q', b))[0]
    elif k < 0.75:  # a rounding half at some decimal position
        v = (r.randrange(0, 2000) + 0.5) / 10 ** r.randrange(0, 6)
    elif k < 0.9:
        v = r.uniform(-1, 1) * 10 ** r.randrange(-12, 25)
    else:
        v = struct.unpack('<d', struct.pack('<Q', r.getrandbits(64)))[0]
    return struct.unpack('<II', struct.pack('<d', v))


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
        s += '.' + str(r.choice([0, 1, 2, 3, 4, 6, 10, 15, 16, 17, 20]))
    elif k < 0.3:
        s += '.*'
        args.append(r.choice([0, 2, 5, -1 & 0xFFFFFFFF, -7 & 0xFFFFFFFF]))
    elif k < 0.33:
        s += '.'
    conv = r.choice('diouxXcspPn%' * 4 + 'diuxs' * 4 + 'SqkFZ' + 'eEfgG' * 6)
    size = r.choice(['', '', '', '', 'h', 'l', 'w', 'N', 'L'] + (['F'] if conv in 'spPn' else []))
    if conv == 'F':
        # F right after '%' (or a width/precision) is the far size letter;
        # as a conversion it needs a size letter before it: h fixed point,
        # l w L N the float formatter
        size = r.choice(['h', 'h', 'l', 'w', 'L', 'N'])
    s += size + conv
    if conv in 'eEgG' or (conv in 'fF' and size != 'h'):  # 8-byte double
        args.extend(double())
        return s
    if conv == 'f':  # %hf: 16.16 fixed point, like %hF
        args.append(r.choice([r.getrandbits(32), 0x0009FFFF, 0x00098000, 0xFFFF0000]))
        return s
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


def run(n, fmt, strings, args):
    # the format and string areas start clear: a %s past this case's
    # strings read an earlier case's longer ones
    e.write(FMT, bytes(0x20000))
    e.write(FMT, fmt.encode() + b'\0')
    addrs, at = [], STRS
    for s in strings:
        addrs.append(at)
        e.write(at, s.encode() + b'\0')
        at += len(s) + 1
    flat = [addrs[a[1]] if isinstance(a, tuple) else a for a in args]
    e.write(BUF, bytes(0x400))
    e.write(NAREA, b"\xaa" * 64)  # not zero, so %hn and %n differ
    try:
        got = e.call(0xa0f5c, stack=[BUF, FMT] + flat)
    except emu.Fault:
        sys.stderr.write('FAULT %r %r\n' % (fmt, args))
        raise
    out = e.read(BUF, got + 1)
    print(n, '|', fmt.encode().hex(), '|', ' '.join('s%d' % a[1] if isinstance(a, tuple) else '%x' % a for a in args),
          '|', ';'.join(s.encode().hex() for s in strings), '| %x |' % got, out.hex(),
          '| %08x' % fnv(e.read(NAREA, 64)))


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 3000):
    leakcheck.fresh(e)
    strings, args, fmt = [], [], ''
    for _ in range(r.randrange(1, 6)):
        if r.random() < 0.5:
            fmt += ''.join(r.choice('ab .:-=\t') for _ in range(r.randrange(0, 4)))
        fmt += spec(strings, args)
    if r.random() < 0.05:
        fmt += '%'
    run(n, fmt, strings, args)


# every precision of each style on the formatter's edge values: whole
# numbers whose digit estimate is off by one, halves, powers of ten
EDGE = [1e3, 1e7, 1e5, 999.0, 100.0, 10.0, 1.0, 0.5, 1.5, 9.5, 0.05, 1e-5, 123456789.0, 2.0 ** 53,
        1e16, 1e17, 5e-324, 1e-310]
n = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
for v in EDGE:
    lo, hi = struct.unpack('<II', struct.pack('<d', v))
    for conv in 'eEfgG':
        for p in range(18):
            run(n, '%%.%d%s' % (p, conv), [], [lo, hi])
            n += 1
