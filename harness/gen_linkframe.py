"""links.c's per-frame motion (tests/linkframe.rs): 64708 moving every
link in the moving list, 6480F one record by its kind, and its helpers
6530C (a text shown a line at a time), 65398 (a riddle's answer), 65864
(a spell record by id) and 6546F (an effect put on the player), on a
pool-backed world (harness/poolworld.py).

Each case makes the player and a few objects under the world root, fills
the links table (40h records) from fill(case) and the moving list from
fill(case + 1000000), and writes the case's records over them: kinds of
every handler, axes, times and speeds near their edges, flags, locks and
groups, objects (some mounted: +33h -> its +3Fh -> its +33h), with the
tick count, the trap countdown, the player's level and the camera. The
booted session leaves every global these read at 0, so each case plants
them: the text buffer [195C44], the answers at 190FE4, the riddle's line
(7CBA1's answer), the spell table [195B04] and the work buffer [147954]
live in a scratch area above the arena, 256 KB planted in full each case
and digested (65864's search runs on through it to a match: past it,
whatever an earlier case left - a riddle's screen copy - would decide).

Stubbed (logged with their registers): 69938, 3F09F, 5AAE4, 4A82A,
7CBA1 (answers LINE), 142790, 8C566, 8C5C9 (answers from the case's
queue, then 1), 7CC66, CDD81, 4A6B5, 8DEB4 (three stack arguments),
99922 (answers from the case's queue, then 0), 2E914, 65A8C, 65937,
89035. The fatal box (8DCE3 out of pool) is logged.

Line: case op | sizes | writes addr:width:value | args | queues | result
calls | digests: DGROUP, the arena, its top, the scratch area"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import missilestubs  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

LINKS, COUNT, ACTIVE, ACOUNT, SIZE = 0x199d78, 0x1a3a78, 0x1a3978, 0x1a3a7c, 0x27
SCRATCH = 0x1c20000
TEXT, LINE, SPELLS, WORK = SCRATCH, SCRATCH + 0x400, SCRATCH + 0x600, SCRATCH + 0x1000
SCRATCH_SIZE = 0x40000
ANSWERS = 0x190fe4
KINDS = [0, 1, 1, 1, 8, 8, 8, 0x81, 0x82, 9, 0xa, 0xb, 0xc, 0xd, 0xe, 0xf, 0x10, 0x11, 0x12, 0x13, 0x14,
         0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f, 0x63, 2, 0x20, 0x80, 0xff]

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
calls = []
queues = {}
e.fatal_box('50069', calls)
for a, regs in ((0x69938, ('eax', 'edx', 'ebx')), (0x3f09f, ('eax', 'edx')),
                (0x4a82a, ('eax', 'edx')), (0x142790, ()), (0x8c566, ('eax', 'edx')), (0x7cc66, ()),
                (0xcdd81, ('eax',)), (0x4a6b5, ('eax', 'edx', 'ebx')),
                # what the ported callees (door 99922, damage 2E914, the
                # diseases 65A8C/65937, the applier 89035 - all run for
                # real) call that isn't ported: linkframe.rs's Via. 40AFD,
                # 40FC1 (death 2ECBE) and 2F3FA run for real too.
                (0x64589, ('eax', 'edx')), (0x1b470, ('eax', 'edx')),
                (0x797e2, ('eax', 'edx')), (0x3edf4, ('eax', 'edx', 'ebx')),
                (0x7de23, ('eax',)), (0x96f95, ('eax',)), (0x67270, ()), (0x5a9f8, ('eax', 'edx')),
                (0x601ed, ('eax', 'edx')), (0x2f369, ('eax',)), (0x5b772, ('eax', 'edx')), (0x20c87, ('eax',)),
                (0xcd53c, ())):
    e.record(a, '%x' % a, calls, regs=regs)
# 65937 runs from 6480F; from a hit (HitHooks, two arguments) it would be stubbed
e.record(0x65937, '65937', calls, regs=('eax', 'edx'), unless=lambda ra: 0x6480f <= ra < 0x6530c)
# 2F490 (the hurt picture) runs for real inside the cast (5ABE6..5B206:
# missile.rs's flash), as gen_effect.py has it
e.record(0x2f490, '2f490', calls, regs=('eax', 'edx', 'ebx'), unless=lambda ra: 0x5abe6 <= ra < 0x5b206)
# 5AAE4 by address, but for real from 6480F in aim block 3
e.record(0x5aae4, '5aae4', calls, regs=('eax', 'edx', 'ebx'), unless=lambda ra: REAL[0] and 0x6480f <= ra < 0x6530c)

# aim block 3: the trap's spell 5AAE4 runs for real when 6480F calls it
# (linkframe.rs's cast: effect::add_effect), stubbed as gen_effect.py
# stubs the effect runtime - missiles as missilestubs (answers in the
# queues sight/way/col/met; 135DE4 answers PICTURE), the appliers'
# presentation recorded by address, the input read clearing its flag,
# 7D62B's seven arguments logged; 5ABE6 (the cast) and 2F72F run for
# real; the landing's stale word (5B408's [esp-20h]) is planted 0, the
# port's stand-in
REAL = [False]
PICTURE = SCRATCH + 0x2000
HMQ = {'sight': [], 'way': [], 'col': [], 'met': 0}
missilestubs.install(e, calls, HMQ, PICTURE, skip={0x69938, 0x64589, 0x2f72f, 0x5abe6})
for a, regs in ((0x3ec2a, ('eax', 'edx')), (0x58e15, ()), (0x728d2, ()), (0x7d3ca, ('eax',)), (0x82487, ()),
                (0x92349, ()), (0x1d739, ()), (0x60430, ('eax', 'edx')), (0x6077f, ('eax', 'edx')),
                (0x5f75b, ('eax', 'edx'))):
    e.record(a, '%x' % a, calls, regs=regs)


def input_read(m):
    calls.append('12b136')
    m.w8(0x12ac00, 0)


e.stub(0x12b136, input_read)


def ask(m):
    calls.append('7d62b %x %x %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                                  m.stack_arg(0), m.stack_arg(1), m.stack_arg(2)))
    m.pop_args = 12


e.stub(0x7d62b, ask)
e.uc.hook_add(emu.UC_HOOK_CODE, lambda uc, a, sz, _: e.w32(e.reg('esp') - 0x20, 0), begin=0x5b408, end=0x5b408)
KINDS_T = e.read(0x17b202, 0x100)
# the seven cost formulas' types below the appliers' table end (34h)
SPELL_TYPES = [t for t in range(0x34) if 1 <= KINDS_T[t] <= 7]


def spell_record(q, n, sid):
    """A spellbook entry (gen_diseaseday.held_record's shape), id `sid`,
    in use."""
    b = bytearray(fill(n * 16 + 9, 0x59))
    effects = q.randrange(1, 4)
    for i in range(3):
        b[2 * i] = q.choice(SPELL_TYPES) if i < effects else 0xff
        b[2 * i + 1] = q.choice([0, 1, 2, 3, q.randrange(8), 8, 9, 10, q.randrange(256)])
        b[0xe + 3 * i] = q.choice([0xff, 1, 2, 5, q.randrange(30)])
        b[0xf + 3 * i] = q.choice([0, 1, 2, q.randrange(10)])
        b[0x10 + 3 * i] = q.choice([1, 1, 2, 4, q.randrange(1, 20), 0xfe])
        b[0x17 + 3 * i] = q.randrange(60)
        b[0x18 + 3 * i] = q.randrange(6)
        b[0x19 + 3 * i] = q.choice([1, 2, 3, 5, q.randrange(1, 10)])
        lo1, lo2 = q.randrange(10), q.randrange(5)
        b[0x20 + 5 * i:0x25 + 5 * i] = bytes([lo1, lo1 + q.randrange(10), lo2, lo2 + q.randrange(5),
                                              q.choice([1, 1, 2, 3, q.randrange(1, 8)])])
    for k in (0x12, 0x14, 0x16):
        b[k] = q.choice(SPELL_TYPES + [0xff])
    b[6] = q.randrange(6)
    b[7] = q.choice([0, 0, 1, 2, 3, 4, 5])
    b[0x2f] = 1
    if q.random() < 0.5:
        b[0x3f:0x43] = bytes(4)
    b[0x48] = q.choice([0, 5, 0xfa])
    b[0x49] = sid
    b[0x50] = 0
    return bytes(b)


def loot(m):
    # 2257C(obj, 0, &place, 0): the 7 dwords at EBX
    to = m.reg('ebx')
    calls.append(' '.join('%x' % v for v in [0x2257c, m.reg('eax'), m.reg('edx')] +
                          [m.u32(to + 4 * i) for i in range(7)] + [m.reg('ecx')]))


e.stub(0x2257c, loot)
e.record(0x7cba1, '7cba1', calls, regs=('eax',), ret=lambda: LINE)


def queued(name, default):
    def ret():
        q = queues.get(name, [])
        return q.pop(0) if q else default
    return ret


e.record(0x8c5c9, '8c5c9', calls, regs=(), ret=queued('8c5c9', 1))
e.record(0x6328f, '6328f', calls, regs=('eax', 'edx', 'ebx', 'ecx'), ret=queued('6328f', 0))


def move(m):
    args = [m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx')] + [m.stack_arg(i) for i in range(3)]
    calls.append(' '.join('%x' % v for v in [0x8deb4] + args))
    m.pop_args = 12


e.stub(0x8deb4, move)


def aim2(r, pick, st, objs, player, q):
    """Aim block 2: the ported callees' branches (door 99922, damage
    2E914 with death 2ECBE and the guards 40AFD/40FC1, the diseases
    65A8C/65937, the applier 89035), on record 0 of a kind that calls one."""
    rec = LINKS
    kind = pick(0x10, 0x12, 0x13, 0x14, 0x15, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1a, 0x1b, 0x1b)
    st(rec + 9, 1, kind)
    st(rec + 0xc, 1, pick(0, 2, 4, 6))
    st(0x195798, 4, pick(0, 1, 5))
    st(0x195ab0, 4, 5)
    lvl = pick(0, 1, 1, 2, 3, 10)
    st(player + 0x47 + 0x81, 1, lvl)
    st(rec + 4, 1, pick(0, 1, 2, 7, r.randrange(256)))
    if kind == 0x15 and r.random() < 0.3:
        st(rec + 3, 1, 0)   # with level 0: damage of 0
        st(rec + 4, 1, 0)
    # the class's immunity bits (disease 40h, special 4)
    st(0x195bec, 4, SCRATCH + 0x3f000)
    st(SCRATCH + 0x3f001, 1, pick(0, 0, 0, 0x40, 4, 0xff))
    st(0x195ae8, 1, pick(0, 0, 0x20, 0x40, 0x60))
    st(0x1962b2, 1, pick(0, 0, 0, 1, 2))
    st(0x19628d, 1, pick(0, 0, 1))
    st(0x196274, 1, pick(0, 0, 0x15))
    # the player's absorbing pool (+8Bh bit 40h, +219h), at its edge for an
    # effect's known magnitude
    blk = player + 0x47
    st(blk + 0x8b, 1, pick(0, 0, 0x40, 0x20))
    mag = (e.u8(rec + 4) * lvl) & 0xFFFF
    st(blk + 0x219, 4, pick(mag + 0x2dc6c0, mag + 0x2dc6c0, mag + 0x2dc6c0 + pick(-1, 1), r.getrandbits(32), 0))
    # the diseases' saving-throw modifiers (booted, they make the player
    # resist nearly always): the throw failing, half-failing or holding
    st(0x18ddd4, 4, pick(0, 0x64, 0x20, -0x40))
    st(0x18dde0, 4, pick(0, 0x64, 0x20, -0x40))
    # the player's resistances (+230h..: the session's 00 00 13 27 has the
    # special diseases' bit 4 in +233h, resisting every one outright)
    st(blk + 0x231, 1, pick(0, 0, 0, 4, 0x40))
    st(blk + 0x233, 1, pick(0x27, 0x23, 0x23, 0))
    # a guard about (40AFD) or a person who is not; the same list is the
    # creatures 99922's alert walks
    person = objs[-1]
    if r.random() < 0.6:
        st(person + 0x1b, 2, pick(0xc780, 0xc7ff, 0xc77f, 0xc800))
        st(person + 0x270, 1, pick(1, 1, 0, 2))
        st(0x195b14, 4, 1)
        st(0x190504, 4, person)
    else:
        st(0x195b14, 4, 0)
    # the door: its object, flags, the area kind, the thing's sound flag
    door = objs[0]
    st(rec + 0x23, 4, door)
    st(door + 0x2e, 1, pick(0, 0x40, 0x80, 0xc0))
    st(door + 0x15, 2, pick(0x40, 0x100, 0x140, 0))
    st(0x1789fa, 1, pick(1, 2, 3))
    st(0x196297, 1, pick(0, 1))
    q['6328f'] = [pick(0, 1, 1) for _ in range(3)]
    focus = pick('pool', 'zero', None, None, None, None)
    if focus == 'pool':
        # an effect whose magnitude meets the absorbing pool at its edge
        lvl = pick(1, 2, 3)
        st(rec + 9, 1, pick(0x16, 0x17, 0x18, 0x19))
        st(rec + 4, 1, pick(1, 2, 7))
        st(player + 0x47 + 0x81, 1, lvl)
        st(0x195ae8, 1, 0)
        st(0x1962b2, 1, 0)
        st(blk + 0x8b, 1, 0x40)
        mag = (e.u8(rec + 4) * lvl) & 0xFFFF
        st(blk + 0x219, 4, mag + 0x2dc6c0 + pick(0, 0, -1, 1))
    elif focus == 'zero':
        # the damage trap at level 0: a damage of 0
        st(rec + 9, 1, 0x15)
        st(rec + 3, 1, 0)
        st(rec + 4, 1, 0)
        st(player + 0x47 + 0x81, 1, 0)
        st(0x1962b2, 1, 0)
    if r.random() < 0.15:
        # the player object past memory: damage faults inside 2E914
        st(0x195aa0, 4, pick(0x1fffff0, 0x1fffffe))


def case(n, r, aim):
    def pick(*vals):
        return r.choice(vals)

    pw.restore()
    world = pw.world()
    player = pw.player()
    sizes = [pick(0x40, 0x60) for _ in range(pick(1, 2, 3, 4))]
    if aim == 2:
        sizes.append(0x280)  # a person (40AFD's list reads its +270h)
    objs = [pw.child(world, z) for z in sizes]
    # a mount (made as the original's own tree: a world child and its
    # child; writing +3Fh by hand would tie the tree in loops)
    mount = pw.child(world, 0x40)
    inner = pw.child(mount, 0x40)
    w = []

    def st(a, width, v):
        v &= (1 << (8 * width)) - 1
        e.write(a, v.to_bytes(width, 'little'))
        w.append('%x:%d:%x' % (a, width, v))

    def text(a, s):
        # bytes written as dword pokes (the line's own form)
        s = s + bytes(-len(s) % 4)
        for k in range(0, len(s), 4):
            st(a + k, 4, int.from_bytes(s[k:k + 4], 'little'))

    e.write(LINKS, fill(n, 0x40 * SIZE))
    e.write(ACTIVE, fill(n + 1000000, 0x100))
    e.write(SCRATCH, fill(n + 2000000, SCRATCH_SIZE))
    op = pick('frame', 'frame', 'frame', 'frame', 'step', 'step', 'step', 'show', 'answer', 'spell', 'effect')
    nl = pick(1, 2, 4, 8, 12)
    st(COUNT, 4, nl)
    targets = objs + [player, 0]
    for o in objs:
        for off in (1, 3, 5):
            st(o + off, 2, pick(0, 0x7ff, 0x800, r.randrange(0x10000)))
        for off in (7, 0xb, 0xf):
            st(o + off, 4, pick(0, 0x10000, r.getrandbits(32)))
        st(o, 1, pick(0, 0x20, 2, r.randrange(256)))
        st(o + 0x15, 2, pick(0, 0x40, 0x100, 0x140, r.randrange(0x10000)))
        st(o + 0x33, 4, 0)
        if r.random() < 0.3:
            # on the mount: +33h the mount, whose first child's +33h is
            # where the position goes
            st(o + 0x33, 4, mount)
            st(inner + 0x33, 4, pick(r.choice(objs + [player]), 0))
    for i in range(nl):
        rec = LINKS + SIZE * i
        st(rec, 2, pick(r.randrange(0x10000), r.randrange(4), 0x8000))
        st(rec + 3, 1, pick(0, 0, 1, 5, 0x10, 0xff))
        st(rec + 4, 1, pick(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0x11, 0x23, 0x10, 0xf6, r.randrange(256)))
        st(rec + 5, 2, pick(0, 1, 30, 0x7fff, 0x8000, 0xffff, r.randrange(0x10000)))
        st(rec + 9, 1, pick(*KINDS))
        st(rec + 0xa, 1, pick(0, 0, 0, 1, 2) if i + 3 < nl else 0)
        st(rec + 0xb, 1, pick(0, 0x11, 0x12, 0x21, 0xf0, r.randrange(256)))
        st(rec + 0xc, 1, pick(0, 1, 2, 4, 6, 8, 0x10, 0x22, r.randrange(256)))
        st(rec + 0xd, 4, pick(0, 0x7ff, 0x10000, r.getrandbits(32)))
        st(rec + 0x11, 4, pick(0, 0x10000, 0xffff0000, 0x1234, r.getrandbits(32)))
        st(rec + 0x19, 4, r.getrandbits(32))
        st(rec + 0x23, 4, pick(*targets) if r.random() < 0.95 else r.getrandbits(32))
    na = pick(0, 1, 1, 2, 3)
    st(ACOUNT, 4, na)
    for i in range(na):
        st(ACTIVE + 4 * i, 4, LINKS + SIZE * r.randrange(nl))
    # the tick count: some records' time just passed, some not
    ticks = r.getrandbits(32)
    if r.random() < 0.6:
        rec = LINKS + SIZE * r.randrange(nl)
        t = e.u16(rec + 5)
        t = t - 0x10000 if t & 0x8000 else t
        ticks = (e.u32(rec + 0x19) + t + pick(0, 1, 2, -1, 100)) & 0xFFFFFFFF
    st(0x46c, 4, ticks)
    st(0x1a3a80, 1, pick(0, 1, 2, 0xf))
    st(0x1a3a81, 1, pick(0, 0xff, 0xfe, 0xf0))
    st(0x195798, 4, pick(0, 1, 5, 1000, 0x80000000))
    st(0x195ab0, 4, pick(0, 1, 5, 6))
    st(0x1959ac, 4, r.getrandbits(32))
    st(player + 0x47 + 0x81, 1, pick(0, 1, 2, 10, 255))
    st(player + 0x47 + 0x8d, 2, pick(0, 1, 100, r.randrange(0x10000)))
    st(0x195aa4, 4, r.choice(objs + [player]))
    st(0x196276, 1, pick(0, 1, 2))
    st(0x1962aa, 1, pick(0, 0, 0, 1))
    st(0x147954, 4, WORK)
    # the text record (FC/FD line ends), the answers and the typed line
    lines = [bytes(r.choice(b'abcXYZ ') for _ in range(r.randrange(0, 6))) for _ in range(pick(1, 2, 3))]
    body = b''
    for k, s in enumerate(lines):
        body += s + (bytes([pick(0xfc, 0xfd, 0xfc)]) if k + 1 < len(lines) else b'')
    st(0x195c44, 4, TEXT)
    text(TEXT, body + bytes(pick(1, 1, 2)) + bytes(r.choice(b'ab') for _ in range(pick(0, 0, 2))) + bytes(4))
    words = [bytes(r.choice(b'abAB') for _ in range(r.randrange(1, 4))) for _ in range(pick(1, 2, 3))]
    sep = pick(b',', b'"', b', ')
    text(ANSWERS, pick(b'', b'x', b'"') + sep.join(words) + bytes(4))
    typed = r.choice(words + [b'zz', b'']) if r.random() < 0.8 else r.choice(words).upper()
    text(LINE, b'\0\0' + typed + bytes(4))
    st(0x195b04, 4, SPELLS)
    for k in range(4):
        sp = SPELLS + 0x59 * k
        st(sp + 7, 1, pick(0, 0, 1))
        st(sp + 0x2f, 1, pick(0, 1, 1))
        st(sp + 0x49, 1, pick(0, 1, 5, 0x10, r.randrange(256)))
    q = {'8c5c9': [pick(0, 0, 1) for _ in range(pick(0, 1, 2, 3))],
         '99922': [pick(0, 1, 1) for _ in range(3)]}
    REAL[0] = aim == 3
    HMQ.update(sight=[], way=[], col=[], met=0)
    if aim == 3:
        # the trap's spell for real: record 0 a kind-9 trap whose countdown
        # runs out, its spell a crafted entry (types the cost formulas
        # know) at the book's first slot; the missile answers queued
        rec = LINKS
        st(rec + 9, 1, 9)
        st(rec + 0xc, 1, pick(0, 2, 4, 6))
        sid = pick(1, 5, 0x10, r.randrange(256))
        st(rec + 3, 1, sid)
        st(0x195798, 4, pick(0, 1, 5))
        st(0x195ab0, 4, 5)
        st(player + 0x47 + 0x81, 1, pick(1, 2, 10, 255))
        b = spell_record(r, n, sid)
        for k in range(0, 0x58, 4):
            st(SPELLS + k, 4, int.from_bytes(b[k:k + 4], 'little'))
        st(SPELLS + 0x58, 1, b[0x58])
        HMQ['sight'] = [pick(0, 1, 1) for _ in range(4)]
        HMQ['way'] = [pick(0, 0, 1) for _ in range(4)]
        HMQ['col'] = [pick(0, 0, 2, 8) for _ in range(4)]
        HMQ['met'] = pick(0, r.choice(objs + [player]))
        for k in ('sight', 'way', 'col'):
            q[k] = list(HMQ[k])
        q['met'] = [HMQ['met']]
        q['real'] = [1]
        op = 'step'
    elif aim == 2:
        aim2(r, pick, st, objs, player, q)
        op = pick('step', 'step', 'step', 'frame')
        if op == 'frame':
            st(ACOUNT, 4, 1)
            st(ACTIVE, 4, LINKS)
            st(LINKS + 0xa, 1, 0)
    elif aim:
        rec = LINKS
        st(rec + 0xc, 1, pick(0, 2, 4, 6))
        s = pick('noobj', 'noobj', 'mount0', 'dmg', 'effect')
        if s == 'noobj':
            st(rec + 0x23, 4, 0)
            st(rec + 9, 1, pick(1, 1, 8, 0xf, 0x1c, 0x1f))
            st(0, 1, pick(0, 0x20, 7))
            st(0x33, 4, pick(mount, objs[0], 0))
            st(inner + 0x33, 4, pick(r.choice(objs + [player]), 0))
        elif s == 'mount0':
            o = objs[0]
            st(rec + 0x23, 4, o)
            st(rec + 9, 1, 1)
            st(o + 0x33, 4, r.choice(objs))   # a plain object: its +3Fh is 0
            st(0x33, 4, pick(r.choice(objs + [player]), 0))
        elif s == 'dmg':
            st(rec + 9, 1, 0x15)
            st(rec + 3, 1, 0)
            st(rec + 4, 1, pick(0, 0, 1, 2))
            st(0x195798, 4, pick(1, 5))
            st(0x195ab0, 4, 5)
            st(player + 0x47 + 0x81, 1, pick(1, 10, 255))
        else:
            st(rec + 9, 1, pick(0x16, 0x17, 0x18, 0x19))
            st(player + 0x47 + 0x81, 1, pick(1, 10, 255))
        op = pick('step', 'step', 'frame')
        if op == 'frame':
            st(ACOUNT, 4, 1)
            st(ACTIVE, 4, rec)
            st(rec + 0xa, 1, 0)
    queues.clear()
    queues.update({k: list(v) for k, v in q.items()})
    args = []
    if op == 'step':
        args = [LINKS + SIZE * r.randrange(nl)]
    elif op == 'show':
        args = [pick(0x1518, 0x1e15, r.randrange(0x10000))]
    elif op == 'answer':
        args = [pick(0x1618, r.randrange(0x10000)), LINE + 2]
    elif op == 'spell':
        args = [pick(*[e.u8(SPELLS + 0x59 * k + 0x49) for k in range(4)], r.randrange(256))]
    elif op == 'effect':
        args = [pick(0, 1, 2, 3), pick(0, 1, 5, 0x100, r.getrandbits(32))]
    if aim and op == 'step':
        args = [LINKS]
    addr = {'frame': 0x64708, 'step': 0x6480f, 'show': 0x6530c, 'answer': 0x65398, 'spell': 0x65864,
            'effect': 0x6546f}[op]
    calls.clear()
    try:
        res = '%x' % e.call(addr, **dict(zip(('eax', 'edx'), args)), budget=20_000_000)
        if op in ('frame', 'show', 'effect'):
            res = '0'
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    qs = ' '.join('%s:%s' % (k, ','.join('%x' % v for v in q[k]) or '-') for k in sorted(q))
    print('%d %s | %s | %s | %s | %s | %s %s | %s %08x %08x' % (
        n, op, ' '.join('%x' % z for z in sizes), ' '.join(w), ' '.join('%x' % a for a in args) or '-', qs, res,
        ' ; '.join(calls) or '-', pw.digests(), fnv(e.read(SCRATCH, SCRATCH_SIZE)), fnv(e.read(0, 0x1000))))


r = random.Random(seed0)
for n in range(count):
    case(n, r, False)
# aim block 1 (its own stream): records with no object (their writes go to
# low memory - a frame stamp at 2Bh, a mount read through [33h], planted),
# a mount with no child, the damage trap with a zero low bound as the
# countdown runs out, and the effects 16h..19h
r = random.Random(seed0 * 1000 + 1)
for n in range(count, count + 300):
    case(n, r, True)
# aim block 2 (its own stream): the ported callees' branches - the guards
# about, the class's immunities, the absorbing pool's edge, a damage of 0,
# the door's flags and the area kind, creatures hearing, and the player
# object past memory (a fault inside the damage)
r = random.Random(seed0 * 1000 + 2)
for n in range(count + 300, count + 600):
    case(n, r, 2)
# aim block 3 (its own stream): the trap's spell cast for real (5AAE4,
# effect.rs's runtime) from crafted spellbook entries
r = random.Random(seed0 * 1000 + 3)
for n in range(count + 600, count + 800):
    case(n, r, 3)
