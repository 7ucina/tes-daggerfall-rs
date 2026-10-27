"""click.c's activation handlers and the lockpick roll (tests/click.rs).

Each case restores a pool-backed world (harness/poolworld.py: a booted
session with the object system started; the player's containers and a
held spell object, every fourth with a child, are pool objects), fills
the world's buffers from fill(case*16+k) and applies overrides written
into the line as 'addr:width:value' (z = zero a span), so the test
replays them. Callees outside the rules are stubbed and recorded with
scripted answers; the ported carried weight, carry limit, memberships,
skill uses, dice, sprintf, strcpy, giving the picked-up item 97101 (into
its container), deleting the held spell 8DA91, the descriptions 744FD/
74589, the closed-building list 612A1, the ship's door 9A7B8, filling and
opening a chest (5FE55 with its treasure 5FA0E, 76A8F), and talking and entering
(751DB, 756C6, 74C81, 74ECA in building.rs, their own callees stubbed as
'addr regs') run for real.

Line: case op | overrides | answers | result | calls | digests: the
buffers, DGROUP, the arena, the arena top, the dice seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

PL, PO, OBJ, CH, PM, REC, CODE, LIST, NAME, SPELL, CLS = (
    0x300000, 0x301000, 0x302000, 0x303000, 0x304000, 0x305000, 0x306000, 0x307000, 0x308000,
    0x309000, 0x30A000)
BUFS = [(PL, 0x400), (PO, 0x200), (OBJ, 0x300), (CH, 0x400), (PM, 0x200), (REC, 0x40), (CODE, 0x10),
        (LIST, 0x300), (NAME, 0x20), (SPELL, 0x100), (CLS, 0x100)]
STALE_SLOT = emu.STACK_TOP - 0x20  # 76088's [ebp-18h]
OPS = ['lock', 'lock', 'pickup', 'treasure', 'item', 'npc', 'creature', 'switch', 'door', 'door',
       'corpse', 'person', 'chest', 'enter', 'hasid', 'feature']
ENTRY = {'lock': 0x1345e, 'pickup': 0x75839, 'treasure': 0x757f9, 'item': 0x75e08, 'npc': 0x75ea2,
         'creature': 0x75f48, 'switch': 0x75fff, 'door': 0x76088, 'corpse': 0x762b6, 'person': 0x763c6,
         'chest': 0x76460, 'enter': 0x7499c, 'hasid': 0x7667a, 'feature': 0x766d1}

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 6000
calls, answers = [], {}


def ans(name):
    return lambda: answers[name]


for addr, tag, regs, ret in [
        (0x7cba1, 'M', ('eax',), None), (0x7cb4f, 'F', ('eax',), None), (0x3ec2a, 'N', ('eax', 'edx'), None),
        (0x64589, 'L', ('eax', 'edx'), None), (0x69938, 'S', ('eax', 'edx', 'ebx'), None),
        # the item-taken event 4BBD8 runs; its quest messages are logged
        (0x3edf4, 'E3edf4', ('eax', 'edx', 'ebx'), None),
        (0x7de23, 'E7de23', ('eax',), None),
        (0x59973, 'D', ('eax',), ans('npc')),
        (0x8b48b, 'P', ('eax',), ans('name')),
        (0x5abe6, 'K', ('eax', 'edx', 'ebx'), None),
        # stealing 1374D and the door or switch 7425E run for real (attack.rs);
        # what they reach beyond the stubs here: a person's line of sight
        # (23C72, for 41347, which runs for real), a creature hears, a
        # person steps aside
        (0x23c72, 'G', ('eax', 'edx'), ans('seen')), (0x6328f, 'h', ('eax', 'edx', 'ebx', 'ecx'), ans('hears')),
        (0x401f1, 'a', ('eax',), None),
        (0x1490d, 'Q', ('eax',), ans('quest')),
        (0x40c87, 'U', ('eax',), None), (0x7653c, 'Y', ('eax', 'edx'), None)]:
    e.record(addr, tag, calls, regs=regs, ret=ret)

# the door's building record (76088's 7DF35) is scripted; talking (751DB)
# and the doors of building.rs look it up for real
e.record(0x7df35, 'B', calls, regs=('eax',), ret=ans('building'), unless=lambda ra: 0x751db <= ra < 0x7567b)


def plain(addr, n):
    """The building flows' callees (building.rs's BuildingHooks::call):
    'addr regs'; the wait 12B136 clears its flag."""
    def fn(m):
        calls.append(' '.join(['%x' % addr] + ['%x' % m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx')[:n]]))
        if addr == 0x12b136:
            m.w8(0x12ac00, 0)
        m.set_reg('eax', 0)
    return fn


# talking (751DB, 756C6), entering (74C81, 74ECA) and the item window
# (922F6, invwin.rs) and the shelf's stock (5EE0C, itemgen.rs) run for
# real; what they reach beyond the stubs above (92349 the window's drawing)
for addr, n in [(0x7d24f, 1), (0x5f75b, 2), (0x60430, 2), (0x6077f, 2), (0x12b136, 0), (0x92349, 0),
                (0x6cb53, 2), (0x4bdb7, 1), (0x31843, 3), (0x2c406, 1), (0x4cb5d, 1), (0x15674, 1),
                (0x6dc35, 1), (0x1ee84, 1), (0x614fb, 1)]:
    e.stub(addr, plain(addr, n))


def box(m):
    """3F09F, the message box (logged); as the question 7DDC9 shows it
    (flag 5) it answers into [196271]."""
    calls.append('E3f09f %x %x' % (m.reg('eax'), m.reg('edx')))
    if m.reg('edx') == 5:
        m.w8(0x196271, answers['yes'])


e.stub(0x3f09f, box)


class Over:
    """Overrides applied to the emulator and written into the line."""

    def __init__(self):
        self.ops = []

    def w(self, a, width, v):
        v &= (1 << (8 * width)) - 1
        e.write(a, v.to_bytes(width, 'little'))
        self.ops.append('%x:%d:%x' % (a, width, v))

    def z(self, a, n):
        e.write(a, bytes(n))
        self.ops.append('%x:z:%x' % (a, n))


def link(o, a, kind, parent, nxt):
    o.w(a, 1, kind)
    o.w(a + 0x37, 4, nxt)
    o.w(a + 0x3F, 4, 0)
    o.w(a + 0x43, 4, parent)


# aim block 6's two-pass roll capture: the seed before each 1..100 roll
# 5FE55 makes itself (7D6AE called from inside 5FE55: the chance, the < 4,
# the < 2), the case's own seed forced on a rerun, printing off for the
# passes that only measure
FORCE_SEED = [None]
LAST_SEED = [0]
PRINT = [True]
ROLLS = []
A = 0x41C64E6D
A_INV = pow(A, -1, 1 << 32)


def _roll(uc, a, size, _):
    esp = uc.reg_read(emu.UC_X86_REG_ESP)
    ret = int.from_bytes(uc.mem_read(esp, 4), 'little')
    if 0x5FE55 <= ret < 0x5FE55 + 400:
        ROLLS.append(int.from_bytes(uc.mem_read(emu.RAND_SEED, 4), 'little'))


e.uc.hook_add(emu.UC_HOOK_CODE, _roll, begin=0x7D6AE, end=0x7D6AE)


def roll_of(s):
    """range(1, 100) drawn from seed s."""
    return 1 + ((((s * A + 0x3039) & 0xFFFFFFFF) >> 16) & 0x7FFF) % 100


def steps(seed0, s, limit=1 << 20):
    k, x = 0, seed0
    while x != s and k < limit:
        x = (x * A + 0x3039) & 0xFFFFFFFF
        k += 1
    return k if x == s else None


def back(s, k):
    for _ in range(k):
        s = ((s - 0x3039) * A_INV) & 0xFFFFFFFF
    return s


def case(n, r, aim=None):
    """One case from stream r (aim: the aimed block's variant, by n)."""
    pw.restore()
    pw.player()
    held = pw.child(pw.world(), 0x59)
    if n % 4 == 0:
        pw.child(held, 0x10)
    for k, (a, size) in enumerate(BUFS):
        e.write(a, fill(n * 16 + k, size))
    o = Over()
    op = r.choice(OPS)
    v = n % 7
    if aim is True:
        op = ('pickup', 'pickup', 'pickup', 'person', 'door', 'chest', 'person')[v]
    elif aim == 2:
        op = ('pickup', 'pickup', 'pickup', 'person', 'door', 'person')[n % 6]
    elif aim == 3:
        op = ('door', 'door', 'door', 'chest', 'chest', 'chest')[n % 6]
    elif aim == 4:
        op = ('door', 'door', 'door', 'door', 'chest')[n % 5]
    elif aim == 6:
        op = 'chest'
    elif aim == 5:
        op = ('person', 'switch', 'switch', 'person')[n % 4]
    # the player: record, object, memberships
    o.w(0x195be0, 4, PL)
    o.w(0x195aa0, 4, PO)
    o.w(0x195bec, 4, CLS)
    o.z(PL + 0x16F, 0x1B * 4)  # nothing equipped
    o.w(PL + 0x20, 2, r.choice([r.randrange(20, 101), r.randrange(0, 300)]))
    o.w(PL + 0x81, 1, r.choice([1, 5, 10, 20, r.randrange(256)]))
    o.w(PL + 0x89, 1, r.choice([0, 0x40, r.randrange(256)]))
    o.w(PL + 0xEB, 2, r.choice([5, 30, 60, 95, 100, r.randrange(0x10000)]))
    o.w(PL + 0xF7, 2, r.choice([0, 20, 50, 100, r.randrange(0x10000)]))
    o.w(PL + 0x74, 4, r.choice([0x1234, r.getrandbits(32)]))
    # the item window (922F6) refuses above 8 and then deletes the pile's
    # contents: mostly let it open (by the case number - no draw from r)
    o.w(PL + 0x43, 1, (0, 0, 3, 8, 0, 9)[n % 6])
    nm = r.choice([0, 0, 1, 2])
    o.w(PO + 0x3F, 4, PM if nm else 0)
    o.w(PO + 0x43, 4, 0)
    o.w(PO + 0xCC, 4, r.choice([0, 500, 5000, r.getrandbits(20)]))
    for i in range(nm):
        a = PM + 0x80 * i
        link(o, a, 0xA, PO, PM + 0x80 * (i + 1) if i + 1 < nm else 0)
        o.w(a + 0x49, 1, r.choice([0, 1, 2, 3, 0x80, 0x81, r.randrange(256)]))
        o.w(a + 0x4A, 2, r.choice([0, 1, r.randrange(0x10000)]))
    # the clicked object and its contents
    kind = r.choice([2, 2, 0x12, 0x0C, r.randrange(256)])
    o.w(OBJ, 1, kind)
    o.w(OBJ + 0x43, 4, 0)
    o.w(OBJ + 0x37, 4, 0)
    o.w(OBJ + 0x3B, 4, 0)
    o.w(OBJ + 0x33, 4, 0)  # no partner (97101 gives one the item's id)
    nk = r.choice([0, 0, 1, 2, 4])
    o.w(OBJ + 0x3F, 4, CH if nk else 0)
    for i in range(nk):
        a = CH + 0x100 * i
        link(o, a, r.choice([2, 2, 2, 0x12, 9]), OBJ, CH + 0x100 * (i + 1) if i + 1 < nk else 0)
        o.w(a + 0x47 + 0x20, 2, r.choice([3, 0x17, 0x1C, 2, 4, r.randrange(30)]))
        o.w(a + 0x47 + 0x22, 2, r.choice([0, 0x12, r.randrange(40)]))
        o.w(a + 0x47 + 0x39, 4, r.choice([1, 10, 100, 5000, r.getrandbits(16)]))
    if op == 'lock':
        o.w(OBJ + 0x17, 2, r.choice([0, 1, 5, 10, 19, 20, 21, r.randrange(0x10000)]))
        if r.random() < 0.15:
            o.w(OBJ + 0x19, 2, e.u16(PL + 0xEB))  # already tried at this skill
        o.w(PL + 0x21E, 1, r.randrange(256))
    if op == 'pickup' or op == 'item':
        o.w(OBJ + 0x47 + 0x20, 2, r.choice([3, 0x17, 0x1C, 2, r.randrange(30)]))
        o.w(OBJ + 0x47 + 0x22, 2, r.choice([0, 0x12, r.randrange(40)]))
        o.w(OBJ + 0x47 + 0x39, 4, r.choice([1, 10, 100, 2000, 50000, r.getrandbits(16)]))
        o.w(OBJ + 0x47 + 0x31, 1, r.randrange(256))
    # the click
    o.w(0x196276, 1, r.choice([0, 1, 2, 3, 0, 2, 4, r.randrange(256)]))
    o.w(0x120290, 4, r.choice([0, 0x7F, 0x80, 0x81, 0x95, 0x96, 0x97, 0x9F, 0xA0, 0xFF, 0x100, 0x101,
                               r.randrange(0x200), r.getrandbits(32)]))
    o.w(0x195b48, 4, r.choice([0, 0, held]))
    # buildings
    o.w(REC + 0x14, 4, r.choice([e.u32(PL + 0x74), r.getrandbits(32)]))
    o.w(REC + 0x18, 1, r.choice(list(range(16)) + [r.randrange(256)]))
    o.w(CODE, 2, r.choice([0x1A2, 0x19A, 0x19E, 0x1A2, r.randrange(0x200)]))
    o.w(CODE + 2, 1, r.choice([9, 9, 0, r.randrange(256)]))
    o.w(0x195d3c, 4, r.choice([CODE, CODE, 0]))
    o.w(0x196271, 1, r.choice([1, 1, 0, 2]))
    o.w(0x1789fa, 1, r.choice([2, 2, 0, 1, 3]))
    o.w(0x196268, 1, r.randrange(62))
    # the [195A00] list
    o.w(0x195a00, 4, LIST)
    nl = r.choice([0, 1, 3])
    o.w(LIST + 0x3F, 4, LIST + 0x40 if nl else 0)
    for i in range(nl):
        a = LIST + 0x40 * (i + 1)
        o.w(a + 0x37, 4, LIST + 0x40 * (i + 2) if i + 1 < nl else 0)
        o.w(a + 0x49, 2, r.choice([7, 0x1234, r.randrange(0x10000)]))
    # picture for chests
    o.w(OBJ + 0x1B, 2, r.choice([0xD8 << 7 | r.randrange(128), 0x6600, r.randrange(0x10000)]))
    o.w(OBJ + 0x19, 2, r.choice([e.u16(OBJ + 0x19), 0x4000, 0]) if op == 'person' else e.u16(OBJ + 0x19))
    o.w(OBJ + 0x47 + 0x43, 1, r.choice([0, 5, 0x2A, 0x2B, 0x40, r.randrange(256)]))
    if op == 'feature':  # the game fills the regions' features at run time
        base = 0x18f061 + 0x50 * e.u8(0x196268)
        for i in range(0x1D):
            o.w(base + i, 1, r.choice([0, 0, 0, 1, r.randrange(256)]) if r.random() < 0.8 else 0)
    if op == 'door' and r.random() < 0.7:  # aim at the break-in paths
        o.w(0x196276, 1, r.choice([0, 2, 3]))
        o.w(0x120290, 4, r.choice([0, 0x40, 0x80]))
        o.w(0x195d3c, 4, CODE)
        o.w(CODE, 2, r.choice([0x1A2, 0x19A]))
        if r.random() < 0.7:
            o.w(REC + 0x14, 4, r.getrandbits(32))
    if op in ('creature', 'person', 'switch') and r.random() < 0.7:
        # aim at the attack's stealing and door paths (attack.rs): within
        # reach, mode 2 (stealing) or 0 (working a switch), a Pickpocket
        # and Streetwise around the rolls, a door's flags and lock
        o.w(0x196276, 1, r.choice([2, 2, 0]) if op == 'switch' else 2)
        o.w(0x120290, 4, r.choice([0, 0x40, 0x80]))
        o.w(PL + 0xF7, 2, r.choice([0, 5, 0x21, 0x50, 0x5F, 0x60, r.randrange(101)]))
        o.w(PL + 0xFD, 2, r.choice([0, 50, 100, r.randrange(101)]))
        o.w(PL + 0x89, 1, r.choice([0, 0x40, r.randrange(256)]))
        o.w(PL + 0x21E, 1, r.randrange(101))
        if op == 'person':
            o.w(OBJ + 0x19, 2, 0)
        if op == 'switch':
            o.w(OBJ + 0x15, 2, r.choice([0, 0x100, 0x40, r.randrange(0x10000)]))
            o.w(OBJ + 0x17, 2, r.choice([0, 0, 1, 5, 0x30, r.randrange(0x100)]))
    stale = r.choice([0, REC, r.getrandbits(32)])
    if op == 'door' and r.random() < 0.15:  # mode 1 on a ship's door: the stale word decides
        o.w(0x196276, 1, 1)
        o.w(0x195d3c, 4, CODE)
        o.w(CODE, 2, 0x19E)
        o.w(CODE + 2, 1, 9)
        stale = r.choice([0, REC])
    e.w32(STALE_SLOT, stale)
    door_bias = op == 'door' and r.random() < 0.7
    answers.update(npc=r.getrandbits(16), name=NAME, building=REC if door_bias else r.choice([REC, REC, 0]),
                   quest=1 if door_bias else r.choice([0, 1]), closed=1 if door_bias else r.choice([0, 1, 1]),
                   yes=r.choice([1, 1, 0, 2]), seen=r.choice([0, 0, 1]), hears=r.choice([0, 1]))
    ansline = '%x %x %x %x %x %x %x %x %x' % (answers['npc'], answers['name'], answers['building'],
                                              answers['quest'], answers['closed'], answers['yes'], stale,
                                              answers['seen'], answers['hears'])
    if aim == 5:
        # the area's people (41347 runs for real): the clicked object and
        # the held one, either a guard (picture 399) or not, in the open
        # (a dungeon, area 3, has nobody)
        o.w(0x199670, 4, OBJ)
        o.w(0x199674, 4, r.choice([held, 0]))
        o.w(0x1996f4, 4, r.choice([1, 2, 2]))
        o.w(held + 0x1b, 2, r.choice([399 << 7, (399 << 7) | 5, 398 << 7]))
        o.w(0x1789fa, 1, r.choice([0, 1, 1, 3]))
        if op == 'switch':
            # stealing at a locked door with no key, not the player's and
            # not an open shop (area isn't 2): 7425E picks the lock and
            # asks 41347 who saw
            o.w(0x196276, 1, 2)
            o.w(OBJ + 0x15, 2, 0)
            o.w(OBJ + 0x17, 2, r.choice([1, 5, 20]))
    if aim is True:
        # aimed cases, by the case number (no draw for the choice):
        # 0 pick-up of a childless object with byte [0] = 2 (75839's child
        #   test against its pointer, not 1);
        # 1 a bundle of arrows weighing exactly four times the carry limit
        #   (STR 20: 4 x 30 = 120 = 120 x 1), carried by a player with no
        #   gold or things: the limit's edge;
        # 2 / 3 the item taken / the person talked to belonging to a quest
        #   (a kind 0Eh child of [195A00] whose +47h word is the object's
        #   +26h byte): the events (4BBD8) reach it;
        # 4 a building's door with no building code ([195D3C] = 0) and low
        #   memory's word 1A2h (the quest-building test against 0, not 1);
        # 5 a chest (picture 6600h) with nothing in it and a parent whose
        #   low byte is not 0 (+3Fh read, not +40h);
        # 6 stealing from a person whose +19h has bit 0 set, bit 14 clear
        o.w(0x120290, 4, 0)
        if v in (0, 1, 2):
            o.w(OBJ, 1, 2)
            o.w(OBJ + 0x3F, 4, 0)
            o.w(OBJ + 0x47 + 0x20, 2, 2)
            o.w(OBJ + 0x47 + 0x22, 2, 0)
            o.w(OBJ + 0x47 + 0x39, 4, 1)
            o.w(PL + 0x20, 2, 100)
            o.w(PO + 0x3F, 4, 0)
            o.w(PO + 0xCC, 4, 0)
        if v == 0:
            o.w(0, 1, 2)
        if v == 1:
            o.w(PL + 0x20, 2, 20)
            o.w(OBJ + 0x47 + 0x20, 2, 3)
            o.w(OBJ + 0x47 + 0x22, 2, 0x12)
            o.w(OBJ + 0x47 + 0x31, 1, r.choice([120, 120, 119, 121]))
        if v in (2, 3):
            qid = r.choice([1, 5, 0x30])
            o.w(OBJ + 0x26, 1, qid)
            o.w(LIST + 0x3F, 4, LIST + 0x40)
            o.w(LIST + 0x40, 1, 0x0E)
            o.w(LIST + 0x40 + 0x37, 4, 0)
            o.w(LIST + 0x40 + 0x47, 2, qid)
        if v == 3:
            o.w(0x196276, 1, r.choice([0, 1, 3]))
        if v == 4:
            o.w(0x196276, 1, r.choice([0, 2, 3]))
            o.w(0x195d3c, 4, 0)
            o.w(0, 2, r.choice([0x1A2, 0x1A2, 0x19A]))
            o.w(2, 1, 9)
            answers.update(building=REC, quest=1, closed=1)
        if v == 5:
            o.w(0x196276, 1, r.choice([0, 2, 3]))
            o.w(OBJ + 0x1B, 2, 0x6600)
            o.w(OBJ + 0x3F, 4, 0)
            o.w(OBJ + 0x43, 4, r.choice([0x1000123, 0x30A0FF, 0]))
        if v == 6:
            o.w(0x196276, 1, 2)
            o.w(OBJ + 0x19, 2, r.choice([1, 0x4001, 3, 0x4000]))
        ansline = '%x %x %x %x %x %x %x %x %x' % (answers['npc'], answers['name'], answers['building'],
                                                  answers['quest'], answers['closed'], answers['yes'], stale,
                                                  answers['seen'], answers['hears'])
    if aim == 2:
        # aim block 2, by the case number (n % 6):
        # 0 / 1 the item taken belongs to a quest that find() reaches: the
        #   kind 0Eh object sits at LIST+80h (block 1 put it at +40h, inside
        #   LIST's own +3Fh dword, so its kind byte broke the link); its
        #   record holds 1-3 actions of kinds 3 (the item's resource: +20h
        #   = the item's +33h, 0), 4, 5, 2 - the event's kind, object and
        #   other words land in DGROUP;
        # 2 the quest list's first entry doesn't match and links past
        #   memory: find() faults inside 4BBD8's guard (the pick-up's ?);
        # 3 the same list under talking to a person (751DB's guard, ?);
        # 4 breaking into a building whose window pile 196120 has a child
        #   link past memory, the window refused (+43h above 8): deleting
        #   the pile's contents faults inside 922F6's guard (the ?);
        # 5 talking to a person of a quest find() reaches (events 1Ch,
        #   47h, 1 delivered)
        k = n % 6
        o.w(0x120290, 4, 0)
        qid = r.choice([1, 5, 0x30, 0x7F])
        q = LIST + 0x80
        if k in (0, 1, 2):
            o.w(OBJ, 1, 2)
            o.w(OBJ + 0x3F, 4, 0)
            o.w(OBJ + 0x47 + 0x20, 2, 2)
            o.w(OBJ + 0x47 + 0x22, 2, 0)
            o.w(OBJ + 0x47 + 0x39, 4, 1)
            o.w(PL + 0x20, 2, 100)
            o.w(PO + 0x3F, 4, 0)
            o.w(PO + 0xCC, 4, 0)
            o.w(OBJ + 0x26, 1, qid)
        if k in (3, 5):
            o.w(0x196276, 1, r.choice([0, 1, 3]))
            o.w(OBJ + 0x26, 1, qid)
            o.w(OBJ, 1, r.choice([8, 8, 0x12]))
        o.w(LIST + 0x3F, 4, q)
        o.w(q, 1, 0x0E)
        o.w(q + 0x37, 4, 0)
        o.w(q + 0x47, 2, qid if k in (0, 1, 5) else qid ^ 0x100)
        if k in (2, 3):
            o.w(q + 0x37, 4, r.choice([0xF0000000, 0x7FFFFF00, 0x2000010]))
        if k in (0, 1, 5):
            rec = q + 0x47
            na = r.choice([1, 2, 3, 0])
            o.w(rec + 0x20, 2, na)
            o.w(rec + 0x24 + 16, 2, 0x100)
            for i in range(na):
                act = rec + 0x100 + 0x57 * i
                o.w(act, 2, r.choice([3, 3, 4, 5, 2, 0x1C, 0x47, 1] if k == 5 else [3, 3, 3, 4, 5, 2]))
                o.w(act + 2, 2, r.choice([0, 0, 1]))
                o.w(act + 0x20, 4, r.choice([0, 0, OBJ, r.getrandbits(32)]))
                o.w(act + 0xD, 4, 0xFFFFFFFF)  # slot 0 'always': no task
                o.w(act + 0xF + 0xD, 4, 0xFFFFFFFF)
                o.w(act + 0x51, 2, 0xFFFF)
        if k == 4:
            o.w(0x196276, 1, r.choice([0, 2, 3]))
            o.w(0x195d3c, 4, CODE)
            o.w(CODE, 2, 0x1A2)
            o.w(REC + 0x14, 4, e.u32(PL + 0x74) ^ 1)
            o.w(0x1789fa, 1, r.choice([0, 1]))
            o.w(0x196120 + 0x3F, 4, r.choice([0xF0000000, 0x7FFFFF00]))
            o.w(PL + 0x43, 1, r.choice([9, 9, 0x20]))  # refused: 922F6 deletes the pile's contents
            answers.update(building=REC, quest=1, closed=1, yes=1)
        ansline = '%x %x %x %x %x %x %x %x %x' % (answers['npc'], answers['name'], answers['building'],
                                                  answers['quest'], answers['closed'], answers['yes'], stale,
                                                  answers['seen'], answers['hears'])
    if aim in (3, 6):
        # aim block 3, by the case number (n % 6) (aim block 6: always 3):
        # 0..2 a ship's door (mode 1, the stale word a record, code 19Eh/9):
        #   9A7B8 with the camera at CH, its parents up to a block (2Bh,
        #   +15h bit 0) at CH+100h - directly (0), one parent between (1),
        #   or a parent that is no block (2); the block's children at
        #   CH+180h.. are door markers 13h/14h, flats that are no marker,
        #   markers of another kind, and a child block whose list (at
        #   LIST+100h) holds markers; heights around the camera's, equal
        #   distances included;
        # 3 / 4 an empty chest outdoors on a world block whose +22h byte
        #   gives tables 9..0Eh (5FE55's extras; the chance at 186610 set);
        # 5 an empty chest in a dungeon, by the door's building record kind
        k = n % 6 if aim == 3 else 3
        o.w(0x120290, 4, 0)
        if k < 3:
            o.w(0x196276, 1, 1)
            o.w(0x195d3c, 4, CODE)
            o.w(CODE, 2, 0x19E)
            o.w(CODE + 2, 1, 9)
            stale = REC
            e.w32(STALE_SLOT, stale)
            cam, par, blk = CH, CH + 0x80, CH + 0x100
            o.w(0x195aa4, 4, cam)
            cy = r.choice([0, 0x100, -0x80, r.getrandbits(32)])
            for off, v in ((7, r.randrange(-0x400, 0x400)), (0xB, cy), (0xF, r.randrange(-0x400, 0x400))):
                o.w(cam + off, 4, v)
            o.w(cam + 0x43, 4, blk if k == 0 else par)
            o.w(par, 1, r.choice([0x2B, 0x22, 0]))
            o.w(par + 0x15, 2, 0 if k == 1 else 1)
            o.w(par + 0x43, 4, blk)
            o.w(blk, 1, 0x2B if r.random() < 0.85 else 0x2C)
            o.w(blk + 0x15, 2, r.choice([1, 3, 0x41]))
            o.w(blk + 0x43, 4, 0)
            kids = [CH + 0x180 + 0x80 * i for i in range(5)]
            o.w(blk + 0x3F, 4, kids[0])
            nlist = r.choice([0, 0, 2, 3])
            for i, a in enumerate(kids):
                last = i == len(kids) - 1
                o.w(a + 0x37, 4, 0 if last else kids[i + 1])
                o.w(a + 0x3F, 4, 0)
                o.w(a + 0x15, 2, 0)
                if last and nlist:
                    # a child block with its own list of 11h-byte entries
                    o.w(a, 1, 0x2B)
                    o.w(a + 0x47 + 1, 1, nlist)
                    o.w(a + 0x47 + 9, 4, LIST + 0x100)
                    o.w(a + 0x1F, 4, r.getrandbits(32))
                    for j in range(nlist):
                        ent = LIST + 0x100 + 0x11 * j
                        o.w(ent, 4, r.randrange(-0x300, 0x300))
                        o.w(ent + 4, 4, cy + r.choice([-0x40, 0x40, 0, -0x200, 0x200]))
                        o.w(ent + 8, 4, r.randrange(-0x300, 0x300))
                        o.w(ent + 0xC, 2, 0xC7 << 7 | r.choice([0x15, 0x16, 0x15, 0x16, 4]))
                    continue
                o.w(a, 1, 0x22)
                word = r.choice([0xC7 << 7 | 0x15, 0xC7 << 7 | 0x16, 0xC7 << 7 | 0x15, 0xC7 << 7 | 0x16,
                                 0xC7 << 7 | 0x17, 0xC6 << 7 | 0x15, 0x1234])
                o.w(a + 0x1B, 2, word)
                o.w(a + 7, 4, r.choice([e.u32(cam + 7), r.randrange(-0x300, 0x300)]))
                o.w(a + 0xB, 4, (cy + r.choice([-0x40, 0x40, 0, -0x200, 0x200, 0x7FFFFFFF])) & 0xFFFFFFFF)
                o.w(a + 0xF, 4, r.choice([e.u32(cam + 0xF), r.randrange(-0x300, 0x300)]))
        else:
            o.w(0x196276, 1, r.choice([0, 2, 3]))
            o.w(OBJ + 0x1B, 2, 0x6600)
            o.w(OBJ + 0x3F, 4, 0)
            o.w(PL + 0x81, 1, r.choice([1, 5, 20]))
            if k < 5:
                o.w(0x1789fa, 1, r.choice([0, 2, 3]))
                wb = CH + 0x300
                o.w(0x195bdc, 4, wb)
                b = r.choice([0, 4, 5, 8, 0xC, 0xD, 0x10, 0x11, 1, 7, 9, 0xA])
                if aim == 6:
                    b = r.choice([b_ for b_ in range(0x100) if 9 <= e.u8(0x1865f2 + b_) - 1 <= 0xE])
                o.w(wb + 0x22, 1, b)
                t = e.u8(0x1865f2 + b) - 1
                if 9 <= t <= 0xE:
                    o.w(0x186610 + t, 1, r.choice([0, 1, 50, 100, 100]) if aim != 6 else r.randrange(1, 100))
            else:
                o.w(0x1789fa, 1, 1)
                answers.update(building=r.choice([REC, REC, 0]))
                o.w(REC + 0x18, 1, r.choice(list(range(16))))
        ansline = '%x %x %x %x %x %x %x %x %x' % (answers['npc'], answers['name'], answers['building'],
                                                  answers['quest'], answers['closed'], answers['yes'], stale,
                                                  answers['seen'], answers['hears'])
    if aim == 4:
        # aim block 4, by the case number (n % 5): ships' doors whose block
        # holds 0 no door marker at all (markers of another kind, and a
        # child that is neither flat nor list) - both searches find
        # nothing; 1 door markers only in a child block's list (2Bh); 2
        # only in a dungeon block's list (38h: entries from +47h + the +1Bh
        # word * 42h, the count the +17h word); 3 markers 13h only (the
        # second search finds nothing); 4 an empty chest outdoors on a
        # world block whose +22h byte gives table 8, 9, 0Eh or 0Fh
        k = n % 5
        o.w(0x120290, 4, 0)
        if k < 4:
            o.w(0x196276, 1, 1)
            o.w(0x195d3c, 4, CODE)
            o.w(CODE, 2, 0x19E)
            o.w(CODE + 2, 1, 9)
            stale = REC
            e.w32(STALE_SLOT, stale)
            cam, blk, kid = CH, CH + 0x100, CH + 0x180
            o.w(0x195aa4, 4, cam)
            cy = r.choice([0, 0x100, -0x80])
            for off, v in ((7, r.randrange(-0x400, 0x400)), (0xB, cy), (0xF, r.randrange(-0x400, 0x400))):
                o.w(cam + off, 4, v)
            o.w(cam + 0x43, 4, blk)
            o.w(blk, 1, 0x2B)
            o.w(blk + 0x15, 2, 1)
            o.w(blk + 0x43, 4, 0)
            o.w(blk + 0x3F, 4, kid)
            o.w(kid + 0x37, 4, 0)
            o.w(kid + 0x3F, 4, 0)
            o.w(kid + 0x15, 2, 0)
            o.w(kid + 0x1F, 4, r.getrandbits(32))
            kinds = {0: [0x17, 4], 1: [0x15, 0x16, 0x17], 2: [0x15, 0x16, 0x17], 3: [0x15, 0x17]}[k]
            nent = r.choice([1, 2, 3, 4])
            if k == 0:
                o.w(kid, 1, r.choice([0x22, 0x10]))
                o.w(kid + 0x1B, 2, 0xC7 << 7 | 0x17)
                o.w(kid + 7, 4, r.randrange(-0x300, 0x300))
                o.w(kid + 0xB, 4, cy & 0xFFFFFFFF)
                o.w(kid + 0xF, 4, r.randrange(-0x300, 0x300))
                ents = None
            elif k in (1, 3):
                o.w(kid, 1, 0x2B)
                o.w(kid + 0x47 + 1, 1, nent)
                o.w(kid + 0x47 + 2, 1, r.choice([0, 9, 0x20]))
                o.w(kid + 0x47 + 9, 4, LIST + 0x100)
                ents = LIST + 0x100
            else:
                word = r.choice([0, 1, 2])
                o.w(kid, 1, 0x38)
                o.w(kid + 0x1B, 2, word)
                o.w(kid + 0x17, 2, nent)
                o.w(kid + 0x19, 2, r.choice([0, 9, 0x20]))
                ents = kid + 0x47 + 0x42 * word
            if ents is not None:
                for j in range(nent):
                    ent = ents + 0x11 * j
                    o.w(ent, 4, r.randrange(-0x300, 0x300))
                    o.w(ent + 4, 4, (cy + r.choice([-0x40, 0x40, 0, -0x200, 0x200])) & 0xFFFFFFFF)
                    o.w(ent + 8, 4, r.randrange(-0x300, 0x300))
                    o.w(ent + 0xC, 2, 0xC7 << 7 | r.choice(kinds))
        else:
            o.w(0x196276, 1, r.choice([0, 2, 3]))
            o.w(OBJ + 0x1B, 2, 0x6600)
            o.w(OBJ + 0x3F, 4, 0)
            o.w(PL + 0x81, 1, r.choice([1, 5, 20]))
            o.w(0x1789fa, 1, r.choice([0, 2, 3]))
            wb = CH + 0x300
            o.w(0x195bdc, 4, wb)
            b = r.choice([58, 59, 183, 36, 38, 45, 53, 135, 1, 11])
            o.w(wb + 0x22, 1, b)
            t = e.u8(0x1865f2 + b) - 1
            if 0 <= t < 0x100:
                o.w(0x186610 + t, 1, r.choice([100, 100, 50]))
        ansline = '%x %x %x %x %x %x %x %x %x' % (answers['npc'], answers['name'], answers['building'],
                                                  answers['quest'], answers['closed'], answers['yes'], stale,
                                                  answers['seen'], answers['hears'])
    if op == 'door':
        # 612A1 runs for real: the list from [19615F] (two objects at
        # LIST+200h/+280h) answers 'closed' - the first object's +17h word
        # matches [195D54] when the case wants it closed; by the case
        # number, no draw
        lst, want = LIST + 0x200, 0x1234 + n % 3
        o.w(0x195d54, 4, want)
        o.w(0x19615f, 4, lst)
        o.w(lst + 0x17, 2, want if answers['closed'] else want ^ 1)
        o.w(lst + 0x37, 4, lst + 0x80 if n % 4 == 0 else 0)
        if n % 4 == 0:
            o.w(lst + 0x80 + 0x17, 2, want ^ (n & 1))
            o.w(lst + 0x80 + 0x37, 4, 0)
    seed = r.getrandbits(32)
    if FORCE_SEED[0] is not None:
        seed = FORCE_SEED[0]
    LAST_SEED[0] = seed
    ROLLS.clear()
    if op == 'door' and r.random() < 0.3:
        # land the guards' roll (the call's first rand) exactly on 108 - Stealth
        first = (((seed * 0x41C64E6D + 0x3039) & 0xFFFFFFFF) >> 16) & 0x7FFF
        o.w(PL + 0xF7, 2, (0x6C - first % 256) & 0xFFFF)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    a1 = r.getrandbits(32)
    try:
        if op in ('lock', 'pickup', 'treasure'):
            res = e.call(ENTRY[op], eax=OBJ)
        elif op == 'enter':
            res = e.call(ENTRY[op], eax=OBJ, edx=REC, ebx=a1 ^ 0x5555)
        elif op == 'hasid':
            hid = r.choice([7, 0x1234, 0x10007, r.randrange(0x10000)])
            ansline += ' %x' % hid
            res = e.call(ENTRY[op], eax=hid)
        elif op == 'feature':
            res = e.call(ENTRY[op])
        else:
            res = e.call(ENTRY[op], eax=a1, edx=OBJ)
        res = '%x' % res
    except (emu.Fault, emu.Hang) as x:
        if os.environ.get('WHY'):
            sys.stderr.write('%d %s %s\n' % (n, op, x))
        res = 'fault'
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in BUFS) + ' %s %x' % (
        pw.digests(), e.u32(emu.RAND_SEED))
    if PRINT[0]:
        print('%d %s %x %x | %s | %s | %s | %s | %s' % (n, op, seed, a1, ' '.join(o.ops), ansline, res,
                                                       ' ; '.join(calls) or '-', ds))


for n in range(count):
    case(n, r)

# the aimed block (its own stream, after the random cases) - see case()
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 280):
    case(n, ra, aim=True)

# aim block 2 (its own stream, after block 1) - see case()
rb = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(count + 280, count + 280 + 240):
    case(n, rb, aim=2)

# aim block 3 (its own stream, after block 2) - see case()
rc = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 3)
for n in range(count + 520, count + 520 + 180):
    case(n, rc, aim=3)

# aim block 4 (its own stream, after block 3) - see case()
rd = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 4)
for n in range(count + 700, count + 700 + 120):
    case(n, rd, aim=4)

# aim block 5 (its own stream, after block 4): the area's people for
# 41347 - see case()
re5 = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 5)
for n in range(count + 820, count + 820 + 160):
    case(n, re5, aim=5)

# aim block 6 (its own stream, after block 5): 5FE55's own rolls landed on
# their edges - the chance roll exactly at the table's chance (<= vs <) or
# the < 4 roll exactly at 4 - by two passes: a measuring run finds the
# seed before the roll and how many draws lead to it; the case's seed is
# set so those draws arrive at a state whose roll is the edge (the LCG
# run backwards), checked by another measuring run (a few tries: an
# earlier draw may change the count); then the printed run
rf = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 6)
aimed6 = [0, 0]
for n in range(count + 980, count + 980 + 160):
    st = rf.getstate()
    PRINT[0], FORCE_SEED[0] = False, None
    case(n, rf, aim=6)
    which = n % 2  # 0: the chance roll, 1: the < 4 roll
    chance = None
    t = e.u8(0x1865f2 + e.u8(e.u32(0x195bdc) + 0x22)) - 1
    if 0 <= t < 0x100:
        chance = e.u8(0x186610 + t)
    want = chance if which == 0 else 4
    seed = None
    for attempt in range(8):
        if len(ROLLS) <= which:
            break
        seed0 = LAST_SEED[0]
        k = steps(seed0, ROLLS[which])
        if k is None:
            break
        while True:
            target = rf.getrandbits(32)
            if roll_of(target) == want:
                break
        cand = back(target, k)
        rf.setstate(st)
        FORCE_SEED[0] = cand
        case(n, rf, aim=6)
        if len(ROLLS) > which and roll_of(ROLLS[which]) == want:
            seed = cand
            break
    aimed6[which] += seed is not None
    rf.setstate(st)
    PRINT[0], FORCE_SEED[0] = True, seed
    case(n, rf, aim=6)
    FORCE_SEED[0] = None
sys.stderr.write('block 6: chance roll aimed %d of 80, < 4 roll aimed %d of 80\n' % tuple(aimed6))
