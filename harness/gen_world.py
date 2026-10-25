"""The world's update 19676 (tests/world.rs), run whole with the real
faction and region-event routines; the rumour writer 1CF3E and RUMOR.DAT's
open/close/compact (1D113/1D176/1D8AD) are stubbed and recorded. The
original is one routine, so its parts get their vectors from cases built
to reach them: 'drift' (kinds other than 2), 'pacts' (allies and enemies
made and broken), 'war' (enemies at war: declarations, battles, peace),
'battle' (two bordering regions fighting), 'ruler' (rulers changing, the
player's ties), 'region' (a region's own events) and 'world' (the
closing tallies over all regions).

Faction trees come from a spec (harness/factree.py) with per-node extras
'a0.a1.a2.e0.e1.e2.quality.flags.seed' (allies/enemies as node index + 1,
0 none); region event bytes and the player's membership objects (kind,
faction id) are listed in the line. Each case starts from the image's
DGROUP.

Line: part case seed kind | spec | extras | events (offset.value, hex,
from 18F044) | memberships (kind.id) | globals ([1962A5] [196268]
[195B84] [195AA0]) | calls (count, digest) or fault | digests of DGROUP,
the tree, the player objects and low memory, seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
import factree  # noqa: E402
import bound  # noqa: E402
from fill import fnv  # noqa: E402

EVENTS = 0x18F044
BORDERS = 0x17C668
PLAYER = 0x3A0000
LOW = 0x400
OVERLORDS = [0x24, 0x52, 0x54, 0x58, 0x5C, 0x5E, 0x62, 0x6A, 0x8]
SPECIAL = [0x2A, 0x6C, 0x1FE]
AIM_SELF = 300
AIM_BOOT = 150
BOOT_BUDGET = 400_000_000
CANARY, CANARY_FILL = emu.STACK_TOP - 0x10000 - 0x40, b'\xa5' * 0x40
PARTS = ['drift'] + ['pacts'] * 3 + ['war'] * 4 + ['battle'] * 2 + ['ruler'] * 2 + ['region'] * 4 + ['world'] * 2

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
log = []


def rumour(m):
    """1CF3E (ret 4): the text id is its stack argument."""
    log.append('R %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
    m.pop_args = 4


e.stub(0x1cf3e, rumour)
for addr, tag in ((0x1d113, 'O'), (0x1d176, 'C'), (0x1d8ad, 'P')):
    e.record(addr, tag, log, regs=())
# A faction made its own enemy closes a cycle; the port bounds its walks
# (faction::WALK_DEPTH, WALK_STEPS, now bound stops) and the original is
# stopped at the same place, a 'bound' line:
# - 19323 (find_in) recursing down a child cycle: at its loop head with
#   WALK_DEPTH+1 activations still active (the port's depth WALK_DEPTH+1);
# - a sibling cycle in 19323, or 1B06F's parent walk round a parent cycle:
#   at the first node met again in the same activation. These loops only
#   read the tree and call nothing, so any point in them leaves the same
#   compared state and calls as the port's bound after WALK_STEPS steps.
WALK_DEPTH = 4096
bound.install(e, 0x19336, WALK_DEPTH + 1)
_sib = {}


def _sib_enter(uc, a, size, _):
    _sib[e.reg('ebp')] = set()


def _sib_head(uc, a, size, _):
    seen = _sib.setdefault(e.reg('ebp'), set())
    f = e.u32(e.reg('ebp') - 0x20)
    if f in seen:
        e.bounded = '19336'
        uc.emu_stop()
        return
    seen.add(f)


e.uc.hook_add(emu.UC_HOOK_CODE, _sib_enter, begin=0x1932a, end=0x1932a)
e.uc.hook_add(emu.UC_HOOK_CODE, _sib_head, begin=0x19336, end=0x19336)
e.bound_resets.append(_sib.clear)
bound.revisit(e, 0x1b10f, lambda e: e.u32(e.reg('ebp') - 0x20), reset_at=0x1b06f)
image = e.read(0x170000, 0x46000)
pristine = e.read(0, emu.STACK_TOP)
hung = 0


def neighbours(reg):
    return [b for b in e.read(BORDERS + 0xB * reg, 0xB) if b and b < 62]


def spec_for(part):
    n = r.choice([1, 2, 3, r.randrange(2, 12), r.randrange(2, factree.MAX)])
    if part == 'battle':
        n = max(n, 2)
    regions = r.sample(range(62), 6) if part == 'pacts' else list(range(62))
    if part in ('war', 'battle'):  # wars are between bordering regions
        home = r.choice([x for x in range(62) if neighbours(x)])
        regions = [home] + neighbours(home)[:3]
    nodes = []
    for i in range(n):
        parent = r.choice([0xFFFF] * 3 + list(range(i))) if i else 0xFFFF
        kind = r.choice([7, 7, 7, 2, 3, 2, 3, 1, 8, 0xE, r.randrange(16)] + [7] * 6 * (part == 'war'))
        region = r.choice([r.choice(regions)] * 4 + [0xFF, r.randrange(256)])
        rep = r.randrange(-100, 101) & 0xFFFF
        power = r.choice([r.randrange(0, 101), r.randrange(-50, 300), 1, 100, 0, 5, 99,
                          10, 20, 30, 40, 60, 80]) & 0xFFFF
        if part in ('war', 'battle') and r.random() < 0.5:  # one side exactly twice the other
            power = r.choice([10, 20, 40, 80])
        fid = r.choice([r.randrange(1, 0x400)] * 4 + OVERLORDS + SPECIAL)
        if part == 'battle' and i < 2:  # two bordering regions at war
            kind, region, parent = 7, regions[i], 0xFFFF
        nodes.append((kind, region, r.randrange(10), parent, rep, power, fid, r.getrandbits(16)))
    return n, ';'.join('.'.join('%x' % v for v in nd) for nd in nodes)


def extras_for(part, n):
    out = []
    pact = {'pacts': 0.5, 'war': 0.6, 'battle': 0.15}.get(part, 0.25)
    for _ in range(n):
        slots = [r.randrange(1, n + 1) if r.random() < pact else 0 for _ in range(6)]
        quality = r.choice([r.randrange(20, 71), r.randrange(20, 71), 0, 100, r.getrandbits(32)])
        flags = r.choice([0, 0, 0x10, r.getrandbits(16)]) if part == 'ruler' else r.choice([0x10, 0x10, 0])
        out.append(slots + [quality, flags, r.getrandbits(32)])
    if part == 'battle' and n >= 2:
        slot = r.randrange(3)
        out[0][3 + slot] = 2
        out[1][3 + r.randrange(3)] = 1
        for x in out[:2]:
            x[0:3] = [0, 0, 0] if r.random() < 0.6 else x[0:3]
    if part in ('war', 'pacts'):  # make some pacts mutual
        for i, x in enumerate(out):
            for s in range(6):
                j = x[s] - 1
                if j >= 0 and r.random() < 0.7:
                    lst = out[j][3:6] if s >= 3 else out[j][0:3]
                    if i + 1 not in lst and 0 in lst:
                        out[j][(3 if s >= 3 else 0) + lst.index(0)] = i + 1
    return out


def events_for(part, spec):
    regions = [int(nd.split('.')[1], 16) for nd in spec.split(';')]
    regions = [x for x in regions if x < 62] or [0]
    ev = {}
    k = {'war': 6, 'region': 10, 'world': 4}.get(part, 2)
    for _ in range(r.randrange(part == 'battle', k + 1)):
        reg = r.choice(regions)
        if part == 'battle':
            reg, n = regions[0], 1
        elif part == 'war':
            n = r.choice([0, 1, 1, 2, 3])
        elif part == 'region':
            n = r.choice([4, 5, 6, 7, 8, 9, 0xA, 0xB, 0x12])
        else:
            n = r.randrange(0x1D)
        ev[reg * 0x50 + 0x1D + n] = 1
        ev[reg * 0x50 + n] = r.randrange(1, 40)
    if part == 'world':
        for n in (0xB, 0x13, 0x14):
            for reg in r.sample(range(62), r.choice([0, 1, 2, 3, 4, 8])):
                ev[reg * 0x50 + 0x1D + n] = 1
        for c in (2, 0):
            for reg in r.sample(range(62), r.choice([0, 2, 3, 5])):
                ev[reg * 0x50 + 0x3A + c] = 1
    for _ in range(r.choice([0, 0, 1, 3])):
        ev[r.randrange(62 * 0x50)] = r.getrandbits(8)
    return sorted(ev.items())


def build_player(members):
    """[195AA0] -> an object whose children are the membership objects."""
    e.write(PLAYER, bytes(0x80 * 12))
    prev = 0
    for i, (kind, fid) in enumerate(members):
        o = PLAYER + 0x80 * (i + 1)
        e.w8(o, kind)
        e.w16(o + 0x4A, fid)
        if prev:
            e.w32(prev + 0x37, o)
        else:
            e.w32(PLAYER + 0x3F, o)
        prev = o


def boot_run():
    """10133..10178 in 10010's frame (its locals at EBP-44h/-48h): the
    twelve world updates main runs before its loop - [1962A5] = (i == 11),
    19676(1), 19676(2) - all real."""
    from unicorn import UcError
    from unicorn.x86_const import UC_X86_REG_EFLAGS, UC_X86_REG_EIP
    esp = emu.STACK_TOP - 0x400
    for x, v in dict(eax=0, edx=0, ebx=0, ecx=0, esi=0, edi=0, ebp=esp + 0x58, esp=esp).items():
        e.set_reg(x, v)
    e.uc.reg_write(UC_X86_REG_EFLAGS, 0x202)
    e.fault = None
    e.exited = None
    e.begin_bound()
    try:
        e.uc.emu_start(0x10133, 0x10178, count=BOOT_BUDGET)
    except UcError as x:
        raise emu.Fault(e.fault or str(x))
    if e.bounded is not None:
        raise emu.Bound(e.bounded)
    if e.uc.reg_read(UC_X86_REG_EIP) != 0x10178:
        raise emu.Hang('budget')


def dig():
    return ' %08x %08x %08x %08x %x' % (
        fnv(e.read(0x170000, 0x46000)), fnv(e.read(factree.BASE, factree.SIZE * factree.MAX)),
        fnv(e.read(PLAYER, 0x80 * 12)), fnv(e.read(0, LOW)), e.u32(emu.RAND_SEED))


def case(n, part=None, aim=None, boot=False):
    global hung
    e.write(0x170000, image)
    e.write(0, bytes(LOW))
    log.clear()
    part = part or r.choice(PARTS)
    kind = r.choice([0, 1, 3, 0x102]) if part == 'drift' else r.choice([2] * 12 + [1])
    count, spec = aim() if aim else spec_for(part)
    factree.build(e, spec)
    ids = [int(nd.split('.')[6], 16) for nd in spec.split(';')]
    extras = aim_extras if aim else extras_for(part, count)
    for i, x in enumerate(extras):
        a = factree.BASE + factree.SIZE * i
        for s in range(6):
            e.w32(a + 0x38 + 4 * s, factree.BASE + factree.SIZE * (x[s] - 1) if x[s] else 0)
        e.w32(a + 0x2B, x[6])
        e.w16(a + 0x25, x[7])
        e.w32(a + 0x27, x[8])
    events = events_for(part, spec)
    for off, v in events:
        e.w8(EVENTS + off, v)
    members = [(r.choice([0xA, 0xA, 0xA, 2]), r.choice(ids + [r.randrange(0x400)]))
               for _ in range(r.choice([0, 1, 2, 5]))]
    build_player(members)
    player = r.choice([PLAYER, PLAYER, PLAYER, 0])
    glob = [r.choice([0, 1]), r.randrange(62), r.choice([0, 0, 1, 2, 3, r.randrange(1, 40)]), player]
    if boot and r.random() < 0.3:
        # the player past memory: an update faults reading its ties, and
        # main's sequence must stop there (not run the remaining updates)
        glob[3] = 0x7FFF0000
    e.w8(0x1962A5, glob[0])
    e.w8(0x196268, glob[1])
    e.w32(0x195B84, glob[2])
    e.w32(0x195AA0, glob[3])
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    # A faction made its own enemy writes itself into the first zero link
    # past its slots (next, child or parent): the tree's walks then loop
    # forever or recurse until the stack overruns. Here the tree and the
    # player lie just below the emulated stack, so an overrun can smash
    # their links and even unwind 'normally' - an artefact of this layout,
    # not of the game. Any run that loops (budget), faults with the stack
    # 64 KB deep, or touches the canary band there is a result-only 'hang'
    # line (the port must give None).
    e.write(CANARY, CANARY_FILL)
    deep = False
    try:
        boot_run() if boot else e.call(0x19676, eax=kind)
        res = '%x %08x' % (len(log), fnv('\n'.join(log).encode()))
    except emu.Bound:
        # stopped where the port bounds the walk: compared like a fault
        # line, the calls and state at the stop
        res = 'bound %x %08x' % (len(log), fnv('\n'.join(log).encode()))
    except (emu.Fault, emu.Hang) as x:
        deep = isinstance(x, emu.Hang) or e.reg('esp') < emu.STACK_TOP - 0x10000
        # a fault line compares the calls and state at the faulting
        # instruction, like a bound line: both taken before the restore
        res = 'fault %x %08x' % (len(log), fnv('\n'.join(log).encode()))
    digests = dig()
    # the canary is read before any restore: restoring first wrote the
    # pristine bytes over it, so every fault used to read as 'hang'
    # (a bound stops before anything below the stack is reached: its
    # frames may pass the canary band, but nothing compared lies there)
    touched = not res.startswith('bound') and e.read(CANARY, len(CANARY_FILL)) != CANARY_FILL
    if res.startswith('fault'):
        e.write(0, pristine)
    if deep or touched:
        e.write(0, pristine)
        # the overrun may reach the game's code: drop the translations
        # unicorn made of it, or the next cases run the smashed code
        e.uc.ctl_flush_tb()
        hung += 1
        res = 'hang'
        digests = dig()   # a hang line's digests are of the restored memory
    e.write(CANARY, pristine[CANARY:CANARY + len(CANARY_FILL)])
    print('%s %d %x %x | %s | %s | %s | %s | %s | %s' % (
        'boot' if boot else part, n, seed, kind, spec, ' '.join('.'.join('%x' % v for v in x) for x in extras),
        ' '.join('%x.%x' % ev for ev in events) or '-', ' '.join('%x.%x' % mb for mb in members) or '-',
        ' '.join('%x' % g for g in glob), res) + digests)
    if res.startswith('bound'):
        e.write(0, pristine)   # the deep frames


count = int(sys.argv[3]) if len(sys.argv) > 3 else 2500
for n in range(count):
    leakcheck.case(e)
    case(n)
# Aim block 1 (its own stream, after the random cases): a faction made
# its own enemy. Three region factions in bordering regions, the first
# with the other two as enemies and one slot free, all of low quality and
# power: bordering enemies are never dropped, so the free slot is the only
# one, 'pick' draws the faction itself a third of the time, and a low
# standing lets the pact through. The pact then writes the faction into
# its first zero link past the slots (next, child or parent), closing a
# cycle the original loops in or recurses down until its stack overruns
# (hang lines; the others are ordinary cases).
aim_extras = []


def self_enemy():
    homes = [x for x in range(62) if len(neighbours(x)) >= 2]
    home = r.choice(homes)
    regions = [home] + r.sample(neighbours(home), 2)
    nodes, extras = [], []
    for i in range(3):
        parent = 0xFFFF if i == 0 or r.random() < 0.6 else r.randrange(i)
        nodes.append((7, regions[i], r.randrange(10), parent, r.randrange(-100, 101) & 0xFFFF,
                      r.choice([0, 1, 5, 10, r.randrange(0, 30)]), r.randrange(1, 0x400), r.getrandbits(16)))
        if i == 0:
            enemies = [2, 3, 0]
            r.shuffle(enemies)
        else:
            # not listing the first back: fit() refuses an enemy that is
            # already an enemy of one of its enemies
            enemies = [0, 0, 0]
        quality = r.choice([0, 0, 0, 5, r.randrange(0, 20)])
        extras.append([0, 0, 0] + enemies + [quality, r.choice([0x10, 0x10, 0]), r.getrandbits(32)])
    aim_extras[:] = extras
    return 3, ';'.join('.'.join('%x' % v for v in nd) for nd in nodes)


r = random.Random((int(sys.argv[2]) if len(sys.argv) > 2 else 1) * 1000 + 1)
for k in range(AIM_SELF):
    leakcheck.case(e)
    case(count + k, 'war', self_enemy)
print('%d cases hung or overflowed the stack' % hung, file=sys.stderr)
# Aim block 2 (its own stream): the twelve world updates main runs before
# its loop (10133..10178), on the same random worlds; 'boot' lines (the
# kind field is unused). src/mainloop.rs world_updates.
r = random.Random((int(sys.argv[2]) if len(sys.argv) > 2 else 1) * 1000 + 2)
for k in range(AIM_BOOT):
    leakcheck.case(e)
    case(count + AIM_SELF + k, boot=True)
print('%d cases hung or overflowed the stack (all blocks)' % hung, file=sys.stderr)
