"""tamriel.c's time passing: 4AC01 (pass N minutes) and 4AB52 (real time
drives the clock) with every routine outside it stubbed and recorded;
4B0C3, 3522C's weather roll, the world's update 19676 (with its rumour
calls 1CF3E/1D113/1D176/1D8AD stubbed) and the dice run for real
(tests/time.rs).

Line: kind case | overrides | calls (count, digest of the joined log) |
digests of DGROUP, the player buffers and the faction tree, seed | the
faction tree's spec (harness/factree.py; '-' for none).
A scripted stub call (by index) sets the death flag [195D7C] = -1."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402

PLAYER_OBJ, PLAYER_REC, CRE = 0x300000, 0x301000, 0x302000
SIZE = 0x400
# callee -> registers it takes (as the port passes them)
STUBS = {0x8a9a3: ('eax', 'edx'), 0x1fff1: (), 0x278e4: (), 0x28940: (), 0x9d986: ('eax',),
         0x5a72f: ('eax',), 0x7cba1: ('eax',), 0x3ec2a: ('eax', 'edx'), 0x58e15: ('eax', 'edx'), 0x728d2: (),
         0x72360: (), 0x34f3f: (), 0x4b9a1: (), 0x4bae2: (), 0x4ba0f: (), 0x70a8e: (),
         0x26565: ('eax', 'edx'), 0x676a4: (), 0x8b3ea: (),
         0x1d113: (), 0x1d176: (), 0x1d8ad: ()}

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
log = []
script = {'die': -1, 'region': 0}


def stub(addr, regs):
    def fn(m):
        parts = ['%x' % addr] + ['%x' % m.reg(x) for x in regs]
        if addr == 0x1fff1:
            m.set_reg('eax', script['region'])
        if len(log) == script['die']:
            m.w32(0x195d7c, 0xFFFFFFFF)
        log.append(' '.join(parts))
    e.stub(addr, fn)


for a, regs in STUBS.items():
    stub(a, regs)


def rumour(m):
    """1CF3E (ret 4): the text id is its stack argument."""
    if len(log) == script['die']:
        m.w32(0x195d7c, 0xFFFFFFFF)
    log.append('1cf3e %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
    m.pop_args = 4


e.stub(0x1cf3e, rumour)


def pick(m):
    """4C274 (ret 4): the level is its stack argument."""
    if len(log) == script['die']:
        m.w32(0x195d7c, 0xFFFFFFFF)
    log.append('4c274 %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
    m.set_reg('eax', 0)
    m.pop_args = 4


e.stub(0x4c274, pick)
KID = CRE + 0x300
image = e.read(0x170000, 0x46000)
PERIODS = [1440, 0x2760, 0xd5c0, 0x27600, 0x1d880, 43200, 518400]

for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 1500):
    e.write(0x170000, image)
    for k, a in enumerate((PLAYER_OBJ, PLAYER_REC, CRE)):
        e.write(a, fill(n * 4 + k, SIZE))
    kind = r.choice(['pass'] * 4 + ['real'])
    p = r.choice(PERIODS)
    clock = r.choice([r.randrange(0, 518400 * 300), (r.randrange(1, 900) * p - r.randrange(0, 3)) & 0xFFFFFFFF,
                      (r.randrange(1, 900) * p - r.randrange(0, 3)) & 0xFFFFFFFF,
                      r.getrandbits(32), 0x7FFFFF00 + r.randrange(0x200)])
    # mostly short spans (every minute runs ~12 stubs): the clock starts
    # just before period boundaries to reach the day/week/month branches
    minutes = r.choice([0, 1, 2, 3, 5, 10, 59, 60, 61, r.randrange(0, 40), r.randrange(0, 40),
                        r.choice([1439, 1440, 1441, r.randrange(0, 1600)]) if r.random() < 0.15 else 7,
                        r.choice([200001, 0xFFFFFFFF])])  # (200000 itself runs 200000 minutes)
    noplayer = r.choice([0, 0, 0, 1])
    flag5 = r.choice([0, 1])
    travel = r.choice([0, 0, 1])
    ncre = r.choice([0, 0, 1, 3])
    cres = [r.choice([CRE + 0x40 * i, 0x96969696]) for i in range(ncre)]
    region = r.randrange(0, 62)
    rep = r.choice([0, -10, -11, -50, 30, r.randrange(-100, 101)]) & 0xFFFF
    rflags = r.choice([0, 1, 2, 3])
    mode = r.choice([0, 0, 0, 0x15])
    seed = r.getrandbits(32)
    script['die'] = r.choice([-1, -1, -1, r.randrange(0, 40)])
    script['region'] = r.randrange(0, 8)
    ticks = r.getrandbits(32)
    last = (ticks - r.choice([0, 1, 89, 90, 91, 180, 900, r.randrange(0, 20000)])) & 0xFFFFFFFF
    f8 = r.choice([0, 0x40, r.randrange(256)])
    f9 = r.choice([0, 0x10, r.randrange(256)])
    run = r.choice([0, 1, 1])
    pflags = r.choice([0, 0x200, 0x400, r.randrange(0x10000)])
    # the werebeast/vampire schedule and the guards run for real: the
    # player's first child (0 none, 1 a lycanthropy or disease, 2 the
    # filled pointer), the state byte, the equipment cleared, the reason
    # the guards come (never bit 1: making guards is tests/guards.rs's)
    kid = r.choice([0, 0, 1, 1, 2])
    kidrec = r.choice([0x65, 0x66, 0x10])
    state = r.choice([0, 1, 8, 8, 9, 10, r.randrange(256)])
    bare = r.choice([1, 1, 1, 0])
    reason = r.choice([0, 0, 1])
    over = [clock, minutes, noplayer, flag5, travel, region, rep, rflags, mode, seed, script['die'] & 0xFFFFFFFF,
            script['region'], ticks, last, f8, f9, run, pflags, kid, kidrec, state, bare, reason, len(cres)] + cres
    e.w32(0x195bf4, clock)
    e.w8(0x1962a4, noplayer)
    e.w8(0x1962a5, flag5)
    e.w32(0x1aa698, travel)
    e.w32(0x195b14, len(cres))
    for i, c in enumerate(cres):
        e.w32(0x190504 + 4 * i, c)
    e.w32(0x195aa0, PLAYER_OBJ)
    e.w32(0x195be0, PLAYER_REC)
    e.w8(0x196268, region)
    e.w16(0x18f08c + 0x50 * region + 2, rep)
    e.w8(0x18f08c + 0x50 * region + 1, rflags)
    e.w8(0x196274, mode)
    e.w32(emu.RAND_SEED, seed)
    e.w32(0x46c, ticks)
    e.w32(0x195c40, last)
    e.w8(0x1940d8, f8)
    e.w8(0x1940d9, f9)
    e.w8(0x187ca8, run)
    e.w16(PLAYER_REC + 0x40, pflags)
    if kid == 0:
        e.w32(PLAYER_OBJ + 0x3F, 0)
    elif kid == 1:
        e.w32(PLAYER_OBJ + 0x3F, KID)
        e.w8(KID, 0xB)
        e.w32(KID + 0x37, 0)
        e.w8(KID + 0x47, kidrec)
    e.w8(PLAYER_REC + 0x43, state)
    if bare:
        e.write(PLAYER_REC + 0x16F, bytes(4 * 0x1B))
    e.w8(0x19627f, reason)
    spec = factree.random_spec(r) if r.random() < 0.35 else ''
    factree.build(e, spec)
    log.clear()
    res = 'ok'
    try:
        if kind == 'pass':
            e.call(0x4ab2f, eax=minutes, budget=200_000_000)
        else:
            e.call(0x4ab52, budget=200_000_000)
    except (emu.Fault, emu.Hang):
        res = 'fault'
    joined = '\n'.join(log).encode()
    ds = ' '.join('%08x' % fnv(e.read(a, z)) for a, z in
                  ((0x170000, 0x46000), (PLAYER_OBJ, SIZE), (PLAYER_REC, SIZE), (CRE, SIZE),
                   (factree.BASE, factree.SIZE * factree.MAX)))
    print('%s %d | %s | %s %d %08x | %s %x | %s' % (kind, n, ' '.join('%x' % x for x in over), res, len(log),
                                                     fnv(joined), ds, e.u32(emu.RAND_SEED), spec or '-'))
