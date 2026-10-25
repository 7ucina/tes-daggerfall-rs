"""The player's attack and doors (tests/attack.rs): the swing 733AD,
working a door 7425E, stealing 1374D, using an arrow 97488, loosing one
73980 and a creature's 73DF9, the nearest creature 73F5D, a door
starting to move 99922, the key search 13A00, judging a lock 138E4,
how the creatures stand 40BCD, the shut building 72851, the turn 62EF7
and creatures noticing 63DDC.

A pool-backed world (harness/poolworld.py), made in this order every
case: the player (300h) and its containers, the camera (80h), three
creatures (300h, kind 12h), two people (100h, kind 35h) and a door
(80h) under the world, then under the player a weapon (5E540 group 3),
a key (group 1Bh kind 3) and an arrows object (6Bh). The bodies of the
player, creatures and people get fill(seed) bytes; then the case's
writes. Blows (2D62F) run for real with their callees stubbed as
gen_blow.py's (harness/dmgstubs.py, 2F72F, 601ED, 65937, 5B772,
2F369; A1079 as Python); 65A8C, 1345E, 4B28C, 7DF35,
8E3F7/8E55F, 8DCE3, 5E540, 8DA4D/8DA91, 2FBCC, 3D01C, 70370, sprintf run
for real. Low memory is put back as booted every case.

Stubbed and recorded (tag = the address): 7CB4F, 3EC2A, 64589, 40C87,
41347 (answers), 401F1, 23C72 (answers), 6328F (answers), 287BD,
C2043; and C808D "H" (answers the heading (a^b^c^d) & 7FFh), 13F4B
"pick" (writes the case's flags and object), CE70D "A" (writes h1*7 +
len, h3 - len, h1 ^ h3), C2000 "aim" (logs the point it is given, then
writes x^y, y^z, z^x at the third argument). The word 2D62F finds at
its ebp-2Ch (`stale`) is read at each blow.

Building records (1Ah bytes, the world block's +2Bh list) get
fill(seed) bytes at 3A0100h.

Line: n op args | writes | answers | result calls | digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dmgstubs  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
SEED0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
r = random.Random(SEED0)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
BUDGET = 20_000_000
SCR = 0x3A0000  # location record, building record, foot flag, turn's out
LOW = e.read(0, 0x10000)

calls = []
stales = []
q = {}


def popper(key):
    return lambda: q[key].pop(0) if q[key] else 0


answers = {'guards': 0, 'infected': 0}
dmgstubs.install(e, calls, answers)
# (2F72F, knock-back, runs for real)
e.record(0x601ed, 'W', calls, regs=('eax', 'edx'))
e.record(0x65937, 'Z', calls, regs=('eax', 'edx'))
e.record(0x5b772, 'H', calls, regs=('eax', 'edx'), ret=popper('has'))
e.record(0x2f369, 'B', calls, regs=('eax',))
# the house's front door 87281 runs for real after a break-in (keep.rs):
# its unported callees (70370 and 138E4 run ported; 7CBA1, 3F09F and 69938 are dmgstubs' 'msg',
# 'msgid' and 'sound'); 9A6D0 (world flag) answers bit 3 of its first
# argument, as the test does
for a, regs in ((0x60430, ('eax', 'edx')), (0x6077f, ('eax', 'edx')), (0x5f75b, ('eax', 'edx')),
                (0x69d36, ()), (0x76cf7, ())):
    e.record(a, '%x' % a, calls, regs=regs)


def _flag(m):
    a, b = m.reg('eax'), m.reg('edx')
    v = (a >> 3) & 1
    calls.append('9a6d0 %x %x %x' % (a, b, v))
    m.set_reg('eax', v)


e.stub(0x9a6d0, _flag)


def memchr(m):
    p, ch, n = m.reg('eax'), m.reg('edx') & 0xFF, m.reg('ebx')
    i = m.read(p, n).find(bytes([ch])) if n else -1
    m.set_reg('eax', p + i if i >= 0 else (p if n == 0 else 0))


e.stub(0xa1079, memchr)
for a, regs in ((0x7cb4f, ('eax',)), (0x3ec2a, ('eax', 'edx')), (0x64589, ('eax', 'edx')),
                (0x40c87, ('eax',)), (0x401f1, ('eax',)),
                (0xc2043, ('eax', 'edx', 'ebx')), (0xcb473, ('eax', 'edx')), (0xcb39a, ('eax', 'edx', 'ebx', 'ecx')),
                (0x7242f, ('eax',))):
    e.record(a, '%x' % a, calls, regs=regs)
# 287BD (a broken-into house noted on the town map) runs for real: a line
# where it ran adds the DOS model's files (' | files:D') and 3D412's stale
# directory-size words (' | dstale:W,..', no TEXT.RSC handle at [195D6C])
NOTED = [False]
DSTALE = []


def _noted(uc, a, size, _):
    NOTED[0] = True


def _dir_stale(uc, a, size, _):
    ebp = uc.reg_read(emu.UC_X86_REG_EBP)
    DSTALE.append(int.from_bytes(uc.mem_read(ebp - 0x18, 2), 'little'))


e.uc.hook_add(emu.UC_HOOK_CODE, _noted, begin=0x287BD, end=0x287BD)
e.uc.hook_add(emu.UC_HOOK_CODE, _dir_stale, begin=0x3D43A, end=0x3D43A)


NOTE = [None]
RSC = [False]
RSC_IDS = []
RSC_NAME = SCR + 0x380
NOTE_NAMES = [b'Tavern', b'The Dancing Pig', b'Mages Guild', b'', b'Odd']


def notes_file(r, clock):
    """A notes file as 281AF reads it: the clock, then (x, y, name)
    notes, some ending early."""
    out = bytearray(clock.to_bytes(4, 'little'))
    for _ in range(r.choice([0, 1, 2, 5])):
        x = r.choice([r.randrange(1, 0x100), 0x100, r.getrandbits(16) | 1])
        out += x.to_bytes(2, 'little') + r.getrandbits(16).to_bytes(2, 'little') + r.choice(NOTE_NAMES) + b'\0'
    out += bytes(r.choice([0, 2, 4]))
    return bytes(out)


QLIST = SCR + 0x400  # the aimed quest list's root ([195A00]) and quest


def note_aim(n, r, w, player, door, ppl):
    """The note block: a swing that strikes nobody and picks a bashed
    house door (kind 2Bh, +15h bit 0, record +1Bh) in a town whose
    location word gives 74, the 1..100 roll aimed under 10, so 287BD runs.
    The record's kind and owner pick the name's path: a house kind (8BD50's
    default arm) whose keeper (342E3) is a running quest's person, or
    nobody; the hard-disk root and a notes file of the world's kind (or
    another's, or none) pick the load - a root other than the data path's
    finds the file there but can't open it by name, which ends the game
    in load_file's box."""
    i = r.randrange(8)
    rec = SCR + 0x100 + 0x1A * i
    world = pw.world()
    kind = r.choice([1, 2, 5, 0x10, r.randrange(0x10000)])
    w += [(0x195b14, 4, 0), (door, 1, 0x2B), (door + 0x15, 2, 1 | (r.getrandbits(15) << 1)),
          (door + 0x1b, 2, i), (door + 0x43, 4, world), (SCR + 2, 2, (74 << 7) | r.randrange(0x80)),
          (world + 0x1f, 4, (kind << 16) | r.getrandbits(16)), (SCR + 0x21, 1, r.randrange(0x20))]
    bid = r.getrandbits(32)
    if bid == e.u32(player + 0x47 + 0x74):
        bid ^= 1
    if r.random() < 0.1:
        bid = e.u32(player + 0x47 + 0x74)  # the player's own house
    # a name word of TEXT.RSC (bit 8000h) is read from TEXT.RSC, opened for it
    RSC[0] = r.random() < 0.4
    word = (0x8000 | r.choice(RSC_IDS)) if RSC[0] else r.choice([0x10, 0x1234, 0x7FFF])
    w += [(rec, 2, word), (rec + 0x12, 2, r.choice([0x354, 0x100, 0])),
          (rec + 0x14, 4, bid), (rec + 0x18, 1, r.choice([4, 0x11, 0x12, 0x14, 0x16, 0x18, 0xF, 3, 0, 2, 5, 7, 0xA, 0xC, 0xD, 0x10, 0x17]))]
    # the quest list: a running quest (kind 0Eh) whose person, or nobody,
    # keeps the house
    q = QLIST + 0x80
    blk = q + 0x47
    npc = ppl[0]
    who = r.choice(['person', 'person', 'none'])
    w += [(0x195a00, 4, QLIST), (QLIST + 0x3f, 4, q), (q, 1, 0xE), (q + 0x37, 4, 0),
          (blk + 0x18, 2, 1), (blk + 0x16, 2, 0), (blk + 0x24 + 8, 2, 0x40), (blk + 0x24 + 6, 2, 0x90),
          (blk + 0x40 + 2, 1, r.choice([0, 0x40])), (blk + 0x40 + 0x10, 4, npc),
          (npc + 0x5b, 4, bid if who == 'person' else bid ^ 0x400), (npc, 1, r.choice([8, 0x29, 0x35])),
          (npc + 0x15, 1, r.getrandbits(8)), (npc + 0x2b, 4, r.getrandbits(32))]
    hd = r.choice([0, 1, 2])
    root = [b'\0\0\0\0', b'c:\\dagger\\\0', b'c:\\dagger\\arena2\\\0'][hd]
    for k in range(0, len(root), 4):
        w.append((0x1917e4 + k, 4, int.from_bytes(root[k:k + 4].ljust(4, b'\0'), 'little')))
    roll = r.random()
    if roll < 0.6:
        NOTE[0] = ('at%05d.atf' % kind, notes_file(r, r.getrandbits(32)))
    elif roll < 0.7:
        NOTE[0] = ('at%05d.atf' % ((kind + 1) & 0xFFFF), notes_file(r, r.getrandbits(32)))
    # the seed: the swing's first draw is the 1..100 roll
    seed = r.getrandbits(32)
    want = r.randrange(9)
    while (((seed * 0x41c64e6d + 0x3039) & 0xFFFFFFFF) >> 16 & 0x7fff) % 100 != want:
        seed = (seed + 1) & 0xFFFFFFFF
    w.append((emu.RAND_SEED, 4, seed))


def tail():
    out = ''
    if RSC[0]:
        out += ' | rsc'
    if NOTE[0]:
        out += ' | note:%s:%s' % (NOTE[0][0], NOTE[0][1].hex())
    if DSTALE:
        out += ' | dstale:' + ','.join('%x' % v for v in DSTALE)
    if NOTED[0]:
        out += ' | files:%08x' % fnv('\n'.join('%s:%x:%08x' % (k, len(v), fnv(bytes(v)))
                                              for k, v in sorted(pw.d.files.items())).encode())
    return out


# 41347 (who sees the player) runs for real, its line of sight 23C72
# answered below; the 'seen' answers are still drawn (unused) so the
# random stream stays as it was
e.record(0x42f0f, '42f0f', calls, regs=('eax',), ret=popper('key'))
e.record(0xcb381, 'cb381', calls, regs=('eax', 'edx', 'ebx'), ret=popper('at'))
e.record(0x23c72, '23c72', calls, regs=('eax', 'edx'), ret=popper('sight'))
e.record(0x6328f, '6328f', calls, regs=('eax', 'edx', 'ebx', 'ecx'), ret=popper('hear'))
# 2CE9E (a quest symbol, TextHooks::quest_symbol) answers 0 as the test's
# recorder does; only the note block's TEXT.RSC-named houses reach it
e.record(0x2ce9e, '2ce9e', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: 0)


def heading(m):
    a, b, c, d = (m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx'))
    v = (a ^ b ^ c ^ d) & 0x7FF
    calls.append('H %x %x %x %x %x' % (a, b, c, d, v))
    m.set_reg('eax', v)


def pick(m):
    out = m.reg('ebx')
    if q.get('real'):
        # the pick block: 13F4B runs for real; the buffer's address and
        # the two dwords 733AD's stack held there are kept for the test
        if q.get('plant'):
            # what 733AD's stack holds at [ebp-58h]: planted (an odd flags
            # word and an object, so the stale path is seen)
            m.w32(out, q['plant'][0])
            m.w32(out + 4, q['plant'][1])
        picks.append((out, m.u32(out), m.u32(out + 4)))
        return emu.PASS
    f, o = q['pick']
    m.w32(out, f)
    m.w32(out + 4, o)
    calls.append('pick %x %x' % (f, o))


def screen_pick(m):
    """12A608 (XnGine): the planted record (the pick block only)."""
    x, y = m.reg('eax'), m.reg('edx')
    calls.append('spick %x %x %x' % (x, y, q['rec']))
    m.set_reg('eax', q['rec'])


def ahead(m):
    h1, h3, ln, out = (m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx'))
    v = [(h1 * 7 + ln) & 0xFFFFFFFF, (h3 - ln) & 0xFFFFFFFF, h1 ^ h3]
    for i, x in enumerate(v):
        m.w32(out + 4 * i, x)
    calls.append('A %x %x %x' % (h1, h3, ln))


def aim(m):
    fr, to, out = (m.reg(x) for x in ('eax', 'edx', 'ebx'))
    x, y, z = (m.u32(to + 4 * i) for i in range(3))
    calls.append('aim %x %x %x %x %x' % (fr, x, y, z, out))
    for i, v in enumerate((x ^ y, y ^ z, z ^ x)):
        m.w32(out + 4 * i, v)


def stale(m):
    stales.append(m.u32(m.reg('esp') - 0x30))
    return emu.PASS


e.stub(0xc808d, heading)
e.stub(0x13f4b, pick)
e.stub(0x12a608, screen_pick)
picks = []
e.stub(0xce70d, ahead)
e.stub(0xc2000, aim)
e.stub(0x2d62f, stale)


def tame(o, writes):
    """Blow-range fields of creature/player object `o`'s block."""
    b = o + 0x47
    for s in range(0x23):
        writes.append((b + 0x9d + 6 * s, 2, r.randrange(101)))
    mx = r.randrange(1, 400)
    writes += [(b + 0x7e, 2, mx), (b + 0x7c, 2, r.choice([1, 2, r.randrange(mx + 1)])),
               (b + 0x81, 1, r.randrange(1, 31)), (b + 0x82, 1, r.randrange(5)),
               (b + 0x43, 1, r.choice([1, 3, 5, 0xf, r.randrange(0x2b), r.randrange(0x2b, 0x50)])),
               (b + 0x42, 1, r.choice([0, 0, 1, 2])), (b + 0x1fa, 1, r.choice([200, r.randrange(0x30)])),
               (b + 0x234, 2, r.choice([0, 4])), (b + 0x1fb, 2, r.randrange(-5, 10) & 0xFFFF),
               (b + 0x23a, 1, r.choice([0, 0, r.getrandbits(8)])), (o + 0x2d5, 1, r.choice([0x39, 0, 1])),
               (o + 0x2d6, 1, r.choice([0, 1, 3])), (b + 0x40, 2, r.getrandbits(16))]
    for k in range(0x20, 0x30, 2):
        writes.append((b + k, 2, r.randrange(101)))
    for p in range(16):
        writes.append((b + 0x44 + p, 1, r.randrange(-5, 10) & 0xFF))
    for i in range(5):
        lo = r.choice([0, r.randrange(1, 15)])
        writes += [(b + 0x1dd + 4 * i, 2, lo), (b + 0x1df + 4 * i, 2, lo + r.randrange(30))]


def near(writes, o, base, spread):
    """Place o about `base` (x, y, z) within `spread`."""
    for k, v in zip((7, 0xb, 0xf), base):
        writes.append((o + k, 4, (v + r.randrange(-spread, spread + 1)) & 0xFFFFFFFF))


def case(n, r, real=False, aim=None):
    pw.restore()
    e.write(0, LOW)
    player = pw.player(size=0x300)
    world = pw.world()
    cam = pw.child(world, 0x80)
    crs = [pw.child(world, 0x300) for _ in range(3)]
    ppl = [pw.child(world, 0x100) for _ in range(2)]
    door = pw.child(world, 0x80)
    wk = r.randrange(18)
    weapon = pw.item(player, 3, wk)
    key = pw.item(player, 0x1b, 3)
    arrows = pw.child(player, 0x6b)
    for k, o in enumerate([player] + crs + ppl):
        size = 0x100 if o in ppl else 0x300
        e.write(o + 0x47, fill(n * 8 + k, size))
    e.write(SCR, bytes(0x200))
    e.write(SCR + 0x100, fill(n * 8 + 7, 0xd0))
    w = []
    base = [r.randrange(-5000, 5000), r.randrange(-500, 500), r.randrange(-5000, 5000)]
    spread = r.choice([5, 20, 20, 40, 100, 400])
    for o in [player, cam] + crs + ppl + [door]:
        near(w, o, base, spread)
        w.append((o + 3, 2, r.randrange(0x10000)))
        w.append((o + 1, 2, r.randrange(0x10000)))
        w.append((o + 5, 2, r.randrange(0x10000)))
    for o in [player] + crs:
        tame(o, w)
        w.append((o + 0x270, 1, r.choice([0, 0, 1, 2])))
        w.append((o + 0x241, 1, r.choice([0x92, 0x92, 0])))
    for c in crs:
        w += [(c, 1, 0x12), (c + 0x47 + 0x1bb, 4, r.choice([0, 0, weapon]))]
    for p in ppl:
        w += [(p, 1, r.choice([0x35, 0x35, 0x12, 2])), (p + 0x1a, 1, r.getrandbits(8))]
    pb = player + 0x47
    w += [(pb + 0x1bb, 4, r.choice([0, weapon])), (pb + 0x1bf, 4, r.choice([0, weapon])),
          (pb + 0x1c3, 4, r.choice([0, weapon])),
          (pb + 0x89, 1, r.choice([0, 0x20, 0x40, 0x60, r.getrandbits(8)])), (pb + 0x21e, 1, r.randrange(101)),
          (pb + 0xeb, 2, r.choice([r.randrange(101), r.randrange(0x10000), 0x1d, 0x1e, 0x22, 0x23, 0x2c, 0x2d])), (pb + 0xf7, 2, r.randrange(101)),
          (pb + 0xfd, 2, r.randrange(101)), (pb + 0x85, 4, r.randrange(1000)),
          (pb + 0x74, 4, r.choice([0, 1, 7])), (pb + 0x5c, 4, r.choice([0, 0, 1])),
          (pb + 0x211, 4, r.choice([0, 0, 5])), (pb + 0x222, 1, r.choice([0, 3, 5, 100])),
          (pb + 0x215, 4, r.choice([0, 0, 5])), (pb + 0x21f, 1, r.choice([0, 9, 14, 100]))]
    dk = r.choice([0x20, 0x20, 0x2b, 0x2b, 2])
    did = r.choice([0xc36b, 0xc36d, 0xc371, 0x1234, r.getrandbits(16)])
    w += [(door, 1, dk), (door + 0x15, 2, r.choice([0, 0x40, 0x100, 0x140, 1, 0x41, 0x101, r.getrandbits(16)])),
          (door + 0x17, 2, r.choice([0, 0, 1, 5, 10, 19, 20, 25])), (door + 0x19, 2, r.randrange(101)),
          (door + 0x1f, 4, (did << 16) | r.randrange(0x10000)), (door + 0x2e, 1, r.choice([0, 0x40, 0x80])),
          (door + 0x16, 1, r.getrandbits(8)), (door + 0x1b, 2, r.choice([0, 3, 7, 0xffff]))]
    for i in range(8):
        w.append((SCR + 0x100 + 0x1a * i + 0x18, 1, r.choice([0xf, 0xf, 3])))
    w += [(e.u32(0x195bdc) + 0x2b, 4, SCR + 0x100)]
    w += [(key + 0x6b, 4, r.choice([did, did, 0x1234])), (key + 0x86, 2, r.choice([did, did, 7]))]
    if r.random() < 0.3:
        w.append((key + 0x47 + 0x22, 2, 4))
    if r.random() < 0.6:
        w += [(arrows, 1, 2), (arrows + 0x1d, 2, 0x3e6), (arrows + 0x1b, 2, 0),
              (arrows + 0x78, 1, r.choice([1, 1, 2, 30]))]
    ncr = r.choice([0, 1, 2, 3, 3])
    for i in range(ncr):
        w.append((0x190504 + 4 * i, 4, crs[i]))
    npp = r.choice([0, 1, 2, 3])
    for i in range(npp):
        w.append((0x199670 + 4 * i, 4, r.choice(ppl + [0])))
    moving = r.choice([0, 0, 1, 3])
    for i in range(moving):
        w.append((0x1aa604 + 4 * i, 4, door))
    w.append((0x1aa604 + 4 * moving, 4, 0))
    w += [(SCR + 2, 2, r.choice([74 << 7, (174 << 7) | 3, r.getrandbits(16)])),
          (0x195dc0, 4, SCR), (0x195a9c, 4, SCR + 0x40), (SCR + 0x40 + 0x14, 4, r.choice([0, 1, 7])),
          (SCR + 0x40 + 0x12, 2, r.choice([0x6c, 0x29, 3, 0x11])), (0x195bf8, 4, SCR + 0x80),
          (SCR + 0x80, 1, r.getrandbits(8)),
          (0x195aa4, 4, r.choice([cam, cam, cam, door])), (0x195b14, 4, ncr), (0x1996f4, 4, npp), (0x19626a, 1, r.choice([0, 1])),
          (0x1959bc, 4, r.randrange(0x800)), (0x1789fa, 1, r.choice([0, 1, 2, 3])), (0x1962b2, 1, 0),
          (0x196297, 1, r.choice([0, 1])), (0x46c, 4, r.getrandbits(32)), (0x195bf4, 4, r.getrandbits(32)),
          (0x196274, 1, r.choice([0, 0, 0, 0x15])), (0x1a4b7a, 2, r.choice([0, r.randrange(-3, 6) & 0xFFFF])),
          (0x18dddc, 4, r.choice([0, r.randrange(-5, 10) & 0xFFFFFFFF])), (0x19628d, 1, 0), (0x1970c4, 1, 0),
          (emu.RAND_SEED, 4, r.getrandbits(32))]
    for hd in range(2):
        w += [(0x1a4a30 + 4 * hd, 4, r.choice([0, weapon])), (0x1a4a38 + 4 * hd, 4, r.randrange(4)),
              (0x1a4a50 + 4 * hd, 4, r.choice([0, 1, 5, 30, 0xFFFFFFF0])),
              (0x1a4a58 + 4 * hd, 4, r.choice([0, 0x1234, 0x5678])),
              (0x1a4a60 + 4 * hd, 4, r.choice([0, 1, 2, 3, 3, 4, 4, 5, 6, 200, 201, 250, 1500])),
              (0x1a4a68 + 4 * hd, 4, r.choice([0, 0, 0x1875b7, 0x1875b7, 0x1875ae, SCR + 0x1e0])),
              (0x1a4a70 + 4 * hd, 4, r.choice([0, 0, 1, 2, 3, 4, 5])),
              (0x19597c + 4 * hd, 4, r.choice([0, 0, 0, 1]))]
    for i in range(8):
        w.append((SCR + 0x1e0 + i, 1, r.choice([0, 1, 2, 3, 4, 5, 7, 0xff])))
    # the weapon frame's gate: mostly open
    gate = r.random() < 0.7
    shut = -1 if gate else r.randrange(10)
    fields = iter(range(10))

    def g(open_value, *others):
        return r.choice(others) if next(fields) == shut else open_value
    hand = r.choice([0, 1])
    w += [(0x19597c + 4 * hand, 4, g(0, 1)), (0x1a4a58 + 4 * hand, 4, g(0x1234, 0)),
          (pb + 0x89, 1, g(r.choice([0, 2, 0x20, 0x40, 0x62]), 1, 0x41, 3)), (0x19626a, 1, hand)]
    w += [(pb + 0x2c, 2, r.randrange(101)), (0x1789f8, 2, g(0xFFFF, 0)),
          (0x195b40, 4, g(0, 1)), (0x196272, 1, g(0, 1)),
          (0x1940da, 1, g(0, 0x40)), (0x1940db, 1, g(0, 0x20)),
          (0x1940d6, 1, g(0x40 | r.getrandbits(8), 0, 0xbf)), (0x195ab0, 4, r.choice([1, 3, 10, 60])),
          (0x1343c0, 4, r.getrandbits(32)), (0x1aa600, 4, r.getrandbits(32)), (0x195b68, 4, SCR + 0x1c0),
          (SCR + 0x1c6, 2, r.randrange(0x10000)), (0x196279, 1, r.choice([0, 2])), (0x12ac00, 1, r.choice([0, 2])),
          (weapon + 0x7e, 1, r.getrandbits(8)), (weapon + 0x7f, 1, r.getrandbits(8))]
    mx, my = r.choice([(r.randrange(-80, 80), r.randrange(-80, 80)),
                       (r.randrange(-0x800, 0x800), r.randrange(-0x800, 0x800)),
                       (0x2d, 0), (0x2c, 0), (0, -0x2d), (0x1e, 0x1e), (0x1e, 0x1d), (0x600, 0), (0x5a0, 0)])
    w += [(0x195f64, 2, mx & 0xFFFF), (0x195f66, 2, my & 0xFFFF)]
    NOTE[0] = None
    RSC[0] = False
    if aim == 'note':
        note_aim(n, r, w, player, door, ppl)
    for a, s, v in w:
        e.write(a, v.to_bytes(s, 'little'))
    if NOTE[0]:
        pw.d.files['DAGGER\\' + NOTE[0][0].upper()] = bytearray(NOTE[0][1])
    if RSC[0]:
        e.write(RSC_NAME, b'ARENA2\\TEXT.RSC\0')
        e.w32(0x195d6c, e.call(0x9dc59, stack=[RSC_NAME, 0x200, 0]))
    q.update(seen=[r.choice([0, 0, 1]) for _ in range(4)], sight=[r.choice([0, 1, 1]) for _ in range(8)],
             hear=[r.choice([0, 1]) for _ in range(8)], has=[r.choice([0, 1]) for _ in range(6)],
             pick=(r.choice([0, 1, 1, 3]), r.choice([door, door, crs[0]])),
             key=[r.choice([0, 1, 1])], at=[r.getrandbits(32)])
    answers['guards'] = r.choice([0, 0, 1])
    answers['infected'] = r.choice([0, 1])
    q['real'] = real
    if aim == 'note':
        q['pick'] = (r.choice([1, 3]), door)
    if real:
        # the pick block: XnGine's record (face, model) planted at
        # SCR+1F0h - the door's own model (a model of kind 6/20h), a flat
        # record the door carries (kinds 2, 8, 21h, 22h, 35h at the frame
        # [1959AC]), nothing (1), or a model no object holds
        rec = SCR + 0x1f0
        how = r.choice(['model', 'model', 'flat', 'flat', 'none', 'other'])
        model = {'model': door + 0x47, 'flat': 0, 'none': 1, 'other': crs[0] + 0x47}[how]
        pw_ = [(rec, 4, r.getrandbits(32)), (rec + 4, 4, model)]
        if how == 'model':
            pw_.append((door, 1, r.choice([0x20, 0x20, 6])))
        if how == 'flat':
            pw_ += [(door, 1, r.choice([2, 8, 0x21, 0x22, 0x35])), (door + 0x2f, 4, r.choice([rec, rec, rec + 4])),
                    (door + 1, 2, r.choice([e.u32(0x1959ac) & 0xFFFF, e.u32(0x1959ac) & 0xFFFF, 7]))]
        pw_ += [(0x19629f, 1, r.choice([0, 1])), (0x142340, 1, r.choice([0, 0, 1]))]
        if r.random() < 0.5:
            # the view's edge: full-screen flag off and the view's height
            # about the cursor's y (100), so 13F4B may leave the buffer
            pw_ += [(SCR + 0x80, 1, r.getrandbits(8) & 0xfe), (SCR + 0x1c2, 2, r.choice([0, 50, 99, 100, 101, 150]))]
        for a, s_, v in pw_:
            e.write(a, v.to_bytes(s_, 'little'))
        w += pw_
        q['rec'] = rec
        q['plant'] = r.choice([None, (r.getrandbits(32) | 1, r.choice([door, crs[0]]))])
    ans = ('wk:%x ' % wk) + 'seen:%s sight:%s hear:%s has:%s key:%s at:%s pick:%x.%x dmg:%x.%x' % tuple(
        [','.join('%x' % v for v in q[k]) for k in ('seen', 'sight', 'hear', 'has', 'key', 'at')] +
        list(q['pick']) + [answers['guards'], answers['infected']])
    calls.clear()
    stales.clear()
    picks.clear()
    k = r.random()
    if real or aim == 'note':
        args = [player]
        op, addr = 'swing', 0x733ad
    elif k < 0.22:
        args = [r.choice([player, player, player, crs[0]])]
        op, addr = 'swing', 0x733ad
    elif k < 0.31:
        args = []
        op, addr = 'frame', 0x72e85
    elif k < 0.36:
        args = []
        op, addr = 'bow', 0x72c23
    elif k < 0.5:
        args = [door, r.choice([0, 1])]
        op, addr = 'door', 0x7425e
    elif k < 0.6:
        args = [r.choice(crs + ppl + [door])]
        op, addr = 'steal', 0x1374d
    elif k < 0.65:
        args = [r.choice([0, 1])]
        op, addr = 'arrow', 0x97488
    elif k < 0.7:
        args = []
        op, addr = 'loose', 0x73980
    elif k < 0.74:
        args = [crs[0], player]
        op, addr = 'carrow', 0x73df9
    elif k < 0.78:
        args = [(base[i] + r.randrange(-50, 50)) & 0xFFFFFFFF for i in range(3)]
        op, addr = 'near', 0x73f5d
    elif k < 0.82:
        args = [door, r.choice([0, 1])]
        op, addr = 'move', 0x99922
    elif k < 0.85:
        args = [player, r.choice([did, 0x1234]), r.randrange(30)]
        op, addr = 'key', 0x13a00
    elif k < 0.88:
        args = [r.choice([0, 1, 5, 10, 19, 20, 30])]
        op, addr = 'judge', 0x138e4
    elif k < 0.91:
        args = []
        op, addr = 'about', 0x40bcd
    elif k < 0.915:
        args = []
        op, addr = 'shut', 0x72851
    elif k < 0.93:
        a0 = r.randrange(0x10000)
        args = [a0, r.choice([r.randrange(0x10000), a0 + 0x400, a0 - 0x400, a0 + 0x401, a0 - 0x401, a0]) & 0xFFFF,
                SCR + 0xC0]
        e.w32(SCR + 0xC0, 0x5555)
        op, addr = 'turn', 0x62ef7
    elif k < 0.95:
        args = [r.choice([0, crs[0], crs[1]])]
        op, addr = 'alert', 0x63ddc
    else:
        args = [r.choice([0, 1])]
        op, addr = 'start', 0x72ac7
    regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), args))
    NOTED[0] = False
    DSTALE.clear()
    try:
        res = '%x' % e.call(addr, budget=BUDGET, **regs)
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    except emu.Fault:
        res = 'fault'
    if os.environ.get('ATTACK_DUMP') == str(n):
        sys.stderr.write('SCR %s\n' % e.read(SCR, 0x100).hex())
    if real:
        ans += ' real:%x pbuf:%s' % (q['rec'], ','.join('%x.%x.%x' % t for t in picks) or '-')
    print('%d %s %s | %s | %s stale:%s | %s %s | %s %d' % (
        n, op, ' '.join('%x' % a for a in args), ' '.join('%x:%d:%x' % t for t in w), ans,
        ','.join('%x' % v for v in stales), res, ' ; '.join(calls) or '-',
        pw.digests() + ' %08x' % fnv(e.read(SCR, 0x100)), e.u32(emu.RAND_SEED)) + tail())


for n in range(count):
    case(n, r)
# the pick block (own stream): 13F4B runs for real from the swing
ra = random.Random(SEED0 * 1000 + 1)
for n in range(count, count + 300):
    case(n, ra, True)
# the note block (own stream): a bashed house door noted on the town map
# by 287BD for real - its keeper, its notes file and its load's box (see
# note_aim)
rn = random.Random(SEED0 * 1000 + 2)
_rsc = open(os.path.join(sys.argv[2], 'ARENA2', 'TEXT.RSC'), 'rb').read()
RSC_IDS[:] = sorted({int.from_bytes(_rsc[2 + 6 * k:4 + 6 * k], 'little') & 0x7FFF
                     for k in range(int.from_bytes(_rsc[:2], 'little') // 6)})
for n in range(count + 300, count + 300 + 200):
    case(n, rn, aim='note')
