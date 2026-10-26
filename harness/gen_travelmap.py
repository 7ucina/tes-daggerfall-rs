"""The travel map's whole screen: its frame 9AC43 drawn for real on a
booted machine (tests/travelmap.rs): gen_travelmap.py FALL.EXE GAME_DIR
[seed] [count].

Each case: the game's fonts (one made current), the travel map's art at
fixed places (TRAV0I00 background [195BE8], TRAV0I01 the whole map
[1AA66C], a region's FMAP*.IMG [1AA668], MBRD00I0 the border [1AA670],
TRAV01I0/I1 the labels [1AA65C]/[1AA660], TRAV0I03 the strip [195B5C],
TRAVA..DI05 the sub-map buttons, TRAV0I04 or TELE00I0 the dialog
[1AA6A0]), the locations (11h-byte records near the region's origin,
20h-byte names, some with "the "), the known regions [1788E3], the
region shown, zoom, sub-maps, the dialog, the mouse (often on a
location), the found place's cross hairs and its timers, the prompt's
typed name, the keys 1Ch and 21h, the player's gold and a membership
tree for the fare (70308 runs for real), the clip rectangle.
Stubs (logged): 9A993 open, 3F09F, 7DDC9, 9CC3F, every button handler
but 9C73D (the find button's: it runs for real), and the find prompt's
69938, 142790, 8C566 (writes the line's typed answer) and 3EC2A. The
spins on [142324] stop as a bound (the second visit of 9AF85 or
9B0F6).

Aimed cases (their own stream): the background, the region's map, the
whole map or the label pictures at the top of memory, the zoom corner
far off; the pick (odd regions - signed, past the table, the small ones
- sub-maps, the mouse on a location, no question waiting); the buttons
of the screen as it stands; the blinking (the whole map, the found place
marked, its moment, the colour of the last pixel or another).

A second kind of line ('line') draws one line 1532B4 from a random pen
to a random point under a random clip rectangle (the slanted paths the
map never draws).

Line: map n seed font fmap aim | pokes (size:addr:value) | locations hex |
names hex | answer hex | calls | result | digests: the screen, DGROUP,
the colours, the heap, 153000's deltas, the work buffer, the pen, the
mouse 12AC00. The answer is '-' when the input field types nothing.
line n seed | pen x y, to x y, clip l t r b, colour | result | digests:
the screen, DGROUP, the deltas, the pen
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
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


SCREEN, FONTBASE = 0x1E00000, 0x1E10000
BACK, WHOLE, FMAP, MBRD = 0x1E30000, 0x1E40000, 0x1E50000, 0x1E60000
LBL0, LBL1, STRIP, BTNS, DLG = 0x1E70000, 0x1E71000, 0x1E72000, 0x1E73000, 0x1E74000
LOCS, NAMES, PLY, OBJS, SUBORIG, WORK = 0x1E80000, 0x1E90000, 0x1EA0000, 0x1EB0000, 0x1EC0000, 0x1ED0000
TOP = emu.MEM_TOP
FONTS = [art('FONT%04d.FNT' % i) for i in range(5)]
FMAPS = sorted(f for f in os.listdir(ARENA2) if f.upper().startswith('FMAP') and f.upper().endswith('.IMG')
               and os.path.getsize(os.path.join(ARENA2, f)) == 51212)
ART = {n: art(n) for n in ('TRAV0I00.IMG', 'TRAV0I01.IMG', 'MBRD00I0.IMG', 'TRAV01I0.IMG', 'TRAV01I1.IMG',
                           'TRAV0I03.IMG', 'TRAVAI05.IMG', 'TRAVBI05.IMG', 'TRAVCI05.IMG', 'TRAVDI05.IMG',
                           'TRAV0I04.IMG', 'TELE00I0.IMG')}
FM = {n: art(n) for n in FMAPS}
BUTTONS, DBUTTONS = 0x1887a0, 0x1887f4
HANDLERS = sorted({e.u32(BUTTONS + 12 * i + 8) for i in range(7)} |
                  {e.u32(DBUTTONS + 12 * i + 8) for i in range(10)})
ORIGINS = [(e.u16(0x188898 + 4 * i), e.u16(0x18889a + 4 * i)) for i in range(64)]
REGIONS = [i for i in range(1, 64) if ORIGINS[i] != (0, 0)]


def origin_of(region):
    """The region's origin words as the game reads them (the byte signed)."""
    s = region - 0x100 if region & 0x80 else region
    return e.u16(0x188898 + 4 * s), e.u16(0x18889a + 4 * s)


# region bytes past the table (40h up, the signed ones before it) whose
# origin isn't the one of their low 6 bits, and lies where locations can
# be placed around it (x below 1000, y above the map's 1F3h)
ODD = [b for b in range(0x40, 0x100) if origin_of(b) != ORIGINS[b & 0x3f]
       and origin_of(b)[0] < 1000 and origin_of(b)[1] < 0x1f3]
KEYS, LATCH = 0x142308, 0x190484
# the whole map's pixels (above row ACh) in the colours at the region
# range's edges, by colour
EDGE_PIXELS = {}
for _i, _c in enumerate(ART['TRAV0I01.IMG'][:0xac * 320]):
    if _c in (0x7f, 0x80, 0xbf, 0xc0):
        EDGE_PIXELS.setdefault(_c, []).append((_i % 320, _i // 320))
STRINGS = [0x173feb, 0x173ff0, 0x174b8f, 0x173c50]

calls = []
opened = [1]
answer = [b'']
e.record(0x9a993, '9a993', calls, regs=('eax',), ret=lambda: opened[0])
e.record(0x3f09f, '3f09f', calls, regs=('eax', 'edx'))
e.record(0x7ddc9, '7ddc9', calls, regs=('eax',))
e.record(0x9cc3f, '9cc3f', calls, regs=())
e.record(0x69938, '69938', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x142790, '142790', calls, regs=())
e.record(0x3ec2a, '3ec2a', calls, regs=('eax', 'edx'))
for a in HANDLERS:
    if a != 0x9c73d:
        e.record(a, 'h%x' % a, calls, regs=('eax',))


def field(m):
    calls.append('8c566 %x %x' % (m.reg('eax'), m.reg('edx')))
    if answer[0] is not None:
        m.write(m.reg('eax'), answer[0] + b'\0')


e.stub(0x8c566, field)
e.fatal_box('E', calls)
# the spins on [142324]: stop at the loop's second visit
bound.count(e, 0x9af85, 1)
bound.count(e, 0x9b0f6, 1)


def screen_setup(r, clip):
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate(clip):
        e.w32(0x142940 + 4 * i, v & 0xFFFFFFFF)
    e.w32(0x143550, SCREEN)


def fonts(font):
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=font)


def name(r):
    s = bytes(r.randrange(0x41, 0x7b) for _ in range(r.randrange(1, 14)))
    if r.random() < 0.3:
        s = b'the ' + s
    return s


def locations(r, region, sub, edge=False):
    """Records near the map's origin (pixels on the map), names."""
    n = r.choice([0, 1, 3, 8, 20, r.randrange(40)])
    ox, oy = sub if sub is not None else origin_of(region)
    ox = ox - 0x10000 if ox & 0x8000 else ox
    oy = oy - 0x10000 if oy & 0x8000 else oy
    recs, names = bytearray(), bytearray()
    for i in range(n):
        px = r.choice([r.randrange(0, 320), r.randrange(0, 80), r.randrange(-20, 400)])
        pz = r.choice([r.randrange(0, 160), r.randrange(0, 40), r.randrange(-20, 200)])
        if edge and region in (0x3e, 0x14):
            # the small regions show their map at 4x: places in its top
            # left 80 x 40 stay on screen above row ACh
            px, pz = r.randrange(2, 80), r.randrange(2, 40)
        elif edge and r.random() < 0.6:
            # just left of or above the map's corner
            px, pz = r.choice([(r.randrange(-3, 1), pz), (px, r.randrange(-3, 1))])
        wx = ((ox + px) << 15) + r.randrange(0x8000)
        wz = ((0x1f3 - oy - pz) << 15) - r.randrange(0x8000)
        reg = r.choice([region & 0x1f, r.randrange(32)])
        x = (wx & 0x1ffffff) | (reg << 25) | (r.getrandbits(2) << 30)
        z = wz & 0xffffff
        flags = r.choice([0x40, 0x40, 0x40, 0xc0, 0x80, 0, r.getrandbits(8)])
        rec = bytearray(fill(r.getrandbits(32), 0x11))
        rec[4:8] = x.to_bytes(4, 'little')
        rec[8:12] = z.to_bytes(4, 'little')
        rec[7] = ((x >> 24) & 0x3f) | (flags & 0xc0)
        recs += rec
        nm = bytearray(fill(r.getrandbits(32), 0x20))
        s = name(r)[:27]
        nm[4:4 + len(s) + 1] = s + b'\0'
        names += nm
    return n, bytes(recs), bytes(names)


def reset():
    """The per-case reset, one call site for both kinds (leakcheck.fresh
    keeps its snapshot per call site)."""
    leakcheck.fresh(e, d)


def suborigins(seed):
    """The sub-maps' origins table (256 word pairs, small): from fill()."""
    b = fill(seed ^ 7, 0x400)
    return [((b[4 * i] | b[4 * i + 1] << 8) % 700, (b[4 * i + 2] | b[4 * i + 3] << 8) % 350) for i in range(256)]


def case(n, r, aim=None):
    reset()
    seed = r.getrandbits(32)
    font = r.choice([4, 4, r.randrange(5)])
    opened[0] = r.choice([1] * 12 + [0])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(TOP - 0x10000, bytes(fill(seed ^ 3, 0x10000)))
    e.write(WORK, bytes(fill(seed ^ 9, 0x10000)))
    k = r.random()
    region = 0 if k < 0.3 else r.choice([0x3e, 0x14]) if k < 0.45 else r.choice(REGIONS + [r.getrandbits(8)] * 3)
    if aim == 'blink':
        region = 0
    if aim == 'pick':
        # odd regions (signed bytes, past the table) and the small ones
        region = r.choice([r.choice(ODD), r.choice(ODD), 0x3e, 0x14] + REGIONS[:4])
    fmap = r.choice(FMAPS)
    back, whole, mapp, lbl0 = BACK, WHOLE, FMAP, LBL0
    if aim == 'back':
        back = TOP - r.choice([1, 100, 32000, 63999])
    elif aim == 'map':
        mapp = TOP - r.choice([12, 100, 30000, 51000])
    elif aim == 'whole':
        whole = TOP - r.choice([1, 100, 32000, 63999])
    elif aim == 'labels':
        lbl0 = TOP - r.choice([1, 100, 2000, 3900])
    e.write(BACK, ART['TRAV0I00.IMG'])
    e.write(WHOLE, ART['TRAV0I01.IMG'])
    e.write(FMAP, FM[fmap])
    e.write(MBRD, ART['MBRD00I0.IMG'])
    e.write(LBL0, ART['TRAV01I0.IMG'])
    e.write(LBL1, ART['TRAV01I1.IMG'])
    e.write(STRIP, ART['TRAV0I03.IMG'])
    for i, k in enumerate('ABCD'):
        e.write(BTNS + 0x200 * i, ART['TRAV%sI05.IMG' % k])
    kind = r.choice([0, 0, 0, 0x64, r.getrandbits(8)])
    e.write(DLG, ART['TELE00I0.IMG' if kind == 0x64 else 'TRAV0I04.IMG'])
    clip = r.choice([(0, 0, 320, 200)] * 3 + [(0, 0, 319, 199), (r.randrange(40), r.randrange(40),
                                                                  r.randrange(200, 330), r.randrange(100, 210))])
    screen_setup(r, (0, 0, 320, 200))
    fonts(font)
    nsub = r.choice([0, 1, 1, 2, 3]) if aim == 'pick' else r.choice([0, 0, 1, 2, 3, r.getrandbits(8)])
    subbits = r.getrandbits(8)
    subs = suborigins(seed)
    for i, (x, y) in enumerate(subs):
        e.w16(SUBORIG + 4 * i, x)
        e.w16(SUBORIG + 4 * i + 2, y)
    sub = subs[subbits] if nsub >= 2 else None
    nloc, recs, names = locations(r, region, sub, aim == 'pick')
    e.write(LOCS, bytes(0x11 * 40 + 0x40))
    e.write(NAMES, bytes(0x20 * 40 + 0x40))
    e.write(LOCS, recs)
    e.write(NAMES, names)
    e.write(PLY, fill(seed ^ 5, 0x300))
    e.write(OBJS, bytes(0x200))
    pokes = []

    def poke(sz, a, v):
        pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
    for i, v in enumerate(clip):
        poke(4, 0x142940 + 4 * i, v)
    # the membership tree (the fare's 70308): the player object, a
    # membership under it sometimes
    poke(4, 0x195aa0, OBJS)
    if r.random() < 0.3:
        poke(1, OBJS + 0x100, 0xA)
        poke(1, OBJS + 0x149, r.choice([0x40, 0x41, 0, 0x91]))
        poke(4, OBJS + 0x3f, OBJS + 0x100)
    poke(4, 0x195be8, back)
    poke(4, 0x1aa66c, whole)
    poke(4, 0x1aa668, mapp)
    poke(4, 0x1aa670, MBRD)
    poke(4, 0x1aa65c, lbl0)
    poke(4, 0x1aa660, LBL1)
    poke(4, 0x195b5c, STRIP)
    for i, a in enumerate((0x1aa654, 0x1aa658, 0x1aa64c, 0x1aa650)):
        poke(4, a, BTNS + 0x200 * i)
    poke(4, 0x1aa6a0, DLG)
    poke(4, 0x1aa684, SUBORIG)
    poke(4, 0x195c44, WORK)
    poke(4, 0x195be0, PLY)
    poke(4, 0x196a9c, LOCS)
    poke(4, 0x196a7c, NAMES)
    poke(4, 0x196a28, nloc if aim == 'pick' else r.choice([nloc] * 8 + [0, r.randrange(nloc + 1), 0xffffffff]))
    poke(1, 0x190ce4, region)
    zoomed = 0 if aim == 'blink' else r.choice([0, 0, 0, 0, 1] if aim == 'pick' else [0, 0, 1])
    poke(1, 0x190ce8, zoomed)
    zx, zy = r.choice([(r.randrange(240), r.randrange(120))] * 4 + [(r.getrandbits(16), r.getrandbits(16))])
    if aim == 'zoom':
        zx, zy = r.choice([(r.getrandbits(16), r.getrandbits(16)), (0x7fff, 0x7fff), (r.randrange(240), 0x7000)])
    poke(2, 0x190d64, zx)
    poke(2, 0x190d66, zy)
    poke(1, 0x1aa6a4, nsub)
    poke(1, 0x1aa6a5, subbits)
    dialog = 0 if aim in ('pick', 'blink') else r.choice([0, 1]) if aim == 'buttons' else r.choice([0, 0, 0, 1])
    poke(1, 0x190ce5, dialog)
    poke(1, 0x1aa6a6, kind)
    poke(2, 0x178a0e, r.getrandbits(6) if r.random() < 0.8 else r.getrandbits(16))
    poke(4, PLY + 0x85, r.choice([0, 1, 1234, r.getrandbits(32)]))
    poke(4, PLY + 0x78, r.choice([0, 0, 7]))
    poke(4, 0x1aa680, r.choice([0, 59, 1439, 1440, r.randrange(20000), r.getrandbits(32)]))
    poke(4, 0x1aa674, r.choice([0, 0, 3, 30, r.randrange(200)]))
    poke(1, 0x1788e3, 0xff if aim == 'pick' else r.choice([0xff, 0xff, r.getrandbits(8), 0]))
    poke(1, 0x195ae8, r.choice([0, 8]) if aim == 'pick' else r.choice([0, 0, 8, r.getrandbits(8)]))
    poke(4, 0x1889bd, r.choice([r.randrange(max(nloc, 1)), 0, 0xffffffff]))
    poke(4, 0x1aa664, r.choice(STRINGS + [NAMES + 0x20 * 40 + 8]))
    ticks = r.getrandbits(32) | (8 if aim == 'blink' else 0)
    poke(4, 0x46c, ticks)
    poke(4, 0x190cac, ticks - r.randrange(0x33) if aim == 'blink' else
         r.choice([ticks - r.randrange(0x40), ticks - 0x32, ticks - 0x33, r.getrandbits(32)]))
    poke(4, 0x1aa688, r.randrange(-10, 330) if aim == 'blink' else
         r.choice([0xffffffff, 0xffffffff, r.randrange(-10, 330), r.getrandbits(32)]))
    poke(4, 0x1aa68c, r.choice([r.randrange(-10, 210), r.getrandbits(32)]))
    poke(4, 0x1aa694, 0 if aim == 'pick' else
         r.choice([0] * 9 + [ticks - 1, ticks, ticks + 1 - 2 * r.randrange(2), r.getrandbits(32)]))
    poke(1, 0x196271, r.choice([0, 1, 1, r.getrandbits(8)]))
    whole_colours = ART['TRAV0I01.IMG']
    poke(1, 0x196268, (r.choice([whole_colours[-1], r.choice(whole_colours)]) - 0x80) & 0xff if aim == 'blink' else
         r.choice([r.randrange(0x40), r.getrandbits(8), (whole_colours[-1] - 0x80) & 0xff]))
    poke(1, 0x196274, r.choice([0x13] * 8 + [0, 8]))
    poke(1, 0x190ce7, r.choice([0, 0, 0, 1]))
    poke(1, 0x142324, r.choice([0] * 15 + [1]))
    for code in (0x1c, 0x21):
        poke(1, KEYS + code, r.choice([0, 0, 1]))
        poke(1, LATCH + code, r.choice([0, 0, 1]))
    poke(1, 0x12ac00, r.choice([0, 1, 1]))
    poke(1, 0x196279, r.choice([0, 0, 0, 1]))
    # the mouse: anywhere, on a button, or on a location's pixel
    k = r.random()
    if aim == 'pick':
        k = 0.3
    elif aim == 'buttons':
        k = 0.5
    if k < 0.2 and region == 0:
        # on the whole map, a pixel of a colour at a region range's edge
        mx, my = r.choice(EDGE_PIXELS[r.choice(sorted(EDGE_PIXELS))])
    elif k < 0.4 and nloc:
        i = r.randrange(nloc)
        rec = recs[0x11 * i:0x11 * i + 0x11]
        x = int.from_bytes(rec[4:8], 'little') & 0x1ffffff
        z = int.from_bytes(rec[8:12], 'little') & 0xffffff
        ox, oy = sub if sub is not None and nsub >= 2 else origin_of(region)
        ox = ox - 0x10000 if ox & 0x8000 else ox
        oy = oy - 0x10000 if oy & 0x8000 else oy
        # the pixel, signed (a place left of or above the map's corner
        # sits at a huge unsigned one: the mouse goes where a signed
        # shift would put it)
        px = (x - (ox << 15)) >> 15
        pz = (-(z - ((0x1f3 - oy) << 15))) >> 15
        mx, my = px + r.randrange(-1, 2), pz + 0xc + r.randrange(-1, 2)
        if region in (0x3e, 0x14):
            # one row off the place (a distance of 1, just within the pick)
            j = r.choice([-1, -1, 0, 1]) if aim == 'pick' else 0
            mx, my = (px - 2) * 4 + r.randrange(4), (pz - 2 + j) * 4 + 0xc + r.randrange(4)
        elif zoomed:
            sx = zx - 0x10000 if zx & 0x8000 else zx
            sy = zy - 0x10000 if zy & 0x8000 else zy
            mx, my = (px - sx) * 4 + r.randrange(4), (pz - sy) * 4 + 0xc + r.randrange(4)
    elif k < 0.65:
        t, c = r.choice([(BUTTONS, 7), (DBUTTONS, 10)] + [(DBUTTONS, 10) if dialog else (BUTTONS, 7)] * 2)
        b = t + 12 * r.randrange(c)
        if r.random() < 0.3:
            b = BUTTONS   # the find button (9C73D)
        if aim == 'buttons' and r.random() < 0.5:
            b = t + 12 * (c - 1)   # the table's last
        x0, y0, x1, y1 = [e.u16(b + 2 * j) for j in range(4)]
        mx = r.choice([r.randrange(min(x0, x1), max(x0, x1) + 1), x0, x1, x0 + 1, x1 - 1])
        my = r.choice([r.randrange(min(y0, y1), max(y0, y1) + 1), y0, y1, y0 + 1, y1 - 1])
    else:
        mx, my = r.randrange(-5, 325), r.choice([r.randrange(-5, 205), 0xab, 0xac, 0xad])
    poke(2, 0x12ac04, mx)
    poke(2, 0x12ac06, my)
    # the typed name: a location's (whole, with or without "the ", a
    # prefix, other case) or anything
    if nloc and r.random() < 0.7:
        nm = names[0x20 * r.randrange(nloc) + 4:]
        nm = nm[:nm.index(b'\0')]
        nm = r.choice([nm, nm[4:] if nm.startswith(b'the ') else b'the ' + nm, nm[:r.randrange(1, len(nm) + 1)],
                       nm.upper()])
    else:
        nm = r.choice([b'', name(r)])
    nm = nm[:31]
    typed = r.choice([nm] * 3 + [b'the ' + nm[:27], b'The ' + nm[:27], b'the' + nm[:28], b'thex' + nm[:27]])
    # the input field leaves the buffer as it was (its 0) or types a name
    answer[0] = r.choice([None, typed[:31], typed[:31], typed[:31]])
    # junk after the name (the prompt's copy runs a few bytes past it)
    e.write(0x190fe4, bytes(fill(seed ^ 11, 0x40)))
    e.write(0x190fe4, nm + b'\0')
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    calls.clear()
    try:
        e.call(0x9ac43, budget=40_000_000)
        result = 'ok'
    except emu.Bound:
        result = 'bound'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(0x153000, 8)), fnv(e.read(WORK, 0x10000)),
           fnv(e.read(0x142928, 8)), fnv(e.read(0x12ac00, 8))]
    print('map %d %x %x %s %s | %s | %s | %s | %s | %s | %s | %s' % (
        n, seed, font, fmap, aim or '-', ' '.join('%x:%x:%x' % p for p in pokes), recs.hex() or '-',
        names.hex() or '-', nm.hex() + ':' + ('-' if answer[0] is None else answer[0].hex()), ' ; '.join(calls) or '-',
        result,
        ' '.join('%08x' % v for v in dig)), flush=True)


def line(n, r):
    reset()
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    clip = r.choice([(0, 0, 320, 200), (0, 0, 319, 199),
                     (r.randrange(-10, 100), r.randrange(-10, 80), r.randrange(100, 330), r.randrange(80, 210))])
    screen_setup(r, clip)
    # the reciprocal table 147980 (and 148980 after it) as XnGine's init
    # leaves them (spans::reciprocals)
    a16, a32 = bytearray(0x1000), bytearray(0x1000)
    for i in range(0x400):
        x, y = (0, 0) if i == 0x3FF else (0xFFFF // max(i, 1), 0xFFFFFFFF // max(i, 1))
        a16[4 * i:4 * i + 4] = x.to_bytes(4, 'little')
        a32[4 * i:4 * i + 4] = y.to_bytes(4, 'little')
    e.write(0x147980, bytes(a16))
    e.write(0x148980, bytes(a32))
    left, top, right, bottom = clip

    def c(lo, hi, edges):
        k = r.random()
        if k < 0.3:
            return r.choice(edges) + r.choice([-1, 0, 0, 1])
        return r.choice([r.randrange(lo, hi), r.randrange(lo, hi), r.randrange(-400, 700), r.randrange(-3000, 3000)])
    x0, y0 = c(-20, 340, (left, right, 0)), c(-20, 220, (top, bottom, 0))
    x1, y1 = c(-20, 340, (left, right, 0)), c(-20, 220, (top, bottom, 0))
    k = r.random()
    if k < 0.15:
        x1 = x0
    elif k < 0.3:
        y1 = y0
    elif k < 0.4:
        y1 = y0 + r.choice([1, -1]) * abs(x1 - x0)
    colour = r.getrandbits(8)
    e.w32(0x142928, x0 & 0xFFFFFFFF)
    e.w32(0x14292c, y0 & 0xFFFFFFFF)
    e.w8(0x12b508, colour)
    try:
        e.call(0x1532b4, eax=x1 & 0xFFFFFFFF, edx=y1 & 0xFFFFFFFF, budget=5_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x153000, 8)),
           fnv(e.read(0x142928, 8))]
    print('line %d %x | %x %x %x %x %x %x %x %x %x | %s | %s' % (
        n, seed, x0 & 0xFFFFFFFF, y0 & 0xFFFFFFFF, x1 & 0xFFFFFFFF, y1 & 0xFFFFFFFF,
        *(v & 0xFFFFFFFF for v in clip), colour, result, ' '.join('%08x' % v for v in dig)), flush=True)


r = random.Random(seed0)
for n in range(count):
    case(n, r)
# aimed cases, their own stream
ra = random.Random(seed0 * 7919 + 1)
for n in range(count, count + count // 2):
    case(n, ra, ra.choice(['back', 'map', 'whole', 'labels', 'zoom'] + ['pick'] * 4 + ['buttons'] * 2 + ['blink'] * 2))
rl = random.Random(seed0 * 104729 + 3)
for n in range(count):
    line(n, rl)
