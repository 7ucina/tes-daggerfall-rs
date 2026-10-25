"""potions.c (tests/potion.rs): recipe match 8FCE7, custom potion 8FE48,
the sort 90261, chosen check 8F94D, choosing 8F89A, scrolling 8EE48/
8EE7A, carrying ingredients 8FC3A (8FBE8), the recipe list 8F1B2
(8F11D). Item making (5E540) runs for real; magic items, artifacts and
books (60430, 6077F, 5F75B) and the recipe list's notice, show, list and
sound (3EC2A, 90426, 7D3CA, 69938) are stubbed and recorded.

Object trees for the walks are built in plain memory and spelled out in
the line (node: kind f15 w1 w2 b78 next child, indices; - = none).

Line: op case seed location | args | result | calls | digests ..., seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

PLAYER, DUNGEON = 0x302000, 0x303000
IDS, RAR, OUT, REC, SORT, OBJS, NODES = 0x305000, 0x305010, 0x305020, 0x306000, 0x307000, 0x308000, 0x30a000
NODE = 0x80
RECIPES = 0x180b3a
GLOBALS = [(0x190cf2, 1), (0x19626d, 2), (0x195f28, 2), (0x1962ab, 1), (0x188a40, 0x90),
           (0x1a9b8c, 0x864), (0x195b84, 4), (0x190be4, 0x200), (0x190de4, 0x200)]

e = emu.Emu(sys.argv[1])
calls = []
for addr, tag, regs in ((0x60430, 'M', ('eax', 'edx')), (0x6077f, 'A', ('eax', 'edx')),
                        (0x5f75b, 'B', ('eax', 'edx')),
                        (0x3ec2a, 'N', ('eax', 'edx')), (0x90426, 'S', ('eax',)),
                        (0x7d3ca, 'L', ('eax',)), (0x69938, 'D', ('eax', 'edx', 'ebx'))):
    e.record(addr, tag, calls, regs=regs)
e.fatal_box('E', calls)
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 4000
nrec = 0
while nrec < 64 and e.u8(RECIPES + nrec * 0x6d + 0x43):
    nrec += 1
# (group, kind) of every recipe ingredient: item making knows them all
pairs = sorted({(e.u8(RECIPES + k * 0x6d + 0xa + i), e.u8(RECIPES + k * 0x6d + i))
                for k in range(nrec) for i in range(8) if e.u8(RECIPES + k * 0x6d + i) != 0xfe})
# their identity bytes, for chosen lists that hit
ident, rarity = {}, {}
for g, k in pairs:
    e.call(0x5e540, eax=g, edx=k, ebx=0x30f000)
    ident[(g, k)] = e.u8(0x30f000 + 0x41)
    rarity[(g, k)] = e.u8(0x19626d)


def setup(n):
    e.write(PLAYER, fill(n * 4, 0x200))
    e.write(DUNGEON, fill(n * 4 + 1, 0x40))
    e.w32(0x195be0, PLAYER)
    e.w32(0x195a9c, DUNGEON)
    for a, k in GLOBALS:
        e.write(a, bytes(k))
    loc = r.choice([0, 1, 2])
    e.w8(0x1789fa, loc)
    return loc


def tree(n, kinds):
    """A random tree of up to 12 nodes; returns (root's first, spec)."""
    size = r.randrange(0, 13)
    nodes = []
    for i in range(size):
        nodes.append([r.choice(kinds), r.choice([0, 0, 0, 1]), r.choice([0, 1, 1, 3, 0x1b]),
                      r.choice([4, 4, 1]), r.randrange(0, 64), None, None])
    # parent links: node i hangs under an earlier node or at the top
    tops, kids = [], {}
    for i in range(size):
        p = r.randrange(-1, i) if i else -1
        (tops if p < 0 else kids.setdefault(p, [])).append(i)
    def chain(lst):
        for a, b in zip(lst, lst[1:]):
            nodes[a][5] = b
        return lst[0] if lst else None
    for p, lst in kids.items():
        nodes[p][6] = chain(lst)
    first = chain(tops)
    addr = lambda i: 0 if i is None else NODES + i * NODE
    for i, (k, f15, w1, w2, b78, nx, ch) in enumerate(nodes):
        a = addr(i)
        e.write(a, fill(n * 4 + 2 + i * 7, NODE))
        e.w8(a, k)
        e.w16(a + 0x15, f15)
        e.w16(a + 0x47 + 0x2a, w1)   # item flags (has_ingredients)
        e.w16(a + 0x67, w1)          # item group (recipe list)
        e.w16(a + 0x69, w2)
        e.w8(a + 0x78, b78)
        e.w32(a + 0x37, addr(nx))
        e.w32(a + 0x3f, addr(ch))
    spec = ' '.join('%x.%x.%x.%x.%x.%s.%s' % (k, f, w1, w2, b, '-' if nx is None else '%x' % nx,
                                             '-' if ch is None else '%x' % ch)
                    for k, f, w1, w2, b, nx, ch in nodes) or '-'
    return addr(first), spec


for n in range(count):
    leakcheck.case(e)
    op = r.choice(['match', 'match', 'custom', 'custom', 'sort', 'chosen', 'choose', 'scroll',
                   'has', 'recipes'])
    loc = setup(n)
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    res = 'ok'
    if op == 'match':
        k = r.randrange(nrec)
        want = [(e.u8(RECIPES + k * 0x6d + 0xa + i), e.u8(RECIPES + k * 0x6d + i)) for i in range(8)]
        want = [w for w in want if w[1] != 0xfe]
        ids = []
        for w in want:
            if r.random() < 0.8:
                ids.append(ident[w])
        while len(ids) < 8 and r.random() < 0.3:
            ids.append(r.choice([r.randrange(256), ident[r.choice(pairs)]]))
        r.shuffle(ids)
        ids = (ids + [0xfe] * 8)[:8]
        rar = [r.randrange(256) for _ in range(8)]
        if r.random() < 0.3:  # exactly all the wanted ones, near the 0/1 boundary
            ids = ([ident[w] for w in want] + [0xfe] * 8)[:8]
            need = sum(rarity[w] for w in want) + r.choice([-11, -10, -9, -8, -7])
            rar = [0] * 8
            for i in range(len(want)):
                rar[i] = max(0, min(255, need - sum(rar)))
        e.write(IDS, bytes(ids))
        e.write(RAR, bytes(rar))
        e.w32(OUT, r.getrandbits(32))
        args = '%x %s %s' % (k, bytes(ids).hex(), bytes(rar).hex())
        got = e.call(0x8fce7, eax=RECIPES + k * 0x6d, edx=IDS, ebx=RAR, ecx=OUT)
        res = '%x %x' % (got, e.u32(OUT))
    elif op == 'custom':
        cnt = r.randrange(0, 9)
        kinds = r.choice([4, 8, 32])
        eff = [r.randrange(kinds) for _ in range(8)]
        sec = [r.randrange(12) for _ in range(8)]
        rar = [r.choice([r.randrange(256), r.randrange(40)]) for _ in range(8)]
        e.w16(0x1aa3ec, cnt)
        e.write(0x1a9b8c, bytes(eff))
        e.write(0x1a9bac, bytes(rar))
        e.write(0x1a9b94, bytes(sec))
        e.write(REC, fill(n * 4 + 3, 0x80))
        args = '%x %s %s %s' % (cnt, bytes(eff).hex(), bytes(rar).hex(), bytes(sec).hex())
        got = e.call(0x8fe48, eax=REC)
        res = '%x %08x' % (got, fnv(e.read(REC, 0x80)))
    elif op == 'sort':
        cnt = r.choice([0, 1, 2, 3, 5, 8, r.randrange(0, 12), 0xFFFFFFFF])
        arrs = [bytes(r.choice([r.randrange(256), r.randrange(4)]) for _ in range(16)) for _ in range(3)]
        for i, b in enumerate(arrs):
            e.write(SORT + 0x10 * i, b)
        args = '%x %s' % (cnt, ' '.join(b.hex() for b in arrs))
        got = e.call(0x90261, eax=SORT, edx=SORT + 0x10, ebx=SORT + 0x20, ecx=cnt)
        res = '%x %08x' % (got, fnv(e.read(SORT, 0x30)))
    elif op == 'chosen':
        slots = []
        for i in range(8):
            if r.random() < 0.6:
                g, k = r.choice(pairs + [(r.randrange(30), r.randrange(30))])
                a = OBJS + i * 0x100
                e.write(a, fill(n * 4 + 3 + i, 0x100))
                e.w16(a + 0x47 + 0x20, g)
                e.w16(a + 0x47 + 0x22, k)
                slots.append('%x.%x' % (g, k))
                e.w32(0x1a9bbc + 4 * i, a)
            else:
                slots.append('-')
        g, k = r.choice(pairs + [(r.randrange(30), r.randrange(30)), (0x10010, 1)])
        args = '%x %x %s' % (g, k, ' '.join(slots))
        got = e.call(0x8f94d, eax=g, edx=k)
        res = '%x' % got
    elif op == 'choose':
        taken = r.randrange(0, 8)
        for i in range(taken):
            e.w32(0x1a9bbc + 4 * i, 0x30ff00)
        offers = r.randrange(1, 6)
        spec = []
        for i in range(offers):
            g, k = r.choice(pairs)
            a = OBJS + i * 0x100
            e.write(a, fill(n * 4 + 3 + i, 0x100))
            e.w16(a + 0x67, g)
            e.w16(a + 0x69, k)
            e.w32(0x1a9bdc + 4 * i, a)
            spec.append('%x.%x' % (g, k))
        pick = r.randrange(offers)
        args = '%x %x %s' % (taken, pick, ' '.join(spec))
        e.call(0x8f89a, eax=pick)
        res = 'ok'
    elif op == 'scroll':
        first, total = r.choice([0, 3, 6, 9, r.randrange(40)]), r.choice([0, 12, 13, 15, 16, r.randrange(60)])
        e.w32(0x1aa3dc, first)
        e.w32(0x1aa3e4, total)
        up = r.random() < 0.5
        args = '%s %x %x' % ('up' if up else 'down', first, total)
        e.call(0x8ee48 if up else 0x8ee7a)
        res = 'ok'
    else:
        holder = 0x309000
        e.write(holder, fill(n * 4 + 3, 0x80))
        if op == 'has':
            first, spec = tree(n, [2, 2, 1, 9])
            e.w32(0x1959e4, holder)
            e.w32(holder + 0x3f, first)
            pre = r.getrandbits(32)
            e.w32(0x1aa3e4, pre)
            args = '%x %s' % (pre, spec)
            got = e.call(0x8fc3a)
            res = '%x' % got
        else:
            first, spec = tree(n, [2, 2, 2, 1])
            e.w32(0x195aa0, holder)
            e.w32(holder + 0x3f, first)
            src = r.getrandbits(32)
            e.w32(0x195aa4, src)
            args = '%x %s' % (src, spec)
            e.call(0x8f1b2)
            res = 'ok'
    ds = ' '.join('%08x' % fnv(e.read(a, k)) for a, k in GLOBALS)
    print('%s %d %x %x | %s | %s | %s | %s %08x %x' % (op, n, seed, loc, args, res, ' ; '.join(calls) or '-', ds,
                                                    fnv(e.read(PLAYER, 0x200)), e.u32(emu.RAND_SEED)))
