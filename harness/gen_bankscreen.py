"""The bank's whole screen: its frame 6B6BB drawn for real on a booted
machine (tests/bankscreen.rs): gen_bankscreen.py FALL.EXE GAME_DIR [seed]
[count].

Each case: the game's fonts (one made current), the screen as the bank
found it ([1A4144], random), the background BANK00I0.IMG ([195BE8]), the
page's picture BANK01I0.IMG ([195B5C]), the arrows BANK01I1/BANK01I2.IMG
([1A41E8] lit, [1A4140] not), the account [1A41EC] (balance, loan, due
time), the player's gold and a chain of objects some of them letters of
credit (7F349 runs for real), the page (0 account, 1 houses, 2 ships), the
house and ship offers (counts, the selected row, the first row shown,
prices), the input (the mouse on the page's buttons at 186E24 or
anywhere, a button held, [196279], a key). 6B376 (open) is stubbed to 1
(or 0); the close 6B510, the sound 69938, the 3D view 6C29B and the
buttons' handlers are recorded; the copy A1023, the pictures 144F68 /
144FB4, the numbers A0DD9 / sprintf, the texts 7CA1F, the wealth 7F349
and the due date's expansion 4633F run for real.

Aimed cases (their own stream, after the random ones): the saved screen,
the background, the account or the arrows at the top of memory; then
the houses' page with the first row shown past 7FFFFFFFh.

Line: bankscreen n seed font open aim | addresses (saved back page on off
acct) | objects (kind:value ...) | pokes (size:addr:value) | calls |
result | digests: the screen, DGROUP, the colours, the heap.
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')


def art(name):
    return open(os.path.join(ARENA2, name), 'rb').read()


SCREEN, FONTBASE, SAVED, BACK, PAGEP, ON, OFF = (0x1E00000, 0x1E10000, 0x1E30000, 0x1E40000, 0x1E50000,
                                                 0x1E58000, 0x1E59000)
ACC, BLOCK, OBJS = 0x1E5A000, 0x1E5B000, 0x1E60000
TOP = emu.MEM_TOP
FONTS = [art('FONT%04d.FNT' % i) for i in range(5)]
B0, B1, AON, AOFF = art('BANK00I0.IMG'), art('BANK01I0.IMG'), art('BANK01I1.IMG'), art('BANK01I2.IMG')
BUTTONS = 0x186e24
HANDLERS = [e.u32(BUTTONS + 12 * i + 8) for i in range(0x13)]

calls = []
opened = [1]
e.record(0x6b376, '6b376', calls, regs=('eax',), ret=lambda: opened[0])
e.record(0x6b510, '6b510', calls, regs=())
e.record(0x69938, '69938', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x6c29b, '6c29b', calls, regs=('eax', 'edx'))
for a in sorted(set(HANDLERS) - {0x6b510}):
    e.record(a, 'h%x' % a, calls, regs=())
e.fatal_box('E', calls)


def case(n, r, aim=None):
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    font = r.choice([4, 4, r.randrange(5)])
    opened[0] = r.choice([1] * 9 + [0])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(SAVED, bytes(fill(seed ^ 2, 64000)))
    e.write(BACK, B0)
    e.write(PAGEP, B1)
    e.write(ON, AON)
    e.write(OFF, AOFF)
    e.write(ACC, bytes(fill(seed ^ 4, 0x40)))
    e.write(BLOCK, bytes(fill(seed ^ 5, 0x100)))
    e.write(OBJS, bytes(0x2000))
    e.write(TOP - 0x10000, bytes(fill(seed ^ 3, 0x10000)))
    addrs = [SAVED, BACK, PAGEP, ON, OFF, ACC]
    if aim == 'top':
        k = r.randrange(6)
        cut = r.choice([1, 2, 4, 8, 0x20, 0x300, 32000])
        addrs[k] = TOP - cut
    saved, back, pagep, on, off, acc = addrs
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=font)
    e.w32(0x143550, SCREEN)
    for a, v in ((0x1a4144, saved), (0x195be8, back), (0x195b5c, pagep), (0x1a41e8, on), (0x1a4140, off),
                 (0x1a41ec, acc)):
        e.w32(a, v)
    # the player: gold, and objects under the player object, some letters
    objs = []
    e.w32(0x195be0, BLOCK)
    e.w32(0x195aa0, OBJS)
    nobj = r.choice([0, 0, 1, 3, r.randrange(6)])
    prev = OBJS + 0x3f
    for i in range(nobj):
        o = OBJS + 0x100 * (i + 1)
        letter = r.random() < 0.6
        v = r.choice([100, 5000, r.getrandbits(16), r.getrandbits(32)])
        e.w8(o, 2 if letter else r.choice([2, 3]))
        e.w16(o + 0x67, 0x1b if letter else r.getrandbits(8))
        e.w16(o + 0x69, 2)
        e.w32(o + 0x6b, v)
        e.w32(prev, o)
        prev = o + 0x37
        objs.append((e.u8(o), e.u16(o + 0x67), v))
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    page = r.choice([0, 0, 1, 1, 2])
    poke(1, 0x1a41f1, page)
    poke(4, BLOCK + 0x85, r.choice([0, 50, r.getrandbits(16), r.getrandbits(32)]))
    if acc == ACC:
        poke(4, ACC, r.choice([0, 1000, r.getrandbits(16), r.getrandbits(32)]))
        poke(4, ACC + 4, r.choice([0, 500, r.getrandbits(16), r.getrandbits(32)]))
        poke(4, ACC + 8, r.choice([0, 0, r.randrange(1, 0x8000000), r.getrandbits(32)]))
    houses = r.choice([0, 1, 5, 11, 12, 20, r.randrange(40)])
    ships = r.choice([0, 1, 2, 3, r.randrange(1, 8)])
    poke(1, 0x1a41f3, houses)
    poke(1, 0x1a41f0, ships)
    nrow = houses if page == 1 else ships
    poke(1, 0x1a41f2, r.choice([0, r.randrange(max(nrow, 1)), r.randrange(0x14)]))
    poke(4, 0x1a413c, r.choice([0, 0, r.randrange(max(houses - 10, 1)), r.randrange(30)]))
    # the offers: a house's block (a model count byte, records at +5), its
    # price; a ship's price
    for i in range(0x14 if page != 2 else 0):
        o = 0x1a3fac + 0x14 * i
        blk = OBJS + 0x1000 + 0x10 * i
        poke(1, blk, r.randrange(1, 4))
        poke(4, blk + 5, r.getrandbits(32))
        poke(4, o, blk)
        poke(4, o + 8, r.choice([r.randrange(1000, 200000), r.getrandbits(32)]))
    for i in range(r.randrange(1, 8) if page == 2 else 0):
        poke(4, 0x1a4148 + 0x4a * i + 0x46, r.choice([r.randrange(1000, 200000), r.getrandbits(32)]))
    lo, hi = {0: (0, 0xb), 1: (0xb, 0x10), 2: (0x10, 0x13)}[page]
    rects = [tuple(e.u16(BUTTONS + 12 * i + 2 * k) for k in range(4)) for i in range(lo, hi)]
    x0, y0, x1, y1 = r.choice(rects)
    x0, y0, x1, y1 = [v - 0x10000 if v & 0x8000 else v for v in (x0, y0, x1, y1)]
    poke(2, 0x12ac04, r.choice([r.randrange(min(x0, x1), max(x0, x1) + 1), x0, x1, x0 + 1, x1 - 1, r.randrange(320)]))
    poke(2, 0x12ac06, r.choice([r.randrange(min(y0, y1), max(y0, y1) + 1), y0, y1, y0 + 1, y1 - 1, r.randrange(200)]))
    poke(1, 0x12ac00, r.choice([0, 1, 1, 1]))
    poke(1, 0x196279, r.choice([0, 0, 0, 1]))
    poke(1, 0x142309, r.choice([0] * 5 + [1]))
    poke(4, 0x195bf4, r.getrandbits(32))
    poke(4, 0x195aa4, r.getrandbits(32))
    if aim == 'rows':
        # the houses' page with the first row shown past 7FFFFFFFh: the rows
        # and the down arrow compare it signed
        poke(1, 0x1a41f1, 1)
        poke(4, 0x1a413c, r.choice([0xffffffff, 0xfffffff5, 0xfffffff0, 0x7ffffff8, 0x80000000]))
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    calls.clear()
    try:
        e.call(0x6b6bb, budget=40_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x1000000, d.arena - 0x1000000))]
    print('bankscreen %d %x %x %x %s | %s | %s | %s | %s | %s | %s' % (
        n, seed, font, opened[0], aim or '-', ' '.join('%x' % a for a in addrs),
        ' '.join('%x:%x:%x' % o for o in objs) or '-',
        ' '.join('%x:%x:%x' % p for p in pokes), ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


r = random.Random(seed0)
for n in range(count):
    case(n, r)
# aimed cases, their own stream
ra = random.Random(seed0 * 7919 + 1)
for n in range(count, count + count // 8):
    case(n, ra, 'top')
# the first row past 7FFFFFFFh, a stream of its own
rr = random.Random(seed0 * 7919 + 2)
for n in range(count + count // 8, count + count // 8 + count // 16):
    case(n, rr, 'rows')
