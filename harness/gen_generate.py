"""generate.c's screens after the class is chosen, on a booted machine
(src/generate.rs, tests/generate.rs): gen_generate.py FALL.EXE GAME_DIR
[seed] [count].

Every case: the game's fonts (one current), the screen random, a player
record and a class record (fill(seed), then sane values written as
pokes), the button table and the screens' state from the image; then one
of:

  face    9117A - the chosen face from a real faceNNi0.cif;
  attrs   91247 - the attribute screen (cust09i0.img the cursor), its
          derived figures but on the summary;
  skills  914C8 - the skill screen (char03i1.img the cursor);
  frame   90C3A - a frame of the parts [1AA41A] shows over a random
          backdrop (the faces, the cursors and char05i1.img loaded);
  select  9169B / step 91817 - a skill slot selected, a bonus point
          stepped;
  buttons 90FA1 - one screen's button loop on a scripted mouse;
  name    53A89 - the name entry on 90C3A, the text field scripted;
  close   90E79 - the pictures freed (none loaded: 0 or freed already);
  run     9063D - the whole of it on a scripted mouse and text field.

6CB53 runs for real (the DOS model; the name put after "ARENA2\\" as in
gen_question). Stubbed and logged: 12B136 (P: the script's next state;
the BIOS ticks [46C] up 7 each time; none left: 'stop'), 12B2D3 (C x y),
12B2EB (H), 12B3ED (S), 425F2 (I), 3F358 (R), 3F09F (M id kind), 3F181
(N id kind), 6998C (D n), 8C566 (O buf n), 8C5C9 (T v: the field
script's next value, 0 when none; nonzero writes "Ab" into the field's
buffer first), 50069 (E: 'exit'), the checked memcpy's copies to the VGA
page A0000h (V file line).

Line: generate n seed font kind facefile | pokes | arg | calls | result ret |
digests: the screen, DGROUP, the heap, the player, the class, the text
colours (12B500..), the flags at 147960.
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

SCREEN, BACK, PICS, FONTBASE = 0x1E00000, 0x1E10000, 0x1E20000, 0x1E40000
PLAYER, CLASSREC, WORK, NAME = 0x1E60000, 0x1E61000, 0x1E70000, 0x1E62000
PATHED = NAME + 0x100
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]


def art(name):
    return open(os.path.join(ARENA2, name), 'rb').read()


FACEFILES = [n for n in sorted(os.listdir(ARENA2)) if n.upper().startswith('FACE') and n.upper() != 'FACES.CIF']
CUST09, CHAR03I1, CHAR05I1 = art('CUST09I0.IMG'), art('CHAR03I1.IMG'), art('CHAR05I1.IMG')
# where the pictures go for the kinds that don't load them
FACEAT, CURAT, SKAT, REFAT = PICS, PICS + 0x8000, PICS + 0x9000, PICS + 0xA000
VGA = 0xA0000
TABLE = (0x18801c, 0x28 * 12)
TABLE0 = e.read(*TABLE)

calls = []
script = []
field = []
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


def arena2(uc, a, size, _):
    e.write(PATHED, b'ARENA2\\' + e.read(e.reg('eax'), 0x40).split(b'\0')[0] + b'\0')
    e.set_reg('eax', PATHED)


e.uc.hook_add(emu.UC_HOOK_CODE, arena2, begin=0x6cb53, end=0x6cb53)
e.stub(0xa1023, memcpy)
e.stub(0x12b136, mouse)
e.stub(0x8c566, field_open)
e.stub(0x8c5c9, field_frame)
e.fatal_box('E', calls)
for addr, tag, regs in ((0x12b2d3, 'C', ('eax', 'edx')), (0x12b2eb, 'H', ()), (0x12b3ed, 'S', ()),
                        (0x425f2, 'I', ()), (0x3f358, 'R', ()), (0x3f09f, 'M', ('eax', 'edx')),
                        (0x3f181, 'N', ('eax', 'edx')), (0x6998c, 'D', ('eax',))):
    e.record(addr, tag, calls, regs=regs)


def inside(i):
    """A point strictly inside button i (as the table stands), or near."""
    x0, y0, x1, y1 = (((e.u16(TABLE[0] + i * 12 + k) ^ 0x8000) - 0x8000) for k in (0, 2, 4, 6))
    if r.random() < 0.8 and x1 - x0 > 1 and y1 - y0 > 1:
        return r.randrange(x0 + 1, x1), r.randrange(y0 + 1, y1)
    return r.choice([x0, x1, x0 + 1, r.randrange(320)]) & 0xffff, r.choice([y0, y1, y1 - 1, r.randrange(200)]) & 0xffff


def mouse_script(first, last, n):
    s = []
    for _ in range(n):
        k = r.random()
        if k < 0.7:
            x, y = inside(r.randrange(first, last + 1))
        elif k < 0.8:
            x, y = inside(0)
        else:
            x, y = r.randrange(320), r.randrange(200)
        b = r.choice([1, 1, 1, 0, 2])
        s.append((b, x, y))
        if r.random() < 0.5:
            s.append((0, x, y))
    return s


def case(n):
    del calls[:]
    del script[:]
    del field[:]
    stopped[0] = False
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    font = r.choice([4, 4, 3, r.randrange(5)])
    kind = r.choice(['face', 'attrs', 'attrs', 'skills', 'skills', 'frame', 'frame', 'select', 'step', 'step',
                     'buttons', 'buttons', 'buttons', 'name', 'run', 'run', 'close'])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(BACK, bytes(fill(seed ^ 2, 64000)))
    e.write(PLAYER, bytes(fill(seed ^ 3, 0x300)))
    e.write(CLASSREC, bytes(fill(seed ^ 4, 0x100)))
    e.write(WORK, bytes(0x10000))
    e.write(TABLE[0], TABLE0)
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
    face = r.choice(FACEFILES)
    fb = art(face)
    e.write(FACEAT, fb + bytes(0x8000 - len(fb)))
    e.write(CURAT, CUST09 + bytes(0x1000 - len(CUST09)))
    e.write(SKAT, CHAR03I1 + bytes(0x1000 - len(CHAR03I1)))
    e.write(REFAT, CHAR05I1 + bytes(0x3000 - len(CHAR05I1)))
    pokes = []

    def w(a, size, v):
        v &= (1 << (8 * size)) - 1
        pokes.append('%x:%d:%x' % (a, size, v))
        for k in range(size):
            e.w8(a + k, (v >> (8 * k)) & 0xff)
    w(0x1889f0, 4, r.getrandbits(32))
    w(0x46c, 4, r.getrandbits(32))
    w(0x190be4, 4, e.u32(0x46c) - r.choice([0, 3, 5, 6, 7, 100]))
    w(0x12da44, 2, r.choice([8, 9, 10, 11]))
    w(0x12b508, 1, r.choice([0x92, 0x91, r.randrange(1, 256)]))
    # the player: a name or none, race, sex, face, reflexes, attributes,
    # skills; the class: its 12 skills, +4, +34h, its attributes
    w(PLAYER, 1, r.choice([0, 0x41, 0]))
    w(PLAYER + 0x43, 1, r.randrange(8))
    w(PLAYER + 0x40, 2, r.getrandbits(16))
    w(PLAYER + 0x80, 1, r.choice([0, 1, 5, 9, r.randrange(10), 10, 11, 0xff]))
    w(PLAYER + 0x82, 1, r.choice([0, 1, 2, 3, 4, r.randrange(5)]))
    for i in range(8):
        w(PLAYER + 0x20 + 2 * i, 2, r.choice([r.randrange(10, 101), 50, 100, r.getrandbits(16)]))
        w(PLAYER + 0x30 + 2 * i, 2, r.randrange(10, 101))
    for i in range(0x23):
        w(PLAYER + 0x9d + 6 * i, 2, r.choice([0, 0, r.randrange(3, 60), r.getrandbits(16)]))
    for i in range(0x1b):
        # the equipped items (+16Fh): none (random pointers would be followed)
        w(PLAYER + 0x16f + 4 * i, 4, 0)
    skills = r.sample(range(0x23), 12)
    for i, s in enumerate(skills):
        w(CLASSREC + 0x10 + i, 1, s)
    w(CLASSREC + 4, 2, r.getrandbits(16))
    for i in range(8):
        w(CLASSREC + 0x3a + 2 * i, 2, r.choice([r.randrange(10, 76), 50, 75, 95]))
    for g in range(3):
        w(0x190dea + 2 * g, 2, r.choice([0, 0, 1, 6, r.randrange(7)]))
        w(0x190df0 + 2 * g, 2, r.randrange(12) if r.random() < 0.9 else r.getrandbits(16))
        w(0x190de4 + 2 * g, 2, r.choice([e.u16(0x18801e + (2 + 3 * g + k) * 12) for k in range(3)] + [r.randrange(200)]))
    for i in range(12):
        w(0x190cee + i, 1, r.choice([e.u8(PLAYER + 0x9d + 6 * skills[i]), r.getrandbits(8)]))
    w(0x190d64, 2, r.choice([0, 0, 1, r.randrange(15), r.getrandbits(16)]))
    w(0x190d6a, 2, r.choice([e.u16(0x18801e + (0x14 + k) * 12) + 1 for k in range(8)] + [r.randrange(200)]))
    w(0x190be8, 4, 0)
    w(0x196270, 1, r.choice([0, 4, r.randrange(8)]))
    w(0x196274, 1, r.choice([0, 8, r.randrange(10)]))
    w(0x196279, 1, r.choice([0, 0, 1]))
    w(0x1940d5, 1, r.getrandbits(8))
    w(0x147964, 1, r.getrandbits(8))
    mode = r.choice([1, 2, 4, 8, 0x10, 0xff, 0, 6, 0x1e])
    w(0x1aa41a, 1, mode)
    w(0x1aa410, 4, FACEAT)
    w(0x195b5c, 4, CURAT)
    w(0x195b60, 4, SKAT)
    w(0x1aa414, 4, REFAT)
    w(0x195be8, 4, BACK)
    arg = '-'
    if kind == 'face':
        res, ret = run(0x9117a)
    elif kind == 'attrs':
        res, ret = run(0x91247)
    elif kind == 'skills':
        res, ret = run(0x914c8)
    elif kind == 'frame':
        script.append((r.choice([0, 1, 1, 2]), r.choice([0x107, 0x108, 0x12c, 0x12d, r.randrange(320)]),
                       r.choice([0xac, 0xad, 0xc0, 0xc1, r.randrange(200)])))
        arg = '%x,%x,%x' % script[0]
        res, ret = run(0x90c3a)
    elif kind == 'select':
        i = r.choice(list(range(16)) + [0xffffffff])
        arg = '%x' % i
        res, ret = run(0x9169b, eax=i)
    elif kind == 'step':
        i = r.randrange(0xe, 0x14)
        arg = '%x' % i
        res, ret = run(0x91817, eax=i)
    elif kind == 'buttons':
        first, last, m2 = r.choice([(0x21, 0x22, 2), (0x14, 0x20, 4), (2, 0x13, 8), (0x23, 0x27, 0x10), (0, 0x27, 0xff)])
        w(0x1aa41a, 1, m2)
        if m2 == 4:
            e.call(0x91b80, eax=r.randrange(8))
            # what 91B80 wrote, as pokes (the test writes them too)
            for a in (0x190d70, 0x190d6a, 0x188186, 0x18818a, 0x188192, 0x188196):
                w(a, 2, e.u16(a))
        script.extend(mouse_script(first, last, r.choice([1, 3, 6, 12])))
        if m2 == 0xff and r.random() < 0.5:
            # the reflexes drawn 77h right and 35h up on the summary: their
            # buttons are hit there
            for _ in range(r.choice([1, 2, 4])):
                x, y = inside(r.randrange(0x23, 0x28))
                if r.random() < 0.4:
                    # just inside the left or right edge (a shift one off
                    # lands on it)
                    x = r.choice([127, 191, 128])
                script.insert(r.randrange(len(script) + 1), (1, (x + 0x77) & 0xffff, (y - 0x35) & 0xffff))
        arg = '%x %x %s' % (first, last, ' '.join('%x,%x,%x' % s for s in script))
        res, ret = run(0x90fa1, eax=first, edx=last)
    elif kind == 'close':
        for a in (0x1aa410, 0x195b60, 0x195b5c, 0x1aa414, 0x195be8):
            w(a, 4, r.choice([0, 0x97979797]))
        res, ret = run(0x90e79)
    elif kind == 'run' and r.random() < 0.6:
        # through every screen: the name, OK on the face, each attribute
        # selected and raised twice, OK; six points to each skill group,
        # OK; a reflex, OK; OK on the summary (a few states perturbed)
        s = [(0, 10, 10)]
        ok = [(0, 280, 180), (1, 280, 180), (0, 280, 180)]
        s += [(0, 100, 100)] + ok
        for k in range(8):
            s += [(1, 20, 30 + 22 * k), (0, 20, 30 + 22 * k)]
            for _ in range(2):
                s += [(1, 50, 24 + 22 * k), (0, 50, 24 + 22 * k)]
        s += ok
        for y in (35, 84, 133):
            s += [(1, 234, y), (0, 234, y)] * 7
        s += ok + [(1, 150, 160), (0, 150, 160)] + ok + ok
        for _ in range(r.choice([0, 0, 1, 3])):
            i = r.randrange(len(s))
            s[i] = (r.choice([0, 1]), r.randrange(320), r.randrange(200))
        script.extend(s)
        field.append(1)
        arg = '%s / %s' % (' '.join('%x,%x,%x' % s for s in script), ' '.join('%x' % v for v in field))
        res, ret = run(0x9063d)
    else:
        script.extend(mouse_script(0, 0x27, r.choice([1, 4, 10, 30])))
        field.extend(r.choice([[0, 0, 1], [1], [0, 0, 0, 0], [0, 1, 0, 1]]))
        if kind == 'name':
            w(0x1aa41a, 1, 1)
            arg = '%s / %s' % (' '.join('%x,%x,%x' % s for s in script), ' '.join('%x' % v for v in field))
            res, ret = run(0x53a89, eax=PLAYER, edx=0x1f, ebx=0x90c3a)
        else:
            arg = '%s / %s' % (' '.join('%x,%x,%x' % s for s in script), ' '.join('%x' % v for v in field))
            res, ret = run(0x9063d)
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x44000)),
           fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(PLAYER, 0x300)), fnv(e.read(CLASSREC, 0x100)),
           fnv(e.read(0x12b500, 0x10)), fnv(e.read(0x147960, 0x10))]
    return 'generate %d %x %d %s %s | %s | %s | %s | %s %x | %s' % (
        n, seed, font, kind, face, ' '.join(pokes) or '-', arg, ' ; '.join(calls) or '-', res, ret & 0xffffffff,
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
