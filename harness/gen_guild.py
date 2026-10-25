"""guilds.c (tests/guild.rs): membership lookups 702A0/70239/70308 over
the player object's inventory (8E3F7 real), service odds 6F484, best
guild skill 700EE, joining check 6FF7E, rank 7000C, the invitation
counters 70370/70496 (67270 stubbed), and - on a booted object session -
joining 70624.

Plain-memory lines: OP case seed args | tree | overrides | result calls |
digests. The inventory tree is objects at OBJS + 60h*i, filled by
fill(case*8+3, ...), each given as kind.guild.faction.parent.rank."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

REC, FAC, PO, OBJS = 0x300000, 0x302000, 0x303000, 0x304000
RSIZE, OSIZE = 0x400, 0x60
GLOBALS = [(0x195af4, 4), (0x190d20, 1), (0x190ddc, 2), (0x1961f5, 16), (0x188a40, 0x90)]

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 6000
calls, answer = [], [0]
e.record(0x67270, 'I', calls, regs=(), ret=lambda: answer[0])
lists = []
for g in range(22):
    p = e.u32(0x187023 + 4 * g)
    lst = []
    while e.u8(p + len(lst)) != 0xFF:
        lst.append(e.u8(p + len(lst)))
    lists.append(lst)


def digests():
    out = [fnv(e.read(a, n)) for a, n in [(REC, RSIZE), (FAC, 0x60), (PO, OSIZE)]]
    out.append(fnv(b''.join(e.read(a, n) for a, n in GLOBALS)))
    return ' '.join('%08x' % x for x in out) + ' %x' % e.u32(emu.RAND_SEED)


def plain_case(n, r, aim):
    e.write(REC, fill(n * 8, RSIZE))
    e.write(FAC, fill(n * 8 + 1, 0x60))
    e.write(PO, fill(n * 8 + 2, OSIZE))
    for a, k in GLOBALS:
        e.write(a, bytes(k))
    nobj = r.choice([0, 1, 3, 8, 15])
    e.write(OBJS, fill(n * 8 + 3, max(nobj, 1) * OSIZE))
    tree = []
    for i in range(nobj):
        kind = r.choice([0xA, 0xA, 0xA, 2, 0x1F])
        guild = r.choice([0, 3, r.randrange(22), r.randrange(256), 0x80, 0xFF])
        fid = r.choice([0, r.randrange(1000), 0x6C, 0xFFFF])
        parent = r.choice([-1, -1, -1] + list(range(i)))
        tree.append((kind, guild, fid, parent, r.randrange(11)))
    # links: children in creation order under their parent
    e.w32(PO + 0x3F, 0)
    last = {}
    for i, (kind, guild, fid, parent, rank) in enumerate(tree):
        o = OBJS + OSIZE * i
        pa = PO if parent < 0 else OBJS + OSIZE * parent
        e.w8(o, kind)
        e.w8(o + 0x47, rank)
        e.w8(o + 0x49, guild)
        e.write(o + 0x4A, fid.to_bytes(2, 'little'))
        e.w32(o + 0x37, 0)
        e.w32(o + 0x3F, 0)
        e.w32(o + 0x43, pa)
        prev = last.get(pa, 0)
        e.w32(o + 0x3B, prev)
        if prev:
            e.w32(prev + 0x37, o)
        else:
            e.w32(pa + 0x3F, o)
        last[pa] = o
    rep = r.choice([0, 5, 45, 99, 100, -1 & 0xFFFF, -50 & 0xFFFF, r.randrange(0x10000)])
    e.write(FAC + 0x1D, rep.to_bytes(2, 'little'))
    g = r.randrange(22)
    skills = {}
    for s in lists[g]:
        if aim:
            # mostly no skill above -1, or just one: 700EE then leaves its
            # skill word stale (which its callers can't see: with none
            # above -1 the second call finds none either, whatever it skips)
            skills[s] = r.choice([-1, -1, -5, -0x8000, 0, 0, 22, 30, r.randrange(-5, 5)])
        else:
            skills[s] = r.choice([r.randrange(0, 101), r.randrange(0, 30), 22, 21, 4, 3, r.randrange(-5, 5)])
    if not aim:
        # this block keeps a best and a distinct second best above -1
        # (it predates 700EE's stale skill word); the aimed block doesn't
        distinct = sorted(set(lists[g]), key=lists[g].index)
        skills[distinct[0]] = max(skills[distinct[0]], 0)
        skills[distinct[1]] = max(skills[distinct[1]], 0)
    for s, v in skills.items():
        e.write(REC + 0x9D + 6 * s, (v & 0xFFFF).to_bytes(2, 'little'))
    p5c = r.choice([0, 0, r.getrandbits(32)])
    e.w32(REC + 0x5C, p5c)
    for off in (0x211, 0x215):
        e.w32(REC + off, r.choice([0, 0, r.getrandbits(32), r.randrange(0, 100000)]))
    for off in (0x21F, 0x222):
        e.w8(REC + off, r.choice([0, 3, 5, 6, 13, 14, 15, 99, 100, r.randrange(256)]))
    clock = r.choice([r.getrandbits(32), r.randrange(0, 200000)])
    if r.random() < 0.15:  # the clock exactly on an invitation's date
        clock = e.u32(REC + r.choice([0x211, 0x215]))
    outdoors = r.choice([0, 1, 1, 2])
    e.w32(0x195bf4, clock)
    e.w8(0x1789fa, outdoors)
    e.w32(0x195be0, REC)
    e.w32(0x195aa0, PO)
    e.w32(0x19671c, FAC)
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    answer[0] = r.choice([0, 1, r.getrandbits(32)])
    calls.clear()
    over = '%x %x %x %x %x %x %x %x %x %x %x %x' % (
        rep, g, p5c, e.u32(REC + 0x211), e.u32(REC + 0x215), e.u8(REC + 0x21F), e.u8(REC + 0x222),
        clock, outdoors, answer[0], len(skills), 0) + ' ' + ','.join('%x.%x' % (s, v & 0xFFFF)
                                                                       for s, v in skills.items())
    op = r.choice('jr') if aim else r.choice('mmfbssjjrrccd')
    if op == 'm':
        arg = r.choice([0, 3, r.randrange(22), r.randrange(256), 0x80, 0xFF])
        res = e.call(0x702a0, eax=arg)
    elif op == 'f':
        arg = r.choice([0, 0x6C, 0xFFFF, r.randrange(1000)] + [t[2] for t in tree])
        res = e.call(0x70239, eax=arg)
    elif op == 'b':
        arg = r.choice([1, 2, 4, 0x80, 0xFF, r.randrange(256)])
        res = e.call(0x70308, eax=arg)
    elif op == 's':
        arg = r.choice([0, 1, 2, 3, 4, 5, 0xFFFFFFFF])
        res = e.call(0x6f484, eax=arg)
    elif op == 'j':
        arg = g
        res = e.call(0x6ff7e, eax=arg)
    elif op == 'r':
        arg = g
        res = e.call(0x7000c, eax=arg)
    elif op == 'c':
        arg = (r.choice([5, 5, 0, 1, 7]) << 8) | r.choice([1, 2, 5, 0xFF])
        res = e.call(0x70370, eax=arg >> 8, edx=arg & 0xFF)
    else:
        arg = 0
        res = e.call(0x70496)
    print('%s %d %x %x | %s | %s | %x %s | %s' % (
        op, n, seed, arg, ' '.join('%x.%x.%x.%x.%x' % (k, gd, f, p & 0xFF, rk) for k, gd, f, p, rk in tree) or '-',
        over, res, ' ; '.join(calls) or '-', digests()))


for n in range(count):
    leakcheck.case(e)
    plain_case(n, r, False)

# joining, on a booted object session: each case a fresh session with a
# player object under the world root
for n in range(int(sys.argv[5]) if len(sys.argv) > 5 else 200):
    b, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    b.call(0x8d8cc)
    world = b.u32(0x195ac4)
    po = b.call(0x8dce3, eax=world, edx=0, ebx=0x100)
    b.w32(0x195aa0, po)
    clock = r.getrandbits(32)
    b.w32(0x195bf4, clock)
    joins = [(r.choice([0x6C, r.randrange(1000)]), r.randrange(256)) for _ in range(r.randrange(1, 5))]
    out = []
    for fid, guild in joins:
        out.append('%x' % b.call(0x70624, eax=fid, edx=guild))
    top = d.arena
    print('J %d %x | %s | %s | %x %08x %x' % (n, clock, ' '.join('%x.%x' % j for j in joins), ' '.join(out),
                                              top, fnv(b.read(0x1000000, top - 0x1000000)), b.u32(0x1a4a14)))

# aimed block (own stream, seed * 1000 + 1): joining checks and ranks with
# no guild skill above -1, or no distinct second best
AIM = 300
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + AIM):
    leakcheck.case(e)
    plain_case(n, r, True)
