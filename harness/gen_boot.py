"""FALL.EXE's start-up up to main() for many command lines and
environments (tests/boot.rs): argc, argv, the code word it patches, and
digests of DGROUP (4 KB pages, the stack excluded) and the DPMI arena.

Arguments go to the DOS command tail joined by spaces; '|' separates them
in the vector line and '~' the environment strings."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
from fill import fnv  # noqa: E402

DGROUP, STACK = 0x170000, 0x1b4000
FIXED = [
    (['Z.CFG'], ['PATH=C:\\']), ([], ['PATH=C:\\']), (['a', 'b'], ['PATH=C:\\', 'X=1']),
    (['abcdefg'], ['PATH=C:\\']), (['abcdefgh'], ['PATH=C:\\']), (['abcdefghijklm', 'nop'], ['PATH=C:\\']),
    (['"a b"', 'c'], ['PATH=C:\\']), (['"a\\"b"', 'c\\"d'], ['PATH=C:\\']), (['"x\\\\y"'], ['PATH=C:\\']),
    (['"unterminated'], ['PATH=C:\\']), (['  lead'], ['PATH=C:\\']), (['tab\tsep'], ['PATH=C:\\']),
    (['q'], ['PATH=C:\\', 'no87=1']), (['q'], ['NO87=', 'PATH=C:\\']), (['q'], ['PATH=C:\\', 'no8=1', 'no87']),
    ([], ['PATH=Z:\\', 'COMSPEC=C:\\COMMAND.COM', 'BLASTER=A220 I5 D1 H5 T6', 'ULTRASND=240,1,1,5,5']),
    (['Z.CFG'], ['PATH=' + 'C:\\DOS;' * 60]), ([' '], ['PATH=C:\\']),
]
r = random.Random(1)
cases = list(FIXED)
alphabet = 'abcXYZ019 .\\"\t'
for _ in range(200):
    args = [''.join(r.choice(alphabet) for _ in range(r.randrange(1, 12))) for _ in range(r.randrange(0, 5))]
    env = ['PATH=C:\\'] + ['%s=%s' % (r.choice(['A', 'TEMP', 'no87', 'x']), 'v' * r.randrange(0, 40))
                           for _ in range(r.randrange(0, 6))]
    r.shuffle(env)
    cases.append((args, env))
for args, env in cases:
    e, d, argc, argv = dos.boot(sys.argv[1], sys.argv[2], args, env)
    pages = [fnv(e.read(a, 0x1000)) for a in range(DGROUP, STACK, 0x1000)]
    top = d.arena
    print('|'.join(args).encode('unicode_escape').decode(), '#', '~'.join(env).encode('unicode_escape').decode(),
          '# %x %x %x' % (argc, argv, e.u16(0x9e189)),
          '# %x %08x' % (top, fnv(e.read(0x1000000, top - 0x1000000))),
          '#', ' '.join('%08x' % h for h in pages))
    e.close()
