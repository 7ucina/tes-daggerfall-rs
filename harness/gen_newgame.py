"""init.c's new game (src/newgame.rs, tests/newgame.rs): the player's
object tree 5069B, a fresh world 4F47C, the run speed 80E34, the carry
weight 50344, a new character's figures 50220, the start position 4F4B7
and the world reset 50E3F - on a pool-backed world (harness/poolworld.py)
restored before each case. Entering and leaving (86D37, 86314, 876AD and
their own callees) and FACTION.TXT's loader 1B69D run for real.

Each case builds its world from steps written in the line (both sides
run them in order), gen_enter's steps plus:
  N              the player's objects (5069B on the world; pushes the
                 entity [195AA4] and the player object [195AA0])
  s AT HEX       the bytes HEX at AT (strings)
  F PATH SEED N  the file at the path string PATH written whole (6CC89)
                 with N bytes of fill(SEED)

Unported callees are stubbed and logged: gen_enter's (C2FF5, 69D36,
88732's C3FCB/C3A60, C2D81, 7CBA1, 3F09F, 69938, 70370, 41347, 40C87,
342E3, 138E4, 9A6D0, 76CF7, the item makers 60430/6077F/5F75B, 14B45B,
1DF7F, and the arrival pair's 1EC32, 35D6D, 287BD, 410D7, CE6E2, CD33A,
135E39, 4083A, C7FD9, 25BDD with FIXED answers), the character screen
4F3F6 (INFO), the weapon pictures 728D2 (WP), and the world-flag test
9A663 (FT, its answer given). The kept state 7FA4B, the front door
87281, the sky 88A68, the dungeon's automap load 28C72 (src/keep.rs), a
town entered 86B0B and a dungeon loaded 86794 (src/arrive.rs) run for
real. On these synthetic worlds MAPS.BSA is not open, so a dungeon start
ends in 86794's error box (exit) as the original does there; enter's
region-backed 876AD cases run the dungeon load on real dungeons. The
fatal error box 50069 ends a case (exit).

Line: case K | steps | op rets | calls | result | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

SCRATCH = 0x3C0000          # synthetic tables and records (0x18000 bytes)
POLITIC, CLIMATE = 0x3C0000, 0x3C1000
LOCS = 0x3C2000             # the location table
LOCREC = 0x3C4000           # the location's map record (30h) and its
BUILDINGS = 0x3C4100        # building records (1Ah each)
SPOT_REC = 0x3C5000         # [195A98]'s record
COPYBUF = 0x3C8000          # [195C44] (the automap copy: 2804h bytes)
FILEBUF = 0x3D0000          # what an F step writes
MAPLOGIC_C = 0x176c94
SAVE_ROOT, MAPS_NAME = 0x1917e4, 0x1a5b88

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500

calls = []
rets = {}
HOOKED = (0xc2d81, 0x41347, 0x342e3, 0x14b45b, 0x9a663)


def ret_of(a):
    return lambda: rets.get(a, 0)


lt_calls = [0]


def light_level():
    """XnGine 25BDD's answer (as gen_arrive's): the base plus 7 per call
    and 1 per 100h calls."""
    v = (rets.get(0x25bdd, 0) + 7 * lt_calls[0] + (lt_calls[0] >> 8)) & 0xFF
    lt_calls[0] += 1
    return v


def stubs(e, skip=()):
    for a, tag, regs in ((0xc2ff5, 'CAM', ()), (0x69d36, 'SND', ()), (0x76cf7, 'CF7', ()),
                         (0x4a6b5, 'TXT', ('eax', 'edx', 'ebx')), (0xc3fcb, 'C3F', ()), (0xc3a60, 'C3A', ('eax',)),
                         (0x60430, 'MAG', ('eax', 'edx')), (0x6077f, 'ART', ('eax', 'edx')),
                         (0x5f75b, 'BOOK', ('eax', 'edx')),
                         (0x7cba1, 'MSG', ('eax',)), (0x3f09f, 'BOX', ('eax', 'edx')),
                         (0x69938, 'S', ('eax', 'edx', 'ebx')), (0x70370, 'REP', ('eax', 'edx')),
                         (0x40c87, 'G', ('eax',)), (0x138e4, 'J', ('eax',)),
                         (0x1df7f, 'R', ('eax',)), (0x4f3f6, 'INFO', ()), (0x728d2, 'WP', ()),
                         # 86B0B's and 86794's (src/arrive.rs)
                         (0x1ec32, 'BLK', ()), (0x35d6d, 'DB', ('eax',)), (0x287bd, 'MAP', ('eax', 'edx')),
                         (0x410d7, 'DR', ('eax',)), (0xce6e2, 'PO', ('eax', 'edx', 'ebx', 'ecx')),
                         (0xcd33a, 'PAL', ('eax', 'edx', 'ebx')), (0x135e39, 'TW', ())):
        if a not in skip:
            e.record(a, tag, calls, regs=regs)
    for a, tag, regs in ((0xc2d81, 'ID', ('eax', 'edx')), (0x41347, 'SEEN', ()), (0x342e3, 'Q', ('eax',)),
                         (0x14b45b, 'Y', ('eax', 'edx')), (0x9a663, 'FT', ('eax', 'edx')),
                         (0x9a6d0, 'FL', ('eax', 'edx')), (0x4083a, 'FS', ('eax', 'edx', 'ebx')),
                         (0xc7fd9, 'DI', ('eax', 'edx', 'ebx', 'ecx'))):
        e.record(a, tag, calls, regs=regs, ret=ret_of(a))
    e.record(0x25bdd, 'LT', calls, regs=('eax',), ret=light_level)
    e.fatal_box('E', calls)


# the answers the synthetic cases give 86B0B's and 86794's callees
FIXED = {0x9a6d0: 1, 0x4083a: 1, 0xc7fd9: 0x1234, 0x25bdd: 0}
stubs(e)


def tables(reg, clim):
    """POLITIC and CLIMATE with one run a row."""
    for base, v in ((POLITIC, reg), (CLIMATE, clim)):
        e.write(base, b''.join((2000).to_bytes(4, 'little') for _ in range(500)) + bytes([0xff, 0x7f, v]))
    e.w32(0x196b00, POLITIC)
    e.w32(0x196b04, CLIMATE)


def build(steps, objs):
    for s in steps:
        k = s[0]
        if k == 's':
            e.write(int(s[1], 16), bytes.fromhex(s[2]))
            continue
        a = [int(x, 16) for x in s[1:]]
        if k == 'N':
            e.call(0x5069b, eax=pw.world())
            objs += [e.u32(0x195aa4), e.u32(0x195aa0)]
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
        elif k == 'f':
            e.write(a[0], bytes(fill(a[1], a[2])))
        elif k == 'T':
            tables(a[0], a[1])
        elif k == 'a':
            e.w32(a[0], e.call(0xa00af, eax=a[1], edx=MAPLOGIC_C, ebx=1))
        elif k == 'F':
            e.write(FILEBUF, bytes(fill(a[1], a[2])))
            e.call(0x6cc89, eax=a[0], edx=FILEBUF, ebx=a[2])
        else:
            raise ValueError(k)
    return objs


class Steps(list):
    def st(self, *xs):
        self.append([xs[0]] + ['%x' % (x & 0xFFFFFFFF) for x in xs[1:]])

    def s(self, at, b):
        self.append(['s', '%x' % at, b.hex() or '00'])


def strz(t):
    return t.encode('latin-1') + b'\0'


def character(steps, objs):
    """The player record and class record filled, the figures 50220 reads
    aimed at its edges."""
    pl, cl = e.u32(0x195be0), e.u32(0x195bec)
    steps.st('f', pl, r.getrandbits(32), 0x230)
    steps.st('f', cl, r.getrandbits(32), 0x4a)
    if r.random() < 0.08:
        # health past 7FFFh (+5Ch takes it sign-extended)
        steps.st('b', pl + 0x81, r.randrange(0xf0, 0x100))
        steps.st('b', cl + 0x34, r.randrange(0xf0, 0x100))
    else:
        steps.st('b', pl + 0x81, r.choice([0, 1, 1, 2, 3, r.randrange(30), 0xff]))
        steps.st('b', cl + 0x34, r.choice([0, 1, r.randrange(4, 31), 0xff]))
    steps.st('h', cl + 4, r.getrandbits(16))
    for off in (0x20, 0x28, 0x2c, 0x22):
        steps.st('h', pl + off, r.choice([r.randrange(101), r.getrandbits(16), 0x8000, 0x7fff, 0xffff]))
    steps.st('h', pl + 0xaf, r.choice([0, r.randrange(-100, 200) & 0xFFFF, r.getrandbits(16)]))
    # the save root and the map file's name; sometimes the file is there
    root = r.choice(['C:\\DAGGER\\', 'C:\\DAGGER', 'C:\\NONE\\'])
    name = r.choice(['MAPSAVE.SAV', 'AUTOMAP.DAT', 'X'])
    steps.s(SAVE_ROOT, strz(root))
    steps.s(MAPS_NAME, strz(name))
    if r.random() < 0.6:
        path = root + 'MAPS\\' + name
        steps.s(SCRATCH + 0x7000, strz(path))
        steps.st('F', SCRATCH + 0x7000, r.getrandbits(32), r.choice([0, 1, 0x100, 0x19001]))


def area(steps, objs):
    """gen_enter's world around the new player: area objects, people,
    the location table and records."""
    n = len(objs)
    wid = r.choice([5, 7, 0x2a]) << 16 | r.getrandbits(16)
    area_objs = []
    for _ in range(r.randrange(4)):
        cls = r.choice([wid >> 16, wid >> 16, 9])
        steps.st('c', r.choice([0] + area_objs), 0x50, r.randrange(4), cls << 16 | r.getrandbits(16))
        area_objs.append(n)
        n += 1
    for _ in range(r.randrange(3)):
        steps.st('c', 2, 0x6b, 2, r.choice([100 << 16 | r.randrange(10000, 10010), r.getrandbits(32)]))
        n += 1
    people = r.randrange(4)
    for i in range(people):
        steps.st('c', 0, 0x40, 4, 0x80000 + i)
        steps.st('c', n, 0x20, 2, 0x80100 + i)
        steps.st('o', 0x199670 + 4 * i, n, 0)
        n += 2
    steps.st('w', 0x1996f4, people)
    steps.st('w', 0x195bdc, LOCREC)
    steps.st('f', LOCREC, r.getrandbits(32), 0x30)
    steps.st('w', LOCREC + 0x2b, BUILDINGS)
    steps.st('h', LOCREC + 0x29, 8)
    steps.st('b', LOCREC + 0x22, r.choice([0, 1]))
    steps.st('f', BUILDINGS, r.getrandbits(32), 0x1a * 8)
    steps.st('w', 0x195c44, COPYBUF)
    if r.random() < 0.5:
        # the area's automap file (28C72 reads it into the copy, 28F56 marks)
        steps.s(SCRATCH + 0x7800, strz('at%05d.amf' % (wid >> 16)))
        steps.st('F', SCRATCH + 0x7800, r.getrandbits(32), r.choice([0x2804, 100, 60000, 0]))
    steps.st('b', 0x1789fa, r.choice([0, 1, 2, 3]))
    steps.st('w', 0x187f28, r.choice([0, wid - 0x10000, r.getrandbits(32)]))
    steps.st('w', 0x1a94c4, r.choice([0xFFFFFFFF, 0x12345, 0]))
    steps.st('b', 0x196289, 0)
    if r.random() < 0.5:
        steps.st('a', 0x196da4, 0x100)
    else:
        steps.st('w', 0x196da4, r.choice([0, 0x97979797]))
    steps.st('w', 0x196da0, 0)
    nloc = r.randrange(1, 10)
    ids = sorted(r.sample(range(0x100, 0x1000), nloc))
    steps.st('w', 0x196a28, nloc)
    steps.st('w', 0x196a9c, LOCS)
    for i, lid in enumerate(ids):
        x, z = r.getrandbits(22) << 3, r.getrandbits(21) << 3
        steps.st('w', LOCS + 0x11 * i, lid | r.getrandbits(12) << 20)
        steps.st('w', LOCS + 0x11 * i + 4, x | r.randrange(14) << 25 | r.choice([0, 0, 1]) << 31)
        steps.st('w', LOCS + 0x11 * i + 8, z | r.randrange(1, 16) << 24 | r.randrange(1, 16) << 28)
        steps.st('b', LOCS + 0x11 * i + 0xC, r.choice([0xff, r.randrange(19)]))
    steps.st('w', 0x196a80, r.choice([0, LOCS + 0x11 * r.randrange(nloc)]))
    region = r.choice([17, 23, 5])
    steps.st('b', 0x196268, region)
    steps.st('T', region, r.choice([0xe0, 0xe2, 0xdf]))
    world = pw.world()
    steps.st('w', world + 0x1f, wid)
    return ids, region


def digests():
    return '%s %08x %08x %08x %x %08x' % (pw.digests(), fnv(e.read(SCRATCH, 0x6000)), fnv(e.read(0, 0x100)),
                                          fnv(e.read(0xc23c4, 12)), e.u32(0x12de00), fnv(e.read(COPYBUF, 50000)))


OPS = ['tree', 'world', 'speed', 'finish', 'finish', 'start', 'start', 'start', 'reset', 'reset']
FN = {'tree': 0x5069b, 'world': 0x4f47c, 'speed': 0x80e34, 'finish': 0x50220, 'start': 0x4f4b7,
      'reset': 0x50e3f}

for k in range(count):
    pw.restore()
    e.write(0, bytes(0x100))
    e.write(SCRATCH, bytes(0x18000))
    calls.clear()
    rets.clear()
    rets.update(FIXED)
    lt_calls[0] = 0
    steps = Steps()
    objs = [pw.world()]
    # (a reset loads FACTION.TXT afresh, half a second: one case in 25)
    op = OPS[k % len(OPS)] if k < 40 else r.choices(list(FN), [3, 2, 2, 7, 10, 1])[0]
    # the world's earlier children (the pool's layout before the op)
    for _ in range(r.choice([0, 0, 1, 3])):
        steps.st('c', 0, r.choice([0, 0x10, 0x6b]), r.randrange(4), r.getrandbits(32))
    build(steps, objs)
    done = len(steps)
    eax = 0
    if op == 'tree':
        eax = pw.world()
    elif op == 'world':
        steps.st('w', 0x195bf4, r.getrandbits(32))  # the clock
    else:
        steps.st('N')
        build(steps[done:], objs)
        done = len(steps)
        character(steps, objs)
        build(steps[done:], objs)
        done = len(steps)
        if op in ('start', 'reset'):
            ids, region = area(steps, objs)
            build(steps[done:], objs)
            done = len(steps)
            pe = e.u32(0x195aa4)
            steps.st('w', pe + 7, r.getrandbits(25))
            steps.st('w', pe + 0xf, r.getrandbits(24))
            if op == 'start':
                steps.st('b', 0x1a5c2b, r.choice([region, region, r.choice([17, 23, 5])]))
                steps.st('w', 0x1a5bdc, r.choice([r.randrange(len(ids)), 0, r.randrange(12)]))
                steps.st('b', 0x195c50, r.choice([ord('d'), ord('d'), ord('t'), 0]))
            else:
                here = r.choice([0xFFFF, 0xFFFF, r.randrange(len(ids)), 3])
                steps.st('h', pw.world() + 0x1b, here)
                # the quest roots: none, or a root with children
                if r.random() < 0.5:
                    steps.st('c', 0, 0x20, 0x27, 0x700)
                    q = len(objs) + len([s for s in steps[done:] if s[0] == 'c']) - 1
                    for _ in range(r.randrange(3)):
                        steps.st('c', q, 0x20, 2, r.getrandbits(32))
                    steps.st('o', 0x1959a8, q, 0)
                else:
                    steps.st('w', 0x1959a8, 0)
                steps.st('w', 0x195b14, r.randrange(5))
                # the two tables the reset clears hold something before
                steps.st('f', 0x18de14, r.getrandbits(32), 0x30)
                steps.st('f', 0x190504, r.getrandbits(32), 0x200)
                # FACTION.TXT from the CD root (now and then from nowhere)
                steps.s(0x191834, strz(r.choice(['d:\\dagger\\arena2\\'] * 9 + ['d:\\nowhere\\'])))
            build(steps[done:], objs)
            done = len(steps)
        rets[0xc2d81] = r.choice((ids if op in ('start', 'reset') else []) + [0x12345, 0xFFFFFFFF])
        rets[0x41347] = r.choice([0, 1])
        rets[0x342e3] = r.choice([0, 1])
        rets[0x14b45b] = r.getrandbits(16)
        rets[0x9a663] = r.choice([0, 1])
    build(steps[done:], objs)
    head = 'case %x | %s | %s %s' % (k, ' '.join(':'.join(s) for s in steps), op,
                                     ' '.join('%x' % (rets.get(a, 0) & 0xFFFFFFFF) for a in HOOKED))
    try:
        e.call(FN[op], eax=eax)
        res = '-'
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        # compared like an ok line up to the faulting access (HARNESS.md)
        res = 'fault'
    print(head, '|', ' ; '.join(calls) or '-', '|', res, '|', digests())



# ---------------------------------------------------------------------
# Aim 1 (its own stream): the dungeon start on a real region
# (regionworld.py, MAPS.BSA open, the region's tables read by 1DD39),
# so 86794(-1)'s by-id lookup finds the world's location in MAPDITEM
# rather than ending in the error box. 4F4B7 makes the region current
# (1FF3F): 86314 runs for real and releases the location table, and
# 1DF7F - stubbed, logged 'R region' - then re-reads the region's tables
# by jumping to 1DD39 (the port's side: map::load_region), so 876AD and
# 86794 see the real map. A 'region R' line starts each session.
from regionworld import RegionWorld  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EIP  # noqa: E402


def reload_region(uc, addr, size, ud):
    calls.append('R %x' % uc.reg_read(UC_X86_REG_EAX))
    uc.reg_write(UC_X86_REG_EIP, 0x1dd39)


k = count
r1 = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
rcount = int(sys.argv[5]) if len(sys.argv) > 5 else 60
for region in (17, 23, 5):
    pw.e.close()
    pw = RegionWorld(sys.argv[1], sys.argv[2], region, tables=True)
    e = pw.e
    stubs(e, skip=(0x1df7f,))
    e.uc.hook_add(UC_HOOK_CODE, reload_region, begin=0x1df7f, end=0x1df7f)
    print('region %x | -' % region)
    for _ in range(rcount // 3):
        pw.restore()
        e.write(0, bytes(0x100))
        e.write(SCRATCH, bytes(0x18000))
        calls.clear()
        rets.clear()
        rets.update(FIXED)
        lt_calls[0] = 0
        steps = Steps()
        objs = [pw.world()]
        steps.st('N')
        build(steps, objs)
        done = len(steps)
        pe = e.u32(0x195aa4)
        steps.st('w', pe + 7, r1.getrandbits(25))
        steps.st('w', pe + 0xf, r1.getrandbits(24))
        steps.st('b', 0x1a5c2b, region)
        steps.st('w', 0x1a5bdc, r1.randrange(pw.locations) if pw.locations else 0)
        steps.st('b', 0x195c50, ord('d'))
        build(steps[done:], objs)
        rets[0xc2d81] = r1.choice([0x12345, 0xFFFFFFFF, 0])
        rets[0x41347] = r1.choice([0, 1])
        rets[0x342e3] = r1.choice([0, 1])
        rets[0x14b45b] = r1.getrandbits(16)
        rets[0x9a663] = r1.choice([0, 1])
        head = 'case %x | %s | start %s' % (k, ' '.join(':'.join(s) for s in steps),
                                           ' '.join('%x' % (rets.get(a, 0) & 0xFFFFFFFF) for a in HOOKED))
        try:
            e.call(FN['start'])
            res = '-'
        except emu.GameExit:
            res = 'exit'
        except emu.Fault:
            # compared like an ok line up to the faulting access
            res = 'fault'
        print(head, '|', ' ; '.join(calls) or '-', '|', res, '|', digests())
        k += 1
