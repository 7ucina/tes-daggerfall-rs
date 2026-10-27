"""qinit.c's quest set-up 332F7 with its item 32EC8, foe 3323C and
record-object 336EE initialisers and the membership count 1CBBD
(tests/qinit.rs), on a region-backed object session (regionworld.py,
region 17: MAPS.BSA open, the region's location tables read) with
MONSTER.BSA and CLASS00..18.CFG added to the disk tables and MONSTER.BSA
open, a snapshot restored before each case.

Each case builds a synthetic quest block (its bytes are in the line: no
game text), a faction tree, the player's memberships, the quest-item
table and the action-text digits, the building kinds (504D8's table,
the factions' +2F/+31, the building the player is in), the current
location's buildings (synthetic), then calls 332F7 on it. Places 31B8A
and people 32A05 run for real on the region's real locations: 87F76,
1E3D3, 87E68 and 86397 all run (the map table is the region's; a place
drawing locations past 300 times in a run is stopped at the 301st draw -
in the game it never ends - where the port gives up too: a 'bound' line,
compared like a fault line);
creature
creation's own hooks are stubbed as in gen_creature.py, and 78566's stale
class word is logged on entry. Everything else runs for real.

Then the quest file loader 4BDB7 on every 12th real quest in ARENA2 by
name (every 3rd of them through 4C242, the start of a picked file), and on
a few names it refuses (empty, N0C00Y01.QBN, a missing file, a quest
already running); then a new game's start 4BCFA, every "_*.qbn" of
ARENA2 loaded (its result 0, the blocks in the heap's digest), and the
location a map item reveals 880F8 (maplogic.c: one of the region's
locations rolled, read by 1E3D3 into a frame at MAPBUF, the line's
result). The clocks 2C589 and the offer 4C075 run for real
(their screens and the terrain stubbed, below). Its other callees are
stubbed: the quest message 4A748 (L; 1D766
runs for real, appending to RUMOR.DAT), message 3F09F (S),
the map marker 45E45 (V); the error box 50069 ends the game
(the case is 'exit'). The line holds only the name; the result is the
block, digested over the file's length.

Line: case seed | setup | block hex, or load:NAME / pick:NAME | areas |
result calls | stales |
digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402
from regionworld import RegionWorld  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
MAPBUF = 0x3F0100  # 880F8's frame
BOOK, TEX, MSG = 0x330000, 0x370000, 0x372000
QB, QBSIZE = 0x340000, 0x800
QITEMS, TEXT = 0x34C000, 0x34E000
# locations: the current one's buildings at +0, building records at +400,
# the quest list at +600; scripted ones at +800 / +1000 (buildings,
# object +300, block +400, count +7FC)
LOCS = 0x350000
PSIZE = 0x200
SIZES = [0x13, 0x10, 0x10, 0x14, 0x18, 0x10, 0x21, 0xE, 0x57]

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')
REAL = sorted(f for f in os.listdir(ARENA2) if f.upper().endswith('.QBN'))[::4]
EDGE = ['', 'n0c00y01.qbn', 'NOSUCH00.QBN', 'running', REAL[1].lower(), 'running', 'starts', 'starts', 'starts'] + ['map'] * 8
# the logbook (32 quest numbers at +47, entries at +87), the loader's
# region source (+12 of [195A9C])
LOG = 0x3B0000

# the real locations of region 17 (Daggerfall), 87F76 / 1E3D3's map
REGION = 17
# PART 'qcom' runs the terrain lookup 20057 for real: its session also has
# POLITIC, CLIMATE and REGFLAT (regionworld's tables=True); the other parts
# answer the terrain with a formula written over 20057 (below)
rw = RegionWorld(sys.argv[1], sys.argv[2], REGION, tables=globals().get('PART') == 'qcom')
e, d = rw.e, rw.d
for f in ['MONSTER.BSA'] + ['CLASS%02d.CFG' % i for i in range(19)]:
    e.write(NAME, f.encode() + b'\0')
    e.call(0x6D491, eax=NAME)
e.write(NAME, b'MONSTER.BSA\0')
bsa = e.call(0x12e04, eax=NAME, edx=0, ebx=0)
e.w32(0x195AC8, bsa)
e.w32(0x195C44, MSG)
# (the terrain's code, below, goes in before the snapshot)
TERMS = 0x7f0000
if globals().get('PART') != 'qcom':
    e.write(0x20057, bytes.fromhex('5251' '89d1' 'c1e90b' 'c1e80c' '31c8' '31d2' 'b909000000' 'f7f1' '89d0'
                                   'ff05') + TERMS.to_bytes(4, 'little') + bytes.fromhex('595ac3'))
snap = dos.Snapshot(e, d)


def kinds(g):
    """How many kinds group g's template list has (the itemgen port gives
    None past the list, where the original's template check (5DF8A) calls
    the fatal error box 50069, which exits the game with code 10)."""
    lst = e.u32(0x185F88 + 4 * g)
    n = 0
    while lst and e.u16(lst + 2 * n) != 0xFFFF:
        n += 1
    return n


KINDS = {g: kinds(g) for g in range(0x1C)}
calls = []
e.record(0x135d00, 'T', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: TEX)
e.record(0x135e39, 'W', calls, regs=())
e.record(0xcdc99, 'X', calls, regs=('eax',))
e.record(0x62700, 'A', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x614fb, 'E', calls, regs=('eax',))
e.record(0x4d195, 'O', calls, regs=('eax',))
e.record(0x60430, 'M', calls, regs=('eax', 'edx'))
e.record(0x6077f, 'R', calls, regs=('eax', 'edx'))
e.record(0x5f75b, 'B', calls, regs=('eax', 'edx'))
e.fatal_box('Err', calls)
e.record(0x77960, 'P', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: 1)
def count_draw(m):
    # 87E68 runs; a place that fits nowhere draws forever (as in the
    # game): stopped at the 301st draw of the run, where the port gives up
    # too (area::DRAW_LIMIT, Machine::count_bound) - a 'bound' line
    draws[0] += 1
    if draws[0] > 300:
        m.bounded = '87e68'
        m.uc.emu_stop()
    return emu.PASS


draws = [0]
e.stub(0x87e68, count_draw)

# aim block 3's scripted areas (off elsewhere: the real routines run):
# 1E3D3 (G: EAX area, EDX the location 87E68 drew) gives location A
# (LOCS+800, its count at +7FC, object +300, block +400) for an even
# index, B (LOCS+1000) for an odd one (block 4: B for index % K == K - 1,
# K in the line); 86397 only clears the area
script = [False, 2]


def area_index(m):
    if not script[0]:
        return emu.PASS
    area, i = m.reg('eax'), m.reg('edx')
    calls.append('G %x' % i)
    lst = LOCS + (0x1000 if i % script[1] == script[1] - 1 else 0x800)
    for at, v in ((4, m.u32(lst + 0x7FC)), (8, lst), (0xC, lst + 0x300), (0x10, lst + 0x400)):
        m.w32(area + at, v)


def area_go(m):
    if not script[0]:
        return emu.PASS
    m.write(m.reg('eax'), bytes(0x14))


e.stub(0x1e3d3, area_index)
e.stub(0x86397, area_go)
# the clocks 2C589 starts and the offer 4C075 run for real: a clock's
# travel time asks the terrain at every step (20057 answers
# ((x >> 12) ^ (z >> 11)) % 9 as code, gen_travel.py's, counting its calls
# at TERMS); the offer's screens are stubbed: the picture screen 51DCF
# (Y: EAX picture, EBX text, ECX 1 asks - answered from the seed - or 0
# shows), the VGA clear (Z, the memset at 4C159 only), 4FF2E (Q); the
# box 7DE23 (U: sets mode 8 and the answer [196271]) and its wait 7CD98,
# 3F358, 81425 (C, D, I) and CDD81 (N: mode 0 again), the message 3EDF4
# (M3; the offer's call only); the terrain's code went in above
e.record(0x2001f, 'H2', calls, regs=())   # the terrain under the player
e.record(0x51dcf, 'Y', calls, regs=('eax', 'ebx', 'ecx'), ret=lambda: answer[0])
e.record(0xa0040, 'Z', calls, regs=('eax', 'edx', 'ebx'), pop=8, unless=lambda ret: ret != 0x4c15e)
e.record(0x4ff2e, 'Q', calls, regs=())


def ask_box(m):
    calls.append('U %x' % m.reg('eax'))
    m.w8(0x196274, 8)
    m.w8(0x196271, 1 if answer[0] else 2)


def box_wait(m):
    calls.append('N %x' % m.reg('eax'))
    m.w8(0x196274, 0)


e.stub(0x7de23, ask_box)
e.record(0x7cd98, 'C', calls, regs=())
e.record(0x3f358, 'D', calls, regs=())
e.record(0x81425, 'I', calls, regs=())
e.stub(0xcdd81, box_wait)
e.record(0x3edf4, 'M3', calls, regs=('eax', 'edx', 'ebx'), unless=lambda ret: ret != 0x4c226)


def quest_message(m):
    """4A748 (1D766, the quest told as a rumour, runs for real): the quest
    message into 190FE4, a synthetic text."""
    calls.append('L %x %x' % (m.reg('eax'), m.reg('edx')))
    m.write(0x190fe4, b'Q%x news\0' % (m.reg('edx') & 0xFFFF))


e.stub(0x4a748, quest_message)
e.record(0x3f09f, 'S', calls, regs=('eax', 'edx'))
e.record(0x45e45, 'V', calls, regs=('eax',), ret=lambda: 0)
answer = [1]
stales = []


def enter_create(m):
    stales.append(m.u32(m.reg('esp') - 0x20))
    return emu.PASS


e.stub(0x78566, enter_create)


def block(n):
    """The quest block's bytes: fill(), then the header and records."""
    b = bytearray(fill(n * 3 + 1, QBSIZE))
    w16 = lambda a, v: b.__setitem__(slice(a, a + 2), (v & 0xFFFF).to_bytes(2, 'little'))
    w32 = lambda a, v: b.__setitem__(slice(a, a + 4), (v & 0xFFFFFFFF).to_bytes(4, 'little'))
    w16(0, r.randrange(256))
    counts = {0: r.choice([0, 1, 2, 4, 6]), 3: r.choice([0, 1, 2, 3]), 4: r.choice([0, 1, 2]),
              7: r.choice([0, 0, 1, 2]), 8: r.choice([0, 1, 2, 4])}
    for k, off in ((0, 0x10), (3, 0x16), (4, 0x18), (7, 0x1E), (8, 0x20)):
        w16(off, counts[k])
    at = 0x40
    for k in range(9):
        w16(0x24 + 2 * k, at)
        at += SIZES[k] * counts.get(k, 0)
    for i in range(counts[0]):
        rec = 0x40 + SIZES[0] * i
        kind = r.random()
        if kind < 0.3:                                   # gold
            b[rec + 2] = (b[rec + 2] | 2) & 0xFF
            if r.random() < 0.6:
                w16(rec + 5, -1)
            else:
                lo = r.choice([0, 1, 10, 100, -5])
                w16(rec + 5, lo)
                w16(rec + 3, lo + r.choice([0, 1, 50, 1000]))
        elif kind < 0.45:                                # a quest item
            b[rec + 2] &= 0xFD
            w16(rec + 3, 100)
            w16(rec + 5, r.randrange(4))
        else:
            b[rec + 2] &= 0xFD
            g = r.choice([-1, -1, 2, 3, 9, 0x1B, r.randrange(0x1C)])
            w16(rec + 3, g)
            # a given kind only where the group has templates and the kind
            # is in its list (a random group with a given kind is allowed
            # for kind 0, which every group with templates has)
            if g >= 0 and KINDS[g] and r.random() < 0.6:
                w16(rec + 5, r.randrange(KINDS[g]))
            elif g < 0 and r.random() < 0.3:
                w16(rec + 5, 0)
            else:
                w16(rec + 5, -1)
            if r.random() < 0.3 and KINDS[9] > 5:
                w16(rec + 3, 9)
                w16(rec + 5, 5)
            w16(rec + 0x11, r.choice([0, 0, r.randrange(1, 0x1000)]))
    places = 0x40 + SIZES[0] * counts[0]
    for i in range(counts[3]):
        rec = places + SIZES[3] * i
        kind = r.choice([0x15, -8, -1, -1, -2, -4, -7, -5, -4, -3, -6, 0x11, 0xB, 0xB, 0x14, 0x15, 0x28, r.randrange(-20, -8),
                         r.randrange(0x18)])
        w16(rec + 4, kind)
        # +02: the low byte picks the location (0 here, FFh either, else
        # another), the high one the search (bit 8 strict) and 600h the
        # building flag wanted
        if r.random() < 0.7:
            w32(rec + 0xC, 0)
        w16(rec + 2, r.choice([0, 0, 0, 0, 0, 1, 0xFF, r.randrange(256)]) |
            r.choice([0, 0, 1, 2, 4, 6, 3, r.randrange(256)]) << 8)
        if kind in (-7, -5, -3) or (kind == -4 and r.random() < 0.6):
            # mostly an earlier place (a later one's +0C is not cleared
            # yet: garbage the original reads), or itself (another pass)
            w16(rec + 6, r.choice([r.randrange(i + 1)] * 4 + [i, r.randrange(counts[3]), r.randrange(-2, 8)]))
        elif kind == -4:
            w16(rec + 6, 10000)
        elif kind == -2:
            w16(rec + 6, r.choice([10, 10, 4, 7, 0xE, 0xF, r.randrange(16)]))
        else:
            w16(rec + 6, r.choice(fids + [r.randrange(0x400), 0]))
    people = 0x40 + SIZES[0] * counts[0] + SIZES[3] * counts[3]
    for i in range(counts[4]):
        rec = people + SIZES[4] * i
        b[rec + 3] = r.choice([0, 1, 1, 1, 2, 3, 0xFF, r.randrange(256)])
        w16(rec + 4, r.choice([0, 0, 0, 1, 2]))
        w16(rec + 6, r.choice([0x11, 0x12, 0x14, 0xB, -1, 0x15, r.randrange(0x18)]))
        w16(rec + 8, r.choice([-1, 0, 1, 2]))
    foes = 0x40 + sum(SIZES[k] * counts.get(k, 0) for k in range(7))
    for i in range(counts[7]):
        b[foes + SIZES[7] * i + 3] = r.choice(list(range(0x2B)) + [0x2B, 0x30, 0x80, 0x85])
    acts = foes + SIZES[7] * counts[7]
    for i in range(counts[8]):
        act = acts + SIZES[8] * i
        w16(act, r.randrange(64))
        for j in range(5):
            ref = act + 6 + 0xF * j
            k = r.random()
            if k < 0.15:
                w32(ref + 1, 0x12345678)
            elif k < 0.3:
                w32(ref + 7, r.choice([-1, -2]))
            else:
                kind = r.choice([0, 3, 4, 7, 7, 1, 6, 8, 0x55, -1])
                # mostly a record that exists (past the section: its
                # 'object' is whatever bytes are there)
                have = counts.get(kind, 0)
                w32(ref + 1, (kind << 8) | (r.randrange(have) if have and r.random() < 0.9 else r.randrange(4)))
                if r.random() < 0.9:
                    w32(ref + 7, r.getrandbits(31))
    table = 0
    if r.random() < 0.5:
        table = 0x700
        for t in range(r.randrange(0, 4)):
            ent = table + 0x1B * t
            b[ent] = r.randrange(1, 256)
            b[ent + 0x14] = r.choice([0, 3, 4, 7, 6, r.randrange(256)])
            w16(ent + 0x15, r.choice([0, 1, 2, -1]))
        # the list ends at the first 0 byte after the entries made
        n_ent = next((t for t in range(5) if b[table + 0x1B * t] == 0), 4)
        b[table + 0x1B * n_ent] = 0
    w32(0x38, table)
    return bytes(b)


def swizzle(qa, qsize, res, seed):
    """The save's quest data swizzle on a quest set up: the quests' parent
    [195A00] made to hold only its object (kind 0Eh; for a synthetic
    block, the bytes before QB), then 2BC80 (to ids) and 2BCCF (back);
    'id' changes the block's number first (each check's error box),
    'del' deletes a child of the quest maps (8DA91) in between."""
    if res in ('exit', 'fault', 'hang', 'bound') or int(res, 16) == 0:
        return '-'
    sr = random.Random(seed)  # its own draws: the cases after are unchanged
    obj, root = qa - 0x47, e.u32(0x195a00)
    e.w8(obj, 0xE)
    e.w32(root + 0x3F, obj)
    e.w32(obj + 0x37, 0)
    mode = sr.choice(['ok', 'ok', 'ok', 'id', 'del', 'del'])
    if mode == 'id':
        flip = sr.choice([0x100, 1])
        e.w16(qa, e.u16(qa) ^ flip)
        mode = 'id%x' % flip
    out = [mode]
    kept = calls[:]
    for addr in (0x2bc80, 0x2bccf):
        calls.clear()
        try:
            e.call(addr, eax=root)
            got = 'ok'
        except emu.GameExit:
            got = 'exit'
        except (emu.Fault, emu.Hang) as x:
            if os.environ.get('QINIT_DEBUG'):
                sys.stderr.write('swizzle %x: %s\n' % (addr, x))
            got = 'fault'
        # a fault leaves the state mid-walk (the port's guard runs on): not compared
        out += [got, ','.join(c.replace(' ', ':') for c in calls) or '-', '- - -' if got == 'fault' else
                '%08x %08x %08x' % (fnv(e.read(qa, qsize)), fnv(e.read(0x1a9b14, 8)),
                                    fnv(e.read(0x1000000, d.arena - 0x1000000)))]
        if got != 'ok':
            break
        if addr == 0x2bc80 and mode == 'del':
            kids, o = [], e.u32(e.u32(0x1959a8) + 0x3F)
            while o:
                kids.append(o)
                o = e.u32(o + 0x37)
            j = sr.randrange(len(kids)) if kids else -1
            out.append('%d' % j)
            if kids:
                e.call(0x8da91, eax=kids[j])
    calls[:] = kept
    return ' '.join(out)


# aim block 1, after every other case (the lines before it are unchanged;
# its draws come from r after theirs): a quest of one person whose
# location 87F76 loads - even j a town of kind -1 (+04 0, the kind rolled;
# +03 2, retry 1), odd j a dungeon of a kind region 17 has two of (+04 1,
# kind 2 or 0Ah; +03 3, retry 2) with the world's +1Bh set to one of
# them (probed by loading it first), so retry 1's "not the player's"
# would draw again where retry 2 takes it
AIM = 80
# aim block 2, after block 1: one place (+04 already -6, +02 low byte 1:
# another location) set up after the region was changed to 31 or 61 by the
# real 1DD39 - maps with locations but none of a type under 3, so 87E68
# reads nothing and only lets the area go (86397), and the place answers 0
AIM2 = 12
# aim block 3, after block 2, on its own stream (seed * 1000 + 3): one
# place, +02 101h (bit 8, the strict search, and another location), +04
# -1, in scripted areas (above): A's buildings all fit the strict search
# and a running quest uses every one of their ids, B's fit nothing - so
# 31B8A's collision count rises on A draws and is tested on B draws, and
# meets 31h/32h on a B draw in about half the cases (the edge of its 50)
AIM3 = 40
# aim block 4, after block 3, on its own stream (seed * 1000 + 4): the
# same with B rare (K 100..200) and A's building records of kinds under
# 11h, so after +04 becomes -6 (a B draw past 50 collisions) A draws go on
# colliding: the count restarts at 0 there, and 100 collisions take the
# building anyway
AIM4 = 24
MAIN = count + len(REAL) + len(EDGE)
PROBE = 0x3A0000
# PART 'qcom' (gen_qcomload.py, tests/vectors/qcomload.txt): the quest
# interpreter 29958 on a quest of one type-8 action (load the quest
# s%07d.qbn of a number in [+1Ch, +2Bh]: qcom's Loader), its numbers among
# the real S quests (some missing), so the set-up's area loads 87F76 /
# 1E3D3 / 86397 run for real from qcom; its own stream (seed * 1000 + 5),
# each case the main block's set-up with no aim
PART = globals().get('PART', 'main')
QCOM = 60
S_NUMS = sorted(int(f[1:8]) for f in os.listdir(ARENA2)
                if f.upper().startswith('S') and f.upper().endswith('.QBN') and f[1:8].isdigit())


def qcom_block(b):
    """One type-8 action (section 8 at +40h), its first slot's condition
    always true (+0Dh = -1), the numbers +1Ch..+2Bh, no message (FFFFh)
    or one shown through 3F09F (8000h | n)."""
    b = bytearray(b)
    w16 = lambda a, v: b.__setitem__(slice(a, a + 2), (v & 0xFFFF).to_bytes(2, 'little'))
    w32 = lambda a, v: b.__setitem__(slice(a, a + 4), (v & 0xFFFFFFFF).to_bytes(4, 'little'))
    for off in (0x10, 0x12, 0x14, 0x16, 0x18, 0x1A, 0x1C, 0x1E):
        w16(off, 0)
    w16(0x20, 1)
    for k in range(9):
        w16(0x24 + 2 * k, 0x40)
    act = 0x40
    w16(act, 8)
    w16(act + 2, r.choice([0, 0, 0, 2]))
    w32(act + 0xD, 0xFFFFFFFF)
    lo = r.choice(S_NUMS + [14, 19, 23])
    w32(act + 0x1C, lo)
    w32(act + 0x2B, lo + r.choice([0, 0, 0, 1, 2]))
    w16(act + 0x51, r.choice([0xFFFF, 0xFFFF, 0x8000 | r.randrange(0x400)]))
    return bytes(b)


def aim_block(b, j):
    b = bytearray(b)
    w16 = lambda a, v: b.__setitem__(slice(a, a + 2), (v & 0xFFFF).to_bytes(2, 'little'))
    for off in (0x10, 0x12, 0x14, 0x16, 0x18, 0x1A, 0x1C, 0x1E, 0x20):
        w16(off, 1 if off == 0x18 else 0)
    for k in range(9):
        w16(0x24 + 2 * k, 0x40 + (SIZES[4] if k > 4 else 0))
    b[0x38:0x3C] = bytes(4)
    rec = 0x40
    if j % 2 == 0:
        b[rec + 3] = 2
        w16(rec + 4, 0)
        w16(rec + 6, -1)
    else:
        b[rec + 3] = 3
        w16(rec + 4, 1)
        w16(rec + 6, 2 if j % 4 == 1 else 0xA)
    w16(rec + 8, r.choice([-1, 0, 1]))
    return bytes(b)


def aim2_block(b):
    b = bytearray(b)
    w16 = lambda a, v: b.__setitem__(slice(a, a + 2), (v & 0xFFFF).to_bytes(2, 'little'))
    for off in (0x10, 0x12, 0x14, 0x16, 0x18, 0x1A, 0x1C, 0x1E, 0x20):
        w16(off, 1 if off == 0x16 else 0)
    for k in range(9):
        w16(0x24 + 2 * k, 0x40 + (SIZES[3] if k > 3 else 0))
    b[0x38:0x3C] = bytes(4)
    w16(0x40 + 2, 1 | r.choice([0, 1, 2, 4]) << 8)
    w16(0x40 + 4, -6)
    return bytes(b)


def aim3_block(b):
    b = bytearray(b)
    w16 = lambda a, v: b.__setitem__(slice(a, a + 2), (v & 0xFFFF).to_bytes(2, 'little'))
    for off in (0x10, 0x12, 0x14, 0x16, 0x18, 0x1A, 0x1C, 0x1E, 0x20):
        w16(off, 1 if off == 0x16 else 0)
    for k in range(9):
        w16(0x24 + 2 * k, 0x40 + (SIZES[3] if k > 3 else 0))
    b[0x38:0x3C] = bytes(4)
    w16(0x40 + 2, 0x101)
    w16(0x40 + 4, -1)
    w16(0x40 + 6, r.choice(fids))
    return bytes(b)


for n in (range(MAIN + AIM + AIM2 + AIM3 + AIM4) if PART == 'main' else range(QCOM)):
    qc = n if PART == 'qcom' else None
    if qc == 0:
        r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 5)
    real = (REAL + EDGE)[n - count] if count <= n < MAIN and qc is None else None
    aim = n - MAIN if MAIN <= n < MAIN + AIM else None
    aim2 = n - MAIN - AIM if MAIN + AIM <= n < MAIN + AIM + AIM2 else None
    aim3 = n - MAIN - AIM - AIM2 if MAIN + AIM + AIM2 <= n < MAIN + AIM + AIM2 + AIM3 else None
    aim4 = n - MAIN - AIM - AIM2 - AIM3 if n >= MAIN + AIM + AIM2 + AIM3 else None
    if aim3 == 0:
        r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 3)
    if aim4 == 0:
        r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 4)
    script[0] = aim3 is not None or aim4 is not None
    script[1] = r.randrange(100, 201) if aim4 is not None else 2
    if aim4 is not None:
        aim3 = aim4   # block 3's set-up
    snap.restore()
    here = None
    if aim is not None and aim % 2:
        # the id word (+1Bh) of a dungeon of the case's kind, then back
        e.w32(emu.RAND_SEED, r.getrandbits(32))
        e.call(0x87f76, eax=PROBE, edx=1, ebx=2 if aim % 4 == 1 else 0xA, ecx=2)
        here = e.u16(e.u32(PROBE + 0xC) + 0x1B)
        snap.restore()
    for a, s in ((TEX, 0x100), (MSG, 0x100), (QB, QBSIZE), (LOCS, 0x2000), (QITEMS, 0x200), (TEXT, 0x100),
                 (LOG, 0x300),
                 (factree.BASE, factree.SIZE * factree.MAX)):
        e.write(a, bytes(s))
    seed = r.getrandbits(32)
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=PSIZE)
    pb = player + 0x47
    e.write(pb, fill(n * 3, PSIZE - 0x47))
    # the region byte names the map 1E3D3 / 87F76 read: the session's
    region = REGION
    # the region's type-0Fh faction names people without one
    spec = factree.random_spec(r, r.randrange(1, 12), focus=region, want=0xF)
    factree.build(e, spec)
    fids = [int(s.split('.')[6], 16) for s in spec.split(';')]
    setup = [(pb + 0x81, 1, r.choice([1, 2, 5, 9, 15, 30])), (pb + 0x40, 2, r.choice([0, 1])),
             (0x195be0, 4, pb), (0x195aa4, 4, player), (0x195aa0, 4, player), (0x195b04, 4, BOOK),
             (0x196293, 1, r.choice([0, 1, 2])), (TEX + 0xC, 4, TEX + 0x20), (player + 0x43, 4, world),
             (0x196268, 1, region), (0x195da4, 4, TEXT), (0x178a10, 4, r.randrange(0x10000))]
    setup += [(0x199788 + 2 * k, 2, s) for k, s in enumerate(SIZES)]
    setup += [(0x195984 + 4 * i, 4, QITEMS + 0x20 * i) for i in range(4)]
    for a, w, v in setup:
        e.write(a, v.to_bytes(w, 'little'))
    for i in range(4):
        e.write(QITEMS + 0x20 * i, fill(n * 3 + 2 + i * 1000003, 0x13))
        e.w32(QITEMS + 0x20 * i + 0xB, 0)  # no object (the swizzle follows it)
    text = bytes(r.choice(b'012345') for _ in range(64))  # at most the 5 slots
    e.write(TEXT, text)
    e.write(BOOK, bytes(256 * 0x59))
    # the spellbook holds every spell id but in a few cases (where the
    # unbounded search for a foe's spell runs off memory)
    nbook = 0 if not real and r.random() < 0.2 else 256
    for i in range(nbook):
        e.w8(BOOK + i * 0x59 + 0x49, i)
    # memberships: kind-0Ah children of the player (+4A faction, rank +47)
    mems = []
    for _ in range(r.choice([0, 0, 1, 2])):
        fid = r.choice(fids + [r.randrange(1, 0x400)])
        rank = r.randrange(10)
        o = e.call(0x8dce3, eax=player, edx=0, ebx=0x20)
        e.w8(o, 0xA)
        e.w16(o + 0x4A, fid)
        e.w8(o + 0x47, rank)
        mems.append('m:%x:%x' % (fid, rank))
    # alliances and enmities (+38 / +44, 3 each), mostly from a membership's
    # faction to another node, which the quest then often names
    linked = []
    for _ in range(r.choice([0, 2, 6, 12, 20])):
        mfid = [int(t.split(':')[1], 16) for t in mems]
        a = fids.index(mfid[0]) if mfid and mfid[0] in fids and r.random() < 0.7 else r.randrange(len(fids))
        b = r.randrange(len(fids))
        linked.append(b)
        link = (factree.BASE + factree.SIZE * a + r.choice([0x38, 0x44]) + 4 * r.randrange(3), 4,
                factree.BASE + factree.SIZE * b)
        e.w32(link[0], link[2])
        setup.append(link)
    b = block(n)
    if aim is not None:
        b = aim_block(b, aim)
    if aim2 is not None:
        b = aim2_block(b)
    if aim3 is not None:
        b = aim3_block(b)
    if qc is not None:
        b = qcom_block(b)
    qa, qsize = QB, QBSIZE
    if real is not None:
        b = b''
    elif linked and r.random() < 0.5:
        b = b[:2] + (fids[r.choice(linked)] & 0xFFFF).to_bytes(2, 'little') + b[4:]
    elif r.random() < 0.7 and fids:
        b = b[:2] + (r.choice(fids) & 0xFFFF).to_bytes(2, 'little') + b[4:]
    elif r.random() < 0.5:
        b = b[:2] + b'\0\0' + b[4:]
    if b:
        e.write(qa, b)
    # the locations' buildings and records (fill(), then the fields that
    # matter as tokens), the quest list with ids in use
    e.write(LOCS, fill(n * 3 + 7, 0x1800))
    toks = []
    wb = e.u32(0x195bdc)
    wid = e.u32(world + 0x1F)
    used = []
    for k, (lst, cnt_at) in enumerate(((LOCS, 0x196a8c), (LOCS + 0x800, LOCS + 0xFFC), (LOCS + 0x1000, LOCS + 0x17FC))):
        cnt = r.choice([8, 20] if real else [0, 1, 3, 8, 20])
        toks.append((cnt_at, 4, cnt))
        for j in range(cnt):
            ent = lst + 6 * j
            num = r.choice([r.randrange(16)] * 7 + [0xFFFF])
            bid = r.randrange(0x30)
            # the flags: 4000h/1000h for people and 31B8A's strict search,
            # 2000h (with a faction's id in the low 10 bits) its loose one,
            # 8000h against [1970DD]
            flag = r.choice([0, 0x4000, 0x1000, 0x5000, 0x2000, 0x6000, 0xA000, 0xE000, r.randrange(0x10000)])
            if flag & 0x2000 and r.random() < 0.6:
                flag = flag & 0xFC00 | r.choice(fids) & 0x3FF
            toks += [(ent, 2, num), (ent + 2, 2, flag), (ent + 4, 2, bid)]
            if k == 0 and r.random() < 0.3:
                used.append((wid & 0xFFFF0000) + bid)
            elif k and r.random() < 0.3:
                used.append((e.u32(lst + 0x31F) & 0xFFFF0000) + bid)
        if k:
            blk = lst + 0x400
            toks += [(blk, 4, r.choice([0x6261, 0x636261])), (blk + 0x2B, 4, LOCS + 0x400)]
    toks += [(0x196a90, 4, LOCS), (wb, 4, 0x7978), (wb + 0x2B, 4, LOCS + 0x400)]
    for j in range(16):
        rr = LOCS + 0x400 + 0x1A * j
        toks += [(rr + 0x18, 1, r.choice([0x11, 0x12, 0x13, 0x14, 0xB, 0xB, 0x15, r.randrange(0x18)])),
                 (rr + 0x12, 2, r.choice([0x28, 0, 0xFFFF, r.randrange(0x40)]))]
    # [195A00]: a list holding one kind-0Eh quest whose people / places
    # carry ids in use
    root, qo = LOCS + 0x1800, LOCS + 0x1880
    toks += [(0x195a00, 4, root), (root + 0x3F, 4, r.choice([qo, qo, 0])), (qo, 1, 0xE), (qo + 0x37, 4, 0)]
    qb = qo + 0x47
    used = [u for u in used if u]
    # the ids in use split between its people (+60) and places (+180)
    cut = r.randrange(len(used) + 1)
    toks += [(qb + 0x18, 2, cut), (qb + 0x16, 2, len(used) - cut), (qb + 0x2C, 2, 0x60), (qb + 0x2A, 2, 0x180)]
    for j, u in enumerate(used):
        fake = LOCS + 0x1500 + 0x30 * j
        at = qb + 0x60 + 0x18 * j + 0x10 if j < cut else qb + 0x180 + 0x14 * (j - cut) + 0xC
        toks += [(at, 4, fake), (fake + 0x1F, 4, u)]
    # building kinds: 504D8's table (+06 bit 0 the flag places take), the
    # factions' two (+2F/+31), the building the player is in ([195CE8])
    # and sometimes a kind-2Bh building over the player's entity ([195AA4])
    kinds = [0x5B00 | e.u8(0x17A25C + j) for j in range(20)] + [r.randrange(0x30) for _ in range(4)]
    for i in range(len(fids)):
        if r.random() < 0.6:
            f = factree.BASE + factree.SIZE * i
            toks += [(f + 0x2F, 2, r.choice(kinds)), (f + 0x31, 2, r.choice(kinds))]
    nk = r.choice([0, 6, 12])
    for j in range(nk):
        toks += [(0x1918d4 + 0x28 * j, 2, r.choice(kinds)), (0x1918d4 + 0x28 * j + 6, 1, r.randrange(4))]
    toks.append((0x195c90, 4, nk))
    ins = LOCS + 0x1C00
    toks += [(0x195ce8, 4, r.choice([ins, ins, ins, 0])), (ins + 0x33, 4, r.choice([0, 0, 0, 1])),
             (ins + 0x1B, 2, r.choice(kinds)), (ins + 0x47, 2, r.choice([0, r.choice(fids)])),
             (ins + 0x1F, 4, r.getrandbits(32))] + [(ins + 7 + 4 * j, 4, r.getrandbits(32)) for j in range(3)]
    if r.random() < 0.3:
        bo = LOCS + 0x1D00
        toks += [(0x195aa4, 4, bo), (bo, 1, 0x2B), (bo + 0x15, 2, r.choice([1, 1, 0])),
                 (bo + 0x1B, 2, r.choice([r.randrange(16), 0xFFFF])), (bo + 0x43, 4, world)]
    # the logbook and the loader's region (the map's locations are the
    # region's own)
    e.write(LOG, fill(n * 3 + 10, 0x300))
    for j in range(0x20):
        toks.append((LOG + 0x47 + 2 * j, 2, r.choice([0, 0, 0, 1, 7, 0x80, 0xFF, 0x100])))
    toks += [(0x1959b0, 4, LOG), (0x195a9c, 4, LOG + 0x280), (LOG + 0x292, 2, r.randrange(62)),
             (0x195f68, 2, r.choice([0xF0, 0xF0, r.randrange(62)])), (qb, 2, r.choice([1, 7, 0x80]))]
    if real == 'running':   # a quest of the file runs already (any case)
        real = REAL[0]
        name = (real[:4].lower() + real[4:8]).encode()
        toks += [(0x195a00, 4, root), (root + 0x3F, 4, qo), (qb + 6, 4, int.from_bytes(name[:4], 'little')),
                 (qb + 10, 4, int.from_bytes(name[4:8], 'little'))]
    if real == 'map':
        # 880F8: the frame starts dirty; some of the first locations get
        # +7 bits 40h/80h (taken by the roll's count or not)
        toks += [(MAPBUF + 4 * k, 4, r.getrandbits(32)) for k in range(5)]
        locs = e.u32(0x196a9c)
        for i in range(min(e.u32(0x196a28), 48)):
            if i == 0 or r.random() < 0.3:
                at = locs + 0x11 * i + 7
                toks.append((at, 1, (e.u8(at) & 0x3F) | r.choice([0, 0x40, 0x80, 0xC0])))
    if here is not None:
        toks.append((world + 0x1B, 2, here))
    if aim3 is not None:
        # A: 2..6 buildings the strict search takes (4000h, records 0..15),
        # every id in use by the running quest's places; B: none it takes
        base = (e.u32(LOCS + 0x800 + 0x31F) & 0xFFFF0000)
        na, nb = r.randrange(2, 7), r.randrange(0, 5)
        bids = r.sample(range(0x30), na)
        toks += [(LOCS + 0xFFC, 4, na), (LOCS + 0x17FC, 4, nb)]
        anums = []
        for j, bid in enumerate(bids):
            ent = LOCS + 0x800 + 6 * j
            anums.append(r.randrange(16))
            toks += [(ent, 2, anums[-1]), (ent + 2, 2, 0x4000 | r.choice([0, 0x8000, 0x2000])), (ent + 4, 2, bid)]
        for j in range(nb):
            ent = LOCS + 0x1000 + 6 * j
            toks += [(ent, 2, r.randrange(16)), (ent + 2, 2, r.choice([0, 0x1000, 0x5000, 0x2000, 0xA000])),
                     (ent + 4, 2, r.randrange(0x30))]
        toks += [(0x195a00, 4, root), (root + 0x3F, 4, qo), (qo, 1, 0xE), (qo + 0x37, 4, 0),
                 (qb + 0x18, 2, 0), (qb + 0x16, 2, na), (qb + 0x2C, 2, 0x60), (qb + 0x2A, 2, 0x180)]
        if aim4 is not None:
            for num in anums:
                toks.append((LOCS + 0x400 + 0x1A * num + 0x18, 1, r.choice([0, 5, 0xB, 0x10])))
        for j, bid in enumerate(bids):
            fake = LOCS + 0x1500 + 0x30 * j
            toks += [(qb + 0x180 + 0x14 * j + 0xC, 4, fake), (fake + 0x1F, 4, base + bid)]
    for a, w, v in toks:
        e.write(a, v.to_bytes(w, 'little'))
    setup += toks
    aseq = '-'
    if aim2 is not None:
        # the region changed by the real 1DD39 (its 1DC12 / C2D81 stubbed
        # by regionworld), after the set-up
        reg = 31 if aim2 % 2 == 0 else 61
        e.w8(0x196268, reg)
        e.call(0x1dd39, eax=reg)
        aseq = 'region:%x' % reg
    if aim3 is not None:
        aseq = 'script' if script[1] == 2 else 'script:%d' % script[1]
    draws[0] = 0
    answer[0] = int((seed >> 5) & 3 != 0)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    stales.clear()
    via = 'pick' if real is not None and n % 3 == 0 else 'load'
    if real in ('starts', 'map'):
        via = real
    try:
        if qc is not None:
            e.call(0x29958, eax=qa)
            res = 'ok'
        elif real is None:
            res = '%x' % e.call(0x332f7, eax=qa)
        else:
            e.write(NAME, real.encode() + b'\0')
            if via == 'starts':
                e.call(0x4bcfa)
                qa = 0
            elif via == 'map':
                e.call(0x880f8, eax=MAPBUF)
                qa = MAPBUF
            elif via == 'pick':
                e.write(0x1961f5, real.encode() + b'\0')
                e.call(0x4c242)
                qa = e.u32(0x199764) if any(c.startswith('L ') for c in calls) else 0
            else:
                qa = e.call(0x4bdb7, eax=NAME)
            res = '%x' % qa
            # the name as the case gives it (DOS names ignore case)
            on_disk = [f for f in os.listdir(ARENA2) if f.upper() == real.upper()]
            qsize = os.path.getsize(os.path.join(ARENA2, on_disk[0])) if qa and via != 'map' else 0x14 if qa else 0
    except emu.GameExit:
        res = 'exit'  # the fatal error box 50069 ended the game
        if real is not None:
            qa, qsize = 0, 0
    except emu.Bound:
        # a place that fits nowhere: stopped at the 301st draw
        res = 'bound'
    except (emu.Fault, emu.Hang) as x:
        if os.environ.get('QINIT_DEBUG'):
            sys.stderr.write('%d: %s\n' % (n, x))
        res = 'hang' if isinstance(x, emu.Hang) else 'fault'
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        (qa, qsize), (pb, PSIZE - 0x47), (QITEMS, 0x200), (0x188a40, 0x90), (MSG, 0x80),
        (0x1970c8, 0x20), (LOCS, 0x1800), (0x178a10, 4), (0x1a4a14, 4), (0x195b84, 4), (0x19671c, 4), (0x199764, 4),
        (LOG, 0x300), (0x1961f5, 13), (0x195d00, 4), (0x19976c, 4), (0x195f68, 2),
        (0x1000000, top - 0x1000000)))
    swz = '-' if qc is not None else swizzle(qa, qsize if real is not None else QBSIZE, res, seed)
    print('%d %x | %s | %s | %s | %s %s | %s | %s %x | %s' % (
        n, seed, ' '.join(mems + ['%x:%d:%x' % (a, w, v) for a, w, v in setup]) + ' book:%x text:' % nbook + text.hex() +
        ' tree:' + spec,
        '%s:%s' % (via, real) if real is not None else ('qcom:' + b.hex() if qc is not None else b.hex()), aseq, res, ' ; '.join(calls) or '-',
        ' '.join('%x' % s for s in stales) or '-', ds, e.u32(emu.RAND_SEED), swz))
