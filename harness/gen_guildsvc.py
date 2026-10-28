"""guilds.c's services and daedra.c's summoning (tests/guildsvc.rs): the
hall's dispatcher 6DC35 with standing/joining 6D91A, 70EC0, 710AE, the
guild item 7141A, identify/recharge/shop 6F55F/70715/6F673, 705B0, the
guild quest 70DFD (4C274 real, over the game's directory), donating
70D48, curing 70755 (8AF3E real), blessing 70887/70B9C, a blessing's end
70A8E/70AFA, the temples' healing 71518/71475 (66B7A/66C5B real), 71331,
the Mages Guild's spell list 6FDBE and summoning 202C5 - on a pool-backed
world (harness/poolworld.py).

Stubbed and recorded (tag = address): messages 3F09F (a question, flag
5, answers into [196271]), boxes 3EC2A, texts 3C9C1, talk 756C6/7567B,
the hall's menu 7110F (scripted choice), pictures 6CB53 and their frees
A0024 (from 6DC35 only), the item windows 61398/5F401/5F1BD/922F6,
8F246, 36F69, 55E35, 6F59F, 9A993, 7CBA1, the amount 7DE82, 12B136, the
contract's world walk 8E3F7 (from 6DC35 only; sets [1A41F3]), 51DCF,
63495, the list window 8CA9A/8CCC8, 58E15.

Line: op case | key=value setup | calls | result digests. Setup tokens:
f= faction records id.rep.flags.type.region.parent.e1.e2.e3 (parent and
enemies indexes, ff none) in order; mb= memberships guild.fid.rank.time.mask
(the first is [1A4A14]); d= diseases rec.flags; b= blessings
what.amount.time; x= world effects on an object of that kind; the rest
scalars (see setup())."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld, CONTAINERS, PLAYER_OBJECT, PLAYER  # noqa: E402

SHOPR, FT, BUFS, SPELLS, LIST, CRE = 0x300000, 0x301000, 0x302000, 0x303000, 0x304000, 0x309000
PLAIN = [(SHOPR, 0x40), (FT, 0x1000), (BUFS, 0x400), (SPELLS, 0x800), (LIST + 20000, 0x40), (CRE, 0x280)]
GUILD_IDS = [0x6C, 0x28, 0x29, 0x2A, 0x15, 0x52, 0x16, 0x54, 0x18, 0x1C, 0x1A, 0x5C, 0x1B, 0x5E, 0x1D, 0x62,
             0x21, 0x6A, 0x23, 0x24, 0x170, 0x198, 0x199, 0x19A, 0x19B, 0x19D, 0x19E, 0x19F, 0x1A0, 0x1A1]
SERVICES = [0x327, 0x347, 0x348, 0x349, 0x34A, 0x34B, 0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x322, 0x321,
            0x351, 0x352, 0x353, 0x323, 0x324, 0x325, 0x326, 0x34D, 0x34E, 0x350, 0xF0, 0xF1, 0xF3, 0xF5, 0xF7,
            0xF9, 0xFA, 0xFC, 0xFE, 0x32A, 0x32D, 0x1C5, 0x1C6, 0x1C7, 0x1C8, 0x1CC, 0x1CE, 0x1CF, 0x1D0, 0x1D2,
            0x1D4, 0x1D5, 0x1D6, 0x1D7, 0x1D9, 0x1DA, 0x1DB, 0x1DD, 0x1E0, 0x1E1, 0x1E2, 0x1E4, 0x1E5, 0x1E6,
            0x1E7, 0x1E8, 0x1EA, 0x1EB, 0x1EC, 0x1ED, 0x1EE, 0x1F0, 0x1F1, 0x1F2]
TEMPLE = {0x8E: [0x1C5, 0x1C6, 0x1C7, 0x1C8, 0xF1], 0x8F: [0x1CE, 0x1CF, 0x1D0, 0xF3, 0x1CC],
          0x90: [0x1D4, 0x1D5, 0x1D6, 0xF5, 0x1D2], 0x91: [0x1D9, 0x1DA, 0x1DB, 0xF7, 0x1D7],
          0x92: [0x1E0, 0x1E1, 0x1E2, 0xF9, 0x1DD], 0x93: [0x1E5, 0x1E6, 0x1E7, 0x1E8, 0xFA, 0x1E4],
          0x94: [0x1EA, 0x1EB, 0x1EC, 0xFC, 0x1ED], 0x95: [0x1F0, 0x1F1, 0x1F2, 0xFE, 0x1EE]}
BY_GUILD = {0: [0x327, 0x347, 0x348, 0x349, 0x34A, 0x34B, 0x300], 1: [0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x322, 0x321],
            2: [0x351, 0x352, 0x353, 0x354], 3: [0x323, 0x324, 0x325, 0x326, 0x327], 0x44: [0x34D, 0x34E, 0x350, 0x34F]}
for g, ids in TEMPLE.items():
    BY_GUILD[g] = ids + [0xF0, 0x32A, 0x32D, 0x32B]
GUILD_BYTES = [0, 1, 2, 3, 0x44, 0x49, 0x4D, 0x8E, 0x8F, 0x90, 0x91, 0x92, 0x93, 0x94, 0x95]

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1700
calls = []
script = {}
SPELL_TYPES = [t for t in range(0x33) if 1 <= e.u8(0x17b202 + t) <= 7]

PLAIN_STUBS = {0x3ec2a: ('eax', 'edx'), 0x3c9c1: ('eax',), 0x756c6: ('eax',), 0x7567b: ('eax', 'edx'),
               0x61398: ('eax',), 0x5f401: ('eax',), 0x5f1bd: ('eax', 'edx', 'ebx', 'ecx'),
               0x92349: (), 0x8f246: ('eax',), 0x36f69: ('eax',), 0x55e35: ('eax',),
               0x6f59f: (), 0x9a993: ('eax',), 0x7cba1: ('eax',), 0x51dcf: ('eax', 'ebx', 'ecx'),
               0x8ccc8: ('eax', 'edx', 'ebx'), 0x58e15: ('eax', 'edx')}


def stub(addr, regs, ret=None, side=None, only=None):
    def fn(m):
        if only is not None and not only(m.u32(m.reg('esp'))):
            return emu.PASS
        parts = ['%x' % addr] + ['%x' % m.reg(x) for x in regs]
        if side:
            side(m)
        if ret is not None:
            v = ret(m) & 0xFFFFFFFF
            parts.append('%x' % v)
            m.set_reg('eax', v)
        calls.append(' '.join(parts))
    e.stub(addr, fn)


for a, regs in PLAIN_STUBS.items():
    stub(a, regs)


def list_setup(m):
    # 8CA9A: the list, its three register words and the 18 on the stack
    parts = ['8ca9a'] + ['%x' % m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx')]
    esp = m.reg('esp')
    parts += ['%x' % m.u32(esp + 4 + 4 * k) for k in range(18)]
    calls.append(' '.join(parts))
    m.pop_args = 0x48


e.stub(0x8ca9a, list_setup)
# the item window 922F6 runs for real (invwin.rs): its drawing 92349 is
# stubbed above, and taking an input event (12B136) lets the button go,
# so its wait for the input to drain ends
stub(0x12b136, (), side=lambda m: m.w8(0x12ac00, 0))


def ask(m):
    if m.reg('edx') == 5:
        m.w8(0x196271, script['ans'])


stub(0x3f09f, ('eax', 'edx'), side=ask)
stub(0x7110f, ('eax', 'edx', 'ebx'), ret=lambda m: script['choice'])
stub(0x6cb53, ('eax', 'edx'), ret=lambda m: script['img'])
stub(0xa0024, ('eax', 'edx', 'ebx'), only=lambda ra: 0x6dc35 <= ra < 0x6f484)
stub(0x7de82, ('eax', 'edx'), side=lambda m: m.w32(0x195b8c, script['amt']))
stub(0x8e3f7, ('eax', 'edx'), side=lambda m: m.w8(0x1a41f3, script['cnt']), only=lambda ra: ra == 0x6e6fa)
stub(0x63495, ('eax',), ret=lambda m: script['cre'])


def child(parent, size):
    return pw.child(parent, size)


def setup(n, s):
    """Build case n's world from the setup dict s (the same steps in
    tests/guildsvc.rs)."""
    pw.restore()
    world = e.u32(0x195ac4)
    po = child(world, 0x300)
    for k in range(4):
        e.w32(CONTAINERS + 4 * k, child(world, 0x10))
    e.w32(PLAYER_OBJECT, po)
    p = po + 0x47
    e.w32(PLAYER, p)
    e.write(p, fill(n * 16 + 1, 0x300))
    e.write(p + 0x16F, bytes(27 * 4))
    for k, v in enumerate(s['at']):
        e.write(p + 0x20 + 2 * k, (v & 0xFFFF).to_bytes(2, 'little'))
    for k, v in enumerate(s['sk']):
        e.write(p + 0x9D + 6 * k, v.to_bytes(2, 'little'))
    if 'b43' in s:
        e.write(p + 0x43, bytes([s['b43']]))
    for off, size, key in [(0x81, 1, 'lvl'), (0x74, 4, 'k74'), (0x1F3, 4, 'cur'), (0x7C, 2, 'f7c'), (0x7E, 2, 'f7e'),
                           (0x8D, 2, 'v8d'), (0x8F, 2, 'v8f'), (0x85, 4, 'gold'), (0x21F, 1, 'i21f'),
                           (0x222, 1, 'i222'), (0x89, 4, 'v89')]:
        e.write(p + off, (s[key] & ((1 << 8 * size) - 1)).to_bytes(size, 'little'))
    blocks = []
    for g, fid, rank, t, mask in s['mb']:
        o = child(po, 0xD)
        e.w8(o, 0xA)
        e.write(o + 0x15, (3).to_bytes(2, 'little'))
        b = o + 0x47
        e.w8(b, rank)
        e.w8(b + 2, g)
        e.write(b + 3, fid.to_bytes(2, 'little'))
        e.w32(b + 5, t)
        e.w32(b + 9, mask)
        blocks.append(b)
    for i, (rec, flags) in enumerate(s['d']):
        o = child(po, 0x40)
        e.w8(o, 0xB)
        e.write(o + 0x15, flags.to_bytes(2, 'little'))
        e.write(o + 0x47, fill(n * 16 + 8 + i, 0x40))
        e.w8(o + 0x47, rec)
    for what, amount, t in s['b']:
        o = child(po, 7)
        e.w8(o, 0x1E)
        e.w8(o + 0x47, what)
        e.w8(o + 0x48, amount)
        e.w32(o + 0x49, t)
    if s['book']:
        pw.item(po, 0x1B, 0)
    for kind in s['x']:
        q = child(world, 0x10)
        e.w8(q, kind)
        x = child(q, 0x10)
        e.w8(x, 9)
        if kind == 0xB:
            e.w8(x, 0xB)
    npc = child(world, 0x60)
    e.w8(npc + 0x26, s['n26'])
    e.write(npc + 0x47, s['svc'].to_bytes(2, 'little'))
    for a, size in PLAIN:
        e.write(a, bytes(size))
    e.write(SHOPR, fill(n * 16 + 4, 0x40))
    e.write(SHOPR + 0x12, s['fid'].to_bytes(2, 'little'))
    e.w32(SHOPR + 0x14, s['seed'])
    e.w8(SHOPR + 0x19, s['q'])
    e.w32(0x195a9c, SHOPR)
    recs = s['f']
    e.write(FT, fill(n * 16 + 5, 0x5C * max(len(recs), 1)))
    last = {}
    for i, (fid, rep, fl, ty, rg, pa, *en) in enumerate(recs):
        a = FT + 0x5C * i
        e.w8(a, ty)
        e.w8(a + 1, rg)
        e.write(a + 0x1D, (rep & 0xFFFF).to_bytes(2, 'little'))
        e.write(a + 0x21, fid.to_bytes(2, 'little'))
        e.write(a + 0x25, fl.to_bytes(2, 'little'))
        for k in range(3):
            e.w32(a + 0x44 + 4 * k, 0 if en[k] == 0xFF else FT + 0x5C * en[k])
        e.w32(a + 0x50, 0)
        e.w32(a + 0x54, 0)
        par = 0 if pa == 0xFF else FT + 0x5C * pa
        e.w32(a + 0x58, par)
        prev = last.get(par)
        if prev is not None:
            e.w32(prev + 0x50, a)
        elif par:
            e.w32(par + 0x54, a)
        last[par] = a
    e.w32(0x19672c, FT if recs else 0)
    e.write(BUFS, fill(n * 16 + 6, 0x400))
    e.write(BUFS + 4, s['fl4'].to_bytes(2, 'little'))
    e.w8(BUFS + 0x100, s['fl8'])
    e.w8(BUFS + 0x310, 0)
    e.w32(0x195bec, BUFS)
    e.w32(0x195bf8, BUFS + 0x100)
    e.w32(0x195aa4, BUFS + 0x200)
    e.w32(0x195bdc, BUFS + 0x300)
    e.w32(0x195bf4, s['clock'])
    e.w8(0x196268, s['rg'])
    e.w8(0x1a4a1d, s['asked'])
    e.w32(0x1788df, s['fac'])
    e.w8(0x19627b, s['clim'])
    e.w8(0x195e2a + e.u8(0x179d74 + s['clim']), s['cv'])
    e.write(0x1917e4, b'c:\\dagger\\arena2\\\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    e.write(0x18f092 + 0x50 * s['rg'], s['pf'].to_bytes(2, 'little'))
    e.write(SPELLS, fill(n * 16 + 7, 0x800))
    for k, c in enumerate(s['names']):
        e.w8(SPELLS + 0x59 * k + 0x2F, c)
    for k, eff in enumerate(s['eff']):
        e.write(SPELLS + 0x59 * (k // 3) + 2 * (k % 3), eff.to_bytes(2, 'little'))
        if k % 3 == 0:
            e.w8(SPELLS + 0x59 * (k // 3) + 7, 0)
    e.w32(0x195b04, SPELLS)
    e.w32(0x195d98, len(s['names']))
    e.w32(0x195c44, LIST)
    e.write(0x188a40, bytes(0x90))
    fid = s['fid'] if s['fid'] < 0x8000 else s['fid'] - 0x10000
    e.w32(0x19671c, next((FT + 0x5C * i for i, rec in enumerate(recs) if rec[0] == s['fid']), 0))
    e.w32(0x1a4a14, blocks[0] if blocks else 0)
    e.w32(0x195b50, npc)
    e.w8(CRE + 0x200, s['rw'])
    e.write(blessed(s['rw'], s['rg']), s['rv'].to_bytes(2, 'little'))
    e.w32(emu.RAND_SEED, s['rs'])
    return npc, fid


def blessed(what, region):
    """The word a blessing record names (guildsvc.rs blessed)."""
    p = e.u32(PLAYER)
    if what == 0xFF:
        return 0x18f08e + region * 0x50
    if what & 0x80 == 0:
        return p + what * 6 + 0x9D
    return p + (what & 0x7F) * 2 + 0x20


def digests():
    plain = fnv(b''.join(e.read(a, size) for a, size in PLAIN))
    return '%08x %s' % (plain, pw.digests())


def tok(s):
    out = []
    for k, v in s.items():
        if isinstance(v, list):
            if k in ('at', 'names', 'sk', 'eff'):
                out.append('%s=%s' % (k, '.'.join('%x' % (x & 0xFFFF) for x in v) or '-'))
            else:
                for item in v:
                    out.append('%s=%s' % (k, '.'.join('%x' % (x & 0xFFFFFFFF) for x in item) if isinstance(item, tuple) else '%x' % item))
        else:
            out.append('%s=%x' % (k, v & 0xFFFFFFFF))
    return ' '.join(out)


def make(n, op):
    s = {}
    gid = r.choice(GUILD_IDS + [r.randrange(0x200)])
    s['fid'] = gid
    s['seed'] = r.getrandbits(32)
    s['q'] = r.randrange(1, 21)
    recs = []
    # the hall's faction, sometimes under a top faction (the summoners
    # climb to the top and down to its first child)
    top = r.random() < (0.7 if op == 'm' else 0.4)
    if top:
        recs.append((r.choice(GUILD_IDS + [0x1A3, 0x99]), r.randrange(-100, 101), 0, r.choice([0, 8, 2]),
                     r.randrange(62), 0xFF, 0xFF, 0xFF, 0xFF))
    recs.append((gid, r.choice([r.randrange(-100, 101), -1, 0, 50, 100, 100, 85, r.randrange(101), r.randrange(101)]), 0, r.choice([0, 2, 8]), r.randrange(62),
                 0 if top else 0xFF, 0xFF, 0xFF, 0xFF))
    own = BY_GUILD.get(guild_byte(gid), BY_GUILD[0x44] if 0x198 <= gid <= 0x1A1 else [])
    svc = r.choice(own) if own and r.random() < 0.75 else r.choice(SERVICES + [r.randrange(0x400)])
    if r.random() < (0.8 if op == 'm' else 0.3):  # the person's service word as a faction too
        recs.append((svc, r.randrange(-100, 101), 0, 0, r.randrange(62), r.choice([0xFF, 0]), 0xFF, 0xFF, 0xFF))
    daedra = list(range(1, 17))
    r.shuffle(daedra)
    base = len(recs)
    for d in daedra[:r.choice([0, 4, 16, 16])] + ([9] if r.random() < 0.5 else []):
        recs.append((d, r.randrange(-100, 101), r.choice([0, 0x40, 0x41, 0x2000]), 0, r.randrange(62), 0xFF,
                     0xFF, 0xFF, 0xFF))
    # enemies for the hall's faction among the daedra
    if len(recs) > base and r.random() < 0.6:
        i = 1 if top else 0
        en = [r.choice([0xFF, r.randrange(base, len(recs))]) for _ in range(3)]
        recs[i] = recs[i][:6] + tuple(en)
    s['f'] = recs
    s['clock'] = r.choice([r.getrandbits(32), r.randrange(0x7E900 * 3), r.randrange(0x7E900)])
    nmb = r.choice([0, 1, 1, 1, 1, 1, 2])
    mbs = []
    for k in range(nmb):
        g = guild_byte(gid) if k == 0 and r.random() < 0.8 else r.choice(GUILD_BYTES + [0x40, 0x80, 0xC0])
        fid = gid if k == 0 and r.random() < 0.85 else r.randrange(0x200)
        mbs.append((g, fid, r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 9, 9, r.randrange(256)]),
                    r.choice([0, r.getrandbits(32), (s['clock'] - r.randrange(0x9D80)) & 0xFFFFFFFF,
                              (s['clock'] - 0x9D80 - r.choice([0, 1])) & 0xFFFFFFFF,
                              (s['clock'] - r.randrange(0x9D80)) & 0xFFFFFFFF]),
                    r.choice([0, 0x3FF, r.getrandbits(32)])))
    s['mb'] = mbs
    s['d'] = [(r.choice([1, 50, 99, 100, 0x65, r.randrange(256)]), r.choice([0, 0x8000, 3])) for _ in range(r.choice([0, 0, 1, 3]))]
    s['b'] = [(r.choice([0xFF, 0x85, 0x0E, 0x81, r.randrange(256)]), r.randrange(30), r.getrandbits(32))
              for _ in range(r.choice([0, 0, 1, 2]))]
    s['book'] = r.random() < 0.7
    s['x'] = [r.choice([1, 3, 0x26, 2, 0xB, 0]) for _ in range(r.choice([0, 0, 2, 4]))]
    s['n26'] = r.choice([0, 0, 0, 1])
    s['svc'] = svc
    s['at'] = [r.choice([r.randrange(0, 101), 50]) for _ in range(16)]
    s['sk'] = r.choice([[r.randrange(101) for _ in range(35)], [r.randrange(101) for _ in range(35)],
                        [r.randrange(30) for _ in range(35)], [r.randrange(60, 101) for _ in range(35)]])
    s['lvl'] = r.randrange(1, 30)
    s['k74'] = r.choice([0, 0, r.getrandbits(32)])
    s['cur'] = r.choice([0, 0, 1])
    s['f7c'] = r.randrange(200)
    s['f7e'] = r.randrange(200)
    s['v8d'] = r.randrange(200)
    s['v8f'] = r.choice([r.randrange(200), 100])
    s['gold'] = r.choice([0, 50, 1000, 100000, 300000, 300000, 300000, r.getrandbits(31)])
    s['i21f'] = r.choice([0, 5, 100])
    s['i222'] = r.choice([0, 5, 100])
    s['v89'] = r.getrandbits(32)
    s['fl4'] = r.choice([0, 8, 0xFFFF])
    s['fl8'] = r.choice([0, 4])
    s['rg'] = r.randrange(62)
    s['pf'] = r.choice([1000, 1000, 800, 1300, 0])
    s['asked'] = r.choice([0, 0, 0, 1, 0xFF])
    s['fac'] = r.choice([0x100, 0x80, 0xE6, r.randrange(0x200)])
    s['clim'] = r.randrange(0xE0)
    # the climate's value (195E2A, by kind; filled at run time in the game)
    s['cv'] = r.choice([0, 4, 6])
    names = [r.choice([0, ord('!'), ord('A'), ord('A')]) for _ in range(r.randrange(1, 12))]
    names[r.randrange(len(names))] = ord('B')
    s['names'] = names
    # effects (type, subtype) the cost formulas take: kinds 1..7
    eff = []
    for _ in names:
        for j in range(3):
            if j and r.random() < 0.5:
                eff.append(0xFFFF)
            else:
                eff.append(r.choice(SPELL_TYPES) | (r.choice([0xFF, 0, 1, 2]) << 8))
    s['eff'] = eff
    s['choice'] = r.choice([0, 1, 2, 2, 2, 2, 2, 2, 2, 3, 0xFFFFFFFF])
    s['img'] = r.choice([0, 0x97979797, 0x305000])
    s['ans'] = r.choice([0, 1, 1, 1, 2])
    s['amt'] = r.choice([0, 1, 100, 1000, 0xFFFFFFFF, r.randrange(5000)])
    s['cnt'] = r.choice([0, 1, 3])
    s['cre'] = r.choice([0, CRE])
    s['rs'] = r.getrandbits(32)
    s['rw'] = r.choice([0xFF, r.randrange(0x23), 0x80 | r.randrange(8)])
    s['ramt'] = r.choice([8, 10, 14, 19, r.randrange(256)])
    s['rv'] = r.choice([101 - s['ramt'], 100 - s['ramt'], 102 - s['ramt'], r.randrange(0x10000)]) & 0xFFFF
    aim(n, op, s)
    return s


# what the aimed cases need from the game's tables
PICTURES = [e.u16(0x1872b7 + 2 * k) for k in range(0x5C)]
LETTER8 = [d for d in range(1, 17) if d != 4 and e.u8(0x1850d4 + e.u8(0x179e94 + d)) == ord('8')]
DAY = {d: e.u16(0x179e60 + 2 * (d - 1)) for d in range(1, 17)}
# (faction id, service, least rank) of the rank-gated services
GATED = [(0x6C, 0x348, 3), (0x6C, 0x349, 1), (0x6C, 0x34A, 7), (0x6C, 0x34B, 5), (0x28, 0x3E, 8), (0x28, 0x41, 3),
         (0x28, 0x42, 6), (0x28, 0x322, 5), (0x2A, 0x325, 2), (0x2A, 0x326, 4),
         (0x15, 0x1C5, 1), (0x15, 0x1C6, 4), (0x15, 0x1C7, 4), (0x15, 0x1C8, 7),
         (0x16, 0x1CE, 1), (0x16, 0x1CF, 6), (0x16, 0x1D0, 8), (0x18, 0x1D4, 2), (0x18, 0x1D5, 5), (0x18, 0x1D6, 7),
         (0x1A, 0x1D9, 4), (0x1A, 0x1DA, 5), (0x1A, 0x1DB, 7), (0x1B, 0x1E0, 3), (0x1B, 0x1E1, 5), (0x1B, 0x1E2, 6),
         (0x1D, 0x1E5, 1), (0x1D, 0x1E7, 5), (0x1D, 0x1E8, 7), (0x21, 0x1EA, 2), (0x21, 0x1EB, 5), (0x21, 0x1EC, 7),
         (0x23, 0x1F0, 3), (0x23, 0x1F1, 6), (0x23, 0x1F2, 7), (0x198, 0x350, 9),
         # ungated, at the ranks that tell: the members' quests, armour
         # past rank 15 and at level 10, the temple that heals from rank 0
         (0x29, 0x353, 9), (0x198, 0x34D, 0x15), (0x198, 0x34D, 11), (0x21, 0x1EA, 1),
         # a temple's quests (by its letter)
         (0x15, 0xF0, 1), (0x16, 0xF0, 1), (0x1D, 0xF0, 1), (0x23, 0xF0, 1)]
AIMED = __import__('itertools').count()
FORCE = [None]  # aim block 2's scenario (see there)


def first_rand(seed):
    return ((seed * 0x41C64E6D + 0x3039) & 0xFFFFFFFF) >> 16 & 0x7FFF


def daedra_rec(d, rp, fl):
    return (d, rp, fl, 0, r.randrange(62), 0xFF, 0xFF, 0xFF, 0xFF)


def aim(n, op, s):
    """Point some cases at the boundaries the random ones rarely reach."""
    clock = s['clock']
    if op == 'g':
        s['choice'] = 2
        s['n26'] = 0
        s['img'] = 0
        kind = r.random()
        if FORCE[0] == '321':
            kind = 0.81  # replaced below
        elif FORCE[0] == 'given':
            kind = 0.65
        hall_rep = None
        if kind < 0.6:
            # each gate in turn, just below and at its rank
            k = next(AIMED)
            fid, svc, least = GATED[k // 2 % len(GATED)]
            rank = least - 1 + k % 2
            s['mb'] = [(guild_byte(fid), fid, rank, (clock - r.randrange(0x9D80)) & 0xFFFFFFFF, r.choice([0, 0x3FF]))]
        elif kind < 0.7:  # guild 3: promoted to rank 7 or 8 (an item at 8), or expelled
            fid, svc = 0x2A, 0x325
            s['choice'] = 3
            old = (clock - 0x9D81 - r.randrange(1000)) & 0xFFFFFFFF
            s['mb'] = [(3, 0x2A, r.choice([5, 6]), old, 0)]
            s['sk'] = [r.randrange(90, 101) for _ in range(35)]
            hall_rep = r.choice([70, 80, 80, -10])
        elif kind < 0.75:  # promoted in guild 0 (an item), then identify
            fid, svc = 0x6C, 0x349
            s['mb'] = [(0, 0x6C, r.choice([1, 2]), (clock - 0x9D81 - r.randrange(1000)) & 0xFFFFFFFF, 0)]
            s['sk'] = [r.randrange(80, 101) for _ in range(35)]
        elif kind < 0.8:  # the Mages Guild's quests for non-members
            fid, svc = 0x28, 0x3F
            s['mb'] = []
        elif kind < 0.9:  # joining the last order
            fid, svc = 0x1A1, r.choice([0x34D, 0x34E, 0x350])
            s['mb'] = []
            s['choice'] = 0
            s['asked'] = 0
            s['ans'] = 1
            s['sk'] = [r.randrange(40, 101) for _ in range(35)]
        else:  # the picture table's last entry
            fid, svc = r.choice(GUILD_IDS), PICTURES[0x5B]
            s['choice'] = r.choice([1, 3])
        if FORCE[0] == '321':
            # the Mages Guild's identify-in-the-basket service (321h), a
            # non-member's 'other' path: the window over the basket (4, 8)
            fid, svc = 0x28, 0x321
            s['mb'] = []
            s['choice'] = 2
        if FORCE[0] == 'given':
            # promoted in guild 3 (to rank 7 or 8: an item at 8, given into
            # the basket), then a guild-3 service that leaves the basket
            # alone, so the basket is offered on leaving (0, 6)
            s['choice'] = 2
            svc = r.choice([0x325, 0x326])
        s['fid'] = fid
        s['svc'] = svc
        if hall_rep is None:
            hall_rep = r.choice([50, 100, 85]) if svc != 0x349 else 100
        s['f'] = [(fid, hall_rep, 0, 0, r.randrange(62), 0xFF, 0xFF, 0xFF, 0xFF)] + s['f'][2:]
        s['gold'] = 300000
        s['ans'] = 1 if s['choice'] else s['ans']
    elif op == 's' and r.random() < 0.5:  # refusals to join: skills, standing
        s['mb'] = []
        s['asked'] = 0
        s['sk'] = [r.randrange(25) for _ in range(35)]
        if r.random() < 0.5:
            s['f'][0] = (s['f'][0][0], -5) + s['f'][0][2:]
        s['join'] = 1
    elif op == 'n' and r.random() < 0.6:  # a donation whose odds the reputation halves
        i = next(k for k, f in enumerate(s['f']) if f[0] == s['fid'])
        s['f'][i] = (s['fid'], r.choice([0, 1, -1])) + s['f'][i][2:]
        s['amt'] = r.randrange(20, 45)
        s['gold'] = 300000
    elif op == 'k':  # an order of another region, ranks 3 and 4
        oid = r.choice([0x170, 0x198, 0x19A])
        reg = (s['rg'] + 1) % 62
        s['f'] = s['f'] + [(oid, 0, 0, 0, reg, 0xFF, 0xFF, 0xFF, 0xFF)]
        s['mb'] = [(0x44, oid, r.choice([3, 4]), 0, 0)]
    elif op == 'm' and r.random() < 0.15:  # a coven under faction 1A3h: daedra 4
        svc = 0x300 + r.randrange(0x40)
        s['svc'] = svc
        s['f'] = [(0x99, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF), (0x1A3, 50, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF),
                  (svc, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF), daedra_rec(4, 100, 0), daedra_rec(9, 100, 0)]
        s['gold'] = 300000
        s['ans'] = 1
    elif op == 'p':
        if r.random() < 0.6:
            for _ in range(400):
                c = r.randrange(360) * 0x5A0 + r.randrange(0x5A0) + r.randrange(3) * 0x7E900
                if e.call(0x4a98c, eax=c, edx=s['rg']) == 0x26:
                    s['clock'] = c
                    break
    elif op == 'x':
        s['b'] = [(w, a, r.choice([clock, clock - 1, clock + 1, t]) & 0xFFFFFFFF) for w, a, t in s['b']] or \
            [(0x85, 10, r.choice([clock, clock - 1]) & 0xFFFFFFFF)]
    elif op == 'm' and r.random() < 0.7:
        if LETTER8 and r.random() < 0.4:
            d = r.choice(LETTER8)
            s['fl8'] = 0
        else:
            d = r.choice([x for x in range(1, 17) if x != 4])
        s['clock'] = (DAY[d] * 0x5A0 + r.randrange(0x5A0) + r.randrange(3) * 0x7E900) & 0xFFFFFFFF
        want = r.choice(['six', 'day', 'any'])
        if want == 'six':
            s['cv'] = 6
            # Hircine's roll (the first rand() on this path) at its odds
            hit = r.choice([15, 16, 14])
            while first_rand(s['rs']) % 101 != hit:
                s['rs'] = r.getrandbits(32)
        elif want == 'day' and e.u8(0x179e7f + d) != ord('d'):
            s['cv'] = e.u8(0x179e7f + d)
        svc = 0x300 + r.randrange(0x40)
        s['svc'] = svc
        s['f'] = [(0x28, r.randrange(-100, 101), 0, 0, r.randrange(62), 0xFF, 0xFF, 0xFF, 0xFF),
                  (svc, 0, 0, 0, 0, 0, 0xFF, 0xFF, 0xFF),
                  daedra_rec(d, r.randrange(-100, 101), r.choice([0, 0x40])),
                  daedra_rec(9, r.randrange(-100, 101), r.choice([0, 0x40]))]
        s['gold'] = 300000
        s['ans'] = 1
        if want != 'six':
            # the summoning roll (the second rand()) at the chance or one over
            day = e.u8(0x179e7f + d)
            chance = 0x1E + s['f'][2][1] + (0x1E if day == ord('d') or s['cv'] == day else 0)
            hit = min(max(chance + r.choice([0, 1]), 1), 100)
            for _ in range(100000):
                a = (s['rs'] * 0x41C64E6D + 0x3039) & 0xFFFFFFFF
                b = (a * 0x41C64E6D + 0x3039) & 0xFFFFFFFF
                if ((a >> 16) & 0x7FFF) % 101 > 15 and 1 + ((b >> 16) & 0x7FFF) % 100 == hit:
                    break
                s['rs'] = r.getrandbits(32)


def guild_byte(fid):
    g = {0x6C: 0, 0x28: 1, 0x29: 2, 0x2A: 3, 0x15: 0x8E, 0x52: 0x8E, 0x16: 0x8F, 0x54: 0x8F, 0x18: 0x90,
         0x1C: 0x90, 0x1A: 0x91, 0x5C: 0x91, 0x1B: 0x92, 0x5E: 0x92, 0x1D: 0x93, 0x62: 0x93, 0x21: 0x94,
         0x6A: 0x94, 0x23: 0x95, 0x24: 0x95, 0x170: 0x44}.get(fid)
    if g is None:
        g = 0x45 + (fid - 0x198) if 0x198 <= fid <= 0x1A1 else 0x8E
    return g


# a guild skill of 100h and up meets no byte in 7000C's threshold scans
# (186F08/186F12): the scan walks to the top of memory and faults there,
# ~30M bytes (about 200M instructions) on - a finite run, compared as a
# fault line. Every other case ends far below this.
BUDGET = 250_000_000
OPS = 'ddddddgggggggsssoooommmmmmmmmmmmmmccbbhnnxxkpprr'
SCRIPT = ('choice', 'img', 'ans', 'amt', 'cnt', 'cre')
def case(n, op, b43=None):
    s = make(n, op)
    if b43 is not None:
        # the item window 922F6 opens only for a player whose +43h is at
        # most 8 (the fill makes it larger nearly always)
        s['b43'] = b43
    for k in SCRIPT:
        script[k] = s[k]
    npc, fid = setup(n, s)
    if op == 'o' and r.random() < 0.7:
        j = next(i for i, c in enumerate(s['names']) if c == ord('B'))
        rec = SPELLS + 0x59 * j
        q = s['q']
        targets = {0x60, 0xC0, 0x5F, 0x61} | ({q * 5 + 26, q * 5 + 25} if q * 5 + 26 <= 0x5F else set())
        for _ in range(300):
            trial = [r.choice(SPELL_TYPES) | (r.choice([0xFF, 0, 1, 2]) << 8)] + \
                [r.choice([0xFFFF, r.choice(SPELL_TYPES) | (r.choice([0xFF, 0, 1, 2]) << 8)]) for _ in range(2)]
            for k in range(3):
                e.write(rec + 2 * k, trial[k].to_bytes(2, 'little'))
            if e.call(0x3a0c0, eax=rec, edx=e.u32(PLAYER)) in targets:
                s['eff'][3 * j:3 * j + 3] = trial
                break
        npc, fid = setup(n, s)
    gd = guild_byte(s['fid'])
    arg = r.choice([gd, gd, gd, r.choice(GUILD_BYTES)]) if op == 's' else (s['ramt'] if op == 'r' else 0)
    join = s.get('join', r.choice([0, 1])) if op == 's' else 0
    calls.clear()
    try:
        if op in 'dg':
            res = e.call(0x6dc35, eax=npc, budget=BUDGET)
        elif op == 'p':
            res = e.call(0x6f673, budget=BUDGET)
        elif op == 'r':
            res = e.call(0x70b9c, eax=CRE + 0x200, edx=arg, budget=BUDGET)
        elif op == 's':
            res = e.call(0x6d91a, eax=arg, edx=join, budget=BUDGET)
        elif op == 'o':
            res = e.call(0x6fdbe, budget=BUDGET)
        elif op == 'm':
            res = e.call(0x202c5, eax=npc, budget=BUDGET)
        elif op == 'c':
            res = e.call(0x70755, budget=BUDGET)
        elif op == 'b':
            res = e.call(0x70887, budget=BUDGET)
        elif op == 'h':
            res = e.call(0x71518, budget=BUDGET)
        elif op == 'n':
            res = e.call(0x70d48, budget=BUDGET)
        elif op == 'x':
            res = e.call(0x70a8e, budget=BUDGET)
        else:
            res = e.call(0x71331, budget=BUDGET)
        res = '%x' % res if op in 'okr' else '-'
        out = digests()
    except emu.Fault as x:
        print("fault", op, n, x, file=sys.stderr)
        # compared like an ok line up to the faulting access (HARNESS.md):
        # the calls made before it and the state at it
        res, out = 'fault', digests()
    except emu.Hang:
        # recorded, never dropped (HARNESS.md: classify it with HANGPROBE=1)
        print("hang", op, n, file=sys.stderr)
        res, out = 'hang', '-'
    print('%s %d %x %x | %s | %s | %s %s' % (op, n, arg, join, tok(s), ' ; '.join(calls) or '-', res, out))


for n in range(count):
    case(n, r.choice(OPS))
# aim block 1 (its own stream): the ops that reach the item window 922F6
# (sell 'd', the guild's goods 'g', a service 'p'), the player's +43h at
# most 8 so it opens (or 9 / FFh, just past)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 300):
    case(n, r.choice('dddgggpppppp'), r.choice(list(range(9)) * 3 + [9, 0xff]))
# aim block 2 (its own stream): the two windows block 1 never opens - the
# Mages Guild's service 321h (basket window 4, 8) and the basket offered
# on leaving after a promotion gave a guild item (window 0, 6) - with the
# player's +43h at most 8 so the window opens
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(count + 300, count + 300 + 160):
    FORCE[0] = r.choice(['321', 'given'])
    case(n, 'g', r.choice(list(range(9))))
FORCE[0] = None
