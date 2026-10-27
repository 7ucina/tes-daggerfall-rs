"""jmem.c's check 6A319 (src/jmem.rs) against the original
(tests/jmem.rs), on a booted machine with everything it reads planted.

Usage: gen_jmem.py FALL.EXE GAME_DIR [seed] [n]

Each case plants, in a scratch area at 800000h: the world tree [195AC4],
the quest maps [1959A8] (objects linked by +33 to world objects or to
ones the world lacks, ids that repeat), the quests [195A00]+3Fh (kind-0Eh
objects whose block at +47 lists entries that carry the quest's id or
another), and the pool's block chain from [195E1C] ([1A9B34] its size;
blocks with a bad header, a size that doesn't reach the next, a size of 0
or past the pool, one outside the pool, a bad back link, a cycle); then
the flags: the checks on [187CAD], an error being reported [1962AA] (the
boxes return), [18DC24] (XnGine's mark CE8D5 called).

Lines (code | plants | answer | outcome | log | digests):
- answer: what the video buffer's check A29BA returns;
- outcome: ok, exit 10 (a box ended the game), fault, bound (the chain's
  cycle: the original walks it for good);
- log: A29BA and CE8D5 with their arguments, the boxes ("box MSG"), as
  count + fnv;
- digests: the scratch area, DGROUP (170000..1B6000, the C start-up's
  leftovers at 1B5000 left out), the checker's site words.
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

exe, game = sys.argv[1], sys.argv[2]
seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
N = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
r = random.Random(seed)

SCRATCH = 0x800000
e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
log = []
ANSWER = {'video': 0}


def video(m):
    m.flush_logs()
    log.append('c a29ba %x' % m.u32(m.reg('esp') + 4))
    m.set_reg('eax', ANSWER['video'])


e.stub(0xA29BA, video)
e.record(0xCE8D5, 'c ce8d5', log, regs=('eax',))
e.fatal_box('box', log)
snap = dos.Snapshot(e, d)


class Planter:
    def __init__(self):
        self.ps = []
        self.top = SCRATCH

    def w(self, a, b):
        self.ps.append((a, b))

    def w32(self, a, v):
        self.w(a, (v & 0xFFFFFFFF).to_bytes(4, 'little'))

    def obj(self, kind, oid):
        o = self.top
        self.top += 0x100
        self.w(o, bytes([kind]))
        self.w32(o + 0x1F, oid)
        return o

    def chain(self, objs, parent=None):
        for a, b in zip(objs, objs[1:]):
            self.w32(a + 0x37, b)
        if parent is not None and objs:
            self.w32(parent + 0x3F, objs[0])


def plant_case(p):
    world = [p.obj(r.choice([3, 9, 0x12]), r.randrange(1, 40)) for _ in range(r.randrange(0, 8))]
    p.chain(world)
    p.w32(0x195AC4, world[0] if world else 0)
    # quest maps: some with children; links to world objects or not
    maps = []
    for _ in range(r.randrange(0, 6)):
        o = p.obj(r.choice([2, 3, 0x12, 0x2C]), r.randrange(1, 40))
        x = r.random()
        if x < 0.4 and world:
            p.w32(o + 0x33, r.choice(world))
        elif x < 0.6:
            p.w32(o + 0x33, p.obj(3, r.randrange(1, 60)))
        maps.append(o)
    if len(maps) > 2 and r.random() < 0.4:
        kids = maps[-2:]
        maps = maps[:-2]
        p.chain(kids, maps[0])
    p.chain(maps)
    p.w32(0x1959A8, maps[0] if maps else 0)
    # quests: kind-0Eh objects with their block's section 4
    holder = p.obj(0, 0)
    qs = []
    for _ in range(r.randrange(0, 4)):
        q = p.obj(r.choice([0x0E, 0x0E, 3]), r.randrange(1, 40))
        qid = r.randrange(256)
        p.w(q + 0x26, bytes([qid]))
        n = r.choice([0, 1, 2, 3, 0xFFFF])
        p.w(q + 0x5F, n.to_bytes(2, 'little'))
        blk = q + 0x47
        off = 0x60
        p.w(blk + 0x24 + 8, off.to_bytes(2, 'little'))
        for k in range(min(n, 3) if n < 0x8000 else 0):
            ent = blk + off + 0x18 * k
            if r.random() < 0.7:
                t = p.obj(3, 0)
                p.w(t + 0x26, bytes([qid if r.random() < 0.6 else r.randrange(256)]))
                p.w32(ent + 0x10, t)
        qs.append(q)
    p.chain(qs, holder)
    p.w32(0x195A00, holder)
    # the pool's chain
    base = p.top
    p.top += 0x8000
    size = r.choice([0x800, 0x2000, 0x8000])
    p.w32(0x195E1C, base if r.random() < 0.9 else 0)
    p.w32(0x1A9B34, size)
    b, prev = base, base
    blocks = r.randrange(1, 6)
    for k in range(blocks):
        s = r.choice([0x20, 0x40, 0x100])
        last = k == blocks - 1
        nxt = 0 if last else b + 0x12 + s
        p.w32(b, 0x69696969)
        p.w32(b + 4, nxt)
        p.w32(b + 8, prev)
        p.w32(b + 0xC, s)
        p.w(b + 0x12, bytes([r.randrange(256)]))
        prev, b = b, nxt
    fault = r.random()
    if fault < 0.08:
        p.w32(base, 0x69696968)
    elif fault < 0.16 and blocks > 1:
        p.w32(base + 0xC, 0x30)
    elif fault < 0.24:
        p.w32(base + 0xC, r.choice([0, size + 1, 0x80000000]))
    elif fault < 0.30 and blocks > 1:
        p.w32(base + 4, r.choice([base - 0x100, base + size + 0x100]))
    elif fault < 0.36 and blocks > 1:
        p.w32(base + 0x12 + 0x20 + 8, base + 4)
    elif fault < 0.43:
        # a size exactly the pool's (not past it)
        p.w32(base + 0xC, size)
    elif fault < 0.46:
        # the next block exactly at the pool's end (still in it)
        p.w32(base + 0xC, size - 0x12)
        p.w32(base + 4, base + size)
        p.w32(base + size, 0x69696969)
        p.w32(base + size + 4, 0)
        p.w32(base + size + 8, base)
        p.w32(base + size + 0xC, 0x20)
    elif fault < 0.50:
        # the last block points back at the first: a cycle
        p.w32(base + 4, base)
        p.w32(base + 0xC, 0xFFFFFFEE)


def run(code):
    try:
        e.call(0x6A319, eax=code, budget=20_000_000)
    except emu.GameExit as x:
        return 'exit %s' % x
    except emu.Fault:
        return 'fault'
    except emu.Hang:
        return 'bound'
    if getattr(e, 'exited', None):
        return 'exit %d' % e.exited
    return 'ok'


def digests():
    sc = e.read(SCRATCH, 0x20000)
    dg = bytearray(e.read(0x170000, 0x46000))
    dg[0x1B5000 - 0x170000:0x1B6000 - 0x170000] = bytes(0x1000)
    return '%08x %08x' % (fnv(sc), fnv(bytes(dg)))


def case(k):
    snap.restore()
    leakcheck.fresh(e, d)
    e.uc.ctl_flush_tb()
    log.clear()
    e.exited = None
    e.write(SCRATCH, bytes(0x20000))
    p = Planter()
    plant_case(p)
    p.w(0x187CAD, (r.choice([1, 1, 1, 0x100, 0x10000]) if r.random() < 0.9 else 0).to_bytes(4, 'little'))
    p.w(0x1962AA, bytes([1 if r.random() < 0.8 else 0]))
    p.w32(0x18DC24, r.choice([0, 1]))
    p.w32(0x143550, r.getrandbits(32))
    ANSWER['video'] = 0 if r.random() < 0.85 else r.choice([1, 0xFFFFFFFF])
    for a, b in p.ps:
        e.write(a, b)
    pl = ' '.join('%x:%s' % (a, b.hex()) for a, b in p.ps)
    code = r.randrange(0x70)
    out = run(code)
    e.flush_logs()
    return '%x | %s | %x | %s | %d %08x | %s' % (code, pl, ANSWER['video'], out, len(log),
                                                fnv('\n'.join(log).encode()), digests())


for k in range(N):
    print(case(k), flush=True)
