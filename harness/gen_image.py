"""Per-page FNV-1a digests of the loaded image (objects with fixups), for
tests/image.rs: the Rust loader must rebuild exactly what the emulator runs."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import le


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


L = le.LE(sys.argv[1])
print('entry %x' % L.entry)
for o in L.objs:
    for p in range(0, len(o.data), 0x1000):
        print('%x %08x' % (o.base + p, fnv(o.data[p:p + 0x1000])))
