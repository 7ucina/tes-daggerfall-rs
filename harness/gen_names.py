"""names.c on one booted session (tests/names.rs): names 8B572 for every
set (0..0Ah, and sets past them, whose headers are name text) and both
genders, seeded names 8B43B, person names 8B48B (individual factions,
the two seed paths, other kinds). Config/disk state set explicitly: the
Z.CFG roots and a hard-disk table listing NAMEGEN.DAT. Cases run in
sequence on the same machine (handles left open by a fault stay open).

Line: kind args | result digest-of-1A9A08..1A9AA0 seed errno checker"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
OBJ, FAC = 0x340000, 0x350000
STATE = (0x1A9A08, 0x98)
MC = (0x188A40, 0x90)

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 4000


def session():
    """Boot, the Z.CFG roots, a hard-disk table listing NAMEGEN.DAT, one
    faction. A fault leaves NAMEGEN.DAT open and the session behind: a
    fresh one follows each fault."""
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
    e.write(FAC, bytes(0x5C))
    e.w32(0x19672C, FAC)
    return e, d


e, d0 = session()
# a fresh session after a fault is this state again (restored, not rebooted)
fresh = dos.Snapshot(e, d0)
fresh_bufs = [(a, e.read(a, n)) for a, n in ((DIRS_AREA, 0x1000), (FILES_AREA, 0x1000), (NAME, 0x40),
                                              (FAC, 0x5C))]


def new_session():
    fresh.restore()
    for a, b in fresh_bufs:
        e.write(a, b)
    return e


def sets():
    return r.choice([r.randrange(0, 11)] * 6 + [11, 12, 20, r.randrange(0, 256)])


for n in range(count):
    k = r.random()
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    try:
        if k < 0.5:
            s, g = sets(), r.choice([0, 1, 0x10])
            head = 'make %x %x %x' % (s, g, seed)
            got = e.call(0x8B572, eax=s, edx=g)
        elif k < 0.75:
            s, g, s2 = sets(), r.choice([0, 1]), r.getrandbits(32)
            head = 'seeded %x %x %x %x' % (s, g, s2, seed)
            got = e.call(0x8B43B, eax=s, edx=g, ebx=s2)
        else:
            e.write(OBJ, fill(n, 0x100))
            kind = r.choice([8, 8, 0x35, 0x35, 2, 0])
            fid = r.choice([0, 0, 0x21, 0x22])
            fkind = r.choice([4, 4, 3])
            region = r.randrange(0, 62)
            partner = r.choice([0, 0x12345])
            e.w8(OBJ, kind)
            e.w16(OBJ + 0x47, fid)
            e.w32(OBJ + 0x33, partner)
            e.w8(FAC, fkind)
            e.w16(FAC + 0x21, 0x21)
            e.w8(0x196268, region)
            head = 'person %d %x %x %x %x %x %x' % (n, kind, fid, fkind, region, partner, seed)
            got = e.call(0x8B48B, eax=OBJ)
        res = '%x' % got
    except (emu.Fault, emu.Hang):
        res = 'fault'
    print('%s | %s %08x %x %x %08x' % (head, res, fnv(e.read(*STATE)), e.u32(emu.RAND_SEED),
                                       e.u32(0x1AD404), fnv(e.read(*MC))))
    if res == 'fault':
        e = new_session()
