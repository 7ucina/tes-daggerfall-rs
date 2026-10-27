"""Character creation end to end (tests/creation.rs): the original's
intro.c new game 3A3CE run through a whole creation - the main menu, the
province, the sex, the class questionnaire 51026, the background 245EF
and generate.c's screens 9063D all for real - against the Engine's
`Creation::intro` (enginequiz.rs `Intro`) on the same script:
gen_creation.py FALL.EXE GAME_DIR [seed] [count].

The input goes where the Engine's adapters take it from, a queue for
each stage (the stage the innermost of 51026, 245EF, 9063D running):
  intro   12B136 the next mouse state (b x y), 1427A8 the next menu key,
          each yes/no box (3F09F kind 5 opened, or a frame's input 425F2
          while [196271] is 0) the next box answer into [196271];
  quiz    12B136: the answer keys a, b, c (1E, 30, 2E at 142308..) and
          the button let go, then the next answer's key held; 3B0B4 (the
          class offered) taken (0);
  gen     12B136 the next state, the BIOS ticks [46C] + 7; the name's
          field (8C566, 8C5C9) filled with the name at once, Enter;
  story   (245EF) 24AB1 the next answer into [190D66] when the questions
          are shown (butn02's second button), 0 when none.
The cursor (12B2D3), the mouse hidden or shown in the questionnaire and
generate.c (12B2EB, 12B3ED), the flips to and clears of the VGA page
A0000h (A1023, A0040: the game's code in this memory layout) and the
films (3AF3F, 3B1D6, 51B3E) do nothing; CD367 shifts the palette to six
bits (no DAC here); the start's own steps (50220, 4F4B7, 4BCFA) are the
Engine's set-up's. The routines the Engine still answers by default in
creation (tests/creation.rs lists them) are stubbed the same: DEFAULTED.
The files from the CD's directory ([191834] "C:\\ARENA2\\": the model's
C:\\ is ESdagger; pick03i0.img and map100i0.img are only there).

Line: creation n seed | province sex | intro mouse / keys / boxes / quiz
/ screens / name / the background's answers (shown) | result | digests: the player's block (260h), the class
(100h), the rand seed, the screen, the work buffer, DGROUP, the heap
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

# a pool-backed session (harness/poolworld.py): the background's starting
# items are made as objects under the player
pw = PoolWorld(sys.argv[1], sys.argv[2])
e, d = pw.e, pw.d
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 40
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')
DEBUG = os.environ.get('GEN_DEBUG')

SCREEN, WORK, FONTBASE, CLASSREC, TABLE = 0x1E00000, 0x1E10000, 0x1E40000, 0x1E61000, 0x1E63000
PSIZE = 0x260
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
TAMRIEL = open(os.path.join(ARENA2, 'TAMRIEL2.IMG'), 'rb').read()
VGA = 0xA0000
KEYS, MOUSE, ANSWER = 0x142308, 0x12ac00, 0x196271
ANSWER_KEYS = (0x1e, 0x30, 0x2e)
SEED = 0x1889f0
# what the Engine answers by default in creation (no state changed): the
# same here
DEFAULTED = [0x3f358, 0x3f181, 0x5559c]

stage = []          # (name, return address)
rets = set()
q = {}
stopped = [False]
calls = []


def push(name):
    def fn(uc, a, size, _):
        ret = e.u32(e.reg('esp'))
        stage.append((name, ret))
        if ret not in rets:
            rets.add(ret)
            e.uc.hook_add(emu.UC_HOOK_CODE, popped, begin=ret, end=ret)
    return fn


def popped(uc, a, size, _):
    if stage and stage[-1][1] == a:
        stage.pop()


for addr, name in ((0x51026, 'quiz'), (0x245ef, 'story'), (0x9063d, 'gen'), (0x52dc3, 'custom')):
    e.uc.hook_add(emu.UC_HOOK_CODE, push(name), begin=addr, end=addr)


def now():
    return stage[-1][0] if stage else 'intro'


def stop(m):
    stopped[0] = True
    m.uc.emu_stop()


def mouse(m):
    s = now()
    if s == 'quiz':
        for k in ANSWER_KEYS:
            m.w8(KEYS + k, 0)
        m.w8(MOUSE, 0)
        a = q['quiz'].pop(0) if q['quiz'] else 0
        if 1 <= a <= 3:
            m.w8(KEYS + ANSWER_KEYS[a - 1], 1)
        else:
            return stop(m)
        return
    src = q['screens'] if s == 'gen' else q['mouse']
    if not src:
        return stop(m)
    b, x, y = src.pop(0)
    m.w8(MOUSE, b)
    m.w16(MOUSE + 4, x)
    m.w16(MOUSE + 6, y)
    if s in ('gen', 'custom'):
        m.w32(0x46c, (m.u32(0x46c) + 7) & 0xffffffff)


def key(m):
    v = q['keys'].pop(0) if now() == 'intro' and q['keys'] else 0
    m.set_reg('eax', v)


def box(opened):
    def fn(m):
        if DEBUG:
            calls.append('%x %s %x %x' % (0x3f09f if opened else 0x425f2, now(), m.reg('eax'), m.reg('edx')))
        if now() == 'intro' and ((opened and m.reg('edx') == 5) or (not opened and m.u8(ANSWER) == 0)):
            if q['boxes']:
                m.w8(ANSWER, q['boxes'].pop(0))
        m.set_reg('eax', 0)
    return fn


def choose(m):
    # 24AB1, the player's click on an answer: Creating's next scripted
    # answer (0 when none) into [190D66]
    if now() != 'story':
        return emu.PASS
    m.w16(0x190d66, q['story'].pop(0) if q['story'] else 0)


def nothing(m):
    m.set_reg('eax', 0)


def in_screens(m):
    if now() in ('quiz', 'gen', 'custom'):
        return nothing(m)
    return emu.PASS


def offered(m):
    if now() != 'quiz':
        return emu.PASS
    m.set_reg('eax', 0)


field = [0]


def field_open(m):
    if now() not in ('gen', 'custom'):
        return emu.PASS
    field[0] = m.reg('eax')


def field_frame(m):
    if now() not in ('gen', 'custom'):
        return emu.PASS
    # the custom class's name field takes 0Eh, generate.c's 1Fh
    for i, b in enumerate(q['name'][:0xe if now() == 'custom' else 0x1f] + b'\0'):
        m.w8(field[0] + i, b)
    m.set_reg('eax', 1)


def vga(m):
    if m.reg('eax') != VGA:
        return emu.PASS
    m.pop_args = 8


def dac(m):
    # 12D851: the palette to the VGA DAC (its retrace waits): no DAC here
    m.set_reg('eax', m.reg('eax') | 0xff)


def palette(m):
    p = m.reg('eax')
    for i in range(0x300):
        m.w8(p + i, m.u8(p + i) >> 2)
    m.set_reg('eax', p | 0xff)


e.stub(0x12b136, mouse)
e.stub(0x1427a8, key)
e.stub(0x3f09f, box(True))
e.stub(0x425f2, box(False))
e.stub(0x12b2d3, nothing)
e.stub(0x12b2eb, in_screens)
e.stub(0x12b3ed, in_screens)
e.stub(0x3b0b4, offered)
e.stub(0x24ab1, choose)
e.stub(0x8c566, field_open)
e.stub(0x8c5c9, field_frame)
e.stub(0xa1023, vga)
e.stub(0xa0040, vga)
e.stub(0xcd367, palette)
e.stub(0x12d851, dac)
for a in (0xcd33a, 0x3af3f, 0x3b1d6, 0x51b3e, 0x50220, 0x4f4b7, 0x4bcfa) + tuple(DEFAULTED):
    e.stub(a, nothing)
e.fatal_box('E', calls)

# TEXT.RSC, opened once (9DC59), for 3D412 (the questionnaire's and the
# background's records)
e.write(TABLE, b'ARENA2\\TEXT.RSC\0')
TEXT_FD = e.call(0x9dc59, stack=[TABLE, 0x200, 0])
# [195D78] the start-up handle (4A6B5 points [195D6C] at it), [195D6C]
# 3D412's
e.w32(0x195d78, TEXT_FD)
e.w32(0x195d6c, TEXT_FD)
pw.snap = dos.Snapshot(e, d)

PROVINCES = {}
for i in range(64000):
    PROVINCES.setdefault(TAMRIEL[i], (i % 320, i // 320))
OK = [(0, 280, 180), (1, 280, 180), (0, 280, 180)]
IDLE = (0, 5, 5)


def screens():
    """generate.c's guided run (tests/engine_intro.rs), the points spread
    a little differently each case."""
    s = [(0, 10, 10), (0, 100, 100), (1, 300, 73), (0, 300, 73)]
    s += OK
    for k in range(8):
        s += [(1, 20, 30 + 22 * k), (0, 20, 30 + 22 * k)]
        for _ in range(r.choice([2, 2, 1, 3])):
            s += [(1, 50, 24 + 22 * k), (0, 50, 24 + 22 * k)]
    s += OK
    for y in (35, 84, 133):
        for _ in range(7):
            s += [(1, 234, y), (0, 234, y)]
    s += OK
    s += [(1, 150, 170), (0, 150, 170)]
    s += OK
    s += OK
    return s


CUSTOM = 12
LIST_ROW0 = (150, 65)


def custom_screens():
    """custom.c's screens (52DC3): the name (button 1, its field filled at
    once), each of the 12 skills from the list (the first row offered, or
    another), the attributes perhaps traded and the hit points perhaps
    stepped, now and then the reputations page or an advantage page
    visited, then OK; some cases leave things undone so the checks before
    acceptance refuse, then fix them."""
    s = [IDLE, (1, 100, 8), (0, 100, 8)]
    for k in range(12):
        bx, by = 120, 35 + [0, 10, 20, 49, 59, 69, 98, 108, 118, 128, 138, 148][k]
        row = r.choice([0, 0, 0, 1, 2, 9])
        s += [(1, bx, by), (1, LIST_ROW0[0], 62 + 7 * row + 3), (0, LIST_ROW0[0], 62 + 7 * row + 3)]
    if r.random() < 0.5:
        # an attribute selected, raised and lowered alike (the points owed
        # back to 0)
        a = r.randrange(8)
        s += [(1, 20, 30 + 22 * a), (0, 20, 30 + 22 * a)]
        for _ in range(r.choice([1, 2])):
            s += [(1, 50, 26 + 22 * a), (0, 50, 26 + 22 * a), IDLE]
            s += [(1, 50, 39 + 22 * a), (0, 50, 39 + 22 * a), IDLE]
    if r.random() < 0.3:
        s += [(1, 256, 50), (0, 256, 50), IDLE, (1, 256, 61), (0, 256, 61), IDLE]
    if r.random() < 0.3:
        # the reputations page and back by its own button (balanced as left)
        s += [(1, 280, 155), (0, 280, 155), IDLE, (1, 185, 177), (0, 185, 177), IDLE]
    if r.random() < 0.3:
        # the advantages page, its pick menu cancelled (right button), back
        s += [(1, 280, 108), (0, 280, 108), IDLE, (1, 120, 15), (0, 120, 15), (2, 150, 65), (0, 150, 65),
              IDLE, (1, 80, 185), (0, 80, 185), IDLE]
    s += [(1, 280, 180), (0, 280, 180), IDLE]
    return s


def case(n, custom=False):
    del calls[:]
    del stage[:]
    stopped[0] = False
    pw.restore()
    seed = r.getrandbits(32)
    player = pw.player(0x47 + PSIZE) + 0x47
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(WORK, bytes(fill(seed ^ 2, 0x10400)))
    e.write(player, bytes(fill(seed ^ 3, PSIZE)))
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
    e.call(0x12DB50, eax=4)
    e.w32(0x143550, SCREEN)
    e.w32(0x195bec, CLASSREC)
    e.w32(0x195c44, WORK)
    e.write(0x191834, b'C:\\ARENA2\\\0')
    e.w32(0x147954, TABLE + 0x100)
    e.w32(0x46c, seed)
    e.w32(SEED, seed ^ 0x5eed)
    for a in (0x196271, 0x190d16, 0x12ac00):
        e.w8(a, 0)
    prov = r.choice(sorted(k for k in PROVINCES if k))
    sex = r.choice([1, 2])
    x, y = PROVINCES[prov]
    mouse = [(0, 10, 10)]
    boxes = []
    # provinces refused in their boxes first (2), then this one taken; a
    # box answered as it opens or (0 then) by a frame's input
    picks = [r.choice(sorted(k for k in PROVINCES if k)) for _ in range(r.choice([0, 0, 1, 2]))] + [prov]
    for k, p in enumerate(picks):
        px, py = PROVINCES[p]
        mouse += [(1, px, py), (0, px, py), IDLE, IDLE]
        a = 1 if k == len(picks) - 1 else 2
        boxes += [0, a] if r.random() < 0.3 else [a]
        if boxes[-2:-1] == [0]:
            mouse += [IDLE, IDLE]
    boxes += [0, sex] if r.random() < 0.3 else [sex]
    mouse += [IDLE] * 3
    # the questionnaire's button, then the background's: the first answers
    # at random, the second shows the questions (answered by the script)
    shown = r.random() < 0.5
    by = 150 if shown else 80
    if custom:
        # the class list (the two-button choice's upper one), the custom
        # class (entry 12h, the last of 19): the scroll bar's foot puts
        # rows 9.. in view, then the row 9 down (7 pixels a row, the
        # list's top at 62) - a button counts as let go at once (12AC02
        # is 1 on both sides) - then the custom class's own screens
        mouse += [(1, 160, 80), (0, 160, 80), IDLE, IDLE, (1, 243, 139), (0, 243, 139), IDLE,
                  (1, 150, 128), (0, 150, 128)]
        mouse += custom_screens()
        mouse += [IDLE, IDLE, (1, 160, by), (0, 160, by), IDLE]
    else:
        mouse += [(1, 160, 140), (0, 160, 140), IDLE, IDLE, (1, 160, by), (0, 160, by), IDLE]
    if custom:
        e.w8(0x12ac02, 1)
    q.clear()
    q.update(mouse=list(mouse), keys=[ord('s')], boxes=list(boxes),
             quiz=[r.choice([1, 2, 3]) for _ in range(r.choice([10, 10, 12]))],
             story=[r.choice([0, 0, 1, 2, 3]) for _ in range(12)] if shown else [],
             screens=screens(), name=r.choice([b'Ysolde', b'Bob', b'Cyrodiil Man', b'A' * 0x24]))
    script = '%s / %s / %s / %s / %s / %s / %s' % (
        ' '.join('%x,%x,%x' % s for s in mouse), ' '.join('%x' % k for k in q['keys']),
        ' '.join('%x' % b for b in q['boxes']), ''.join('%d' % a for a in q['quiz']),
        ' '.join('%x,%x,%x' % s for s in q['screens']), q['name'].hex(), ''.join('%d' % a for a in q['story']))
    try:
        e.call(0x3a3ce, budget=400_000_000)
        res = 'ok'
    except emu.Fault as x:
        res = 'fault'
        if DEBUG:
            print('FAULT', x, file=sys.stderr)
    except emu.GameExit:
        res = 'exit'
        if DEBUG:
            print('EXIT', [e.read(int(c.split()[1], 16), 80).split(b'\0')[0] for c in calls if c.startswith('E ')],
                  file=sys.stderr)
    except emu.Hang as x:
        res = 'stop' if stopped[0] else 'hang'
        if DEBUG and not stopped[0]:
            print('HANG', x, file=sys.stderr)
    if DEBUG:
        print('case', n, res, now(), 'left', {k: len(v) for k, v in q.items()}, calls[-8:], file=sys.stderr)
    dig = [fnv(e.read(player, PSIZE)), fnv(e.read(CLASSREC, 0x100)), e.u32(SEED),
           fnv(e.read(SCREEN, 64000)), fnv(e.read(WORK, 0x10400)),
           fnv(e.read(0x170000, 0x44000)), fnv(e.read(0x1000000, d.arena - 0x1000000))]
    return 'creation %d %x%s | %x %x | %s | %s | %s' % (
        n, seed, ' custom' if custom else '', prov, sex, script, res, ' '.join('%08x' % v for v in dig))


for n in range(count):
    print(case(n))
# then the custom class's creations (the draws above unchanged)
for n in range(count, count + CUSTOM):
    print(case(n, custom=True))
