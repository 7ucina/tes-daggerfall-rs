"""The game's frame (tests/frame.rs, src/frame.rs): 1025B run for several
frames in a row on one world, with the player's figures 10585, the view
10B11 and the shake 10EA6 inside it.

A pool-backed world (harness/poolworld.py), made in this order every
case: the player (300h) and its containers, the camera (80h), four
creatures (300h), a weapon (6Bh) and a message buffer (100h, for
[195C44]) under the world. Bodies get
fill(seed) bytes, then the case's writes (the creatures' fields as
gen_ai.py makes them, the hands' weapon state as gen_attack.py, the
frame's globals; under the player an active spell (59h) and a
lycanthropy (50h), under the vehicle-to-be a thing (10h)). Low memory is put back as booted every case. Each
frame then takes its own writes (the input: ticks, the frame's length,
the keys and modes) and runs 1025B.

What runs for real is what the port runs (src/frame.rs): 1025B, 10585,
10B11, 10EA6, the screens' frames 3B59E, 59C84, 6A75C and 6B6BB (their
opening, closing and loading stubbed), the guards 40F7F/40C87, real time 4AB52 (time passing,
its callees stubbed as harness/timestubs.py does), the sweep of the
objects about the player 7DC28 (src/sweep.rs), the creatures 61E9B,
303F1, 70496, 8DD46, the weapon 72E85 with the swing 733AD and what it
reaches, breath 72517. Every other routine they call is stubbed here
("addr args", hex, into one log): registers in order, the 7 dwords at
EBX for 2257C, the 3 at EDX for C2000; 13F4B and CE70D fill their
buffer (EBX, ECX) from the case's answers; each stub answers EAX from
its queue (0 when empty), 7E350 EDX too. The words 63512 and 2D62F find
uninitialised in their frames are read at each call (stale).

Line: n | writes | answers | frame writes ; ... | stale | per frame:
result calls digests xngine seed ; ... (xngine: the digest of the view
C23B8..C23CF, C287D..C2880, 12B508 and 132F58)"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from unicorn import UC_HOOK_CODE as UC_HOOK_CODE_  # noqa: E402
import hangprobe  # noqa: E402
import inputcase  # noqa: E402
import timestubs  # noqa: E402
import bound  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
bound.install(e, 0x724dc, 64)  # the pass-out recursion (gen_rest.py)
# a quest's random place that fits no location (87E68, inside 4C242's
# load) draws for ever: stopped at the 301st draw of the run, where the
# port gives up (area::DRAW_LIMIT, Machine::count_bound) - a bound line
bound.count(e, 0x87e68, 300)
# a glyph of height 0 (a font the case's state leaves unloaded) draws rows
# until a write faults - hundreds of millions of instructions in the
# original, over the budget: both sides stop at the 20001st row of a call
# (src/screen.rs ROW_LIMIT, as gen_glyphs.py) - a bound line
bound.count(e, 0x12dcf8, 20_000, reset_at=0x12dc44)
# PART 2 (gen_frame2.py) is a second set of cases from its own stream,
# printed to frame2.txt, so regen_check runs the two halves in parallel
PART = globals().get('PART', 1)
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
# PART 'main' (gen_mainloop.py, mainloop.txt): main's loop 10010 run one
# turn per frame (101BE back to 101BE) instead of 1025B alone - the frame,
# then (unless [195D7C] < 0 sends it through 50E3F and the restart) the
# frame counter CE7BB and the input 425F2 (src/mainloop.rs); its own
# stream
r = random.Random({1: SEED, 2: SEED * 1000 + 7, 'main': SEED * 1000 + 9}[PART])
count = int(sys.argv[4]) if len(sys.argv) > 4 else 300
BUDGET = 40_000_000
LOW = e.read(0, 0x10000)
KINDS = 0x18487E
HUDZ = 0x1F00000

# PART 2's creature block (after its random cases, its own stream): the
# sweep's 2599F makes its creature with 78566 run whole, so the monster
# data must be there - MONSTER.BSA and CLASS00..18.CFG in the disk tables,
# MONSTER.BSA open at [195AC8] (as gen_creature.py's session). Made once
# here, before any stub (6D13E, the path builder, is one), and kept as a
# second snapshot; tests/frame.rs makes the same with the port's
# disk::add_file / archive::open after its restore. 135D00 answers a
# texture record at TEX (zeros, written each case).
MON_NAME, MON_FILES, MON_DIRS, TEX = 0x3F0000, 0x360000, 0x368000, 0x370000
mon_snap = None
if PART == 2:
    e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    for a_, v_ in ((0x1A49FC, MON_DIRS), (0x1A49F8, MON_DIRS), (0x1A49F4, MON_FILES), (0x1A4A00, MON_FILES),
                   (0x1A4A08, 0)):
        e.w32(a_, v_)
    for f_ in ['MONSTER.BSA'] + ['CLASS%02d.CFG' % i for i in range(19)]:
        e.write(MON_NAME, f_.encode() + b'\0')
        e.call(0x6D491, eax=MON_NAME)
    e.write(MON_NAME, b'dummy\0')
    e.call(0x6D430, eax=MON_NAME)
    e.write(MON_NAME, b'MONSTER.BSA\0')
    e.w32(0x195AC8, e.call(0x12e04, eax=MON_NAME, edx=0, ebx=0))
    mon_snap = dos.Snapshot(e, pw.d)
    pw.restore()

# the stubbed callees and their argument counts (as the port passes them)
ARGS = {
    0x138e4: 1, 0x1b470: 2, 0x1df7f: 1, 0x23c72: 2, 0x23d16: 0, 0x287bd: 2, 0x28c72: 0,
    0x2f369: 1, 0x2f3fa: 1, 0x2fa97: 0, 0x310e1: 2, 0x3478d: 0, 0x3ec2a: 1,
    0x3f09f: 1, 0x3f557: 0, 0x3fc4b: 0, 0x3fcbd: 0, 0x401f1: 1, 0x4083a: 3, 0x40afd: 0, 0x40fc1: 1, 0x410d7: 1,
    0x41347: 0, 0x4259c: 1, 0x42f0f: 1, 0x45e45: 1, 0x4d195: 1, 0x50c23: 0, 0x5a9f8: 2,
    0x5aae4: 3, 0x5b107: 3, 0x5b772: 2, 0xcd20e: 3, 0x5f75b: 2, 0x601ed: 2, 0x60430: 2, 0x6077f: 2,
    0x614fb: 1, 0x64589: 2, 0x65937: 2, 0x67d4f: 0, 0x68c06: 0, 0x6987b: 0,
    0x698ec: 0, 0x69938: 3, 0x69b7f: 0, 0x69d36: 0, 0x6a54b: 1, 0x6cb53: 1, 0x70370: 2, 0x7242f: 1,
    0x76b50: 0, 0x77960: 3, 0x77a23: 0, 0x77b9e: 0, 0x797e2: 2, 0x7cb4f: 1, 0x7cba1: 1, 0x7cc66: 0,
    0x7e097: 0, 0x7e441: 1, 0x7fa4b: 0, 0x80051: 0, 0x82df6: 0, 0x86794: 1, 0x86b0b: 1, 0x87281: 1,
    0x88a68: 0, 0x4a6b5: 3, 0xc3fcb: 0, 0xc3a60: 1, 0x96f95: 1, 0x99a37: 0, 0x9a6d0: 2, 0x9a915: 2, 0xc2043: 3, 0xc2d81: 2,
    0xc2e05: 0, 0xc2ff5: 0, 0xc808d: 4, 0xc9c70: 0, 0xcb381: 3, 0xcb39a: 4, 0xcb473: 2, 0xcdc99: 1, 0xce6d4: 2,
    0x12a4f0: 0, 0x12a870: 1, 0x12b136: 0, 0x12db50: 1, 0x12f79c: 0, 0x135d00: 3, 0x135e39: 0, 0x135e90: 0,
    0x136ab4: 0, 0x137000: 4, 0x137725: 2, 0x13e600: 0, 0x144d00: 4, 0x14b45b: 2,
    # the sweep 7DC28's (src/sweep.rs): the floor, a missile's frame, a
    # queued hit (its creature making 78566 runs)
    0x2455d: 1, 0x5c448: 2, 0x5abe6: 3,
    # the cursor pick 13F4B (run for real from the swing, src/attack.rs):
    # XnGine's record at a screen point; the flash 2F490 (src/missile.rs):
    # a picture's record and showing the new object
    0x12a608: 2, 0x135de4: 2, 0x7e31c: 1,
    # 1025B's other systems
    0x26476: 0, 0x3533f: 0, 0x78235: 0, 0xcdb7a: 3, 0x4bae2: 0, 0x44e89: 0,
    0x92903: 0, 0x685ec: 0,
    # the four screens' frames run for real (src/frame.rs: the character
    # sheet 3B59E, the book reader 59C84, the logbook 6A75C, the bank
    # 6B6BB): what they open (answering 0: not open), close, load and draw
    # outside the ports
    0x3b1f3: 1, 0x3b436: 0, 0x59e2b: 0, 0x5a1c8: 1, 0x6a683: 1, 0x6a852: 0, 0x6b376: 1, 0x6b510: 0,
    0x6c29b: 2,
    # a spell effect's pending step 8B080 runs for real (framemisc.rs):
    # Recall's anchor set (7E0FB), the return there (876AD, 7E14E)
    0x7e0fb: 1, 0x876ad: 4, 0x7e14e: 1,
    # the conversation screen 14EA8, click.c's screens 75968, 75BF2, 76826 and their popup 75101, the text panel
    # 7CD98 and the rumour ticker 13C56 run for real (src/talkscreen.rs,
    # clickscreen.rs, panel.rs, ticker.rs)
    # the spellbook 4193C, options 433DA, the item maker 56004 and the
    # magic-item list 5D876 run for real (their ports), as do 2F992,
    # 3CFB9, 3CA57, 76AF4 and 30D02 (src/framemisc.rs): the spellbook's
    # opening (answering 0: not open); the rest below
    0x417c8: 1,
    # the travel map's frame 9AC43 runs for real (src/travelmap.rs): its
    # opening (answering 0: not open)
    0x9a993: 1,
    # the rest screen 7193D's (and 7212B's)
    0x143914: 1, 0x8c4e4: 1, 0x6d13e: 1, 0xc1500: 4, 0x4ff2e: 0, 0x66b7a: 0, 0x66c5b: 0,
}
REGS = ('eax', 'edx', 'ebx', 'ecx')
# what the frame writes outside DGROUP: XnGine's view (C23B8..C23CF), the
# sky's words C287D/C287F, 12B508 and 132F58
XN = [(0xc23b8, 0x18), (0xc287d, 4), (0x12b508, 1), (0x132f58, 1)]
calls = []
q = {}
stales = {0x63512: [], 0x2d62f: [], 0x78566: [], 0x13f4b: []}


def answer(a):
    v = q.get(a)
    return v.pop(0) if v else 0


# the flash 2F490 runs for real: the heading and the point ahead it takes
# (C808D, CE70D) are XnGine's, run for real inside it (the port's
# text::heading, missile::ahead)
FLASH = (0x2f490, 0x2f62c)


def plain(addr, n):
    def fn(m):
        if addr == 0xc808d and FLASH[0] <= m.u32(m.reg('esp')) < FLASH[1]:
            return emu.PASS
        if addr == 0x7242f and 0x71606 <= m.u32(m.reg('esp')) < 0x717ec:
            return emu.PASS  # an hour's rest (71606, the port's) changes fatigue for real
        args = [m.reg(x) for x in REGS[:n]]
        calls.append(' '.join('%x' % v for v in [addr] + args))
        if addr == 0x12b136:  # the mouse event taken: the button let go
            m.w8(0x12ac00, 0)
        m.set_reg('eax', answer(addr))
    return fn


def door(m):
    # 99922 a door started, from the links' 6480F only (src/linkframe.rs):
    # answered from the case's queue; elsewhere it runs
    if not 0x6480f <= m.u32(m.reg('esp')) < 0x6530c:
        return emu.PASS
    calls.append(' '.join('%x' % v for v in [0x99922, m.reg('eax'), m.reg('edx')]))
    m.set_reg('eax', answer(0x99922))


def collide(m):
    """2257C(obj, 0, &to, flag): the 7 dwords at EBX."""
    to = m.reg('ebx')
    v = [m.reg('eax'), m.reg('edx')] + [m.u32(to + 4 * i) for i in range(7)] + [m.reg('ecx')]
    calls.append(' '.join('%x' % x for x in [0x2257c] + v))
    m.set_reg('eax', answer(0x2257c))


def aim(m):
    """C2000(from, &to, out): the 3 dwords at EDX."""
    to = m.reg('edx')
    v = [m.reg('eax')] + [m.u32(to + 4 * i) for i in range(3)] + [m.reg('ebx')]
    calls.append(' '.join('%x' % x for x in [0xc2000] + v))
    m.set_reg('eax', answer(0xc2000))


def filler(addr, n, reg, k):
    """A routine filling k dwords at `reg` from its answers."""
    def fn(m):
        if FLASH[0] <= m.u32(m.reg('esp')) < FLASH[1]:
            return emu.PASS
        args = [m.reg(x) for x in REGS[:n]]
        calls.append(' '.join('%x' % v for v in [addr] + args))
        out = m.reg(reg)
        for i in range(k):
            m.w32(out + 4 * i, answer(addr))
        m.set_reg('eax', 0)
    return fn


def clock(m):
    """7E350: EDX:EAX."""
    calls.append('7e350 %x %x' % (m.reg('eax'), m.reg('edx')))
    m.set_reg('eax', answer(0x7e350))
    m.set_reg('edx', answer(0x7e351))


def with_stack(addr, k=1):
    """144F68, 144FB4 and 7CA85: four registers and a stack argument (ret
    4); 144ED8 two (ret 8)."""
    def fn(m):
        args = [m.reg(x) for x in REGS] + [m.stack_arg(i) for i in range(k)]
        calls.append(' '.join('%x' % v for v in [addr] + args))
        m.set_reg('eax', answer(addr))
        m.pop_args = 4 * k
    return fn


def vga(m):
    """The checked memset only where it clears the VGA page (7212B's
    movies): the four registers and two stack arguments (ret 8)."""
    if m.reg('eax') != 0xA0000:
        return emu.PASS
    args = [m.reg(x) for x in REGS] + [m.stack_arg(0), m.stack_arg(1)]
    calls.append(' '.join('%x' % v for v in [0xa0040] + args))
    m.pop_args = 8


def staler(addr, off):
    def fn(m):
        stales[addr].append(m.u32(m.reg('esp') - off))
        return emu.PASS
    return fn


timestubs.install(e, calls, skip=(0x3ec2a, 0x7cba1, 0x4bae2))
# the callees with answers queued per case (q below), and the two plain()
# special-cases, stay Python stubs; the rest log their arguments and
# return 0 natively (stubhook), the same lines in the same order
ANSWERED = {0x23c72, 0x40afd, 0x12a870, 0xc808d, 0x12a608, 0x77960, 0x7e350, 0xce6d4, 0x7242f, 0x12b136,
            0x135d00}
# main's loop runs the input 425F2, which uses 42F0F, 135E90 and 9A915 for real
# (src/input.rs): stubbed only outside it, below
INPUT_REAL = {0x42f0f, 0x135e90, 0x9a915} if PART == 'main' else set()
# the links' 6480F (src/linkframe.rs) passes 3F09F (message id, 1) and
# 65937 (target, 0, which, 0) whole; the frame's other callers one and two
LINK_ARGS = {0x3f09f: 2, 0x65937: 4}


# stubs that run for real from one caller: 6CB53 loads 78566's CLASSnn.CFG
# (the port's creature::create loads it with disk::load_file); every other
# caller's load stays a stub. Only PART 2's creature block reaches it.
REAL_FROM = {0x6cb53: lambda ret: 0x78566 <= ret < 0x78b8a,
             # ... and the path its finder 6CD6E builds (reached only from there)
             0x6d13e: lambda ret: 0x6cd6e <= ret < 0x6cdab}


def linked(addr, n):
    def fn(m):
        k = LINK_ARGS[addr] if 0x6480f <= m.u32(m.reg('esp')) < 0x6530c else n
        calls.append(' '.join('%x' % v for v in [addr] + [m.reg(x) for x in REGS[:k]]))
        m.set_reg('eax', 0)
    return fn


for a, n in ARGS.items():
    if a in INPUT_REAL:
        continue
    if a in LINK_ARGS:
        e.stub(a, linked(a, n))
    elif a in ANSWERED:
        e.stub(a, plain(a, n))
    else:
        e.record(a, '%x' % a, calls, regs=REGS[:n], set_eax=0, unless=REAL_FROM.get(a))
e.stub(0x2257c, collide)
e.stub(0x99922, door)
e.stub(0xc2000, aim)

# the screens run for real (above): what they reach outside the ports,
# stubbed only from them. Options' opening 4330A: 7EE38 and 6B2E2; a click
# on its buttons (17B790's handlers, from 433DA; 434F2 runs for real when
# escape closes it, from 43414). Training (3CA57): 4AB2F, time passing.
# options' picture: OPTN00I0.IMG at OPTN_AT (every case), 6CB53's answer
# to its name 170EDB
OPTN_AT = 0x1F40000
OPTN = open(os.path.join(sys.argv[2], 'ARENA2', 'OPTN00I0.IMG'), 'rb').read()
OPTN += bytes(0x10000 - len(OPTN))
_load = e.hooks[0x6cb53]


def load(m):
    if m.reg('eax') == 0x170edb:
        calls.append('6cb53 170edb')
        m.set_reg('eax', OPTN_AT)
        return None
    return _load(m)


e.stub(0x6cb53, load)
OPTION_HANDLERS = sorted({e.u32(0x17b798 + 0xc * i) for i in range(10)})
for a_, range_ in [(0x7ee38, (0x4330a, 0x433da)), (0x6b2e2, (0x4330a, 0x433da)),
                   (0x4ab2f, (0x3ca57, 0x3cca3))] + [(h_, (0x433da, 0x4359c)) for h_ in OPTION_HANDLERS]:
    e.record(a_, '%x' % a_, calls, regs=(), set_eax=0,
             unless=lambda ret, r_=range_, a_=a_: not r_[0] <= ret < r_[1] or (a_ == 0x434f2 and ret == 0x43414))


# The waits on escape still down (options 4333B, 43500; the magic-item
# list 5D911; the item maker 56073, 560F0, 561E6): the keyboard interrupt
# lets it go, logged as the routine's address (the port's hook call).
def spin(uc, a, size, _):
    if e.u8(0x142309) != 0:
        e.flush_logs()
        calls.append('%x' % a)
        e.w8(0x142309, 0)


# (and click.c's 75A83, 75D0D, 76970, the conversation's 15F5C and 14FCE)
for a_ in (0x4333b, 0x43500, 0x5d911, 0x56073, 0x560f0, 0x561e6, 0x37740, 0x75a83, 0x75d0d, 0x76970, 0x15f5c, 0x14fce,
           0x8fc87):
    e.uc.hook_add(UC_HOOK_CODE_, spin, begin=a_, end=a_)

# The links' five ported callees run for real when the links call them
# (linkframe.rs's LinkHooks defaults; the frame's adapter no longer
# answers them): the door 99922, damage 2E914, the diseases 65A8C and
# 65937 from 6480F, the effect's applier 89035 from 6546F. While one of
# them runs, the stubs follow linkframe.rs's `Via` (as gen_linkframe.py
# does): what the port calls by address is logged with its arguments and
# answered; anything else the original calls runs for real, as the port
# runs it (death 2ECBE, the guards 40AFD/40FC1, the flash 2F3FA ...).
LINK_SITES = {0x64fe6: 0x99922, 0x65017: 0x99922, 0x65054: 0x99922, 0x65091: 0x99922,
              0x6511f: 0x2e914, 0x651b9: 0x65a8c, 0x651fb: 0x65937, 0x654d4: 0x89035}
LINK_RETS = {s + 5 for s in LINK_SITES}
# Via's by-address callees and the arguments it passes (gen_linkframe.py)
VIA = {0x69938: 3, 0x3f09f: 2, 0x5aae4: 3, 0x64589: 2, 0x1b470: 2, 0x2f490: 3, 0x797e2: 2, 0x3edf4: 3,
       0x7de23: 1, 0x96f95: 1, 0x67270: 0, 0x5a9f8: 2, 0x601ed: 2, 0x2f369: 1, 0x5b772: 2, 0x20c87: 1,
       0xcd53c: 0, 0x65937: 2, 0x6328f: 4, 0x7cba1: 1}
inlink = [0]
link_stats = {}  # entries per callee (FRAME_LINKSTATS=1 prints them)


def link_entry(addr):
    old = e.hooks.get(addr)

    def fn(m):
        if inlink[0] == 0 and m.u32(m.reg('esp')) in LINK_RETS:
            inlink[0] = 1
            link_stats[addr] = link_stats.get(addr, 0) + 1
            return emu.PASS
        return old(m) if old else emu.PASS
    e.stub(addr, fn)


def link_left(uc, addr, size, _):
    inlink[0] = 0


def via(addr):
    old = e.hooks.get(addr)

    def fn(m):
        if inlink[0]:
            calls.append(' '.join('%x' % v for v in [addr] + [m.reg(x) for x in REGS[:VIA[addr]]]))
            m.set_reg('eax', answer(addr))
            return None
        return old(m) if old else emu.PASS
    e.stub(addr, fn)


def real_inside(addr):
    """A stub the port's ported callees run for real: it passes inside them."""
    old = e.hooks[addr]

    def fn(m):
        if inlink[0]:
            return emu.PASS
        return old(m)
    e.stub(addr, fn)


for a in VIA:
    via(a)
for a in set(LINK_SITES.values()):
    link_entry(a)
for a in sorted(LINK_RETS):
    e.uc.hook_add(UC_HOOK_CODE_, link_left, begin=a, end=a)
# the frame's stubs reached inside the five that the port runs for real
for a in (0x40afd, 0x40fc1, 0x2f3fa):
    real_inside(a)


def pick_entry(m):
    """13F4B runs for real (the swing's cursor pick): the buffer 733AD
    passes and the two dwords its stack held there are kept (stale), since
    below the view 13F4B leaves them and 733AD reads them back."""
    out = m.reg('ebx')
    stales[0x13f4b] += [out, m.u32(out), m.u32(out + 4)]
    return emu.PASS


e.stub(0x13f4b, pick_entry)
e.stub(0xce70d, filler(0xce70d, 3, 'ecx', 3))
e.stub(0x7e350, clock)
e.stub(0x144f68, with_stack(0x144f68))
# the active spells' icons 5CB47 and the view's pictures 5CE17 run (the
# port's spellbook::effect_icons and hud::draw); XnGine draws them
e.stub(0x144fb4, with_stack(0x144fb4))
e.stub(0x144ed8, with_stack(0x144ed8, 2))
e.stub(0x7ca85, with_stack(0x7ca85))
e.stub(0xa0040, vga)


def vga_copy(m):
    """The checked memcpy only where the court (2118B, below) copies to the
    VGA page (crime.c's pictures to a screen [143550] left at A0000h: in
    this flat layout game code, the memcpy's own): as vga()."""
    if m.reg('eax') != 0xA0000 or inside[0] != 0x2118b:
        return emu.PASS
    args = [m.reg(x) for x in REGS] + [m.stack_arg(0), m.stack_arg(1)]
    calls.append(' '.join('%x' % v for v in [0xa1023] + args))
    m.pop_args = 8


e.stub(0xa1023, vga_copy)


# a call of address 0 (a handler never set) runs into low memory and never
# returns: stopped on arriving there, a bound line (the port's ByCall stops
# the frame at a call of 0)
def at_zero(uc, a, size, _):
    e.bounded = '0'
    uc.emu_stop()


e.uc.hook_add(UC_HOOK_CODE_, at_zero, begin=0, end=0)
e.stub(0x63512, staler(0x63512, 0x10))


# PART 2's creature block plants the class word (every one found in these
# worlds is 0): a class index 0..12h (CLASSnn.CFG) or 13h (no such file)
plant = []


def creature_stale(m):
    # 78566's class word [ebp-1Ch] when the sweep's 2599F makes a creature
    # (the guards' calls pass their own)
    if m.u32(m.reg('esp')) == 0x25af9:
        if plant:
            m.w32(m.reg('esp') - 0x20, plant.pop(0))
        stales[0x78566].append(m.u32(m.reg('esp') - 0x20))
    return emu.PASS


e.stub(0x78566, creature_stale)
e.stub(0x2d62f, staler(0x2d62f, 0x30))

if PART == 'main':
    from unicorn import UC_HOOK_CODE, UcError
    from unicorn.x86_const import UC_X86_REG_EFLAGS
    state = {'input': False, 'head': 0}

    def into_input(uc, addr, size, _):
        state['input'] = addr == 0x1021e

    e.uc.hook_add(UC_HOOK_CODE, into_input, begin=0x1021e, end=0x1021e)
    e.uc.hook_add(UC_HOOK_CODE, into_input, begin=0x10223, end=0x10223)

    def at_head(uc, addr, size, _):
        state['head'] += 1
        if state['head'] >= 2:
            uc.emu_stop()

    e.uc.hook_add(UC_HOOK_CODE, at_head, begin=0x101be, end=0x101be)

    def main_only(addr, n):
        """Main's own callees, stubbed where 10010 calls them (elsewhere
        the frame's stub, if any)."""
        old = e.hooks.get(addr)

        def fn(m):
            if not 0x10010 <= m.u32(m.reg('esp')) < 0x1025b:
                return old(m) if old else emu.PASS
            calls.append(' '.join('%x' % v for v in [addr] + [m.reg(x) for x in REGS[:n]]))
            m.set_reg('eax', answer(addr))
        return fn

    def input_only(addr, n, k=0):
        """The input's hooks (src/mainloop.rs Via): stubbed inside 425F2,
        real elsewhere (or the frame's stub, if any: 417C8 from the
        spellbook's frame); 42F0F, 135E90 and 9A915 the other way round."""
        old = e.hooks.get(addr)

        def fn(m):
            if state['input'] == (addr in INPUT_REAL):
                return old(m) if old else emu.PASS
            args = [m.reg(x) for x in REGS[:n]] + [m.stack_arg(i) for i in range(k)]
            calls.append(' '.join('%x' % v for v in [addr] + args))
            m.set_reg('eax', answer(addr))
            m.pop_args = 4 * k
        return fn

    for a, n in {0x5db95: 1, 0x12b47e: 2, 0x81425: 0, 0x2b5ef: 0, 0xcdd81: 1, 0x13a52: 0, 0xc7f00: 0,
                 0x50e3f: 0, 0x3a3ce: 1, 0x4ab2f: 1, 0x12a254: 1, 0xce8c4: 0}.items():
        e.stub(a, main_only(a, n))
    for a, n in {0x417c8: 1, 0x7d53f: 1, 0x41e7d: 1, 0x4bc43: 2, 0x58e15: 2, 0x728d2: 0, 0x4ff57: 1,
                 0x7b222: 1, 0x9a993: 1, 0x784ee: 0, 0x26904: 0, 0x5d486: 0, 0x717ec: 0, 0x438df: 0,
                 0x5d74a: 0, 0x98651: 0, 0x45f25: 0, 0x45f8f: 0, 0x12b49e: 2, 0x42f0f: 1, 0x135e90: 0,
                 0x9a915: 2}.items():
        e.stub(a, input_only(a, n))
    e.stub(0x7ca1f, input_only(0x7ca1f, 4, 1))
    e.stub(0x8deb4, input_only(0x8deb4, 4, 3))
    e.uc.ctl_flush_tb()
    # what the loop writes outside DGROUP besides the frame's: CE7BB's
    # count, tick and average, the frames per second, [12B504]
    XN += [(0xcde06, 12), (0x12aa04, 4), (0x12b504, 1)]

    def iterate():
        """101BE back to 101BE in 10010's frame (its locals at EBP-48h..)."""
        esp = emu.STACK_TOP - 0x400
        for x, v in dict(eax=0, edx=0, ebx=0, ecx=0, esi=0, edi=0, ebp=esp + 0x58, esp=esp).items():
            e.set_reg(x, v)
        e.uc.reg_write(UC_X86_REG_EFLAGS, 0x202)
        e.fault = None
        e.exited = None
        state['head'] = 0
        state['input'] = False
        e.begin_bound()
        try:
            e.uc.emu_start(0x101be, emu.RET_MAGIC, count=BUDGET)
        except UcError as x:
            raise emu.Fault(e.fault or str(x))
        if e.exited is not None:
            raise emu.GameExit(e.exited)
        if e.bounded is not None:
            raise emu.Bound(e.bounded)
        if state['head'] < 2:
            if hangprobe.ON:
                hangprobe.probe(e, emu.RET_MAGIC, 'iterate')
            raise emu.Hang('budget')


# 425F2's state (harness/inputcase.py, shared with gen_custom.py)
def input_writes():
    return inputcase.writes(r)


def aim_writes(f, fw, book, bspell, player):
    """Main's aim block, per frame (see AIMS)."""
    w = []
    ticks = dict((a, v) for a, _, v in fw).get(0x46c, e.u32(0x46c))
    w += [(0xcde0a, 4, ticks - r.choice([0x11, 0x12, 0x12, 0x13])), (0xcde06, 4, r.choice([0, 5, 0x7fffffff])),
          (0xcde0e, 4, r.choice([0, 0xf0000000, 0x7fffffff])), (0x12aa04, 4, r.getrandbits(32)),
          (0x196283, 1, r.getrandbits(8)), (0x196284, 1, r.getrandbits(8))]
    if r.random() < 0.3:
        w.append((0x195d7c, 4, r.choice([0x80000000, 0x80000000, 0x80000001, 0x7fffffff])))
    if f == 0:
        # the recast key (action 1Dh) pressed, nothing in the way
        sid = r.randrange(1, 0x5c)
        bb = e.u32(0x195be0)
        code = r.randrange(1, 0x58)
        w += [(0x195eb0 + 0x1d, 1, code), (0x142308 + code, 1, 1), (0x190484 + code, 1, 0),
              (0x142325, 1, 0), (0x196272, 1, 0), (0x196274, 1, 0), (0x195d60, 4, 0),
              (0x195b40, 4, 0), (0x195b48, 4, 0), (0x185c14, 2, r.choice([sid, sid, sid, 0xffff, sid + 1])),
              (book, 1, 2), (book + 0x67, 2, 0x1b), (book + 0x69, 2, 0), (bspell, 1, 9),
              (bspell + 0x90, 1, sid), (bspell + 0x4e, 1, r.choice([0, 0, 1, 2, 5])),
              (0x195f62, 2, r.choice([0, 5, 30])), (0x1959fc, 4, r.choice([0, 0, 10, 100])),
              (bb + 0x8d, 2, r.choice([0, 50, 500])), (0x19629a, 1, r.choice([1, 1, 0])),
              (bb + 0x8a, 1, r.choice([0, 0, 1]))]
    return w


KIND_FLAGS = {k: e.u16(KINDS + 0x1d * k) for k in range(0, 0x3b)}
RANGED = [k for k, f in KIND_FLAGS.items() if f & 0x20] or [0x12]


def near(w, o, base, spread):
    for k, v in zip((7, 0xb, 0xf), base):
        w.append((o + k, 4, (v + r.randrange(-spread, spread + 1)) & 0xFFFFFFFF))


def creature(w, c, others, player):
    """gen_ai.py's creature fields."""
    b = c + 0x47
    kind = r.choice([0x12, 0x15, 0x1d, 0x2a, 0x2b, 0x30, r.choice(RANGED), r.randrange(0x3b)])
    w += [(c, 1, 0x12), (b + 0x43, 1, kind), (b + 0x40, 2, r.choice([0, 0x80, 0x100, 0x180, 0x8180, 0x4180, 2])),
          (b + 0x70, 4, r.choice(others + [player, player, 0])),
          (b + 0x74, 4, r.choice([0, 0, 5, 30, 1000])), (b + 0x4c, 4, r.choice([0, 0, 1, 0x100, 0x8000])),
          (b + 0x8d, 2, r.choice([0, 0, 5, 100])), (b + 0x1fd, 4, r.choice([0, 0, 1, 2, 50])),
          (b + 0x229, 1, r.choice([0, 0, 1])), (b + 0x6c, 2, r.randrange(0x10000)),
          (b + 0x6e, 2, r.choice([0, 3, 6, 10, 25, 40, 50])),
          (b + 0x21d, 1, r.choice([0, 1, 2, 3, 5, 0xff])), (b + 0x21e, 1, r.choice([2, 4, 8, 1, 0, 3])),
          (b + 0x21f, 1, r.choice([0, 0, 1, 12])), (b + 0x220, 1, r.choice([0, 5, 6, 7])),
          (b + 0x2c, 2, r.choice([0, 1, 8, 40, 60, 100, 200])),
          (b + 0x7c, 2, r.randrange(1, 100)), (b + 0x7e, 2, r.randrange(1, 100)),
          (b + 0x89, 1, r.choice([0, 0, 1, 8])), (b + 0x8a, 1, r.choice([0, 0, 1, 4, 0x40])),
          (b + 0x82, 1, r.randrange(6)), (b + 0x1f8, 1, r.choice([0, 0x18])),
          (b + 0x1fa, 1, r.choice([0, 0x92])), (b + 0x22, 2, r.randrange(101)),
          (c + 0x24, 2, r.choice([0, 0, 1])), (c + 0x241, 1, r.randrange(30)),
          (c + 0x2d5, 1, r.choice([0xff, 0xff, 8, 0x20, 0x18, 0])),
          (c + 0x2d8, 1, r.choice([0, 0x18])), (c + 0x2d1, 2, r.choice([0, 0, 1, 2, 3])),
          (c + 0x15, 2, r.choice([0, 0x10]))]


def frame_writes(player, weapon):
    """The frame's input: the ticks move on, the frame's length, keys."""
    pb = player + 0x47
    FLEN = r.choice([16, 33, 33, 70, 100, 1, 500])
    w = [(0x46c, 4, (e.u32(0x46c) + r.choice([0, 1, 5, 30, 89, 90, 91, 180, 1000])) & 0xFFFFFFFF),
         (0x195ab0, 4, FLEN)]
    for a, s, vals in [(0x1940d6, 1, [0, 0x40, 0x58, 0x41]), (0x1940d9, 1, [0, 0, 0x10]),
                       (0x1940da, 1, [0, 0, 0x20, 0x40]), (0x1940db, 1, [0, 0, 4, 0x10, 0x20]),
                       (0x1940d8, 1, [0, 0, 0, 0x40]), (0x196274, 1, [0, 0, 0, 0, 2, 4, 8, 0x15, 0x10, 0x10]),
                       (0x19626f, 1, [0, 4, 0x10]), (0x196270, 1, [0, 0, 0, 1]), (0x196272, 1, [0, 0, 0, 1]),
                       (0x1789f8, 2, [0xffff, 0xffff, 0]), (0x195b40, 4, [0, 0, 0, 1]),
                       (0x19626a, 1, [0, 1]), (0x1959ac, 4, [0, 1, 8, 0x10, r.getrandbits(32)]),
                       (pb + 0x40, 2, [0, 0, 0x200, 0x400, 1, 0x600]), (0x19627d, 1, [0, 0, 1]),
                       (0x1962a0, 1, [0, 0, 1]), (0x132f58, 1, [0, 0, 0, 1]), (0x19597c, 4, [0, FLEN, FLEN + 1, 1]),
                       (0x195980, 4, [0, FLEN, FLEN - 1, 40]), (0x195d60, 4, [0, FLEN - 1, FLEN, FLEN + 1]),
                       (0x195d8c, 4, [0, FLEN - 1, FLEN, FLEN + 1]), (0x18dc18, 4, [0, FLEN, FLEN + 1]),
                       (0x19628e, 1, [0, 1]), (0x19628c, 1, [5, 6]), (pb + 0x8b, 1, [0, 0x10, 0x40, 0x50]), (0x187ca8, 1, [1, 1, 1, 0]),
                       (0x195d7c, 4, [0, 0, 0, 1, FLEN, FLEN + 1, 500, 0xFFFFFFFF]), (0x18dc00, 4, [0, 0, 4, 9]),
                       (0x178a14, 4, [0xFFFFFFFF] * 6 + [0, 1, 3]), (0x19627f, 1, [0, 1, 2, 3]),
                       # the rest screen (7193D): its state, the hours, the
                       # clicks on its buttons, an hour's ticks
                       (0x190d1a, 1, [0, 1, 2, 3]), (0x1a4a2c, 1, [0, 0, 1]), (0x190dd0, 2, [1, 2, 5]),
                       (0x195b8c, 4, [2, 3, 100]), (0x1a4a20, 4, [9, 9, 0x20]),
                       (0x190cbc, 4, [0, e.u32(0x46c)]), (0x195998, 4, [0, 0x10000000])]:
        if r.random() < 0.35:
            w.append((a, s, r.choice(vals)))
    if r.random() < 0.12:
        # a click on the rest screen's buttons (choose, until healed,
        # loiter; stop)
        w += [(0x196274, 1, 0x10), (0x12ac00, 1, 1), (0x12ac04, 2, r.choice([0x60, 0x90, 0xc0, 0x90, 10])),
              (0x12ac06, 2, r.choice([0x40, 0x50, 0x50, 0x10]))]
    return w


def links2_writes(r, fx, player, crs, cam):
    """PART 2's second aim block: one or two moving links of a kind whose
    callee is ported (gen_linkframe.py's aim block 2, on the frame world)."""
    w = []
    blk = player + 0x47
    lvl = r.choice([0, 1, 1, 2, 3, 10])
    w.append((blk + 0x81, 1, lvl))
    nl = r.choice([1, 1, 2])
    w.append((0x1a3a78, 4, nl))
    for i in range(nl):
        rec = 0x199d78 + 0x27 * i
        t = r.choice([1, 30, 90, 0x7fff])
        kind = r.choice([0x10, 0x12, 0x13, 0x14, 0x15, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1a, 0x1b, 0x1b])
        amount = r.choice([0, 1, 2, 7, r.randrange(256)])
        if kind == 0x15 and r.random() < 0.3:
            amount = 0  # with +03 0 below: a damage of 0
        w += [(rec, 2, r.randrange(4)), (rec + 2, 1, 0), (rec + 3, 1, 0 if amount == 0 else r.choice([0, 0, 7])),
              (rec + 4, 1, amount), (rec + 5, 2, t), (rec + 9, 1, kind), (rec + 0xa, 1, 0),
              (rec + 0xb, 1, 0), (rec + 0xc, 1, r.choice([0, 2, 4, 6])), (rec + 0xd, 4, r.getrandbits(32)),
              (rec + 0x11, 4, r.choice([0x10000, 0x1234, 0])),
              (rec + 0x19, 4, fx[0x46c] - t + r.choice([-50, -1, 0, 1, 50])),
              (rec + 0x23, 4, r.choice([crs[0], crs[0], cam, 0x3000000]))]  # past memory: a fault
    w += [(0x1a3a7c, 4, 1), (0x1a3978, 4, 0x199d78), (0x1a3a80, 1, 0), (0x1a3a81, 1, 0xff)]
    # the traps' countdown (every 1000 ticks): run out, or not
    w += [(0x195798, 4, r.choice([0, 1, 5])), (0x195ab0, 4, 5)]
    # the class's immunity bits (disease 40h, special 4): a class record
    # in the player's block past its end (+280h, inside the 300h object)
    cls = blk + 0x280
    w += [(0x195bec, 4, cls), (cls + 1, 1, r.choice([0, 0, 0, 0x40, 4, 0xff])),
          (0x195ae8, 1, r.choice([0, 0, 0x20, 0x40, 0x60])), (0x1962b2, 1, r.choice([0, 0, 0, 1, 2])),
          (0x19628d, 1, r.choice([0, 0, 1])), (0x196274, 1, r.choice([0, 0, 0x15]))]
    # the absorbing pool (+8Bh bit 40h, +219h) at its edge for the effect
    amount = w[[a for a, _, _ in w].index(0x199d78 + 4)][2]
    mag = (amount * lvl) & 0xFFFF
    w += [(blk + 0x8b, 1, r.choice([0, 0, 0x40, 0x20])),
          (blk + 0x219, 4, r.choice([mag + 0x2dc6c0, mag + 0x2dc6c0 + r.choice([-1, 1]), r.getrandbits(32), 0]))]
    # the diseases' saving-throw modifiers and the player's resistances
    w += [(0x18ddd4, 4, r.choice([0, 0x64, 0x20, -0x40])), (0x18dde0, 4, r.choice([0, 0x64, 0x20, -0x40])),
          (blk + 0x231, 1, r.choice([0, 0, 0, 4, 0x40])), (blk + 0x233, 1, r.choice([0x27, 0x23, 0x23, 0]))]
    # a guard about (40AFD) or not; the same list is 99922's alert's
    person = crs[3]
    if r.random() < 0.6:
        w += [(person + 0x1b, 2, r.choice([0xc780, 0xc7ff, 0xc77f, 0xc800])),
              (person + 0x270, 1, r.choice([1, 1, 0, 2])), (0x195b14, 4, 1), (0x190504, 4, person)]
    else:
        w.append((0x195b14, 4, 0))
    # the door: its flags and lock word, the area kind, the sound flag
    door = crs[0]
    w += [(door + 0x2e, 1, r.choice([0, 0x40, 0x80, 0xc0])), (door + 0x15, 2, r.choice([0x40, 0x100, 0x140, 0])),
          (0x1789fa, 1, r.choice([1, 2, 3])), (0x196297, 1, r.choice([0, 1]))]
    return w


# main's aim block (its own stream, after the random cases): a recast on
# the first frame through a spellbook under the player (the input's
# BookHooks, mainloop::Via), [195D7C] = 80000000h, [196283] apart from
# [196284], CE7BB's roll-over tick at the 12h edge and an average whose
# sum passes 2^31
#
# PART 1's aim block (its own stream): moving links run by the links'
# 64708 (src/linkframe.rs) at the frame's start - slides, turns, locked
# ones, doors, the player's +8Dh and the flags kinds, on the frame
# world's objects (the other kinds are gen_linkframe's)
#
# PART 2's aim block (its own stream): creature making with the monster
# data there (mon_snap above) - a creature's marker where the camera
# stands every case, monsters and classed people, so 2599F's 78566 runs
# through and the creature reaches 2257C (the frame adapter's class word
# and collide flag); such lines' writes start with 'monster'
#
# PART 2's second aim block (its own stream, after the creature block):
# links of the kinds whose callees are ported - doors, damage, the effects,
# the curses and the diseases - run by the links with those callees for
# real (the frame adapter's door/damage/special/disease/apply), on the
# monster session, with the people list (40AFD's guards, 99922's alert),
# the class's immunity bits, the diseases' saving-throw modifiers and the
# player's resistances and absorbing pool planted (gen_linkframe.py's aim
# block 2); such lines' writes start with 'monster' too
# The screens run for real (options 4330A..4374C, the item maker
# 55E35..562A1, the magic-item list 5D74A..5DA1D, the spellbook
# 417C8..41D27) draw with XnGine's primitives and the text routines for
# real, as their ports do (screen.rs): those stubs let a call through
# while one of the screens is on the stack.
SCREEN_CODE = [(0x4330a, 0x4374c), (0x55e35, 0x562a1), (0x5d74a, 0x5da1d), (0x417c8, 0x41d27),
               # click.c's three screens and the popup's frame and run (clickscreen.rs)
               (0x75968, 0x75a75), (0x75bf2, 0x75cff), (0x76826, 0x76952), (0x75101, 0x75172),
               (0x392ad, 0x3937b),
               # the conversation's frame and drawing (talkscreen.rs)
               (0x14ea8, 0x15176), (0x15176, 0x1566f),
               # the potion maker's frame, open, close, walk and recipe (potionmaker.rs)
               (0x8f246, 0x9046d)]
TALK_CODE = SCREEN_CODE[-3:-1]


def callers(m):
    """The return addresses on the stack at a stub's entry: its own, then
    the EBP chain's (every routine here keeps a frame pointer)."""
    out = [m.u32(m.reg('esp'))]
    bp = m.reg('ebp')
    for _ in range(64):
        if not emu.STACK_TOP - 0x100000 <= bp < emu.STACK_TOP:
            break
        out.append(m.u32(bp + 4))
        bp = m.u32(bp)
    return out


def in_code(m, ranges):
    return any(a <= v < b for v in callers(m) for a, b in ranges)


def in_screen(m):
    return in_code(m, SCREEN_CODE)


def screen_real(addr):
    old = e.hooks.get(addr)

    def fn(m):
        if in_screen(m):
            return emu.PASS
        return old(m) if old else emu.PASS
    e.stub(addr, fn)


for a_ in (0x12db50, 0x144f68, 0x144fb4, 0x144d00, 0x144ed8, 0x144e84, 0x7ca85, 0x7ca1f):
    if a_ in e.hooks:
        screen_real(a_)


def talk_name(m):
    """8B48B, the person's name: the conversation's drawing (talkscreen.rs)
    asks it by address; elsewhere it runs."""
    if in_code(m, TALK_CODE):
        calls.append('8b48b %x' % m.reg('eax'))
        m.set_reg('eax', answer(0x8b48b))
        return None
    return emu.PASS


e.stub(0x8b48b, talk_name)
# ... and reads TEXT.RSC's records itself (text.rs text_record): 4A6B5
# runs from the conversation's code
_tr = e.hooks[0x4a6b5]


def talk_text(m):
    if in_code(m, TALK_CODE):
        return emu.PASS
    return _tr(m)


e.stub(0x4a6b5, talk_text)


def talk_button(addr):
    """The conversation's buttons' handlers (179B78, 13h entries): its
    frame 14EA8 (talkscreen.rs) runs them by address with the button's
    number (its two `call [179B80+]`); called from anywhere else they run."""
    old = e.hooks.get(addr)

    def fn(m):
        if m.u32(m.reg('esp')) in (0x150bc, 0x15167):
            calls.append('%x %x' % (addr, m.reg('eax')))
            m.set_reg('eax', answer(addr))
            return None
        return old(m) if old else emu.PASS
    e.stub(addr, fn)


for a_ in sorted({e.u32(0x179b78 + 0xc * i + 8) for i in range(0x13)}):
    talk_button(a_)
# The spellmaker's frame 37014, the court's step 2118B and starting a
# picked quest 4C242 run for real (spellmaker.rs, crime.rs, qinit.rs: the
# frame's adapter ByCall gives their hooks by address). While one runs,
# what its port calls by address is stubbed here with the arguments the
# port passes (registers, then logged stack dwords; ret N), answered from
# the case's queue; anything else they call is as outside them.
INSIDE = {
    0x37014: {0x3f09f: (1, 0, 0), 0x3ec2a: (1, 0, 0), 0x69938: (3, 0, 0), 0x7d24f: (1, 0, 0),
              0x39c09: (0, 0, 0), 0x3f181: (1, 0, 0), 0xcb552: (1, 0, 0), 0x3f358: (0, 0, 0),
              0x12b49e: (2, 0, 0), 0x7ca1f: (4, 1, 4), 0x7caeb: (4, 1, 12), 0x12db50: (1, 0, 0),
              0xce31c: (4, 0, 4), 0xcd20e: (3, 0, 0), 0x5a5d2: (3, 0, 0), 0x7ec8f: (4, 0, 4),
              0x392ad: (0, 0, 0), 0x7d62b: (1, 0, 12), 0x37856: (1, 0, 0), 0x50069: (1, 0, 0)},
    0x2118b: {0x6cb53: (1, 0, 0), 0xcdd81: (1, 0, 0), 0x3f09f: (1, 0, 0), 0x7d723: (0, 0, 0),
              0x7d62b: (4, 3, 12), 0x1b470: (2, 0, 0), 0xa0024: (3, 0, 0), 0x8da91: (1, 0, 0),
              0xcd33a: (3, 0, 0)},
    0x4c242: {},
    # the potion maker's frame 8F31F (potionmaker.rs): its files, pictures,
    # messages, the pick list, the sound, the recipe checked and made, the
    # buttons' handlers (8FC79's own calls from 8F55F / 8F59B run for
    # real), the items' namers (their first argument the chooser's stack
    # buffer, the port's potion.rs SCRATCH: logged as that) and the fatal
    # box (an item past the templates)
    0x8f31f: {0x6cb53: (1, 0, 0), 0x135d00: (3, 0, 0), 0x3f09f: (1, 0, 0), 0x3ec2a: (1, 0, 0),
              0x392ad: (0, 0, 0), 0x69938: (3, 0, 0), 0x9046d: (1, 0, 0), 0x90572: (1, 0, 0),
              0x8f1b2: (1, 0, 0), 0x8eebc: (1, 0, 0), 0x8ee48: (1, 0, 0), 0x8ee7a: (1, 0, 0),
              0x8fc79: (1, 0, 0), 0x60430: (2, 0, 0), 0x6077f: (2, 0, 0), 0x5f75b: (2, 0, 0),
              0x50069: (1, 0, 0)},
}
POTION_SCRATCH = 0x3e8000
# ... and what the ports run for real that the frame stubs: qinit.rs's
# load reads the quest file with disk::load_file (6CB53 and the path
# its finder builds, 6D13E, as REAL_FROM does for 78566)
INSIDE_REAL = {0x4c242: {0x6cb53, 0x6d13e}}
inside = [None]
inside_rets = set()


def inside_left(uc, addr, size, _):
    inside[0] = None


def inside_entry(uc, addr, size, _):
    inside[0] = addr
    ret = e.u32(e.reg('esp'))
    if ret not in inside_rets:
        inside_rets.add(ret)
        e.uc.hook_add(UC_HOOK_CODE_, inside_left, begin=ret, end=ret)


def inside_stub(addr):
    old = e.hooks.get(addr)

    def fn(m):
        c = inside[0]
        if c is not None and addr in INSIDE_REAL.get(c, ()):
            return emu.PASS
        if c is not None and addr in INSIDE[c]:
            if c == 0x8f31f and addr == 0x8fc79 and m.u32(m.reg('esp')) in (0x8f55f, 0x8f59b):
                return emu.PASS
            nr, ns, pop = INSIDE[c][addr]
            args = [m.reg(x) for x in REGS[:nr]] + [m.stack_arg(i) for i in range(ns)]
            if c == 0x8f31f and addr in (0x60430, 0x6077f, 0x5f75b):
                args[0] = POTION_SCRATCH
            calls.append(' '.join('%x' % v for v in [addr] + args))
            m.set_reg('eax', answer(addr))
            m.pop_args = pop
            return None
        return old(m) if old else emu.PASS
    e.stub(addr, fn)


for a_ in INSIDE:
    e.uc.hook_add(UC_HOOK_CODE_, inside_entry, begin=a_, end=a_)
for a_ in sorted({k for d_ in list(INSIDE.values()) + list(INSIDE_REAL.values()) for k in d_}):
    inside_stub(a_)
MODE_TEXT = HUDZ + 0x400
# the modes block's case kind (modes_writes): the conversation's name
# (8B48B's answer) is queued for 'talk'
MODE_KIND = [None]
MODE_PIC = HUDZ + 0x800
MODE_SCREEN = HUDZ + 0x10000


def modes_writes(r, player, force=None):
    """PART 1's modes block: one of the modes the frame's ported screens
    and systems run in (the conversation 14EA8, the item maker 56004, the
    magic-item list 5D876, click.c's screens and popup, the text panel
    7CD98, the ticker 13C56, framemisc's level-up, timers, training,
    pictures and a spell's pending step 8B080, the spellmaker 37014, the
    court 2118B), its globals set:
    pictures at OPTN00I0.IMG or zeros (MODE_PIC); texts at
    MODE_TEXT (zeros' region, not compared). Returns the case's writes and
    the per-frame writes (a list: one value drawn each frame) that keep
    the mode up over frame_writes' own."""
    def pic():
        # (not 0: low memory's words as a picture's size run blits past
        # the budget)
        return r.choice([OPTN_AT, OPTN_AT, OPTN_AT, MODE_PIC])
    kind = r.choice(['talk', 'maker', 'icons', 'repair', 'daedra', 'menu', 'popup', 'panel', 'ticker',
                     'levelup', 'timers', 'training', 'pictures', 'spellmaker', 'court', 'pending',
                     'levelup', 'spellmaker', 'spellmaker', 'quest'])
    if force:
        kind = force
    MODE_KIND[0] = kind
    text = r.choice([b'Hello', b'A line\rand another\rthird', b'', b'x' * 60, b'Wide text in the panel here'])
    w = [(MODE_TEXT + i, 1, c) for i, c in enumerate(text + b'\0')]
    # the screen [143550] at MODE_SCREEN (the cases leave it at A0000h,
    # in this flat layout the game's code: a screen's copy there would
    # run over the copy routine itself)
    w += [(0x143550, 4, MODE_SCREEN)]
    mouse = [(0x12ac00, 1, [0, 0, 1, 2]), (0x12ac04, 2, [r.randrange(320), 0x90, 10]),
             (0x12ac06, 2, [r.randrange(200), 0x50, 0xa0]), (0x196279, 1, [0, 0, 1]),
             (0x142309, 1, [0, 0, 0, 1])]
    fw = []
    if kind == 'talk':
        w += [(a, 4, pic()) for a in (0x195be8, 0x19658c, 0x1965e4, 0x1965f8)]
        w += [(0x1966b3, 1, r.choice([0, 1])), (0x1966b0, 1, r.choice([0, 1])), (0x1966b1, 1, r.randrange(4)),
              (0x1966ae, 1, r.randrange(3)), (0x142350, 1, r.choice([0, 0, 1])), (0x142358, 1, r.choice([0, 0, 1])),
              (0x142359, 1, r.choice([0, 0, 1]))]
        # the log and the heading's lines: a table of the case's text (left
        # as the pool's words they ran random memory as 800h-byte lines);
        # the name is 8B48B's answer (queued below; 0 drew low memory's
        # 64K as one line, some 250M instructions in the original - over
        # the budget where the port's faster text finished)
        table = MODE_TEXT + 0x200
        lines = r.choice([0, 1, 3, 4])
        w += [(table + 4 * i, 4, MODE_TEXT) for i in range(4)]
        w += [(0x1965a8, 4, lines), (0x1965b4, 4, r.randrange(lines + 1)), (0x196588, 4, table),
              (0x196570, 4, table), (0x1965d8, 4, r.choice([0, 1, 4])), (0x1965b8, 4, 0),
              (0x19657c, 4, MODE_TEXT + 0x300), (0x1965e8, 4, 0),
              (0x196590, 4, MODE_TEXT + 0x380), (MODE_TEXT + 0x380, 1, r.choice([0, 0, 4]))]
        fw += [(0x196274, 1, 0xc), (0x19626f, 1, [0, 0, 0xc])] + mouse
    elif kind == 'maker':
        w += [(a, 4, pic()) for a in (0x195be8, 0x195b58, 0x190ee0)]
        w += [(0x1aa5f9, 1, r.randrange(4)), (0x199908, 4, r.choice([0, 0, player])),
              (0x19990c, 4, r.choice([0, 0, player]))]
        fw += [(0x196274, 1, 0xa), (0x19626f, 1, [0, 0, 0xa])] + mouse
    elif kind == 'icons':
        w += [(0x1940d4, 1, 0x20 | r.choice([0, 4])), (0x199d68, 4, pic())]
        fw += mouse
    elif kind in ('repair', 'daedra', 'menu'):
        w += [(0x195be8, 4, pic()), (0x1a4c80, 4, MODE_TEXT)]
        fw += [(0x196274, 1, {'repair': 0x1a, 'daedra': 0x1b, 'menu': 0x1c}[kind])] + mouse
    elif kind == 'popup':
        w += [(0x195ae4, 4, r.choice([0x92903, 0x92903, 0x8f31f])), (0x1940d4, 1, r.choice([0, 4, 4])),
              (0x195ff8, 4, MODE_TEXT), (0x195afc, 4, pic()), (0x195f40, 2, r.randrange(-20, 300)),
              (0x195f3e, 2, r.randrange(-20, 190)), (0x195f42, 2, r.choice([0, 40, 100, 400])),
              (0x195f3c, 2, r.choice([0, 30, 80]))]
        fw += mouse
    elif kind == 'panel':
        w += [(0x1a59e8, 4, MODE_TEXT), (0x196275, 1, r.randrange(3))]
        fw += [(0x196272, 1, [0, 1, 1])] + mouse
    elif kind == 'ticker':
        w += [(0x196474, 4, MODE_TEXT), (0x196470, 4, r.choice([-60, -5, 0, 100, 300, 319]))]
        fw += mouse
    elif kind == 'levelup':
        # the level: the player's block (+47h) at +43h
        w += [(0x195b14, 4, 0), (player + 0x47 + 0x43, 1, r.choice([1, 5, 8, 8, 9, 12]))]
        fw += [(0x1940d9, 1, [4, 4, 0x14]), (0x196274, 1, [0, 0, 0, 4]), (0x19626f, 1, [0x10, 0x10, 0x10, 4])]
    elif kind == 'timers':
        mins = r.choice([7, 8, 9, 100])
        w += [(0x195bf4, 4, mins), (0x195a0c, 4, r.choice([0, mins - 1, mins, mins + 1, 1])),
              (0x195a78, 4, r.choice([0, mins - 1, mins, 1])), (0x1959fc, 4, r.choice([1, 0x55])),
              (0x195a08, 4, r.choice([1, 0x66]))]
    elif kind == 'training':
        off = HUDZ + 0x600
        skills = [r.randrange(35) for _ in range(r.randrange(4))] + [0xff]
        w += [(off + i, 1, b) for i, b in enumerate(skills)]
        w += [(0x190c34, 4, r.choice([0x4d2, 0x4d2, 0x4d3, 0x4d4, 0x4d4, 0])), (0x196271, 1, r.choice([0, 0, 2])),
              (0x195d30, 4, r.choice([0, 10, 100000])), (0x190de4, 4, off),
              (0x1940d4, 1, r.choice([0, 4]))]
        fw += [(0x196274, 1, 0x17)] + mouse
    elif kind == 'pictures':
        for i in range(10):
            if r.random() < 0.4:
                w += [(0x195a16 + 10 * i, 4, r.choice([1, 0x123])), (0x195a1a + 10 * i, 4, pic())]
            else:
                w += [(0x195a16 + 10 * i, 4, 0)]
        fw += [(0x196274, 1, [0, 0, 0, 4])]
    elif kind == 'spellmaker':
        w += [(a, 4, pic()) for a in (0x195be8, 0x195b58, 0x199624)]
        w += [(0x196271, 1, r.randrange(3)), (0x1940d4, 1, r.choice([0, 4])), (0x19962c, 1, r.randrange(4)),
              (0x19962e, 1, r.randrange(8)), (0x199628, 1, r.choice([0, 0, 4]))]
        if r.random() < 0.7:
            # the spell's record (178A0A) with up to three effects, the
            # settings page shut (19962E), the menu slot none or one: the
            # slots' clicks, the buttons and the close are reached
            rec = MODE_TEXT + 0x100
            w += [(rec + i, 1, 0) for i in range(0x4c)]
            for i in range(3):
                w += [(rec + 2 * i, 1, r.choice([0xff, 0, 1, 2, 3])), (rec + 2 * i + 1, 1, r.choice([0xff, 0]))]
            w += [(rec + 6, 1, r.randrange(5)), (rec + 7, 1, r.randrange(5)), (rec + 0x48, 1, r.randrange(10)),
                  (0x178a0a, 4, r.choice([rec] * 9 + [0x1fffff0])), (0x19962e, 1, r.choice([0, 0, 0, 1])),
                  (0x19962c, 2, r.choice([0xffff, 0xffff, 0, 2])), (0x1940d4, 1, r.choice([0, 0, 4]))]
            # where the mouse is: a slot's row, a button (17B23F, 12h of
            # 0Ch: x0 y0 x1 y1), or anywhere
            bt = [(e.u16(0x17b23f + 12 * i), e.u16(0x17b241 + 12 * i), e.u16(0x17b243 + 12 * i),
                   e.u16(0x17b245 + 12 * i)) for i in range(0x12)]
            x0, y0, x1, y1 = r.choice(bt)
            at = r.choice([((x0 + x1) // 2, (y0 + y1) // 2), (r.randrange(320), r.choice([0x22, 0x42, 0x62]))])
            mouse += [(0x12ac04, 2, at[0]), (0x12ac06, 2, at[1]), (0x12ac00, 1, [0, 1, 2]),
                      (0x196279, 1, [0, 0, 1]), (0x142309, 1, [0, 0, 0, 1])]
            # aimed (drawn after the above): a click that reaches the
            # adapter's hooks - an effect's row (its menu 7D62B), Add
            # Effect (the list 7D24F), Buy with no spellbook (the notice
            # 3EC2A), a setting dragged and let go (the cursor 12B49E),
            # New Spell right-clicked with the library allowed (the pick
            # 39C09). The font's height [12DA44] set (no font is loaded:
            # 0 left no row clickable).
            aim = r.choice([None, 'slot', 'slot', 'slot', 'add', 'buy', 'buy', 'drag', 'lib', 'fault'])
            MODE_KIND[0] = 'spellmaker/%s' % aim

            def button(handler):
                i = [e.u32(0x17b23f + 12 * k + 8) for k in range(0x12)].index(handler)
                x0, y0, x1, y1 = bt[i]
                return [(0x12ac04, 2, (x0 + x1) // 2), (0x12ac06, 2, (y0 + y1) // 2)]
            if aim:
                w += [(0x12da44, 2, 9), (0x178a0a, 4, rec), (0x19962e, 1, 0), (0x1940d4, 1, 0),
                      (rec, 1, r.randrange(0x20)), (rec + 1, 1, 0xff)]
                click = [(0x196279, 1, 0), (0x142309, 1, 0)]
            if aim == 'slot':
                mouse += [(0x12ac06, 2, 0x1e + r.randrange(1, 9)), (0x12ac00, 1, 1)] + click
            elif aim == 'add':
                w += [(rec + 4, 1, 0xff)]
                mouse += button(0x383cc) + [(0x12ac00, 1, 1)] + click
            elif aim == 'buy':
                w += [(rec + 0x2f, 1, ord('A')), (rec + 0x30, 1, 0), (rec + 8, 2, 0), (rec + 0xa, 2, 0),
                      (rec + 0xc, 2, 0), (player + 0x3f, 4, 0), (0x195aa0, 4, player),
                      (e.u32(0x195be0) + 0x85, 4, r.choice([0, 1000]))]
                mouse += button(0x37e07) + [(0x12ac00, 1, 1)] + click
            elif aim == 'drag':
                w += [(0x19962e, 1, 1), (0x1940d5, 1, 4), (0x195f54, 2, r.randrange(320)),
                      (0x195f52, 2, r.randrange(200))]
                mouse += [(0x12ac00, 1, 0)] + click
            elif aim == 'fault':
                # the record at the top of memory: a fault inside 37014
                w += [(0x178a0a, 4, r.choice([0x1fffff0, 0x1ffffd8]))]
            elif aim == 'lib':
                w += [(0x195ae8, 1, 1)]
                mouse += button(0x38067) + [(0x12ac00, 1, 2)] + click
        fw += [(0x196274, 1, 2), (0x19626f, 1, [0, 0, 2])] + mouse
    elif kind == 'pending':
        # a spell effect's step (8B080): Recall's (1), or a routine on the
        # popup's answer
        px, py = r.randrange(-20, 300), r.randrange(-20, 190)
        w += [(0x195b2c, 4, r.choice([1, 1, 0x92903])), (0x196271, 1, r.choice([0, 1, 1, 2])),
              (0x18de20, 4, r.choice([0, 1])), (0x1940d4, 1, r.choice([0, 4, 4])),
              (0x195ff8, 4, MODE_TEXT), (0x195afc, 4, pic()), (0x195f40, 2, px),
              (0x195f3e, 2, py), (0x195f42, 2, r.choice([0, 40, 100])),
              (0x195f3c, 2, r.choice([0, 30, 80])), (0x1789fa, 1, r.choice([0, 1, 2, 3]))]
        if r.random() < 0.6:
            # the Recall anchor's words set apart (1A99F8.., 18DE14's 30h
            # bytes to their end), the region's high byte, the anchored
            # word past 1, and the mouse on the popup's rows
            w += [(0x1a99f8, 4, r.randrange(0x10000)), (0x1a99fc, 4, r.randrange(0x3e)),
                  (0x1a9a00, 4, r.randrange(0x10000)), (0x1a9a04, 4, r.choice([1, 2, 3])),
                  (0x18de40, 4, 0x1020304), (0x196269, 1, r.choice([0, 7])),
                  (0x18de20, 4, r.choice([0, 1, 2]))]
            mouse += [(0x12ac04, 2, (px + r.randrange(4, 40)) & 0xffff), (0x12ac06, 2, (py + r.randrange(4, 40)) & 0xffff),
                      (0x12ac00, 1, [0, 1, 1]), (0x196279, 1, 0)]
        fw += [(0x196274, 1, [0, 0, 8])] + mouse
    elif kind == 'potion':
        # the potion maker up (mode 1, no box over it): its background, the
        # potion's name, nothing chosen or the player's objects chosen, the
        # mouse on a button (187FE0: x0 y0 x1 y1 handler), a slot or anywhere
        w += [(0x195be8, 4, pic()), (0x1aa3e8, 4, MODE_TEXT), (0x12da44, 2, r.choice([0, 9])),
              (0x136915, 4, HUDZ + 0x4000 - 0x1400)]
        for i in range(8):
            w += [(0x1a9bbc + 4 * i, 4, r.choice([0, 0, 0, player]))]
        for a in range(0x1a9bb4, 0x1a9bbc):
            w += [(a, 1, r.choice([0xfe, 0xfe, r.randrange(0x10)]))]
        w += [(e.u32(0x195be0) + 0x85, 4, r.choice([0, 100, 100000]))]
        bt = [(e.u16(0x187fe0 + 12 * i), e.u16(0x187fe2 + 12 * i), e.u16(0x187fe4 + 12 * i),
               e.u16(0x187fe6 + 12 * i)) for i in range(5)]
        x0, y0, x1, y1 = r.choice(bt)
        at = r.choice([((x0 + x1) // 2, (y0 + y1) // 2), ((x0 + x1) // 2, (y0 + y1) // 2),
                       (0xdd + r.randrange(0x70), 0x1e + r.randrange(0x98)),
                       (0x10 + r.randrange(0xa8), 0x1e + r.randrange(0x98)), (r.randrange(320), r.randrange(200))])
        mouse += [(0x12ac04, 2, at[0]), (0x12ac06, 2, at[1]), (0x12ac00, 1, [0, 1, 1, 2]),
                  (0x196279, 1, [0, 0, 1]), (0x142309, 1, [0, 0, 0, 1])]
        fw += [(0x196274, 1, 1), (0x19626f, 1, [0, 0, 0, 1])] + mouse
    elif kind == 'quest':
        # a picked quest started (4C242): a real one (or none on disk)
        # with the quests' list at the top of memory - its object made
        # there faults inside the start
        name = r.choice([b'00B00Y00.QBN', b'$CUREVAM.QBN', b'NOSUCH00.QBN'])
        w += [(0x1961f5 + i, 1, c) for i, c in enumerate(name + b'\0')]
        w += [(0x195a00, 4, r.choice([0x1ffffe0, 0x1fffff8]))]
        fw += mouse
    else:
        # (the court's picture at the top of memory now and then: a fault
        # inside its step)
        w += [(0x195be8, 4, r.choice([pic(), pic(), pic(), 0x1ffff00])), (0x190d18, 1, r.randrange(9)),
              (0x196271, 1, r.randrange(3)),
              (0x190d16, 1, r.choice([0, 1, 2])), (0x190d17, 1, r.randrange(15))]
        fw += [(0x196274, 1, 0x15), (0x19626f, 1, [0, 0, 8])] + mouse
    return w, fw


LINKS2 = 80 if PART == 2 else 0
AIMS = {'main': 100, 1: 40, 2: 120}.get(PART, 0) + LINKS2
# PART 1's last block (its own stream): the modes the frame's ported
# screens and systems wait for, one per case (MODES, modes_writes)
NMODES = 240 if PART == 1 else 0
# ... then the potion maker's (8F31F), each its own stream likewise
NPOTION = 60 if PART == 1 else 0
for n in range(count + AIMS + NMODES + NPOTION):
    aimed = n >= count and PART == 'main'
    modes = PART == 1 and n >= count + AIMS
    links_aim = n >= count and PART == 1 and not modes
    links2 = PART == 2 and n >= count + AIMS - LINKS2
    mon_aim = n >= count and PART == 2 and not links2
    if n == count:
        r = random.Random(SEED * 1000 + {'main': 10, 1: 11, 2: 12}[PART])
    if links2 and n == count + AIMS - LINKS2:
        r = random.Random(SEED * 1000 + 13)
    if modes:
        # each case its own stream (so one can be rerun alone)
        r = random.Random((SEED * 1000 + 14) * 100000 + n - count - AIMS)
        if os.environ.get('FRAME_POTION_ONLY') and n - count - AIMS < NMODES:
            continue
    elif os.environ.get('FRAME_MODES_ONLY') or os.environ.get('FRAME_POTION_ONLY'):
        # (debugging the modes block alone: the cases before it skipped)
        continue
    if mon_aim or links2:
        mon_snap.restore()
    else:
        pw.restore()
    e.write(0, LOW)
    e.write(OPTN_AT, OPTN)
    # the modes block's texts, lists and screen (zeros' region): cleared
    # every case
    e.write(MODE_TEXT, bytes(MODE_SCREEN + 64000 - MODE_TEXT))
    player = pw.player(size=0x300)
    world = pw.world()
    cam = pw.child(world, 0x80)
    crs = [pw.child(world, 0x300) for _ in range(4)]
    weapon = pw.child(world, 0x6b)
    text = pw.child(world, 0x100)
    gear = pw.child(crs[3], 0x10)
    spell = pw.child(player, 0x59)
    lyc = pw.child(player, 0x50)
    if PART == 'main':
        # a spellbook (an item, +67h/+69h = 1Bh/0) holding one spell, for
        # the input's recast; plain objects unless the aim block makes them so
        book = pw.child(player, 0x70)
        bspell = pw.child(book, 0x59)
    for k, o in enumerate([player] + crs):
        e.write(o + 0x47, fill(n * 8 + k, 0x300))
    w = []
    base = [r.randrange(-5000, 5000), r.randrange(-500, 500), r.randrange(-5000, 5000)]
    spread = r.choice([3, 20, 60, 100, 300, 800])
    for o in [player, cam] + crs:
        near(w, o, base, spread)
        w += [(o + 1, 2, r.randrange(0x10000)), (o + 3, 2, r.randrange(0x10000)), (o + 5, 2, r.randrange(0x10000))]
    for c in crs:
        creature(w, c, [x for x in crs if x != c], player)
    pb = player + 0x47
    w += [(player, 1, r.choice([0x12, 0x2c, 0])), (pb + 0x20d, 4, r.choice([0, 7])),
          (pb + 0x89, 1, r.choice([0, 0, 0, 1, 0x20])), (pb + 0x8b, 1, r.choice([0, 0, 0x40, 0x10, 0x50])),
          (pb + 0x64, 4, r.choice([0, 5, 8, 9, 10, 0x7fffffff])), (pb + 0x81, 1, r.randrange(1, 30)),
          (pb + 0x2c, 2, r.choice([0, 30, 50, 100, 101, 135, 150, -266, -265])), (pb + 0x22, 2, r.randrange(0, 400)),
          (pb + 0x8d, 2, r.randrange(0, 400)), (pb + 0x7c, 2, r.randrange(1, 200)), (pb + 0x7e, 2, 200),
          (pb + 0x40, 2, r.choice([0, 0, 0x200, 0x400, 1])), (pb + 0x70, 4, r.choice([0, 0, crs[0], crs[1]])),
          (pb + 0x22, 2, r.choice([r.randrange(0, 400), -5, -300, -0x7f00])),
          (spell, 1, r.choice([9, 9, 0])), (spell + 0x47 + 2 * r.randrange(3), 1, r.choice([0x23, 0x23, 0x24])),
          (lyc, 1, r.choice([0, 0, 0, 0xb])), (lyc + 0x47, 1, r.choice([0x65, 0x66, 0])),
          (gear, 1, 2), (0x1940dc, 4, r.choice([0, 0x31, 0x32])), (0x1940e0, 4, r.choice([0, 0x41])),
          (0x19628d, 1, r.choice([0, 1])), (pb + 0x222, 1, r.choice([0, 100, 3])),
          (pb + 0x21f, 1, r.choice([0, 100, 3])),
          (pb + 0x211, 4, r.choice([0, 6, 7, 8, 9, 10, 100, 101])),
          (pb + 0x215, 4, r.choice([0, 7, 8, 9, 100]))]
    if r.random() < 0.7:
        # the equipment slots (+16Fh) empty: walks over them stay sane
        w += [(pb + 0x16f + 4 * i, 4, 0) for i in range(20)]
    ncr = r.choice([0, 1, 2, 3, 4, 4])
    order = crs[:]
    r.shuffle(order)
    for i in range(ncr):
        w.append((0x190504 + 4 * i, 4, order[i]))
    for i in range(4):
        w += [(0x19552c + 4 * i, 4, crs[i]), (0x19532c + 4 * i, 4, crs[i] + 0x47)]
    hand = r.choice([0, 1])
    w += [(weapon, 1, 2), (weapon + 0x7f, 1, r.getrandbits(8))]
    for hd in range(2):
        w += [(0x1a4a30 + 4 * hd, 4, r.choice([0, weapon])), (0x1a4a38 + 4 * hd, 4, r.randrange(4)),
              (0x1a4a50 + 4 * hd, 4, r.choice([0, 1, 5, 30])),
              (0x1a4a58 + 4 * hd, 4, r.choice([0, 0x1234, 0x1234])),
              (0x1a4a60 + 4 * hd, 4, r.choice([0, 1, 2, 3, 4, 5, 200])),
              (0x1a4a68 + 4 * hd, 4, r.choice([0, 0, 0x1875ae])),
              (0x1a4a70 + 4 * hd, 4, r.choice([0, 0, 1, 2, 3])),
              (0x19597c + 4 * hd, 4, r.choice([0, 0, 0, 1, 40]))]
    vehicle = r.choice([0, 0, 0, crs[3]])
    w += [(0x195b14, 4, ncr), (0x195aa4, 4, cam), (0x195a88, 4, vehicle), (0x196277, 1, r.choice([0, 1])),
          (0x1789fa, 1, r.choice([0, 1, 2, 2, 3, 3])), (0x195cb0, 4, r.choice([0, 1, 2, 3])),
          (0x195c78, 4, r.choice([0, 0, 1])), (0x187ca8, 1, r.choice([1, 1, 1, 0])),
          (0x12de00, 4, r.choice([10000, 10000, base[1], base[1] + 60])),
          (0x187ca9, 4, r.choice([0, 0, 10])), (0x195bf4, 4, r.choice([7, 8, 9, 100])),
          (0x187ca4, 4, r.choice([0, 30])), (0x46c, 4, r.getrandbits(32)), (0x196d64, 2, r.getrandbits(16)),
          (0x195c74, 4, base[1] + r.randrange(-200, 200)), (0x199d74, 4, r.choice([0, 0, 1])),
          (0x19628c, 1, r.randrange(10)), (0x19626a, 1, hand), (0x1aa600, 4, r.getrandbits(32)),
          (0x195d60, 4, r.choice([0, 0, 10, 100])), (0x195d8c, 4, r.choice([0, 0, 10, 100])),
          (0x18dc18, 4, r.choice([0, 30, 60])), (0x18dc14, 4, r.randrange(0x800)),
          (0x18dc28, 1, r.randrange(4)), (0x1959b8, 4, r.randrange(0x800)), (0x1959bc, 4, r.randrange(0x800)),
          (0x195cec, 4, r.randrange(0x2000)), (0x195d70, 4, r.choice([0, 10])),
          (0x1a3aa8, 2, r.choice([0, 5, 0xfffb])), (0x132f58, 1, 0),
          (0x195a98, 4, r.choice([cam, player])), (0x195bec, 4, r.choice([cam, player])),
          (0x195bf8, 4, r.choice([cam, player])), (0x195b68, 4, r.choice([cam, player])),
          (0x18dbfc, 4, 0), (0x195c44, 4, text + 0x47), (emu.RAND_SEED, 4, r.getrandbits(32))]
    fx = dict((a, v) for a, _, v in w)
    if mon_aim or r.random() < 0.25:
        # a creature's marker where the camera stands: the sweep makes its
        # creature (2599F, 78566 with its class word)
        c = crs[r.randrange(4)]
        w += [(c, 1, 0x22), (c + 0x1b, 2, (r.getrandbits(11) << 5) | r.choice([0xf, 0x10])), (c + 0x17, 2, 0),
              (c + 0x15, 2, 0), (c + 0x19, 2, r.randrange(1, 0x10000)),
              (c + 0x13, 2, r.choice([r.randrange(0x2b), r.randrange(0x2b, 0x80), 0x80 | r.randrange(0x12)])),
              (c + 7, 4, fx[cam + 7]), (c + 0xb, 4, fx[cam + 0xb]), (c + 0xf, 4, fx[cam + 0xf]),
              (0x1959ac, 4, r.choice([5, 6, 100]))]
    if mon_aim:
        # the guards' countdown 40F7F at 0 (or 1): this frame or the next
        # sends them (40C87(1)); none out of sight, so 2..5 new guards,
        # each made by 78566 (kind 92h, CLASS18.CFG)
        w.append((0x178a14, 4, r.choice([0, 0, 1, -1])))
    if r.random() < 0.3:
        eye = fx[cam + 0xb] - 0x48 - fx[0x195d70]
        w.append((0x12de00, 4, eye + r.choice([-6, -5, -4, 0, 4, 5, 6, 0x32 - 5, -0x32 + 5])))
    if r.random() < 0.3:
        w.append((0x195c74, 4, fx[cam + 0xb] - 0x48 - fx[0x195d70] + r.choice([-6, -5, -4, 0, 4])))
    if links_aim:
        # one to three links moving (one record each, or a pair), some
        # with their time about to pass at the case's tick count
        nl = r.choice([1, 2, 3, 4])
        w.append((0x1a3a78, 4, nl))
        for i in range(nl):
            rec = 0x199d78 + 0x27 * i
            t = r.choice([1, 30, 90, 0x7fff])
            w += [(rec, 2, r.randrange(4)), (rec + 2, 1, 0), (rec + 3, 1, r.choice([0, 0, 7])),
                  (rec + 4, 1, r.choice([1, 2, 3, 4, 5, 6, 0x11, 0x22, 0, 7])), (rec + 5, 2, t),
                  (rec + 9, 1, r.choice([1, 1, 8, 8, 0x81, 0x82, 0xf, 0x10, 0x11, 0x12, 0x13, 0x14, 0x1c, 0x1e,
                                         0x1f, 0xa, 0xb, 0xb, 0xb, 0x1b, 0x1b, 0x1b])),
                  (rec + 0xa, 1, 1 if i + 1 < nl and r.random() < 0.3 else 0), (rec + 0xb, 1, r.choice([0, 0x11, 0x21])),
                  (rec + 0xc, 1, r.choice([0, 2, 4, 6, 0x10])), (rec + 0xd, 4, r.getrandbits(32)),
                  (rec + 0x11, 4, r.choice([0x10000, 0xfff00000, 0x1234, 0])),
                  (rec + 0x19, 4, fx[0x46c] - t + r.choice([-50, -1, 0, 1, 50])),
                  (rec + 0x23, 4, r.choice(crs + [cam] * 3 + [0x3000000]))]  # past memory: a fault inside the links
        na = r.choice([1, 1, 2])
        w.append((0x1a3a7c, 4, na))
        for i in range(na):
            w.append((0x1a3978 + 4 * i, 4, 0x199d78 + 0x27 * r.randrange(nl)))
        w += [(0x1a3a80, 1, r.choice([0, 1])), (0x1a3a81, 1, r.choice([0xff, 0xfe]))]
        # the traps' countdown (kind 1Bh's disease): run out, or not yet
        w.append((0x195798, 4, r.choice([0, 1, 1000])))
    if links2:
        w += links2_writes(r, fx, player, crs, cam)
    mode_fw = []
    MODE_KIND[0] = None
    if modes:
        mw, mode_fw = modes_writes(r, player, 'potion' if n - count - AIMS >= NMODES else None)
        w += mw
        # the player's and the creatures' 27 equipment slots (block +
        # 16Fh) cleared: as the pool's words 67C04, 2F9EE and the hit
        # 2D62F followed them as objects and faulted before the modes'
        # screens were reached
        w += [(o + 0x47 + 0x16f + 4 * i, 4, 0) for o in [player] + crs for i in range(27)]
    w = [(a, s, v & ((1 << (8 * s)) - 1)) for a, s, v in w]
    for a, s, v in w:
        e.write(a, v.to_bytes(s, 'little'))
    # the view's pictures (5CE17, run for real) read their headers through
    # these globals: they point at zeros at 1F00000h (the same on both
    # sides, never allocated, not compared). The view picture's +6 - the
    # pitch attack, missile and the frame read - is copied from the object
    # chosen above, so those paths see what they saw before.
    hud = [(0x195b68, 4, HUDZ), (HUDZ + 6, 2, e.u16(e.u32(0x195b68) + 6))]
    hud += [(a, 4, HUDZ + 0x100) for a in (0x195d74, 0x195b78, 0x195c7c, 0x195c80, 0x195c84,
                                            0x190904, 0x190908, 0x19090c, 0x190910)]
    # one shared picture header there, 3 x 5 (the drawings' arguments differ)
    hud += [(HUDZ + 0x104, 2, 3), (HUDZ + 0x106, 2, 5)]
    # the compass's pointing needle (on with [1940D6] bit 4, 58h above)
    # aims at the first creature through C808D
    hud += [(0x195a7c, 4, crs[0])]
    for a, s, v in hud:
        e.write(a, v.to_bytes(s, 'little'))
    w += hud
    q.clear()
    q.update({0x23c72: [r.choice([0, 1, 1]) for _ in range(30)],
              0x40afd: [r.choice([0, 0, 1]) for _ in range(10)],
              0x12a870: [r.choice([0, 0, 0, 0, 0, 1]) for _ in range(12)],
              0xc808d: [r.randrange(0x800) for _ in range(30)],
              0x13f4b: [r.choice([0, 1]), r.choice([0, crs[0]])] * 4,
              0x77960: [r.choice([0, 1]) for _ in range(6)],
              0x7e350: [r.getrandbits(16) for _ in range(6)], 0x7e351: [r.getrandbits(16) for _ in range(6)],
              0xce6d4: [r.randrange(-20, 20) & 0xFFFFFFFF for _ in range(6)]})
    # XnGine's record under the cursor (12A608): the objects the case drew
    # for the old 13F4B stand-in (0 or the first creature), no new draws
    q[0x12a608] = q[0x13f4b][1::2]
    if MODE_KIND[0] == 'talk':
        q[0x8b48b] = [MODE_TEXT] * 8
    if PART == 'main':
        # what 50E3F (death or a load) answers: the restart's 3A3CE gets it
        q[0x50e3f] = [r.getrandbits(32) for _ in range(6)]
    if links_aim:
        q[0x99922] = [r.choice([0, 1]) for _ in range(8)]
    if links2:
        # creatures hearing a door (99922's alert, 6328F)
        q[0x6328f] = [r.choice([0, 1, 1]) for _ in range(3)]
    if mon_aim or links2:
        # the creature's texture record: loaded (TEX) at once, or after waits
        e.write(TEX, bytes(0x100))
        plant[:] = [r.choice([0, 1, 5, 0xc, 0x11, 0x12, 0x12, 0x13]) for _ in range(6)]
        q[0x135d00] = [0] * r.choice([0, 0, 1, 2]) + [TEX] * 40
    ans = ' '.join('%x=%s' % (a, ','.join('%x' % v for v in vs)) for a, vs in sorted(q.items()))
    for s in stales.values():
        s.clear()
    nf = r.choice([1, 2, 3, 4, 6])
    fws, outs = [], []
    for f in range(nf):
        fw = frame_writes(player, weapon) + (input_writes() if PART == 'main' else [])
        if aimed:
            fw += aim_writes(f, fw, book, bspell, player)
        if modes:
            fw += [(a, s_, r.choice(v) if isinstance(v, list) else v) for a, s_, v in mode_fw]
        fw = [(a, s, v & ((1 << (8 * s)) - 1)) for a, s, v in fw]
        fws.append(fw)
        for a, s, v in fw:
            e.write(a, v.to_bytes(s, 'little'))
        calls.clear()
        inlink[0] = 0
        # (a fault inside 37014, 2118B or 4C242 never reached its return)
        inside[0] = None
        try:
            if PART == 'main':
                iterate()
            else:
                e.call(0x1025b, budget=BUDGET)
            res = 'ok'
        except emu.GameExit:
            res = 'exit'
        except emu.Hang:
            res = 'hang'
        except emu.Bound:
            res = 'bound'
        except emu.Fault:
            res = 'fault'
        xn = b''.join(e.read(a, k) for a, k in XN)
        outs.append('%s %s %s %08x %x' % (res, timestubs.time_digest(calls), pw.digests(), fnv(xn),
                                         e.u32(emu.RAND_SEED)))
        if os.environ.get('FRAME_DEBUG'):
            print('#', n, f, MODE_KIND[0] if modes else '', res, ' ; '.join(calls), file=sys.stderr)
            if res == 'fault':
                print('fault', n, f, getattr(e, 'fault', ''), file=sys.stderr)
        if res in ('exit', 'hang', 'fault', 'bound'):
            break
    print('%d | %s%s | %s | %s | %s | %s' % (
        n, 'monster ' if mon_aim or links2 else '', ' '.join('%x:%d:%x' % t for t in w), ans,
        ' ; '.join(' '.join('%x:%d:%x' % t for t in fw) or '-' for fw in fws),
        ' '.join('%x=%s' % (a, ','.join('%x' % v for v in vs)) for a, vs in sorted(stales.items())),
        ' ; '.join(outs)))
if os.environ.get('FRAME_LINKSTATS'):
    print('# links callees entered:', ' '.join('%x:%d' % kv for kv in sorted(link_stats.items())), file=sys.stderr)
