"""The quest interpreter 29958 (qcom.c) on synthetic quests (tests/qcom.rs).

Every case starts from one booted session with the object system started
(8D8CC) and, made by the original's 8DCE3 under the world root: the
player (block 300h), a container for given items, and 8 quest objects
(blocks 80h) - restored from a snapshot, not rebuilt. Then a list of
setup ops both sides replay ('f ADDR LEN SEED' fills with fill(),
'w ADDR HEX' writes) and one pass of the interpreter.

The routines other modules ported run for real (faction lookup and
reputation event with the membership lookup, catching and curing
diseases, the quest-object helpers, the clocks 2C5ED (their travel times
through travel.rs 9CEC4: the terrain 20057 is code answering a formula,
unlogged), qmisc's 310E1/3053E/30A6E/31658/319B6, and type 8's quest
loader 4BDB7:
here it meets a quest of the rolled name already running under the
quests' parent [195A00] (a buffer in the block's spare room), or finds no
such file - the data roots are left empty, so the set-up itself, tested
by gen_qinit.py, is not reached); every callee left unported is stubbed
and logged as 'ADDR args=ret'; the port's hook replays that log.

Line: case seed | ops | ok/fault | log | digests (the image's objects,
buffers, the used heap arena) and the seed after."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

QB, TASKREC, LOC, FAC, CLS, WHO, BDC, LAST, MARK = (
    0x300000, 0x310000, 0x330000, 0x340000, 0x350000, 0x360000, 0x361000, 0x362000, 0x363000)
BUFS = [(QB, 0x2000), (TASKREC, 0x100), (LOC, 0x400), (FAC, 0x100), (CLS, 0x100),
        (WHO, 0x40), (BDC, 0x40), (LAST, 0x40), (MARK, 0x40)]
IMAGE = (0x10000, 0x1B4000 - 0x10000)
GAP = (0x310100, 0x330000 - 0x310100)  # cleared per case, not digested  # the stack above is boot residue
ACT, CLK, SEC9 = QB + 0x100, QB + 0x1000, QB + 0x1800
FACID = 0x123

# stubs: address -> registers read; returns per address
STUBS = {
    0x7212B: 0, 0x3EDF4: 3,
    0x4BCA6: 1, 0x6AED1: 3, 0x6B072: 2,
    0x12B136: 0, 0x6D13E: 1, 0xC1500: 4, 0xA0040: 3, 0x4FF2E: 0,
    0x69938: 3,
    # 290DD, 292C5, 295BE, 29670, 297BA run for real (qhelp.rs): the sweep
    # 29670 asks for after a delete
    0x7DC28: 0,
    # the quest actions' own (qacts.rs: 340A2, 33764, 33EE7, 340F3, 341E7,
    # 3009A, 30275, 4C835..4C8CF, 30F63, 30FEF, 889DD, 4CE24 run for real):
    # the placement dispatch, a creature's outfit, the cast, the location
    # revealed
    0x78DDD: 1, 0x5ABE6: 3, 0x88213: 2,
    0x8661C: 2, 0x9B2E2: 1, 0x3F09F: 2, 0x7DE23: 1,
    # the item window 922F6 runs for real (invwin.rs): its drawing
    0x92349: 0,
    0x2001F: 0,
    # qmisc's callees (3053E, 31658, 319B6 run for real): the guild notes,
    # the area view and region loads, the place entered, the message box
    0x70624: 2, 0x1EE84: 1, 0x1F0C5: 0, 0x7CBA1: 1, 0x1DD39: 1, 0x86794: 1,
    # the ported routines' own unported callees
    0x1CF3E: 5, 0x58E15: 0, 0x4AB2F: 1, 0x1E34D: 1, 0x876AD: 4, 0x9A0A0: 3, 0x9A6D0: 2,
    0x86397: 0, 0x45E45: 1,
    # the rumour routines' (1D766, 1D8AD run for real; there is no RUMOR.DAT
    # under the hard-disk root here, so they stop at 6CE7E)
    0x4A748: 2, 0x3EC2A: 2, 0x2CE9E: 3, 0x342E3: 1,
    # the quest loader's (unreached here: no file is found)
    0x135D00: 3, 0x135E39: 0, 0xCDC99: 1, 0x62700: 3, 0x614FB: 1, 0x4D195: 1,
    0x60430: 2, 0x6077F: 2, 0x5F75B: 2, 0x77960: 3, 0x87F76: 4, 0x1E3D3: 2,
    0x50069: 1,
}
POPS = {0xA0040: 8, 0x1CF3E: 4}  # stack arguments the callee pops
REGS = ('eax', 'edx', 'ebx', 'ecx')

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
log, answers = [], random.Random(0)
# the session every case starts from (tests/qcom.rs builds the same)
e.call(0x8d8cc)
world = e.u32(0x195AC4)
PLAYER_OBJ = e.call(0x8dce3, eax=world, edx=0, ebx=0x300)
CONTAINER = e.call(0x8dce3, eax=world, edx=0, ebx=0x40)
OBJS = [e.call(0x8dce3, eax=world, edx=0, ebx=0x80) for _ in range(8)]
MEMB = e.call(0x8dce3, eax=PLAYER_OBJ, edx=0, ebx=0x0D)  # a guild membership's place
# the four inventory containers 97101 sorts items into
for k in range(4):
    e.w32(0x1959d8 + 4 * k, e.call(0x8dce3, eax=world, edx=0, ebx=0x10))
PLAYER = PLAYER_OBJ + 0x47
# a clock's travel time (2C5ED: 2FF2C, 9CEC4) asks the terrain at every
# step: 20057 answers ((x >> 12) ^ (z >> 11)) % 9 (gen_travel.py's code,
# counting its calls at TERMS, which no digest covers); the test answers
# the same unlogged
TERMS = 0x7f0000
e.write(0x20057, bytes.fromhex('5251' '89d1' 'c1e90b' 'c1e80c' '31c8' '31d2' 'b909000000' 'f7f1' '89d0'
                               'ff05') + struct.pack('<I', TERMS) + bytes.fromhex('595ac3'))
snap = dos.Snapshot(e, d)


def stub(addr, n):
    def fn(m):
        # the checked memset is stubbed only where qcom clears the VGA page
        # (type 32h, at 2A6BD); the ported routines' own calls run for real
        if addr == 0xA0040 and m.u32(m.reg('esp')) != 0x2A6C2:
            return emu.PASS
        args = [m.reg(x) for x in REGS[:min(n, 4)]] + [m.stack_arg(i) for i in range(n - 4)]
        if addr == 0x45E45:
            ret = answers.choice([0, MARK])
        elif addr in (0x8661C, 0x1EE84, 0x77960):
            ret = answers.choice([0, 1, 1])
        elif addr == 0x6D13E:
            ret = answers.getrandbits(32)
        else:
            ret = 0
        m.set_reg('eax', ret)
        m.pop_args = POPS.get(addr, 0)
        if addr == 0x12B136:
            m.w8(0x12ac00, 0)  # the input event taken: the button let go
        log.append('%x %s=%x' % (addr, ','.join('%x' % v for v in args), ret))
    e.stub(addr, fn)


for a, n in STUBS.items():
    stub(a, n)


def stale(m):
    # 3053E's error line reads [ebp-1Ch], which only an earlier pass of
    # its loop sets: logged as a call of 306C5 (the read) with no arguments
    v = m.u32(m.reg('ebp') - 0x1c)
    log.append('306c5 =%x' % v)
    return emu.PASS


e.stub(0x306c5, stale)

# the chance rolls at 295BE's and 29670's compares (EAX, EDX: the roll % 100)
# for aimed2's ties; ties holds (op index, address, format) of the chance
ties, rolls = [], []
e.stub(0x2961e, lambda m: rolls.append(m.reg('eax') & 0xFFFFFFFF) or emu.PASS)
e.stub(0x29711, lambda m: rolls.append(m.reg('edx') & 0xFFFFFFFF) or emu.PASS)


def apply(ops):
    for op in ops:
        p = op.split(' ')
        if p[0] == 'f':
            e.write(int(p[1], 16), fill(int(p[3]), int(p[2], 16)))
        else:
            e.write(int(p[1], 16), bytes.fromhex(p[2]))


def w(ops, addr, fmt, *v):
    ops.append('w %x %s' % (addr, struct.pack(fmt, *v).hex()))


NUMS = [-1, -2, 0, 1, 2, 3, 5, 9, 10, 50, 99, 100, 101, 0x8000, 360, 1439]
TYPES = list(range(0x58)) + [6, 7, 0x10, 0x1F, 0x1D, 0x25, 0x34, 0x35, 0x43, 0x4D, 0x4F, 0x52, 0x54,
                             0x13, 0x39, 0x3E, 0x41, 0x50, 0x2A, 0x8]

# the aimed block (its own stream, after the random cases): one action of
# the types qacts.rs runs, set up so their paths are reached - a site
# record (+10h a quest object whose id the quest maps' root carries), the
# twins, world people of the quest (kind 12h, +26h the quest's number,
# +1Dh the person's), spell records of the action's number, locations of
# its id
AIM = int(sys.argv[5]) if len(sys.argv) > 5 else 300
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
SITE, SPELLREC = QB + 0x1C00, QB + 0x1900


def aimed(ops):
    ty = ra.choice([0, 0x16, 0x21, 0x1E, 0x1E, 0x27, 0x45, 0x45, 0x44, 0x1B, 0x22, 0x23, 0x2E, 0x30])
    a = ACT
    w(ops, QB + 0x20, '<h', 1)
    w(ops, a, '<HH', ty, ra.choice([0, 0, 0, 2]))
    w(ops, a + 6 + 7, '<i', -1)          # slot 0: always
    w(ops, a + 0x51, '<H', 0xFFFF)       # no message when marked done
    # the task records the ring and the roll set (slots 1-4); the fields
    # below reuse slots 1-3's tails, so they are written after
    for kk in range(1, 5):
        w(ops, a + 6 + 15 * kk + 1, '<I', TASKREC + 4 * ra.randrange(64))
        w(ops, a + 6 + 15 * kk + 7, '<i', ra.choice([-1, -2, 0, 1, 5]))
    obj = ra.choice(OBJS)
    w(ops, a + 0x20, '<I', obj)
    w(ops, a + 0x25, '<I', ra.choice([SITE, SITE, SITE, 0]))
    j, k = ra.choice(OBJS), ra.choice(OBJS)
    w(ops, SITE + 0x10, '<I', j)
    oid = ra.choice([0x10000 | ra.randrange(0x10000), ra.getrandbits(32)])
    w(ops, j + 0x1F, '<I', oid)
    w(ops, 0x1959A8, '<I', k)
    w(ops, k + 0x1F, '<I', oid if ra.random() < 0.8 else ra.getrandbits(32))
    w(ops, k + 0x37, '<I', 0)
    w(ops, obj, '<B', ra.choice([2, 0x12, 0x41, 0, ra.randrange(256)]))
    w(ops, obj + 0x33, '<I', ra.choice([0, 0, ra.choice([x for x in OBJS if x != obj])]))
    w(ops, a + 0x1C, '<i', ra.choice([-1, -1, 0, 1]))
    w(ops, a + 0x2F, '<I', ra.choice(OBJS + [ra.choice(OBJS)]))
    # the quest's number (a byte people carry at +26h) and the people
    qn = ra.randrange(256)
    w(ops, QB, '<h', qn)
    w(ops, 0x199764, '<I', QB)
    pid = ra.randrange(0x10000)
    w(ops, obj + 0x1D, '<H', pid)
    for o in OBJS:
        if o != obj and ra.random() < 0.6:
            w(ops, o, '<B', 0x12)
            w(ops, o + 0x26, '<B', qn if ra.random() < 0.8 else ra.randrange(256))
            w(ops, o + 0x1D, '<H', pid if ra.random() < 0.7 else ra.randrange(0x10000))
        elif o != obj and ra.random() < 0.5:
            # not a person, though of the quest and the person id
            w(ops, o + 0x26, '<B', qn)
            w(ops, o + 0x1D, '<H', pid)
    # the object's flags (hide/show), and sometimes a child (placing
    # renames its children too)
    w(ops, obj + 0x16, '<B', ra.randrange(256))
    if ra.random() < 0.4:
        x = ra.choice([o for o in OBJS if o != obj])
        w(ops, obj + 0x3F, '<I', x)
        w(ops, x + 0x37, '<I', 0)
        w(ops, x + 0x43, '<I', obj)
    # spell records of the action's number
    num = ra.randrange(256)
    w(ops, a + 0x2B, '<i', num)
    w(ops, 0x195B04, '<I', SPELLREC)
    hit = ra.randrange(8)
    for i in range(8):
        rec = SPELLREC + 0x59 * i
        w(ops, rec + 0x2F, '<B', ra.choice([0, 1, 1]) if i != hit else 1)
        w(ops, rec + 0x49, '<B', num if i == hit else ra.randrange(256))
    # locations: one of the action's id among them (889DD)
    lid = ra.randrange(1 << 20)
    w(ops, a + 0x3A, '<i', lid)
    nloc = ra.choice([0, 3, 10, 20])
    w(ops, 0x196A28, '<i', nloc)
    if nloc:
        at = ra.randrange(nloc)
        w(ops, LOC + 0x11 * at, '<I', lid | (ra.randrange(4096) << 20))


# the second aimed block (its own stream, after the first): one action of
# the types qhelp.rs runs (2Bh, 11h, 9, 57h, 46h), its objects set up so
# their paths are reached - twins inside buildings (kind 2Bh with +15h
# bit 0, kind 2Fh places, the world kind 1) of ids like the player's,
# building records (the world block's +2Bh list), items carried by the
# player or not, the times and chances due or not
AIM2 = int(sys.argv[6]) if len(sys.argv) > 6 else 300
rb = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)


def aimed2(ops):
    ty = rb.choice([0x2B, 0x2B, 0x11, 0x11, 0x9, 0x9, 0x57, 0x57, 0x46, 0x46])
    a = ACT
    w(ops, QB + 0x20, '<h', 1)
    w(ops, a, '<HH', ty, 0)
    w(ops, a + 6 + 7, '<i', -1)          # slot 0: always
    w(ops, a + 0x51, '<H', 0xFFFF)       # no message when marked done
    o1, o2, o3, o4, o5, o6, o7, o8 = rb.sample(OBJS, 8)
    # the player's parent (WHO + 43h, past WHO's buffer, so no case clears
    # it): written by every case here, the world unless 2Bh sets it below
    # (placing near the player makes a child of it)
    w(ops, WHO + 0x43, '<I', world)
    bid = rb.randrange(0x10000)

    def building(o, kind=None, bit=None):
        w(ops, o, '<B', kind if kind is not None else rb.choice([0x2B, 0x2B, 0x2F, 1, 0x12]))
        w(ops, o + 0x15, '<H', bit if bit is not None else rb.choice([1, 1, 0, 0x8001]))
        w(ops, o + 0x1F, '<I', bid if rb.random() < 0.6 else rb.getrandbits(32))
        w(ops, o + 0x1B, '<H', rb.choice([rb.randrange(12), 0xFFFF]))
    # slot 1's task record (set_slot), not 'always'
    w(ops, a + 0x15, '<B', rb.choice([0, 1]))
    w(ops, a + 0x16, '<I', TASKREC + 4 * rb.randrange(64))
    w(ops, a + 0x1C, '<i', rb.choice([0, 1, 5, -1 if rb.random() < 0.1 else 2]))
    if ty == 0x2B:
        w(ops, a + 0x2F, '<I', rb.choice([o1, o1, o1, 0]))
        w(ops, o1 + 0x33, '<I', rb.choice([o2, o2, o2, 0]))
        # the twin up to a building (maybe through a plain parent or a
        # kind-2Fh place) or nothing
        w(ops, o2, '<B', rb.choice([0x12, 0x2F, 0x2B]))
        w(ops, o2 + 0x15, '<H', rb.choice([0, 1]))
        w(ops, o2 + 0x43, '<I', rb.choice([o3, o3, o4, 0]))
        building(o3)
        w(ops, o3 + 0x43, '<I', rb.choice([o4, 0]))
        building(o4, kind=rb.choice([0x2B, 1]), bit=1)
        w(ops, o4 + 0x43, '<I', 0)
        # the player's parents
        w(ops, WHO + 0x43, '<I', rb.choice([o5, o5, o4, 0]))
        building(o5)
        w(ops, o5 + 0x43, '<I', rb.choice([o6, 0]))
        building(o6, kind=rb.choice([0x2B, 1, 0x12]), bit=1)
        w(ops, o6 + 0x43, '<I', 0)
    elif ty == 0x11:
        w(ops, a + 0x20, '<I', o1)
        w(ops, o1 + 0x33, '<I', rb.choice([o2, o2, o2, 0]))
        w(ops, o2, '<B', rb.choice([0x12, 0x2B]))
        w(ops, o2 + 0x15, '<H', rb.choice([0, 1]))
        w(ops, o2 + 0x43, '<I', rb.choice([o3, o3, 0]))
        building(o3, kind=rb.choice([0x2B, 0x2B, 1]), bit=rb.choice([1, 1, 0]))
        w(ops, o3 + 0x43, '<I', rb.choice([o4, 0]))
        building(o4, kind=rb.choice([0x2B, 1]), bit=1)
        w(ops, o4 + 0x43, '<I', 0)
        w(ops, a + 0x2B, '<B', rb.randrange(256))
        w(ops, a + 0x3A, '<I', rb.choice([0, 60, 1440, rb.getrandbits(32)]))
        # the records: the world block's +2Bh list (1Ah bytes each), some of
        # kind 0Fh (no lock)
        w(ops, BDC + 0x2B, '<I', LOC)
        for i in range(12):
            w(ops, LOC + 0x1A * i + 0x18, '<B', rb.choice([0xF, 0, 3, rb.randrange(256)]))
    elif ty in (0x9, 0x57):
        clock = rb.choice([rb.getrandbits(32), rb.randrange(1440 * 400)])
        w(ops, 0x195BF4, '<I', clock)
        w(ops, a + 0x49, '<i', rb.choice([0, -1, 1, 2, 5]))
        gap = rb.choice([0, 1, 60, 1440])
        w(ops, a + 0x2B, '<I', gap)
        w(ops, a + 0x53, '<I', (clock - gap + rb.choice([0, 0, 1, -1, 100])) & 0xFFFFFFFF)
        # the chance (295BE a word at +38h, 29670 a dword at +3Ah)
        # the case's first roll (its seed's next rand % 100) as the chance
        # itself half the time: the tie
        roll = ((((seed * 0x41C64E6D + 0x3039) & 0xFFFFFFFF) >> 16) & 0x7FFF) % 100
        tie = rb.random() < 0.5
        chance = roll if tie else rb.choice([-1, 0, 50, 99, 100, 200, roll - 1, roll + 1])
        if ty == 0x9:
            w(ops, a + 0x38, '<h', chance)
        else:
            w(ops, a + 0x3A, '<i', chance)
        if tie:
            # the earlier actions draw too, so the seed's first roll is
            # seldom the one compared: a probe run reads the roll at the
            # compare and the case is run again with the chance set to it
            ties.append((len(ops) - 1, a + (0x38 if ty == 0x9 else 0x3A), '<h' if ty == 0x9 else '<i'))
        # +16h: a record whose byte +4 counts the creatures (295BE) or
        # whose +0Ah names the creature (29670), +20h the creature
        rec = TASKREC + 4 * rb.randrange(32)
        w(ops, a + 0x16, '<I', rec)
        w(ops, rec + 4, '<B', rb.choice([0, 1, 2, 3]))
        w(ops, rec + 0xA, '<I', o1)
        w(ops, a + 0x20, '<I', o1)
        w(ops, o1 + 0x33, '<I', rb.choice([0, 0, o2]))
        w(ops, o2, '<B', rb.choice([0x22, 0x22, 0x12]))
        w(ops, o2 + 0x37, '<I', 0)
        w(ops, o2 + 0x3F, '<I', 0)
        w(ops, o2 + 0x43, '<I', o3)
        w(ops, a + 0x25, '<I', 0)
        w(ops, 0x187CA8, '<B', rb.choice([0, 1]))
    else:  # 46h: slots 2-4's items carried by the player
        car = rb.choice(OBJS)
        # no carrier at all now and then: a walk that runs out matches it
        w(ops, 0x195AA0, '<I', car if rb.random() < 0.7 else 0)
        w(ops, car + 0x43, '<I', 0)
        for k in range(2, 5):
            s = a + 15 * k
            w(ops, s + 0xD, '<i', rb.choice([-1, 0, 0, 1]))
            it = rb.choice([x for x in OBJS if x != car] + [0])
            w(ops, s + 0x11, '<I', it if rb.random() < 0.95 else 0x96969696)
            if it:
                tw = rb.choice([x for x in OBJS if x not in (car, it)])
                w(ops, it + 0x33, '<I', rb.choice([tw, tw, tw, 0, 0x96969696]))
                # the twin under the carrier, under something else, or loose
                par = rb.choice([car, car, car, rb.choice(OBJS), 0])
                w(ops, tw + 0x43, '<I', par if par != tw else 0)

for n in range(count + AIM + AIM2):
    seed = r.getrandbits(32)
    answers.seed(n)
    ops = ['f %x %x %d' % (a, size, n * 16 + k) for k, (a, size) in enumerate(BUFS)]
    ops.append('f %x 300 %d' % (PLAYER, n * 16 + 10))
    # nothing equipped: the cure's equipment off/on (94E25/94F31) runs for real
    w(ops, PLAYER + 0x16F, '<27I', *[0] * 27)
    ops += ['f %x 80 %d' % (o + 0x47, n * 1000 + i) for i, o in enumerate(OBJS)]
    nact = r.randrange(0, 12)
    nclk, n9 = r.randrange(0, 5), r.randrange(0, 7)
    # quest header and the record-size table
    w(ops, QB, '<hh', r.randrange(0, 300), r.choice([0, 0, r.randrange(1, 400)]))
    w(ops, QB + 0xF, '<B', r.choice([0, 2, r.randrange(256)]))
    w(ops, QB + 0x1C, '<h', nclk)
    w(ops, QB + 0x20, '<hh', nact, n9)
    # sections: items 0, places 3, people 4, clocks 6, actions 8, tasks 9
    w(ops, QB + 0x24, '<h', 0x400)
    w(ops, QB + 0x24 + 6, '<hh', 0x700, 0xA00)
    w(ops, QB + 0x24 + 12, '<h', 0x1000)
    w(ops, QB + 0x24 + 16, '<hh', 0x100, 0x1800)
    w(ops, 0x199788, '<h', 0x13)
    w(ops, 0x199788 + 6, '<hh', 0x14, 0x18)
    w(ops, 0x199788 + 12, '<h', 0x21)
    w(ops, 0x199788 + 16, '<hh', 0x57, 8)
    for i in range(nact):
        a = ACT + 0x57 * i
        ty = r.choice(TYPES)
        flags = r.choice([0, 0, 0, 1, 2, 6, r.randrange(0x10000)])
        w(ops, a, '<HH', ty, flags)
        for k in range(5):
            s = a + 6 + 15 * k
            ptr = r.choice([0, TASKREC + 4 * r.randrange(64), TASKREC + 4 * r.randrange(64)])
            w(ops, s, '<BI', r.randrange(256), ptr)
            w(ops, s + 7, '<i', r.choice(NUMS + [r.randrange(-5, 400)]))
        w(ops, a + 0x20, '<I', r.choice([0, r.choice(OBJS)]))
        w(ops, a + 0x2F, '<I', r.choice([0, r.choice(OBJS)]))
        w(ops, a + 0x51, '<H', r.choice([0xFFFF, r.randrange(0x400), 0x8000 | r.randrange(0x400)]))
        if r.random() < 0.4:  # small record indices for hide/show, clocks
            for o in (0x1C, 0x2B, 0x3A):
                w(ops, a + o, '<i', r.choice([-1, 0, 1, 2, 3, 5]))
        if r.random() < 0.3:  # type 54h's period / 19h's countdown
            w(ops, a + 0x2B, '<i', r.choice([0, 1, 2, 7, 60, 1440]))
        if ty == 8 and r.random() < 0.8:  # a quest file number among the running one's
            lo = r.choice([1, 2, 3])
            w(ops, a + 0x1C, '<i', lo)
            w(ops, a + 0x2B, '<i', lo + r.choice([0, 0, 1]))
        if ty == 4 and r.random() < 0.7:
            # hand-over (3053E): items in slots 1-4 (+20h, +2Fh, +3Eh, +4Dh),
            # some unused (-1 at +1Ch, +2Bh, +3Ah, +49h), some missing
            for k in range(1, 5):
                w(ops, a + 15 * k + 0xD, '<i', r.choice([-1, 0, 1, 5]))
                w(ops, a + 15 * k + 0x11, '<I', r.choice(OBJS + OBJS + [0]))
        if ty == 0x53 and r.random() < 0.7:
            # 319B6: a place of the location table (LOC, 11h-byte entries)
            w(ops, a + 0x3A, '<i', r.choice([r.randrange(5), 0xFFFFF, r.randrange(1 << 20)]))
            w(ops, a + 0x20, '<I', r.choice(OBJS))
        if ty == 0x2A and r.random() < 0.7:  # region events: start, end, or swap
            ev = r.randrange(0x14)
            w(ops, a + 0x1C, '<i', 101)
            w(ops, a + 0x2B, '<i', ev)
            w(ops, a + 0x3A, '<i', r.choice([0x8000, ev, r.randrange(0x14)]))
    for i in range(nclk):
        c = CLK + 0x21 * i
        w(ops, c + 2, '<H', r.choice([0, 2, 0x40, 0x42, 0x82, r.randrange(0x10000)]))
        w(ops, c + 0x1D, '<I', r.randrange(6))
        if r.random() < 0.7:
            # a clock 2C5ED can run: kind 0-5, a length range, its targets
            # as small record numbers (or objects, bit 400h), the clocks
            # around it (+0Dh started, +11h length) near the time
            fl = r.choice([0x40, 0x48, 0x41, 0x44, 0x40 | r.randrange(0x800), r.randrange(0x10000)])
            w(ops, c + 2, '<HB', fl, r.randrange(256))
            w(ops, c + 4, '<Bii', r.choice([0, 1, 2, 3, 4, 5, 5, 6]), r.choice(NUMS), r.choice(NUMS))
            w(ops, c + 0xD, '<II', r.choice([0, r.getrandbits(32)]), r.choice([0, 1, 60, 1440, r.getrandbits(32)]))
            w(ops, c + 0x15, '<II', r.choice([0, 1, 2, 3, r.choice(OBJS)]), r.choice([0, 1, 2, 3, r.choice(OBJS)]))
    # place (section 3, +0Ch) and person (section 4, +10h) records naming
    # objects, at world positions; some objects listed far (+23h)
    for k in range(4):
        w(ops, QB + 0x700 + 0x14 * k + 0xC, '<I', r.choice(OBJS + [OBJS[0], 0]))
        w(ops, QB + 0xA00 + 0x18 * k + 0x10, '<I', r.choice(OBJS + [OBJS[1], 0]))
    for i in range(n9):
        s = SEC9 + 8 * i
        w(ops, s + 2, '<BBI', r.choice([0, 0, 1]), r.randrange(256), r.randrange(6))
    for o in OBJS:
        w(ops, o, '<B', r.choice([0x41, 0, r.randrange(256)]))
        w(ops, o + 0x19, '<h', r.choice([0, FACID, 0xF0, r.randrange(1, 400)]))
        w(ops, o + 0x59, '<h', r.choice([0, FACID, 0xF0, r.randrange(1, 400)]))
        w(ops, o + 0x1B, '<H', r.randrange(12))
        # a partner other than itself (a self-partner deletes freed memory)
        w(ops, o + 0x33, '<I', r.choice([0, r.choice([x for x in OBJS if x != o])]))
        w(ops, o + 0x71, '<H', r.choice([0, 0x200, r.randrange(0x10000)]))
        w(ops, o + 7, '<i4xi', r.randrange(0x200000, 0x7E00000), r.randrange(0x200000, 0x3E00000))
        w(ops, o + 0x23, '<B', r.choice([4, 7, 0xA, 0xC, 0xE, 0, 1, r.randrange(256)]))
        w(ops, o + 0x47 + 0x43, '<h', r.choice([-1, 0, 1]))
        # 97101 sorts items by group, letters of credit (1Bh kind 0) aside
        w(ops, o + 0x47 + 0x20, '<HH', r.choice([0x1B, r.randrange(30)]), r.choice([0, 1, r.randrange(0x10000)]))
        if r.random() < 0.5:  # the world's id kind: the quest-map marker path
            w(ops, o + 0x21, '<H', 0xFFFF)
    for i in range(40):
        w(ops, LOC + 0x11 * i + 0xC, '<B', r.choice([0xFF, 0, 1]))
        if r.random() < 0.3:  # small place numbers (low 20 bits) for 319B6
            w(ops, LOC + 0x11 * i, '<I', r.randrange(5) | (r.randrange(4096) << 20))
    # 3053E: a tutorial quest's name, the item records (section 0, 13h
    # bytes, +0Bh the item) of a small count, the mode-4 container
    if r.random() < 0.15:
        ops.append('w %x %s' % (QB + 6, r.choice([b'L0A01L00', b'o0a0al00', b'L0A01L01']).hex()))
    if r.random() < 0.7:
        w(ops, QB + 0x10, '<h', r.choice([0, 1, 3, 8, -1]))
        for k in range(3):
            w(ops, QB + 0x400 + 0x13 * k + 0xB, '<I', r.choice(OBJS + [0]))
    w(ops, 0x195B20, '<I', r.choice([CONTAINER, PLAYER_OBJ]))
    # 30A6E: the item icons (10 slots of 0Ah at 195A14; +2 nonzero in use)
    # and the four pictures 195D04.. plus 195D14 (records stepped by
    # their +0Ah word)
    used = r.choice([0, 0, 1, 3, 9, 10])
    for k in range(10):
        w(ops, 0x195A14 + 10 * k + 2, '<I', r.getrandbits(32) | 1 if k < used else 0)
    w(ops, 0x195D04, '<5I', *[LOC + 0x20 * k for k in range(5)])
    for k in range(32):
        w(ops, LOC + 0x20 * k + 0xA, '<H', r.choice([0, 4, 0x14, r.randrange(0x40)]))
    # 31658: the street conditions, mostly met
    if r.random() < 0.5:
        w(ops, 0x19629E, '<B', 0)
        w(ops, 0x195B14, '<I', 0)
        w(ops, 0x1962A8, '<B', 0)
        w(ops, 0x1789FA, '<B', r.choice([1, 1, 1, 0]))
        w(ops, BDC + 0x22, '<B', r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0x80]))
        # 196280 against the player's race (+43h, 8 a vampire: the fill
        # rarely makes one; a vampire's cure 6691F reads a stale record)
        w(ops, 0x196280, '<B', r.choice([1, 1, 1, 0]))
    w(ops, FAC + 0x1D, '<h', r.randrange(-100, 101))
    w(ops, FAC + 0x36, '<B', r.choice([0, 1, 4, 5, 9]))
    # one faction: the tree, no family, allies/enemies none or itself
    w(ops, FAC + 0x21, '<H', r.choice([FACID, FACID, 0xF0]))
    w(ops, FAC + 0x38, '<' + 'I' * 9, *[r.choice([0, 0, FACID]) for _ in range(6)], 0, 0, 0)
    w(ops, 0x19672C, '<I', FAC)
    w(ops, 0x196710, '<I', 1)
    w(ops, 0x195BEC, '<I', CLS)
    w(ops, 0x195AA0, '<I', PLAYER_OBJ)
    w(ops, 0x196A8C, '<I', r.choice([0, 1, 1]))
    # containers: alternating parents, so the group's slot shows ([1959DC] is slot 1)
    w(ops, 0x1959D8, '<' + 'I' * 40, *([CONTAINER, PLAYER_OBJ] * 20))
    # the player's membership (kind 0Ah: guild byte, faction id) or nothing
    w(ops, MEMB, '<B', r.choice([0x0A, 0x0A, 0]))
    w(ops, MEMB + 0x47, '<BBBH', r.randrange(10), 0, r.choice([0x80, 0x81, 0, r.randrange(256)]),
      r.choice([FACID, 0xF0, r.randrange(400)]))
    w(ops, PLAYER + 0x81, '<B', r.randrange(1, 40))
    w(ops, PLAYER + 0x89, '<I', 0)
    w(ops, 0x1952EC, '<' + 'B' * 32, *[r.choice([0, 0, 1, r.randrange(256)]) for _ in range(32)])
    clock = r.choice([r.getrandbits(32), r.randrange(0, 518400 * 3), 1440 * r.randrange(400)])
    w(ops, 0x195BF4, '<I', clock)
    # clocks right at their end (2C5ED: run out only once past it)
    for i in range(nclk):
        if r.random() < 0.3:
            ln = r.choice([0, 1, 60, 1440])
            w(ops, CLK + 0x21 * i + 0xD, '<II', (clock - ln - r.choice([0, 0, 1, -1])) & 0xFFFFFFFF, ln)
    w(ops, 0x196274, '<B', r.choice([0, 0, 0, 4, 0x10, 0x13]))
    region = r.choice([r.randrange(62), 0x1F])
    w(ops, 0x196268, '<B', region)
    # some region events already running (flags at 18F044 + 50h*region)
    w(ops, 0x18F044 + 0x50 * region + 0x1D, '<' + 'B' * 0x2F,
      *[r.choice([0, 0, 1]) for _ in range(0x2F)])
    w(ops, 0x196298, '<B', r.choice([0, 1]))
    w(ops, 0x196271, '<B', r.randrange(5))
    w(ops, 0x1940DA, '<B', r.choice([0, 0x20, r.randrange(256)]))
    w(ops, 0x199768, '<I', r.choice([0, LAST]))
    w(ops, LAST + 0x3F, '<I', r.choice([0, 1]))
    w(ops, 0x195AA4, '<I', WHO)
    w(ops, WHO + 7, '<i4xi', r.randrange(0x200000, 0x7E00000), r.randrange(0x200000, 0x3E00000))
    w(ops, 0x195BDC, '<I', BDC)
    w(ops, 0x195BE0, '<I', PLAYER)
    w(ops, 0x196A9C, '<I', LOC)
    w(ops, 0x196A28, '<i', r.choice([0, 3, 20, 40]))
    # the quests' parent (block +1E00h): no quest, or one running from a
    # file of a small number (type 8 then loads nothing)
    qp, qo = QB + 0x1E00, QB + 0x1E80
    w(ops, 0x195A00, '<I', qp)
    w(ops, qp + 0x3F, '<I', r.choice([0, qo]))
    w(ops, qo, '<B', 0xE)
    w(ops, qo + 0x37, '<I', 0)
    ops.append('w %x %s' % (qo + 0x4D, (r.choice(['s', 'S']) + '%07d' % r.choice([1, 2, 3, 9])).encode().hex()))
    w(ops, 0x12AC00, '<B', 0)
    ties.clear()
    if count + AIM > n >= count:
        aimed(ops)
    elif n >= count + AIM:
        aimed2(ops)
    if ties:
        k, at, fmt = ties[0]
        rolls.clear()
        snap.restore()
        for a, size in BUFS:
            e.write(a, bytes(size))
        e.write(GAP[0], bytes(GAP[1]))
        apply(ops)
        e.w32(emu.RAND_SEED, seed)
        answers.seed(n)
        try:
            e.call(0x29958, eax=QB, budget=20_000_000)
        except (emu.Fault, emu.Hang):
            pass
        if rolls:
            ops[k] = 'w %x %s' % (at, struct.pack(fmt, rolls[0]).hex())
        answers.seed(n)
    snap.restore()
    for a, size in BUFS:
        e.write(a, bytes(size))
    # the gap after the task records: a clock's record index past the
    # section reads there (clock_target), so no case may leave anything
    e.write(GAP[0], bytes(GAP[1]))
    apply(ops)
    e.w32(emu.RAND_SEED, seed)
    log.clear()
    try:
        e.call(0x29958, eax=QB, budget=20_000_000)
        res = 'ok'
    except (emu.Fault, emu.Hang) as x:
        if os.environ.get("QCOM_DEBUG"):
            sys.stderr.write("%d: %s %s\n" % (n, x, log[-3:]))
        # a spent budget stopped anywhere: 'hang', the result only
        res = 'hang' if isinstance(x, emu.Hang) else 'fault'
    top = d.arena
    ds = ['%08x' % fnv(e.read(*IMAGE))] + ['%08x' % fnv(e.read(a, s)) for a, s in BUFS]
    ds.append('%08x' % fnv(e.read(0x1000000, top - 0x1000000)))
    print('%d %x | %s | %s | %s | %s %x' % (n, seed, ' ; '.join(ops), res, ' ; '.join(log) or '-',
                                           ' '.join(ds), e.u32(emu.RAND_SEED)))
