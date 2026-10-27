"""The Mages Guild's spell shop (src/spellshop.rs, tests/spellshop.rs) on
a pool-backed world (harness/poolworld.py) restored per case: the run
6F59F, opening 6F73A, the frame 6F7B5, closing 6F92F, the browsed
spell's page 6FAD4 and an effect's help 6FD03. gen_spellshop.py
FALL.EXE GAME_DIR [seed] [count].

Run for real: the checker's alloc / copy / free, rand / srand, 8CF0E,
3A0C0, 4A98C, itoa, 39224.

Drawn for real, the whole screen compared: the picture copy 144F68, the
fonts 12DB50 (the game's FONT0000..4 at FONTBASE, the font state reset
by 12DB00), the texts 7CA1F and 7CA85, the spell icons CD20E (the sheet
[195B88] random pixels at ICONS), the icon strips CE31C; the screen's
row table 142950 and clip 142940 set as XnGine leaves them.

Stubbed and logged ("tag regs..." hex): 6CB53 (L: the case's next
picture: a header and random pixels at PICS), 6FDBE (G: the case's
answer), 7D53F (K: the case's next pick), 6F9EF (Z), 425F2 (N: the
case's next mouse state and escape), 81425 (W), CDD81 (V: the
FRAMES-th stops the run, a bound line), 3F09F (B), and the
buttons' handler 41D27 (H: the handler); the effects' help buttons 6FD5B,
6FD7A, 6FD9C run for real (6FD03, its 3F09F logged).

Line: case n op args | writes | script | result | calls | digests:
DGROUP, the arena, its top, the screen copy, the work area, 12B500..."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
# a glyph of height 0 draws rows on down memory: stopped at 20000 rows
# of a call (src/screen.rs ROW_LIMIT, as gen_glyphs.py) - a bound line
bound.count(e, 0x12dcf8, 20_000, reset_at=0x12dc44)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 900

FRAMES = 6
WORK = 0x3A0000
SPELLS = 0x3A8000
SCR = 0x3C0000
# high memory, above the pool's arena: the fonts, the icon sheet, the
# pictures (each a header and 320x200 pixels)
FONTBASE, ICONS, PICS = 0x1E40000, 0x1E60000, 0x1E80000
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
TOP = 0x2000000
calls = []
script = {'pics': [], 'picks': [], 'mouse': [], 'listed': 0, 'frames': 0}


def rec(addr, tag, regs, ret=None, extra=None, pop=0):
    def fn(m):
        parts = [tag] + ['%x' % m.reg(x) for x in regs]
        if extra:
            parts += extra(m)
        v = ret(m) if ret else None
        if v is not None:
            parts.append('%x' % v)
            m.set_reg('eax', v)
        m.pop_args = pop
        calls.append(' '.join(parts))
    e.stub(addr, fn)


def mouse(m):
    st = script['mouse'].pop(0) if script['mouse'] else (0, 0, 0, 0, 0)
    m.w8(0x12ac00, st[0])
    m.w16(0x12ac04, st[1] & 0xFFFF)
    m.w16(0x12ac06, st[2] & 0xFFFF)
    m.w8(0x196279, st[3])
    m.w8(0x142309, st[4])
    return []


def frame(m):
    script['frames'] += 1
    if script['frames'] >= FRAMES:
        e.bounded = 'cdd81'
        m.uc.emu_stop()
    return []


rec(0x6cb53, 'L', ('eax', 'edx'), ret=lambda m: script['pics'].pop(0) if script['pics'] else 0)
rec(0x6fdbe, 'G', (), ret=lambda m: script['listed'])
rec(0x7d53f, 'K', ('eax',), ret=lambda m: script['picks'].pop(0) if script['picks'] else 0xffffffff)
rec(0x6f9ef, 'Z', ())
rec(0x425f2, 'N', (), extra=mouse)
rec(0x81425, 'W', ())
rec(0xcdd81, 'V', ('eax',), extra=frame)
rec(0x3f09f, 'B', ('eax', 'edx'))
rec(0x41d27, 'H 41d27', ())
e.fatal_box('X', calls, regs=())

OPS = ['run', 'run', 'run', 'frame', 'frame', 'page', 'page', 'help', 'close', 'open']
ADDR = {'run': 0x6f59f, 'open': 0x6f73a, 'frame': 0x6f7b5, 'close': 0x6f92f, 'page': 0x6fad4, 'help': 0x6fd03}
# effect types whose cost formula exists (3A0C0 dispatches on the kind
# byte at 17A3xx; types past 2Ah are not spells' effects)
TYPES = list(range(0, 0x2b))


def case(n, op, aim=None):
    pw.restore()
    # the scratch areas outside what the snapshot restores, cleared
    e.write(SCR, bytes(0xfa00))
    e.write(WORK, bytes(0x10000))
    calls.clear()
    # the screen as XnGine sets it up, the fonts, the icon sheet
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    writes = []
    rr = aim or r

    def w(a, size, v):
        v &= (1 << (8 * size)) - 1
        writes.append('%x:%d:%x' % (a, size, v))
        e.write(a, v.to_bytes(size, 'little'))

    pw.player()
    script['pics'] = []
    script['picks'] = []
    script['mouse'] = []
    script['frames'] = 0
    script['listed'] = rr.choice([0, 1, 1, 1, 3])
    w(0x143550, 4, SCR)
    for i in range(0, 0x100, 4):
        w(SCR + rr.randrange(0xfa00 - 4), 4, rr.getrandbits(32))
    w(emu.RAND_SEED, 4, rr.getrandbits(32))
    w(0x1a4a18, 4, rr.getrandbits(32))
    w(0x1940d4, 1, rr.getrandbits(8))
    w(0x1940d5, 1, rr.getrandbits(8))
    w(0x1940d8, 1, rr.getrandbits(8))
    w(0x196274, 1, rr.choice([0, 5, 1]))
    w(0x195bf4, 4, rr.choice([rr.getrandbits(32), rr.randrange(0x7e900) * rr.randrange(1, 50)]))
    w(0x196268, 1, rr.randrange(0x40))
    # the list's pictures: none, freed, or real blocks
    for k in (0x2f, 0x33, 0x37):
        v = rr.choice([0, 0x97979797, 0])
        if rr.random() < 0.3:
            v = e.call(0xa00af, eax=0x40, edx=0x175eaa, ebx=1)
            writes.append('a:%x:%x' % (0x1a9ab8 + k, v))
            e.w32(0x1a9ab8 + k, v)
        else:
            w(0x1a9ab8 + k, 4, v)
    w(0x1a9ab8, 1, rr.choice([0, 1]))
    # the spells: 0x59 bytes each at SPELLS; the work's list map
    w(0x195b04, 4, SPELLS)
    w(0x195c44, 4, WORK)
    for s in range(8):
        a = SPELLS + 0x59 * s
        for k in range(3):
            t = rr.choice(TYPES + [0xff, 0xff])
            w(a + 2 * k, 1, t)
            w(a + 2 * k + 1, 1, rr.choice([0xff, 0, 1, 2, rr.randrange(12)]))
        w(a + 6, 1, rr.randrange(8))
        w(a + 7, 1, rr.randrange(8))
        w(a + 0x48, 1, rr.randrange(0x20))
        for k in range(0x2f, 0x2f + 0x10):
            w(a + k, 1, rr.choice(b'abcdefgh ') if k < 0x2f + 8 else 0)
        for k in range(8, 0x2f, 4):
            w(a + k, 4, rr.getrandbits(32) & 0x0f0f0f0f)
    row = rr.randrange(8)
    w(0x1a9ae1, 2, row)
    w(WORK + 0x4e20 + row, 1, rr.randrange(8))
    w(0x178a0a, 4, SPELLS + 0x59 * rr.randrange(8))
    pics = []
    for i in range(2):
        a = PICS + 0x10000 * i
        for k, v in enumerate((rr.randrange(0x140), rr.randrange(0xc8), rr.randrange(0x140), rr.randrange(0xc8))):
            w(a + 2 * k, 2, v)
        # its pixels (from a seed: both sides fill them alike)
        ps = rr.getrandbits(32)
        writes.append('fill:%x:%x:%x' % (a + 0xc, 0xfa00, ps))
        e.write(a + 0xc, fill(ps, 0xfa00))
        pics.append(a)
    ic = rr.getrandbits(32)
    writes.append('fill:%x:%x:%x' % (ICONS, 0x6000, ic))
    e.write(ICONS, fill(ic, 0x6000))
    w(0x195b88, 4, ICONS)
    w(0x195be8, 4, rr.choice([pics[0], pics[0], pics[0], 0, 0x97979797]))
    w(0x195b58, 4, rr.choice([pics[1], pics[1], pics[1], 0, 0x97979797]))
    script['pics'] = pics[:]
    boxes = [tuple(e.u16(0x1874cd + 0xc * i + 2 * k) for k in range(4)) for i in range(5)]
    for _ in range(FRAMES):
        if rr.random() < 0.08:
            script['mouse'].append((0, 0, 0, 0, 1))
            continue
        b = rr.choice(boxes)
        x0, y0, x1, y1 = b
        x = rr.choice([rr.randrange(x0, x1 + 1), x0, x1, x0 + 1, x1 - 1, rr.randrange(320)])
        y = rr.choice([rr.randrange(y0, y1 + 1), y0, y1, y0 + 1, y1 - 1, rr.randrange(200)])
        script['mouse'].append((rr.choice([0, 1, 1, 2]), x, y, rr.choice([0, 0, 0, 1]), 0))
    script['picks'] = [rr.choice([0xffffffff, 0xffffffff, 0xffffffff, 0, 2, 0xffff0003, 0x8000, 0x7fff])
                       for _ in range(FRAMES)]
    args = []
    if rr.random() < 0.3:
        # today the price holiday (2Bh: the table's 2Ah-th entry), its
        # region or everywhere
        day = e.u16(0x17ca24 + 2 * 0x2a)
        reg = e.u8(0x17ca8e + 0x2a)
        w(0x195bf4, 4, rr.randrange(0x40) * 0x7e900 + (day - 1) * 0x5a0 + rr.randrange(0x5a0))
        if reg != 0xff:
            w(0x196268, 1, reg - 1)
    if op == 'page':
        args = [SPELLS + 0x59 * rr.randrange(8)]
    elif op == 'help':
        args = [rr.choice([0, 1, 2, 3, 0xffff])]
        rec = e.u32(0x178a0a)
        # the byte before the record (slot -1's type) and the types and
        # sub-types the whole byte range (help ids past 7FFFh sign-extend)
        w(rec - 2, 1, rr.choice([0xff, rr.getrandbits(8)]))
        w(rec - 1, 1, rr.getrandbits(8))
        for k in range(6):
            if rr.random() < 0.3:
                w(rec + k, 1, rr.getrandbits(8))
    if aim is not None:
        k = aim.choice(['spell', 'icons', 'bg'])
        if k == 'spell':
            if op == 'page':
                args = [TOP - aim.choice([0x48, 0x49, 7, 0x2f, 2])]
            w(0x195b04, 4, TOP - 0x59 * 8 + aim.randrange(0x40))
        elif k == 'icons':
            script['pics'][1] = TOP - aim.choice([0x18, 0x280, 0x1000])
            w(0x195b58, 4, script['pics'][1])
        else:
            script['pics'][0] = TOP - aim.choice([2, 4, 6, 8])
            w(0x195be8, 4, script['pics'][0])
    regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), args))
    scr = 'listed:%x pics:%s picks:%s mouse:%s' % (
        script['listed'], ','.join('%x' % v for v in script['pics']) or '-',
        ','.join('%x' % v for v in script['picks']) or '-',
        ','.join('%x.%x.%x.%x.%x' % s for s in script['mouse']) or '-')
    try:
        v = e.call(ADDR[op], budget=100_000_000, **regs)
        res = 'ok %x' % v
    except emu.Bound:
        res = 'bound'
    except emu.Fault as x:
        res = 'fault'
        if os.environ.get('SHOP_FAULTS'):   # a debugging aid: where it faulted
            sys.stderr.write('%x %s %s\n' % (n, op, x))
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    if res.startswith('ok') and op != 'close':
        res = 'ok'
    dig = '%s %08x %08x %08x' % (pw.digests(), fnv(e.read(SCR, 0xfa00)), fnv(e.read(WORK, 0x10000)),
                                 fnv(e.read(0x12b500, 0x10)))
    print('case %x %s %s | %s | %s | %s | %s | %s' % (
        n, op, ' '.join('%x' % a for a in args) or '-', ' '.join(writes), scr, res,
        ' ; '.join(calls) or '-', dig if res != 'hang' else '-'), flush=True)


for n in range(count):
    case(n, r.choice(OPS))

AIM = 150
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + AIM):
    case(n, ra.choice(['run', 'frame', 'page']), ra)
