"""What a journey would leave behind, 3C6F1 with its walk routine 3C610
(src/leftbehind.rs, tests/leftbehind.rs), on a booted machine (Z.CFG):
gen_leftbehind.py FALL.EXE GAME_DIR [seed] [count].

Each case: the world's list [195AA0] (+3Fh) of up to 12 objects, 100h
apart from WROOT (some with a child list), each an item (kind 0Bh) or
not, its +15h flags, its block's first byte (under 64h, 64h..7Fh, 80h
and up) and word +1Dh; the work buffer [195C44] filled (one case in ten near the top of
memory, TOP - 10000h filled with seed + 3); TEXT.RSC opened
into [195D78] and [195D6C]; a font of known widths current. 3D412 runs
for real on TEXT.RSC; the quest symbols 2CE9E answer "Tom", the
building's keeper 342E3 0, the fatal box recorded.

Line: leftbehind n seed | pokes (addr:hex, after the fills of WORK
(seed) and the objects (seed + 1)) | calls | result (ok EAX, fault, bound, exit)
| [195B84] [1962A2] [1962A7] | digests: WORK (10000h), the objects,
DGROUP (170000..1B6000 but the C runtime's start-up stack 1B53D8..1B5520,
residue the two sides leave differently), the heap arena.
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
bound.text(e)   # 3D412's endless scan and the expander's frame buffer (text.rs)
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600

WORK, WROOT, QSTR, FONT, NAME = 0x280000, 0x3A0000, 0x3F0200, 0x350000, 0x3F0000
WORKN, OBJN = 0x10000, 0x1000
calls = []


def symbol(m):
    calls.append('Q %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
    m.set_reg('eax', QSTR)


def keeper(m):
    calls.append('B %x' % m.reg('eax'))
    m.set_reg('eax', 0)


e.stub(0x2CE9E, symbol)
e.stub(0x342E3, keeper)
e.fatal_box('E', calls)
# a font of known widths, as gen_rumour's
e.w32(0x12DA74, FONT + 0x100)
for i in range(-0x21, 0xDF):
    e.w16(FONT + 0x100 + 6 + 4 * i, (i * 7) % 11 + 1)
snap = dos.Snapshot(e, d)


def w16(v):
    return struct.pack('<H', v & 0xFFFF)


def w32(v):
    return struct.pack('<I', v & 0xFFFFFFFF)


r = random.Random(seed0)
for n in range(count):
    snap.restore()
    leakcheck.case(e)
    calls.clear()
    seed = r.getrandbits(32)
    e.write(WORK, fill(seed, WORKN))
    e.write(WROOT, fill(seed + 1, OBJN))
    e.write(QSTR, b'Tom\0')
    e.write(NAME, b'ARENA2\\TEXT.RSC\0')
    fd = e.call(0x9dc59, stack=[NAME, 0x200, 0])
    e.w32(0x195D78, fd)
    e.w32(0x195D6C, fd)
    e.w32(0x195AA0, WROOT)
    # mostly the work buffer at WORK; one case in ten near the top of
    # memory (its codes or its text run off it)
    e.write(emu.MEM_TOP - 0x10000, fill(seed + 3, 0x10000))
    work = WORK if r.random() < 0.9 else emu.MEM_TOP - r.choice([0xEA60, 0xEA62, 0xD6D8 + 0x20, 0xEA60 + 3])
    pokes = [(0x195C44, w32(work)), (0x195B84, w32(r.getrandbits(32))), (0x1962A2, bytes([r.getrandbits(8)])),
             (0x1962A7, bytes([r.getrandbits(8)]))]
    # the objects: a list of up to 10 from WROOT + 100h, some with a child
    # list of up to 3 further on
    objs = [WROOT + 0x100 * (k + 1) for k in range(14)]
    top = r.choice([0, 1, 2, 4, 6, 8, 10])
    kids = {}
    pool = objs[top:]
    for o in objs[:top]:
        if pool and r.random() < 0.25:
            c = r.randrange(1, min(3, len(pool)) + 1)
            kids[o], pool = pool[:c], pool[c:]
    order = objs[:top] + [c for v in kids.values() for c in v]

    def chain(lst):
        for a_, b_ in zip(lst, lst[1:] + [0]):
            pokes.append((a_ + 0x37, w32(b_)))

    chain(objs[:top])
    for v in kids.values():
        chain(v)
    pokes.append((WROOT + 0x3F, w32(objs[0] if top else 0)))
    for o in order:
        kind = 0xB if r.random() < 0.8 else r.choice([0x2, 0x8, 0x12])
        k = r.choice([r.randrange(0x64), r.randrange(0x64), 0x63, 0, r.randrange(0x64, 0x80), 0x80, r.randrange(0x80, 0x100)])
        flags = r.choice([0x8000, 0x8000, 0, r.getrandbits(16)])
        word = r.choice([0, 1, r.getrandbits(16)])
        pokes += [(o, bytes([kind])), (o + 0x15, w16(flags)), (o + 0x3F, w32(kids[o][0] if o in kids else 0)),
                  (o + 0x47, bytes([k])), (o + 0x47 + 0x1D, w16(word))]
    for a_, b_ in pokes:
        e.write(a_, b_)
    e.exited = None
    try:
        res = 'ok %x' % e.call(0x3C6F1, budget=100_000_000)
    except emu.Bound:
        res = 'bound'
    except emu.GameExit as x:
        res = 'exit %d' % x.args[0]
    except emu.Fault:
        res = 'fault'
    top_ = getattr(d, 'arena', 0x1000000)
    print('leftbehind %d %x | %s | %s | %s | %x %x %x | %08x %08x %08x %08x' % (
        n, seed, ' '.join('%x:%s' % (a_, b_.hex()) for a_, b_ in pokes), ','.join(calls) or '-', res,
        e.u32(0x195B84), e.u8(0x1962A2), e.u8(0x1962A7),
        fnv(e.read(WORK, WORKN)), fnv(e.read(WROOT, OBJN)), fnv(e.read(0x170000, 0x453D8) + e.read(0x1B5520, 0xAE0)),
        fnv(e.read(0x1000000, top_ - 0x1000000))))
