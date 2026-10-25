"""Faction rules (tests/faction.rs) on synthetic faction trees: lookups,
reputation and power changes and their spread, relations, random picks,
alliances. The player-membership lookup 70308 runs for real over the
player object's memberships (kind 0Ah objects under [195AA0]: guild byte
+49h, faction word +4Ah; listed in the line as guild.faction); the
rumour writer 1CF3E is stubbed and recorded.

The tree: N records of 5Ch at FACS, filled from fill(case) then given a
structure, written in the line per faction as
  parent.type.region.id.rep.power.allies.enemies
(parent -1 for top level; allies/enemies ',' separated, -1 empty).
Line: case seed count memberships globals | tree | op args | result calls | digests."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

FACS, REC, MEMB, PO = 0x300000, 0x5C, 0x310000, 0x311000
GLOBALS = [0x195b84, 0x190be4, 0x19670c, 0x19671c]
e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
calls = []


def rumour(m):
    """1CF3E (ret 4): the text id is its stack argument, which it pops."""
    calls.append('R %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
    m.pop_args = 4


e.stub(0x1cf3e, rumour)
SPECIAL_IDS = [0x6c, 0x34c, 0xf0, 0x8000, 0xffff]


def build(n):
    """Random forest; returns the per-faction description."""
    k = r.choice([1, 3, 8, 20, 40])
    facs = []
    ids = r.sample(range(1, 0x400), k)
    for i in range(k):
        parent = -1 if i == 0 or r.random() < 0.25 else r.randrange(i)
        fid = r.choice(SPECIAL_IDS) if r.random() < 0.15 else ids[i]
        facs.append(dict(parent=parent, type=r.choice([7, 7, 0, 1, 2, 3, r.randrange(256)]),
                         region=r.choice([0xff, r.randrange(62), r.randrange(256)]), id=fid,
                         rep=r.choice([0, 50, 99, 100, -99, -100, r.randrange(-100, 101), r.randrange(-32768, 32768)]),
                         power=r.choice([0, 1, 50, 100, r.randrange(-100, 200)])))
    for f in facs:
        f['allies'] = [r.randrange(k) if r.random() < 0.6 else -1 for _ in range(3)]
        f['enemies'] = [r.randrange(k) if r.random() < 0.6 else -1 for _ in range(3)]
    return facs


def place(n, facs):
    k = len(facs)
    e.write(FACS, fill(n, REC * k))
    addr = lambda i: FACS + REC * i if i >= 0 else 0  # noqa: E731
    kids = {i: [j for j in range(k) if facs[j]['parent'] == i] for i in range(-1, k)}
    for i, f in enumerate(facs):
        a = addr(i)
        e.w8(a, f['type'])
        e.w8(a + 1, f['region'])
        e.w16(a + 0x1d, f['rep'])
        e.w16(a + 0x1f, f['power'])
        e.w16(a + 0x21, f['id'])
        for s in range(3):
            e.w32(a + 0x38 + 4 * s, addr(f['allies'][s]))
            e.w32(a + 0x44 + 4 * s, addr(f['enemies'][s]))
        sib = kids[f['parent']]
        nxt = sib[sib.index(i) + 1] if sib.index(i) + 1 < len(sib) else -1
        e.w32(a + 0x50, addr(nxt))
        e.w32(a + 0x54, addr(kids[i][0]) if kids[i] else 0)
        e.w32(a + 0x58, addr(f['parent']))
    e.w32(0x19672c, addr(kids[-1][0]))
    return addr


def describe(facs):
    j = lambda xs: ','.join(str(x) for x in xs)  # noqa: E731
    return ' '.join('%d.%d.%d.%d.%d.%d.%s.%s' % (f['parent'], f['type'], f['region'], f['id'], f['rep'], f['power'],
                                                j(f['allies']), j(f['enemies'])) for f in facs)


OPS = ['find', 'add_rep', 'add_power', 'power', 'spread', 'change', 'event', 'event', 'change', 'enemy', 'ally',
       'regional', 'borders', 'war', 'relation', 'mentioned', 'random', 'random_kind', 'strongest', 'counts',
       'make_ally', 'make_enemy', 'break_ally', 'break_enemy']
for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 8000):
    leakcheck.case(e)
    facs = build(n)
    addr = place(n, facs)
    k = len(facs)
    count = r.choice([k, k, 0, 1, r.randrange(1, 60)])
    e.w32(0x196710, count)
    g0 = [r.choice([0, 0, 1, r.getrandbits(32)]) for _ in GLOBALS]
    for g, v in zip(GLOBALS, g0):
        e.w32(g, v)
    # the player's memberships: guild byte (0x40/0x80 are what the rules
    # ask for) and faction id
    membs = [(r.choice([0x40, 0x80, 0xC0, 0, 1, r.randrange(256)]),
              r.choice([facs[r.randrange(k)]['id'], r.randrange(0x400), 0])) for _ in range(r.choice([0, 1, 1, 2, 3]))]
    e.write(MEMB, fill(n + 77777, 0x80 * 3))
    e.w32(0x195aa0, PO)
    e.w32(PO + 0x3F, MEMB if membs else 0)
    for i, (g, fid) in enumerate(membs):
        o = MEMB + 0x80 * i
        e.w8(o, 0xA)
        e.w32(o + 0x37, o + 0x80 if i + 1 < len(membs) else 0)
        e.w32(o + 0x3F, 0)
        e.w8(o + 0x49, g)
        e.w16(o + 0x4A, fid)
    ans = ','.join('%x.%x' % mb for mb in membs)
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    op = r.choice(OPS)
    f1, f2 = addr(r.randrange(k)), addr(r.randrange(k))
    if r.random() < 0.05:
        f2 = 0
    d = r.choice([1, 2, 5, 10, -1, -5, -20, 100, -100, 3, r.randrange(-300, 300)]) & 0xFFFFFFFF
    args = {'find': (0x19323, [e.u32(0x19672c), r.choice([f['id'] for f in facs] + SPECIAL_IDS + [r.randrange(0x10000)])]),
            'add_rep': (0x1b418, [r.choice([f1, 0]), d]), 'add_power': (0x1ae0d, [r.choice([f1, 0]), d]),
            'power': (0x1b1f7, [r.choice([f1, f1, 0])]), 'spread': (0x1b554, [f1, f2, d]),
            'change': (0x1b5be, [f1, d]), 'event': (0x1b470, [r.choice([f1, f1, 0]), d]),
            'enemy': (0x1ad21, [r.choice([f1, 0]), f2]), 'ally': (0x1ad97, [r.choice([f1, 0]), f2]),
            'regional': (0x1acca, [f1]), 'borders': (0x1b144, [r.choice([f1, 0]), f2]), 'war': (0x1ac53, [f1, f2]),
            'relation': (0x1b06f, [f1, r.choice([f2, f1]) or f1]), 'mentioned': (0x1939c, [f1, e.u32(0x19672c)]),
            'random': (0x19485, []), 'random_kind': (0x1961a, [r.choice([7, 0, 1, r.randrange(256)])]),
            'strongest': (0x1aebe, [f1]), 'counts': (0x1cc16, [f1]),
            'make_ally': (0x1ccc6, [f1, r.randrange(3), f2 or f1]), 'make_enemy': (0x1cd56, [f1, r.randrange(3), f2 or f1]),
            'break_ally': (0x1cde6, [f1, r.randrange(3)]), 'break_enemy': (0x1ce92, [f1, r.randrange(3)])}[op]
    addr_fn, a = args
    if op == 'counts':
        res = '%x,%x' % (e.call(0x1cc16, eax=a[0]), e.call(0x1cc6e, eax=a[0]))
    else:
        regs = a + [0] * (4 - len(a))
        try:
            res = '%x' % e.call(addr_fn, eax=regs[0], edx=regs[1], ebx=regs[2], ecx=regs[3])
        except (emu.Fault, emu.Hang):
            res = 'fault'
    if op in ('add_rep', 'add_power', 'spread', 'change', 'event', 'break_ally', 'break_enemy'):
        res = 'v' if res != 'fault' else res  # no return value
    ds = '%08x %s' % (fnv(e.read(FACS, REC * k)), ' '.join('%x' % e.u32(g) for g in GLOBALS))
    print('%d %x %x %s %s | %s | %s %s | %s %s | %s %x' % (
        n, seed, count, ans or '-', '.'.join('%x' % v for v in g0), describe(facs), op, ' '.join('%x' % x for x in a) or '-',
        res, ' ; '.join(calls) or '-', ds, e.u32(emu.RAND_SEED)))
