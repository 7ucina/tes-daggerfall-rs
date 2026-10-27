"""intro.c's new game and support.c's key menu on a booted machine
(src/intro.rs, tests/intro.rs): gen_intro.py FALL.EXE GAME_DIR [seed]
[count].

Every case: the game's fonts (one current), the screen, the work buffer,
a player and a class record random; then one of:

  key     7CF6D - the key menu over a key table (the main menu's "LSE" or
          random bytes), its count, escape allowed or not;
  yesno   3B0B4 - the yes/no box over map100i0.img or a cleared screen;
  new     3A3CE - the whole new game on a script (the main menu, the
          province, the sex, the class by the questionnaire or the list,
          the background's choice, generate.c's answer), a few states
          perturbed.

6CB53 runs for real (the DOS model; the name put after "ARENA2\\" and the
CD's path [191834] "C:\\" - a poke: the files come from the CD's
directory, ESdagger\\arena2, the only one with pick03i0.img and
map100i0.img).
Stubbed and logged: 12B136 (P: the next mouse state; none: 'stop'),
12B2D3 (C x y), 1427A8 (K v: the next key, 0 when none), CD367 (L pal),
CD33A (A rgb first n), 143914 (Z), the copies to and clears of the VGA
page A0000h (V file line / Y line), 4FF57 (Q a), 4FF2E (B), 7B222 (G a:
the answer 'g' into [190D16]), 425F2 (I: with [196271] 0, the answer 'i',
nonzero, into it), 3F358 (R), 3F09F (M id kind: the answer 'm' likewise), 6998C
(D n), 7D3CA (U a), 7D5D9 (W v: the answer 'w', -1 when none), 52DC3
(X), 51026 (J v: 'j', -1 when none), 245EF (F a b), 9063D (H v: 'h', 0
when none), 3AF3F (a), 3B1D6 (b), 50220 (c), 4F4B7 (d), 4BCFA (e), 50069
(E: 'exit').

Line: intro n seed font kind | pokes | arg (mouse b,x,y / keys / answers
tag:v) | calls | result ret | digests: the screen, DGROUP, the heap, the
player, the class, the text colours (12B500..), the flags at 147960, the
work buffer (the pictures and palettes loaded) and loadsave.c's buffer.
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
count = int(sys.argv[4]) if len(sys.argv) > 4 else 900
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, WORK, FONTBASE, PLAYER, CLASSREC, NAME, TABLE = (
    0x1E00000, 0x1E10000, 0x1E40000, 0x1E60000, 0x1E61000, 0x1E62000, 0x1E63000)
PATHED = NAME + 0x100
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
TAMRIEL = open(os.path.join(ARENA2, 'TAMRIEL2.IMG'), 'rb').read()
PROVINCES = [(i % 320, i // 320) for i in range(64000) if TAMRIEL[i] != 0]
VGA = 0xA0000
MAP100 = 0x170bb5

calls = []
script = []
keys = []
answers = {}
stopped = [False]


def memcpy(m):
    if m.reg('eax') != VGA:
        return emu.PASS
    calls.append('V %x %x' % (m.reg('ecx'), m.stack_arg(0)))
    m.pop_args = 8


def memset(m):
    if m.reg('eax') != VGA:
        return emu.PASS
    calls.append('Y %x' % m.stack_arg(0))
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


def answer(tag, default):
    q = answers.get(tag)
    return q.pop(0) if q else default


def key(m):
    v = keys.pop(0) if keys else 0
    calls.append('K %x' % v)
    m.set_reg('eax', v)


def into(addr, tag):
    def fn(m):
        # a frame's input answers only a box waiting for one
        v = answer(tag.lower(), 0) if tag != 'I' or m.u8(addr) == 0 else 0
        if tag == 'M':
            calls.append('M %x %x' % (m.reg('eax'), m.reg('edx')))
        elif tag == 'G':
            calls.append('G %x' % m.reg('eax'))
        else:
            calls.append(tag)
        if v:
            m.w8(addr, v)
    return fn


def returns(tag, default):
    def fn(m):
        v = answer(tag.lower(), default)
        calls.append('%s %x' % (tag, v & 0xffffffff))
        m.set_reg('eax', v & 0xffffffff)
    return fn


def arena2(uc, a, size, _):
    e.write(PATHED, b'ARENA2\\' + e.read(e.reg('eax'), 0x40).split(b'\0')[0] + b'\0')
    e.set_reg('eax', PATHED)


e.uc.hook_add(emu.UC_HOOK_CODE, arena2, begin=0x6cb53, end=0x6cb53)
e.stub(0xa1023, memcpy)
e.stub(0xa0040, memset)
e.stub(0x12b136, mouse)
e.stub(0x1427a8, key)
e.stub(0x7b222, into(0x190d16, 'G'))
e.stub(0x425f2, into(0x196271, 'I'))
e.stub(0x3f09f, into(0x196271, 'M'))
e.stub(0x7d5d9, returns('W', -1))
e.stub(0x51026, returns('J', -1))
e.stub(0x9063d, returns('H', 0))
e.fatal_box('E', calls)
for addr, tag, regs in ((0x12b2d3, 'C', ('eax', 'edx')), (0xcd367, 'L', ('eax',)),
                        (0xcd33a, 'A', ('eax', 'edx', 'ebx')), (0x143914, 'Z', ()), (0x4ff57, 'Q', ('eax',)),
                        (0x4ff2e, 'B', ()), (0x3f358, 'R', ()), (0x6998c, 'D', ('eax',)),
                        (0x7d3ca, 'U', ('eax',)), (0x52dc3, 'X', ()), (0x245ef, 'F', ('eax', 'edx')),
                        (0x3af3f, 'a', ()), (0x3b1d6, 'b', ()), (0x50220, 'c', ()), (0x4f4b7, 'd', ()),
                        (0x4bcfa, 'e', ())):
    e.record(addr, tag, calls, regs=regs)


def click(x, y):
    # the left button, now and then with the right (both, or the right
    # alone: the two-button screens take the left only)
    return [(r.choice([1, 1, 1, 1, 3, 2]), x, y), (0, x, y)]


def rect(x0, y0, x1, y1):
    """A point in a rectangle (edges included), sometimes at an edge or
    just outside."""
    k = r.random()
    if k < 0.75:
        return r.randint(x0, x1), r.randint(y0, y1)
    if k < 0.9:
        return r.choice([x0, x1]), r.choice([y0, y1])
    return r.choice([x0 - 1, x1 + 1, r.randrange(320)]), r.choice([y0 - 1, y1 + 1, r.randrange(200)])


def strict(x0, x1, y0, y1):
    """A point strictly inside (x0, x1) x (y0, y1), sometimes on an edge."""
    if r.random() < 0.8:
        return r.randint(x0 + 1, x1 - 1), r.randint(y0 + 1, y1 - 1)
    return r.choice([x0, x0 + 1, x1 - 1, x1]), r.choice([y0, y0 + 1, y1 - 1, y1])


def add(tag, v):
    answers.setdefault(tag, []).append(v)


MISSES = [(i % 320, i // 320) for i in range(64000) if TAMRIEL[i] == 0]
IDLE = (0, 5, 5)


def new_script():
    """A walk through the new game: each step's states (one a frame) and
    answers. The menu's keys are read one a frame (after the mouse)."""
    s = []
    for _ in range(r.choice([0, 0, 1])):
        # the menu: load, then back to the menu (or the game loaded)
        if r.random() < 0.5:
            keys.append(ord(r.choice('lL')))
            s.append((0, 10, 10))
        else:
            s += click(*rect(0x48, 0x2e, 0xd9, 0x3a))
        add('g', r.choice([1, 1, 1, 0]))
    if r.random() < 0.5:
        keys.append(ord(r.choice('sS')))
        s.append((0, 10, 10))
    else:
        s += click(*rect(0x4a, 0x64, 0xd9, 0x70))
    passes = r.choice([1, 1, 1, 2])
    for p in range(passes):
        # the province: misses (no province under them), then picks, all
        # but the last refused in their boxes
        picks = r.choice([1, 1, 2])
        for k in range(picks):
            for _ in range(r.choice([0, 0, 1])):
                s += click(*r.choice(MISSES))
            s += click(*r.choice(PROVINCES))
            s.append(IDLE)
            add('m', 1 if k == picks - 1 else 2)
        # the sex (the box opened, then a frame's input answers)
        add('m', 0)
        add('i', r.choice([1, 2, 1, 2, 3]))
        s += [IDLE] * 3
        # the questionnaire or the list
        listed = r.random() < 0.5
        if listed:
            s += click(*strict(0x44, 0xfb, 0x3c, 0x6f))
        else:
            s += click(*strict(0x44, 0xfb, 0x70, 0xab))
            j = r.choice([-1, r.randrange(18), 0, 17])
            add('j', j)
            listed = j < 0
        if listed:
            for attempt in range(r.choice([1, 1, 2])):
                waits = r.choice([0, 1, 4])
                for _ in range(waits):
                    add('w', -1)
                c = r.choice([r.randrange(18), 0x12, 3, 0]) if attempt else r.choice([r.randrange(18), 3, 0, 0x12])
                add('w', c)
                s += [IDLE] * (waits + 2)
                if c == 0x12:
                    break
                add('m', 0)
                add('i', 1 if attempt else r.choice([1, 1, 2]))
                s += [IDLE] * 3
                if answers['i'][-1] == 1:
                    break
        s += [IDLE] * 2
        s += click(*strict(0x4c, 0xf3, *r.choice([(0x3a, 0x6f), (0x82, 0xb0)])))
        s.append(IDLE)
        add('h', r.choice([1, 1, 2]) if p < passes - 1 else 0)
    for _ in range(r.choice([0, 0, 0, 1, 3])):
        i = r.randrange(len(s))
        s[i] = (r.choice([0, 1]), r.randrange(320), r.randrange(200))
    return s


def case(n):
    del calls[:]
    del script[:]
    del keys[:]
    answers.clear()
    stopped[0] = False
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    font = r.choice([4, 4, 3, r.randrange(5)])
    kind = r.choice(['key', 'key', 'yesno', 'yesno', 'new', 'new', 'new', 'new'])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(WORK, bytes(fill(seed ^ 2, 0x10400)))
    e.write(PLAYER, bytes(fill(seed ^ 3, 0x300)))
    e.write(CLASSREC, bytes(fill(seed ^ 4, 0x100)))
    e.write(TABLE, bytes(fill(seed ^ 5, 0x200)))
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
    e.w32(0x195c44, WORK)
    pokes = []

    def w(a, size, v):
        v &= (1 << (8 * size)) - 1
        pokes.append('%x:%d:%x' % (a, size, v))
        for k in range(size):
            e.w8(a + k, (v >> (8 * k)) & 0xff)
    w(0x46c, 4, r.getrandbits(32))
    w(0x191834, 4, 0x5c3a43)
    # loadsave.c's work buffer (7B0FC builds its paths there)
    w(0x147954, 4, TABLE + 0x100)
    w(0x12b508, 1, r.choice([0x92, r.randrange(1, 256)]))
    w(0x1940d4, 1, r.getrandbits(8))
    w(0x1940d5, 1, r.getrandbits(8))
    w(0x147964, 1, r.getrandbits(8))
    w(0x196271, 1, r.choice([0, 0, 1, 2]))
    w(0x190d16, 1, r.choice([0, 1]))
    w(0x12ac00, 1, r.choice([0, 0, 1]))
    if kind == 'key':
        table = r.choice([e.u32(0x17b4b0), TABLE, 0])
        nk = r.choice([0, 1, 2, 3, 3, 5, 0x10000, 0xffff])
        for _ in range(r.choice([1, 3, 8])):
            script.append((r.choice([0, 0, 0, 1]), r.randrange(320), r.randrange(200)))
            keys.append(r.choice([0, 0, 0x1b, ord('l'), ord('S'), ord('e'), r.randrange(256),
                                  e.u8(TABLE + r.randrange(5))]))
        arg = '%x %x %s / %s / -' % (table, nk, ' '.join('%x,%x,%x' % s for s in script),
                                     ' '.join('%x' % k for k in keys))
        res, ret = run(0x7cf6d, eax=table, edx=nk)
    elif kind == 'yesno':
        pic = r.choice([0, MAP100])
        i, b1, b2, x, y = r.getrandbits(16), r.getrandbits(8), r.getrandbits(8), r.getrandbits(8), r.getrandbits(8)
        for _ in range(r.choice([1, 2, 5])):
            script.append((r.choice([0, 1]), r.randrange(320), r.randrange(200)))
        for _ in range(r.choice([0, 1, 3])):
            add('i', 0)
        add('m', r.choice([0, 0, 1]))
        add('i', r.choice([1, 2, 3, 0xff]))
        toks = ['%s:%x' % (t, v & 0xffffffff) for t in sorted(answers) for v in answers[t]]
        arg = '%x %x %x %x %x %x %s / - / %s' % (i, b1, b2, pic, x, y, ' '.join('%x,%x,%x' % s for s in script),
                                                ' '.join(toks))
        res, ret = run(0x3b0b4, eax=i, edx=b1, ebx=b2, ecx=pic, stack=(x, y))
    else:
        script.extend(new_script())
        toks = ['%s:%x' % (t, v & 0xffffffff) for t in sorted(answers) for v in answers[t]]
        arg = '- - %s / %s / %s' % (' '.join('%x,%x,%x' % s for s in script), ' '.join('%x' % k for k in keys) or '-',
                                    ' '.join(toks) or '-')
        res, ret = run(0x3a3ce)
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x44000)),
           fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(PLAYER, 0x300)), fnv(e.read(CLASSREC, 0x100)),
           fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x147960, 0x10)), fnv(e.read(WORK, 0x10400)),
           fnv(e.read(TABLE, 0x200))]
    return 'intro %d %x %d %s | %s | %s | %s | %s %x | %s' % (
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
