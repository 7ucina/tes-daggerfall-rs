"""question.c, character creation's class questionnaire, on a booted
machine (src/question.rs, tests/question.rs): gen_question.py FALL.EXE
GAME_DIR [seed] [count].

TEXT.RSC is opened once (9DC59) into [195D6C] for 3D412. Every case: the
game's fonts (one current), the screen random, the work area [195C44]
random, the rows table, the line height; then one of:

  page   51490 - a question drawn (rand, the asked list 19980C random,
         full or not), its text from record 9000 laid out and the scroll
         drawn (SCRL00I0.GFX / SCRL01I0.GFX, loaded at fixed addresses);
  roll   516FD - the scroll rolled by a direction, the text's window
         drawn from a random work area;
  chosen 5183B - the answer under the click / keys;
  class  51A5A - CLASSES.DAT looked up by the three counts (a few
         combinations it lacks: the fatal box, 'exit');
  run    51026 - the whole questionnaire with a scripted mouse and keys:
         12B136 sets the next state (when the script runs out the
         screen waits for ever: 'stop'); 3B0B4 answers from the script.

6CB53 runs for real (the DOS model), its name put after "ARENA2\\"
at NAME+100h first (a register change: the original's directory is
ARENA2). Stubbed and logged: 12B136 (P),
12B2D3 (C x y), 12B2EB (H), 12B3ED (S), 4FF57 (K), CD367 (pal), CD33A
(col: its three bytes, first, n), 4FF2E (R), 143914 (Z), 6998C (D n),
51B3E (F name), 3B0B4 (Y id -> answer), 50069 (E msg: 'exit'), the
checked memcpy's copies to the VGA page A0000h (V src line).

Line: question n seed font kind | pokes (addr:size:value ...) | arg (run:
the confirm's answer, then the states b,x,y,keys) |
calls | result ret | digests: the screen, DGROUP, the work area, the
heap, the class record, the scrolls, the text's colour (12B500..), the
flags at 147960.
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

SCREEN, WORK, SCRL, FONTBASE, CLASSREC, NAME = 0x1E00000, 0x1E10000, 0x1E20000, 0x1E40000, 0x1E60000, 0x1E61000
SCRLS = [open(os.path.join(ARENA2, 'SCRL0%dI0.GFX' % i), 'rb').read() for i in range(2)]
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
KEYS = 0x142308
VGA = 0xA0000
ARGS = 0x1E62000   # 51490's / 516FD's pointer pair

calls = []
script = []
answers = []


def cstr(a):
    b = e.read(a, 40)
    return b[:b.index(0)].decode('latin-1') if 0 in b else b.decode('latin-1')


def memcpy(m):
    if m.reg('eax') != VGA:
        return emu.PASS
    calls.append('V %x %x' % (m.reg('edx'), m.stack_arg(0)))
    m.pop_args = 8


def mouse(m):
    if not script:
        stopped[0] = True
        m.uc.emu_stop()
        return
    b, x, y, keys = script.pop(0)
    calls.append('P')
    m.w8(0x12ac00, b)
    m.w16(0x12ac04, x)
    m.w16(0x12ac06, y)
    for k, v in keys.items():
        m.w8(KEYS + k, v)


def colours(m):
    rgb = m.read(m.reg('eax'), 3)
    calls.append('col %02x%02x%02x %x %x' % (rgb[0], rgb[1], rgb[2], m.reg('edx'), m.reg('ebx')))


def film(m):
    calls.append('F %x' % m.reg('eax'))


def confirm(m):
    v = answers.pop(0) if answers else 0
    calls.append('Y %x %x' % (m.reg('eax') & 0xffff, v))
    m.set_reg('eax', v)
    m.pop_args = 8


stopped = [False]
PATHED = NAME + 0x100


def arena2(uc, a, size, _):
    # the game's files are under ARENA2 (the DOS model's directory is
    # the game's): the name 6CB53 is given, copied after "ARENA2\\"
    e.write(PATHED, b'ARENA2\\' + e.read(e.reg('eax'), 0x40).split(b'\0')[0] + b'\0')
    e.set_reg('eax', PATHED)


e.uc.hook_add(emu.UC_HOOK_CODE, arena2, begin=0x6cb53, end=0x6cb53)
e.stub(0xa1023, memcpy)
e.stub(0x12b136, mouse)
e.stub(0xcd33a, colours)
e.stub(0x51b3e, film)
e.stub(0x3b0b4, confirm)
e.fatal_box('E', calls)
for addr, tag, regs in ((0x12b2d3, 'C', ('eax', 'edx')), (0x12b2eb, 'H', ()), (0x12b3ed, 'S', ()),
                        (0x4ff57, 'K', ('eax',)), (0xcd367, 'pal', ('eax',)), (0x4ff2e, 'R', ()),
                        (0x143914, 'Z', ('eax',)), (0x6998c, 'D', ('eax',))):
    e.record(addr, tag, calls, regs=regs)

# TEXT.RSC, opened once, for 3D412
e.write(NAME, b'ARENA2\\TEXT.RSC\0')
e.w32(0x195d6c, e.call(0x9dc59, stack=[NAME, 0x200, 0]))


def keyset(**kw):
    ks = {0x1e: 0, 0x30: 0, 0x2e: 0, 0x48: 0, 0x50: 0}
    names = {'a': 0x1e, 'b': 0x30, 'c': 0x2e, 'up': 0x48, 'down': 0x50}
    for k, v in kw.items():
        ks[names[k]] = v
    return ks


def state():
    """A mouse state and keys: clicks on the scroll's arrows, the text,
    anywhere; the answer keys now and then."""
    k = r.random()
    if k < 0.25:
        return (r.choice([1, 1, 3, 0]), r.choice([0, 1, 160, 319, 320]), r.choice([0x78, 0x79, 0x80, 0x8b, 0x8c]), keyset())
    if k < 0.45:
        return (r.choice([1, 1, 0]), r.choice([1, 100, 319]), r.choice([0xb4, 0xb5, 0xc0, 0xc7, 0xc8]), keyset())
    if k < 0.75:
        return (r.choice([1, 1, 2, 0]), r.randrange(320), r.choice([r.randrange(0x87, 0xb8), r.randrange(200)]), keyset())
    if k < 0.85:
        return (0, r.randrange(320), r.randrange(200), keyset(up=1) if r.random() < 0.5 else keyset(down=1))
    return (r.choice([0, 1]), r.randrange(320), r.randrange(200), keyset(**{r.choice('abc'): 1}))


def run_script():
    """Ten questions' worth: a few states, then an answer key, released."""
    s = []
    for q in range(r.choice([10, 10, 10, 10, 3, 7])):
        for _ in range(r.choice([0, 1, 2, 4])):
            s.append(state())
            if r.random() < 0.3:
                s.append(s[-1])           # held: no fresh click
            s.append((0, s[-1][1], s[-1][2], keyset()))
        if r.random() < 0.2:
            s.append((1, r.randrange(1, 320), r.randrange(0x87, 0xb7), keyset()))
            if r.random() < 0.3:
                s.append(s[-1])
        else:
            s.append((0, 10, 10, keyset(**{r.choice('abc'): 1})))
        s.append((0, 10, 10, keyset()))
    return s


def case(n):
    del calls[:]
    del script[:]
    del answers[:]
    stopped[0] = False
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    font = r.choice([4, 4, 3, r.randrange(5)])
    kind = r.choice(['page'] * 3 + ['roll'] * 2 + ['chosen'] * 2 + ['class'] + ['run'] * 2)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(WORK, bytes(fill(seed ^ 2, 0x10000)))
    e.write(CLASSREC, bytes(fill(seed ^ 3, 0x100)))
    e.write(KEYS, bytes(0x100))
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
    e.w32(0x195c44, WORK)
    e.w32(0x195bec, CLASSREC)
    e.write(SCRL, SCRLS[0] + bytes(0x10000 - len(SCRLS[0])))
    e.write(SCRL + 0x10000, SCRLS[1] + bytes(0x10000 - len(SCRLS[1])))
    e.w32(ARGS, SCRL)
    e.w32(ARGS + 4, SCRL + 0x10000)
    pokes = []

    def w(a, size, v):
        v &= (1 << (8 * size)) - 1
        pokes.append('%x:%d:%x' % (a, size, v))
        for k in range(size):
            e.w8(a + k, (v >> (8 * k)) & 0xff)
    w(0x1889f0, 4, r.getrandbits(32))      # rand's seed
    w(0x12b508, 1, r.choice([0x92, 0x92, 0x91, r.randrange(1, 256)]))   # the text's colour
    w(0x147964, 1, r.getrandbits(8))
    arg = 0
    if kind == 'page':
        asked = r.sample(range(1, 41), r.choice([0, 0, 1, 3, 5, 9, 10]))
        if len(asked) == 10 and r.random() < 0.5:
            asked = asked[:9]
        for i in range(10):
            w(0x19980c + i, 1, asked[i] if i < len(asked) else 0)
        w(0x199816, 4, r.getrandbits(32))
        w(0x190d64, 4, r.getrandbits(32))
        w(0x1959ac, 4, r.getrandbits(32))
        res, ret = run(0x51490, eax=ARGS)
    elif kind == 'roll':
        lim = r.choice([0, 0x10, 0x30, r.randrange(0x60), 0x7fff, 0x8000])
        w(0x190d66, 2, lim)
        w(0x190d64, 2, r.choice([0, 1, lim, lim - 1, lim + 1, r.randrange(0x60), 0xffff, 7, 8, 0xf]))
        w(0x12da44, 2, r.choice([8, 9, 10, 11]))
        arg = r.choice([0, 1, 0xffffffff, 2, 0xfffe, 0x8000])
        res, ret = run(0x516fd, eax=ARGS, edx=arg)
    elif kind == 'chosen':
        w(0x12da44, 2, r.choice([8, 9, 10, 11, 0xffff, 0x100]))
        lines = sorted(r.sample(range(0, 12), 3))
        if r.random() < 0.2:
            lines = [r.randrange(0x100) for _ in range(3)]
        for i, v in enumerate(lines):
            w(0x199816 + i, 1, v)
        w(0x190d64, 2, r.choice([0, 8, 0x10, 0x30, r.randrange(0x60), 0xfff0]))
        w(0x190d66, 2, r.choice([0x10, 0x30, 0x40, r.randrange(0x80), 0xffd0]))
        b = r.choice([0, 1, 1, 1, 3, 2])
        w(0x12ac00, 1, b)
        w(0x196279, 1, r.choice([0, 0, b, 1]))
        y = r.choice([r.randrange(0x86, 0xb9), r.randrange(200), 0x87, 0xb7, 0xffff])
        if r.random() < 0.5:
            # on an answer's edge: its first or last row, one past either,
            # the window's edges, the lines at the roll's edges
            lh = e.u16(0x12da44)
            sc = e.u16(0x190d64)
            if r.random() < 0.5 and lh < 0x40:
                k = r.randrange(3)
                w(0x190d64, 2, (lines[k] * lh + r.choice([0, 0x30, -0x30, 1, -1, 0x2f])) & 0xffff)
                sc = e.u16(0x190d64)
            if r.random() < 0.3:
                w(0x190d66, 2, (lines[2] + r.choice([0, 1, 2])) * lh - 0x30 + r.choice([0, 1, -1]))
            if r.random() < 0.25 and lh < 0x40:
                # the last answer's band ending at a small line count (the
                # roll's limit far below 0): its end inside the window
                nl = max(lines[2] + 1, (sc + r.randrange(0, 0x30)) // max(lh, 1))
                w(0x190d66, 2, nl - 0x30)
                bot = (nl * lh - sc) & 0xffff
                bot = bot - 0x10000 if bot & 0x8000 else bot
                w(0x12ac06, 2, r.choice([bot + 0x86, bot + 0x87, bot + 0x88, bot + 0x86 + lh]) & 0xffff)
                w(0x12ac00, 1, 1)
                w(0x196279, 1, 0)
                for k in (0x1e, 0x30, 0x2e):
                    w(KEYS + k, 1, 0)
                res, ret = run(0x5183b)
                return line(n, seed, font, kind, pokes, 0, res, ret)
            a = r.randrange(3)
            top = (lines[a] * lh - sc) & 0xffff
            top = top - 0x10000 if top & 0x8000 else top
            y = r.choice([top + 0x87, top + 0x88, top + 0x86, 0x87, 0x88, 0xb6, 0xb7, top + 0x87 + lh,
                          top + 0x86 + lh, top + 0x88 + lh]) & 0xffff
        w(0x12ac06, 2, y)
        for k in (0x1e, 0x30, 0x2e):
            w(KEYS + k, 1, 1 if r.random() < 0.1 else 0)
        res, ret = run(0x5183b)
    elif kind == 'class':
        if r.random() < 0.85:
            # a combination CLASSES.DAT holds: the counts of 10 answers
            a = r.randrange(11)
            b = r.randrange(11 - a)
            w(0x199819, 1, a)
            w(0x19981a, 1, b)
            w(0x19981b, 1, 10 - a - b)
        else:
            for i in range(3):
                w(0x199819 + i, 1, r.randrange(12))
        res, ret = run(0x51a5a)
    else:
        script.extend(run_script())
        yes = r.choice([0, 0, 1])
        answers.append(yes)
        # ctrl, x and left shift (4FF57) held from the start, now and then
        on = r.random() < 0.15
        for k in (0x1d, 0x2d, 0x2a):
            w(KEYS + k, 1, 1 if on and r.random() < 0.8 else 0)
        w(0x12da44, 2, r.choice([8, 9, 10]))
        res, ret = run(0x51026)
        arg = '%x %s' % (yes, ' '.join('%x,%x,%x,%s' % (b, x, y, ''.join('%x' % v for v in ks.values()))
                                        for b, x, y, ks in run_script_log))
    return line(n, seed, font, kind, pokes, arg, res, ret)


def line(n, seed, font, kind, pokes, arg, res, ret):
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x44000)), fnv(e.read(WORK, 0x10000)),
           fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(CLASSREC, 0x100)),
           fnv(e.read(SCRL, 0x20000)), fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x147960, 0x10))]
    return 'question %d %x %d %s | %s | %s | %s | %s %x | %s' % (
        n, seed, font, kind, ' '.join(pokes) or '-', arg if isinstance(arg, str) else '%x' % arg,
        ' ; '.join(calls) or '-', res, ret & 0xffffffff, ' '.join('%08x' % x for x in dig))


run_script_log = []


def run(addr, **regs):
    del run_script_log[:]
    run_script_log.extend(script)
    try:
        v = e.call(addr, **regs)
        return 'ok', v
    except emu.Fault:
        return 'fault', 0
    except emu.GameExit:
        return 'exit', 0
    except emu.Hang:
        if stopped[0]:
            return 'stop', 0
        return 'hang', 0


for n in range(count):
    print(case(n))
