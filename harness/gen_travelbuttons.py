"""The travel map's opening, closing and buttons (src/travelbuttons.rs,
tests/travelbuttons.rs) run for real on a booted machine:
gen_travelbuttons.py FALL.EXE GAME_DIR [seed] [count].

Ops (the routine, its argument):
- open 9A993 (kind: 0, 1, 64h teleporting, any); the modes, [1789FA],
  the player's +43h, the class's +4, [196280], enemies [195B14], the
  options and the fare (9D61E runs, 7F2A8 answers).
- exit 9B2E2 (a button's number, or 64h); the art's blocks: real heap
  blocks, 0 or the freed mark (freed for real).
- mapclick 9BD31: the mouse's buttons; on the whole map (TRAV0I01) the
  region of the pixel's colour shown (9B81A for real: its map's name
  printed, loaded, its places plotted, 9B647, the player marked 9B97D).
- region 9B81A (a region, often 0, 1, 10h or one with a map).
- option 9BEA6 (0..9), cancel 9C229 / 9C27F, teleport 9C29C, begin
  9C3E7, submap 9D487 (0..4), where 9D6F8, known 9D8BD, place 874C0
  (a side 0..9).
Stubs (logged): 69938, 6CB53 (answers a 64K slot per load), CD367,
CDD81, 4FF2E, 1DD39, 1DF08, 1DFA2, 3EC2A, 3F09F, 7DDC9 (the answer
[196271]), 7F2A8 (answer), 7F1E3, 9CC3F, 9CEC4 (answer; ret 4), 876AD,
9A6D0, 14B45B (answer), 4AB2F, 3CCA3, 3C6F1 (answer). The rest runs:
9D61E (with 70308), C808D, A0024, A0040, A0ED9, A0F5C, A134C.

Aimed streams: 'top' (faults by the top of memory) and 'edge' (the
edges the random cases rarely reach).

Line: tb n seed op arg | answers: afford journey height left yes |
the location records (hex) | writes (addr:size:value) | calls | result | digests: DGROUP, the heap,
the loads, the screen, XnGine's 142900..143600, the
player and location buffers."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

LOADS, SLOT, NSLOT = 0x1C00000, 0x10000, 16
SCREEN, LOCS, PLY, OBJS, BUFS, WORK = 0x1E00000, 0x1E10000, 0x1E20000, 0x1E30000, 0x1E40000, 0x1E50000
FREED = 0x97979797
WHOLE = open(os.path.join(ARENA2, 'TRAV0I01.IMG'), 'rb').read()
ORIGINS = [(e.u16(0x188898 + 4 * i), e.u16(0x18889a + 4 * i)) for i in range(64)]
REGIONS = [i for i in range(1, 64) if ORIGINS[i] != (0, 0)]
COLOURED = [i for i, c in enumerate(WHOLE[:0xac * 320]) if 0x80 <= c < 0xff]

calls = []
state = {'load': 0}
ans = {}


def load(m):
    at = LOADS + (state['load'] % NSLOT) * SLOT
    state['load'] += 1
    calls.append('6cb53 %x %x %x' % (m.reg('eax'), m.reg('edx'), at))
    m.set_reg('eax', at)


def journey(m):
    calls.append('9cec4 %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), e.stack_arg(0)))
    m.set_reg('eax', ans['journey'])
    m.pop_args = 4


def ask(m):
    calls.append('7ddc9 %x' % m.reg('eax'))
    m.w8(0x196271, ans['yes'])


def vga(m):
    # the VGA page's clear (it lies inside the code object in the flat
    # layout): a call; the other checked memsets run
    if m.reg('eax') != 0xa0000:
        return emu.PASS
    calls.append('a0040 %x %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), e.stack_arg(0),
                                              e.stack_arg(1)))
    m.pop_args = 8


def enter(m):
    # 876AD: the place entered; it turns the player (the heading word
    # +9Bh of the player at PLY), which 9C3E7 then sets or puts back
    calls.append('876ad %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx')))
    m.w16(PLY + 0x9b, 0x5a5a)


e.stub(0x876ad, enter)
e.stub(0xa0040, vga)
e.stub(0x6cb53, load)
e.stub(0x9cec4, journey)
e.stub(0x7ddc9, ask)
for a, regs in ((0x69938, ('eax', 'edx', 'ebx')), (0xcd367, ('eax',)), (0xcdd81, ('eax',)), (0x4ff2e, ()),
                (0x1dd39, ('eax',)), (0x1df08, ('eax',)), (0x1dfa2, ()), (0x3ec2a, ('eax', 'edx')),
                (0x3f09f, ('eax', 'edx')), (0x7f1e3, ('eax',)), (0x9cc3f, ()),
                (0x9a6d0, ('eax', 'edx')), (0x4ab2f, ('eax',)), (0x3cca3, ())):
    e.record(a, '%x' % a, calls, regs=regs)
e.record(0x7f2a8, '7f2a8', calls, regs=('eax',), ret=lambda: ans['afford'])
e.record(0x14b45b, '14b45b', calls, regs=('eax', 'edx'), ret=lambda: ans['height'])
e.record(0x3c6f1, '3c6f1', calls, regs=(), ret=lambda: ans['left'])
e.fatal_box('E', calls)
# real heap blocks for the art; made once after boot, kept by every
# case's restore
BLOCKS = [e.call(0xa00af, eax=0x40, edx=0x17743d, ebx=0x59) for _ in range(12)]
r = random.Random(SEED)


def case(n, aim=None):
    del calls[:]
    state['load'] = 0
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(LOADS, bytes(fill(seed ^ 1, NSLOT * SLOT)))
    e.write(SCREEN, bytes(fill(seed ^ 2, 0x10000)))
    e.write(PLY, bytes(fill(seed ^ 3, 0x1000)))
    e.write(OBJS, bytes(0x1000))
    e.write(BUFS, bytes(fill(seed ^ 4, 0x1000)))
    e.write(WORK, bytes(fill(seed ^ 5, 0x10000)))
    e.write(0x1903a4, bytes(fill(seed ^ 7, 0x40)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    # each art pointer its own block (a block freed twice corrupts the
    # heap), or 0, or the freed mark
    blocks = r.sample(BLOCKS, 12)

    def ptr():
        b = blocks.pop()
        return r.choice([b] * 4 + [0, FREED])

    sub = r.choice(['plot', 'plot', 'cast', 'fare', 'zoom', 'known', 'clock', 'eighth']) if aim == 'edge' else None
    op = r.choice(['open'] * 3 + ['exit'] * 3 + ['mapclick'] * 4 + ['region'] * 3 + ['option'] * 3 +
                         ['cancel', 'teleport', 'teleport', 'begin', 'begin', 'begin', 'submap', 'submap', 'where',
                          'known', 'known', 'place', 'place'])
    ans['afford'] = r.choice([0, 1, 1])
    ans['journey'] = r.choice([0xffffffff, r.randrange(20000), r.randrange(20000), 0])
    ans['height'] = r.getrandbits(32)
    ans['left'] = r.choice([0, 0, 0, BUFS])
    ans['yes'] = r.choice([0, 1, 1, 2])
    # the screen: the row table, the clip, the pen
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    clip = r.choice([(0, 0, 320, 200)] * 3 + [(r.randrange(20), r.randrange(20), r.randrange(250, 330),
                                                r.randrange(150, 210))])
    for i, v in enumerate(clip):
        w(0x142940 + 4 * i, 4, v)
    w(0x142928, 8, r.getrandbits(64))
    w(0x143550, 4, SCREEN)
    w(0x195c44, 4, WORK)
    # modes and flags
    w(0x196274, 1, r.choice([0, 0x13, 0x13, 8, r.getrandbits(8)]))
    w(0x19626f, 1, r.choice([0, 0x13, r.getrandbits(8)]))
    w(0x1789fa, 1, r.choice([1, 1, 1, 0, r.getrandbits(8)]))
    w(0x196272, 1, r.getrandbits(8))
    w(0x187ca8, 1, r.getrandbits(8))
    w(0x196280, 1, r.choice([0, 0, 1]))
    w(0x195b14, 4, r.choice([0, 0, 0, 1, 0x100]))
    w(0x1962a2, 1, r.choice([0, 0, 0, 1]))
    for a in (0x1962a8, 0x1962a9, 0x196294, 0x19629b, 0x190ce7, 0x190ce5, 0x190ce8):
        w(a, 1, r.getrandbits(8))
    w(0x195d48, 4, r.getrandbits(32))
    w(0x1aa698, 4, r.getrandbits(32))
    w(0x196808, 4, r.getrandbits(32))
    w(0x12b508, 1, r.getrandbits(8))
    w(0x178a0e, 2, r.getrandbits(6) if r.random() < 0.8 else r.getrandbits(16))
    w(0x12ac00, 1, r.choice([0, 1, 1, 2, 3, r.getrandbits(8)]))
    w(0x196279, 1, r.choice([0, 0, 0, 1, 2]))
    # the player, its class, the camera, the location object and block
    w(0x195be0, 4, PLY)
    w(0x195bec, 4, PLY + 0x200)
    w(0x195aa4, 4, PLY + 0x300)
    w(0x195a98, 4, PLY + 0x400)
    w(0x195ac4, 4, PLY + 0x500)
    w(0x195bdc, 4, PLY + 0x600)
    w(PLY + 0x43, 1, r.choice([0, 0, 8, r.getrandbits(8)]))
    w(PLY + 0x200 + 4, 2, r.getrandbits(16))
    w(PLY + 0x78, 4, r.choice([0, 0, 7]))
    w(PLY + 0x600 + 0x22, 1, r.choice([0, 0, 1, 2]))
    w(0x195bf4, 4, r.getrandbits(32))
    w(0x195998, 4, r.choice([r.getrandbits(32), 0]))
    # the fare's membership tree (70308): the player object, sometimes a
    # membership under it
    w(0x195aa0, 4, OBJS)
    if r.random() < 0.3:
        w(OBJS + 0x100, 1, 0xa)
        w(OBJS + 0x149, 1, r.choice([0x40, 0x41, 0, 0x91]))
        w(OBJS + 0x3f, 4, OBJS + 0x100)
    w(0x1aa680, 4, r.choice([0, 59, 1439, 1440, r.randrange(20000), r.getrandbits(32)]))
    w(0x1aa674, 4, r.choice([0, 0, 3, 30, r.randrange(200)]))
    w(0x1aa678, 4, r.getrandbits(25))
    w(0x1aa67c, 4, r.getrandbits(24))
    # the map's state
    region = r.choice([0, 0, r.choice(REGIONS), 0x3e, 0x14, 1, 2, 0x11, r.getrandbits(8)])
    w(0x190ce4, 1, region)
    nsub = r.choice([0, 0, 1, 2, 3, 4, r.getrandbits(8)])
    w(0x1aa6a4, 1, nsub)
    w(0x1aa6a5, 1, r.getrandbits(8))
    w(0x1aa684, 4, r.choice([0x188994, 0x18899c, 0x1889ac, BUFS + 0x800]))
    w(0x1aa6a6, 1, r.getrandbits(8))
    w(0x196268, 1, r.choice([region - 1 & 0xff, r.randrange(64), r.getrandbits(8)]))
    w(0x1788e3, 1, r.choice([0xff, 0xff, r.getrandbits(8), 0]))
    w(0x195ae8, 1, r.choice([0, 0, 8, r.getrandbits(8)]))
    w(0x46c, 4, r.getrandbits(32))
    w(0x190cac, 4, r.getrandbits(32))
    w(0x1aa688, 4, r.getrandbits(32))
    w(0x1aa68c, 4, r.getrandbits(32))
    w(0x1aa664, 4, r.getrandbits(32))
    w(0x190d64, 2, r.getrandbits(16))
    w(0x190d66, 2, r.getrandbits(16))
    for a in (0x195be8, 0x1aa6a0, 0x1aa66c, 0x195b5c, 0x1aa670, 0x1aa64c, 0x1aa650, 0x1aa654, 0x1aa658, 0x1aa65c,
              0x1aa660, 0x1aa668):
        w(a, 4, ptr())
    if sub is not None:
        op = {'plot': 'region', 'cast': 'region', 'fare': r.choice(['open', 'option']), 'zoom': 'mapclick',
              'known': 'known', 'clock': 'begin', 'eighth': r.choice(['teleport', 'begin'])}[sub]
    plot_arg = r.choice([x - 1 for x in REGIONS if x - 1 not in (0, 1, 0x10)])
    # the whole map for the click (TRAV0I01's pixels, in a slot)
    whole_at = LOADS + (NSLOT - 1) * SLOT
    e.write(whole_at, WHOLE[:0xfa00])
    if op == 'mapclick' and r.random() < 0.7:
        w(0x1aa66c, 4, whole_at)
        if r.random() < 0.6:
            region = 0
            w(0x190ce4, 1, 0)
    # the mouse: on a region's colour of the whole map, anywhere, on
    # the quarters' edges
    k = r.random()
    if k < 0.4:
        i = r.choice(COLOURED)
        mx, my = i % 320, i // 320
    elif k < 0.6:
        mx, my = r.choice([0x94, 0x95, 0x96, r.randrange(320)]), r.choice([0xb9, 0xba, 0xbb, r.randrange(200)])
    else:
        mx, my = r.randrange(-5, 330), r.randrange(-5, 210)
    w(0x12ac04, 2, mx)
    w(0x12ac06, 2, my)
    # the locations: around the region's origin (or the sub-map's)
    nloc = r.choice([0, 1, 5, 20, 40]) if sub is None else r.choice([2, 5, 20])
    rr = region - 1 & 0xff if r.random() < 0.5 else region
    if sub in ('plot', 'cast'):
        rr = plot_arg + 1
    ox, oy = ORIGINS[rr & 0x3f]
    recs = bytearray(fill(seed ^ 8, 0x11 * 41))
    for i in range(nloc):
        px, pz = r.randrange(-20, 340), r.randrange(-20, 180)
        if r.random() < 0.05:
            px, pz = 0x8b - 0xc, 0xa5 - 1
        if sub in ('plot', 'cast') and i == 0:
            px, pz = r.randrange(0, 250), r.randrange(0, 140)
        if sub == 'cast' and i == 1:
            pz = -1   # just above the map's top: its row 0FFFFh + 1 is 0 as a word
        x = (((ox + px) << 15) + r.randrange(0x8000)) & 0x1ffffff
        z = (((0x1f3 - oy - pz) << 15) - r.randrange(0x8000)) & 0xffffff
        kind = r.randrange(32)
        x4 = x | (kind << 25) | (r.getrandbits(2) << 30)
        recs[0x11 * i + 4:0x11 * i + 8] = x4.to_bytes(4, 'little')
        recs[0x11 * i + 8:0x11 * i + 12] = z.to_bytes(4, 'little')
        recs[0x11 * i + 7] = ((x4 >> 24) & 0x3f) | r.choice([0x40, 0x40, 0xc0, 0x80, 0])
        if i == 0:
            loc0 = (px, pz, x, z)
    e.write(LOCS, bytes(recs))
    w(0x196a9c, 4, LOCS)
    w(0x196a28, 4, r.choice([nloc] * 6 + [0, 0xffffffff]))
    w(0x1889bd, 4, r.choice([r.randrange(max(nloc, 1)), 0, 0xffffffff, r.randrange(max(nloc, 1))]))
    w(0x1889bc, 1, r.getrandbits(8))
    # the player's position near a location or anywhere
    pos = PLY + 0x300
    w(pos + 7, 4, r.choice([((ox + r.randrange(320)) << 15) & 0xffffffff, r.getrandbits(32)]))
    w(pos + 0xf, 4, r.choice([((0x1f3 - oy - r.randrange(160)) << 15) & 0xffffffff, r.getrandbits(32)]))
    arg = 0
    if op == 'open':
        arg = r.choice([0, 1, 1, 0x64, r.getrandbits(32)])
    elif op == 'exit':
        arg = r.choice([0, 1, 0x64, 0x64, r.randrange(10)])
    elif op == 'region':
        arg = r.choice([0, 1, 0x10, r.choice(REGIONS) - 1, r.choice(REGIONS) - 1, 0x3d, 0x13, r.getrandbits(8)])
    elif op == 'option':
        arg = r.randrange(10)
    elif op == 'submap':
        arg = r.randrange(5)
    elif op == 'place':
        arg = r.choice(list(range(10)) + [0xffffffff])
    elif op == 'cancel':
        arg = r.choice([0x9c229, 0x9c27f])
    if sub in ('plot', 'cast'):
        arg = plot_arg
        w(0x195ae8, 1, 8)
        w(0x1788e3, 1, 0xff)
        w(0x196a28, 4, nloc)
        px, pz = loc0[0], loc0[1]
        if sub == 'cast':
            w(0x142940, 4, 0)
            w(0x142944, 4, 0)
            w(0x142948, 4, 320)
        elif r.random() < 0.5:
            w(0x142948, 4, px + 0xc)     # the place on the clip's right edge
        else:
            w(0x142944, 4, pz + 1)       # on its top edge
    elif sub == 'fare':
        w(0x1789fa, 1, 1)
        w(0x196274, 1, 0)
        w(0x19626f, 1, 0)
        w(0x196280, 1, 0)
        w(0x195b14, 4, r.choice([0, 0x100]))
        w(PLY + 0x78, 4, r.choice([7, 1]))
        ans['afford'] = 0
        if op == 'open':
            arg = 1
            w(0x178a0e, 2, 0x18 | r.getrandbits(3))
        else:
            arg = r.choice([2, 3])
            w(0x178a0e, 2, r.choice([0, 4]) | r.getrandbits(2) | r.getrandbits(2) << 4)
            w(0x12ac00, 1, 1)
            w(0x196279, 1, 0)
    elif sub == 'zoom':
        w(0x12ac00, 1, 2)
        w(0x196279, 1, 0)
        w(0x190ce4, 1, r.choice(REGIONS))
        w(0x12ac04, 2, r.choice([0x117, 0x116, 0x118, 0x28, 0x27, r.randrange(320)]))
        w(0x12ac06, 2, r.choice([0x8c, 0x8b, 0x8d, 0x20, 0x1f, r.randrange(200)]))
    elif sub == 'known':
        w(0x12ac00, 1, 1)
        w(0x196279, 1, 0)
        w(0x190ce4, 1, r.choice(REGIONS))
        w(0x12ac04, 2, r.choice([0x94, 0x95]))
        w(0x12ac06, 2, r.choice([0xb9, 0xba, 0xbb]))
    elif sub in ('clock', 'eighth'):
        w(0x12ac00, 1, 1)
        w(0x196279, 1, 0)
        ans['left'] = 0
        ans['journey'] = r.randrange(1, 20000)
        w(0x1962a2, 1, 0)
        w(0x196280, 1, 0)
        w(PLY + 0x43, 1, 0)
        w(0x195be0, 4, PLY)
        w(0x196a9c, 4, LOCS)
        if sub == 'clock':
            w(0x178a0e, 2, 1 | r.getrandbits(4) << 2)
            minutes = r.randrange(1000) * 0x5a0 + r.choice([0x438, 0x437, 0x439, r.randrange(0x5a0)])
            w(0x195bf4, 4, minutes)
            w(0x195998, 4, minutes - r.choice([0x168, 0x169, 0x167]))
        else:
            # the place's compass eighth on a boundary (C808D's heading
            # / 4 at 20h mod 40h): the player put where it is
            _, _, x1, z1 = loc0
            w(0x1889bd, 4, 0)
            for _ in range(4000):
                x0, z0 = x1 + r.randrange(-0x400000, 0x400000), z1 + r.randrange(-0x400000, 0x400000)
                a = e.call(0xc808d, eax=x0 & 0xffffffff, edx=z0 & 0xffffffff, ebx=x1, ecx=z1)
                if (a >> 2) & 0x3f == 0x20:
                    break
            w(pos + 7, 4, x0)
            w(pos + 0xf, 4, z0)
    if aim == 'top':
        # faults: the screen, the player or the location near the top
        k = r.choice(['player', 'loc', 'block', 'map'])
        top = emu.MEM_TOP
        if k == 'player':
            w(0x195be0, 4, top - r.choice([0x10, 0x40, 0x7a, 0x9c]))
        elif k == 'loc':
            w(0x196a9c, 4, top - r.choice([4, 8, 0x40]))
        elif k == 'block':
            w(0x195bdc, 4, top - r.choice([0x20, 0x21, 0x22]))
            op, arg = 'place', r.randrange(10)
        else:
            w(0x1aa66c, 4, top - r.choice([1, 100, 64000]))
            op = 'mapclick'
    entry = {'open': 0x9a993, 'exit': 0x9b2e2, 'mapclick': 0x9bd31, 'region': 0x9b81a, 'option': 0x9bea6,
             'cancel': arg, 'teleport': 0x9c29c, 'begin': 0x9c3e7, 'submap': 0x9d487, 'where': 0x9d6f8,
             'known': 0x9d8bd, 'place': 0x874c0}[op]
    try:
        v = e.call(entry, eax=arg, budget=200_000_000)
        result = 'ok %x' % (v & 0xffffffff) if op == 'open' else 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    except emu.GameExit:
        result = 'exit'
    dig = [fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
           fnv(e.read(LOADS, NSLOT * SLOT)), fnv(e.read(SCREEN, 0x10000)),
           fnv(e.read(0x142900, 0xd00)), fnv(e.read(PLY, 0x1000)), fnv(e.read(LOCS, 0x11 * 41)),
           fnv(e.read(0x12b500, 0x10))]
    print('tb %d %x %s %x | %x %x %x %x %x | %s | %s | %s | %s | %s' % (
        n, seed, op, arg, ans['afford'], ans['journey'], ans['height'], ans['left'], ans['yes'], bytes(recs).hex(),
        ' '.join(writes),
        ' ; '.join(calls) or '-', result, ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random(SEED * 1000 + 1)
for n in range(count, count + count // 10):
    case(n, 'top')
# aimed at the edges the random cases rarely reach: the plotted place on
# the clip's edges, the fare refused, the zoom's and the quarters' edges,
# the inn's hour and the level's 168h, the compass eighth's boundary
r = random.Random(SEED * 1000 + 2)
for n in range(count + count // 10, count + count // 10 + count // 5):
    case(n, 'edge')
