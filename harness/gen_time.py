"""tamriel.c's time passing: 4AC01 (pass N minutes) and 4AB52 (real time
drives the clock) with every routine outside it stubbed and recorded;
4B0C3, 3522C's weather roll, the climate's terrain kind 1FFF1, the
world's update 19676 with its rumours (1CF3E/1D113/1D176/1D8AD: RUMOR.DAT
in the session's DOS, TEXT.RSC read), a blessing ending 70A8E and the
dice run for real
(tests/time.rs). The session is a pool world (harness/poolworld.py,
restored each case): an ending blessing is a real pool object, deleted.

Line: kind case | overrides | calls (count, digest of the joined log) |
digests of the player buffers and the faction tree, seed, then the pool
world's (DGROUP, arena, arena top) and the files written (RUMOR.DAT) |
the faction tree's spec
(harness/factree.py; '-' for none).
A scripted stub call (by index) sets the death flag [195D7C] = -1.
The result is ok, fault, exit (the fatal box) or unported (a rumour's
text met a %code the port lacks: the test skips the line's state)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import factree  # noqa: E402
from poolworld import PoolWorld  # noqa: E402
from fill import fill, fnv  # noqa: E402
from timestubs import STUBS  # noqa: E402  (callee -> registers it takes)

PLAYER_OBJ, PLAYER_REC, CRE = 0x300000, 0x301000, 0x302000
SIZE = 0x400

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
log = []
script = {'die': -1}


def stub(addr, regs):
    def fn(m):
        parts = ['%x' % addr] + ['%x' % m.reg(x) for x in regs]
        if len(log) == script['die']:
            m.w32(0x195d7c, 0xFFFFFFFF)
        log.append(' '.join(parts))
    e.stub(addr, fn)


for a, regs in STUBS.items():
    # 342E3 (a building's keeper) runs for real, as time.rs's text adapter
    # calls it: the keeper block reaches it (no random case does)
    if a != 0x342e3:
        stub(a, regs)


e.fatal_box('50069', log)
PORTED = set(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src',
                               'text_ported.txt')).read().split())
hit = [0]


def dispatch(uc, a, size, _):
    """The expander's handler dispatch (as gen_rumour.py): a code the
    port lacks marks the case."""
    if '%x' % e.u32(e.reg('eax') + 5) not in PORTED:
        hit[0] = 1


e.uc.hook_add(emu.UC_HOOK_CODE, dispatch, begin=0x46625, end=0x46625)


def pick(m):
    """4C274 (ret 4): the level is its stack argument."""
    if len(log) == script['die']:
        m.w32(0x195d7c, 0xFFFFFFFF)
    log.append('4c274 %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
    m.set_reg('eax', 0)
    m.pop_args = 4


e.stub(0x4c274, pick)
KID = CRE + 0x300
KEEP = 0x303000  # the keeper block's building record, quest list and person
RSC_DIR = 0x320000  # TEXT.RSC's directory, for the keeper block
PERIODS = [1440, 0x2760, 0xd5c0, 0x27600, 0x1d880, 43200, 518400]

def case(n, r, keeper=False):
    """One case from stream r (keeper: the aimed block's extra state)."""
    pw.restore()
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
    # aimed: the clock just before a full world update (every 0xD5C0), rumours kept
    # ([1962A5]) and a faction tree, so the update writes RUMOR.DAT
    aimed = r.random() < 0.15 or keeper
    if aimed:
        kind = 'pass'
        clock = (r.randrange(1, 2000) * 0xd5c0 - r.randrange(0, 3)) & 0xFFFFFFFF
        minutes = r.randrange(3, 8)
        flag5 = 1
    travel = r.choice([0, 0, 1])
    ncre = r.choice([0, 0, 1, 3])
    cres = [r.choice([CRE + 0x40 * i, 0x96969696]) for i in range(ncre)]
    region = r.randrange(0, 62)
    rep = r.choice([0, -10, -11, -50, 30, r.randrange(-100, 101)]) & 0xFFFF
    rflags = r.choice([0, 1, 2, 3])
    mode = r.choice([0, 0, 0, 0x15])
    seed = r.getrandbits(32)
    script['die'] = r.choice([-1, -1, -1, r.randrange(0, 40)])
    # the climate whose terrain kind 1FFF1 gives the weather roll
    climate = r.choice([r.randrange(0xDF, 0xE8), r.randrange(256)])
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
    # a blessing (kind 1Eh) ends at 70A8E once its time (+49h) is past:
    # 0 none, 1 the first child, 2 after the lycanthropy child; its word
    # (+47h: FFh a region's luck, else the player's record), amount
    # (+48h), region (+4Dh) and time near the clock after the passing
    bless = r.choice([0, 0, 1, 2]) if kid != 2 else 0
    what = r.choice([0xFF, 0xFF, r.randrange(0, 0x30), 0x80 | r.randrange(0, 0x20)])
    amount = r.randrange(256)
    breg = r.choice([region, r.randrange(0, 62)])
    end = (clock + (1 if minutes > 200000 else minutes)) & 0xFFFFFFFF
    expiry = r.choice([end - 1, end, end + 1, end - r.randrange(2, 5000), r.getrandbits(32)]) & 0xFFFFFFFF
    over = [clock, minutes, noplayer, flag5, travel, region, rep, rflags, mode, seed, script['die'] & 0xFFFFFFFF,
            climate, ticks, last, f8, f9, run, pflags, kid, kidrec, state, bare, reason, bless, what, amount, breg, expiry,
            len(cres)] + cres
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
    e.w8(0x19627b, climate)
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
    if bless:
        # a real pool object (8DCE3 under the player), relinked below
        e.w32(PLAYER_OBJ + 0x3F, 0)
        BLS = pw.child(PLAYER_OBJ, 0x10)
        if bless == 1:
            e.w32(PLAYER_OBJ + 0x3F, BLS)
            e.w32(BLS + 0x3B, 0)
        else:
            e.w32(PLAYER_OBJ + 0x3F, KID)
            e.w8(KID, 0xB)
            e.w8(KID + 0x47, kidrec)
            e.w32(KID + 0x37, BLS)
            e.w32(BLS + 0x3B, KID)
        e.w8(BLS, 0x1E)
        e.w32(BLS + 0x33, 0)
        e.w32(BLS + 0x37, 0)
        e.w32(BLS + 0x43, PLAYER_OBJ)
        e.w8(BLS + 0x47, what)
        e.w8(BLS + 0x48, amount)
        e.w32(BLS + 0x49, expiry)
        e.w8(BLS + 0x4D, breg)
    e.w8(PLAYER_REC + 0x43, state)
    if bare:
        e.write(PLAYER_REC + 0x16F, bytes(4 * 0x1B))
    e.w8(0x19627f, reason)
    spec = factree.random_spec(r) if aimed or r.random() < 0.35 else ''
    if keeper:
        # ten regional factions (type 7) of power 0 and the two 'royal' ones
        # (ids 2Ah, 6Ch) at 30000: each region's turn (kind 2) says the crime
        # rumour 582h, whose second form is %n
        regs = r.sample(range(62), 10)
        nodes = ['7.%x.0.ffff.0.0.%x.%x' % (g, 0x100 + i, r.getrandbits(16)) for i, g in enumerate(regs)]
        nodes += ['1.ff.0.ffff.0.7530.%x.%x' % (fid, r.getrandbits(16)) for fid in (0x2A, 0x6C)]
        spec = ';'.join(nodes)
    factree.build(e, spec)
    writes = []
    if keeper:
        # %n with [195F5C] = 105h names record 261, whose first form says
        # %cpn: building record [195A9C] named through 8BD50's default arm
        # (a kind of 4 or 11h on), so 342E3 looks for its keeper among the
        # quests under [195A00]: a person (+5Bh) or nobody
        bid = r.getrandbits(32)
        if bid == e.u32(PLAYER_REC + 0x74):
            bid ^= 1
        who = r.choice(['person', 'person', 'none'])
        writes = [(KEEP, 0x400 // 4 * [0]), (0x195f5c, 2, 0x105), (0x195a9c, 4, KEEP),
                  (KEEP, 2, r.choice([0x10, 0x1234, 0x7FFF])), (KEEP + 0x12, 2, r.choice([0x354, 0x100, 0])),
                  (KEEP + 0x14, 4, bid), (KEEP + 0x18, 1, r.choice([4, 0x11, 0x12, 0x14, 0x16, 0x18])),
                  (0x195a00, 4, KEEP + 0x100), (KEEP + 0x13F, 4, KEEP + 0x180),
                  (KEEP + 0x180, 1, 0xE), (KEEP + 0x1C7 + 0x18, 2, 1), (KEEP + 0x1C7 + 0x2C, 2, 0x40),
                  (KEEP + 0x1C7 + 0x40 + 2, 1, r.choice([0, 0x40])),
                  (KEEP + 0x1C7 + 0x40 + 0x10, 4, KEEP + 0x300),
                  (KEEP + 0x300, 1, r.choice([8, 0x29, 0x35])), (KEEP + 0x315, 1, r.choice([0, 4])),
                  (KEEP + 0x32B, 4, r.getrandbits(32)),
                  (KEEP + 0x35B, 4, bid if who == 'person' else bid ^ 0x100)]
        for w in writes:
            if len(w) == 2:
                e.write(w[0], bytes(0x400))
            else:
                e.write(w[0], (w[2] & ((1 << 8 * w[1]) - 1)).to_bytes(w[1], 'little'))
        # TEXT.RSC opened (the session has none: every rumour's record would
        # read nothing from handle 0), its directory read into RSC_DIR
        writes.append(('rsc',))
        e.write(RSC_DIR, bytes(0x10000))
        e.write(KEEP + 0x380, b'ARENA2\\TEXT.RSC\0')
        e.w32(0x195d78, e.call(0x9dc59, stack=[KEEP + 0x380, 0x200, 0]))
        e.w32(0x195c44, RSC_DIR)
    log.clear()
    hit[0] = 0
    res = 'ok'
    try:
        if kind == 'pass':
            e.call(0x4ab2f, eax=minutes, budget=200_000_000)
        else:
            e.call(0x4ab52, budget=200_000_000)
    except (emu.Fault, emu.Hang):
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    if hit[0]:
        res = 'unported'
    joined = '\n'.join(log).encode()
    ds = ' '.join('%08x' % fnv(e.read(a, z)) for a, z in
                  ((PLAYER_OBJ, SIZE), (PLAYER_REC, SIZE), (CRE, SIZE),
                   (factree.BASE, factree.SIZE * factree.MAX)))
    files = ' '.join('%s:%x:%08x' % (k, len(v), fnv(bytes(v))) for k, v in sorted(pw.d.files.items())) or '-'
    print('%s %d | %s | %s %d %08x | %s %x %s %s | %s' % (kind, n, ' '.join('%x' % x for x in over), res, len(log),
                                                           fnv(joined), ds, e.u32(emu.RAND_SEED), pw.digests(),
                                                           files, spec or '-')
          + (' | ' + ' '.join('rsc' if len(w) == 1 else '%x:z:400' % w[0] if len(w) == 2
                                else '%x:%d:%x' % (w[0], w[1], w[2]) for w in writes) if keeper else ''))


N = int(sys.argv[4]) if len(sys.argv) > 4 else 1200
for n in range(N):
    case(n, r)

# aimed (its own stream, after the random cases): a full world update whose
# rumours' %n names record 261, its %cpn a building kept by a quest's person
# (342E3 through time.rs's text adapter) - see case()
rk = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(N, N + 80):
    case(n, rk, True)
