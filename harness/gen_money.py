"""support.c's money on booted object sessions (tests/money.rs): wealth
7F349/7F558, can afford 7F2A8, take gold 7F1E3 (letters of credit spent
and deleted through 7F4DB/7F394/7F41F/7D6EA/7D723), lose all 7F638,
carried weight 4A3EC/4A282, carry limit 801A4, can carry 7F57B.

Each case boots, starts the object system (8D8CC), builds a player object
and an inventory tree with the original's own 8DCE3, sets fields, then
runs one operation.

Line: case | globals | nodes (parent size kind group sub value weight count
ench... monster sex) ; ... | op args | result, digests of the player block, the money
globals and the heap arena"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

PLAYER_SIZE = 0x200
GLOBALS = [(0x195b84, 4), (0x195af4, 4), (0x195d68, 4), (0x1a51e8, 0x40), (0x195b54, 4)]
OPS = {'wealth': 0x7f349, 'wealth2': 0x7f558, 'afford': 0x7f2a8, 'take': 0x7f1e3, 'lose': 0x7f638,
       'weight': 0x4a3ec, 'limit': 0x801a4, 'carry': 0x7f57b}

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000


def amount():
    return r.choice([0, 1, 50, 99, 100, 101, 250, 1000, 5000, r.randrange(0, 20000),
                     r.getrandbits(32), 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF])


# one boot and object start-up; each case starts from a copy of what
# they leave (DGROUP and the heap arena), which is all the cases touch
e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
SNAP_TOP = d.arena
SNAP = [(0x170000, e.read(0x170000, 0x46000)), (0x1000000, e.read(0x1000000, SNAP_TOP - 0x1000000))]

for n in range(count):
    leakcheck.case(e)
    for a, b in SNAP:
        e.write(a, b)
    if d.arena > SNAP_TOP:  # a case that grew the heap leaves nothing behind
        e.write(SNAP_TOP, bytes(d.arena - SNAP_TOP))
    d.arena = SNAP_TOP
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=PLAYER_SIZE)
    objs = [player]
    nodes = []
    for _ in range(r.randrange(0, 14)):
        parent = r.choice(objs if r.random() < 0.4 else [player])
        size = 0x70
        kind = r.choice([2, 2, 2, 2, 0x12, 9])
        group, sub = r.choice([(0x1B, 2), (0x1B, 2), (0x1C, 0), (3, 0x12), (0x17, 0), (0x1B, 1),
                               (r.randrange(0x20), r.randrange(0x20))])
        value = r.choice([0, 1, 99, 100, 150, 500, 1000, 5000, r.randrange(30000), r.getrandbits(32)])
        weight = r.choice([0, 1, 4, 5, 10, 50, r.randrange(400), r.getrandbits(32)])
        cnt = r.randrange(256)
        ench = []
        if r.random() < 0.3:
            ench = [(r.choice([0xFFFF, 0xA, 0xB, 0xC, 0x17, 7, 3]), r.choice([0, 0, 1, 5]))
                    for _ in range(r.randrange(1, 11))]
        mon, sex = r.choice([0, 5, 0x2B, 0x2C, 0x80]), r.choice([0, 1])
        nodes.append((objs.index(parent), size, kind, group, sub, value, weight, cnt, ench, mon, sex))
        o = e.call(0x8dce3, eax=parent, edx=0, ebx=size)
        objs.append(o)
    for (pi, size, kind, group, sub, value, weight, cnt, ench, mon, sex), o in zip(nodes, objs[1:]):
        b = o + 0x47
        e.w8(o, kind)
        e.w16(b + 0x20, group)
        e.w16(b + 0x22, sub)
        e.w32(b + 0x24, value)
        e.w32(b + 0x39, weight)
        e.w8(b + 0x31, cnt)
        for i in range(10):
            t, p = ench[i] if i < len(ench) else (0xFFFF, 0)
            e.w16(b + 0x43 + 4 * i, t)
            e.w16(b + 0x45 + 4 * i, p)
        if kind == 0x12:  # a creature: monster number and sex
            e.w8(b + 0x43, mon)
            e.w16(b + 0x40, sex)
    pb = player + 0x47
    gold = amount() if r.random() < 0.5 else r.randrange(0, 5000)
    strength = r.choice([0, 1, 40, 50, 100, 0xFFF6, r.randrange(0x10000)])
    e.w32(pb + 0x85, gold)
    e.w16(pb + 0x20, strength)
    slots = []
    for s in range(0x1B):
        it = r.choice(objs[1:]) if len(objs) > 1 and r.random() < 0.15 else 0
        slots.append(objs.index(it) if it else 0)
        e.w32(pb + 0x16F + 4 * s, it)
    e.w32(0x195aa0, player)
    e.w32(0x195be0, pb)
    # containers are inventory objects (index 0 in the line means none)
    light = [r.choice(objs[1:]) if len(objs) > 1 and r.random() < 0.3 else 0 for _ in range(4)]
    wagon = r.choice(objs[1:]) if len(objs) > 1 and r.random() < 0.3 else 0
    wagon_counts = r.choice([0, 1])
    for i, x in enumerate(light):
        e.w32(0x1959ec + 4 * i, x)
    e.w32(0x1959e8, wagon)
    e.w8(0x1962ae, wagon_counts)
    glob = '%x %x %s %s %x %x' % (gold, strength, ','.join('%x' % slots[s] for s in range(0x1B)),
                                 ','.join('%x' % (objs.index(x) if x else 0) for x in light),
                                 objs.index(wagon) if wagon else 0, wagon_counts)
    op = r.choice(list(OPS))
    arg = 0
    if op in ('afford', 'take', 'carry'):
        arg = amount()
    letters = [nodes[i][5] for i in range(len(nodes)) if nodes[i][2:5] == (2, 0x1B, 2)]
    if op == 'take' and letters and r.random() < 0.4:
        # exactly the letters' sum, nothing carried: the last letter spent
        # matches what is still owed
        gold = 0
        e.w32(pb + 0x85, 0)
        arg = sum(letters) & 0xFFFFFFFF
        glob = glob.split(' ', 1)
        glob = '0 ' + glob[1]
    if op == 'carry' and r.random() < 0.5:
        # land on the limit: weight + gold/100 == 4 x limit (asked of the
        # original; a fresh call restores nothing it changes but globals)
        w = e.call(0x4a3ec, eax=player)
        lim = e.call(0x801a4)
        room = ((lim << 2) - w) & 0xFFFFFFFF
        if room < 0x1000000:
            arg = room * 100 + r.choice([0, 99, 100])
    elif op == 'weight':
        arg = r.randrange(len(objs))
    try:
        if op == 'weight':
            res = e.call(OPS[op], eax=objs[arg])
        else:
            res = e.call(OPS[op], eax=arg)
        out = '%x' % res
    except dos.emu_mod.Hang:
        out = 'hang'  # out of budget anywhere: result only
    except dos.emu_mod.Fault:
        out = 'fault'  # digests kept: compared up to the faulting access
    top = d.arena
    digs = '%08x %08x %08x' % (fnv(e.read(pb, PLAYER_SIZE)), fnv(b''.join(e.read(a, k) for a, k in GLOBALS)),
                               fnv(e.read(0x1000000, top - 0x1000000)))
    print(n, '|', glob, '|', ' ; '.join('%x %x %x %x %x %x %x %x %s %x %x' % (
        pi, size, kind, group, sub, value, weight, cnt, ','.join('%x.%x' % tp for tp in ench) or '-', mon, sex)
        for (pi, size, kind, group, sub, value, weight, cnt, ench, mon, sex) in nodes) or '-',
        '| %s %x | %s %s' % (op, arg, out, digs))
