"""The quest symbol lookup 2CE9E (tests/quest.rs) on a booted session with
the disk tables (NAMEGEN.DAT for building and seeded names), a small
faction tree, and a synthetic quest block at Q (its bytes are in each
line: they are this generator's, not the game's). Objects are fill()
buffers with the fields the lookup reads overridden. The building keeper
342E3 is stubbed (recorded); the building kinds (504D8's table at 1918D4,
a few entries in the overrides), the expander, 8BD50, 8B43B, 192EE and the book read run for real.

A case where the expander reaches a %code handler the port lacks, or
the original runs one of the routines in UNPORTED, is flagged U (the port may give None there). Each case starts from the
session's DGROUP; a fault starts a fresh session.

Line: n flag seed | sym flags other qnum quest | block-hex | overrides
(addr:size:value) | result, text length and digest, digests of
190FE4/190B44/1903A4/checker vars/the block; seed; calls"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
PORTED = set(open(os.path.join(ROOT, 'src', 'text_ported.txt')).read().split())

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
Q, OBJS, FAC0, FAC1 = 0x300000, 0x310000, 0x340000, 0x340100
OBJSIZE, NOBJ = 0x300, 12
DGROUP = (0x170000, 0x46000)
REGIONS = [(0x190fe4, 0x100), (0x190b44, 0x100), (0x1903a4, 0x100), (0x188a40, 0x90), (0x196280, 0x20)]
CASTLES = [0xC35F, 0xC36B, 0xC36D, 0xC371, 0xC379]
# (the handlers' own unported callees; those of an unported handler are
# flagged with it)
UNPORTED = [0xC808D, 0x58B76]
SYMS = [0x1234, 0xBEEF, 0x77, 0x10203, 0xFFFFFFFF, 0]

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
calls = []
hit = [0]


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
    e.record(0x342e3, 'K', calls, regs=('eax',), ret=lambda: 0)
    for ch in range(0x61, 0x7b):
        n = struct.unpack('<h', e.read(0x17c4f2 + 2 * (ch - 0x61), 2))[0]
        arr = e.u32(0x17c47e + 4 * (ch - 0x61))
        for k in range(max(n, 0)):
            f = e.u32(arr + 9 * k + 5)
            if '%x' % f not in PORTED:
                e.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, s, _: hit.__setitem__(0, 1), begin=f, end=f)
    # routines the port leaves unported on these paths (text.rs's doc)
    for f in UNPORTED:
        e.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, s, _: hit.__setitem__(0, 1), begin=f, end=f)
    return e, e.read(*DGROUP)


def block(qnum):
    """A quest block: header, then sections 0, 3, 4, 6, 7 with 0..4 records."""
    b = bytearray(0x40)
    struct.pack_into('<h', b, 0, qnum)
    specs = [(0, 0x10, 0x13, 7), (3, 0x16, 0x14, 8), (4, 0x18, 0x18, 0xC), (6, 0x1C, 0x21, 0x1D),
             (7, 0x1E, 0xE, 6)]
    for kind, cnt_at, stride, sym_at in specs:
        n = r.choice([0, 1, 2, 3, 4])
        struct.pack_into('<h', b, 0x24 + 2 * kind, len(b))
        struct.pack_into('<h', b, cnt_at, n)
        for i in range(n):
            rec = bytearray(r.getrandbits(8) for _ in range(stride))
            struct.pack_into('<I', rec, sym_at, r.choice(SYMS))
            obj_at = {0: 0xB, 3: 0xC, 4: 0x10, 7: 0xA}.get(kind)
            if obj_at is not None:
                o = 0 if r.random() < 0.15 else OBJS + OBJSIZE * r.randrange(NOBJ)
                struct.pack_into('<I', rec, obj_at, o)
            if kind == 6:
                struct.pack_into('<I', rec, 0x11, r.choice([0, 1, 0x59f, 0x5a0, 4000, r.getrandbits(32)]))
            if kind == 3 and r.random() < 0.4:
                struct.pack_into('<hh', rec, 4, -1, r.choice([0x10, 0x11, 0x12, 5]))
            b += rec
    return b


def objects(n, e):
    over = []

    def put(a, size, v):
        over.append((a, size, v))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    for k in range(NOBJ):
        o = OBJS + OBJSIZE * k
        e.write(o, fill(n * 16 + k, OBJSIZE))
        put(o, 1, r.choice([0x41, 0x29, 0x29, 2]))
        put(o + 0x15, 2, r.choice([0, 4, 0x202, 0x206]))
        put(o + 0x17, 2, r.randrange(62))
        put(o + 0x19, 2, r.choice([0, 0x10, 0x11, 0x12, 5, 0x8001, r.randrange(256)]))
        put(o + 0x1B, 2, r.randrange(30))
        put(o + 0x1F, 4, (r.choice(CASTLES + [0x700, 0x1234]) << 16) | r.randrange(0x10000))
        put(o + 0x2B, 4, r.getrandbits(32))
        put(o + 0x59, 2, r.choice([0, 0x10, 0x11, 0x11, 0x12, 5, 5]))
        put(o + 0x61, 1, 0x41 + k)
        put(o + 0x62, 1, 0)
        put(o + 0x47 + 0x20, 2, r.choice([0x1C, 7, 2, 0x1C]))   # item group
        put(o + 0x47 + 0x22, 2, r.choice([0, 0, 1]))            # item kind
        put(o + 0x47 + 0x24, 4, r.getrandbits(16))               # gold amount
        put(o + 0x47 + 0x3F, 2, r.choice([0, 1, 5, 200, 9999]))  # book number
        put(o + 0x47 + 0x1FA, 1, r.choice([0x80, 0x90, 1, 5]))   # race
        put(o + 0x47 + 0x40, 1, r.randrange(256))
        put(o + 0x47 + 0x43, 1, r.randrange(30))
    put(0x196268, 1, r.randrange(62))
    nk = r.randrange(7)
    for j in range(nk):
        k = 0x1918d4 + 0x28 * j
        put(k, 2, r.randrange(30))
        put(k + 9, 4, int.from_bytes(b'K%c\0\0' % (0x41 + j), 'little'))
    put(0x195c90, 4, nk)
    return over


e, snap = session()
for n in range(count):
    leakcheck.fresh(e)
    e.write(DGROUP[0], snap)
    for a, sz in REGIONS:
        e.write(a, bytes(sz))
    # factions: 10h kind 4 (named), 11h kind 1, 12h kind 4; 5 missing
    for f, fid, kind in ((FAC0, 0x10, 4), (FAC1, 0x11, 1)):
        e.write(f, bytes(0x5C))
        e.w8(f, kind)
        e.write(f + 3, b'Fac%x\0' % fid)
        e.w16(f + 0x21, fid)
    e.w32(FAC0 + 0x50, FAC1)
    e.w32(0x19672C, FAC0)
    qnum = r.choice([0, 1, 2, -1, -2, 0x7FFF, -0x8000, r.randrange(-500, 500)])
    blk = block(qnum)
    e.write(Q, bytes(blk))
    qptr = r.choice([Q] * 12 + [0])
    e.w32(0x199764, qptr)
    over = objects(n, e)
    sym = r.choice(SYMS)
    flags = r.choice([0, 0, 0, 1, 2, 3, 0x10, 0x11, 0x20, 0x21, 0x30, 0x40, 0x50, 0xF0, 0xFF])
    other = r.choice([0] * 3 + SYMS)
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    hit[0] = 0
    try:
        res = e.call(0x2ce9e, eax=sym, edx=flags, ebx=other, budget=20_000_000)
        text = e.read(res, 256).split(b'\0')[0] if res < 0x2000000 - 256 else b''
        out = '%x %x %08x' % (res, len(text), fnv(text))
    except (emu.Fault, emu.Hang):
        out = 'fault'
        e, snap = session()
    flag = 'U' if hit[0] else 'P'
    ds = ' '.join('%08x' % fnv(e.read(a, sz)) for a, sz in REGIONS) + ' %08x' % fnv(e.read(Q, len(blk)))
    print('%d %s %x | %x %x %x %x %x | %s | %s | %s %s %x | %s' % (
        n, flag, seed, sym, flags, other, qnum & 0xFFFF, qptr, blk.hex(),
        ' '.join('%x:%x:%x' % o for o in over), out, ds if out != 'fault' else '-',
        e.u32(emu.RAND_SEED) if out != 'fault' else 0, ' ; '.join(calls) or '-'))
