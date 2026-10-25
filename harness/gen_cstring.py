"""String and memory routines and their checker wrappers on a booted
machine (tests/cstring.rs): random operations over a region of random
strings and bytes, overlapping copies included.

Line: case | ops (NAME args=result) | digests of the region and of the
checker's variables. The region is fill(case, 0x800) with every 8th..
byte made a NUL or a letter by the generator's choice of seed only."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

R, N = 0x300000, 0x800
MC = (0x188a40, 0x90)
OPS = {  # name: (address, kind)
    'strlen': (0xa0df4, 's'), 'strcpy': (0xa8cfd, 'ss'), 'strcat': (0xb2f57, 'ss'),
    'memcpy': (0xad326, 'mmn'), 'memmove': (0xb2c24, 'mmn'), 'memset': (0xab6c0, 'mcn'),
    'stricmp': (0xa0e3b, 'ss'), 'strnicmp': (0xa0e82, 'ssn'), 'strchr': (0xa17c1, 'sc'),
    'toupper': (0xa0e74, 'c'), 'tolower': (0xa1097, 'c'),
    'memcpy_mc': (0xa71e9, 'mmn'), 'memset_mc': (0xa1944, 'mcn'), 'memmove_mc': (0xa8d6e, 'mmn'),
    'strcat_mc': (0xa9554, 'ss'),
    'memcpy_at': (0xa1023, 'mmnFLV'), 'memset_at': (0xa0040, 'mcnFLV'), 'memmove_at': (0xa0e0d, 'mmnFLV'),
    'strcpy_at': (0xa0ad9, 'ssZFL'), 'strcat_at': (0xa1054, 'ssFLV'),
}

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)


def region(n):
    """The case's region: splitmix bytes folded to text (letters and NULs)."""
    b = fill(n, N)
    return bytes(0 if x % 11 == 0 else 0x41 + x % 58 if x % 3 else x for x in b)


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 2000):
    leakcheck.case(e)
    e.write(R, region(n))
    e.write(MC[0], bytes(MC[1]))
    ops = []
    for _ in range(r.randrange(1, 12)):
        name = r.choice(list(OPS))
        addr, kind = OPS[name]
        regs, stack, args = [], [], []
        for i, k in enumerate(kind):
            if k == 's' and name.startswith(('strcpy', 'strcat')):
                # destination low, source high: an overlapping strcat
                # chases its own tail forever (the original too)
                v = R + (r.randrange(0, N // 4) if i == 0 else r.randrange(N // 2, N - 0x40))
            elif k in 'sm':
                v = R + r.randrange(0, N // 2)
            elif k == 'n':
                v = r.choice([0, 1, 2, 3, 4, 5, 7, 8, 13, 64, r.randrange(0, 0x200)])
            elif k == 'c':
                v = r.choice([0, 0x41, 0x61, 0x7a, 0x5b, 0x40, 0x141, 0xFFFFFF61, r.randrange(256)])
            else:  # F file, L line, V value, Z size
                v = r.getrandbits(32) if k in 'FV' else r.randrange(2000) if k == 'L' else r.randrange(256)
            args.append(v)
        # Watcom registers: EAX EDX EBX ECX, then the stack
        if kind.endswith('FLV') and name != 'strcat_at':
            regs, stack = args[:3] + [args[3]], [args[4], args[5]]
        elif name == 'strcpy_at':
            regs, stack = args[:4], [args[4]]
        elif name == 'strcat_at':
            regs, stack = args[:4], [args[4]]
        else:
            regs = args
        regs += [0] * (4 - len(regs))
        got = e.call(addr, eax=regs[0], edx=regs[1], ebx=regs[2], ecx=regs[3], stack=stack)
        ops.append('%s %s=%x' % (name, ' '.join('%x' % a for a in args), got))
    print(n, '|', ' ; '.join(ops), '| %08x %08x' % (fnv(e.read(R, N)), fnv(e.read(*MC))))
