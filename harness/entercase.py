"""The arrival code's cases on a region-backed session, shared by the
generators that reach 876AD (enter.rs's relocate) for real: gen_enter's
region-backed block, and the callers' aim blocks (gen_qmisc, ...).

- STUBS / ANSWERED: 876AD's unported callees as gen_enter stubs them
  (address, log tag, the registers logged); ANSWERED's give an answer.
- build(pw, steps): make a case's world from its steps (the test side's
  twin is tests/common's build_steps): 'p SIZE' the player, 'c PARENT
  SIZE KIND ID' a child of objs[PARENT], 'l A B' A's +33h link to B,
  'w'/'h'/'b' ADDR V a dword/word/byte, 'o ADDR I OFF' objs[I]+OFF stored
  at ADDR, 'x'/'y'/'z' I OFF V into objs[I], 'q I OFF SEED N' and 'f ADDR
  SEED N' fills, 'v ADDR N B' N bytes B, 'T R C' synthetic POLITIC and
  CLIMATE (a `tables` function the caller passes), 'a ADDR N' a heap
  block's address stored at ADDR. objs[0] is the world.
- r_setup(rr, e, op, loc_rec): gen_enter's world for a region-backed case
  (the player, its entity, the area's objects, the town state, XnGine's
  quarters and terrain maps), as steps.
- r_digests(pw): the session's digests and the case buffers'."""
from fill import fill, fnv

MAPLOGIC_C = 0x176c94

R_TERRAIN = (0x680000, 0x6a0000)
R_HAZE = 0x620000            # [195CF4] (HAZE.000)
R_BLOCK = 0x630000           # [195BDC]
R_WORK = 0x600000            # the session's [195C44]
FILEBUF = 0x6D0000          # what an F step writes
R_ANSWERED = (0xc2d81, 0x41347, 0x342e3, 0x14b45b, 0x9a6d0, 0x4083a, 0xc7fd9, 0x25bdd)

STUBS = ((0xc2ff5, 'CAM', ()), (0x69d36, 'SND', ()), (0x76cf7, 'CF7', ()),
         (0x4a6b5, 'TXT', ('eax', 'edx', 'ebx')), (0xc3fcb, 'C3F', ()), (0xc3a60, 'C3A', ('eax',)),
         (0x60430, 'MAG', ('eax', 'edx')), (0x6077f, 'ART', ('eax', 'edx')),
         (0x5f75b, 'BOOK', ('eax', 'edx')),
         (0x7cba1, 'MSG', ('eax',)), (0x3f09f, 'BOX', ('eax', 'edx')),
         (0x69938, 'S', ('eax', 'edx', 'ebx')), (0x70370, 'REP', ('eax', 'edx')),
         (0x40c87, 'G', ('eax',)), (0x138e4, 'J', ('eax',)),
         (0x1df7f, 'R', ('eax',)),
         # 86B0B's and 86794's (src/arrive.rs)
         (0x1ec32, 'BLK', ()), (0x35d6d, 'DB', ('eax',)), (0x287bd, 'MAP', ('eax', 'edx')),
         (0x410d7, 'DR', ('eax',)), (0xce6e2, 'PO', ('eax', 'edx', 'ebx', 'ecx')),
         (0xcd33a, 'PAL', ('eax', 'edx', 'ebx')), (0x135e39, 'TW', ()))
ANSWERED = ((0xc2d81, 'ID', ('eax', 'edx')), (0x41347, 'SEEN', ()), (0x342e3, 'Q', ('eax',)),
            (0x14b45b, 'Y', ('eax', 'edx')), (0x9a6d0, 'FL', ('eax', 'edx')),
            (0x4083a, 'FS', ('eax', 'edx', 'ebx')), (0xc7fd9, 'DI', ('eax', 'edx', 'ebx', 'ecx')))


def build(pw, steps, tables=None):
    e = pw.e
    objs = [pw.world()]
    for s in steps:
        k = s[0]
        if k == 'S':
            # raw bytes (a file name): S:at:hex
            e.write(int(s[1], 16), bytes.fromhex(s[2]))
            continue
        a = [int(x, 16) for x in s[1:]]
        if k == 'p':
            objs.append(pw.player(a[0]))
        elif k == 'c':
            o = pw.child(objs[a[0]], a[1])
            e.w8(o, a[2])
            e.w32(o + 0x1f, a[3])
            objs.append(o)
        elif k == 'l':
            e.w32(objs[a[0]] + 0x33, objs[a[1]])
        elif k == 'w':
            e.w32(a[0], a[1])
        elif k == 'h':
            e.w16(a[0], a[1])
        elif k == 'b':
            e.w8(a[0], a[1])
        elif k == 'o':
            e.w32(a[0], objs[a[1]] + a[2])
        elif k == 'x':
            e.w32(objs[a[0]] + a[1], a[2])
        elif k == 'y':
            e.w16(objs[a[0]] + a[1], a[2])
        elif k == 'z':
            e.w8(objs[a[0]] + a[1], a[2])
        elif k == 'q':
            e.write(objs[a[0]] + a[1], bytes(fill(a[2], a[3])))
        elif k == 'v':
            e.write(a[0], bytes([a[2]]) * a[1])
        elif k == 'f':
            e.write(a[0], bytes(fill(a[1], a[2])))
        elif k == 'T':
            tables(a[0], a[1])
        elif k == 'a':
            e.w32(a[0], e.call(0xa00af, eax=a[1], edx=MAPLOGIC_C, ebx=1))
        elif k == 'F':
            # a file named by the string at a[0], a[2] filled bytes (6CC89)
            e.write(FILEBUF, bytes(fill(a[1], a[2])))
            e.call(0x6cc89, eax=a[0], edx=FILEBUF, ebx=a[2])
    return objs


def r_setup(rr, e, op, loc_rec):
    steps = []

    def st(*xs):
        steps.append([xs[0]] + ['%x' % (x & 0xFFFFFFFF) for x in xs[1:]])

    st('p', 0x300)
    st('c', 0, 0x60, 1, 0x30001)
    st('o', 0x195aa4, 2, 0)
    n = 3
    wcls = rr.choice([5, 7, 0x2a, 0xc35f, 0xc36b])
    blocks = []
    for i in range(rr.randrange(12)):
        kind = rr.choice([8, 8, 0x20, 0x2b, 0x2b, 0x2f, 0x26, 2])
        st('c', rr.choice([0, 0] + blocks), rr.choice([0x60, 0x80]), kind,
           rr.choice([wcls << 16 | rr.getrandbits(16), rr.getrandbits(32)]))
        if kind == 8:
            st('y', n, 0x47, rr.choice([0, rr.randrange(1, 0x400)]))
        if kind == 0x2b:
            st('y', n, 0x15, rr.choice([1, 1, 0]))
            st('y', n, 0x1b, rr.choice([rr.randrange(4), rr.randrange(0x30), 0xffff]))
        if kind == 0x2f:
            st('y', n, 0x19, rr.randrange(0x10000))
            blocks.append(n)
        n += 1
    st('w', e.u32(0x195ac4) + 0x1f, wcls << 16 | rr.getrandbits(16))
    st('h', e.u32(0x195ac4) + 0x1b, rr.choice([0xffff, 0xffff, rr.randrange(8)]))
    st('b', 0x19627b, rr.choice([0, rr.randrange(0xdf, 0xea)]))
    for t in range(6):
        st('b', 0x195e2a + t, rr.choice([0, 1, 2, 3, 4, 5, 0x82]))
    st('w', 0x195bdc, R_BLOCK)
    st('f', R_BLOCK, rr.getrandbits(32), 0x30)
    st('b', 0x1789fa, rr.choice([0, 1, 1, 2, 3] if op == 'repos' else [0, 1, 2, 3, 3]))
    st('b', 0x196289, rr.choice([0, 0, 0, 1]))
    st('w', 0x187f2c, rr.choice([0, 0, 1]))
    st('w', 0x187f28, rr.choice([0, rr.getrandbits(32)]))
    st('w', 0x195b14, 0)
    st('w', 0x199808, rr.choice([1, 0]))
    st('w', 0x1996f4, 0)
    st('w', 0x195bf4, rr.getrandbits(28))
    st('w', 0x195cf4, R_HAZE)
    st('w', 0x196da4, 0)
    st('w', 0x196da0, 0)
    st('w', 0x1959a8, 0)
    st('w', 0x195af4, 0)
    st('q', 1, 0x47, rr.getrandbits(32), 0x2b0)
    st('z', 1, 0x47 + 0x43, rr.choice([0, 3, 8, 20]))
    st('w', 0x1a94c4, rr.choice([0xFFFFFFFF, 0, e.u32(loc_rec) & 0xFFFFF if loc_rec else 0]))
    st('w', 0x196a80, rr.choice([0, loc_rec]) if loc_rec else 0)
    # XnGine's quarters: the ones set up, the ones wanted (some the
    # location's), the terrain maps
    lid = e.u32(loc_rec) & 0xFFFFF if loc_rec else 0x12345
    for i in range(4):
        q = rr.choice([lid, 0, 0x12345])
        st('w', 0xc2893 + 4 * i, q)
        st('w', 0x1a94a0 + 4 * i, rr.choice([q, q, 0]))
        st('w', 0x1a94b0 + 4 * i, 0)
    for i, at in enumerate(R_TERRAIN):
        st('w', 0xc28bc + 4 * i, at)
        st('f', at, rr.getrandbits(32), 0x11000)
    return steps


def r_clear(e):
    """The case buffers r_digests covers, cleared before each case."""
    e.write(0, bytes(0x100))
    e.write(R_WORK, bytes(0x40000))
    e.write(R_TERRAIN[0], bytes(0x40000))


def r_digests(pw):
    e = pw.e
    return '%s %08x %08x %08x %x' % (pw.digests(), fnv(e.read(R_WORK, 0x40000)), fnv(e.read(0, 0x100)),
                                     fnv(e.read(R_TERRAIN[0], 0x40000)), e.u8(0x136911))
