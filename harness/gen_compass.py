"""The compass 5DB95 (src/compass.rs, tests/compass.rs): main's loop's
(EAX 0: the view the whole screen) and the automap's (EAX 1), on a
filled screen, with the box picture, the strip, the player, a quest's
target and XnGine's camera heading set.

Usage: gen_compass.py FALL.EXE [seed] [n]

Lines:
  EAX | pokes | result | screen dgroup
- pokes: `addr:size:value` (hex) written in order after the reset.
- result: ok or fault.
- screen: FNV-1a of SCR..SCR+10000h; dgroup: of 170000..1B6000 (the
  checked memcpy's notes among it).

Each case starts from leakcheck.fresh (common::fresh_case) with the top
2000h bytes of memory cleared (a strip based near the top); the screen is
written with fill(1), the box's pixels BOX+0Ch.. with fill(2) and the
strip with fill(3)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 1200
TOP = emu.MEM_TOP
SCR, BOX, STRIP, OBJ = 0x300000, 0x310000, 0x320000, 0x330000
SCR_BYTES, BOX_BYTES, STRIP_BYTES = bytes(fill(1, 0x10000)), bytes(fill(2, 0x4000)), bytes(fill(3, 0x2000))
SETTINGS_WORD = 0x330200


def coord():
    k = r.random()
    if k < 0.6:
        return r.randrange(0, 0x800000)
    if k < 0.8:
        return r.randrange(-0x2000, 0x2000) & 0xFFFFFFFF
    return r.getrandbits(32)


def case(p):
    eax = 0 if r.random() < 0.75 else r.choice([1, 1, 2, 0x80000000])
    p.append((0x195BF8, 4, SETTINGS_WORD))
    p.append((SETTINGS_WORD, 2, r.choice([1, 1, 1, 3, 0, 0xFFFF, 2])))
    p.append((0x196274, 1, 0 if r.random() < 0.85 else r.randrange(1, 0x100)))
    # the box: the game's (at the screen's bottom right) or anywhere
    if r.random() < 0.7:
        x, y, w, h = r.choice([(0xF4, 0xB0, 0x4C, 0x18), (0xFA, 0xB6, 0x46, 0x12)])
    else:
        x, y = r.randrange(-0x40, 0x180) & 0xFFFF, r.randrange(-0x40, 0xD0) & 0xFFFF
        w, h = r.randrange(0, 0x60), r.randrange(0, 0x30)
    p.append((0x195D9C, 4, BOX))
    for i, v in enumerate((x, y, w, h)):
        p.append((BOX + 2 * i, 2, v))
    strip = STRIP + r.randrange(0, 0x80)
    if r.random() < 0.04:
        strip = TOP - r.randrange(0, 0x1200)
    p.append((0x195D88, 4, strip))
    scr = SCR + r.choice([0, 0, r.randrange(0, 0x100)])
    k = r.random()
    if k < 0.04:
        scr = TOP - r.randrange(0x9000, 0x10000)
    elif k < 0.07:   # the quest's marker across the top of memory
        scr = TOP - 0xE21D - r.randrange(-2, 0x283)
    p.append((0x143550, 4, scr))
    # the memory checker on: it notes the copies' value
    p.append((0x188AAD, 1, 1 if r.random() < 0.2 else 0))
    pl = OBJ
    p.append((0x195AA4, 4, pl))
    p.append((pl + 3, 2, r.choice([r.randrange(0, 0x800), r.getrandbits(16)])))
    p.append((pl + 7, 4, coord()))
    p.append((pl + 0xF, 4, coord()))
    if r.random() < 0.7:
        t = OBJ + 0x100
        p.append((0x195A7C, 4, t))
        p.append((t + 7, 4, coord()))
        p.append((t + 0xF, 4, coord()))
    else:
        p.append((0x195A7C, 4, 0))
    p.append((0xC23BC, 4, r.choice([r.randrange(0, 0x800), r.getrandbits(32)])))
    return eax


for n in range(N):
    leakcheck.fresh(e)
    # a strip based near the top of memory reads what's there: cleared
    e.write(TOP - 0x2000, bytes(0x2000))
    e.write(SCR, SCR_BYTES)
    e.write(BOX + 0xC, BOX_BYTES)
    e.write(STRIP, STRIP_BYTES)
    p = []
    eax = case(p)
    for a, size, v in p:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    try:
        e.call(0x5DB95, eax=eax)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('%x | %s | %s | %08x %08x' % (
        eax, ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in p),
        res, fnv(e.read(SCR, 0x10000)), fnv(e.read(0x170000, 0x46000))), flush=True)
