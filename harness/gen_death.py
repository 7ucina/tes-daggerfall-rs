"""damage.c on booted object sessions (tests/death.rs): damage 2E914,
death 2ECBE, strike enchantments 2E2CF, armour striking back 2FC03.

Each case starts from one boot and object start-up (8D8CC) restored from
a snapshot, builds a world with the original's own 8DCE3 (player,
creatures, items, soul gems, soul traps), fills each node (header bytes
1..1Eh and the block) from fill(), applies overrides, then runs one
operation. Callees outside damage.c are stubbed and recorded with
scripted answers; the saving throw, wear 60270, heal 2E8AE, the object
library, 70370, 67C04, sprintf and the checked memcpy/memset run for real.

Line: case | nodes (parent size kind; off.size.val,...) ; ... | globals
(addr.size.val,...) | answers (guards infected) | op args |
result calls | digests: heap arena, globals, region table, message buffer |
the faction tree 191DA searches (harness/factree.py)"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402

SIZE = 0x280
CMP = [(0x195a00, 0x100), (0x195be0, 0x20), (0x196260, 0x60), (0x1940d0, 8), (0x1970c0, 8),
       (0x195d70, 0x10), (0x195c70, 8), (0x195da0, 4), (0x196d60, 8), (0x12b508, 1), (0x196030, 8),
       (0x196088, 0x10), (0x188a40, 0x90), (0x18dc00, 0x2c), (0x14294c, 2)]
REGIONS = (0x18F08C, 0x50 * 64)
MSG = (0x1903a4, 0x100)
AREA = 0x3E_A000  # [195BF8] points here: the area flags word

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])

# 2E2CF's drain bug can send its enchantment list round for ever (the
# roll lands in the loop counter): the port gives up at the 100001st
# round, before its work (damage.rs strike_effects) - a bound stop; the
# original is stopped at the same body entry (2E322), rounds counted per
# call (by frame).
ROUNDS = 100_000
_rounds = {}


def _strike_enter(uc, a, size, _):
    _rounds[e.reg('esp') - 4] = 0   # the frame's EBP after 2E2D0


def _strike_round(uc, a, size, _):
    k = e.reg('ebp')
    _rounds[k] = _rounds.get(k, 0) + 1
    if _rounds[k] > ROUNDS:
        e.bounded = '2e322'
        uc.emu_stop()


e.uc.hook_add(dos.emu_mod.UC_HOOK_CODE, _strike_enter, begin=0x2e2cf, end=0x2e2cf)
e.uc.hook_add(dos.emu_mod.UC_HOOK_CODE, _strike_round, begin=0x2e322, end=0x2e322)
e.bound_resets.append(_rounds.clear)
e.call(0x8d8cc)
SNAP_TOP = d.arena
SNAP = [(0x170000, e.read(0x170000, 0x46000)), (0x1000000, e.read(0x1000000, SNAP_TOP - 0x1000000))]

calls = []
answers = {}


def ans(key):
    return lambda: answers[key]


def rec(addr, tag, regs, key=None):
    e.record(addr, tag, calls, regs=regs, ret=ans(key) if key else None)


rec(0x1b470, 'fevent', ('eax', 'edx'))


def msgid(m):
    # the yes/no box (flag 5) answers into [196271] when the case says yes
    calls.append('msgid %x %x' % (m.reg('eax'), m.reg('edx')))
    if m.reg('edx') == 5 and answers.get('yes'):
        m.w8(0x196271, 1)


e.stub(0x3f09f, msgid)
rec(0x2f490, 'hurt', ('eax', 'edx', 'ebx'))
rec(0x797e2, 'transform', ('eax', 'edx'))
# the quest events 4BBD8 run; their quest messages:
rec(0x3edf4, 'qmsg', ('eax', 'edx', 'ebx'))
rec(0x7de23, 'qtext', ('eax',))
rec(0x69938, 'sound', ('eax', 'edx', 'ebx'))
rec(0x7cba1, 'msg', ('eax',))
# the item breaking 96F95 runs for real; its own calls:
e.record(0x63495, 'soul', calls, regs=('eax',), ret=lambda: answers['soul'])
rec(0x728d2, 'wpics', ())
rec(0x4f3f6, 'refresh', ())
rec(0x8a4e4, 'endfx', ('eax',))
rec(0x67270, 'infected', (), 'infected')
# the player's weapon casting 5A9F8: recorded, but run for real in aim
# block 2 (REAL['cast'])
REAL = {'cast': False}
e.record(0x5a9f8, 'cast', calls, regs=('eax', 'edx'), unless=lambda ra: REAL['cast'])
rec(0x5aae4, 'effect', ('eax', 'edx', 'ebx'))


def loot(m):
    calls.append('loot %x %x %08x %x' % (m.reg('eax'), m.reg('edx'), fnv(m.read(m.reg('ebx'), 0x1c)),
                                         m.reg('ecx')))


e.stub(0x2257c, loot)
# 40AFD, 40FC1 and 2F3FA run for real; the court 40FC1 opens and the
# hurt flash's XnGine call (logged with the view row it set):
e.record(0x20c87, 'case', calls, regs=('eax',))


def flash(m):
    calls.append('cd53c %x' % m.u16(0x14294c))


e.stub(0xcd53c, flash)


BOOK, BOOK_N = 0x3A0000, 4      # aim block 2's spellbook ([195B04]); 380000h is factree's
KINDS = e.read(0x17b202, 0x100)   # the effect types' cost formulas


def cast_setup(n, r, objs, lines, it, glob):
    """Aim block 2: the weapon's first enchantments are type 2 (cast) naming
    spells of a planted spellbook; the listener [195AA4] is an object
    (the new spell goes under its parent). Only ids in use (an unused id
    sends the search on past the book)."""
    valid = [t for t in range(0xFF) if 1 <= KINDS[t] <= 7]
    ids = r.sample(range(1, 0xFF), BOOK_N)
    used = [k for k in range(BOOK_N) if r.random() < 0.7] or [0]
    for k in range(BOOK_N):
        at = BOOK + 0x59 * k
        ent = bytearray(fill(n * 64 + 40 + k, 0x59))
        for j in range(3):  # three effects: a type of a cost formula, or none
            ent[2 * j] = r.choice(valid) if r.random() < 0.6 else 0xFF
        # target kind 4: the start does nothing more (a cast proper, kinds
        # 0-3, runs the whole spell runtime: gen_effect's strike blocks)
        ent[7] = 4
        ent[0x2F] = 1 if k in used else 0
        ent[0x49] = ids[k]
        if k not in used and r.random() < 0.5:
            ent[0x49] = ids[r.choice(used)]  # an unused entry ahead with a used id
        for j in range(0, 0x58, 4):
            glob.append((at + j, 4, int.from_bytes(ent[j:j + 4], 'little')))
        glob.append((at + 0x58, 1, ent[0x58]))
    glob.append((0x195b04, 4, BOOK))
    glob[:] = [g for g in glob if g[0] != 0x195aa4] + [(0x195aa4, 4, objs[r.choice([0, it])])]
    for a, sz, v in glob:  # (the case's globals are already written)
        (e.w8 if sz == 1 else e.w16 if sz == 2 else e.w32)(a, v)
    enc = [(2, ids[r.choice(used)]) for _ in range(r.choice([1, 1, 2, 3]))]
    enc += [(0xFFFF, 0)] * (10 - len(enc))
    ov = lines[it][1]
    for k, (t, a) in enumerate(enc):
        ov[:] = [x for x in ov if x[0] not in (0x47 + 0x43 + 4 * k, 0x47 + 0x45 + 4 * k)]
        ov += [(0x47 + 0x43 + 4 * k, 2, t), (0x47 + 0x45 + 4 * k, 2, a & 0xFFFF)]
        e.w16(objs[it] + 0x47 + 0x43 + 4 * k, t)
        e.w16(objs[it] + 0x47 + 0x45 + 4 * k, a & 0xFFFF)


def small():
    return r.choice([0, 1, 2, 5, 10, 11, 12, 20, 50, 100, 0xFFFF, r.randrange(0x10000), r.randrange(200)])


def case(n, r, aim=False):
    cast = aim == 'cast'
    aim = aim is True
    e.write(BOOK, bytes(0x59 * BOOK_N))
    for a, b in SNAP:
        e.write(a, b)
    if d.arena > SNAP_TOP:
        e.write(SNAP_TOP, bytes(d.arena - SNAP_TOP))
    d.arena = SNAP_TOP
    calls.clear()
    world = e.u32(0x195ac4)
    # 0 player, then creatures and items (some in the player's inventory)
    plan = [(None, 0x12)]
    for _ in range(r.randrange(2, 9)):
        kind = r.choice([0x12, 0x12, 2, 2, 2, 0x13])
        if kind == 2:
            parent = 0 if r.random() < 0.6 else r.randrange(len(plan))
        elif kind == 0x13:
            parent = r.randrange(len(plan))
        else:
            parent = None
        plan.append((parent, kind))
    objs, lines = [], []
    for i, (parent, kind) in enumerate(plan):
        po = world if parent is None else objs[parent]
        o = e.call(0x8dce3, eax=po, edx=0, ebx=SIZE)
        objs.append(o)
        e.write(o + 1, fill(n * 64 + 2 * i, 0x1E))
        e.write(o + 0x47, fill(n * 64 + 2 * i + 1, SIZE))
        ov = [(0, 1, kind)]
        b = 0x47
        if kind == 0x12:
            ov += [(b + 0x43, 1, r.choice([r.randrange(0x2B), r.randrange(0x2B, 0x40), 2, 0, 0x92])),
                   (b + 0x1FA, 1, r.choice([r.randrange(0x2B), 0x92, r.randrange(0x2B, 0x40)])),
                   (b + 0x7C, 2, r.choice([1, 2, 5, 10, 30, 100, r.randrange(1, 400), 0])),
                   (b + 0x8B, 1, r.choice([0, 0x40, r.randrange(256)])),
                   (b + 0x219, 4, r.choice([0, 1, 5, 20, 100, r.getrandbits(32)] +
                                           [0x2DC6C0 + k for k in (1, 2, 5, 9, 20)])),
                   (b + 0x8D, 2, small()), (b + 0x8F, 2, small()), (b + 0x20, 2, small()),
                   (b + 0x89, 4, r.choice([0, 0, r.getrandbits(32)])),
                   (0x24, 2, r.choice([0, 99, 99, small()])), (0x88, 1, r.randrange(256))]
            for s in range(0x1B):  # equipment: items or nothing (filled in below)
                ov.append((b + 0x16F + 4 * s, 4, 0))
        elif kind == 2:
            enc = []
            for _ in range(r.randrange(0, 11)):
                enc.append(r.choice([(0x1A, 1), (0x1A, 2), (0x1A, 6), (0x1A, 7), (0x1A, 9), (2, r.randrange(8)),
                                     (6, 1), (r.randrange(0x20), r.randrange(10))]))
            for k in range(10):
                t, p = enc[k] if k < len(enc) else (0xFFFF, 0)
                ov += [(b + 0x43 + 4 * k, 2, t), (b + 0x45 + 4 * k, 2, p)]
            # a plain name (what the break's message expands)
            name = ''.join(r.choice('abcdefgh XYZ') for _ in range(r.randrange(1, 13)))
            ov += [(b + i, 1, c) for i, c in enumerate(name.encode() + b'\0')]
            g = r.choice([(0x1B, 1), (0x1B, 1), (3, 0), (r.randrange(0x20), r.randrange(0x20))])
            ov += [(b + 0x20, 2, g[0]), (b + 0x22, 2, g[1]),
                   (b + 0x2C, 2, r.choice([0, 1, 3, 10, 50, 1000, r.randrange(0x8000)]))]
        else:  # a soul trap effect: its chance
            ov += [(0x1B, 2, r.choice([0, 50, 100, r.randrange(0x10000)]))]
        lines.append((parent, ov))
    # equipment slots: items worn by the creatures
    items = [i for i, (_, k) in enumerate(plan) if k == 2]
    for i, (parent, ov) in enumerate(lines):
        if plan[i][1] == 0x12 and items:
            for s in range(0x1B):
                if r.random() < 0.15:
                    j = r.choice(items)
                    ov[:] = [x for x in ov if x[0] != 0x47 + 0x16F + 4 * s] + [(0x47 + 0x16F + 4 * s, 4, objs[j])]
    for o, (_, ov) in zip(objs, lines):
        for off, sz, v in ov:
            if sz == 1:
                e.w8(o + off, v)
            elif sz == 2:
                e.w16(o + off, v)
            else:
                e.w32(o + off, v)
    player = objs[0]
    if aim:
        # the player near death, no absorbing pool
        for off, sz, v in ((0x47 + 0x7C, 2, r.choice([1, 1, 2, 3, 0x50])), (0x47 + 0x8B, 1, r.choice([0, 0x80]))):
            ov = lines[0][1]
            ov[:] = [x for x in ov if x[0] != off] + [(off, sz, v)]
            (e.w8 if sz == 1 else e.w16)(player + off, v)
    creatures = [i for i, (_, k) in enumerate(plan) if k == 0x12]
    weapon = objs[r.choice(items)] if items and r.random() < 0.8 else 0
    glob = [(0x195aa0, 4, player), (0x195be0, 4, player + 0x47), (0x195ae8, 1, r.choice([0, 0, 0x40])),
            (0x19628d, 1, r.choice([0, 1])), (0x196274, 1, r.choice([0, 0x15])), (0x196271, 1, 0),
            (0x1962b2, 1, r.choice([0, 0, 0, 1])), (0x19627e, 1, r.randrange(12)),
            (0x196268, 1, r.randrange(60)), (0x1970c4, 1, r.choice([0, 1])), (0x195aa8, 4, weapon),
            (0x195aa4, 4, r.getrandbits(32)), (0x195bf8, 4, AREA), (AREA, 2, r.choice([0, 4, r.randrange(0x10000)])),
            (0x195da0, 2, r.randrange(0x200)), (0x195bf4, 4, r.getrandbits(32)), (0x1959fc, 4, r.choice([0, 5, 100])),
            (0x195a0c, 4, r.choice([0, 7])), (0x195a08, 4, r.choice([0, 3])), (0x18ddd8, 4, r.choice([0, 10, -10 & 0xFFFFFFFF])),
            (0x196277, 1, r.randrange(256)), (0x195c74, 4, r.getrandbits(32)),
            (0x12b508, 1, 0),  # in XnGine's object: outside the snapshot
            # the inventory containers a broken item goes back into
            (0x1959d8, 4, world), (0x1959dc, 4, world), (0x1959e0, 4, world), (0x1959e4, 4, world)]
    # the people about (40AFD's list): creatures, a guard by its picture
    # word (C780h..C7FFh) and awake (+270h = 1) or not
    want = (1 if r.random() < 0.85 else 0) if aim else r.choice([0, 0, 0, 1])
    if aim:
        region = [v for a, _, v in glob if a == 0x196268][0]
        fix = {0x195ae8: 0, 0x19628d: r.choice([0, 0, 1]), 0x196274: r.choice([0, 0, 0, 0x15]), 0x1962b2: 0}
        glob[:] = [(a, sz, fix.get(a, v)) for a, sz, v in glob]
        glob.append((0x18f08e + 0x50 * region, 2, r.choice([-0x15, -0x14, -1, 0, 1, 0x7fff, -0x8000]) & 0xFFFF))
    people = [r.choice(creatures) for _ in range(r.choice([0, 0, 1, 2, 3]))]
    if want and not people:
        people = [r.choice(creatures)]
    for k, i in enumerate(people):
        if want and k == len(people) - 1:
            pic, awake = r.choice([0xc780, 0xc7ff, 0xc780 + r.randrange(0x80)]), 1
        elif r.random() < 0.5:
            pic, awake = r.choice([0xc780, 0xc7ff, r.randrange(0xc780, 0xc800)]), r.choice([0, 2, 0xff])
        else:
            pic, awake = r.choice([0xc77f, 0xc800, r.randrange(0x10000)]), r.choice([0, 1])
        ov = lines[i][1]
        ov[:] = [x for x in ov if x[0] not in (0x1b, 0x270)] + [(0x1b, 2, pic), (0x270, 1, awake)]
        e.w16(objs[i] + 0x1b, pic)
        e.w8(objs[i] + 0x270, awake)
    glob += [(0x195b14, 4, len(people))] + [(0x190504 + 4 * k, 4, objs[i]) for k, i in enumerate(people)]
    others = [i for i in creatures if i not in people]
    if aim and not want and others and r.random() < 0.5:
        # a guard just past the counted list (40AFD must stop at the count)
        i = r.choice(others)
        ov = lines[i][1]
        ov[:] = [x for x in ov if x[0] not in (0x1b, 0x270)] + [(0x1b, 2, 0xc780), (0x270, 1, 1)]
        e.w16(objs[i] + 0x1b, 0xc780)
        e.w8(objs[i] + 0x270, 1)
        glob.append((0x190504 + 4 * len(people), 4, objs[i]))
    # the view record the hurt flash takes its bottom row from (+2 height)
    glob += [(0x195b68, 4, AREA + 0x10), (AREA + 0x12, 2, r.choice([0, 1, 2, 0x50, 0xc8, r.randrange(0x10000)]))]
    for a, sz, v in glob:
        if sz == 1:
            e.w8(a, v)
        elif sz == 2:
            e.w16(a, v)
        else:
            e.w32(a, v)
    answers.update(guards=want, infected=r.choice([0, 1]), soul=player, yes=r.choice([0, 1]) if aim else 0)
    spec = factree.random_spec(r, focus=e.u8(0x196268), want=0xf)
    factree.build(e, spec)
    seed = r.getrandbits(32)
    e.w32(dos.emu_mod.RAND_SEED, seed)
    op = 'dmg' if aim else 'strike' if cast and items else r.choice(['dmg', 'dmg', 'die', 'strike', 'strike', 'special'])
    ci = lambda: r.choice(creatures)  # noqa: E731
    dealt = r.choice([0, 1, 2, 5, 9, 20, 100, r.randrange(1, 300), -3 & 0xFFFFFFFF])
    if op == 'dmg':
        src = r.choice(items) + 1 if items and r.random() < 0.5 else 0
        args = [ci(), dealt, src]
        if aim:
            src = r.choice(items) + 1 if items and r.random() < 0.2 else 0
            args = [0, r.choice([1, 2, 5, 0x50, 0x200]), src]
            dealt = args[1]
        regs = dict(eax=objs[args[0]], edx=dealt, ebx=objs[src - 1] if src else 0)
        addr = 0x2e914
    elif op == 'die':
        args = [ci()]
        regs = dict(eax=objs[args[0]])
        addr = 0x2ecbe
    elif op == 'strike':
        it = r.choice(items) if items else None
        if it is None:
            op, args, regs, addr = 'die', [ci()], None, 0x2ecbe
            regs = dict(eax=objs[args[0]])
        else:
            args = [it, ci(), ci(), dealt]
            if cast:
                args[1] = 0  # the player's weapon: 5A9F8 (else 5AAE4)
                cast_setup(n, r, objs, lines, it, glob)
            regs = dict(eax=objs[it] + 0x47, edx=objs[args[1]], ebx=objs[args[2]], ecx=dealt)
            addr = 0x2e2cf
    else:
        if r.random() < 0.4:  # odd negative damage: sar against division
            dealt = r.choice([-1, -3, -5, -7]) & 0xFFFFFFFF
        args = [ci(), ci(), dealt]
        if items and r.random() < 0.5:
            # the target wears a 1Ah/7 item first; the attacker's kind is
            # one of a group the original's table (184FD7) gives
            it, (att, tgt) = r.choice(items), args[:2]
            group = r.randrange(4)
            kinds = [k for k in range(0x2B) if e.u8(0x184fd7 + k) == group] or [0]
            for idx, off, sz, v in ((it, 0x47 + 0x43, 2, 0x1A), (it, 0x47 + 0x45, 2, 7),
                                    (tgt, 0x47 + 0x16F, 4, objs[it]), (att, 0x47 + 0x43, 1, r.choice(kinds))):
                ov = lines[idx][1]
                ov[:] = [x for x in ov if x[0] != off] + [(off, sz, v)]
                if sz == 1:
                    e.w8(objs[idx] + off, v)
                elif sz == 2:
                    e.w16(objs[idx] + off, v)
                else:
                    e.w32(objs[idx] + off, v)
        regs = dict(eax=objs[args[0]], edx=objs[args[1]], ebx=dealt)
        addr = 0x2fc03
    if op == 'die' and r.random() < 0.5:
        # the trap's chance on the soul roll exactly: it is the death's
        # first rand(), so it follows from the seed
        s = (seed * 0x41C64E6D + 0x3039) & 0xFFFFFFFF
        roll = ((s >> 16) & 0x7FFF) % 101
        for i, (parent, ov) in enumerate(lines):
            if plan[i][1] == 0x13:
                ov[:] = [x for x in ov if x[0] != 0x1B] + [(0x1B, 2, roll)]
                e.w16(objs[i] + 0x1B, roll)
    if os.environ.get('TRACE') == str(n):  # debugging aid: 2E2CF's loop index
        e.uc.hook_add(dos.emu_mod.UC_HOOK_CODE, lambda uc, a, s, _: sys.stderr.write(
            'i=%d\n' % e.u32(e.reg('ebp') - 0x14)), begin=0x2e322, end=0x2e322)
    try:
        # the drain bug can loop for ever (both sides stop at the
        # 100001st round: a bound line); the budget lets it get there
        res = "%x" % e.call(addr, budget=400_000_000, **regs)
    except dos.emu_mod.Bound:
        res = 'bound'   # compared like a fault line
    except dos.emu_mod.Hang:
        # out of budget anywhere: result only
        res = 'hang'
        calls.clear()
    except dos.emu_mod.Fault as why:
        # a fault line keeps its calls and digests: the port must reach
        # the faulting access with the same writes and calls
        res = 'fault'
        if os.environ.get('WHY') == str(n):  # debugging aid: where it faulted
            sys.stderr.write('%s; calls %s\n' % (why, calls))
    if os.environ.get('DUMP') == str(n):  # debugging aid: the compared globals
        for a, k in CMP:
            sys.stderr.write('%x %s\n' % (a, e.read(a, k).hex()))
    top = d.arena
    digs ='%08x %08x %08x %08x %x' % (fnv(e.read(0x1000000, top - 0x1000000)),
                                       fnv(b''.join(e.read(a, k) for a, k in CMP)),
                                       fnv(e.read(*REGIONS)), fnv(e.read(*MSG)), e.u32(dos.emu_mod.RAND_SEED))
    nodes = ' ; '.join('%s %x %x %s' % ('-' if p is None else p, SIZE, plan[i][1],
                                        ','.join('%x.%x.%x' % x for x in ov)) for i, (p, ov) in enumerate(lines))
    print('%d %x | %s | %s | %x %s | %s %s | %s %s | %s | %s' % (
        n, seed, nodes, ','.join('%x.%x.%x' % g for g in glob),
        answers['guards'], '%x %x' % (answers['infected'], answers['yes']) if aim else
        '%x 0 1' % answers['infected'] if cast else '%x' % answers['infected'],
        op, ' '.join('%x' % a for a in args), res, ' ; '.join(calls) or '-', digs, spec))


for n in range(count):
    leakcheck.case(e)
    case(n, r)
# Aim block 1 (own stream, after the random cases): the player hit with
# guards about - surrender 40FC1 by the challenge answered yes (flag 1)
# or by health running out (0), at the reputation edges its coin turns on
AIM = 300
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
ar = random.Random(seed0 * 1000 + 1)
for k in range(AIM):
    leakcheck.case(e)
    case(count + k, ar, aim=True)
# Aim block 2 (own stream): the player's weapon casts (2E2CF's type-2
# enchantments) with 5A9F8 run for real on a planted spellbook
CAST_N = 200
cr = random.Random(seed0 * 1000 + 2)
REAL['cast'] = True
for k in range(CAST_N):
    leakcheck.case(e)
    case(count + AIM + k, cr, aim='cast')
REAL['cast'] = False
