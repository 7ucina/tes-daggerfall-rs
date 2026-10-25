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
for a, regs in ((0x69938, ('eax', 'edx', 'ebx')), (0x3f09f, ('eax', 'edx')), (0x5aae4, ('eax', 'edx', 'ebx')),
                (0x4a82a, ('eax', 'edx')), (0x142790, ()), (0x8c566, ('eax', 'edx')), (0x7cc66, ()),
                (0xcdd81, ('eax',)), (0x4a6b5, ('eax', 'edx', 'ebx')), (0x2e914, ('eax', 'edx', 'ebx')),
                (0x65a8c, ('eax', 'edx', 'ebx')), (0x65937, ('eax', 'edx', 'ebx', 'ecx'))):
    e.record(a, '%x' % a, calls, regs=regs)


def apply(m):
    # 89035 the effect applied: its block (strength +50h, +1, kind +6 of
    # the +47h block) logged too - 6546F deletes the object right after
    o = m.reg('eax')
    calls.append(' '.join('%x' % v for v in [0x89035, o, m.reg('edx'), m.reg('ebx'), m.u16(o + 0x47 + 0x50),
                                             m.u8(o + 0x48), m.u8(o + 0x4d)]))


e.stub(0x89035, apply)
e.record(0x7cba1, '7cba1', calls, regs=('eax',), ret=lambda: LINE)


def queued(name, default):
    def ret():
        q = queues.get(name, [])
        return q.pop(0) if q else default
    return ret


e.record(0x8c5c9, '8c5c9', calls, regs=(), ret=queued('8c5c9', 1))
e.record(0x99922, '99922', calls, regs=('eax', 'edx'), ret=queued('99922', 0))


def move(m):
    args = [m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx')] + [m.stack_arg(i) for i in range(3)]
    calls.append(' '.join('%x' % v for v in [0x8deb4] + args))
    m.pop_args = 12


e.stub(0x8deb4, move)


def case(n, r, aim):
    def pick(*vals):
        return r.choice(vals)

    pw.restore()
    world = pw.world()
    player = pw.player()
    sizes = [pick(0x40, 0x60) for _ in range(pick(1, 2, 3, 4))]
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
    if aim:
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
