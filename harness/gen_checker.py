"""The debug checker 6A319 (src/checker.rs, tests/checker.rs): the
switch [187CAD] on or off, XnGine's check flag [18DC24], the world tree
[1959A8] and the partners' tree [195AC4] of objects with ids (+1Fh),
some repeated, some with partners (+33h); the quest maps' tree
([195A00]+3Fh) of kind-0Eh objects with records (309E8's section 4)
pointing at objects on this map or another (+26h); and the memory
blocks' list [195E1C] (signature, links, sizes, bounds [1A9B34]), each
sometimes broken.

Stubbed, logged: A29BA (the heap check: its pointer; answers 0 or 1),
CE8D5 (XnGine's check: the mark), A148C (printf: format, tag), 50069
(the fatal box: its text; returns, so the checks go on, or ends the
game).

Usage: gen_checker.py FALL.EXE [seed] [n]

Lines:
  mark answer stop | pokes | calls | result | digest
- answer: what A29BA answers; stop: 1, the fatal box ends the game
  (the switch cleared; unless [1962AA] is set), as 50069 does.
- pokes: `addr:size:value` (hex) written before the call, in order.
- calls: the stubs' calls (`;` separated), or `-`.
- result: ok, fault, or exit (the box ended the game).
- digest: fnv of the buffer 300000..308000, the top 200h bytes and the
  words [18DBFC], [1A9B14], [1A9B18], [188A9B], [188A9F] after."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1500
BUF, SIZE = 0x300000, 0x8000
TOP = emu.MEM_TOP
SWITCH, XN, MARK = 0x187CAD, 0x18DC24, 0x18DBFC
WORLD, PARTNERS, MAPS = 0x1959A8, 0x195AC4, 0x195A00
BLOCKS, BLOCKS_SIZE = 0x195E1C, 0x1A9B34
WORDS = (MARK, 0x1A9B14, 0x1A9B18, 0x188A9B, 0x188A9F)

calls = []
heap = {'answer': 0, 'stop': 0}


def heapchk(m):
    calls.append('heap %x' % m.u32(m.reg('esp') + 4))
    m.pop_args = 4
    m.set_reg('eax', heap['answer'])


def xn(m):
    calls.append('xn %x' % m.reg('eax'))


def printf(m):
    sp = m.reg('esp')
    calls.append('printf %x %x' % (m.u32(sp + 4), m.u32(sp + 8)))


def fatal(m):
    calls.append('fatal %x' % m.reg('eax'))
    if heap['stop']:   # the box as the game shows it: the switch off, the game ended
        m.w32(SWITCH, 0)
        if m.u8(0x1962AA) == 0:
            m.exited = 10
            m.uc.emu_stop()


e.stub(0xA29BA, heapchk)
e.stub(0xCE8D5, xn)
e.stub(0xA148C, printf)
e.stub(0x50069, fatal)


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


SLOT = 0x60
OBJ_AREA = (BUF + 0x1000, BUF + 0x5000)   # objects, 60h apart
REC_LOW = BUF                     # kind-0Eh records below the objects (a
REC_HIGH = BUF + 0x5000           # negative section offset) or above
BLK_AREA = BUF + 0x6000           # memory blocks


def tree(p, objs, ids):
    """objs linked as a random forest (next +37h, first child +3Fh); ids
    (+1Fh) from `ids`; the first object the root."""
    nxt = {o: 0 for o in objs}
    child = {o: 0 for o in objs}
    for i, o in enumerate(objs[1:], 1):
        par = objs[r.randrange(i)]
        if r.random() < 0.5 and child[par] == 0:
            child[par] = o
        else:
            t = par
            while nxt[t]:
                t = nxt[t]
            nxt[t] = o
    for o in objs:
        p.append((o + 0x37, 4, nxt[o]))
        p.append((o + 0x3F, 4, child[o]))
        p.append((o + 0x1F, 4, r.choice(ids)))
        p.append((o, 1, r.choice([0, 1, 2, 2, 3, 0xE, r.getrandbits(8)])))
        p.append((o + 0x26, 1, r.choice([0, 1, 2])))
    return objs[0] if objs else 0


def objects(p):
    slots = r.sample(range((OBJ_AREA[1] - OBJ_AREA[0]) // SLOT), r.randrange(0, 60))
    objs = [OBJ_AREA[0] + s * SLOT for s in slots]
    nw = r.randrange(0, len(objs) + 1)
    world, rest = objs[:nw], objs[nw:]
    np_ = r.randrange(0, len(rest) + 1)
    partners, maps = rest[:np_], rest[np_:]
    ids = [r.randrange(1, 0x30) for _ in range(r.randrange(1, 40))] + [0]
    if r.random() < 0.3:
        ids = list(range(1, 200))   # all distinct, mostly
    roots = {}
    roots['world'] = tree(p, world, ids)
    roots['partners'] = tree(p, partners, ids)
    head = maps[0] if maps else 0
    roots['maps'] = tree(p, maps[1:], ids) if len(maps) > 1 else 0
    # partners: some world objects point at a partner (any object)
    for o in world:
        if objs and r.random() < 0.4:
            p.append((o + 0x33, 4, r.choice(objs)))
        else:
            p.append((o + 0x33, 4, 0))
    # kind-0Eh map objects with records
    recs = [REC_LOW, REC_HIGH]
    for o in maps[1:]:
        if r.random() < 0.6 and recs[1] + 0x18 * 7 <= BLK_AREA:
            p.append((o, 1, 0xE))
            b = o + 0x47
            n = r.choice([0, 1, 2, 3, r.randrange(0, 6), 0xFFFF])
            p.append((b + 0x18, 2, n))
            w = 0 if r.random() < 0.4 and recs[0] + 0x18 * 7 <= OBJ_AREA[0] else 1
            rec = recs[w]
            off = (rec - b) & 0xFFFF
            if rec - b > 0x7FFF:
                off = 0x7FF0
            p.append((b + 0x24 + 8, 2, off))
            start = (b + (off if off < 0x8000 else off - 0x10000)) & 0xFFFFFFFF
            # the records counted, and one past them (not looked at)
            for k in range(min(n, 5) + 1 if n != 0xFFFF else 0):
                ptr = r.choice([0, 0] + objs) if objs else 0
                p.append((start + k * 0x18 + 0x10, 4, ptr))
            recs[w] += 0x18 * 7
    if head:
        p.append((head + 0x3F, 4, roots['maps']))
    p.append((WORLD, 4, roots['world']))
    p.append((PARTNERS, 4, roots['partners']))
    p.append((MAPS, 4, head if head else BUF + 0x7F00))


def blocks(p):
    n = r.randrange(0, 8)
    lo = BLK_AREA
    size_limit = r.choice([0x100, 0x400, 0x2000, 0x7FFFFFFF])
    sizes = [r.choice([0x10, 0x20, 0x40, 0x80]) for _ in range(n)]
    addrs = []
    a = lo
    for s in sizes:
        addrs.append(a)
        a += 0x12 + s
    for i, b in enumerate(addrs):
        sig = 0x69696969 if r.random() < 0.9 else r.getrandbits(32)
        nxt = addrs[i + 1] if i + 1 < n else 0
        if r.random() < 0.08:
            nxt = (nxt + r.choice([2, -2, 0x12])) & 0xFFFFFFFF
        back = addrs[i - 1] if i else 0
        if r.random() < 0.08:
            back = r.getrandbits(16)
        size = sizes[i] if r.random() < 0.9 else r.choice([0, size_limit + 1, 0x80000000])
        p.append((b, 4, sig))
        p.append((b + 4, 4, nxt))
        p.append((b + 8, 4, back))
        p.append((b + 0xC, 4, size))
        p.append((b + 0x12, 1, r.getrandbits(8)))
    head = addrs[0] if addrs else 0
    if r.random() < 0.05 and addrs:
        head = TOP - r.randrange(4, 0x20)
    p.append((BLOCKS, 4, head))
    # the region's end exactly at the last block, or just past
    sizes_ = [size_limit, a - lo, a - lo - 0x12, 0x10]
    if addrs:
        sizes_ += [addrs[-1] - lo, addrs[-1] - lo - 1]
    p.append((BLOCKS_SIZE, 4, r.choice(sizes_)))


for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(SIZE))
    e.write(TOP - 0x200, bytes(0x200))
    pokes = []
    mark = r.choice([0x3E8, 0x3E9, 0, r.getrandbits(16)])
    # the digested words set first (the sessions' boots leave them apart)
    for w in WORDS:
        pokes.append((w, 4, r.getrandbits(32)))
    pokes.append((SWITCH, 4, 0 if r.random() < 0.1 else r.choice([1, 0x100, 0xFFFFFFFF])))
    pokes.append((XN, 4, r.choice([0, 0, 1])))
    heap['answer'] = r.choice([0, 0, 0, 1])
    heap['stop'] = int(r.random() < 0.3)
    pokes.append((0x1962AA, 1, r.choice([0, 0, 1])))
    pokes.append((0x143550, 4, r.getrandbits(32)))
    objects(pokes)
    blocks(pokes)
    for a, size, v in pokes:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    calls.clear()
    try:
        e.call(0x6A319, mark, budget=20_000_000)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    words = b''.join(e.read(w, 4) for w in WORDS)
    d = fnv(e.read(BUF, SIZE) + e.read(TOP - 0x200, 0x200) + words)
    print('%x %x %x | %s | %s | %s | %08x' % (mark, heap['answer'], heap['stop'], ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in pokes),
                                       ';'.join(calls) or '-', res, d), flush=True)
