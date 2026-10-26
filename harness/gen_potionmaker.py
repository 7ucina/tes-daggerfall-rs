"""The potion maker's frame 8F31F on a booted machine (src/potionmaker.rs,
tests/potionmaker.rs): gen_potionmaker.py FALL.EXE GAME_DIR [seed] [count].

Each case opens the maker for real first (8F246 with a kind: its 6CB53
load answered with MASK00I0.IMG; not logged), unless it is left shut or a
box is up over it ([19626F] 1). Then the state: the player's objects (a
tree under [195AA0] +3Fh of up to 16 objects, most ingredients of real
recipe groups and kinds, some not), up to eight chosen (from the tree or
apart), the first shown, the gold (the player +85h), [1AA3E0], the
recipes' items 190BE4, the shading table [136915], the mouse (aimed at the
five buttons, the chosen and the offered ingredients), held, escape and
the pick list flag ([1940D4] bit 4).

Run for real: 8F31F, 8F246, CB552, the fonts, 7CA1F, A0DD9, A0040, 8E3F7
with 8F9E1, CD1C5, 7CA85, 8F94D, 8F89A (5E540 with it), 90426, 8FC79 from
the frame itself. Stubbed: 135D00 (a picture record: 1E50000 + ((archive
x 3 + record) mod 8) x 20h, each +0Ch one of eight pictures of random
size with random pixels, rows 100h apart), 392AD (answers the dword at
1FF8000) and 9046D (the dword at 1FF8004), both logged. Logged: 3F09F,
69938, the buttons' handlers 8F1B2, 8EEBC, 8EE48, 8EE7A and 8FC79 (real
from the frame's own calls), 90572, 3EC2A, and 60430, 6077F, 5F75B (their
second argument only: the first is the chooser's stack buffer, which the
port keeps at potion.rs's SCRATCH). The spin
on escape in 8FC79 (8FC87) is a code hook that lets it go and logs
"spin 8fc87".

Line: potionmaker n seed | writes (open:kind where 8F246 ran) | calls |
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
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, BACK, SHADE, FONTBASE = 0x1E00000, 0x1E10000, 0x1E30000, 0x1E40000
RECS, PICS, PLAYER, POBJ, OBJS = 0x1E50000, 0x1E60000, 0x1E80000, 0x1E81000, 0x1E90000
ANSWERS = 0x1FF8000
BACKGROUND = open(os.path.join(ARENA2, 'MASK00I0.IMG'), 'rb').read()
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
KEYS = 0x142308
RECIPES = 0x180b3a
GLOBALS = [(0x190cf2, 1), (0x19626d, 2), (0x195f28, 2), (0x1962ab, 1), (0x188a40, 0x90)]

nrec = 0
while nrec < 64 and e.u8(RECIPES + nrec * 0x6d + 0x43):
    nrec += 1
PAIRS = sorted({(e.u8(RECIPES + k * 0x6d + 0xa + i), e.u8(RECIPES + k * 0x6d + i))
                for k in range(nrec) for i in range(8) if e.u8(RECIPES + k * 0x6d + i) != 0xfe})


def safe(g, k):
    """5E540 makes the item without its box (an index past the 120h
    templates ends the game, the box's message not modelled by the port).
    Not magic items or artifacts either: their stubs (60430, 6077F) leave
    8F89A's buffer as it was, uninitialised stack in the original."""
    if g in (4, 5):
        return False
    if g in (7, 0xb, 0xd):
        return True
    lst = e.u32(0x185f88 + 4 * g)
    return lst != 0 and e.u16(lst + 2 * k) < 0x120


PAIRS = [p for p in PAIRS if safe(*p)]


def rpair(r):
    while True:
        g, k = r.randrange(30), r.randrange(30)
        if safe(g, k):
            return g, k

calls = []
for a, regs in [(0x3f09f, ('eax', 'edx')), (0x69938, ('eax', 'edx', 'ebx')), (0x90572, ('eax',)),
                (0x3ec2a, ('eax', 'edx')), (0x60430, ('edx',)), (0x6077f, ('edx',)),
                (0x5f75b, ('edx',)), (0x8f1b2, ('eax',)), (0x8eebc, ('eax',)), (0x8ee48, ('eax',)),
                (0x8ee7a, ('eax',))]:
    e.record(a, '%x' % a, calls, regs=regs)
# 5E540's box for an item past the templates (the game ends)
e.fatal_box('E', calls, regs=())
e.record(0x8fc79, '8fc79', calls, regs=('eax',), unless=lambda ra: ra in (0x8f55f, 0x8f59b))


def load(m):
    e.flush_logs()
    calls.append('6cb53')
    m.set_reg('eax', BACK)


e.stub(0x6cb53, load)


def picture(m):
    a, rec = m.reg('eax'), m.reg('edx')
    v = RECS + (((a * 3 + rec) & 0xffffffff) % 8) * 0x20
    m.set_reg('eax', v)


e.stub(0x135d00, picture)


def picked(m):
    e.flush_logs()
    v = m.u32(ANSWERS)
    calls.append('392ad=%x' % v)
    m.set_reg('eax', v)


e.stub(0x392ad, picked)


def allowed(m):
    e.flush_logs()
    v = m.u32(ANSWERS + 4)
    calls.append('9046d %x=%x' % (m.reg('eax'), v))
    m.set_reg('eax', v)


e.stub(0x9046d, allowed)


def spin(uc, a, size, _):
    if e.u8(KEYS + 1) != 0:
        e.flush_logs()
        calls.append('spin %x' % a)
        e.w8(KEYS + 1, 0)


e.uc.hook_add(emu.UC_HOOK_CODE, spin, begin=0x8fc87, end=0x8fc87)

BUTTONS = []
for i in range(5):
    b = e.read(0x187fe0 + 0xc * i, 8)
    BUTTONS.append(tuple(int.from_bytes(b[k:k + 2], 'little', signed=True) for k in (0, 2, 4, 6)))


def near(r, lo, hi):
    return r.choice([lo, lo + 1, hi - 1, hi, r.randrange(min(lo, hi), max(lo, hi) + 1)])


def aim(r):
    k = r.choice(['button'] * 3 + ['chosen'] * 3 + ['offered'] * 4 + ['any'])
    if k == 'button':
        x0, y0, x1, y1 = r.choice(BUTTONS)
        return near(r, x0, x1), near(r, y0, y1)
    if k == 'chosen':
        col, row = r.randrange(2), r.randrange(4)
        return (0xdd + col * 0x38 + r.choice([0, 1, 0x1b, 0x1c, r.randrange(0x38)]),
                0x1e + row * 0x26 + r.choice([0, 1, 0x18, 0x19, r.randrange(0x26)]))
    if k == 'offered':
        col, row = r.randrange(3), r.randrange(4)
        return (0x10 + col * 0x38 + r.choice([0, 1, 0x1b, 0x1c, r.randrange(0x38)]),
                0x1e + row * 0x26 + r.choice([0, 1, 0x1b, 0x1c, r.randrange(0x26)]))
    return r.randrange(-8, 330), r.randrange(-8, 210)


def case(n, aimed=False, edge=None):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(0x1ff0000, bytes(fill(seed ^ 0x7f7f, 0x10000)))
    e.write(KEYS, bytes(0x100))
    e.write(BACK, BACKGROUND)
    e.write(SHADE, bytes(fill(seed ^ 2, 0x2000)))
    e.write(RECS, bytes(fill(seed ^ 3, 0x100)))
    e.write(PICS, bytes(fill(seed ^ 4, 0x10000)))
    e.write(PLAYER, bytes(fill(seed ^ 5, 0x200)))
    e.write(POBJ, bytes(0x100))
    e.write(OBJS, bytes(fill(seed ^ 6, 0x21000)))
    for a, k in GLOBALS:
        e.write(a, bytes(k))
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
    # the eight pictures: each record's +0Ch, a size and its pixels at +20h
    for k in range(8):
        p = PICS + k * 0x2000
        w(RECS + k * 0x20 + 0xc, 4, p)
        w(p + 4, 2, r.choice([1, 2, 8, 0x1c, 0x24, r.randrange(1, 0x30)]))
        w(p + 6, 2, r.choice([1, 3, 0x14, 0x1e, r.randrange(1, 0x1f)]))
        w(p + 0xe, 4, 0x20)
    # the player's objects: a tree of up to 16
    size = r.choice([0, 1, 3, 8, 12, 13, 16, r.randrange(17)])
    if edge == 'bare':
        size = 0
    elif edge == 'many':
        size = r.choice([0x1ff, 0x200, 0x201, 0x202])
    elif edge in ('full', 'dupe'):
        size = r.randrange(1, 7)
    good = edge in ('many', 'full', 'dupe')
    few = PAIRS[:3]
    objs = [OBJS + i * 0x100 for i in range(size)]
    tops, kids = [], {}
    for i in range(size):
        p = r.randrange(-1, i) if i and r.random() < 0.3 and not good else -1
        (tops if p < 0 else kids.setdefault(p, [])).append(i)

    def chain(lst):
        for a, b in zip(lst, lst[1:]):
            w(objs[a] + 0x37, 4, objs[b])
        if lst:
            w(objs[lst[-1]] + 0x37, 4, 0)
        return objs[lst[0]] if lst else 0

    for i in range(size):
        o = objs[i]
        w(o, 1, 2 if good else r.choice([2] * 8 + [1, 9]))
        it = o + 0x47
        if edge == 'dupe' or r.random() < 0.3:
            g, k = r.choice(few)
        else:
            g, k = r.choice(PAIRS) if r.random() < 0.85 else rpair(r)
        w(it + 0x20, 2, g)
        w(it + 0x22, 2, k)
        w(it + 0x2a, 2, 1 if good else r.choice([1] * 6 + [0, 3]))
        if size < 0x20:
            w(it + 0x32, 2, r.getrandbits(16))
        w(it + 0x43, 2, 0xffff if good else r.choice([0xffff] * 8 + [0, 3]))
        if size < 0x20:
            name = bytes(r.randrange(0x20, 0x7f) for _ in range(r.randrange(1, 14)))
            for j, c in enumerate(name + b'\0'):
                w(it + j, 1, c)
        w(o + 0x3f, 4, 0)
    for p, lst in kids.items():
        w(objs[p] + 0x3f, 4, chain(lst))
    w(POBJ + 0x3f, 4, chain(tops))
    state = r.choice(['open'] * 8 + ['shut', 'box'])
    for a in range(0x1a9bbc, 0x1a9bdc, 4):
        w(a, 4, r.getrandbits(32))
    for a in range(0x1a9bb4, 0x1a9bbc):
        w(a, 1, r.getrandbits(8))
    w(0x1aa3dc, 4, r.getrandbits(32))
    w(0x1aa3e4, 4, r.getrandbits(32))
    w(0x1aa3ec, 2, r.getrandbits(16))
    if edge in ('bare', 'many', 'full', 'dupe', 'fresh'):
        state = 'open'
    w(0x196274, 1, r.choice([0, 7]))
    w(0x19626f, 1, r.choice([0, 0, 7, 0xa]))
    w(0x195be8, 4, r.choice([0, 0x97979797]))
    if state == 'open':
        e.call(0x8f246, eax=1)
        del calls[:]
        writes.append('open:1')
    elif state == 'box':
        w(0x19626f, 1, 1)
        w(0x195be8, 4, BACK)
        w(0x1aa3e8, 4, 0x176ed0)
    # chosen: from the tree or apart
    nfull = r.choice([7, 8, 8]) if edge == 'full' else 0
    for i in range(8):
        if edge in ('bare', 'many'):
            w(0x1a9bbc + 4 * i, 4, 0)
        elif edge == 'fresh':
            pass
        elif edge == 'dupe' and i == 0:
            o = OBJS + 0x1000
            g, k = (e.u16(objs[0] + 0x47 + 0x20), e.u16(objs[0] + 0x47 + 0x22)) if r.random() < 0.7 else r.choice(few)
            w(o, 1, 2)
            w(o + 0x47 + 0x32, 2, r.getrandbits(16))
            w(o + 0x47 + 0x20, 2, g)
            w(o + 0x47 + 0x22, 2, k)
            w(o + 0x47, 1, 0x41)
            w(o + 0x48, 1, 0)
            w(0x1a9bbc, 4, o)
        elif edge == 'dupe':
            w(0x1a9bbc + 4 * i, 4, 0)
        elif i < nfull or (edge != 'full' and r.random() < 0.4):
            if objs and r.random() < 0.6 and edge != 'full':
                w(0x1a9bbc + 4 * i, 4, r.choice(objs))
            else:
                o = OBJS + 0x1000 + i * 0x100
                w(o, 1, 2)
                w(o + 0x47 + 0x32, 2, r.getrandbits(16))
                w(o + 0x47 + 0x20, 2, r.randrange(30))
                w(o + 0x47 + 0x22, 2, r.randrange(30))
                w(o + 0x47, 1, 0x41 + i)
                w(o + 0x48, 1, 0)
                w(0x1a9bbc + 4 * i, 4, o)
        elif state != 'open' or r.random() < 0.2:
            w(0x1a9bbc + 4 * i, 4, 0)
    if edge != 'fresh':
        w(0x1aa3dc, 4, 0 if good else r.choice([0, 0, 0, 3, 6, 9, r.randrange(20), r.getrandbits(32)]))
    w(0x1aa3e0, 4, 0 if edge == 'bare' else r.choice([0, 0, 1]))
    w(PLAYER + 0x85, 4, r.choice([0, 5, 1000, r.getrandbits(20), r.getrandbits(32)]))
    for k in range(0, 0x40, 4):
        w(0x190be4 + k, 4, r.choice([OBJS + r.randrange(16) * 0x100 + 0x47, r.getrandbits(32)]))
    w(ANSWERS, 4, r.choice([0xffffffff, 0xfffffffe, 0, 1, 3, r.randrange(16), r.getrandbits(32)]))
    w(ANSWERS + 4, 4, r.choice([0, 1]))
    w(0x1940d4, 1, r.getrandbits(8))
    w(0x196279, 1, r.choice([0, 0, 0, 1]))
    w(0x12ac00, 1, r.choice([0, 1, 1, 1, 2]))
    x, y = aim(r)
    w(0x12ac04, 2, x)
    w(0x12ac06, 2, y)
    w(KEYS + 1, 1, 1 if r.random() < 0.2 else 0)
    w(0x195aa4, 4, r.getrandbits(32))
    if edge in ('full', 'dupe'):
        # a click on one of the offered ingredients, nothing else in the way
        j = r.randrange(size) if edge == 'full' else 0
        col, row = j % 3, j // 3
        w(0x1940d4, 1, r.getrandbits(8) & ~4)
        w(0x196279, 1, 0)
        w(0x12ac00, 1, 1)
        w(KEYS + 1, 1, 0)
        w(0x12ac04, 2, 0x10 + col * 0x38 + r.choice([0, 5, 0x1b]))
        w(0x12ac06, 2, 0x1e + row * 0x26 + r.choice([0, 5, 0x1b]))
    if aimed:
        k = r.choice(['back', 'pic', 'obj'])
        if k == 'back':
            w(0x195be8, 4, 0x1ff0000 + r.randrange(0x10000))
        elif k == 'pic':
            w(RECS + r.randrange(8) * 0x20 + 0xc, 4, 0x1fff000 + r.randrange(0x1000))
        else:
            w(POBJ + 0x3f, 4, 0x1ffff00 + r.randrange(0x100))
    try:
        e.call(0x8f31f, budget=200_000_000)
        result = 'ok'
    except emu.Fault as x:
        result = 'fault'
        if os.environ.get('PM_DEBUG'):
            print('FAULT', x, file=sys.stderr)
    except emu.Hang:
        result = 'hang'
    except emu.GameExit:
        result = 'exit'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(0x12ac00, 0x10)),
           fnv(e.read(0x12da00, 0x100))]
    print('potionmaker %d %x | %s | %s | %s | %s' % (
        n, seed, ' '.join(writes), ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 60):
    case(n, True)
# edges on their own stream: nothing at all, 200h offered, seven or eight
# chosen, an offered of a chosen one's group and kind, the opening's own
# state kept
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(count + 60, count + 300):
    case(n, False, 'many' if r.random() < 1 / 40 else r.choice(['bare', 'full', 'full', 'dupe', 'dupe', 'fresh']))
