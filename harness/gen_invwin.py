"""The inventory window (tests/invwin.rs, src/invwin.rs): a frame of it
92903 with a scripted click on one of its buttons or cells, opening it
926AD / 922F6, closing it 92BF7, drawing it 92ED8, and directly the
clicks (9401E slots, 94264 rows, 94324 the paper doll, 945C0, 946D4),
hiding 98224, stealing 97E4B, identifying 980DF, giving back 98008,
dropping gold 97DE2, the weapons in hand 98F7A, the values 991E7, the
wagon 97271/9721F/97CC9, arrows 973B3, the hidden share 94D5A and
5FD36.

A pool-backed world (harness/poolworld.py, as gen_invuse): the player
and its four category containers, the wagon, a pile on the floor and a
bag the player carries, then the case's items (8DCE3 + 5E540) under
those. Everything the window calls that is ported runs for real: the
inventory actions 94FA8/949AA/954DD (their own unported callees stubbed
as gen_invuse does), 95F82, 97101, 96B77, 972C7, the object library, the
haggle (97A85, 97B2A, 9784E, 97BD9, 97764), money, quest events 4BBD8,
the text expander (%it, %kg), sprintf/itoa, the screen copies (A1023
into [143550], a buffer here) and 9830F (the stack words it never sets
are read at its entry and logged "9830f longest index").

Stubbed and recorded (tag = the address): the message boxes 3EC2A /
3F09F, the message line 7CBA1, the pictures 92349/92476, 144F68/144FB4,
7CA1F, 93A6A/93BD9/93DCB, 58E15, CE31C, CD308/CD31A/135E90, sounds
69938, 30F39, 728D2, 3B1F3, the guards 40C87, the number typed 8C4E4
(puts the case's amount in [195B8C]), the key binding 42F0F (answers the
case's value), the closing callback [195ADC] (4F5F3 here), the input
12B136 (clears [12AC00]), and gen_invuse's list.

Line: OP n seed args | set-up | result calls | digests."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import bound  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
# 92BF7 walks up from the pile [195B20] (+43h) to the one the window
# started from; from one not above it the walk goes round for ever. The
# port stops at the first pile met twice - here too (92D42, the step).
bound.revisit(e, 0x92d42, lambda e: e.u32(0x195b20))
# 96AB4's settling walks (8E357 with 92013, then 9219A): items moved
# during them can be met again and again, for ever. The port counts the
# visits of one 96AB4 across both walks and gives up at the 20001st,
# before acting (invwin.rs settle_lent): the original is stopped at that
# callback entry (only entries from the walker, 8E37C, count).
SETTLE_VISITS = 20_000
_settle = [0]


def _settle_enter(uc, a, size, _):
    _settle[0] = 0


def _settle_visit(uc, a, size, _):
    if e.u32(e.reg('esp')) != 0x8e37f:
        return
    _settle[0] += 1
    if _settle[0] > SETTLE_VISITS:
        e.bounded = '%x' % a
        uc.emu_stop()


e.uc.hook_add(emu.UC_HOOK_CODE, _settle_enter, begin=0x96ab4, end=0x96ab4)
for _cb in (0x92013, 0x9219a):
    e.uc.hook_add(emu.UC_HOOK_CODE, _settle_visit, begin=_cb, end=_cb)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000

SCRATCH, SLOTBUF, CAMERA, CREATURE, MAPREC = 0x600000, 0x620000, 0x621000, 0x622000, 0x623000
SHOPREC, REPREC, KINDS, FLAGBUF, HITMAP = 0x624000, 0x624100, 0x624200, 0x624300, 0x625000
SCREEN, PICS = 0x700000, 0x710000
CIF = PICS + 9 * 0x10000
# fill()ed every case: [195C44]'s two buffers, the sound slot record,
# the camera, the creature, the map record, the shop and repairer
# records, the shop's kinds, the wagon flag byte, the hit map, the screen
BUFS = [(SCRATCH + 0xd6d8, 0x200), (SCRATCH + 0xf618, 0x100), (SLOTBUF, 0x80), (CAMERA, 0x20),
        (CREATURE, 0x100), (MAPREC, 0x40), (SHOPREC, 0x40), (REPREC, 0x10), (KINDS, 0x40), (FLAGBUF, 0x10),
        (HITMAP, 0x7d * 0xd0), (SCREEN, 64000)]
# the pictures [1AA41C..1AA43C] (filled, then headers written), the icons
PICBUFS = [(PICS + k * 0x10000, 0x10000) for k in range(9)]
# PART 'screen' (gen_invscreen.py, tests/invwin.rs's screen test): the
# window drawn for real (92ED8 only, its own stream): XnGine's copies
# 144F68/144FB4, the two-colour text 7CA1F (the real fonts, font 4
# current), the doll's copy CE31C, the item pictures 93A6A and marks 93DCB
# with the sprite C0700 (code buffer CODEBUF); the window's pictures the
# game's files (92349 reads them whole: INVE00/01/02/05/06/07I0.IMG,
# SHOP00I0.IMG, INVE16I0.CIF; the two named at run time stay random);
# 135D00 answers RECBUF, or a miss for 135E39 to retry (+0Ch its
# picture: the case's size, flags and offset, random pixels 100h apart);
# the doll's buffer [195B64] random. The screen's digest is BUFS' last.
PART = globals().get('PART', '')
CODEBUF, RECBUF, DOLLBUF, FONTBASE = 0x900000, 0x920000, 0x930000, 0x940000
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')
GAME_PICS = {0: 'INVE00I0.IMG', 1: 'INVE01I0.IMG', 2: 'INVE02I0.IMG', 3: 'INVE05I0.IMG', 4: 'INVE06I0.IMG',
             5: 'INVE07I0.IMG', 8: 'SHOP00I0.IMG'}
PIC_FILES = {k: open(os.path.join(ARENA2, f), 'rb').read() for k, f in GAME_PICS.items()}
CIF_FILE = open(os.path.join(ARENA2, 'INVE16I0.CIF'), 'rb').read()
FONT_FILES = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
SELECTED, OTHER, WAGON = 0x1aa55c, 0x1aa57c, 0x1959e8
LOW = e.read(0, 0x10000)

# PART 'screen': the paper doll's files (slot k of DFILES), its face buffer
# [195B78] and shade table [1AA600]
DFILES, DSLOT, DFACE, DSHADE = 0xA00000, 0x20000, 0xB00000, 0xB20000
doll_case = [0, 0]  # the case number, loads so far


def doll_load(m):
    a = m.reg('eax')
    raw = m.read(a, 0x40)
    name = raw[:raw.index(0)].decode('latin-1') if 0 in raw else raw.decode('latin-1')
    k = doll_case[1]
    doll_case[1] += 1
    at = DFILES + k * DSLOT
    path = os.path.join(ARENA2, name.upper())
    m.write(at, bytes(DSLOT))
    if os.path.exists(path):
        data = open(path, 'rb').read()[:DSLOT - 0x10]
        tag = name.upper()
    else:
        data = bytes(fill(doll_case[0] * 32 + 50 + k, 0x1000))
        tag = '-'
    m.write(at, data)
    m.flush_logs()
    calls.append('6cb53 %s %x' % (tag, m.reg('edx')))
    m.set_reg('eax', at)


calls = []
frame = [None]
answers = {}
for addr, regs in [(0x3ec2a, ('eax', 'edx')), (0x3f09f, ('eax', 'edx')), (0x7cba1, ('eax',)),
                   (0x5a91a, ('eax',)), (0x3b1f3, ('eax',)), (0x2e914, ('eax', 'edx', 'ebx')),
                   (0x3edf4, ('eax', 'edx', 'ebx')), (0x3eee0, ('eax', 'edx', 'ebx')),
                   (0x417c8, ('eax',)), (0x59b7b, ('eax',)), (0x58e15, ('eax', 'edx')), (0x728d2, ()),
                   (0x4bc43, ('eax', 'edx')), (0x5abe6, ('eax', 'edx', 'ebx')), (0x88213, ('eax', 'edx')),
                   (0x5f5e7, ('eax',)), (0x75172, ('eax', 'edx')), (0x69938, ('eax', 'edx', 'ebx')),
                   (0x96f95, ('eax',)), (0x7de23, ('eax',)), (0x8a4e4, ('eax',)), (0x5afd5, ('eax',)),
                   (0x60430, ('eax', 'edx')), (0x6077f, ('eax', 'edx')), (0x5f75b, ('eax', 'edx')),
                   (0x92349, ()), (0x92476, ()), (0xcd308, ()), (0xcd31a, ()), (0x135e90, ()),
                   (0x93bd9, ('eax', 'edx', 'ebx')),
                   (0x30f39, ()), (0x40c87, ('eax',)),
                   (0x4f5f3, ())]:
    if PART == 'screen' and addr in (0x93bd9, 0x58e15):
        continue  # the gold's picture and the paper doll run for real on the screen
    e.record(addr, '%x' % addr, calls, regs=regs)
if PART == 'screen':
    # a miss (0) where (archive ^ record) & 3 is 0, unless just after
    # 135E39: the retry finds it
    e.record(0x135d00, '135d00', calls, regs=('eax', 'edx', 'ebx'),
             ret=lambda: 0 if (e.reg('eax') ^ e.reg('edx')) & 3 == 0
             and not (calls and calls[-1].startswith('135e39')) else RECBUF)
    e.record(0x135e39, '135e39', calls, regs=())
    # the paper doll 58E15 runs for real: its file loads (6CB53) are
    # answered with the named file from ARENA2 (random bytes where there's
    # none) in slot k of DFILES; A0024 and 4D195 logged; its entry logs the
    # caller's ESP (the doll keeps an item copy at ESP - ACh), which the
    # test reads back from the line
    e.stub(0x6cb53, doll_load)
    e.record(0xa0024, 'a0024', calls, regs=('eax', 'ebx'))
    e.record(0x4d195, '4d195', calls, regs=('eax',))

    def doll_entry(uc, a, size, u):
        e.flush_logs()
        calls.append('58e15 %x %x %x' % (e.reg('eax'), e.reg('edx'), e.reg('esp')))
    e.uc.hook_add(emu.UC_HOOK_CODE, doll_entry, begin=0x58e15, end=0x58e15)
    e.uc.ctl_flush_tb()
else:
    e.record(0x93a6a, '93a6a', calls, regs=('eax', 'edx', 'ebx'))
    e.record(0x93dcb, '93dcb', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
spawned = [0]
e.record(0x63495, '63495', calls, regs=('eax',), ret=lambda: spawned[0])
e.record(0x42f0f, '42f0f', calls, regs=('eax',), ret=lambda: answers['key'])


def five(addr):
    """A routine with a fifth (stack) argument: logged too, popped."""
    def fn(m):
        calls.append('%x %s %x' % (addr, ' '.join('%x' % m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx')),
                                   m.stack_arg(0)))
        m.pop_args = 4
    e.stub(addr, fn)


if PART != 'screen':
    for a in (0x144f68, 0x144fb4, 0x7ca1f, 0xce31c):
        five(a)
else:
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONT_FILES[i])


def screen_setup(n, writes):
    """PART 'screen', each case after the restore (the image holds
    XnGine's screen and font state): the screen's rows, pitch, the game's
    full-screen clip, the fonts (font 4 current); the window's pictures
    from the game's files over the random ones; C0700's code buffer and
    135D00's record (tests/invwin.rs screen_setup does the same)."""
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=4)
    for k, data in PIC_FILES.items():
        e.write(PICS + k * 0x10000, data)
    e.write(CIF, CIF_FILE)
    e.write(RECBUF, bytes(fill(n * 32 + 40, 0x10000)))
    # the paper doll's buffer [195B64] (58E15 reads the figure back into
    # it; CE31C copies it; the pointer is written with the others below),
    # its face buffer and shade table; the doll drawn when [1940D8] bit 8
    # is set; the player's face and vampire race (race and sex are written
    # with the player below)
    e.write(DOLLBUF, bytes(fill(n * 32 + 41, 0x10000)))
    e.write(DFACE, bytes(fill(n * 32 + 42, 0x11000)))
    e.write(DSHADE, bytes(fill(n * 32 + 43, 0x10000)))
    doll_case[0], doll_case[1] = n, 0
    w(writes, 0x195b78, 4, DFACE)
    w(writes, 0x1aa600, 4, DSHADE + r.choice([0, 0, 0, r.randrange(1, 0x100)]))
    w(writes, 0x1940d8, 1, r.getrandbits(8) | (8 if r.random() < 0.95 else 0))
    pb = e.u32(0x195be0)
    w(writes, pb + 0x40, 2, r.getrandbits(16))
    w(writes, pb + 0x80, 1, r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, r.randrange(0, 20)]))
    w(writes, pb + 0x1f2, 1, r.randrange(0, 8))
    w(writes, 0x147954, 4, CODEBUF)
    hdr = RECBUF + 0x100
    w(writes, RECBUF + 0xc, 4, hdr)
    w(writes, hdr + 4, 2, r.choice([4, 8, 16, 24, 32, r.randrange(3, 64), r.randrange(3, 120)]))
    w(writes, hdr + 6, 2, r.choice([4, 8, 16, 24, 32, r.randrange(3, 64), r.randrange(3, 120)]))
    w(writes, hdr + 8, 2, r.choice([0, 0, 0x8000, r.getrandbits(16) & ~8]))
    w(writes, hdr + 0xe, 4, r.choice([0x20, 0x40, r.randrange(0x12, 0x200)]))


def typed(m):
    m.w32(0x195b8c, answers['typed'])
    calls.append('8c4e4 %x' % m.reg('eax'))


def input_event(m):
    m.w8(0x12ac00, 0)
    calls.append('12b136')


def map_frame(m):
    f = m.reg('eax')
    frame[0] = f
    m.w32(f + 0xc, MAPREC)
    calls.append('880f8 F')


def map_go(m):
    calls.append('86397 %s' % ('F' if m.reg('eax') == frame[0] else '%x' % m.reg('eax')))


def repair_entry(m):
    # 9830F's stack words it never sets: [ebp-34h], [ebp-2Ch] once it
    # has pushed ebp
    ebp = m.reg('esp') - 4
    calls.append('9830f %x %x' % (m.u32(ebp - 0x34), m.u32(ebp - 0x2c)))
    return emu.PASS


e.stub(0x8c4e4, typed)
e.stub(0x12b136, input_event)
e.stub(0x880f8, map_frame)
e.stub(0x86397, map_go)
e.stub(0x9830f, repair_entry)

LISTS = 0x185f88
counts = {}
for g in range(0x1d):
    if g in (4, 5, 0xb):
        continue
    lst = e.u32(LISTS + 4 * g)
    n = 0
    while n < 64 and e.u16(lst + 2 * n) != 0xffff:
        n += 1
    if n:
        counts[g] = n
GROUPS = sorted(counts)
PARENTS = {}
# the button tables: per shop kind 7 buttons, then 45 cells
BUTTONS = [[(e.read(0x188281 + kind * 0x54 + i * 12, 12)) for i in range(7)] for kind in range(5)]
CELLS = [e.read(0x188425 + i * 12, 12) for i in range(0x2d)]


def rect(b):
    v = [int.from_bytes(b[k:k + 2], 'little', signed=True) for k in (0, 2, 4, 6)]
    return v


def w(writes, a, size, v):
    v &= (1 << 8 * size) - 1
    e.write(a, v.to_bytes(size, 'little'))
    writes.append('%x=%d:%x' % (a, size, v))


def make(writes, objs, where, g, k):
    vg = g if g in counts and k < counts[g] else r.choice(GROUPS)
    vk = k if vg == g else r.randrange(counts[vg])
    writes.append('+%s/%x/%x' % (where, vg, vk))
    parent = objs[int(where[1:])] if where[0] == 'i' else PARENTS[where]
    o = pw.item(parent, vg, vk)
    objs.append(o)
    if (e.u16(o + 0x47 + 0x20), e.u16(o + 0x47 + 0x22)) != (g, k):
        w(writes, o + 0x47 + 0x20, 2, g)
        w(writes, o + 0x47 + 0x22, 2, k)
    return o


KINDS_OF = [(1, None), (1, 1), (2, None), (3, None), (3, 8), (3, 0x12), (3, 0x12), (6, None), (0xc, None),
            (0x17, 0), (0x17, 0), (0x17, 1), (0x1b, 1), (0x1c, 0), (0x1a, None), (0x19, None), (0xe, None),
            (7, None), (None, None)]


def pick_kind():
    g, k = r.choice(KINDS_OF)
    if g is None:
        g = r.choice(GROUPS)
    if k is None:
        k = r.randrange(counts[g]) if g in counts else r.randrange(16)
    return g, k


def item(writes, objs, where):
    o = make(writes, objs, where, *pick_kind())
    b = o + 0x47
    w(writes, o, 1, r.choice([2] * 8 + [0x36, 0x36, 0x32]))
    w(writes, o + 0x15, 2, r.choice([0, 0, 0, 0x20, 0x20, 2, 0x200, r.getrandbits(16)]))
    w(writes, o + 0x17, 2, r.choice([0, 1, 5, r.getrandbits(16)]))
    w(writes, o + 0x1d, 2, r.choice([0, 0, 0x3e6, r.getrandbits(16)]))
    w(writes, o + 0x26, 1, r.choice([0, 0, 0, 1]))
    w(writes, o + 0x2b, 4, r.choice([0, 100, 0x10000, r.getrandbits(32)]))
    w(writes, b + 0x24, 4, r.choice([0, 1, 50, 1000, 123456, r.getrandbits(32)]))
    w(writes, b + 0x2a, 2, r.choice([0, 0x20, 0x40, 4, r.getrandbits(16)]))
    mx = r.choice([0, 100, 1000, 0xffff, r.randrange(0x10000)])
    w(writes, b + 0x2e, 2, mx)
    w(writes, b + 0x2c, 2, r.choice([0, 1, 50, mx, mx, r.randrange(0x10000)]))
    w(writes, b + 0x31, 1, r.choice([0, 1, 10, 199, r.randrange(256)]))
    w(writes, b + 0x3d, 2, r.choice([0, 1, 0x10, r.getrandbits(16)]))
    w(writes, b + 0x39, 4, r.choice([0, 1, 10, 100, 1000, 3000, r.getrandbits(16)]))
    if r.random() < 0.5:
        w(writes, b + 0x43, 2, 0xffff)
        if r.random() < 0.3:
            # what follows the end mark (5E540 leaves FFFFh)
            w(writes, b + 0x45, 2, r.getrandbits(16))
    else:
        for i in range(r.randrange(1, 4)):
            w(writes, b + 0x43 + 4 * i, 2, r.choice([0, 1, 5, 0x15, r.randrange(0x30)]))
            w(writes, b + 0x45 + 4 * i, 2, r.choice([0, 3, 0x11, r.randrange(0x40)]))
        w(writes, b + 0x43 + 4 * (i + 1), 2, 0xffff)
    return o


def world():
    player = pw.player()
    PARENTS.clear()
    for k in range(4):
        PARENTS['c%d' % k] = e.u32(0x1959d8 + 4 * k)
    PARENTS['w'] = pw.child(pw.world(), 0x10)
    PARENTS['p'] = pw.child(pw.world(), 0x10)
    PARENTS['b'] = pw.child(player, 0x10)
    e.w32(WAGON, PARENTS['w'])
    return player


OPS = (['sdown', 'sdown2'] + ['frame'] * 14 + ['open'] * 2 + ['over'] + ['close'] * 3 + ['draw'] * 3 + ['slot'] * 2 + ['row'] * 3 +
       ['doll'] * 2 + ['own'] * 4 + ['pilec'] * 2 + ['hide', 'steal', 'identify', 'giveback', 'gold', 'weapons', 'values', 'nohorse',
                       'wagon', 'arrows', 'share', 'room', 'tab', 'showwagon'])


def case(n):
    pw.restore()
    e.write(0, LOW)
    calls.clear()
    frame[0] = None
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    player = world()
    writes, objs = [], []
    op = FORCE[0] if FORCE else r.choice(OPS)
    pb = player + 0x47
    for k, (buf, size) in enumerate(BUFS + PICBUFS):
        e.write(buf, bytes(fill(n * 32 + k, size)))
    # picture headers: [1AA438] laid out like the screen from (0, 0)
    for k in range(9):
        w(writes, 0x1aa41c + 4 * k, 4, PICS + k * 0x10000)
    shop = PICS + 7 * 0x10000
    w(writes, shop, 2, 0)
    w(writes, shop + 2, 2, 0)
    w(writes, shop + 4, 2, 0x140)
    # the icons: twelve records of 8x8 (PART 'screen': the game's file)
    w(writes, 0x1aa440, 4, CIF)
    for i in range(12 if PART != 'screen' else 0):
        rec = CIF + i * 0x4c
        w(writes, rec + 4, 2, r.choice([8, 8, 0x20, 1]))
        w(writes, rec + 6, 2, r.choice([8, 8, 0x10, 1]))
        w(writes, rec + 10, 2, 0x40)
    w(writes, 0x143550, 4, SCREEN)
    w(writes, 0x195c44, 4, SCRATCH)
    if PART == 'screen':
        screen_setup(n, writes)
    w(writes, 0x195af4, 4, SLOTBUF)
    w(writes, 0x195aa4, 4, CAMERA)
    w(writes, 0x195a9c, 4, SHOPREC)
    w(writes, SHOPREC + 0x18, 1, r.choice([0xb, 0xb, 0xd, 9, 1, 0xa, 0xe, r.randrange(256)]))
    w(writes, SHOPREC + 0x19, 1, r.randrange(1, 21))
    w(writes, SHOPREC + 0x12, 2, r.choice([0x28, 0, 5]))
    w(writes, 0x1a4a14, 4, r.choice([0, REPREC, REPREC]))
    w(writes, REPREC + 2, 1, r.choice([3, 0, 1]))
    w(writes, REPREC, 1, r.choice([0, 1, 4, 255]))
    w(writes, 0x195d84, 4, KINDS)
    kinds = r.sample(range(0x1d), r.randrange(0, 8))
    for i, g in enumerate(kinds):
        w(writes, KINDS + 2 * i, 1, g)
    w(writes, KINDS + 2 * len(kinds), 1, 0xff)
    w(writes, 0x195bf8, 4, FLAGBUF)
    w(writes, 0x195b74, 4, HITMAP)
    w(writes, 0x195b64, 4, r.getrandbits(32) if PART != 'screen' else DOLLBUF)
    for off in (7, 0xb, 0xf):
        w(writes, CAMERA + off, 4, r.choice([0, 0x1000, r.getrandbits(32)]))
    w(writes, MAPREC + 0x1b, 2, r.getrandbits(16))
    # the player: strength, gold, skills, spell points
    w(writes, pb + 0x20, 2, r.choice([10, 40, 70, 100, r.randrange(101)]))
    w(writes, pb + 0x43, 1, r.choice([0, 0, 0, 5, 8, 9]))
    w(writes, pb + 0x85, 4, r.choice([0, 100, 50000, r.getrandbits(32)]))
    w(writes, pb + 0x8d, 2, r.choice([0, 5, 100, r.getrandbits(16)]))
    w(writes, pb + 0xf7, 2, r.choice([0, 30, 100, r.randrange(0x10000)]))
    w(writes, pb + 0x21e, 1, r.randrange(256))
    for i in range(7):
        w(writes, pb + 0x44 + i, 1, r.randrange(256))
    # the window's state
    kind = r.choice([0, 0, 0, 1, 2, 3, 3, 4] + ([5] if op == 'giveback' else []))
    w(writes, 0x195d38, 4, kind)
    w(writes, 0x195d44, 4, r.choice([1, 2, 2, 3, 3, 4, 5]))
    w(writes, 0x196274, 1, r.choice([4, 4, 4, 4, 0, 8, 0xa]))
    w(writes, 0x19626f, 1, r.choice([0, 0, 4, 0xa]))
    w(writes, 0x195d7c, 4, r.choice([0, 0, 0, 1]))
    w(writes, 0x1940d8, 1, r.choice([0, 0, 4, r.randrange(256)]))
    w(writes, 0x1940d6, 1, r.choice([0, 0, 4, 0x80, r.randrange(256)]))
    w(writes, 0x1940d4, 1, r.choice([0, 0, 2]))
    w(writes, 0x1940db, 1, r.choice([0, 0, 0x80, r.randrange(256)]))
    # (holidays 1Dh, 2Bh, 31h in region 0 at 42978h, 63498h, 704B8h)
    w(writes, 0x195bf4, 4, r.choice([0, 0x1000, 0x80000, r.getrandbits(32), 0x42978, 0x63498, 0x704b8]))
    w(writes, 0x196268, 1, r.choice([0, 0, r.randrange(62)]))
    # the region's price factor (per mille; a booted session has none)
    w(writes, 0x18f092 + 0x50 * e.u8(0x196268), 2, r.choice([0, 1000, 1000, 1500, 800]))
    w(writes, 0x195d2c, 4, r.choice([0, 0, 10, 1000, r.getrandbits(32)]))
    w(writes, 0x195d30, 4, r.choice([0, 10, 10, 1000, 1000, r.getrandbits(32)]))
    w(writes, 0x1aa5f7, 1, r.choice([0, 1]))
    w(writes, 0x196271, 1, r.choice([0, 0, 0, 2]))
    w(writes, 0x1aa458, 4, r.choice([0, 5, 50, 0x8000]))
    w(writes, 0x1aa560, 4, r.choice([0, 0, 1, 3]))
    w(writes, 0x1aa564, 4, r.choice([0, 0, 1, 3]))
    w(writes, 0x1aa58a, 2, r.choice([0, 3, 5, 9]))
    w(writes, 0x1aa584, 2, r.choice([0, 3, 5, 9]))
    w(writes, 0x1aa5f9, 1, r.randrange(4))
    w(writes, 0x1aa5f8, 1, r.choice([1, 2, 3, 4]))
    w(writes, 0x196288, 1, r.choice([1, 2, 3, 4]))
    w(writes, 0x1962b1, 1, r.choice([0, 1]))
    w(writes, 0x1789fa, 1, r.choice([0, 1, 3]))
    w(writes, 0x1962af, 1, r.choice([0, 0, 1]))
    w(writes, 0x19628a, 1, r.choice([0, 0, 1]))
    w(writes, 0x195adc, 4, r.choice([0, 0, 0x4f5f3]))
    w(writes, 0x19597c, 4, r.choice([0, 0, 1, 0x100]))
    w(writes, 0x195980, 4, r.choice([0, 0, 1, 0x100]))
    w(writes, 0x195d54, 4, r.choice([0, 1, r.getrandbits(16)]))
    w(writes, 0x1788df, 4, r.choice([0x100, 0x80, 0x200]))
    w(writes, 0x142309, 1, 0)
    w(writes, 0x1962a9, 1, r.choice([0, 1]))
    w(writes, 0x1aa588, 2, r.choice([0, 2]))
    w(writes, 0x1aa586, 2, r.choice([0, 2]))
    w(writes, 0x195d68, 4, r.choice([0, 1]))
    w(writes, 0x12ac00, 1, r.choice([0, 1, 1, 1]))
    w(writes, 0x196279, 1, r.choice([0, 0, 0, 1]))
    answers['key'] = r.choice([0, 1])
    answers['typed'] = r.choice([0, 1, 50, 1000, r.getrandbits(32), e.u32(pb + 0x85), e.u32(pb + 0x85) + 1])
    writes.append('k=%x t=%x' % (answers['key'], answers['typed']))
    # the containers as the game makes them: the four categories and the
    # wagon kind 34h (+1Bh the category, 4 the wagon's), the pile 21h
    if r.random() < 0.85:
        for k in range(4):
            w(writes, PARENTS['c%d' % k], 1, 0x34)
            w(writes, PARENTS['c%d' % k] + 0x1b, 2, k)
        w(writes, PARENTS['w'], 1, 0x34)
        w(writes, PARENTS['w'] + 0x15, 2, 3)
        w(writes, PARENTS['w'] + 0x1b, 2, 4)
        w(writes, PARENTS['p'], 1, r.choice([0x21, 0x21, 2]))
        # the bag the player carries: a container of a category at times
        # (its items then get their values from their enchantments, 99155)
        w(writes, PARENTS['b'], 1, r.choice([0x34, 0x34, 2, 0, 1]))
        w(writes, PARENTS['b'] + 0x1b, 2, r.choice([0, 3, 4, 5]))
    # items about: in the categories, the wagon, the pile, the bag
    for _ in range(r.randrange(10)):
        item(writes, objs, r.choice(['c0', 'c0', 'c1', 'c2', 'c3', 'w', 'p', 'p', 'p', 'b', 'b']))
    if r.random() < 0.3:
        # a full category, so its list scrolls
        c = r.choice(['c0', 'c1'])
        for _ in range(r.randrange(4, 9)):
            item(writes, objs, c)
    for o in objs:
        if r.random() < 0.15:
            # an arrows stack, some lent
            w(writes, o + 0x1d, 2, 0x3e6)
            w(writes, o + 0x47 + 0x20, 2, 3)
            w(writes, o + 0x47 + 0x22, 2, 0x12)
            w(writes, o + 0x73, 2, r.choice([0, 0, 1, 5, 0x105]))
            w(writes, o + 0x78, 1, r.choice([5, 10, 199]))
    if len(objs) > 1 and r.random() < 0.3:
        a, b = r.sample(objs, 2)
        w(writes, a + 0x33, 4, b)
    if r.random() < 0.3:
        w(writes, WAGON, 4, 0)
    pile = PARENTS['p']
    w(writes, 0x195b20, 4, r.choice([pile, pile, pile, PARENTS['w'], PARENTS['b']]))
    # the pile it started from: the pile itself or one above it (rarely
    # not above it: closing then walks to 0 and spins there)
    b20 = e.u32(0x195b20)
    w(writes, 0x195b34, 4, r.choice([b20] * 6 + [e.u32(b20 + 0x43)] * 3 + [pile]))
    w(writes, 0x195da8, 4, pile)
    w(writes, 0x1aa53c, 4, pile)
    w(writes, OTHER, 4, r.choice([PARENTS['c0'], PARENTS['c1'], PARENTS['c2'], PARENTS['c3'], PARENTS['w']] +
                                 objs[:1]))
    w(writes, 0x1aa45c, 4, r.choice([0, 0, 0, pile, PARENTS['b']]))
    if r.random() < 0.05:
        w(writes, 0x195b34, 4, 0x1960d9)
    # items at the edge of reach (A0h from the camera)
    for o in objs:
        if r.random() < 0.2:
            for off in (0xb, 0xf):
                w(writes, o + off, 4, e.u32(CAMERA + off))
            w(writes, o + 7, 4, e.u32(CAMERA + 7) + r.choice([0x9f, 0xa0, 0xa1, -0xa0, -0xa1]))
    for k in range(4):
        if r.random() < 0.1:
            w(writes, 0x1959d8 + 4 * k, 4, 0)
    # some worn: weapons in hand, armour
    for o in objs:
        if r.random() < 0.3:
            s = r.choice([0x13, 0x15, 0, 1, 2, 3, 5, 9, 0xb, r.randrange(27)])
            w(writes, pb + 0x16f + 4 * s, 4, o)
    w(writes, 0x1aa44c, 4, r.choice([0, e.u32(pb + 0x1bb)] + objs[:2]))
    w(writes, 0x1aa450, 4, r.choice([0, e.u32(pb + 0x1c3)] + objs[:2]))
    w(writes, 0x1aa448, 4, r.randrange(18))
    w(writes, 0x1aa444, 4, r.randrange(18))
    # the hit map: mostly nothing, some slots
    for _ in range(40):
        w(writes, HITMAP + r.randrange(0x7d * 0xd0), 1, r.choice([0, 0x40 + r.randrange(27)]))
    if kind == 3 and objs:
        # at the repairer: damaged items, an empty pile at times, not
        # always a guild
        for o in objs:
            if r.random() < 0.6:
                mx = e.u16(o + 0x47 + 0x2e)
                w(writes, o + 0x47 + 0x2c, 2, r.randrange(mx) if mx else 0)
        if r.random() < 0.6:
            w(writes, SHOPREC + 0x18, 1, r.choice([1, 2, 0xd]))
        if r.random() < 0.7:
            w(writes, 0x195d44, 4, 3)
        if r.random() < 0.3:
            # the repairer's own container (196120) as the pile: items left
            # there take the day word [195D54]
            w(writes, 0x195b20, 4, 0x196120)
            w(writes, 0x195b34, 4, 0x196120)
        if r.random() < 0.3:
            # the quality byte equal to the guild's kind (0Bh)
            w(writes, SHOPREC + 0x19, 1, 0xb)
    if op in ('draw', 'frame') and kind in (1, 3) and r.random() < 0.5:
        # priced: lent items the player holds (a selling shop), items
        # left with the repairer
        for _ in range(3):
            o = item(writes, objs, 'b' if kind == 1 else 'p')
            if kind == 1:
                w(writes, o + 0x15, 2, r.choice([0x20, 0x20, 0]))
                w(writes, o + 0x47 + 0x20, 2, r.choice([3, 3, e.u16(o + 0x47 + 0x20)]))
        if kind == 1 and r.random() < 0.5:
            # a shop kind at a holiday that halves (or almost halves) its prices
            shop, day = r.choice([(0xd, 0x704b8), (0xe, 0x704b8), (9, 0x42978), (0xa, 0x42978)])
            w(writes, SHOPREC + 0x18, 1, shop)
            w(writes, 0x195bf4, 4, day)
            w(writes, 0x196268, 1, 0)
            w(writes, 0x18f092, 2, 1000)
            w(writes, 0x1940d6, 1, r.choice([0, 0x80]))
    if op == 'draw' and r.random() < 0.4:
        w(writes, 0x196274, 1, 0xa)
        # what the 0Ah screen leaves out: arrows, letters, kinds 12h
        for g, k in [(3, 0x12), (1, 0x12), (0x1b, 1), (0x1b, 2)]:
            if r.random() < 0.5:
                o = item(writes, objs, 'c0')
                w(writes, o + 0x47 + 0x20, 2, g)
                w(writes, o + 0x47 + 0x22, 2, k)
                w(writes, o + 0x47 + 0x43, 2, 0xffff)
                w(writes, o + 0x47 + 0x3d, 2, r.choice([1, 5]))
                w(writes, o + 0x15, 2, 0)
                w(writes, o, 1, 2)
        w(writes, OTHER, 4, PARENTS['c0'])
    if op == 'values' and r.random() < 0.6:
        # magic items loose in a category container the player carries
        w(writes, PARENTS['b'], 1, 0x34)
        w(writes, PARENTS['b'] + 0x1b, 2, r.randrange(6))
        for _ in range(2):
            o = item(writes, objs, r.choice(['b', 'i%d' % (len(objs) - 1)] if objs else ['b']))
            w(writes, o + 0x47 + 0x43, 2, r.choice([1, 5, 0x15]))
            w(writes, o + 0x47 + 0x47, 2, 0xffff)
            if r.random() < 0.5:
                # inside another item, or a person (kind 1)
                p = e.u32(o + 0x43)
                if p != PARENTS['b']:
                    w(writes, p, 1, r.choice([2, 1]))
    if op == 'close' and r.random() < 0.4:
        # closing over an empty ground pile
        writes.append('+g')
        g = pw.child(pw.world(), 0x10)
        w(writes, g, 1, 0x21)
        w(writes, 0x195b20, 4, g)
        w(writes, 0x195b34, 4, g)
    if objs and r.random() < 0.2:
        # a deletion left queued (7D6EA): closing's 96AB4 empties the
        # queue before it deletes
        w(writes, 0x195d68, 4, 1)
        w(writes, 0x1a51e8, 4, r.choice(objs))
    sel = r.choice(objs + [0]) if objs else 0
    w(writes, SELECTED, 4, sel)
    for i in range(5):
        w(writes, 0x1aa568 + 4 * i, 4, r.choice(objs + [0, 0]) if objs else 0)
        w(writes, 0x1aa548 + 4 * i, 4, r.choice(objs + [0, 0]) if objs else 0)
    aim_args = FORCE[1](writes, objs, pb) if FORCE else None
    args = []
    x = y = 0
    if op == 'frame':
        if r.random() < 0.9:
            # the window up, a fresh click
            w(writes, 0x196274, 1, 4)
            w(writes, 0x195d7c, 4, 0)
            w(writes, 0x12ac00, 1, 1)
            w(writes, 0x196279, 1, 0)
        # a click inside a button or cell of this kind
        if r.random() < 0.4:
            b = rect(r.choice(BUTTONS[kind]))
        else:
            b = rect(CELLS[r.choice(list(range(0x2d)) + list(range(0x1b, 0x2d)) * 2 + list(range(0xc)))])
        if b[2] - b[0] > 1 and b[3] - b[1] > 1:
            x, y = r.randrange(b[0] + 1, b[2]), r.randrange(b[1] + 1, b[3])
        else:
            x, y = r.randrange(320), r.randrange(200)
        if r.random() < 0.15:
            # the paper doll: a point on a slot of the hit map
            x, y = r.randrange(49, 160), r.randrange(13, 197)
            w(writes, HITMAP + (y - 5) * 0x7d + x - 0x29, 1, 0x40 + r.choice([0x13, 0x15, 0, 2, r.randrange(27)]))
        w(writes, 0x12ac04, 2, x)
        w(writes, 0x12ac06, 2, y)
    elif op == 'open':
        args = [r.choice([0, 1, 2]), r.choice([0, 0, 2, 4]), r.choice([1, 2, 3])]
    elif op == 'over':
        args = [r.choice([pile, PARENTS['b']]), r.choice([0, 2, 3, 4]), r.choice([1, 2, 3])]
    elif op in ('own', 'pilec'):
        args = [r.choice(objs)] if objs else [item(writes, objs, 'p')]
        if r.random() < 0.4:
            w(writes, 0x195d44, 4, 2)
        if op == 'own' and r.random() < 0.3:
            # dropping into the wagon, its load at the 3000 limit
            o = args[0]
            w(writes, 0x195b20, 4, e.u32(WAGON) or PARENTS['w'])
            wag = e.u32(0x195b20)
            saved = e.u32(0x195b54)   # 4A3EC's running total, put back
            e.w8(0x1962ae, 1)
            b = e.call(0x4a3ec, eax=wag)
            e.w8(0x1962ae, 0)
            want = 3000 - b + r.choice([0, 1])
            lo, hi = 0, 0xffff
            while lo < hi:
                mid = (lo + hi) // 2
                e.w32(o + 0x47 + 0x39, mid)
                if e.call(0x4a3ec, eax=o) < want:
                    lo = mid + 1
                else:
                    hi = mid
            w(writes, o + 0x47 + 0x39, 4, lo)
            e.w32(0x195b54, saved)
    elif op == 'identify' and r.random() < 0.5:
        # the skill on the first item's roll (7D6AE(1, 100) = 1 + rand % 100)
        sd = e.u32(emu.RAND_SEED)
        roll = 1 + e.call(0x9dc25) % 100
        e.w32(emu.RAND_SEED, sd)
        w(writes, pb + 0x21e, 1, roll + r.choice([-1, 0, 0, 1]))
        w(writes, pb + 0x8d, 2, 0x7fff)
    elif op == 'steal' and r.random() < 0.5:
        # the skill set so the chance lands on the roll (or one off)
        sd = e.u32(emu.RAND_SEED)
        roll = e.call(0x9dc25) % 0x65
        e.w32(emu.RAND_SEED, sd)
        asked, carried = e.u32(0x195d2c), e.u32(0x190ca8)
        tr = lambda v, d: int(v / d) if v < 0x80000000 else -int((0x100000000 - v) / d)
        w(writes, pb + 0xf7, 2, roll + tr(asked, 32) + tr(carried, 4) + r.choice([-1, 0, 0, 1]))
    elif op == 'slot':
        args = [r.randrange(12)]
    elif op == 'row':
        args = [r.randrange(0x1b, 0x27), 0x1b]
    elif op == 'doll':
        x, y = r.randrange(49, 160), r.randrange(13, 197)
        w(writes, HITMAP + (y - 5) * 0x7d + x - 0x29, 1, r.choice([0, 0x40 + r.randrange(27)]))
        w(writes, 0x12ac04, 2, x)
        w(writes, 0x12ac06, 2, y)
    elif op == 'weapons':
        args = [r.choice([0, 1, 1])]
    elif op == 'arrows':
        args = [r.choice([player, PARENTS['p'], PARENTS['b']]), r.choice([1, 0x18, 0xfa, 199, 0xffffffff])]
        if r.random() < 0.5:
            item(writes, objs, r.choice(['i%d' % (len(objs) - 1)] if objs else ['b']))
    elif op == 'room':
        args = [r.choice([0, 1])]
    elif op == 'tab':
        args = [r.randrange(0x29, 0x2d)]
    if aim_args is not None:
        args = aim_args
    addr = {'sdown': 0x93f0c, 'sdown2': 0x93f72, 'frame': 0x92903, 'open': 0x926ad, 'over': 0x922f6, 'close': 0x92bf7, 'draw': 0x92ed8,
            'slot': 0x9401e, 'own': 0x946d4, 'pilec': 0x945c0, 'row': 0x94264, 'doll': 0x94324, 'hide': 0x98224, 'steal': 0x97e4b,
            'identify': 0x980df, 'giveback': 0x98008, 'gold': 0x97de2, 'weapons': 0x98f7a,
            'values': 0x991e7, 'nohorse': 0x97271, 'wagon': 0x9721f, 'arrows': 0x973b3, 'share': 0x94d5a,
            'room': 0x5fd36, 'tab': 0x93fb1, 'showwagon': 0x97cc9}[op]
    calls.clear()
    regs = args + [0] * (4 - len(args))
    try:
        # (the settling walk round for ever needs about 30M to reach its
        # 20001st visit, where both sides stop)
        out = "%x" % e.call(addr, eax=regs[0], edx=regs[1], ebx=regs[2], ecx=regs[3], budget=40_000_000)
    except emu.Hang:
        out = 'hang'  # out of budget anywhere: result only
    except emu.Bound:
        out = 'bound'  # where the port gives up (a pile met twice): compared
    except emu.Fault as why:
        out = 'fault'  # calls and digests kept: compared up to the faulting access
        if os.environ.get('INVWIN_FAULTAT') == str(n):
            sys.stderr.write('fault %s eip %x\n' % (why, e.uc.reg_read(emu.UC_X86_REG_EIP)))
    if out == 'hang':
        res = 'hang'
        if os.environ.get('INVWIN_DEBUG'):
            res += ' eip %x' % e.uc.reg_read(emu.UC_X86_REG_EIP)
    else:
        if frame[0] is not None and e.u32(0x190eac) == frame[0]:
            e.w32(0x190eac, 0)
        if os.environ.get('INVWIN_DUMP') == str(n):
            open(os.environ['INVWIN_DUMP_TO'], 'wb').write(e.read(0x170000, 0x1800000 - 0x170000))
        ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in BUFS)
        ds += ' %x %s' % (e.u32(emu.RAND_SEED), pw.digests())
        res = '%s %s | %s' % (out, ' ; '.join(calls) or '-', ds)
    return '%s %d %x %s | %s | %s' % (op, n, seed, ' '.join('%x' % a for a in args) or '-',
                                      ' '.join(writes), res)


STATS = {}
if os.environ.get('INVWIN_STATS'):
    # how often each routine of the window runs (to aim the cases)
    for a in os.environ['INVWIN_STATS'].split(','):
        STATS[int(a, 16)] = 0

        def hit(uc, addr, size, _):
            STATS[addr] += 1
        e.uc.hook_add(emu.UC_HOOK_CODE, hit, begin=int(a, 16), end=int(a, 16))
FORCE = None
for n in range(count if PART != 'screen' else 0):
    print(case(n))


# Aimed blocks, after the random cases and each from its own stream
# (docs/HARNESS.md), so the lines above stay as they were.
def aim_lent_price(writes, objs, pb):
    """A selling shop prices lent items at full value with [1940D6] bit
    0 set and bit 7 clear (91DE1's last test reads bit 7 alone)."""
    w(writes, 0x195d38, 4, 1)
    w(writes, 0x196268, 1, 0)
    w(writes, 0x18f092, 2, 1000)
    w(writes, 0x1940d6, 1, r.choice([1, 0x81, 0]))
    w(writes, SHOPREC + 0x18, 1, 1)
    for _ in range(2):
        o = item(writes, objs, 'b')
        w(writes, o, 1, 2)
        w(writes, o + 0x15, 2, 0x20)
        w(writes, o + 0x1d, 2, 0)
        w(writes, o + 0x47 + 0x24, 4, r.choice([100, 1000, 5000]))
    return None


def aim_lent_high(writes, objs, pb):
    """Taking (and equipping) a magic item whose +16h has bit 5 set but
    not +15h's (945C0 reads the word +15h)."""
    w(writes, 0x195d44, 4, 2)
    o = item(writes, objs, 'p')
    w(writes, o, 1, 2)
    w(writes, o + 0x15, 2, r.choice([0x2000, 0x2000, 0x20]))
    w(writes, o + 0x47 + 0x43, 2, r.choice([1, 5]))
    w(writes, o + 0x47 + 0x47, 2, 0xffff)
    return [o]


def aim_repair_due(writes, objs, pb):
    """The repairer draws an item whose time is the clock exactly (or a
    minute either side)."""
    w(writes, 0x195d38, 4, 3)
    w(writes, 0x196274, 1, 4)
    o = item(writes, objs, 'p')
    w(writes, o, 1, 0x36)
    w(writes, o + 0x2b, 4, e.u32(0x195bf4) + r.choice([0, 0, 1, -1]))
    w(writes, 0x195b20, 4, PARENTS['p'])
    w(writes, 0x195b34, 4, PARENTS['p'])
    return None


def aim_wagon_lent(writes, objs, pb):
    """Closing the plain window with the wagon (a container the player
    carries) shown and a lent item in it: 921CC leaves that one alone."""
    w(writes, 0x195d38, 4, 0)
    w(writes, PARENTS['b'], 1, 0x34)
    w(writes, WAGON, 4, PARENTS['b'])
    w(writes, OTHER, 4, PARENTS['b'])
    w(writes, 0x195b20, 4, PARENTS['p'])
    w(writes, 0x195b34, 4, PARENTS['p'])
    for _ in range(2):
        o = item(writes, objs, 'b')
        w(writes, o, 1, 2)
        w(writes, o + 0x15, 2, 0x20)
    return None


def aim_holiday_groups(writes, objs, pb):
    """An armourer (0Dh) on its holiday 31h halves only weapons (group 3):
    lent items of group 3 and others, [1940D6] bit 7 clear."""
    w(writes, 0x195d38, 4, 1)
    w(writes, 0x196268, 1, 0)
    w(writes, 0x18f092, 2, 1000)
    w(writes, 0x1940d6, 1, 0)
    w(writes, SHOPREC + 0x18, 1, 0xd)
    w(writes, 0x195bf4, 4, 0x704b8)
    for g in (3, r.choice([1, 2, 6])):
        o = item(writes, objs, 'b')
        w(writes, o, 1, 2)
        w(writes, o + 0x15, 2, 0x20)
        w(writes, o + 0x1d, 2, 0)
        w(writes, o + 0x47 + 0x20, 2, g)
        w(writes, o + 0x47 + 0x24, 4, r.choice([100, 1000, 5000]))
    return None


def repairer_slot(writes, objs, pb):
    """At the repairer (not a guild), the action 'remove' on a damaged
    plain item worn in a slot, the repairer's own container (196120) the
    pile: the item takes the day word [195D54]."""
    w(writes, 0x195d38, 4, 3)
    w(writes, 0x195d44, 4, 3)
    w(writes, SHOPREC + 0x18, 1, 1)
    w(writes, 0x195b20, 4, 0x196120)
    w(writes, 0x195b34, 4, 0x196120)
    w(writes, 0x195d54, 4, r.getrandbits(16))
    o = item(writes, objs, 'c0')
    w(writes, o, 1, 2)
    w(writes, o + 0x26, 1, 0)
    w(writes, o + 0x47 + 0x20, 2, 2)
    w(writes, o + 0x47 + 0x43, 2, 0xffff)
    w(writes, o + 0x47 + 0x45, 2, 0xffff)
    w(writes, o + 0x47 + 0x2e, 2, 1000)
    w(writes, o + 0x47 + 0x2c, 2, r.choice([0, 500]))
    n = r.randrange(12)
    w(writes, pb + 0x16f + 4 * n, 4, o)
    return o, n


def aim_repair_slot(writes, objs, pb):
    """9401E leaves the item where it was (only the plain window moves it
    to the pile): worn while kept under the repairer's container."""
    o, n = repairer_slot(writes, objs, pb)
    if r.random() < 0.7:
        writes.append('>r%d' % (len(objs) - 1))
        e.call(0x8dd46, eax=0x196120, edx=o)
    return [n]


def aim_repair_doll(writes, objs, pb):
    _, n = repairer_slot(writes, objs, pb)
    x, y = r.randrange(49, 160), r.randrange(13, 197)
    w(writes, HITMAP + (y - 5) * 0x7d + x - 0x29, 1, 0x40 + n)
    w(writes, 0x12ac04, 2, x)
    w(writes, 0x12ac06, 2, y)
    return None


seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
if PART == 'screen':
    # only the window's drawing, on its own stream
    r = random.Random(seed * 1000 + 50)
    FORCE = ('draw', lambda writes, objs, pb: None)
    for n in range(count):
        print(case(n))
    sys.exit(0)
n = count
for k, (op, fn) in enumerate([('draw', aim_lent_price), ('pilec', aim_lent_high), ('draw', aim_repair_due),
                              ('close', aim_wagon_lent), ('draw', aim_holiday_groups),
                              ('slot', aim_repair_slot), ('doll', aim_repair_doll)]):
    r = random.Random(seed * 1000 + k)
    FORCE = (op, fn)
    for _ in range(40):
        print(case(n))
        n += 1
if STATS:
    sys.stderr.write(' '.join('%x:%d' % kv for kv in sorted(STATS.items())) + '\n')
