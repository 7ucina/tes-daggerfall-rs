"""rest.c's rest screen (tests/restloop.rs): its frame 7193D, alone or a
few frames in a row with the clock ticking and the mouse scripted between
them, and the end of resting 7212B.

Each case restores a pool-backed world (harness/poolworld.py) with the
player, fills the fixed buffers from fill(case*8+k) and applies overrides
('addr:width:value'; 'addr:a:size:seed' a heap block, A00AF from rest.c
line 1, filled with fill(seed, size), its address written at addr). Time
passing (4AC01), the hour's rest 71606 and its fatigue, may-I-rest 7269F
(with the tavern's room 1F5FD/1F525), the room's expiry 72851, the skill
tally 3CCA3, sprintf, itoa, strlen, the point-in-rectangle test 8D800 and
the heap run for real; time's own callees are stubbed as gen_time's
(harness/timestubs.py; their log goes into the line as its length and
digest). The rest are stubbed and logged as 'addr regs' (144F68 and
7CA85 with their stack argument, A0040 only on the VGA page with its
two); 6CB53 (an image: the case's heap blocks), 7DF35 (the building) and
6D13E answer from per-address queues in the line. 12B136 lets the button
go.

Line: case op seed | overrides | answers | frames | result | calls |
digests: the buffers, the prompt text, the bytes at LOW (hex), DGROUP, the arena, the arena top,
the seed, the time log. A frame is 'ticks.button.x.y' (the ticks added
to [46C] before it, the button [12AC00] and the mouse)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from unicorn import UC_HOOK_CODE  # noqa: E402
import emu  # noqa: E402
import timestubs  # noqa: E402
import bound  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

CLS, REC, BLD, CAM, TXT, SLOT = 0x300000, 0x301000, 0x302000, 0x303000, 0x310000, 0x304000
BUFS = [(CLS, 0x80), (REC, 0x40), (BLD, 0x40), (CAM, 0x80)]
PROMPT = (TXT + 55000, 0x80)
# bytes outside DGROUP the screen writes: the colour, the interruption, the
# key flag, the button
LOW = (0x12b508, 0x142309, 0x142324, 0x12ac00)
REST_C = 0x1760d6
# PART 'screen' (gen_restscreen.py, tests/restloop.rs's screen test): the
# screen's drawing runs for real - the clear 143914, XnGine's copies 144F68,
# 144FB4, 144ED8 and the hours' text 7CA85 - on a 320 x 200 screen at
# 1D00000h (each case's random picture), the fill colours i x 01010101h,
# the real fonts with font 4 current; the rest screen's images get the
# game's sizes; the screen's digest ends the line
PART = globals().get('PART', '')
DRAWN = (0x143914, 0x144fb4, 0x144ed8, 0x144f68, 0x7ca85) if PART == 'screen' else ()
SCR, SCRN, FONTBASE = 0x1D00000, 320 * 200, 0x1C00000
FONT_FILES = [open(os.path.join(sys.argv[2], 'ARENA2', 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]

# address -> registers logged; (stack arguments logged, popped bytes)
STUBS = {0x143914: 1, 0x144fb4: 4, 0x144ed8: 4, 0xc808d: 4, 0x144f68: 4, 0x12b136: 0, 0x8c4e4: 1, 0x3ec2a: 2, 0x3f09f: 2,
         0x7ca85: 4, 0x6cb53: 2, 0x7df35: 1, 0x6d13e: 1, 0xc1500: 4, 0x4ff2e: 0, 0x66b7a: 0, 0x66c5b: 0,
         0x69938: 3}
# the view's pictures 5CE17 run (the port's hud::draw); XnGine draws them
STACK = {0x144f68: (1, 4), 0x7ca85: (1, 4), 0x144fb4: (1, 4), 0x144ed8: (2, 8)}
REGS = ('eax', 'edx', 'ebx', 'ecx')
ANSWERED = (0x6cb53, 0x7df35, 0x6d13e)
BUTTONS = [(0x57, 0x3f, 0x86, 0x56), (0x88, 0x3f, 0xb7, 0x56), (0xb9, 0x3f, 0xe8, 0x56),
           (0x8c, 0x4c, 0xb3, 0x55)]

pw = PoolWorld(sys.argv[1], sys.argv[2])
PROMPT0 = pw.e.read(*PROMPT)  # the prompt buffer as the session has it
e = pw.e
bound.install(e, 0x724dc, 64)  # the pass-out recursion (gen_rest.py)


# The rest screen spins at 71B62 (after the prompt) and 71D59 (after
# loitering's) until [142324] clears - the keyboard interrupt's work,
# absent here: a code hook at the spin is that interrupt letting the key
# go (logged as the spinning address; the port calls TimeHooks::call).
def key_release(uc, addr, size, data):
    if e.u8(0x142324) != 0:
        e.flush_logs()
        calls.append('%x' % addr)
        e.w8(0x142324, 0)


for _a in (0x71b62, 0x71d59):
    e.uc.hook_add(UC_HOOK_CODE, key_release, begin=_a, end=_a)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
calls, queues = [], {}
tlog = timestubs.TimeLog()


def stub(addr, n):
    def fn(m):
        parts = ['%x' % addr] + ['%x' % m.reg(x) for x in REGS[:n]]
        k, pop = STACK.get(addr, (0, 0))
        parts += ['%x' % m.stack_arg(i) for i in range(k)]
        m.pop_args = pop
        calls.append(' '.join(parts))
        if addr == 0x12b136:  # the wait: the button is let go
            m.w8(0x12ac00, 0)
        q = queues.get(addr)
        m.set_reg('eax', q.pop(0) if q else 0)
    return fn


# callees with stack arguments, queued answers or the wait's side effect
# stay Python stubs; the rest log their registers and return 0 natively
# (stubhook), the same lines in the same order
for a, n in STUBS.items():
    if a in DRAWN:
        continue
    if a in STACK or a in ANSWERED or a in (0x12b136, 0xc808d):
        e.stub(a, stub(a, n))
    else:
        e.record(a, '%x' % a, calls, regs=REGS[:n], set_eax=0)


def vga(m):
    """The checked memset only where it clears the VGA page (7212B)."""
    if m.reg('eax') != 0xA0000:
        return emu.PASS
    calls.append('a0040 %x %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                              m.stack_arg(0), m.stack_arg(1)))
    m.pop_args = 8


e.stub(0xa0040, vga)
# the guards' warning from 7269F; time passing's own call runs the port's 40C87
e.record(0x40c87, '40c87', calls, regs=('eax',), unless=lambda ret: 0x4ab2f <= ret < 0x4b0c3)
# 72360 is rest.c's own (runs for real); 3EC2A is logged with the rest
timestubs.install(e, tlog, skip={0x3ec2a, 0x72360})


class Over:
    def __init__(self):
        self.ops = []

    def w(self, a, width, v):
        v &= (1 << (8 * width)) - 1
        e.write(a, v.to_bytes(width, 'little'))
        self.ops.append('%x:%d:%x' % (a, width, v))

    def a(self, at, size, seed):
        p = e.call(0xa00af, eax=size, edx=REST_C, ebx=1)
        e.write(p, fill(seed, size))
        e.w32(at, p)
        self.ops.append('%x:a:%x:%x' % (at, size, seed))
        return p


def pick(*vals):
    return r.choice(vals)


def inside(button, edge):
    x0, y0, x1, y1 = button
    if edge and r.random() < 0.3:
        # the edges between the choice's buttons (86h|88h, B7h|B9h)
        return pick(0x86, 0x87, 0x88, 0xB7, 0xB8, 0xB9, 0xE8, 0xE9, 0x56, 0x57), pick(0x3F, 0x56, 0x4C, 0x50)
    return pick((x0, y0), (x1, y1), (x0, y1), (x1, y0), ((x0 + x1) // 2, (y0 + y1) // 2),
                (x0 - 1, y0), (x1 + 1, y1), (x0, y0 - 1), (x1, y1 + 1)) if edge else \
        ((x0 + x1) // 2 + r.randrange(-8, 9), (y0 + y1) // 2 + r.randrange(-4, 5))


def mouse(aim):
    if aim:
        x, y = inside(r.choice(BUTTONS), r.random() < 0.4)
    else:
        x, y = r.randrange(320), r.randrange(200)
    return pick(1, 1, 0) if aim else pick(0, 0, 1), x, y


HUDZ = 0x1F00000


def screen_setup(n):
    """PART 'screen': the screen, its rows, pitch and clip, driver 0's
    fill colours and the fonts, font 4 current (tests/restloop.rs
    screen_setup does the same)."""
    e.write(SCR - 0x800, bytes(fill(n * 8 + 7, SCRN + 0x1000)))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    # the game's full-screen clip: its last row and column values, C7h
    # and 13Fh (269F1, 9B667 write C7h/A0h), so the clear stops a row short
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.w32(0x143550, SCR)
    e.w32(0x142923, 0)
    for i in range(256):
        e.w32(0x149980 + 4 * i, i * 0x01010101)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONT_FILES[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=4)


def sized(o, p):
    """PART 'screen': an image of the game's size and place (its x, y,
    width and height words, the pixels within the 40h-byte block)."""
    if PART == 'screen':
        o.w(p, 2, r.randrange(0, 320))
        o.w(p + 2, 2, r.randrange(0, 200))
        o.w(p + 4, 2, r.randrange(1, 9))
        o.w(p + 6, 2, r.randrange(1, 7))
    return p


def case(n, hud=False):
    pw.restore()
    player = pw.player(0x300)
    pl = player + 0x47
    o = Over()
    for k, (a, size) in enumerate(BUFS):
        e.write(a, fill(n * 8 + k, size))
    if PART == 'screen':
        screen_setup(n)
    # the prompt's buffer is digested: back to the session's own bytes, or
    # a shorter prompt keeps an earlier case's tail (LEAKCHECK)
    e.write(PROMPT[0], PROMPT0)
    op = pick('frame', 'frame', 'frame', 'seq', 'seq', 'end')
    aim = r.random() < 0.7
    # the screen's modes and state
    o.w(0x196274, 1, pick(0x10, 0x10, 0x10, 0x10, 8, 0, 0x13))
    o.w(0x19626f, 1, pick(0x10, 0x10, 0, 4))
    state = pick(0, 0, 1, 2, 2, 3, 3, 4, 0xFF)
    o.w(0x190d1a, 1, state)
    o.w(0x1a4a2c, 1, pick(0, 0, 1))
    o.w(0x190dd0, 2, pick(0, 1, 1, 2, 3, 5, 99, 0xFFFF, r.randrange(0x10000)))
    o.w(0x195b8c, 4, pick(0, 1, 3, 4, 5, 99, 100, 0xFFFFFFFF, 0x80000000, 0x10002, r.getrandbits(32)))
    ticks = r.getrandbits(32)
    o.w(0x46c, 4, ticks)
    hour = pick(9, 9, 0x20, 0, 0xFFFFFFFF, r.getrandbits(32))
    o.w(0x1a4a20, 4, hour)
    o.w(0x190cbc, 4, (ticks - pick(hour, hour + 1, hour - 1, 0, r.getrandbits(32))) & 0xFFFFFFFF)
    # what ends it at once
    o.w(0x195b14, 4, pick(0, 0, 0, 0, 0, 0, 1))
    o.w(0x196299, 1, pick(0, 0, 0, 0, 0, 0, 1))
    o.w(0x142309, 1, pick(0, 0, 0, 0, 0, 0, 1))
    o.w(0x142324, 1, pick(0, 0, 0, 0, 0, 1))
    o.w(0x196279, 1, pick(0, 0, 0, 0, 1))
    # what 7212B sets back (zeros and 10000 in the booted session)
    o.w(0x196272, 1, pick(0, 1, 2))
    o.w(0x196294, 1, pick(0, 1))
    o.w(0x19629b, 1, pick(0, 1))
    o.w(0x195d48, 4, pick(10000, 0, 3))
    o.w(0x12b508, 1, pick(0, 0x91))
    # the room (72851: the building of the camera [195AA4] - 7DF35 answers)
    o.w(0x195aa4, 4, CAM)
    o.w(CAM + 0x43, 4, 0)
    o.w(REC + 0x18, 1, pick(0xF, 0xF, 2))
    o.w(REC + 0xF, 1, pick(0, 0, 2, 3))
    clock = pick(r.getrandbits(32), r.randrange(0, 518400 * 3))
    o.w(0x195bf4, 4, clock)
    o.w(REC + 2, 4, clock + pick(-1, 0, 1, 1000))
    # may I rest (7269F): outdoors in the wild, in a town, indoors
    o.w(pl + 0x78, 4, pick(0, 0, 0, 7))
    world = e.u32(0x195ac4)
    o.w(world + 0x1f, 4, pick(999 << 16, 1000 << 16, r.getrandbits(32)))
    o.w(world + 0x1b, 2, pick(0xFFFF, 3))
    o.w(0x1789fa, 1, pick(1, 1, 2, 0))
    o.w(0x195bdc, 4, BLD)
    o.w(BLD + 0x22, 1, pick(0, 4, 7, 9, 10))
    o.w(0x195a9c, 4, REC)
    o.w(REC + 0x12, 2, pick(0x29, 3))
    o.w(REC + 0x14, 4, pick(0x11, 0x33))
    o.w(pl + 0x74, 4, pick(0x11, 0x22))
    # the player: health, spell points, fatigue and its most (STR + END)
    mx = pick(10, 100, 300, r.randrange(0x10000))
    o.w(pl + 0x7E, 2, mx)
    o.w(pl + 0x7C, 2, pick(mx, mx, mx - 1, mx - 3, r.randrange(0x10000)))
    sp = pick(0, 50, 200, r.randrange(0x10000))
    o.w(pl + 0x8F, 2, sp)
    o.w(pl + 0x8D, 2, pick(sp, sp, sp - 1, r.randrange(0x10000)))
    st, en = pick(50, 100, 30, r.randrange(0x10000)), pick(50, 100, 70, r.randrange(0x10000))
    o.w(pl + 0x20, 2, st)
    o.w(pl + 0x28, 2, en)
    o.w(pl + 0x30, 2, pick(st, 50, r.randrange(101)))
    o.w(pl + 0x38, 2, pick(en, 50, r.randrange(101)))
    if aim and r.random() < 0.15:
        # STR + END negative: the fatigue word (unsigned) against a
        # negative most
        st, en = 0x10000 - pick(1, 2, 0x40), pick(0, 0, 1)
        o.w(pl + 0x20, 2, st)
        o.w(pl + 0x28, 2, en)
        o.w(pl + 0x7C, 2, mx)
        o.w(pl + 0x8D, 2, sp)
    most = ((st if st < 0x8000 else st - 0x10000) + (en if en < 0x8000 else en - 0x10000)) << 6
    o.w(pl + 0x9B, 2, pick(most, most, most - 1, 64, 0, r.randrange(0x10000)))
    o.w(pl + 0x9D, 2, r.randrange(101))
    o.w(pl + 0x43, 1, pick(0, 1, 7, 8))
    o.w(pl + 0x1FD, 4, clock - pick(0, 960, 961, 5000))
    o.w(pl + 0x236, 1, pick(0, 1, 2, 4, r.randrange(256)))
    o.w(pl + 0x234, 2, pick(0, 8, r.randrange(0x10000)))
    o.w(0x195bec, 4, CLS)
    o.w(CLS + 4, 2, pick(0, 8, r.randrange(0x10000)))
    o.w(0x195d7c, 4, pick(0, 0, 0, 1))
    # a transformation waiting (7212B's movies) and the last tally
    o.w(pl + 0x1F3, 4, pick(0, 0, 1, 0x100, r.getrandbits(32)))
    o.w(pl + 0x40, 2, pick(0, 0x10, 0x10, 0xFFEF, r.randrange(0x10000)))
    o.w(pl + 0x6C, 2, pick(0, 1, 0x100))
    o.w(0x195998, 4, clock - pick(0, 0x168, 0x169, 5000, r.getrandbits(32)))
    # the image: a heap block, none, or freed already (drawing it faults)
    img = pick('a', 'a', 'a', 'a', 0, 0x97979797)
    if img == 'a':
        sized(o, o.a(0x1a4a28, 0x40, n * 8 + 5))
    else:
        o.w(0x1a4a28, 4, img)
    # the prompt's buffer [195C44] + 55000 (0 in the booted session)
    o.w(0x195c44, 4, pick(TXT, TXT, TXT, 0))
    # the mouse and the frames
    click, mx_, my_ = mouse(aim)
    o.w(0x12ac00, 1, click)
    o.w(0x12ac04, 2, mx_)
    o.w(0x12ac06, 2, my_)
    frames = []
    if op == 'seq':
        for _ in range(pick(2, 3, 4, 6)):
            b, x, y = mouse(r.random() < 0.3)
            frames.append((pick(0, 1, 9, 10, 0x21, r.randrange(40)), b, x & 0xFFFF, y & 0xFFFF))
    if hud:
        # the aim block: the view's pictures (5CE17, run for real) pointed
        # at zeros at 1F00000h with a 3 x 5 header at +100h, both needles
        # on, the pointing one at the player, and now and then a view
        # header past memory (5CE17 faults there)
        o.w(0x195b68, 4, pick(HUDZ, HUDZ, HUDZ, 0xFFFFFF00))
        for a in (0x195d74, 0x195b78, 0x195c7c, 0x195c80, 0x195c84, 0x190904, 0x190908, 0x19090c, 0x190910):
            o.w(a, 4, HUDZ + 0x100)
        o.w(HUDZ + 0x104, 2, 3)
        o.w(HUDZ + 0x106, 2, 5)
        o.w(0x1940d6, 1, pick(0x18, 0x10, 0x18))
        o.w(0x195a7c, 4, pick(player, player, 0))
        o.w(0x195a98, 4, player)
        o.w(0x195aa4, 4, player)
        o.w(0x46c, 4, r.getrandbits(32))
        queues[0xc808d] = [r.randrange(0x800) for _ in range(4)]
    # the answers: images (heap blocks made now), the building, a path
    keep = queues.get(0xc808d)
    queues.clear()
    if keep:
        queues[0xc808d] = keep
    queues[0x6cb53] = [sized(o, o.a(SLOT + 4 * i, 0x40, n * 8 + 6 + i)) for i in range(2)]
    queues[0x7df35] = [pick(0, REC, REC)]
    queues[0x6d13e] = [r.getrandbits(32)]
    ansline = ' '.join('%x=%s' % (a, ','.join('%x' % v for v in queues[a]))
                       for a in ANSWERED + ((0xc808d,) if 0xc808d in queues else ()))
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    tlog.clear()
    res = '0'
    try:
        if op == 'end':
            e.call(0x7212b, budget=20_000_000)
        else:
            e.call(0x7193d, budget=20_000_000)
            for dt, b, x, y in frames:
                e.w32(0x46c, (e.u32(0x46c) + dt) & 0xFFFFFFFF)
                e.w8(0x12ac00, b)
                e.w16(0x12ac04, x)
                e.w16(0x12ac06, y)
                e.call(0x7193d, budget=20_000_000)
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        res = 'hang'
    except emu.Bound:
        res = 'bound'
    except emu.GameExit:
        res = 'exit'
    low = ''.join('%02x' % e.u8(a) for a in LOW)
    screen = ' %08x' % fnv(e.read(SCR - 0x800, SCRN + 0x1000)) if PART == 'screen' else ''
    print('%d %s %x | %s | %s | %s | %s | %s | %s %08x %s %s %x %s%s' % (
        n, op, seed, ' '.join(o.ops), ansline, ' '.join('%x.%x.%x.%x' % f for f in frames) or '-', res,
        ' ; '.join(calls) or '-', ' '.join('%08x' % fnv(e.read(a, s)) for a, s in BUFS),
        fnv(e.read(*PROMPT)), low, pw.digests(), e.u32(emu.RAND_SEED), timestubs.time_digest(tlog), screen))

for n in range(count):
    case(n)
# the aim block (its own stream, after the random cases)
r = random.Random(int(sys.argv[3]) * 1000 + 1 if len(sys.argv) > 3 else 1001)
for n in range(count, count + 200):
    case(n, True)
