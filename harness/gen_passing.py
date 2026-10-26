"""Time passing's smaller callees on a booted object session
(tests/passing.rs, src/passing.rs): the record walk 8A9A3 (with the
poison's day 8AA11 or a drain's drift 8AC9B as its callback), the
poison's day 8AA11 alone, old letters 278E4, the famous player's guards
4B9A1, the rulers' due events 4BA0F, expired timed items 8B3EA, the
checker's mark 6A654 and the hands with a poll 72AA0.

Each case starts from the session as booted (8D8CC run), makes the player
object and its children with the original's own 8DCE3 (the test makes
the same), writes their fields and runs one routine. The death 2ECBE,
fatigue 7242F, the message line 7CBA1, the guards 40C87, the hands
728D2, the checker 6A319 and the poll 6A54B are stubbed and logged.

Line: case | seed clock outdoors level | nodes (parent size kind flags
fields...) ; ... | op arg | calls | result, digests of DGROUP (below the
stack), the heap arena (the pool) and its top, and the seed after"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

PLAYER_SIZE = 0x200
OPS = {'walk': 0x8a9a3, 'poison': 0x8aa11, 'letters': 0x278e4, 'famous': 0x4b9a1,
       'rulers': 0x4ba0f, 'expire': 0x8b3ea, 'checked': 0x6a654, 'hands': 0x72aa0}
LOCREC = 0x320000  # the current location's map record (86560 reads +4, +7, +8)
DGROUP = (0x170000, 0x1B4000 - 0x170000)

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
SNAP_TOP = d.arena
SNAP = [(0x170000, e.read(0x170000, 0x46000)), (0x1000000, e.read(0x1000000, SNAP_TOP - 0x1000000))]

calls = []
e.record(0x2ecbe, 'D', calls, regs=('eax',))
e.record(0x7242f, 'F', calls, regs=('eax',))
e.record(0x7cba1, 'M', calls, regs=('eax',))
e.record(0x40c87, 'G', calls, regs=('eax',))
e.record(0x728d2, 'H', calls, regs=())
e.record(0x6a319, 'C', calls, regs=('eax',))
e.record(0x6a54b, 'P', calls, regs=('eax',))


def word(rr):
    return rr.choice([0, 0, 1, 2, 5, 0x63, 0x64, 0xfe, 0xff, 0x7fff, 0x8000, 0xffff, rr.randrange(0x10000)])


def clock(rr):
    return rr.choice([0, 1, 0x1e, 0x3c, 0xa8c0, 0xa8c1, 0x12345, rr.randrange(1 << 20),
                      rr.getrandbits(32), 0xffffffff])


for n in range(count):
    leakcheck.case(e)
    for a, b in SNAP:
        e.write(a, b)
    if d.arena > SNAP_TOP:
        e.write(SNAP_TOP, bytes(d.arena - SNAP_TOP))
    d.arena = SNAP_TOP
    op = r.choice(list(OPS))
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=PLAYER_SIZE)
    # the player entity [195AA4] (+7 x, +0Fh z; 8B3EA walks its children)
    ent = e.call(0x8dce3, eax=world, edx=0, ebx=0x70)
    objs = [player, ent]
    nodes = []
    for _ in range(r.randrange(0, 10)):
        parent = r.choice(objs if r.random() < 0.3 else [player, ent] if op == 'expire' else [player])
        size = 0x70
        kind = r.choice({'walk': [0xb, 0xb, 0xb, 2, 0x33], 'poison': [0xb],
                         'letters': [0x33, 0x33, 2, 0xb], 'expire': [2, 2, 2, 0x33, 0xb]}.get(op, [2, 0xb, 0x33]))
        flags = r.choice([0x8000, 0x8000, 0x1000, 0x9000, 0, r.randrange(0x10000)])
        made = clock(r)
        # the record: +0 number, +1..+15h marks, +17h/+19h strength, +1Bh
        # days, +1Dh state, +1Fh.. drained
        rec = [r.choice([0, 1, 5, 0x63, 0x64, 0x80, r.randrange(256)])]
        rec += [r.choice([0, 0, 1, 0xffff, word(r)]) for _ in range(11)]
        lo = r.choice([0, 1, 2, 5, r.randrange(-5, 20) & 0xffff])
        hi = r.choice([lo, lo + 1, lo + 4, r.randrange(-5, 30) & 0xffff]) & 0xffff
        days = r.choice([0, 1, 2, 3, 0xfe, 0xff, 0xff, word(r)])
        rec += [lo, hi, days, word(r)] + [word(r) for _ in range(11)]
        nodes.append((objs.index(parent), size, kind, flags, made, rec))
        objs.append(e.call(0x8dce3, eax=parent, edx=0, ebx=size))
    for (pi, size, kind, flags, made, rec), o in zip(nodes, objs[2:]):
        e.w8(o, kind)
        e.w16(o + 0x15, flags)
        e.w32(o + 0x2b, made)
        b = o + 0x47
        e.w8(b, rec[0])
        for i, v in enumerate(rec[1:]):
            e.w16(b + 1 + 2 * i, v)
    pb = player + 0x47
    seed = r.getrandbits(32)
    now = clock(r)
    outdoors = r.choice([0, 1, 1, 3])
    level = r.choice([1, 8, 9, 20, r.randrange(256)])
    attrs = [r.choice([1, 2, 5, 50, 100, word(r)]) for _ in range(8)]
    maxes = [r.choice([1, 5, 50, 100, word(r)]) for _ in range(8)]
    health, sp = r.choice([1, 2, 10, 100, word(r)]), r.choice([0, 1, 10, word(r)])
    slots = [r.randrange(len(objs)) if len(objs) > 1 and r.random() < 0.2 else 0 for _ in range(0x1b)]
    e.w32(0x195aa0, player)
    e.w32(0x195be0, pb)
    e.w32(0x195aa4, ent)
    e.w32(emu.RAND_SEED, seed)
    e.w32(0x195bf4, now)
    e.w8(0x1789fa, outdoors)
    e.w8(pb + 0x43, level)
    for i in range(8):
        e.w16(pb + 0x20 + 2 * i, attrs[i])
        e.w16(pb + 0x30 + 2 * i, maxes[i])
    e.w16(pb + 0x7c, health)
    e.w16(pb + 0x8d, sp)
    for s in range(0x1b):
        e.w32(pb + 0x16f + 4 * s, objs[slots[s]] if slots[s] else 0)
    # the location's rectangle and the player's place (86560)
    x0, z0 = r.choice([0, 0x1000, r.randrange(1 << 24)]), r.choice([0, 0x2000, r.randrange(1 << 24)])
    w, h = r.randrange(16), r.randrange(16)
    hidden = r.choice([0, 0, 0x80])
    e.w32(0x196a80, LOCREC)
    e.w32(LOCREC + 4, x0 | (hidden << 24))
    e.w32(LOCREC + 8, z0 | (w << 24) | (h << 28))
    px = r.choice([x0, x0 + 1, x0 + (w << 12) - 1, x0 + (w << 12), r.randrange(1 << 25)]) & 0xffffffff
    pz = r.choice([z0, z0 + (h << 12) - 1, z0 + (h << 12), r.randrange(1 << 25)]) & 0xffffffff
    if op == 'famous' and r.random() < 0.6:
        # aimed: a town, above level 8, inside, on a 30th minute (each
        # condition still left to chance now and then)
        outdoors = 1 if r.random() < 0.9 else outdoors
        level = r.choice([9, 10, 50]) if r.random() < 0.9 else level
        now = (now - now % 0x1e + r.choice([0, 0, 0, 1])) & 0xffffffff
        if w and h and r.random() < 0.8:
            px, pz = x0 + r.randrange(w << 12), z0 + r.randrange(h << 12)
        e.w32(0x195bf4, now)
        e.w8(0x1789fa, outdoors)
        e.w8(pb + 0x43, level)
    e.w32(ent + 7, px)
    e.w32(ent + 0xf, pz)
    # the ruler: one of the objects (or the player); its block's +8 the
    # minute of its event
    ruler = r.randrange(len(objs))
    due = r.choice([0, now, now, now + 1, clock(r)]) & 0xffffffff
    e.w32(0x195a04, objs[ruler])
    e.w32(objs[ruler] + 0x47 + 8, due)
    e.w8(0x196290, r.choice([0, 1, 0x80]))
    e.w32(0x187cad, r.choice([0, 0, 1, 0xffffffff]))
    # the walks' tally and the deletion queue as left (8B3EA resets both;
    # the queue's entries are carried objects, whose deletion would show)
    tally = r.choice([0, 1, 5, r.getrandbits(32)])
    queue = [r.randrange(2, len(objs)) for _ in range(r.choice([0, 1, 2]))] if len(objs) > 2 else []
    e.w32(0x195b84, tally)
    e.w32(0x195d68, len(queue))
    for i, q in enumerate(queue):
        e.w32(0x1a51e8 + 4 * i, objs[q])
    arg = 0
    regs = {}
    if op == 'walk':
        cb = r.choice([0x8aa11, 0x8aa11, 0x8ac9b])
        first = objs[r.randrange(len(objs))] if r.random() < 0.3 else e.u32(player + 0x3f)
        arg = cb
        regs = {'eax': first, 'edx': cb}
        argtxt = '%x %x' % (objs.index(first) if first in objs else 0xff, cb)
    elif op == 'poison':
        o = objs[r.randrange(1, len(objs))]
        k = objs.index(o)
        if k >= 2 and r.random() < 0.5:
            # aimed at the edges: one mark, the strength s exactly, the
            # attribute or spell points landing on 0, 1 or 2
            rec = nodes[k - 2][5]
            sv = r.randrange(1, 6)
            mark = r.choice([0, 3, 7, 10, 10])
            for i in range(11):
                rec[1 + i] = 1 if i == mark else 0
            rec[0] = r.choice([0, 1, 0x63])
            rec[12] = rec[13] = sv
            rec[14] = r.choice([0xff, 2])
            b = o + 0x47
            e.w8(b, rec[0])
            for i, v in enumerate(rec[1:]):
                e.w16(b + 1 + 2 * i, v)
            if ruler == k:  # the ruler's due minute is written over the record (as the test does)
                e.w32(b + 8, due)
            land = sv + r.choice([-1, 0, 1, 2])
            if mark == 10:
                sp = land & 0xffff
                e.w16(pb + 0x8d, sp)
            else:
                attrs[mark] = land & 0xffff
                e.w16(pb + 0x20 + 2 * mark, attrs[mark])
        regs = {'eax': o + 0x47}
        argtxt = '%x' % k
    elif op == 'checked':
        arg = r.getrandbits(32)
        regs = {'eax': arg}
        argtxt = '%x' % arg
    else:
        argtxt = '-'
    glob = '%x %x %x %x %x %x %x %s %s %x %x %s %x %x %x %x %x %x %s' % (
        seed, now, outdoors, level, health, sp, e.u8(0x196290), ','.join('%x' % a for a in attrs),
        ','.join('%x' % a for a in maxes), ruler, due, ','.join('%x' % s for s in slots), x0 | (hidden << 24),
        z0 | (w << 24) | (h << 28), px, pz, e.u32(0x187cad), tally, ','.join('%x' % q for q in queue) or '-')
    calls.clear()
    try:
        res = e.call(OPS[op], **regs)
        out = '%x' % (res if op == 'poison' else 0)
    except dos.emu_mod.Hang:
        out = 'hang'
    except dos.emu_mod.Fault:
        out = 'fault'
    dg = fnv(e.read(*DGROUP))
    print(n, '|', glob, '|', ' ; '.join('%x %x %x %x %x %s' % (pi, size, kind, flags, made, ','.join('%x' % v for v in rec))
                                        for (pi, size, kind, flags, made, rec) in nodes) or '-',
          '| %s %s | %s | %s %08x %08x %x %x' % (op, argtxt, ' ; '.join(calls) or '-', out, dg,
                                                fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena,
                                                e.u32(emu.RAND_SEED)))
