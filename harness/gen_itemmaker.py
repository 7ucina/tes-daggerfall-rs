"""The item maker's frame 56004 on a booted machine (src/itemmaker.rs,
tests/itemmaker.rs): gen_itemmaker.py FALL.EXE GAME_DIR [seed] [count].

Each case opens the maker for real first (55E35 with a kind: its 6CB53
loads answered with ITEM00I0.IMG, ITEM01I0.IMG and a SPELLS.STD stand-in,
the category 567CA and the reset 55F0F; those calls not logged), unless
it is left shut (mode 0) or a message box is up over it ([19626F] 0Ah,
mode 8). Then the state: the category shown (0..3), the gold (the player
+85h, no children under the player object), maybe an item (a name, its
capacity +3Dh) and its object, the ten choices ([190CE4] side, [199910]
preset, [1998E0] type and subtype words: positive types 0..0Eh, negative
0..5, subtypes -1 or 0..2), a spellbook at [195B04] whose records' names
the spell subtypes show, the shading table [136915], the mouse, the
buttons held, escape, and the pick list: a quarter of the cases open it
(7D24F with a list of strings, PICK00I0.IMG loaded already at [195AFC];
the arrows and enter now and then down).

Run for real: 56004, CB552, the font, 562A1 (the tab, the gold 7F558,
the texts 7CA1F, 57AB4 / 57CFB / 57981), 561D8 (frees), the pick list's
run 392AD (its input 8CFE6 and drawing 8D497). Stubbed and logged:
135E90, 95D2C, 934F6, 97101, 4F3F6, 69938, 12B136 (the buttons let go),
the pick list's handler [195B7C] (set to 5681F), the 14h handlers at 185AFC +
0Ch k (561D8 and 567CA among them: real from 56004's escape and 55E35's
opening), 3A0C0 (spell costs as gen_itemmakr answers them, key 0). The
spins on escape (56073, 560F0, 561E6) are code hooks that let it go and
log "spin addr".

A quarter of the opened cases keep what the opening set (no choices
written after it); others put a box's mode 8 or the maker's [19626F]
alone. What the opening resets is random before it.

Line: itemmaker n seed | writes (open:kind where 55E35 ran, popup:texts
where 7D24F ran) | calls |
result | digests: the screen, DGROUP, the colours, the scan codes, the
heap, the mouse (12AC00..12AC10), the font's state (12DA00..12DB00).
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
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 400
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, BACK, TABS, SPELLS, SHADE, FONTBASE = 0x1E00000, 0x1E10000, 0x1E20000, 0x1E28000, 0x1E30000, 0x1E40000
PLAYER, POBJ, ITEM, BOOK, WORK, LISTS = 0x1E60000, 0x1E61000, 0x1E62000, 0x1E63000, 0x1E70000, 0x1E90000
BACKGROUND = open(os.path.join(ARENA2, 'ITEM00I0.IMG'), 'rb').read()
TABPIC = open(os.path.join(ARENA2, 'ITEM01I0.IMG'), 'rb').read()
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
# the pick list's popup (7D24F, run by 392AD for real): its picture
# loaded already and its strings
PICK, PTEXTS = 0x1EA0000, 0x1EB0000
PICKPIC = open(os.path.join(ARENA2, 'PICK00I0.IMG'), 'rb').read()
KEYS = 0x142308
PICKED = 0x5681f
HANDLERS = sorted({int.from_bytes(e.read(0x185afc + 0xc * i, 4), 'little') for i in range(0x14)})
FILES = {'ITEM00I0.IMG': BACK, 'ITEM01I0.IMG': TABS}

calls = []
# the handlers include the close 561D8 and the category 567CA, which run
# for real from 56004's escape and 55E35's opening
REAL_FROM = {0x561d8: 0x560e5, 0x567ca: 0x55edb}
for a, regs in [(0x135e90, ()), (0x95d2c, ('eax',)), (0x934f6, ('eax', 'edx', 'ebx')), (0x97101, ('eax',)),
                (0x4f3f6, ()), (0x69938, ('eax', 'edx', 'ebx')), (PICKED, ('eax',))] + \
        [(h, ('eax',)) for h in HANDLERS if h != PICKED]:
    e.record(a, '%x' % a, calls, regs=regs,
             unless=(lambda ra, at=REAL_FROM[a]: ra == at) if a in REAL_FROM else None)


def load(m):
    raw = m.read(m.reg('eax'), 0x20)
    name = raw[:raw.index(0)].decode('latin-1').upper()
    v = FILES.get(name, SPELLS)
    calls.append('6cb53 %s %x' % (name, v))
    m.set_reg('eax', v)


e.stub(0x6cb53, load)


def mouse(m):
    calls.append('12b136')
    m.w8(0x12ac00, 0)


e.stub(0x12b136, mouse)


def spell_cost(m):
    v = ((m.reg('eax') * 0x9E3779B1) & 0xFFFFFFFF) >> 22
    calls.append('3a0c0 %x %x=%x' % (m.reg('eax'), m.reg('edx'), v))
    m.set_reg('eax', v)


e.stub(0x3a0c0, spell_cost)


def spin(uc, a, size, _):
    if e.u8(KEYS + 1) != 0:
        e.flush_logs()   # (native logging stubs' lines first)
        calls.append('spin %x' % a)
        e.w8(KEYS + 1, 0)


for a in (0x56073, 0x560f0, 0x561e6):
    e.uc.hook_add(emu.UC_HOOK_CODE, spin, begin=a, end=a)


def inside(r, i):
    b = e.read(0x185af4 + 0xc * i, 8)
    x0, y0, x1, y1 = (int.from_bytes(b[k:k + 2], 'little', signed=True) for k in (0, 2, 4, 6))
    x = r.choice([x0, x0 + 1, x1 - 1, x1, r.randrange(min(x0, x1), max(x0, x1) + 1)])
    y = r.choice([y0, y0 + 1, y1 - 1, y1, r.randrange(min(y0, y1), max(y0, y1) + 1)])
    return x & 0xffff, y & 0xffff


def case(n, aim=False):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(0x1ff0000, bytes(fill(seed ^ 0x7f7f, 0x10000)))
    e.write(KEYS, bytes(0x100))
    e.write(0x190484, bytes(0x100))
    e.write(BACK, BACKGROUND)
    e.write(TABS, TABPIC)
    e.write(SHADE, bytes(fill(seed ^ 2, 0x2000)))
    e.write(BOOK, bytes(fill(seed ^ 3, 0x80 * 0x59)))
    e.write(WORK, bytes(fill(seed ^ 4, 0x10000)))
    e.write(PLAYER, bytes(fill(seed ^ 5, 0x200)))
    e.write(POBJ, bytes(0x100))
    e.write(ITEM, bytes(fill(seed ^ 6, 0x100)))
    e.write(PICK, PICKPIC + bytes(0x10000 - len(PICKPIC)))
    e.write(PTEXTS, bytes(0x1000))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    w(0x143550, 4, SCREEN)
    w(0x136915, 4, SHADE - 0x1400)
    w(0x195be0, 4, PLAYER)
    w(0x195aa0, 4, POBJ)
    w(0x195b04, 4, BOOK)
    w(0x195c44, 4, WORK)
    w(0x195b7c, 4, PICKED)
    for k in range(4):
        w(0x1959d8 + 4 * k, 4, r.choice([LISTS + 0x100 * k, LISTS + 0x100 * k, 0]))
    state = r.choice(['open'] * 8 + ['shut', 'box', 'mode8', 'under'])
    # what the opening resets, left from before
    for a, size in ((0x190be4, 8), (0x190ce4, 0x3c), (0x199868, 0x78), (0x1998e0, 0x28), (0x199908, 0x14),
                    (0x1aa560, 4), (0x1aa57c, 4)):
        for k in range(0, size, 4):
            w(a + k, 4, r.getrandbits(32))
    w(0x196274, 1, r.choice([0, 7]))
    w(0x19626f, 1, r.getrandbits(8))
    w(0x1940d8, 1, r.getrandbits(8))
    for a in (0x195be8, 0x195b58):
        w(a, 4, r.choice([0, 0x97979797]))
    if state == 'open':
        kind = r.choice([1, 2, 0x10003])
        e.call(0x55e35, eax=kind)
        del calls[:]
        writes.append('open:%x' % kind)
    elif state == 'box':
        w(0x19626f, 1, 0xa)
        w(0x196274, 1, 8)
        w(0x195be8, 4, BACK)
        w(0x195b58, 4, TABS)
    elif state == 'mode8':
        # a box up over another screen, or the item maker's mode under
        # none: not drawn
        w(0x19626f, 1, r.choice([0, 7, 0xb]))
        w(0x196274, 1, 8)
    elif state == 'under':
        w(0x19626f, 1, 0xa)
    # a quarter of the opened cases keep the opening's state as it left it
    fresh = state == 'open' and r.random() < 0.25
    if fresh:
        state = 'fresh'
    if state == 'fresh':
        pass
    else:
        w(0x1aa5f9, 1, r.randrange(4))
    w(PLAYER + 0x85, 4, r.choice([0, 5, 1000, r.getrandbits(20), r.getrandbits(32)]))
    if state == 'fresh':
        pass
    elif r.random() < 0.7:
        name = bytes(r.randrange(0x20, 0x7f) for _ in range(r.randrange(1, 20)))
        for k, c in enumerate(name + b'\0'):
            w(ITEM + k, 1, c)
        w(ITEM + 0x3d, 2, r.choice([0, 10, 100, r.getrandbits(16)]))
        w(0x199908, 4, ITEM)
        w(0x19990c, 4, ITEM + 0x80)
    else:
        w(0x199908, 4, 0)
    for i in range(10 if state != 'fresh' else 0):
        side = r.choice([0xff, 0xff, 0, 0, 1, r.getrandbits(8)])
        w(0x190ce4 + i, 1, side)
        w(0x199910 + i, 1, r.choice([0, 0, 1]))
        w(0x1998e0 + 4 * i, 2, r.choice([r.randrange(0xf)] * 9 + [0xffff]) if side == 0 else r.randrange(6))
        w(0x1998e2 + 4 * i, 2, r.choice([0xffff, 0, 1, 2]))
    for k in range(0x80):
        if r.random() < 0.1:
            w(BOOK + k * 0x59 + 0x2f, 1, r.randrange(0x41, 0x5b))
            w(BOOK + k * 0x59 + 0x30, 1, 0)
            w(BOOK + k * 0x59 + 0x49, 1, r.getrandbits(8))
    pickers = r.random() < 0.25
    w(0x1940d4, 1, r.getrandbits(8) & ~4)
    if pickers:
        # the pick list opened (7D24F, its picture loaded already): a list
        # of strings, perhaps scrolled or an entry selected by the keys
        w(0x195afc, 4, PICK)
        w(0x1940d8, 1, r.getrandbits(8))
        cnt = r.choice([0, 1, 3, 5, 9, 12, r.randrange(30)])
        txt = b''.join(bytes(r.randrange(0x20, 0x7f) for _ in range(r.choice([1, 8, 15, 30, r.randrange(1, 40)])))
                       + b'\0' for _ in range(cnt)) + b'\0'
        e.write(PTEXTS, txt)
        writes.append('popup:%s' % txt.hex())
        try:
            e.call(0x7d24f, eax=PTEXTS)
        except emu.Fault:
            pass
        for k in (0x48, 0x50, 0x1c):
            if r.random() < 0.15:
                w(KEYS + k, 1, 1)
    w(0x196279, 1, r.choice([0, 0, 0, 1]))
    w(0x12ac00, 1, r.choice([0, 1, 1, 2]))
    x, y = inside(r, r.randrange(0x14)) if r.random() < 0.7 else (r.randrange(320), r.randrange(200))
    w(0x12ac04, 2, x)
    w(0x12ac06, 2, y)
    w(KEYS + 1, 1, 1 if r.random() < 0.25 else 0)
    if aim:
        k = r.choice(['back', 'tabs', 'item'])
        if k == 'back':
            w(0x195be8, 4, 0x1ff0000 + r.randrange(0x10000))
        elif k == 'tabs':
            w(0x195b58, 4, 0x1fff000 + r.randrange(0x1000))
        else:
            w(0x199908, 4, 0x1ffffc0 + r.randrange(0x40))
    try:
        e.call(0x56004, budget=200_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(0x12ac00, 0x10)),
           fnv(e.read(0x12da00, 0x100))]
    print('itemmaker %d %x | %s | %s | %s | %s' % (
        n, seed, ' '.join(writes), ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 40):
    case(n, True)
