"""The character sheet's whole screen: its frame 3B59E drawn for real on a
booted machine (src/charsheet.rs, tests/charsheet.rs): gen_charsheet.py
FALL.EXE GAME_DIR [seed] [count].

Each case: a player as gen_doll builds one (race, sex, face, body word,
worn items in slots 0Ch..1Ah, the doll's buffers random) plus the sheet's
values: a name, the class record [195BEC] (its name at +1Ch), the level,
health, fatigue, the eight attributes and their maxima, the bonus
[195A08], the points mode ([1940D9] bit 4: the attributes as they are
being raised, the points left [190D64] on the picture CUST09I0.IMG at
[190D6A]), and the player object's children (gold, letters of credit and
other things the wealth 7F349 and the weight 4A3EC walk). The game's art:
the background INFO00I0.IMG ([195BE8], drawn by CB552 through the shade
table at [136915] + 1400h), the fonts, and the doll's files, which 6CB53
answers from ARENA2 into slots as gen_doll does. 3B1F3 (open) is stubbed
to 1; no key and no button (the close 3B436 and the buttons are not
reached); A0024, 135D00 / 135E39 and 4D195 are logged as gen_doll logs
them. CB552, the doll 58E15, the font 12DB50, the texts 3B6CF and 3C81C
run for real.

Then 120 cases of a skill button's list 3BDB0 (their own stream): the
class's skills (hand-to-hand often), the first and the six flag; its rows
3C010 / 3C3A8 run for real, the sheet is drawn again under it, CDD81
and the message box 3EC2A are logged.

Line: charsheet n seed esp op first six | writes (addr:size:value) | name | calls |
result | digests: the screen, DGROUP, the colours, the heap, the doll's
buffer, the background buffer, the click mask, the skill list's buffer
(work + D6D8h). (Not the doll's stack
copy, as gen_doll digests it: the texts' calls after the doll reuse
that stack.) 40 aimed cases follow (their own stream): the background,
the shading table, the class record or the points picture at the top of
memory (faults), or background bytes 0Eh..10h poked in.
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
count = int(sys.argv[4]) if len(sys.argv) > 4 else 400
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, BACK, WORK, MASK = 0x1E00000, 0x1E10000, 0x1E20000, 0x1E40000
FACEB, DOLLB, SHADE, RECBUF = 0x1E48000, 0x1E68000, 0x1E70000, 0x1E80000
FILES, PLAYER, BFLAG, ITEMS = 0x1E90000, 0x1F00000, 0x1F00800, 0x1F10000
INFO, SHEETSHADE, CUST, CLASS, POBJ, FONTBASE = 0x1F20000, 0x1F30000, 0x1F38000, 0x1F40000, 0x1F41000, 0x1F50000
SLOT = 0x20000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
BACKGROUND = open(os.path.join(ARENA2, 'INFO00I0.IMG'), 'rb').read()
POINTS = open(os.path.join(ARENA2, 'CUST09I0.IMG'), 'rb').read()

calls = []
esp = [0]
loads = [0]
case_seed = [0]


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


e.record(0x3b1f3, '3b1f3', calls, regs=('eax',), ret=lambda: 1)
e.record(0xcdd81, 'cdd81', calls, regs=('eax',))
e.record(0x3ec2a, '3ec2a', calls, regs=('eax', 'edx'))
e.stub(0x6cb53, load)
e.record(0xa0024, 'a0024', calls, regs=('eax', 'ebx'))
e.record(0x135d00, '135d00', calls, regs=('eax', 'edx', 'ebx'),
         ret=lambda: 0 if (e.reg('eax') ^ e.reg('edx')) & 3 == 0
         and not (calls and calls[-1].startswith('135e39')) else RECBUF)
e.record(0x135e39, '135e39', calls, regs=())
e.record(0x4d195, '4d195', calls, regs=('eax',))
e.fatal_box('E', calls)
e.uc.hook_add(UC_HOOK_CODE, lambda uc, a, s, u: esp.__setitem__(0, uc.reg_read(UC_X86_REG_ESP)),
              begin=0x58e15, end=0x58e15)


def pixels(seed, n):
    """Picture bytes: about a fifth clear, a few FFh (tests/doll.rs twin)."""
    return bytes(0 if b < 0x30 else 0xFF if b > 0xF0 else b for b in fill(seed, n))


REGIONS = [(SCREEN, 0x10000), (BACK, 0x10000), (WORK, 0x18000), (MASK - 0x2000, 0x8400),
           (FACEB, 0x11000), (DOLLB, 0x6200), (SHADE, 0x10000), (PLAYER, 0x300), (BFLAG, 4),
           (ITEMS, 0x1000), (SHEETSHADE, 0x2000), (CLASS, 0x100), (POBJ, 0x1000)]


def case(n, aim=False, skills=False, op=None):
    op = op or ('skills' if skills else 'frame')
    del calls[:]
    loads[0] = 0
    esp[0] = 0
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    case_seed[0] = seed
    e.write(0x1E00000, bytes(0x200000))
    for i, (a, size) in enumerate(REGIONS):
        e.write(a, bytes(fill(seed ^ (i + 1), size)))
    e.write(RECBUF, bytes(0x10000))
    e.write(INFO, BACKGROUND)
    e.write(CUST, POINTS)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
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
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=0)
    # the doll's world (gen_doll.case)
    w(0x143550, 4, SCREEN)
    w(0x147954, 4, BACK)
    w(0x195c44, 4, WORK)
    w(0x195b74, 4, MASK)
    w(0x195b78, 4, FACEB)
    w(0x195b64, 4, DOLLB)
    w(0x1aa600, 4, SHADE)
    w(0x195be0, 4, PLAYER)
    w(0x195bf8, 4, BFLAG)
    w(0x1940d8, 1, r.getrandbits(8) | (8 if r.random() < 0.95 else 0))
    race = r.choice([0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
    w(PLAYER + 0x43, 1, race)
    w(PLAYER + 0x40, 2, r.getrandbits(16))
    w(PLAYER + 0x80, 1, r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9]))
    w(PLAYER + 0x1f2, 1, r.randrange(0, 8))
    w(BFLAG, 2, r.getrandbits(16))
    for s in range(0xc):
        w(PLAYER + 0x16f + 4 * s, 4, 0)
    nitems = 0
    for s in range(0xc, 0x1b):
        if r.random() < 0.55:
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
        w(b + 0x2a, 2, r.getrandbits(16))
    hdr = RECBUF + 0x100
    w(RECBUF + 0xc, 4, hdr)
    pw, ph = r.choice([3, 4, 8, 16, 24, r.randrange(1, 64)]), r.choice([3, 4, 8, 16, r.randrange(1, 64)])
    w(hdr, 2, r.choice([0xc0, 0xc1, 0x100, r.randrange(0xb0, 0x140)]))
    w(hdr + 2, 2, r.choice([0, 1, 2, r.randrange(1, 0x90)]))
    w(hdr + 4, 2, pw)
    w(hdr + 6, 2, ph)
    w(hdr + 8, 2, r.choice([0, 0, 0x8000, r.getrandbits(16) & ~8]))
    w(hdr + 0xe, 4, 0x20)
    data = hdr + 0x20
    for k in range(ph):
        w(data + 4 * k, 4, hdr + 0x400 + k * pw - (data - 0x1c))
    e.write(hdr + 0x400, pixels(seed ^ 0x77, pw * ph))
    # the sheet
    w(0x195be8, 4, INFO)
    w(0x136915, 4, SHEETSHADE)
    w(0x195b5c, 4, CUST)
    w(0x195bec, 4, CLASS)
    w(0x195aa0, 4, POBJ)
    name = bytes(r.randrange(0x20, 0x7f) for _ in range(r.choice([1, 5, 10, 16, r.randrange(25)])))
    e.write(PLAYER, name + b'\0')
    cname = bytes(r.randrange(0x20, 0x7f) for _ in range(r.choice([4, 8, 12, r.randrange(20)])))
    e.write(CLASS + 0x1c, cname + b'\0')
    w(PLAYER + 0x81, 1, r.choice([1, 2, 9, 10, 25, 99, r.getrandbits(8)]))
    w(PLAYER + 0x7c, 2, r.choice([1, 50, 100, r.randrange(1000), r.getrandbits(16)]))
    w(PLAYER + 0x7e, 2, r.choice([1, 50, 100, r.randrange(1000), r.getrandbits(16)]))
    w(PLAYER + 0x9b, 2, r.getrandbits(16))
    points = r.random() < 0.3
    for i in range(8):
        mx = r.choice([r.randrange(20, 100), r.randrange(20, 100), 100, r.getrandbits(16)])
        w(PLAYER + 0x30 + 2 * i, 2, mx)
        w(PLAYER + 0x20 + 2 * i, 2, r.choice([mx, mx, mx - 1, mx + 1, r.randrange(20, 100), r.getrandbits(16)]))
    w(0x195a08, 4, r.choice([0, 0, 0, 1, 5, -3, r.getrandbits(32)]))
    w(0x1940d9, 1, (r.getrandbits(8) & ~4) | (4 if points else 0))
    w(0x190d64, 2, r.choice([0, 1, 6, 12, r.getrandbits(16)]))
    w(0x190d6a, 2, r.choice([0x56, 0x6e, r.randrange(0x40, 0xa0), r.randrange(0, 0xc0)]))
    # the player object's children: a chain the wealth and weight walk
    w(POBJ + 0x3f, 4, 0)
    w(POBJ + 0x43, 4, 0)
    kids = r.choice([0, 0, 1, 2, 4])
    prev = POBJ + 0x3f
    for k in range(kids):
        o = POBJ + 0x100 + 0x100 * k
        w(prev, 4, o)
        w(o, 1, r.choice([2, 2, 3, 0x12, r.getrandbits(8)]))
        w(o + 0x3f, 4, 0)
        w(o + 0x37, 4, 0)
        w(o + 0x43, 4, POBJ)
        w(o + 0x47 + 0x20, 2, r.choice([0x1b, 0x1b, r.getrandbits(16)]))
        w(o + 0x47 + 0x22, 2, r.choice([2, 2, r.getrandbits(16)]))
        prev = o + 0x37
    if aim:
        # faults: the background, the shading table's row, the class
        # record or the points picture at the top of memory; or
        k = r.choice(['back', 'shade', 'class', 'points', 'edge', 'edge'])
        if k == 'edge':
            # not a fault: background bytes either side of the shaded
            # ones' top, 0Fh
            for _ in range(64):
                w(INFO + r.randrange(64000), 1, r.choice([0xe, 0xf, 0xf, 0x10]))
        elif k == 'back':
            w(0x195be8, 4, 0x1ff0000 + r.randrange(0, 0x10000))
        elif k == 'shade':
            w(0x136915, 4, 0x1ffec00 + r.randrange(0, 0x100))
        elif k == 'class':
            w(0x195bec, 4, 0x1ffffe4 + r.randrange(0, 0x1c))
        else:
            w(0x1940d9, 1, e.u8(0x1940d9) | 4)
            w(0x195b5c, 4, 0x1fffff0 + r.randrange(0, 0x10))
    first = six = 0
    if op == 'others':
        # the class's twelve: mostly real numbers, hand-to-hand often
        for k in range(0x10, 0x1c):
            w(CLASS + k, 1, r.choice([r.randrange(0x23)] * 16 + [0x1e] * 3 + [r.getrandbits(8)]))
        w(0x199644, 1, r.choice([0, 1]))
        # the raised flags: low and high bits (only the low word colours)
        w(PLAYER + 0x50, 4, r.choice([0, 0xffffffff, 0xffff, 0xffff0000, r.getrandbits(32)]))
        w(PLAYER + 0x54, 4, r.choice([0, 0xffffffff, 0xffff, r.getrandbits(32)]))
    if op == 'arrow':
        first = r.choice([0x15, 0x15, 0x16, 0x14, 0, r.getrandbits(32)])
        w(0x1940d9, 1, (r.getrandbits(8) & ~4) | (4 if r.random() < 0.85 else 0))
        last = r.getrandbits(32)
        w(0x190be4, 4, last)
        w(0x46c, 4, (last + r.choice([0, 1, 5, 6, 7, 100, 0x80000000, r.getrandbits(32)])) & 0xffffffff)
        at = r.choice([r.randrange(8), r.randrange(8), r.getrandbits(8)])
        w(0x19626c, 1, at)
        mx = r.choice([0x63, 0x64, 0x65, 0x32, 0x7fff, 0x8000, 0xff00, r.getrandbits(16)])
        w(PLAYER + 0x30 + 2 * at, 2, mx)
        w(PLAYER + 0x20 + 2 * at, 2, r.getrandbits(16))
        w(0x190d8c + 2 * at, 2, r.choice([mx, mx - 1, mx + 1, 0x8000, r.getrandbits(16)]) & 0xffff)
        w(0x190d64, 2, r.choice([0, 1, 6, 0xffff, 0x8000, r.getrandbits(16)]))
        if aim:
            w(0x195be0, 4, 0x1fffff0 + r.randrange(0, 0x10))
    if skills:
        # the class's skills: mostly real numbers, hand-to-hand (1Eh) often
        for k in range(0x10, 0x20):
            w(CLASS + k, 1, r.choice([r.randrange(0x23)] * 16 + [0x1e] * 3 + [r.getrandbits(8)]))
        # (a word: high bits or a sign the routine drops or extends)
        first = r.choice([0, 3, 6, 9, r.randrange(16), 0xffff, 0xfffd, 0x10003])
        six = r.choice([0, 0, 1, 0x10000, 0x100])
        # left from an earlier list
        w(0x199644, 1, r.choice([0, 1]))
    # no key, no button: the sheet only drawn
    w(0x142309, 1, 0)
    w(0x12ac00, 1, r.choice([0, 1]))
    w(0x196279, 1, 1)
    try:
        if op == 'others':
            e.call(0x3c0d3, budget=60_000_000)
        elif op == 'arrow':
            e.call(0x3c8b2, eax=first, budget=60_000_000)
        elif skills:
            e.call(0x3bdb0, eax=first, edx=six, budget=60_000_000)
        else:
            e.call(0x3b59e, budget=60_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(DOLLB, 0x6200)), fnv(e.read(BACK, 0x10000)),
           fnv(e.read(MASK - 0x2000, 0x8400)), fnv(e.read(WORK + 0xd6d8, 0x400))]
    if op in ('others', 'arrow'):
        # defaults-9's stream: the player block too (the arrows' words)
        dig.append(fnv(e.read(PLAYER, 0x300)))
    print('charsheet %d %x %x %s %x %x | %s | %s %s | %s | %s | %s' % (
        n, seed, esp[0], op, first, six, ' '.join(writes), name.hex(), cname.hex(),
        ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
# aimed, after the random cases (their own stream)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 40):
    case(n, True)
# the skill lists 3BDB0 (their own stream)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for n in range(count + 40, count + 160):
    case(n, False, True)
# defaults-9: the "other skills" list 3C0D3 and the attribute arrows
# 3C8B2 (their own stream)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 3)
for n in range(count + 160, count + 320):
    case(n, r.random() < 0.15, False, r.choice(['others', 'arrow', 'arrow']))
