"""quests.c's event side on a booted object session (tests/quests.rs):
the trigger 4BBD8, the broadcast 4BC43 (both delivering through 2B26B and
its conditions 29324/294E5/29441/28FAD/29490/29738), a delivery to one
quest 2B26B, ending the current quest 4BCA6 (3081B/8ECBD/8EBFD), a new quest number 4C787, the name
list 4C4A0, picking a quest file 4C274 (over the real ARENA2 listing: the
names it rolls among are the game's own file names, only digested), and
relinking the quest maps 4C759/4C588/4C526 (310E1, the twin made for an
object with none, runs for real). After those, a stream of its own
(EXTRA cases, argument 5): a person of a faction talked to 2C406 and a
faction's person's quest event 31843 (a planted faction tree, each
quest's section 3).

The error box 50069 ends the game (exit code 10): a case reaching it is
'exit' (the port gives None).

The session: boot, the object system (8D8CC), then under the world a
quest root with 4 quests (kind 0Eh, blocks 1000h), 2 places, 8 event
objects and 2 shadows, and 8 items (some under the player, one in
each shadow). Each case
writes fields (ops) and runs one operation.

Line: case | ops | op args | result | calls | digests"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

RES, TASKREC, SCR, NAMES, MARK = 0x340000, 0x342000, 0x370000, 0x371000, 0x372000
BUFS = [(RES, 0x800), (TASKREC, 0x100), (SCR, 0x1000), (NAMES, 0x40), (MARK, 0x10)]
IMAGE = (0x10000, 0x1B4000 - 0x10000)
STUBS = {0x3F09F: 2, 0x7DE23: 1, 0x3EDF4: 3, 0x45E45: 1, 0x50069: 1}
REGS = ('eax', 'edx', 'ebx', 'ecx')

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
EXTRA = int(sys.argv[5]) if len(sys.argv) > 5 else 600
OFFERS = int(sys.argv[6]) if len(sys.argv) > 6 else 300
log, answers, fatal = [], random.Random(0), [0]
e.call(0x8d8cc)
world = e.u32(0x195AC4)


def new(parent, size):
    return e.call(0x8dce3, eax=parent, edx=0, ebx=size)


# the session (tests/quests.rs builds the same, in this order)
PLAYER_OBJ = new(world, 0x300)
ROOT = new(world, 0x40)
QUESTS = [new(ROOT, 0x1000) for _ in range(4)]
PLACES = [new(world, 0x40) for _ in range(2)]
EVENTS = [new(world, 0x100) for _ in range(8)]
SHADOWS = [new(p, 0x40) for p in PLACES]
ITEMS = [new(PLAYER_OBJ, 0x80) for _ in range(3)] + [new(PLACES[0], 0x80), new(PLACES[1], 0x80),
                                                     new(world, 0x80)] + [new(s, 0x80) for s in SHADOWS]
snap = dos.Snapshot(e, d)


def stub(addr, n):
    def fn(m):
        args = [m.reg(x) for x in REGS[:n]]
        ret = answers.choice([0, MARK]) if addr == 0x45E45 else 0
        if addr == 0x50069:
            fatal[0] = 1   # the game ends (the case stops comparing here)
            m.w32(0x187CAD, 0)
        m.set_reg('eax', ret)
        log.append('%x %s=%x' % (addr, ','.join('%x' % v for v in args), ret))
    e.stub(addr, fn)


for a, n in STUBS.items():
    stub(a, n)


def w(ops, addr, fmt, *v):
    ops.append('w %x %s' % (addr, struct.pack(fmt, *v).hex()))


def apply(ops):
    for op in ops:
        p = op.split(' ')
        if p[0] == 'f':
            e.write(int(p[1], 16), fill(int(p[3]), int(p[2], 16)))
        else:
            e.write(int(p[1], 16), bytes.fromhex(p[2]))


RECS = [RES + 0x40 * i for i in range(8)]  # few, so objects and actions meet
NEAR = RECS[:2] * 3 + RECS  # mostly two, so actions and events meet often
IDS = [1, 2, 3, 5, 7, 0x80, 0xFE, 0xFF]
KINDS = [1, 1, 2, 2, 3, 3, 5, 5, 0x15, 0x15, 0x1C, 0x1C, 0x47, 0x47, 0x49, 0x49, 0x4E, 0x4E, 0, 4, 6, 0x48]

LETTERS = b'ABCDEFGHIJKLMNOPRSTUVWXYZ0123456789$'


def pick_case(ops):
    # the roots the listing is made from (one sometimes missing)
    for a, root in ((0x1917E4, b'c:\\dagger\\arena2\\'), (0x191834, b'd:\\dagger\\arena2\\')):
        root = root if r.random() < 0.85 else b'x:\\none\\'
        w(ops, a, '<%ds' % (len(root) + 1), root)
    w(ops, 0x195BF8, '<I', MARK)
    w(ops, MARK, '<H', r.choice([0, 4, 0xFFFB, r.randrange(0x10000)]))
    w(ops, emu.RAND_SEED, '<I', r.getrandbits(32))
    a, b = r.choice(LETTERS), r.choice(LETTERS)
    c = r.choice(b'0001')
    d = r.choice(b'CCCBBX')
    return 'p %x %x %x %x %x' % (a, b, c, d, r.choice([0, 1, 2, 3, 5, 9, 0xFF, r.randrange(256)]))


def relink_case(ops):
    wk = e.u16(world + 0x21)
    objs = PLACES + SHADOWS + ITEMS + EVENTS
    for i, o in enumerate(objs):
        w(ops, o + 0x1F, '<HH', i + 1, r.choice([wk, wk, wk, 0x320, 0x700]))
    for o in PLACES + SHADOWS + ITEMS:
        k = r.random()
        w(ops, o + 0x33, '<I', r.choice([0, 0, 0, r.choice(EVENTS)]))
        w(ops, o + 0x15, '<H', r.choice([0, 0x800, 0x801, 1]))
        if k < 0.4:     # a quest person, after a world person's number
            w(ops, o, '<B', 0x29)
            w(ops, o + 0x21, '<H', 0x320)
            w(ops, o + 0x59, '<H', r.choice([0, 1, 5, 0x100, 9]))
        elif k < 0.8:   # another object, after a world object's id
            w(ops, o, '<B', r.choice([8, 0x12, 0x2B, 2, 9]))
            w(ops, o + 0x1F, '<HH', r.randrange(1, len(objs) + 3), wk)
    for ev in EVENTS:   # +33 tied mostly not (the person tied twice is fatal)
        w(ops, ev + 0x33, '<I', r.choice([0, 0, 0, 0, r.choice(NEAR)]))
    w(ops, 0x1959A8, '<I', r.choice(PLACES + SHADOWS + [ITEMS[3], EVENTS[0]]))
    return 'r'


def session(n):
    answers.seed(n)
    ops = ['f %x %x %d' % (a, s, n * 16 + k) for k, (a, s) in enumerate(BUFS)]
    qids = [r.choice(IDS) for _ in QUESTS]
    kinds = []  # each quest's action kinds
    for q, qid in zip(QUESTS, qids):
        b = q + 0x47
        w(ops, q, '<B', r.choice([0x0E, 0x0E, 0x0E, 0x0D]))
        nact = r.randrange(0, 15)
        kinds.append([])
        w(ops, b, '<h', qid)
        w(ops, b + 0x20, '<h', nact)
        w(ops, b + 0x34, '<h', 0x100)
        for i in range(nact):
            a = b + 0x100 + 0x57 * i
            kinds[-1].append(r.choice(KINDS))
            w(ops, a, '<HH', kinds[-1][-1], r.choice([0, 0, 1, 0x2000, 0x2001, r.randrange(0x10000)]))
            for k in range(2):
                s = a + 0xF * k
                w(ops, s + 6, '<BI', r.choice([0, 0, 1]), r.choice([0, TASKREC + 4 * r.randrange(32)]))
                w(ops, s + 0xD, '<i', r.choice([0, 0, -1, 1]))
            for o in (0x20, 0x2F, 0x3E):  # what the event is matched against
                w(ops, a + o, '<I', r.choice(NEAR))
            for o in (0x16, 0x25, 0x34):  # the records whose flag 2000h ends it
                w(ops, a + o, '<I', r.choice(RECS))
            w(ops, a + 0x1C, '<I', r.choice([0, 1, 5, 0x100, r.randrange(0x10000)]))
            w(ops, a + 0x2B, '<i', r.choice([0, 1, 2, 3, 5, 50, 100, 1000, r.randrange(-3, 300)]))
            w(ops, a + 0x51, '<H', r.choice([0xFFFF, r.randrange(0x400), 0x8000 | r.randrange(0x400)]))
    for rec in RECS:
        w(ops, rec, '<B', r.choice([0x41, 0x41, 0, r.randrange(256)]))
        w(ops, rec + 2, '<H', r.choice([0, 0x2000, r.randrange(0x10000)]))
        w(ops, rec + 5, '<B', r.choice([0, 1, 2, 4, 0xFF]))
        w(ops, rec + 0x19, '<H', r.choice([0, 1, 5, 0x100]))
        w(ops, rec + 0x1D, '<H', r.choice([0, 1, 7]))
        w(ops, rec + 0x33, '<I', r.choice([0, r.choice(ITEMS), r.choice(ITEMS), r.choice(EVENTS)]))
    for ev in EVENTS:
        w(ops, ev, '<B', r.choice([8, 8, 0x12, 0x2B, 2]))
        w(ops, ev + 0x15, '<H', r.choice([0, 1]))
        w(ops, ev + 0x26, '<B', r.choice(IDS + [0, 9]))
        w(ops, ev + 0x33, '<I', r.choice([0, r.choice(NEAR), r.choice(NEAR)]))
        w(ops, ev + 0x47, '<H', r.choice([0, 1, 5, 0x100]))
        w(ops, ev + 0x49, '<B', r.choice([0, 0x80, 0x81]))
        w(ops, ev + 0x1D, '<H', r.choice([0, 1, 7]))
        w(ops, ev + 0x90, '<B', r.choice([0, 1, 2, 3, 5, 50]))
        if r.random() < 0.5:  # the world's id kind (the map marker path)
            w(ops, ev + 0x21, '<H', e.u16(world + 0x21))
    for o in ITEMS + PLACES + SHADOWS:
        w(ops, o, '<B', r.choice([0x2B, 0x2B, 2, 9]))
        w(ops, o + 0x15, '<H', r.choice([0, 1, 1]))
        w(ops, o + 0x26, '<B', r.choice(IDS + [0, 9]))
    w(ops, 0x195A00, '<I', ROOT)
    w(ops, 0x195AA0, '<I', PLAYER_OBJ)
    w(ops, 0x195AA4, '<I', r.choice(SHADOWS))
    w(ops, 0x195BE0, '<I', PLAYER_OBJ + 0x47)
    w(ops, PLAYER_OBJ + 0x47 + 0x85, '<I', r.choice([0, 1, 50, 100, 1000, r.getrandbits(32)]))
    w(ops, PLAYER_OBJ + 0x47 + 0x16F, '<' + 'I' * 4, *[r.choice([0, r.choice(ITEMS)]) for _ in range(4)])
    w(ops, 0x1952EC, '<' + 'B' * 32, *[r.choice([0, 0, 1]) for _ in range(32)])
    w(ops, 0x1940DA, '<B', r.choice([0, 0x20]))
    w(ops, 0x196A8C, '<I', r.choice([0, 1]))
    w(ops, 0x199764, '<I', r.choice(QUESTS) + 0x47)
    w(ops, 0x195C44, '<I', SCR)
    return ops, kinds


def run(n, ops, op):
    snap.restore()
    for a, s in BUFS:
        e.write(a, bytes(s))
    apply(ops)
    log.clear()
    fatal[0] = 0
    p = op.split(' ')
    try:
        if p[0] == 't':
            res = e.call(0x4BBD8, eax=int(p[1], 16), edx=int(p[2], 16), ebx=int(p[3], 16), budget=5_000_000)
        elif p[0] == 'b':
            res = e.call(0x4BC43, eax=int(p[1], 16), edx=int(p[2], 16), budget=5_000_000)
        elif p[0] == 'd':
            e.w16(0x1997AC, int(p[1], 16))
            e.w32(0x199778, int(p[2], 16))
            e.w32(0x199774, int(p[3], 16))
            res = e.call(0x2B26B, eax=QUESTS[int(p[4])] + 0x47, budget=5_000_000)
        elif p[0] == 'e':
            res = e.call(0x4BCA6, budget=5_000_000)
        elif p[0] == 'n':
            res = e.call(0x4C787, budget=5_000_000)
        elif p[0] == 'p':
            res = e.call(0x4C274, eax=int(p[1], 16), edx=int(p[2], 16), ebx=int(p[3], 16), ecx=int(p[4], 16),
                         stack=[int(p[5], 16)], budget=50_000_000)
        elif p[0] == 'r':
            res = e.call(0x4C759, budget=5_000_000)
        elif p[0] == 's':
            res = e.call(0x2C406, eax=int(p[1], 16), budget=5_000_000)
        elif p[0] == 'f':
            res = e.call(0x31843, eax=int(p[1], 16), edx=int(p[2], 16), ebx=int(p[3], 16), budget=5_000_000)
        elif p[0] == 'o':
            res = e.call(0x4CB5D, eax=int(p[1], 16), budget=50_000_000)
        else:
            res = e.call(0x4C4A0, eax=NAMES, edx=int(p[1], 16), budget=5_000_000)
        res = 'exit' if fatal[0] else 'ok %x' % res
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        # a relink whose twins (310E1) go under objects of the tree being
        # walked grows it without end, in the game too: not replayed
        res = 'hang'
    top = d.arena
    ds = ['%08x' % fnv(e.read(*IMAGE))] + ['%08x' % fnv(e.read(a, s)) for a, s in BUFS]
    ds.append('%08x' % fnv(e.read(0x1000000, top - 0x1000000)))
    print('%d | %s | %s | %s | %s | %s' % (n, ' ; '.join(ops), op, res, ' ; '.join(log) or '-', ' '.join(ds)))


for n in range(count):
    ops, kinds = session(n)
    k = r.random()
    if k < 0.4:
        op = 't %x %x %x' % (r.choice(KINDS), r.choice([0] + EVENTS + EVENTS), r.choice(EVENTS))
    elif k < 0.55:
        op = 'b %x %x' % (r.choice(KINDS), r.choice(EVENTS))
    elif k < 0.8:  # one delivery (of a kind the quest has), for 2B26B's answer
        qi = r.randrange(4)
        ending = [x for x in kinds[qi] if x in (1, 0x1C, 0x47)]
        op = 'd %x %x %x %x' % (r.choice(ending if ending and r.random() < 0.7 else kinds[qi] or [1]), r.choice(EVENTS), r.choice(EVENTS), qi)
    elif k < 0.9:
        op = 'e'
    elif k < 0.92:
        op = 'n'
    elif k < 0.95:
        op = pick_case(ops)
    elif k < 0.98:
        op = relink_case(ops)
    else:
        names = [r.choice(['A', 'b', 'Q0C00Y00', 'q0c00y00', 'K0C', 'xyz']) for _ in range(r.randrange(0, 5))]
        blob = b''.join(s.encode() + b'\0' for s in names)
        w(ops, SCR, '<%ds' % len(blob), blob) if blob else None
        w(ops, NAMES, '<10s', r.choice([b'Q0C00Y00\0', b'A\0', b'xyz\0', b'new\0']).ljust(10, b'\0'))
        op = 'a %x' % len(names)
    run(n, ops, op)

# A second stream, its own seed: a person of a faction talked to (2C406,
# section-8 actions of kind 4Eh) and a faction's person's event (31843:
# a faction tree of three at RES+600h, each quest's section 3 at +A00h of
# 14h-byte resources naming the RECS).
FAC = [RES + 0x600 + 0x80 * i for i in range(3)]
r = random.Random(int(sys.argv[3]) + 1000 if len(sys.argv) > 3 else 1001)
for n in range(count, count + EXTRA):
    ops, kinds = session(n)
    for q in QUESTS:
        b = q + 0x47
        nres = r.randrange(0, 9)
        w(ops, b + 0x16, '<h', nres)
        w(ops, b + 0x2A, '<h', 0xA00)
        for i in range(nres):
            w(ops, b + 0xA00 + 0x14 * i + 0xC, '<I', r.choice(RECS + [0]))
        if r.random() < 0.3:  # one just past the count, that would match
            w(ops, b + 0xA00 + 0x14 * nres + 0xC, '<I', r.choice(RECS))
    for q in QUESTS:
        b = q + 0x47
        if r.random() < 0.4:
            # a kind-4Eh action just past section 8's count, and +1Ch
            # words whose high half is set
            cnt = [int.from_bytes(bytes.fromhex(o.split(' ')[2]), 'little') for o in ops
                   if o.startswith('w %x ' % (b + 0x20))][-1]
            a = b + 0x100 + 0x57 * (cnt & 0x7FFF)
            w(ops, a, '<H', 0x4E)
            w(ops, a + 0x1C, '<I', r.choice([1, 5, 0x100, 0x10005, 0x10001]))
            if cnt and cnt < 0x8000:  # and the last counted one
                a -= 0x57
                w(ops, a, '<H', 0x4E)
                w(ops, a + 0x1C, '<I', r.choice([0x10005, 0x10001, 0x10100, 5]))
    for i, f in enumerate(FAC):
        w(ops, f, '<B', r.choice([4, 4, 4, 2, 0]))
        w(ops, f + 0x21, '<H', r.choice([0, 1, 1, 5, 5, 0x100, 0x100, 0x8000, r.randrange(0x10000)]))
        w(ops, f + 0x50, '<I', FAC[i + 1] if i + 1 < len(FAC) else 0)
        w(ops, f + 0x54, '<I', 0)
    w(ops, 0x19672C, '<I', r.choice([FAC[0], FAC[0], FAC[0], 0]))
    w(ops, 0x1962A9, '<B', r.choice([0] * 9 + [1]))
    if r.random() < 0.5:
        op = 's %x' % r.choice([0, 1, 5, 0x100, 0x10005, r.randrange(0x10000)])
    else:
        a = r.choice(EVENTS + [0])
        b = r.choice(EVENTS + [0])
        for o in (a, b):  # mostly a person of the tree's ids
            if o and r.random() < 0.8:
                w(ops, o, '<B', r.choice([8, 8, 8, 0x12]))
                w(ops, o + 0x47, '<H', r.choice([1, 5, 0x100, 0]))
        for rec in RECS:  # and resources of them
            if r.random() < 0.6:
                w(ops, rec, '<B', 0x41)
                w(ops, rec + 0x19, '<H', r.choice([1, 5, 0x100, 0]))
        op = 'f %x %x %x' % (r.choice(KINDS), a, b)
    run(n, ops, op)

# A third stream, its own seed: a person's own quest offer 4CB5D (the
# faction of its +47h word, of type 4 and not 197h: an 'R' file; else an
# 'A'/'K' one unless [1789FA] is 3) over the real quest-file listing, the
# file rolled into [1961F5] (digested with the image).
r = random.Random(int(sys.argv[3]) + 2000 if len(sys.argv) > 3 else 2001)
for n in range(count + EXTRA, count + EXTRA + OFFERS):
    ops, kinds = session(n)
    pick_case(ops)  # the listing's roots, the player flags, the dice
    ids = [r.choice([0x197, 0x197, 1, 5, 0x100, r.randrange(1, 0x8000)]) for _ in FAC]
    for i, f in enumerate(FAC):
        w(ops, f, '<B', r.choice([4, 4, 4, 2, 0]))
        w(ops, f + 0x21, '<H', ids[i])
        w(ops, f + 0x50, '<I', FAC[i + 1] if i + 1 < len(FAC) else 0)
        w(ops, f + 0x54, '<I', 0)
    w(ops, 0x19672C, '<I', r.choice([FAC[0], FAC[0], FAC[0], 0]))
    w(ops, 0x1789FA, '<B', r.choice([0, 0, 3, 1, 2]))
    w(ops, PLAYER_OBJ + 0x47 + 0x81, '<B', r.choice([0, 1, 2, 3, 5, 9, 0xFF, r.randrange(256)]))
    npc = r.choice(EVENTS)
    w(ops, npc + 0x47, '<H', r.choice(ids + ids + [0, 0xFFFF, r.randrange(0x10000)]))
    run(n, ops, 'o %x' % r.choice([npc, npc, npc, 0]))
