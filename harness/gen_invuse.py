"""The inventory actions (tests/invuse.rs): using an item 94FA8, taking
it 949AA, asking what it is 954DD, and directly the gold taken 7F185 and
making a carried item 45A1D.

A pool-backed world (harness/poolworld.py): the player and its four
containers, then the wagon, a pile on the floor and a bag the player
carries (world, world and player children), then the case's items, made
by 8DCE3 + 5E540 under one of those (or inside an earlier item) and
then given their group/kind and fields by plain writes. The object
library, weights, 97101, 972C7, 96B77, 95F82, 5E540, 65A8C, 4BBD8 and
sprintf run for real.

Stubbed and recorded (tag = the address): the message boxes 3EC2A and
3F09F, the message line 7CBA1, casting 5A91A, spawning 63495 (returns
the case's creature or 0), rest 3B1F3, damage 2E914, the quest and book
texts 3EDF4/3EEE0, closing the window 92BF7's pictures 92476 and
30F39 (92BF7 itself runs, src/invwin.rs), 417C8, reading a book 59B7B,
readying a potion's spell 5AE5F's callees (the change of shape
67027, the quests' event 4BC43, casting 5ABE6), the input 12B136 (takes the event:
clears [12AC00]), the map 880F8 (puts the location record at the
frame's +0Ch; the frame logs as F)/88213/86397, the painting 5F5E7, a
book's title 75172, sounds 69938, and 95F82's callees as gen_equip:
96F95, 3EDF4/7DE23, 8A4E4, 5AFD5; the item maker's 60430/6077F/5F75B.
Low memory is put back as booted every case. [190EAC], which keeps the map frame's address, reads 0 in the digest
when it holds it (the port's frame is elsewhere).

Line: OP n seed args | set-up | result calls | digests, the set-up in
order: "+parent/group/kind" an item (parent p pile, w wagon, b bag,
c0..c3 a container, i<k> inside item k), "addr=size:value" a write,
"s=value" what 63495 returns."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000

SCRATCH, SLOTBUF, CAMERA, CREATURE, MAPREC = 0x600000, 0x620000, 0x621000, 0x622000, 0x623000
# [195C44]'s two buffers (the recipe text, a book's title), the sound
# slot record, the camera, the creature spawned, the map's location
BUFS = [(SCRATCH + 0xd6d8, 0x200), (SCRATCH + 0xf618, 0x100), (SLOTBUF, 0x80), (CAMERA, 0x20),
        (CREATURE, 0x100), (MAPREC, 0x40)]
SELECTED, OTHER, WAGON = 0x1aa55c, 0x1aa57c, 0x1959e8
# low memory as booted, put back every case: quest events with no quest
# root walk from [3Fh], and stray writes through null pointers land there
LOW = e.read(0, 0x10000)

calls = []
frame = [None]
for addr, regs in [(0x3ec2a, ('eax', 'edx')), (0x3f09f, ('eax', 'edx')), (0x7cba1, ('eax',)),
                   (0x5a91a, ('eax',)), (0x3b1f3, ('eax',)), (0x2e914, ('eax', 'edx', 'ebx')),
                   (0x3edf4, ('eax', 'edx', 'ebx')), (0x3eee0, ('eax', 'edx', 'ebx')), (0x92476, ()),
                   (0x30f39, ()),
                   (0x417c8, ('eax',)), (0x59b7b, ('eax',)), (0x58e15, ('eax', 'edx')), (0x728d2, ()), (0x4bc43, ('eax', 'edx')),
                   (0x5abe6, ('eax', 'edx', 'ebx')), (0x88213, ('eax', 'edx')),
                   (0x5f5e7, ('eax',)), (0x75172, ('eax', 'edx')), (0x69938, ('eax', 'edx', 'ebx')),
                   (0x96f95, ('eax',)), (0x7de23, ('eax',)), (0x8a4e4, ('eax',)), (0x5afd5, ('eax',)),
                   (0x60430, ('eax', 'edx')), (0x6077f, ('eax', 'edx')), (0x5f75b, ('eax', 'edx'))]:
    e.record(addr, '%x' % addr, calls, regs=regs)
spawned = [0]
e.record(0x63495, '63495', calls, regs=('eax',), ret=lambda: spawned[0])


def input_event(m):
    m.w8(0x12ac00, 0)
    calls.append('12b136')


def map_frame(m):
    f = m.reg('eax')
    frame[0] = f
    m.w32(f + 0xc, MAPREC)
    calls.append('880f8 F')


def map_go(m):
    calls.append('86397 %s' % ('F' if m.reg('eax') == frame[0] else '%x' % m.reg('eax')))


e.stub(0x12b136, input_event)
e.stub(0x880f8, map_frame)
e.stub(0x86397, map_go)

# kinds each group's template list holds (5E540 reads past the end)
LISTS = 0x185f88
counts = {}
for g in range(0x1d):
    if g in (4, 5, 0xb):
        continue
    lst = e.u32(LISTS + 4 * g)
    n = 0
    while n < 64 and e.u16(lst + 2 * n) != 0xffff:
        n += 1
    if n:
        counts[g] = n
GROUPS = sorted(counts)
# the light tables' run ends (both tables have the same shape)
LIGHT = e.read(0x185ffc, 0x80)
RUN_ENDS = [i for i in range(0x7f) if LIGHT[i] and LIGHT[i + 1] != LIGHT[i]]


def make(items, writes, objs, where, g, k):
    """An item under `where` made as a valid group/kind, then (g, k)
    written over it where it differs (5E540's light kinds of group 0Ch
    come out as group 6)."""
    vg = g if g in counts and k < counts[g] else r.choice(GROUPS)
    vk = k if vg == g else r.randrange(counts[vg])
    items.append('+%s/%x/%x' % (where, vg, vk))
    o = build(where, vg, vk, objs)
    objs.append(o)
    if (e.u16(o + 0x47 + 0x20), e.u16(o + 0x47 + 0x22)) != (g, k):
        w(writes, o + 0x47 + 0x20, 2, g)
        w(writes, o + 0x47 + 0x22, 2, k)
    return o


PARENTS = {}


def build(where, g, k, objs):
    parent = objs[int(where[1:])] if where[0] == 'i' else PARENTS[where]
    return pw.item(parent, g, k)


def w(writes, a, size, v):
    v &= (1 << 8 * size) - 1
    e.write(a, v.to_bytes(size, 'little'))
    writes.append('%x=%d:%x' % (a, size, v))


def world():
    player = pw.player()
    PARENTS.clear()
    for k in range(4):
        PARENTS['c%d' % k] = e.u32(0x1959d8 + 4 * k)
    PARENTS['w'] = pw.child(pw.world(), 0x10)
    PARENTS['p'] = pw.child(pw.world(), 0x10)
    PARENTS['b'] = pw.child(player, 0x10)
    e.w32(WAGON, PARENTS['w'])
    return player


USE = [(0x1a, None), (0x1a, None), (0x1a, None), (0xc, None), (0xc, None), (6, None), (1, 1), (1, 1), (1, 1), (1, 1), (1, 1), (9, 5), (0, None), (0x1b, 0), (7, None), (6, None), (0xc, None), (1, 1), (2, None),
       (3, None), (0x1c, 0), (0x17, 0), (0x1b, 8), (3, 0x12), (0x1b, 4), (0xd, None), (0x1b, 1), (0x1b, 2),
       (0x1b, 6), (1, None), (None, None)]


def pick_kind():
    g, k = r.choice(USE)
    if g is None:
        g = r.choice(GROUPS)
    if k is None:
        k = r.randrange(counts[g]) if g in counts else r.randrange(16)
    return g, k


def enchant(writes, o, first):
    b = o + 0x47
    n = r.choice([0, 0, 1, 2, 3, 10])
    pairs = []
    if first is not None:
        pairs.append(first)
    while len(pairs) < n:
        t = r.choice([0, 0, 0x15, 0x15, 1, 5, 0x1a, r.randrange(0x30)])
        p = 0 if t == 0x15 and r.random() < 0.7 else r.choice([3, 0x11, r.randrange(0x40), 0xffff])
        pairs.append((t, p))
    for i, (t, p) in enumerate(pairs[:10]):
        w(writes, b + 0x43 + 4 * i, 2, t)
        w(writes, b + 0x45 + 4 * i, 2, p)
    if len(pairs) < 10:
        w(writes, b + 0x43 + 4 * len(pairs), 2, 0xffff)


def case(n):
    pw.restore()
    e.write(0, LOW)
    calls.clear()
    frame[0] = None
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    player = world()
    writes, objs = [], []
    items = writes
    op = r.choice(['use'] * 5 + ['take'] * 5 + ['info'] * 3 + ['gold'] * 2 + ['make'])
    pb = player + 0x47
    # the player: strength, level, gold, an equipped item or two
    w(writes, pb + 0x20, 2, r.choice([10, 40, 70, 100, r.randrange(101), r.randrange(0x10000)]))
    w(writes, pb + 0x81, 1, r.randrange(256))
    w(writes, pb + 0x85, 4, r.choice([0, 100, 50000, r.getrandbits(32)]))
    for k, (buf, size) in enumerate(BUFS):
        e.write(buf, bytes(fill(n * 8 + k, size)))
    w(writes, 0x195c44, 4, SCRATCH)
    w(writes, 0x195af4, 4, SLOTBUF)
    w(writes, 0x195aa4, 4, CAMERA)
    for off in (7, 0xb, 0xf):
        w(writes, CAMERA + off, 4, r.getrandbits(32))
    w(writes, MAPREC + 0x1b, 2, r.getrandbits(16))
    w(writes, 0x195b14, 4, r.choice([0, 1, 1, r.getrandbits(32)]))
    w(writes, 0x12ac00, 1, r.choice([0, 0, 1]))
    w(writes, 0x1940d8, 1, r.randrange(256))
    w(writes, 0x185c14, 2, r.getrandbits(16))
    w(writes, 0x19629a, 1, r.choice([0, 1, 5]))
    w(writes, 0x195b20, 4, 0)
    w(writes, 0x196274, 1, r.choice([4, 4, 0, r.randrange(256)]))
    spawned[0] = r.choice([0, CREATURE, CREATURE])
    writes.append('s=%x' % spawned[0])
    # a few other items about
    for _ in range(r.randrange(4)):
        g, k = pick_kind()
        o = make(items, writes, objs, r.choice(['p', 'w', 'b', 'c0', 'c1', 'c2', 'c3']), g, k)
        w(writes, o + 0x47 + 0x39, 4, r.choice([1, 10, 100, 1000, r.getrandbits(16)]))
    args = []
    if op in ('use', 'take', 'info'):
        g, k = pick_kind()
        where = r.choice(['p', 'p', 'w', 'b', 'c0', 'c2'] + (['i%d' % (len(objs) - 1)] if objs else []))
        o = make(items, writes, objs, where, g, k)
        b = o + 0x47
        first = None
        if g == 0x1a:
            first = (0x1a, r.choice([3, 4, 4, 5, 8, 8, 9, 9, r.randrange(12)]))
            w(writes, b + 0x20, 2, r.choice(GROUPS))
        if r.random() < 0.7 or first:
            enchant(writes, o, first)
        else:
            w(writes, b + 0x43, 2, 0xffff)
        w(writes, o + 0x15, 2, r.choice([0, 0, 0, 0x20, r.getrandbits(16)]))
        w(writes, o + 0x26, 1, r.choice([0, 0, 0, 1, r.randrange(256)]))
        w(writes, b + 0x3f, 2, r.choice([0, 1, 0x30, r.getrandbits(16)]))
        w(writes, b + 0x31, 1, r.choice([0, 1, 3, 10, 20, r.randrange(256)]))
        w(writes, b + 0x24, 4, r.choice([0, 0, 50, 1000, 123456, r.getrandbits(32)]))
        w(writes, b + 0x39, 4, r.choice([0, 1, 10, 100, 1000, 3000, r.getrandbits(16)]))
        w(writes, b + 0x2a, 2, r.choice([0, 0x800, 8, r.getrandbits(16)]))
        w(writes, b + 0x32, 2, r.choice([0, 1, 2, 5, r.randrange(0x80), r.randrange(0x80), r.getrandbits(16)]))
        mx = r.choice([0, 100, 1000, 0xffff, r.randrange(0x10000)])
        w(writes, b + 0x2e, 2, mx)
        w(writes, b + 0x2c, 2, r.choice([0, 1, 50, 100, 101, 102, mx, r.randrange(0x10000)]))
        if g in (6, 0xc):
            w(writes, b + 0x22, 2, r.choice([8, 9, 10, 0xb, 0xc, 0xd, 0xe, 0xf, r.randrange(16)]))
            if r.random() < 0.5:
                # a step at the end of a run, where 5E722 goes back
                w(writes, b + 0x32, 2, r.choice(RUN_ENDS) | r.choice([0, 0x80]))
        if r.random() < 0.3:
            w(writes, o, 1, 0x36)
        # contents: a potion, a note, a letter's sheet
        if r.random() < 0.5 or (g, k) == (1, 1):
            c = make(items, writes, objs, 'i%d' % objs.index(o), *pick_kind())
            w(writes, c, 1, r.choice([0x1f, 0x1f, 0x1f, 0xb, 2]))
            for i in range(0, 0x59, 4):
                w(writes, c + 0x5b + i, 4, r.getrandbits(32))
            # the recipe's target kind (+4Eh of the spell) and spell id (+90h)
            w(writes, c + 0x5b + 7, 1, r.choice([0, 0, 1, 2, 3, 4, 5, r.randrange(256)]))
            w(writes, c + 0x5b + 0x49, 1, r.choice([0x5c, 3, r.randrange(256)]))
        if r.random() < 0.2 and len(objs) > 1:
            other = objs[0]
            w(writes, o + 0x33, 4, other)
            w(writes, other + 0x33, 4, o)
        sel = o
        if op == 'take' and r.random() < 0.3 and len(objs) > 1:
            sel = r.choice(objs)
        w(writes, SELECTED, 4, sel)
        w(writes, OTHER, 4, r.choice([PARENTS['w'], PARENTS['p'], PARENTS['p']]))
        if r.random() < 0.3:
            slot = r.randrange(27)
            w(writes, pb + 0x16f + 4 * slot, 4, sel)
            if r.random() < 0.6:
                # a held spell of the item's in that slot: an effect under
                # the player (kind 9, +8Fh 0C8h + slot, +90h the spell id)
                sid = r.choice([3, 0x11, 0x2a])
                w(writes, sel + 0x47 + 0x43, 2, 1)
                w(writes, sel + 0x47 + 0x45, 2, sid)
                w(writes, sel + 0x47 + 0x47, 2, 0xffff)
                eff = pw.child(player, 0x59)
                writes.append('+e')
                w(writes, eff, 1, 9)
                w(writes, eff + 0x8f, 1, 0xc8 + r.choice([slot, slot, r.randrange(27)]))
                w(writes, eff + 0x90, 1, sid)
        if r.random() < 0.2:
            w(writes, 0x195b20, 4, o)
        args = [o] if op != 'info' else [o, b]
    elif op == 'gold':
        args = [r.choice([0, 1, 99, 100, 5000, 10 ** 6, r.getrandbits(32)] + [r.randrange(300000)] * 6)]
        if r.random() < 0.5:
            # just under or at the limit: no coins carried, strength s
            # (limit s + s/2, nothing equipped), gold/100 near four times it
            st = r.randrange(1, 100)
            lim = 4 * (st + (st >> 1))
            w(writes, pb + 0x20, 2, st)
            w(writes, pb + 0x85, 4, 0)
            args = [lim * 100 - r.randrange(lim + 2) + r.randrange(2) * 99]
    else:
        g = r.choice(GROUPS + [4, 5, 7, 1, 1])
        k = r.randrange(counts[g]) if g in counts else r.randrange(8)
        args = [PARENTS[r.choice(['p', 'b', 'c0'])], g | (r.choice([0, 0, 0x10000]) if g != 4 else 0), k,
                r.choice([0, 0, 1])]
    calls.clear()
    addr = {'use': 0x94fa8, 'take': 0x949aa, 'info': 0x954dd, 'gold': 0x7f185, 'make': 0x45a1d}[op]
    regs = args + [0] * (4 - len(args))
    try:
        out = '%x' % e.call(addr, eax=regs[0], edx=regs[1], ebx=regs[2], ecx=regs[3], budget=3_000_000)
    except emu.Hang:
        out = 'hang'  # out of budget anywhere: result only
    except emu.Fault:
        out = 'fault'  # calls and digests kept: compared up to the faulting access
    if out == 'hang':
        res = 'hang'
    else:
        if frame[0] is not None and e.u32(0x190eac) == frame[0]:
            e.w32(0x190eac, 0)
        ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in BUFS)
        ds += ' %x %s' % (e.u32(emu.RAND_SEED), pw.digests())
        res = '%s %s | %s' % (out, ' ; '.join(calls) or '-', ds)
    return '%s %d %x %s | %s | %s' % (op, n, seed, ' '.join('%x' % a for a in args) or '-',
                                      ' '.join(writes), res)


for n in range(count):
    print(case(n))
