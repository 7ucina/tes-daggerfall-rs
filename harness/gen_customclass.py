"""custom.c's screens on a booted machine (src/customclass.rs,
tests/customclass.rs): gen_customclass.py FALL.EXE GAME_DIR [seed] [count].

Every case: the game's fonts (one current), the screen random, a player
record and a class record (fill(seed), then sane values written as
pokes), the button tables as in the image; the screens' pictures from
the real art (cust08i0 the dagger, cust09i0 the attribute cursor,
cust03i0 the reputations' bar, cust01i0 / cust02i0 the specials'
pages) at fixed places with their buffers; then one of:

  main  53494 - the main page (EAX: draw the name or not);
  reps  537B6 - the reputations page;
  name  53A89 - the name entry with 53494 its redraw (as 53B22 runs it);
  help  53DA9 - the help menu on a scripted choice;
  run   52DC3 - the whole of it on a scripted mouse, text field and menu
        choices (the pictures loaded for real; some cases start from a
        CLASSnn.CFG); 'full' cases name the class, pick its 12 skills and
        accept it.

6CB53 runs for real (the DOS model; the name put after "ARENA2\\").
Stubbed and logged: 12B136 (P: the script's next state; the BIOS ticks
[46C] up 7 each time; none left: 'stop'), 12B2D3 (C x y), 12B2EB (H),
12B3ED (S), 425F2 (I), 3F358 (R), 3F09F (M id kind), 6998C (D n), 69938
(X sound source volume), 5559C (W), 7D3CA (L list), 7D5D9 (Q v: the
choices' next, FFFFFFFFh when none), 8C566 (O buf n), 8C5C9 (T v: the
field script's next value, 0 when none; nonzero writes "Ab" into the
field's buffer first), 50069 (E: 'exit'), the checked memcpy's copies to
the VGA page A0000h (V file line).

Line: customclass n seed font kind | pokes | arg | calls | result ret |
digests: the screen, DGROUP, the heap, the player, the class, the text
colours (12B500..), the flags at 147960, the pictures' region.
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

SCREEN, BACK, PICS, FONTBASE = 0x1E00000, 0x1E10000, 0x1E20000, 0x1E40000
PLAYER, CLASSREC, NAME = 0x1E60000, 0x1E61000, 0x1E62000
PATHED = NAME + 0x100
PICS_SIZE = 0x20000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]


def art(name):
    return open(os.path.join(ARENA2, name), 'rb').read()


# the pictures, where the kinds that don't load them find them
ARTS = [('CUST08I0.IMG', 0x0000), ('CUST09I0.IMG', 0x2000), ('CUST03I0.IMG', 0x3000),
        ('CUST01I0.IMG', 0x8000), ('CUST02I0.IMG', 0x14000)]
DAGAT, CURAT, REPAT, SP1AT, SP2AT = (PICS + a for _, a in ARTS)
DBACK, CBACK = PICS + 0x1C000, PICS + 0x1E000
ARTDATA = [art(n) for n, _ in ARTS]
VGA = 0xA0000
TABLES = [(0x1854f4, 0x1c), (0x18565c, 6), (0x1856a4, 3), (0x185644, 2)]
TABLE0 = [e.read(a, n * 12) for a, n in TABLES]

calls = []
script = []
field = []
polls = []
field_buf = [0]
stopped = [False]


def memcpy(m):
    if m.reg('eax') != VGA:
        return emu.PASS
    calls.append('V %x %x' % (m.reg('ecx'), m.stack_arg(0)))
    m.pop_args = 8


def mouse(m):
    if not script:
        stopped[0] = True
        m.uc.emu_stop()
        return
    b, x, y = script.pop(0)
    calls.append('P')
    m.w8(0x12ac00, b)
    m.w16(0x12ac04, x)
    m.w16(0x12ac06, y)
    m.w32(0x46c, (m.u32(0x46c) + 7) & 0xffffffff)


def field_open(m):
    field_buf[0] = m.reg('eax')
    calls.append('O %x %x' % (m.reg('eax'), m.reg('edx')))


def field_frame(m):
    v = field.pop(0) if field else 0
    if v:
        m.write(field_buf[0], b'Ab\0')
    calls.append('T %x' % v)
    m.set_reg('eax', v)


def poll(m):
    v = polls.pop(0) if polls else 0xffffffff
    calls.append('Q %x' % v)
    m.set_reg('eax', v)


def arena2(uc, a, size, _):
    e.write(PATHED, b'ARENA2\\' + e.read(e.reg('eax'), 0x40).split(b'\0')[0] + b'\0')
    e.set_reg('eax', PATHED)


e.uc.hook_add(emu.UC_HOOK_CODE, arena2, begin=0x6cb53, end=0x6cb53)
e.stub(0xa1023, memcpy)
e.stub(0x12b136, mouse)
e.stub(0x8c566, field_open)
e.stub(0x8c5c9, field_frame)
e.stub(0x7d5d9, poll)
e.fatal_box('E', calls)
for addr, tag, regs in ((0x12b2d3, 'C', ('eax', 'edx')), (0x12b2eb, 'H', ()), (0x12b3ed, 'S', ()),
                        (0x425f2, 'I', ()), (0x3f358, 'R', ()), (0x3f09f, 'M', ('eax', 'edx')),
                        (0x6998c, 'D', ('eax',)), (0x69938, 'X', ('eax', 'edx', 'ebx')),
                        (0x5559c, 'W', ()), (0x7d3ca, 'L', ('eax',))):
    e.record(addr, tag, calls, regs=regs)


def inside(table, i):
    """A point strictly inside button i of `table` (as it stands), or near."""
    x0, y0, x1, y1 = (((e.u16(table + i * 12 + k) ^ 0x8000) - 0x8000) for k in (0, 2, 4, 6))
    if r.random() < 0.85 and x1 - x0 > 1 and y1 - y0 > 1:
        return r.randrange(x0 + 1, x1), r.randrange(y0 + 1, y1)
    return r.choice([x0, x1, x0 + 1, r.randrange(320)]) & 0xffff, r.choice([y0, y1, y1 - 1, r.randrange(200)]) & 0xffff


def press(x, y, held=1):
    s = [(1, x, y)] * held + [(0, x, y)]
    if r.random() < 0.1:
        s[0] = (r.choice([2, 3]), x, y)
    return s


def wander(n):
    """Clicks over the pages' buttons, some held, some anywhere."""
    s = []
    for _ in range(n):
        k = r.random()
        if k < 0.45:
            table, cnt = TABLES[0]
            i = r.choice([r.randrange(cnt), 15, 16, 17, r.randrange(18, 26), 26, 27])
            x, y = inside(table, i)
        elif k < 0.6:
            table, cnt = TABLES[1]
            i = r.randrange(cnt)
            x, y = inside(table, i)
            if i < 5 and r.random() < 0.7:
                y = r.choice([30, 31, 0x51, 0x52, 0x50, 131, r.randrange(30, 133)])
        elif k < 0.75:
            table, cnt = TABLES[2]
            x, y = inside(table, r.randrange(cnt))
        elif k < 0.88:
            # the attribute arrows, held over several frames
            x, y = r.randrange(46, 57), r.randrange(20, 194)
            s += [(1, x, y)] * r.choice([1, 3, 8]) + [(0, x, y)]
            continue
        elif k < 0.92:
            # a hit points button held past its 20-frame repeat, or the
            # right button held over frames (no fresh click on the main
            # page), perhaps left held at the end
            x, y = inside(TABLES[0][0], r.choice([26, 27, r.randrange(28)]))
            s += [(r.choice([1, 1, 2]), x, y)] * r.choice([2, 22, 25, 45])
            if r.random() < 0.7:
                s.append((0, x, y))
            continue
        else:
            x, y = r.randrange(320), r.randrange(200)
        s += press(x, y, r.choice([1, 1, 2, 5]))
    return s


def case(n):
    del calls[:]
    del script[:]
    del field[:]
    del polls[:]
    stopped[0] = False
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    font = r.choice([4, 4, 3, r.randrange(5)])
    kind = r.choice(['main', 'main', 'reps', 'reps', 'name', 'help', 'run', 'run', 'run', 'run'])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(BACK, bytes(fill(seed ^ 2, 64000)))
    e.write(PLAYER, bytes(fill(seed ^ 3, 0x300)))
    e.write(CLASSREC, bytes(fill(seed ^ 4, 0x100)))
    e.write(PICS, bytes(fill(seed ^ 5, PICS_SIZE)))
    for (_, at), b in zip(ARTS, ARTDATA):
        e.write(PICS + at, b)
    for (a, _), t in zip(TABLES, TABLE0):
        e.write(a, t)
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
    e.w32(0x195be0, PLAYER)
    e.w32(0x195bec, CLASSREC)
    pokes = []

    def w(a, size, v):
        v &= (1 << (8 * size)) - 1
        pokes.append('%x:%d:%x' % (a, size, v))
        for k in range(size):
            e.w8(a + k, (v >> (8 * k)) & 0xff)
    w(0x1889f0, 4, r.getrandbits(32))
    w(0x46c, 4, r.getrandbits(32))
    w(0x190be4, 4, e.u32(0x46c) - r.choice([0, 3, 5, 6, 7, 100]))
    w(0x190be8, 4, e.u32(0x46c) - r.choice([0, 3, 6, 100]))
    w(0x12da44, 2, r.choice([8, 9, 10, 11]))
    w(0x12b508, 1, r.choice([0x91, 0x92, r.randrange(1, 256)]))
    w(0x195aa4, 4, r.getrandbits(32))
    w(0x196274, 1, r.choice([0, 0, 0, 8, r.randrange(10)]))
    w(0x196279, 1, r.choice([0, 0, 1]))
    w(0x147964, 1, r.getrandbits(8))
    w(0x1940d4, 1, r.getrandbits(8))
    w(0x1940d8, 1, r.getrandbits(8))
    # the class: its 12 skills (some none yet, some past the names), its
    # name, hit points, attributes, specials' counts
    sk = r.sample(range(0x23), 12)
    for i in range(12):
        w(CLASSREC + 0x10 + i, 1, r.choice([sk[i], sk[i], 0xff, r.randrange(0x23, 0x100), 0x23, 0x22]))
    w(CLASSREC + 0x1c, 1, r.choice([0, 0x41]))
    w(CLASSREC + 0x34, 1, r.choice([8, 4, 30, r.getrandbits(8)]))
    for i in range(8):
        w(CLASSREC + 0x3a + 2 * i, 2, r.choice([50, 10, 75, r.randrange(10, 76), r.getrandbits(16)]))
    reps = [r.randrange(-20, 21) for _ in range(5)]
    if r.random() < 0.4:
        reps[4] = -sum(reps[:4])
    for i in range(5):
        # now and then one far out (its column runs off the screen: a fault)
        w(PLAYER + 0x91 + 2 * i, 2, r.choice([reps[i]] * 6 + [0, r.choice([-0x51 // 5, 0x51 // 5, 17, -17]),
                                                              r.getrandbits(16) if r.random() < 0.3 else 0]))
    for i in range(0x1b):
        w(PLAYER + 0x16f + 4 * i, 4, 0)
    w(0x190d7e, 1, r.choice([0, 1, 3, 7]))
    w(0x190d7f, 1, r.choice([0, 2, 7]))
    for i in range(0x1c):
        w(0x199820 + i, 1, r.randrange(0x30))
    w(0x190d64, 2, r.choice([0, 0, 1, -3, r.getrandbits(16)]))
    w(0x190d66, 2, r.choice([0, 2, 2, r.getrandbits(16)]))
    w(0x190d68, 2, r.choice([0x73, 0x50, 0xa2, r.randrange(200)]))
    w(0x190d84, 2, r.choice([0xffff, 0, 3]))
    # the far end of what the close clears (190DE4.., 200h bytes)
    w(0x190fe0, 4, r.getrandbits(32))
    w(0x190d86, 2, r.choice([0, 0, 1, 0x14]))
    attr = r.randrange(8)
    e.call(0x53e83, eax=attr)
    for a in (0x190d70, 0x190d6a, 0x185646, 0x18564a, 0x185652, 0x185656):
        w(a, 2, e.u16(a) if r.random() < 0.9 else r.randrange(200))
    w(0x190df4, 4, BACK)
    w(0x190dec, 4, DAGAT)
    w(0x190df0, 4, CURAT)
    w(0x190df8, 4, REPAT)
    w(0x190e00, 4, SP1AT)
    w(0x190dfc, 4, SP2AT)
    w(0x190de4, 4, DBACK)
    w(0x190de8, 4, CBACK)
    w(0x195c94, 1, 0)
    arg = '-'
    if kind == 'main':
        names = r.choice([0, 1, 1, 0x10000])
        arg = '%x' % names
        res, ret = run(0x53494, eax=names)
    elif kind == 'reps':
        res, ret = run(0x537b6)
    elif kind == 'name':
        field.extend(r.choice([[1], [0, 0, 1], [0, 1], [0, 0, 0, 1]]))
        arg = '/ %s /' % ' '.join('%x' % v for v in field)
        res, ret = run(0x53a89, eax=CLASSREC + 0x1c, edx=0xe, ebx=0x53494)
    elif kind == 'help':
        script.extend([(0, 10, 10)] * r.choice([1, 3]) + [(0, 10, 10)])
        polls.extend(r.choice([[0], [0xffffffff, 2], [5], [r.randrange(12)], [0xfffffffe, 1]]))
        arg = '%s / / %s' % (' '.join('%x,%x,%x' % s for s in script), ' '.join('%x' % v for v in polls))
        res, ret = run(0x53da9)
    else:
        if r.random() < 0.25:
            w(0x195c94, 12, int.from_bytes(b'CLASS%02d.CFG' % r.randrange(19), 'little'))
        full = r.random() < 0.35
        s = [(0, 10, 10)]
        if full:
            # the name, the 12 skills each from the menu, OK
            s += press(*inside(0x1854f4, 1))
            field.extend([1])
            for k in range(12):
                s += press(*inside(0x1854f4, k + 2))
                s += [(0, 10, 10)]
                polls.extend([0xffffffff] * r.choice([0, 0, 1]) + [r.randrange(20)])
            if r.random() < 0.3:
                s += wander(r.choice([1, 3]))
            s += press(*inside(0x1854f4, 0)) + [(0, 10, 10)]
        else:
            s += wander(r.choice([2, 5, 10, 20]))
            field.extend(r.choice([[1], [0, 1], []]))
            polls.extend(r.choice([[], [3], [0, 1], [0xfffffffe], [r.randrange(20), r.randrange(10)]]))
        script.extend(s)
        # the name entry reads no mouse: a click on the name with no Enter
        # left would run for ever - every later entry ends at once
        field.extend([1] * 30)
        arg = '%s / %s / %s' % (' '.join('%x,%x,%x' % s for s in script), ' '.join('%x' % v for v in field),
                                ' '.join('%x' % v for v in polls))
        res, ret = run(0x52dc3)
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x44000)),
           fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(PLAYER, 0x300)), fnv(e.read(CLASSREC, 0x100)),
           fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x147960, 0x10)), fnv(e.read(PICS, PICS_SIZE))]
    return 'customclass %d %x %d %s | %s | %s | %s | %s %x | %s' % (
        n, seed, font, kind, ' '.join(pokes) or '-', arg, ' ; '.join(calls) or '-', res, ret & 0xffffffff,
        ' '.join('%08x' % x for x in dig))


def run(addr, **regs):
    try:
        v = e.call(addr, **regs)
        return 'ok', v
    except emu.Fault as x:
        if os.environ.get('GEN_DEBUG'):
            print('FAULT', hex(addr), x, file=sys.stderr)
        return 'fault', 0
    except emu.GameExit:
        return 'exit', 0
    except emu.Hang:
        if stopped[0]:
            return 'stop', 0
        return 'hang', 0


for n in range(count):
    print(case(n))
