"""char.c's person block 59973 (tests/personblock.rs, src/person.rs) on
one booted session as gen_names.py's (Z.CFG roots, a hard-disk table
listing NAMEGEN.DAT; 8B48B names the person for real). Each case: a
faction tree from a spec (harness/factree.py; half its nodes in the
case's region, a third of those type 0Fh), the building kinds (1918D4,
the count at [195C90]), the object (fill(n) then the case's writes),
the region [196268] and the seed. Cases run in sequence; a fresh
session follows each fault.

Line: n | spec | writes (addr:size:value, hex) | result digest-of-block
(19991C..+230h) digest-of-names-state seed errno checker"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
OBJ = 0x340000
BLOCK = (0x19991C, 0x230)
STATE = (0x1A9A08, 0x98)
MC = (0x188A40, 0x90)
KINDS, KIND_COUNT = 0x1918D4, 0x195C90

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500


def session():
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    e.w32(0x1A49FC, DIRS_AREA)
    e.w32(0x1A49F8, DIRS_AREA)
    e.w32(0x1A49F4, FILES_AREA)
    e.w32(0x1A4A00, FILES_AREA)
    e.w32(0x1A4A08, 0)
    for fn, s in ((0x6D491, 'NAMEGEN.DAT'), (0x6D430, 'dummy')):
        e.write(NAME, s.encode() + b'\0')
        e.call(fn, eax=NAME)
    return e, d


e, d0 = session()
fresh = dos.Snapshot(e, d0)
fresh_bufs = [(a, e.read(a, n)) for a, n in ((DIRS_AREA, 0x1000), (FILES_AREA, 0x1000), (NAME, 0x40))]


def new_session():
    fresh.restore()
    for a, b in fresh_bufs:
        e.write(a, b)
    return e


for n in range(count):
    region = r.choice([r.randrange(62), r.randrange(62), r.randrange(256)])
    spec = factree.random_spec(r, focus=region, want=0xF)
    if r.random() < 0.3:
        # an individual (type 4) the person's own id names
        spec += ';4.%x.%x.ffff.0.0.%x.0' % (region, r.randrange(10), r.choice([0x21, 0x3c, 0x1fe, 0x8123]))
    factree.build(e, spec)
    kind = r.choice([8, 8, 8, 0x35, 0x35, 2, 0, 0x22])
    nk = r.choice([0, 1, 3, 5])
    kinds = [r.choice([0, 1, 2, 0x10, r.getrandbits(16)]) for _ in range(nk)]
    w = [(OBJ, 1, kind), (OBJ + 0x47, 2, r.choice([0, 0, 0x21, 0x3c, 0x1fe, 0x8123, r.getrandbits(16)])),
         (OBJ + 0x1B, 2, r.choice(kinds + [r.getrandbits(16)]) if kinds else r.getrandbits(16)),
         (OBJ + 0x19, 2, r.choice([0, 0x4000, r.getrandbits(16)])), (OBJ + 0x49, 1, r.choice([0, 0x10, 0xff])),
         (OBJ + 0x1F, 4, r.getrandbits(32)), (OBJ + 0x33, 4, r.choice([0, 0, 0x12345])),
         (OBJ + 0x2B, 2, r.getrandbits(16)), (KIND_COUNT, 4, nk), (0x196268, 1, region),
         (emu.RAND_SEED, 4, r.getrandbits(32)),
         # the block's last byte as an earlier one left it (the clear is 230h long)
         (BLOCK[0] + 0x22F, 1, r.getrandbits(8))]
    for i, k in enumerate(kinds):
        w += [(KINDS + 0x28 * i, 2, k), (KINDS + 0x28 * i + 6, 1, r.choice([0, 1, 0xfe]))]
    e.write(OBJ, fill(n, 0x100))
    for a, s, v in w:
        e.write(a, v.to_bytes(s, 'little'))
    try:
        res = '%x' % e.call(0x59973, eax=OBJ)
    except (emu.Fault, emu.Hang):
        res = 'fault'
    print('%d | %s | %s | %s %08x %08x %x %x %08x' % (
        n, spec, ' '.join('%x:%d:%x' % t for t in w), res, fnv(e.read(*BLOCK)), fnv(e.read(*STATE)),
        e.u32(emu.RAND_SEED), e.u32(0x1AD404), fnv(e.read(*MC))))
    if res == 'fault':
        e = new_session()
