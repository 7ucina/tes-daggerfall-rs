"""disk.c's hard-disk tables (6D4DD, walking with 6D6A4 through
_dos_findfirst/next) over real install directories, then path lookups
(6D13E) through the tables built (tests/disktables.rs).

Line: hard-disk root (hex) | lookups NAME=PATH (hex) | the table
globals, errno, crc32 of the runtime/checker variables, the path buffer,
the used DPMI arena."""
import os
import random
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402

NAME = 0x3F0000
ROOTS = ['c:\\dagger\\arena2\\', 'c:\\dagger\\arena2', 'c:\\dagger\\mt32\\', 'c:\\dagger\\save0\\',
         'c:\\nope\\', 'd:\\dagger\\arena2\\books\\', 'c:\\dagger\\', 'ARENA2\\MAPS\\', 'c:\\dagger\\sb16']
REGIONS = [(0x188A40, 0x90), (0x18D750, 0x20), (0x1A41F4, 0x80), (0x1AD400, 8)]

exe, game = sys.argv[1], sys.argv[2]
r = random.Random(1)
for root in ROOTS:
    e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
    e.write(0x1917E4, root.encode() + b'\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    e.call(0x6D4DD)
    names = []
    for sub in ('c:\\dagger\\arena2\\', 'c:\\dagger\\arena2\\books\\', 'c:\\dagger\\arena2\\maps\\', 'c:\\dagger\\'):
        names += [x[0] for x in (d.listing(sub) or []) if x[1] == 0x20]
    ops = []
    for _ in range(40):
        nm = r.choice(names)
        nm = r.choice([nm, nm.lower(), 'ARENA2\\' + nm, 'MISSING.' + nm[-3:]])
        e.write(NAME, nm.encode() + b'\0')
        p = e.call(0x6D13E, eax=NAME)
        ops.append('%s=%s' % (nm.encode().hex(), e.read(p, 0x80).split(b'\0')[0].hex()))
    top = d.arena
    g = ' '.join('%x' % e.u32(a) for a in (0x1A49F4, 0x1A49F8, 0x1A49FC, 0x1A4A00, 0x1A4A04, 0x1A4A08, 0x1AD404))
    sums = [zlib.crc32(e.read(a, k)) for a, k in REGIONS] + [zlib.crc32(e.read(0x1000000, top - 0x1000000))]
    print(root.encode().hex(), '|', ' '.join(ops), '|', g, '%x' % top, ' '.join('%08x' % s for s in sums))
