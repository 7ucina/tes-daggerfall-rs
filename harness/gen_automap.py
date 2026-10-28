"""The automap 26904 run whole on the scene session (harness/scene.py:
Privateer's Hold, a dungeon; a block in a town after it), as the Engine
runs it (src/automap.rs, tests/automap.rs): its set-up, the frames 26D8D
with the 3D map 27035 (the objects through 83EDF, XnGine's frame 12A870
for real), the grid 28A6E, the buttons (17A02C) and the arrow keys, the
notes, the close.

Stubbed on both sides and logged: the mouse cursor (12B2EB hide, 12B3ED
show, 12B2D3 draw), the screenshot key 13A52, the sounds 69938, the
note's text 7CA1F, the note's editor 8C2D7 (it writes the case's text
into the buffer), the town map 27A10 and its pan/click 2814E/28547.
12B136 (the mouse read) puts the case's next mouse in place ([12AC00],
x, y); CDD81 (a frame shown) logs a digest of the screen and sets the
next frame's arrow keys and escape; the spin on escape (26C8D) lets it
go ("release"); 2747E's buffer for 13F4B is logged as the stack left it
("B hex": below the view the pick leaves it untouched, and the port is
fed it). Each case runs at most LIMIT frames: on the last escape
is pressed.

Each case restores the session, moves the camera by small offsets and
sets the map's state: the first view done or not ([17A11D] with the eye,
pitch, heading and bob), the cheat that shows everything ([195AE8] bit
10h), the automap object made beforehand (27515) with random notes and
a picked object now and then, the marks of the blocks seen (fill(mseed)
& mmask) and the redraw flag [1A949D] (the frame's view leaves it clear;
set now and then).

Lines:
  case N | dx dz first eye pitch heading bob cheat redraw mseed mmask cy
    initnote tail clock | notes HEX | pick P | hide O,V;... | ys O,V;... | text T |
    events E;... | <calls ...> | ok|fault|exit|hang |
    dg <digest> xn <digest> notes <digest> objs <digest>
  aimed                       (the aimed cases follow)
  start REGION LOCATION t     (the blocks after the first)
  building                    (a building's map follows: each case has
    `| bld SPEC` after its events, the objects `building` makes and its
    writes, and ` recs <digest>` at the end, those objects whole)
`cy` the camera's y set (or -), `initnote` a note shown from before
([196DAC] the first note's text), `tail` the notes' last byte (+7FFh),
`clock` the BIOS clock [46C] (bit 3 blinks the pick), then XnGine's
[C5404] and [136911] as set, the player's place [195CB8] (an object, or
0), a seed for the objects' +2Fh (and kind 6's +24h) (`perturb`, 0 none)
and whether [190DE8] is left at the notes' start, `objs` the world's objects' headers (47h
bytes each, pre-order), `hide` objects
whose +15h word is set to V (bits 200h/400h).

    gen_automap.py FALL.EXE GAME_DIR [seed [count]]"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from scene import Scene  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402

BUDGET = 400_000_000
# the automap object's marks of the blocks seen: +847h to its end (2800h)
MARKS = 0x2800 - 0x847
AIMED = 40
LIMIT = 4
CAMERA = 0x195AA4
KEYS = 0x142308
ARROWS = (0x4B, 0x4D, 0x48, 0x50)
XN, XN_END = 0xC0000, 0x160000
DG, DG_END = 0x170000, 0x1B6000
# zeroed before the digests: the C runtime's start-up stack (residue of the
# DOS start-up, as tests/turns.rs masks it) and the pointer 13F4B keeps to
# its caller's buffer (a stack address: the port's is walk.rs's
# CLICK_BUF); the DOS model's last read length, and XnGine's 132F64 the
# town scene's set-up leaves (Engine::scene_at's set-up differs there:
# a frame of the view writes it, the automap's town path doesn't)
MASKED_DG = ((0x1B53D8, 0x1B5520), (0x196484, 0x196488))
MASKED_XN = ((0xC0BA8, 0xC0BAC), (0x132F64, 0x132F68))
# the buttons' rectangles (17A02C: x0, y0, x1, y1, strictly inside)
BUTTONS = [(0x4e, 0xab, 0x68, 0xbd), (0x69, 0xab, 0x7d, 0xbd), (0x7e, 0xab, 0x92, 0xbd), (0x95, 0xab, 0xa9, 0xbd),
           (0xaa, 0xab, 0xbe, 0xbd), (0xc1, 0xab, 0xd5, 0xbd), (0xd6, 0xab, 0xea, 0xbd), (0xed, 0xab, 0x101, 0xbd),
           (0x102, 0xab, 0x116, 0xbd), (0x119, 0xab, 0x13f, 0xbd), (0, 0, 0x13f, 0xaa), (0, 0xbe, 0x13f, 0xc7)]
STARTS = [(23, 0, 't', 4)]


class Run:
    def __init__(self, s):
        self.s, self.e = s, s.e
        self.calls = []
        self.events = []
        self.mouse = (0, 0, 0)
        self.text = b''
        self.frames = 0
        e = self.e
        for a, tag, regs, pop in ((0x12b2eb, 'H', (), 0), (0x12b3ed, 'S', (), 0),
                                  (0x12b2d3, 'C', ('eax', 'edx'), 0), (0x13a52, 'K', (), 0),
                                  (0x69938, 'snd', ('eax', 'edx', 'ebx'), 0),
                                  (0x27a10, 'town', (), 0), (0x2814e, 'tpan', ('eax',), 0),
                                  (0x28547, 'tclick', (), 0)):
            e.record(a, tag, self.calls, regs=regs, pop=pop)
        e.stub(0x7ca1f, self.note_text)
        e.stub(0x8c2d7, self.editor)
        e.stub(0x12b136, self.read_mouse)
        e.stub(0xcdd81, self.present)
        e.uc.hook_add(UC_HOOK_CODE, self.release, begin=0x26c8d, end=0x26c8d)
        e.uc.hook_add(UC_HOOK_CODE, self.stale, begin=0x274b7, end=0x274b7)

    def stale(self, uc, addr, size, _):
        # 2747E's call of 13F4B: its 12h-byte local as the stack left it (the
        # pick leaves it untouched below the view; the port is fed it)
        self.e.flush_logs()
        self.calls.append('B %s' % self.e.read(self.e.reg('ebx'), 0x12).hex())

    def note_text(self, m):
        self.calls.append('T %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                                m.stack_arg(0)))
        m.pop_args = 4

    def editor(self, m):
        self.calls.append('E %x' % m.reg('eax'))
        m.write(m.reg('eax'), self.text + b'\0')
        m.pop_args = 8

    def read_mouse(self, m):
        b, x, y = self.mouse
        m.w8(0x12ac00, b)
        m.w16(0x12ac04, x)
        m.w16(0x12ac06, y)

    def present(self, m):
        self.frames += 1
        self.calls.append('F %08x' % fnv(self.s.screen()))
        if os.environ.get('AM_RAW'):   # a debugging aid: each frame raw
            with open('%s.%d.raw' % (os.environ['AM_RAW'], self.frames), 'wb') as fh:
                fh.write(self.s.screen())
        if os.environ.get('AM_PNG'):   # a debugging aid: each frame as a picture
            self.s.png('%s.%d.png' % (os.environ['AM_PNG'], self.frames))
        ev = self.events.pop(0) if self.events else (0, 0, 0, 0, 0)
        b, x, y, arrow, esc = ev
        if self.frames >= LIMIT:
            esc = 1
        self.mouse = (b, x, y)
        for i, c in enumerate(ARROWS):
            m.w8(KEYS + c, 1 if arrow == i + 1 else 0)
        m.w8(KEYS + 1, esc)

    def release(self, uc, addr, size, _):
        if self.e.u8(0x142309):
            self.e.flush_logs()
            self.calls.append('release')
            self.e.w8(0x142309, 0)


def event(r):
    """The next frame's input: a mouse (on a button now and then), an
    arrow key, escape."""
    k = r.random()
    if k < 0.6:
        # the note and map-click buttons more often (they need a pick)
        x0, y0, x1, y1 = r.choice(BUTTONS + [BUTTONS[10], BUTTONS[11]] * 3)
        x, y = r.randrange(x0 + 1, x1), r.randrange(y0 + 1, y1)
    else:
        x, y = r.randrange(0, 320), r.randrange(0, 200)
    b = r.choice([0, 0, 1, 1, 2, 3])
    arrow = r.choice([0, 0, 0, 1, 2, 3, 4])
    esc = 1 if r.random() < 0.08 else 0
    return b, x, y, arrow, esc


def s32(v):
    return v - 2**32 if v & 0x80000000 else v


def aimed_event(r, aim, k):
    """An aimed case's frame input: the turn, slice, note and map-click
    buttons, clicked at their edges (one inside) now and then."""
    if aim == 'slice':
        # every frame a slice button, inside (the camera at the slice's
        # edge: some press tests it)
        x0, y0, x1, y1 = BUTTONS[r.choice([7, 8])]
        return 1, r.randrange(x0 + 1, x1), r.randrange(y0 + 1, y1), 0, 0
    if aim == 'notes':
        # the note button pressed (first, third and fourth frames), inside
        x0, y0, x1, y1 = BUTTONS[11]
        b = 0 if k == 1 else 1
        return b, r.randrange(x0 + 1, x1), r.randrange(y0 + 1, y1), 0, 0
    if aim == 'turn':
        i = r.choice([5, 6])
    elif aim == 'blink':
        i = r.choice([10, 11, 10])
    else:
        i = r.choice([10, 1, 2, 3, 3, 4, 5, 6])
    x0, y0, x1, y1 = BUTTONS[i]
    x = r.choice([x0 + 1, x1 - 1, r.randrange(x0 + 1, x1), x0, x1])
    y = r.choice([y0 + 1, y1 - 1, r.randrange(y0 + 1, y1), y0, y1])
    return r.choice([1, 1, 2, 0]), x, y, 0, 0


def notes(r, ids):
    """A notes block: word id (an object's, or another), its text."""
    out = bytearray()
    for _ in range(r.choice([0, 1, 2, 4])):
        i = r.choice(ids) if ids and r.random() < 0.7 else r.getrandbits(16)
        t = bytes(r.randrange(0x41, 0x7b) for _ in range(r.randrange(1, 20)))
        out += i.to_bytes(2, 'little') + t + b'\0'
    return bytes(out)


def objects(e):
    """The world's objects' first 47h bytes (their headers: the flags,
    the cached +2Fh), pre-order."""
    out = bytearray()

    def walk(o, depth):
        while o and depth < 16 and len(out) < 0x47 * 4000:
            out.extend(e.read(o, 0x47))
            walk(e.u32(o + 0x3f), depth + 1)
            o = e.u32(o + 0x37)
    walk(e.u32(0x195ac4), 0)
    return bytes(out)


def world(e):
    """The world's objects, pre-order (as `objects` walks them)."""
    out = []

    def walk(o, depth):
        while o and depth < 16 and len(out) < 4000:
            out.append(o)
            walk(e.u32(o + 0x3f), depth + 1)
            o = e.u32(o + 0x37)
    walk(e.u32(0x195ac4), 0)
    return out


def perturb(e, seed):
    """Each object's +2Fh dword from fill(seed) (6 bytes each), and a kind
    6's +24h word from the next two when its byte +23h is FFh."""
    objs = world(e)
    f = fill(seed, 6 * len(objs))
    for i, o in enumerate(objs):
        e.w32(o + 0x2f, int.from_bytes(f[6 * i:6 * i + 4], 'little'))
        if e.u8(o) == 6 and e.u8(o + 0x23) == 0xff:
            e.w16(o + 0x24, int.from_bytes(f[6 * i + 4:6 * i + 6], 'little'))


def kind6(e):
    """The world's kind-6 objects (pre-order, as found)."""
    out = []

    def walk(o, depth):
        while o and depth < 12 and len(out) < 400:
            if e.u8(o) == 6:
                out.append(o)
            walk(e.u32(o + 0x3f), depth + 1)
            o = e.u32(o + 0x37)
    walk(e.u32(0x195ac4), 0)
    return out


def building(e, rng):
    """A building's map in the dungeon's scene: [1789FA] 2 (the objects
    walked from the camera's parent's children, none filtered as unseen)
    and two new children of the camera's parent at the camera: a kind 38h
    with its models inline at +47h (+1Bh of them, now and then over FFh)
    and a kind 2Bh with a list (count +47h, pointer +4Ch) and, half the
    time, its own model (+1Dh/+1Bh); the models' y (+28h) at the slice's
    reach (64h, one in or out) or inside, past the first 8 far out.
    Returns the objects made (address, extra size) and the line's spec:
    `c PARENT SIZE OBJ` for each made (8DCE3), `w ADDR HEX` for each
    write, in order."""
    spec = []

    def write(a, b):
        e.write(a, bytes(b))
        spec.append('w %x %s' % (a, bytes(b).hex()))
    write(0x1789FA, [2])
    cam = e.u32(CAMERA)
    parent = e.u32(cam + 0x43)
    srcs = [o for o in kind6(e) if e.u16(o + 0x1D) not in (0, 0x3E6) and e.u16(o + 0x15) & 0x600 == 0]
    pos = e.read(cam + 7, 12)
    cy = s32(e.u32(cam + 0xB))
    made = []

    def records(buf, at, n):
        for i in range(n):
            src = rng.choice(srcs)
            r = at + i * 0x42
            buf[r:r + 2] = e.read(src + 0x1D, 2)
            buf[r + 2] = e.u8(src + 0x1B)
            # the byte after the variant (a byte: not part of it)
            buf[r + 3] = rng.randrange(0x100)
            # past the first 8, out of the slice (a long list)
            off = rng.choice([0x64, -0x64, 0x65, -0x65, 0x63, 0, -0x30]) if i < 8 else 0x1000
            buf[r + 0x28:r + 0x2C] = ((cy + off) & 0xFFFFFFFF).to_bytes(4, 'little')

    for kind in (0x38, 0x2B):
        n = rng.randrange(3, 7)
        # now and then a kind 38h with more than FFh (its count a word)
        if kind == 0x38 and rng.random() < 0.3:
            n += 0x100
        size = n * 0x42 if kind == 0x38 else 0x10 + n * 0x42
        o = e.call(0x8dce3, eax=parent, edx=0, ebx=size) & 0xFFFFFFFF
        spec.append('c %x %x %x' % (parent, size, o))
        made.append((o, size))
        buf = bytearray(e.read(o, 0x47 + size))
        buf[0] = kind
        buf[7:0x13] = pos
        buf[0x15:0x17] = b'\0\0'
        if kind == 0x38:
            buf[0x1B:0x1D] = n.to_bytes(2, 'little')
            records(buf, 0x47, n)
        else:
            # its own model (the switch falls through to kind 6's: the
            # model record at +47h overwrites the list's count and pointer,
            # so the next frame walks garbage) or none (+1Dh 0)
            src = rng.choice(srcs)
            buf[0x1B:0x1F] = e.read(src + 0x1B, 4) if rng.random() < 0.5 else b'\0\0\0\0'
            buf[1:7] = b'\0' * 6
            buf[0x23] = 0xFF
            buf[0x24:0x26] = b'\0\0'
            buf[0x47] = n
            buf[0x4C:0x50] = (o + 0x57).to_bytes(4, 'little')
            records(buf, 0x57, n)
        write(o, buf)
    return made, spec


def block(s, rng, count, first, aimed=False, force=None):
    e = s.e
    run = getattr(s, 'run', None) or Run(s)
    s.run = run
    for n in range(first, first + count):
        s.restore()
        del run.calls[:]
        run.frames = 0
        run.mouse = (0, 0, 0)
        if n == first:
            dx = dz = 0
            first_done, eye, pitch, heading, bob, cheat = 0, 0, 0, 0, 0, 0
        else:
            dx, dz = rng.randint(-200, 200), rng.randint(-200, 200)
            first_done = rng.choice([0, 1, 1])
            eye = rng.choice([0xFFFFFC00, 0xFFFFFA00, rng.randint(-0x900, 0x100) & 0xFFFFFFFF])
            pitch = rng.choice([0x80, 0x100, 0x180, 0x200, 0x200, rng.randrange(0, 0x800)])
            heading = rng.randrange(0, 0x800)
            bob = rng.choice([0, 1])
            cheat = rng.choice([0, 1, 1])
        aim = force or (rng.choice(['turn', 'slice', 'notes', 'hide', 'blink', 'arrow', 'edge']) if aimed else None)
        if aim == 'turn':
            first_done = 1
            heading = rng.choice([rng.randrange(0x3E0, 0x420), rng.randrange(0x7E0, 0x800), rng.randrange(0, 0x20)])
        cam = e.u32(CAMERA)
        cy = None
        if aim == 'slice':
            cy = (rng.choice([-0xC00, 0xC00]) + rng.choice([0, 0, 0, 0, -8, 8, -0x10, 0x10])) & 0xFFFFFFFF
            e.w32(cam + 0xB, cy)
        if aim == 'slice-edge':
            # the slice exactly at an end, one slice button pressed and let
            # go in turn
            cy = rng.choice([-0xC00, 0xC00]) & 0xFFFFFFFF
            e.w32(cam + 0xB, cy)
        e.w32(cam + 7, (e.u32(cam + 7) + dx) & 0xFFFFFFFF)
        e.w32(cam + 0xF, (e.u32(cam + 0xF) + dz) & 0xFFFFFFFF)
        e.w8(0x17A11D, first_done)
        if first_done:
            e.w32(0x190BFC, 0)
            e.w32(0x190C00, eye)
            e.w32(0x190C04, 0)
            e.w32(0x190BF0, pitch)
            e.w32(0x190BF4, heading)
            e.w8(0x196DB8, bob)
        e.w8(0x195AE8, (e.u8(0x195AE8) & ~0x10 | (0x10 if cheat else 0)) & 0xFF)
        # the redraw flag the frame's view leaves clear (set now and then)
        redraw = 1 if n % 9 == 4 else 0
        e.w8(0x1A949D, redraw)
        # the automap object made now, its marks of the blocks seen (28F56
        # flags their objects +15h bit 7), its notes, a picked object
        e.call(0x27515, budget=BUDGET)
        mseed = 0 if n == first else rng.getrandbits(32)
        mmask = rng.choice([0xFF, 0xFF, 0x55, 0x11, 0x01])
        if mseed:
            e.write(e.u32(0x196DA0) + 0x847, bytes(b & mmask for b in fill(mseed, MARKS)))
        objs = kind6(e) if n != first else []
        pick = rng.choice(objs) if objs and (rng.random() < 0.5 or aim in ('notes', 'blink')) else 0
        if aim == 'blink' and objs:
            def far(o):
                return abs(s32(e.u32(o + 7)) - s32(e.u32(cam + 7))) + abs(s32(e.u32(o + 0xF)) - s32(e.u32(cam + 0xF)))
            pick = rng.choice(sorted(objs, key=far)[:4])
        nb = notes(rng, [e.u16(o + 0x1F) for o in objs]) if n != first else b''
        if aim == 'notes' and pick:
            # a decoy whose id differs from the pick's above bit 11, then its own
            pid = e.u16(pick + 0x1F)
            nb = (pid ^ 0x1000).to_bytes(2, 'little') + b'decoy\0' + pid.to_bytes(2, 'little') + b'own\0' + nb
        data = e.u32(0x196DB4)
        e.write(data, nb + b'\0\0\0')
        tail = rng.randrange(1, 0x100) if aim == 'notes' else 0
        e.w8(data + 0x7FF, tail)
        e.w32(0x196DB0, pick)
        # a note shown from before ([190DE8] cleared by the screen)
        initnote = 1 if aim == 'notes' and rng.random() < 0.6 else 0
        e.w32(0x196DAC, data + 2 if initnote else 0)
        hide = []
        if aim == 'hide':
            for o in rng.sample(objs, min(len(objs), 12)):
                v = e.u16(o + 0x15) | rng.choice([0x200, 0x400])
                e.w16(o + 0x15, v)
                hide.append((o, v))
        # objects at the slice's reach (+0Bh at the camera's y +- 2BCh, or
        # one off)
        ys = []
        if aim == 'edge':
            camy = e.u32(cam + 0xB)
            for o in rng.sample(objs, min(len(objs), 4)):
                v = (camy + rng.choice([0x2BC, -0x2BC, 0x2BB, -0x2BD])) & 0xFFFFFFFF
                e.w32(o + 0xB, v)
                ys.append((o, v))
        # the player's place in the dungeon ([195CB8]: the arrow's parent
        # found from it), a stale note pointer [190DE8], the objects'
        # cached +2Fh (and kind 6's +24h heading) as frames before left them
        par = rng.choice(objs) if objs and (aim == 'arrow' or rng.random() < 0.3) else 0
        e.w32(0x195CB8, par)
        nat = 1 if n != first and rng.random() < 0.3 else 0
        if nat:
            e.w32(0x190DE8, e.u32(0x196DB4))
        ohs = rng.getrandbits(32) if n != first and rng.random() < 0.5 else 0
        if ohs:
            perturb(e, ohs)
        if aim == 'blink':
            e.w32(0x46C, (e.u32(0x46C) & ~8 | rng.choice([0, 8])) & 0xFFFFFFFF)
        # XnGine's heading bits and light scale as a frame may leave them
        if aimed:
            e.w32(0xC5404, rng.choice([0, 3]))
            e.w32(0x136911, rng.choice([0x1000, 0x800, rng.getrandbits(16)]))
        clock = e.u32(0x46C)
        run.text = bytes(rng.randrange(0x41, 0x7b) for _ in range(rng.choice([0, 3, 8]))) if n != first else b''
        run.events = [event(rng) for _ in range(LIMIT)] if n != first else []
        if aim == 'slice-edge':
            x0, y0, x1, y1 = BUTTONS[rng.choice([7, 8])]
            run.events = [(1 - i % 2, rng.randrange(x0 + 1, x1), rng.randrange(y0 + 1, y1), 0, 0) for i in range(LIMIT)]
        elif aim:
            run.events = [aimed_event(rng, aim, i) for i in range(LIMIT)]
        for c in ARROWS + (1,):
            e.w8(KEYS + c, 0)
        e.w8(0x12AC00, 0)
        made = building(e, rng) if aim == 'building' else None
        xn0 = (e.u32(0xC5404), e.u32(0x136911))
        head ='case %d | %d %d %d %x %x %x %d %d %d %x %x %s %d %x %x %x %x %x %x %d | notes %s | pick %x | hide %s | ys %s | text %s | events %s' % (
            n, dx, dz, first_done, eye, pitch, heading, bob, cheat, redraw, mseed, mmask,
            '%x' % cy if cy is not None else '-', initnote, tail, clock, xn0[0], xn0[1], par, ohs, nat, nb.hex() or '-', pick,
            ';'.join('%x,%x' % h for h in hide) or '-', ';'.join('%x,%x' % h for h in ys) or '-',
            run.text.decode() or '-', ';'.join('%d,%d,%d,%d,%d' % ev for ev in run.events) or '-')
        if made is not None:
            head += ' | bld %s' % ' '.join(made[1])
        try:
            e.call(0x26904, budget=BUDGET)
            out = 'ok'
        except emu.GameExit:
            out = 'exit'
        except emu.Fault as x:
            out = 'fault %s' % x
        except emu.Hang:
            out = 'hang'
        if os.environ.get('AM_DUMP'):   # a debugging aid: DGROUP and XnGine's state raw
            with open('%s.%d.mem' % (os.environ['AM_DUMP'], n), 'wb') as fh:
                fh.write(e.read(XN, DG_END - XN))
        dg = bytearray(e.read(DG, DG_END - DG))
        for a, b in MASKED_DG:
            dg[a - DG:b - DG] = bytes(b - a)
        dg = fnv(bytes(dg))
        xn = bytearray(e.read(XN, XN_END - XN))
        for a, b in MASKED_XN:
            xn[a - XN:b - XN] = bytes(b - a)
        nd = fnv(e.read(e.u32(0x196DB4), 0x800)) if e.u32(0x196DB4) else 0
        od = fnv(objects(e))
        recs = ''
        if made is not None:
            recs = ' recs %08x' % fnv(b''.join(e.read(o, 0x47 + size) for o, size in made[0]))
        print('%s | %s | %s | dg %08x xn %08x notes %08x objs %08x%s' % (head, ' '.join(run.calls), out.split(' ')[0],
                                                                         dg, fnv(bytes(xn)), nd, od, recs), flush=True)
    return first + count


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 24
    sc = Scene(exe, game)
    n = block(sc, random.Random(seed), count, 0)
    # the aimed cases: the turn wrap, the slice's edges, notes with a decoy
    # id and a tail byte, hidden objects, the pick blinking
    print('aimed', flush=True)
    n = block(sc, random.Random(seed * 77 + 5), AIMED, n, aimed=True)
    for i, (region, location, kind, cases) in enumerate(STARTS):
        print('start %d %d %s' % (region, location, kind), flush=True)
        n = block(Scene(exe, game, start=(region, location, kind)), random.Random(seed * 1000 + i + 1), cases, n)
    # the slice exactly at -C00h / C00h with either button pressed (own stream,
    # after the rest; the dungeon's scene: outdoors in a town 26904 runs the
    # town map 27A10, which has no slice buttons)
    print('aimed', flush=True)
    n = block(sc, random.Random(seed * 77 + 6), 8, n, aimed=True, force='slice-edge')
    # a building's map (area 2: kinds 38h and 2Bh, their models at the
    # slice's reach), in the dungeon's scene (own stream, after the rest)
    print('building', flush=True)
    block(sc, random.Random(seed * 77 + 7), 16, n, aimed=True, force='building')


if __name__ == '__main__':
    main()
