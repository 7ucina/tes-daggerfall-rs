"""sscanf A16F8 (vsscanf A16D1 over the string callbacks A16A4/A16CD, the
scanf engine AA307 and its integer conversion AAC0F/AAE07) on a booted
machine (tests/sscanf.rs): random inputs of digits, signs, 0x prefixes,
hex letters, blanks and punctuation against random formats of %d %i %o %u
%x %X %p %s %% with widths, * and h/l, blanks and literals.

The case's region R..R+N is fill(case, N); the input sits at R+10h (a
string's EOF steps its pointer back, so an empty input reads R+0Fh), the
format at R+200h, the k-th pointer argument is R+400h+8k, and the pointer
table (what the port's va addresses) at R+700h on both sides.

Line: case | input hex | format hex | result | digest of the region."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

R, N = 0x300000, 0x800
TEXT, FMT, OUT, TABLE = R + 0x10, R + 0x200, R + 0x400, R + 0x700
CONVS = 'diouxXps'

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)


def text():
    """An input: numbers in every shape, blanks, letters and punctuation."""
    out = []
    for _ in range(r.randrange(0, 7)):
        k = r.randrange(10)
        if k < 4:
            s = r.choice(['', '', '-', '+', '--', '+-'])
            s += r.choice(['', '0', '0x', '0X', '00'])
            s += ''.join(r.choice('0123456789' if r.random() < 0.6 else '0123456789abcdefABCDEFgxz')
                         for _ in range(r.choice([0, 1, 2, 3, 5, 9, 10, 11, 12])))
        elif k < 6:
            s = r.choice([' ', '  ', '\t', '\n', ' \t '])
        elif k < 8:
            s = ''.join(r.choice('abcxyzXYZ,.:;%-+ ') for _ in range(r.randrange(1, 4)))
        else:
            s = r.choice(['4294967295', '4294967296', '2147483648', '-2147483648', '99999999999',
                          '0x7fffffff', '0xFFFFFFFF', '0x100000000', '017777777777', '0', '-0'])
        out.append(s)
    return ''.join(out)[:0x1e0].encode('latin-1')


def fmt():
    """A format and how many pointers it takes."""
    parts, ptrs = [], 0
    for _ in range(r.randrange(1, 6)):
        k = r.randrange(10)
        if k < 7:
            c = r.choice(CONVS + 'dddxi')
            star = r.random() < 0.15
            width = str(r.choice([1, 2, 3, 4, 5, 9, 12])) if r.random() < 0.3 else ''
            size = r.choice(['', '', '', 'h', 'l', 'w', 'N', 'L'])
            parts.append('%' + ('*' if star else '') + width + size + c)
            ptrs += 0 if star else 1
        elif k < 8:
            parts.append(r.choice([' ', '  ', '\t']))
        elif k < 9:
            parts.append(r.choice([',', '-', 'x', ':', '0', 'a']))
        else:
            parts.append('%%')
    return ''.join(parts).encode('latin-1'), ptrs


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 3000):
    leakcheck.case(e)
    region = fill(n, N)
    t, (f, k) = text(), fmt()
    region[TEXT - R:TEXT - R + len(t) + 1] = t + b'\0'
    region[FMT - R:FMT - R + len(f) + 1] = f + b'\0'
    ptrs = [OUT + 8 * i for i in range(k)]
    for i, p in enumerate(ptrs):
        region[TABLE - R + 4 * i:TABLE - R + 4 * i + 4] = p.to_bytes(4, 'little')
    e.write(R, bytes(region))
    got = e.call(0xA16F8, stack=[TEXT, FMT] + ptrs)
    print(n, '|', t.hex() or '-', '|', f.hex(), '|', '%x' % got, '|', '%08x' % fnv(e.read(R, N)))
