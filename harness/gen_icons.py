"""The magic-item list (icons.c): its opening 5D74A and its frame 5D876
on a booted machine (src/icons.rs, tests/icons.rs): gen_icons.py
FALL.EXE GAME_DIR [seed] [count].

Each case: the screen random, the game's fonts, a player object [195AA0]
holding a random tree of objects (kind 2 mostly, some containers, some
soul gems with a kind-1Fh child; parents at +43h; names, groups, kinds,
flags +2Ah and the ten uses at +8Ah random around the values that matter),
the equipment slots [1959EC] (one holding a container sometimes) and
[1959E8]. 5D74A runs for real (8CA9A, 8E3F7 with 5D5A5, the names by
4633F's %it and %po, 8CCC8, A00AF, A1023); MAIN02I0.IMG comes from 6CB53
(stubbed, its address returned). Then, in most cases, the input is set -
the mouse (on the list or its arrows mostly; the buttons, the right one
too), the buttons held before, the arrow and enter keys, escape, the tick
- and the frame 5D876 runs for real: the saved screen put back (A1023),
the picture (144F68), the list's input 8CFE6 and drawing 8D497, closing
(5D97C: A0024, 8CF0E). Stubbed and logged: 6CB53, 94FA8 (the chosen
item used), 12B136 (the mouse polled: it lets the buttons go), 144E84.
The spin on escape (5D911) is a code hook that lets escape go and logs
"spin".

Line: icons n seed | objects (addr:hex ; ...) | pokes (size:addr:value)
| open calls | open result | frame calls | frame result | digests: the
screen, DGROUP, the colours, the scan codes, the heap, the font's state,
the objects.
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

SCREEN, MAIN, FONTBASE, OBJS = 0x1E00000, 0x1E10000, 0x1E20000, 0x1E40000
OBJN = 0x4000
PICTURE = open(os.path.join(ARENA2, 'MAIN02I0.IMG'), 'rb').read()
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
KEYS = 0x142308
GROUPS = [g for g in range(20) if e.u32(0x185f88 + 4 * g)]
# the list's rectangles as 5D74A sets it up: the list, the arrows
RECTS = [(0x64, 0x9f, 0x64 + 0xa6 - 1, 0x9f + 0x22 - 1)] * 3 + [(0x58, 0x9f, 0x60, 0xae), (0x58, 0xb3, 0x60, 0xee)]

calls = []
for a, regs in [(0x94fa8, ()), (0x144e84, ('eax', 'edx', 'ebx', 'ecx'))]:
    e.record(a, '%x' % a, calls, regs=regs)
picture_at = [MAIN]
e.record(0x6cb53, '6cb53', calls, regs=('eax', 'edx'), ret=lambda: picture_at[0])


def poll():
    e.w8(0x12ac00, 0)
    return 0


e.record(0x12b136, '12b136', calls, regs=(), ret=poll)


def spin(uc, a, size, _):
    if e.u8(KEYS + 1) != 0:
        calls.append('spin')
        e.w8(KEYS + 1, 0)


e.uc.hook_add(emu.UC_HOOK_CODE, spin, begin=0x5d911, end=0x5d911)


def tree(objs, player):
    """Objects 100h apart from OBJS + 100h: (address, parent)."""
    n = r.choice([0, 1, 2, 3, 5, 8, 12, r.randrange(1, 20)])
    nodes = []
    for i in range(n):
        a = OBJS + 0x100 * (i + 1)
        parents = [player] + [p for p, k in nodes if k == 'box']
        nodes.append((a, 'box' if r.random() < 0.15 else 'item'))
        objs[a] = r.choice(parents)
    return nodes


def obj(a, parent, kind, seed):
    b = bytearray(fill(seed, 0x100))
    b[0] = 2 if r.random() < 0.9 else r.choice([1, 3, 9, 0x1f])
    for at in (0x37, 0x3f):
        b[at:at + 4] = bytes(4)
    b[0x43:0x47] = parent.to_bytes(4, 'little')
    rec = 0x47
    name = bytes(r.randrange(0x20, 0x7f) for _ in range(r.randrange(1, 20)))
    if r.random() < 0.3:
        name = name[:4] + b'%it' + name[4:]
    b[rec:rec + len(name) + 1] = name + b'\0'
    b[rec + 0x20:rec + 0x22] = r.choice(GROUPS + [r.getrandbits(16)] if r.random() < 0.05 else GROUPS).to_bytes(2, 'little')
    b[rec + 0x22:rec + 0x24] = r.randrange(0, 4).to_bytes(2, 'little')
    if r.random() < 0.15:
        b[rec + 0x20:rec + 0x24] = bytes([1, 0, 1, 0])
    b[rec + 0x2a:rec + 0x2c] = r.choice([0, 0x20, r.getrandbits(16)]).to_bytes(2, 'little')
    uses = [r.choice([0, 0xffff, r.randrange(1, 40), r.getrandbits(16)]) for _ in range(10)]
    if r.random() < 0.3:
        uses[0] = 0xffff
    elif r.random() < 0.4:
        uses[r.randrange(10)] = 0
    for i, u in enumerate(uses):
        b[rec + 0x43 + 4 * i:rec + 0x45 + 4 * i] = u.to_bytes(2, 'little')
    if r.random() < 0.05:
        b[rec + 0x43:rec + 0x45] = (0x1a).to_bytes(2, 'little')
    return b


def case(n, aim=False):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(KEYS, bytes(0x100))
    e.write(0x190484, bytes(0x100))
    e.write(MAIN, PICTURE + bytes(0x10000 - len(PICTURE)))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=4)
    e.w32(0x143550, SCREEN)
    # the objects: the player at OBJS, the rest a tree under it
    player = OBJS
    parents = {}
    nodes = tree(parents, player)
    img = bytearray(OBJN)
    img[0:0x100] = bytes(fill(seed ^ 3, 0x100))
    img[0] = 0
    for at in (0x37, 0x3f, 0x43):
        img[at:at + 4] = bytes(4)
    kids = {}
    for a, k in nodes:
        b = obj(a, parents[a], k, seed ^ a)
        img[a - OBJS:a - OBJS + 0x100] = b
        kids.setdefault(parents[a], []).append(a)
    for p, ks in kids.items():
        img[p - OBJS + 0x3f:p - OBJS + 0x43] = ks[0].to_bytes(4, 'little')
        for a, b in zip(ks, ks[1:]):
            img[a - OBJS + 0x37:a - OBJS + 0x3b] = b.to_bytes(4, 'little')
    # soul gems: an item with group 1, kind 1 given a child of kind 1Fh
    for a, k in nodes:
        o = a - OBJS
        if k == 'item' and img[o + 0x67:o + 0x6b] == bytes([1, 0, 1, 0]) and a not in kids and r.random() < 0.7:
            s = OBJS + 0x3000 + (o & 0xf00)
            img[s - OBJS:s - OBJS + 0x100] = bytes(fill(seed ^ s, 0x100))
            img[s - OBJS] = 0x1f
            img[s - OBJS + 0x37:s - OBJS + 0x3b] = bytes(4)
            img[s - OBJS + 0x3f:s - OBJS + 0x43] = bytes(4)
            img[s - OBJS + 0x43:s - OBJS + 0x47] = a.to_bytes(4, 'little')
            name = bytes(r.randrange(0x20, 0x7f) for _ in range(r.randrange(1, 16)))
            img[s - OBJS + 0x8a:s - OBJS + 0x8b + len(name)] = name + b'\0'
            img[o + 0x3f:o + 0x43] = s.to_bytes(4, 'little')
    picture_at[0] = MAIN
    player_at = player
    header = False
    if aim:
        # the reads that fault: the picture, a link, the player
        k = r.randrange(4)
        if k == 0:
            picture_at[0] = 0x2000000 - r.choice([4, 8, 0xc, 0x100, 0x3000])
        elif k == 1 and nodes:
            a = r.choice(nodes)[0] - OBJS
            at = r.choice([0x37, 0x3f, 0x43])
            img[a + at:a + at + 4] = (0x2000000 - r.choice([0x10, 0x40, 0x80, 0x100])).to_bytes(4, 'little')
        elif k == 2:
            player_at = 0x2000000 - r.choice([0x10, 0x3f, 0x40])
        else:
            # a header past 7FFFh: x, y or height
            at = r.choice([0, 2, 6])
            e.w16(MAIN + at, r.getrandbits(16) | 0x8000)
            header = True
    e.write(OBJS, bytes(img))
    boxes = [a for a, k in nodes if k == 'box']
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    poke(4, 0x195aa0, player_at)
    if header:
        poke(2, MAIN, e.u16(MAIN))
        poke(2, MAIN + 2, e.u16(MAIN + 2))
        poke(2, MAIN + 6, e.u16(MAIN + 6))
    for k in range(4):
        poke(4, 0x1959ec + 4 * k, r.choice([0, 0, OBJS + 0x3f00] + boxes))
    poke(4, 0x1959e8, r.choice([0, 0, 0x12345678, player] + boxes))
    poke(1, 0x1940d4, r.getrandbits(8) & 0xdf)
    poke(1, 0x1940d8, r.getrandbits(8))
    poke(2, 0x190d64, r.choice([0, r.randrange(1, 40), r.getrandbits(16)]))
    poke(1, 0x196272, r.getrandbits(8))
    poke(1, 0x187ca8, r.getrandbits(8))
    poke(4, 0x195d64, r.choice([0, 0x97979797]))
    poke(4, 0x199d68, r.choice([0, 0x97979797]))
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    try:
        e.call(0x5d74a, budget=100_000_000)
        oresult = 'ok'
    except emu.Fault:
        oresult = 'fault'
    except emu.Hang:
        oresult = 'hang'
    ocalls = list(calls)
    del calls[:]
    fresult = '-'
    if oresult == 'ok' and r.random() < 0.8:
        inp = []

        def put(sz, a, v):
            inp.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
        x0, y0, x1, y1 = r.choice(RECTS)
        put(2, 0x12ac04, r.choice([r.randrange(x0, x1 + 1), x0, x1, x1 + 1, r.randrange(320)]))
        put(2, 0x12ac06, r.choice([r.randrange(y0, y1 + 1), y0, y1, y1 + 1, r.randrange(200)]))
        put(1, 0x12ac00, r.choice([0, 0, 1, 1, 1, 2, 3]))
        put(1, 0x196279, r.choice([0, 1, 1]))
        put(1, 0x142350, r.choice([0] * 5 + [1]))
        put(1, 0x142358, r.choice([0] * 5 + [1]))
        put(1, 0x142324, r.choice([0] * 6 + [1]))
        put(1, KEYS + 1, r.choice([0] * 6 + [1]))
        tick = r.getrandbits(32)
        put(4, 0x46c, tick)
        put(4, 0x1a9ab4, tick - r.choice([0, 3, 4, 100]))
        put(1, 0x1a9af3, r.choice([0, 0, 1]))
        if r.random() < 0.2:
            # the list scrolled or its selection anywhere
            nl = e.u16(0x1a9ab8 + 0x25)
            put(2, 0x1a9ab8 + 0x27, r.randrange(max(nl, 1)))
            put(2, 0x1a9ab8 + 0x29, r.randrange(max(nl, 1)))
        for sz, a, v in inp:
            {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
        pokes.append('frame')
        pokes.extend(inp)
        try:
            e.call(0x5d876, budget=100_000_000)
            fresult = 'ok'
        except emu.Fault:
            fresult = 'fault'
        except emu.Hang:
            fresult = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(0x12da00, 0x100)),
           fnv(e.read(OBJS, OBJN))]
    objs = ' ; '.join('%x:%s' % (OBJS + i, bytes(img[i:i + 0x100]).hex())
                      for i in range(0, OBJN, 0x100) if any(img[i:i + 0x100]))
    pk = ' '.join(p if isinstance(p, str) else '%x:%x:%x' % p for p in pokes)
    print('icons %d %x %x | %s | %s | %s | %s | %s | %s | %s' % (
        n, seed, picture_at[0], objs, pk, ' ; '.join(ocalls) or '-', oresult, ' ; '.join(calls) or '-', fresult,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 120):
    case(n, True)
