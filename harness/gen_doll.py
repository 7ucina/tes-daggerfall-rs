"""The paper doll 58E15 drawn whole on a booted machine (tests/doll.rs):
gen_doll.py FALL.EXE GAME_DIR [seed] [count].

Each case: a random player (race 0..10 - 8 a vampire, 9/10 a werebeast -,
sex bit, face, vampire's race, body letter word [195BF8]), equipment
slots 0Ch..1Ah holding items of kinds 6, 0Ch, 2, 3 or others (hoods and
cloaks' backs, kind 1Ah/6 for the sprite), the screen, background buffer,
work buffer, click mask, face buffer and doll buffer random, a shade
table, and one item picture (135D00's answer, plain rows). The game's
files: 6CB53 is answered with the named file from ARENA2 (or random
bytes where there's none) in slot k of FILES; A0024 (free), 135D00 /
135E39 (the texture cache: a miss where (archive ^ record) & 3 is 0,
retried after 135E39) and 4D195 are logged. Everything else runs for
real: the name sprintf/strcpy, memset/memcpy/memmove, the copies 144F68 /
144FB4, the read-back 144E84, the item drawer CD291, the mask CD262 and
the sprite C0700.

Line: doll n seed x y esp | writes | calls | result | digests.
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_ESP  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, BACK, WORK, MASK = 0x1E00000, 0x1E10000, 0x1E20000, 0x1E40000
FACEB, DOLLB, SHADE, RECBUF = 0x1E48000, 0x1E68000, 0x1E70000, 0x1E80000
FILES, PLAYER, BFLAG, ITEMS = 0x1E90000, 0x1F00000, 0x1F00800, 0x1F10000
SLOT = 0x20000

calls = []
esp = [0]
loads = [0]


def load(m):
    a = m.reg('eax')
    raw = m.read(a, 0x40)
    name = raw[:raw.index(0)].decode('latin-1') if 0 in raw else raw.decode('latin-1')
    k = loads[0]
    loads[0] += 1
    at = FILES + k * SLOT
    path = os.path.join(ARENA2, name.upper())
    m.write(at, bytes(SLOT))
    if os.path.exists(path):
        data = open(path, 'rb').read()[:SLOT - 0x10]
        tag = name.upper()
    else:
        data = bytes(fill(case_seed[0] ^ (100 + k), 0x1000))
        tag = '-'
    m.write(at, data)
    calls.append('6cb53 %s %x' % (tag, m.reg('edx')))
    m.set_reg('eax', at)


case_seed = [0]
e.stub(0x6cb53, load)
e.record(0xa0024, 'a0024', calls, regs=('eax', 'ebx'))
e.record(0x135d00, '135d00', calls, regs=('eax', 'edx', 'ebx'),
         ret=lambda: 0 if (e.reg('eax') ^ e.reg('edx')) & 3 == 0
         and not (calls and calls[-1].startswith('135e39')) else RECBUF)
e.record(0x135e39, '135e39', calls, regs=())
e.record(0x4d195, '4d195', calls, regs=('eax',))
e.uc.hook_add(UC_HOOK_CODE, lambda uc, a, s, u: esp.__setitem__(0, uc.reg_read(UC_X86_REG_ESP)),
              begin=0x58e15, end=0x58e15)


def pixels(seed, n):
    """Picture bytes: about a fifth clear, a few FFh (tests/doll.rs twin)."""
    return bytes(0 if b < 0x30 else 0xFF if b > 0xF0 else b for b in fill(seed, n))


REGIONS = [(SCREEN, 0x10000), (BACK, 0x10000), (WORK, 0x18000), (MASK - 0x2000, 0x8400),
           (FACEB, 0x11000), (DOLLB, 0x6200), (SHADE, 0x10000), (PLAYER, 0x300), (BFLAG, 4),
           (ITEMS, 0x1000)]


def case(n, aim):
    del calls[:]
    loads[0] = 0
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    case_seed[0] = seed
    # the whole working area starts clear: CD291's unclipped rows and its
    # FFh pixels (the background at the same offset) reach between the
    # regions, and the picture's record is only partly written
    e.write(0x1E00000, bytes(0x200000))
    for i, (a, size) in enumerate(REGIONS):
        e.write(a, bytes(fill(seed ^ (i + 1), size)))
    # the faults' top of memory, which the per-case restore leaves
    e.write(0x1ff0000, bytes(fill(seed ^ 0x7f7f, 0x10000)))
    # 135D00's record: only its header and rows are written below
    e.write(RECBUF, bytes(0x10000))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    w(0x143550, 4, SCREEN)
    w(0x147954, 4, BACK)
    w(0x195c44, 4, WORK)
    w(0x195b74, 4, MASK)
    w(0x195b78, 4, FACEB)
    w(0x195b64, 4, DOLLB)
    w(0x1aa600, 4, SHADE + r.choice([0, 0, 0, r.randrange(1, 0x100)]))
    w(0x195be0, 4, PLAYER)
    w(0x195bf8, 4, BFLAG)
    w(0x195aa0, 4, r.getrandbits(32))
    w(0x1940d8, 1, r.getrandbits(8) | (8 if r.random() < 0.95 else 0))
    race = r.choice([0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
    w(PLAYER + 0x43, 1, race)
    w(PLAYER + 0x40, 2, r.getrandbits(16))
    w(PLAYER + 0x80, 1, r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, r.randrange(0, 20)]))
    w(PLAYER + 0x1f2, 1, r.randrange(0, 8))
    w(BFLAG, 2, r.getrandbits(16))
    nitems = 0
    for s in range(0xc, 0x1b):
        if r.random() < 0.45:
            w(PLAYER + 0x16f + 4 * s, 4, 0)
            continue
        item = ITEMS + nitems * 0x100
        nitems += 1
        w(PLAYER + 0x16f + 4 * s, 4, item)
        b = item + 0x47
        kind = r.choice([6, 6, 0xc, 0xc, 2, 3, 3, r.getrandbits(16)])
        w(b + 0x20, 2, kind)
        sub = (r.choice([0xd, 0xe, r.getrandbits(16)]) if kind == 6 else
               r.choice([9, 0xa, r.getrandbits(16)]) if kind == 0xc else r.getrandbits(16))
        w(b + 0x22, 2, sub)
        arch = r.choice([0x1b0, 0x1b1, r.randrange(0, 0x200)])
        w(b + 0x32, 2, (arch << 7) | r.randrange(0, 0x80))
        w(b + 0x42, 1, r.choice([0, 1, 5, 0x80, 0xff, r.getrandbits(8)]))
        if r.random() < 0.15:
            w(b + 0x43, 2, 0x1a)
            w(b + 0x45, 2, r.choice([6, 6, r.getrandbits(16)]))
        w(b + 0x2a, 2, r.getrandbits(16))
    # the picture 135D00 answers: plain rows from the row table at
    # hdr + 20h (offsets from 1Ch before it), pixels at hdr + 400h
    hdr = RECBUF + 0x100
    w(RECBUF + 0xc, 4, hdr)
    pw, ph = r.choice([3, 4, 8, 16, 24, r.randrange(1, 64)]), r.choice([3, 4, 8, 16, r.randrange(1, 64)])
    w(hdr, 2, r.choice([0xc0, 0xc1, 0xbf, 0x100, r.randrange(0xb0, 0x140)]))
    w(hdr + 2, 2, r.choice([0, 1, 2, r.randrange(1, 0x90)]))
    w(hdr + 4, 2, pw)
    w(hdr + 6, 2, ph)
    w(hdr + 8, 2, r.choice([0, 0, 0x8000, r.getrandbits(16) & ~8]))
    w(hdr + 0xe, 4, 0x20)
    data = hdr + 0x20
    for k in range(ph):
        w(data + 4 * k, 4, hdr + 0x400 + k * pw - (data - 0x1c))
    e.write(hdr + 0x400, pixels(seed ^ 0x77, pw * ph))
    # faults: the doll's buffer at the top of memory (the read-back), the
    # click mask there (CD262), a picture row far below the screen (CD291's
    # unclipped rows), a face walk off the end of memory
    k = r.random()
    if k < 0.05:
        w(0x195b64, 4, 0x1fff000 + r.randrange(0, 0xf00))
    elif k < 0.10:
        w(0x195b74, 4, 0x1ffd000 + r.randrange(0, 0x2000))
    elif k < 0.15:
        w(hdr + 2, 2, r.choice([0x8000, 0x7fff, r.getrandbits(16)]))
    elif k < 0.18:
        w(PLAYER + 0x80, 1, 0xff)
    x = r.choice([0, 1, 2, 3, r.randrange(0, 40)])
    y = r.choice([0, 1, 2, r.randrange(0, 10)])
    try:
        e.call(0x58e15, eax=x, edx=y)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(a, size)) for a, size in REGIONS]
    dig.append(fnv(e.read(0x170000, 0x40000)))
    if esp[0]:
        dig.append(fnv(e.read(esp[0] - 4 - 0xa8, 0x6b)))
    print('doll %d %x %x %x %x | %s | %s | %s | %s' % (
        n, seed, x, y, esp[0], ' '.join(writes), ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, 0)
