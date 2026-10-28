"""The town map 27A10 run whole on town scene sessions (harness/scene.py,
region 23 location 0, then Daggerfall city), as the Engine runs it (src/townmap.rs,
tests/townmap.rs): the notes file read and its clock written, the frames
27E4F (the town's cells, the labels 286F6, the player blinking), the
town's panel, the pans 2814E through the automap's buttons and the arrow
keys, a click 28547 (a note added, edited, picked, moved), the notes
written back. Then 28940 (the old map files pruned) on files of chosen
clocks.

Stubbed on both sides and logged: the mouse cursor (12B2EB hide, 12B3ED
show, 12B2D3 draw), the screenshot key 13A52, the sounds 69938, the
message 7CBA1, the note's editor 8C2D7 (it writes the case's text into
the buffer). 12B136 (the mouse read) puts the case's next mouse in place;
CDD81 (a frame shown) logs a digest of the screen and sets the next
frame's arrow keys and escape; the spin on escape (27D78) lets it go
("release"). Each case runs at most LIMIT frames: on the last escape is
pressed.

Each case restores the session and sets: the camera's place (in the
town's area, now and then on its edges or off it), the location's kind (now and then one with no map),
the clock [195BF4] and the BIOS clock's bit 3, a notes file (or none) of
a few notes about the player's cell, the frames' input and the editor's
text. The aimed cases at the end also set the first mouse read (B,X,Y
after the pick; otherwise nothing is pressed until the first frame).

Lines:
  start REGION LOCATION t     (the scene of the cases after it)
  case N | x z kind clock blink mouse picked [B,X,Y] | file NAME HEX|- | text T |
    events E;... | <calls ...> | ok|fault|exit|hang |
    dg <digest> notes <digest> file <digest>|- x <[12B508], 147960..>
  prune N | NAME,HEX;... | clock C | <calls ...> | ok|... |
    dg <digest> files NAME,<digest>;...

    gen_townmap.py FALL.EXE GAME_DIR [seed [count]]"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402

BUDGET = 200_000_000
LIMIT = 5
CAMERA = 0x195AA4
WORLD = 0x195AC4
LOCATION = 0x195BDC
KEYS = 0x142308
ARROWS = (0x4B, 0x4D, 0x48, 0x50)
DG, DG_END = 0x170000, 0x1B6000
NOTES = 0x195C44
HD_PATH = 0x1917E4
# zeroed before the digests: the C runtime's start-up stack (as
# tests/turns.rs masks it)
MASKED_DG = ((0x1B53D8, 0x1B5520),)
# the town buttons (17A0BC: x0, y0, x1, y1, strictly inside): the pans,
# the exit, the map
BUTTONS = [(0x69, 0xab, 0x7d, 0xbd), (0x7e, 0xab, 0x92, 0xbd), (0x95, 0xab, 0xa9, 0xbd), (0xaa, 0xab, 0xbe, 0xbd),
           (0x119, 0xab, 0x13f, 0xbd), (0, 0, 0x13f, 0xaa)]
# a small town, then Daggerfall city (wider and taller than the map's
# window: the cells' loops end at the window's edges)
STARTS = [(23, 0, 't'), (17, 1231, 't')]


def cstr(e, a):
    out = bytearray()
    while e.u8(a):
        out.append(e.u8(a))
        a += 1
    return out.decode('latin1')


class Run:
    def __init__(self, s):
        self.s, self.e = s, s.e
        self.calls = []
        self.events = []
        self.mouse = (0, 0, 0)
        self.text = b''
        self.frames = 0
        e = self.e
        for a, tag, regs in ((0x12b2eb, 'H', ()), (0x12b3ed, 'S', ()), (0x12b2d3, 'C', ('eax', 'edx')),
                             (0x13a52, 'K', ()), (0x69938, 'snd', ('eax', 'edx', 'ebx')), (0x7cba1, 'msg', ('eax',))):
            e.record(a, tag, self.calls, regs=regs)
        e.stub(0x8c2d7, self.editor)
        e.stub(0x12b136, self.read_mouse)
        e.stub(0xcdd81, self.present)
        e.uc.hook_add(UC_HOOK_CODE, self.release, begin=0x27d78, end=0x27d78)

    def editor(self, m):
        self.calls.append('E %x %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                                 m.stack_arg(0), m.stack_arg(1)))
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
        if os.environ.get('TM_PNG'):   # a debugging aid: each frame as a picture
            self.s.png('%s.%d.png' % (os.environ['TM_PNG'], self.frames))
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


def event(r, labels):
    """The next frame's input: a click on the map (on a label now and
    then), a button, an arrow key, escape."""
    k = r.random()
    if k < 0.45 and labels:
        x, y = r.choice(labels)
        x, y = x + r.randrange(-2, 12), y + r.randrange(-2, 9)
    elif k < 0.75:
        x, y = r.randrange(1, 0x13f), r.randrange(1, 0xaa)
    else:
        x0, y0, x1, y1 = r.choice(BUTTONS)
        x, y = r.choice([r.randrange(x0 + 1, x1), x0, x1]), r.choice([r.randrange(y0 + 1, y1), y0, y1])
    b = r.choice([0, 1, 1, 2, 2, 3])
    arrow = r.choice([0, 0, 0, 1, 2, 3, 4])
    esc = 1 if r.random() < 0.06 else 0
    return b, x & 0xffff, y & 0xffff, arrow, esc


def place(e):
    """The player's cell on the town's map (x, y), as 27E4F works it out."""
    cam, root, loc = e.u32(CAMERA), e.u32(WORLD), e.u32(LOCATION)

    def s(v):
        return v - 2**32 if v & 0x80000000 else v
    px = s((e.u32(cam + 7) - e.u32(root + 7)) & 0xffffffff) >> 6
    pz = s((e.u32(cam + 0xf) - e.u32(root + 0xf)) & 0xffffffff) >> 6
    return px, (e.u8(loc + 0x21) << 6) - pz - 1


def notes_file(r, e):
    """A notes file: a clock, then a few notes about the player's cell."""
    px, py = place(e)
    out = bytearray(r.getrandbits(32).to_bytes(4, 'little'))
    for _ in range(r.choice([0, 1, 2, 3, 5])):
        x = (px + r.randrange(-30, 30)) & 0xffff
        y = (py + r.randrange(-18, 18)) & 0xffff
        if r.random() < 0.15:
            # a word whose low byte is 0 (the notes' ends are tested by byte
            # in some walks, by word in others)
            x = (x & 0xff00) or 0x100
        if x == 0 and y == 0:
            x = 1
        t = bytes(r.randrange(0x41, 0x7b) for _ in range(r.randrange(1, 14)))
        out += x.to_bytes(2, 'little') + y.to_bytes(2, 'little') + t + b'\0'
    return bytes(out + b'\0' * r.choice([1, 2, 5]))


def written(s, name):
    k = s.d.key(name)
    return bytes(s.d.files[k]) if k in s.d.files else None


def others(e):
    """What lies outside DGROUP: the text colour [12B508] and the memory
    checker's call site (147960..147970)."""
    return '%02x%s' % (e.u8(0x12B508), e.read(0x147960, 0x10).hex())


def digests(e):
    dg = bytearray(e.read(DG, DG_END - DG))
    for a, b in MASKED_DG:
        dg[a - DG:b - DG] = bytes(b - a)
    return fnv(bytes(dg))


def run(e, addr):
    try:
        e.call(addr, budget=BUDGET)
        return 'ok'
    except emu.GameExit:
        return 'exit'
    except emu.Fault:
        return 'fault'
    except emu.Hang:
        return 'hang'


def block(s, rng, count, first, aimed=False):
    e = s.e
    run_ = getattr(s, 'run', None) or Run(s)
    s.run = run_
    for n in range(first, first + count):
        s.restore()
        del run_.calls[:]
        run_.frames = 0
        run_.mouse = (0, 0, 0)
        cam, root, loc = e.u32(CAMERA), e.u32(WORLD), e.u32(LOCATION)
        # the camera somewhere in the town's area (now and then on or past
        # its edges)
        wide, tall = e.u8(loc + 0x20) << 12, e.u8(loc + 0x21) << 12
        k = rng.random()
        if k < 0.1:
            dx, dz = rng.choice([0, -5, wide, wide + 9, -0x40000]), rng.choice([0, tall, -0x40000, 7])
        elif k < 0.4:
            # the window's edges: the player's cell 25h from the left, 26h
            # from the right, 14h (the cell under it 15h) from the top, 9
            # from the bottom - one either side now and then
            ex = rng.choice([0x25, 0x24, 0x26, (wide >> 6) - 1, (wide >> 6) - 2, rng.randrange(1, wide >> 6)])
            ez = rng.choice([0x15, 0x14, 0x16, 0, 1, 2, (tall >> 6) - 0x0A, rng.randrange(1, tall >> 6)])
            dx = (ex << 6) + rng.randrange(0, 0x40)
            # y = tall/64 - (z >> 6) - 1: z's cell from the y wanted
            dz = (((tall >> 6) - 1 - ez) << 6) + rng.randrange(0, 0x40)
        else:
            dx, dz = rng.randrange(1, wide), rng.randrange(1, tall)
        cx, cz = (e.u32(root + 7) + dx) & 0xffffffff, (e.u32(root + 0xf) + dz) & 0xffffffff
        e.w32(cam + 7, cx)
        e.w32(cam + 0xf, cz)
        kind = e.u8(loc + 0x22)
        if rng.random() < 0.25:
            kind = rng.choice([0, 3, 4, 4, 5, 7, 7, 8, 9, 0xA, 0xC])
        e.w8(loc + 0x22, kind)
        clock = rng.getrandbits(32)
        e.w32(0x195BF4, clock)
        blink = rng.choice([0, 8])
        e.w32(0x46C, (e.u32(0x46C) & ~8 | blink) & 0xffffffff)
        name = cstr(e, HD_PATH) + 'at%05d.atf' % (e.u32(e.u32(WORLD) + 0x1f) >> 16)
        data = notes_file(rng, e) if rng.random() < 0.75 else None
        aim = rng.choice(['stale', 'word']) if aimed else None
        first_mouse = None
        if aim == 'word':
            # a note whose word's low byte is 0, then notes on the map: one
            # of the later ones clicked first (2839E tests the word)
            px, py = place(e)
            out = bytearray(rng.getrandbits(32).to_bytes(4, 'little'))
            out += (((px & 0xff00) or 0x100) & 0xffff).to_bytes(2, 'little') + (py & 0xffff).to_bytes(2, 'little')
            out += b'zero\0'
            later = []
            for _ in range(rng.choice([1, 2, 3])):
                x, y = (px + rng.randrange(-20, 20)) & 0xffff, (py + rng.randrange(-10, 10)) & 0xffff
                later.append((x, y))
                out += x.to_bytes(2, 'little') + y.to_bytes(2, 'little')
                out += bytes(rng.randrange(0x41, 0x7b) for _ in range(rng.randrange(2, 8))) + b'\0'
            data = bytes(out + b'\0' * 2)
            x, y = rng.choice(later)
            lx, ly = (x - (px - 0x25)) * 2 + 10, (y - (py - 0x14)) * 2 + 10
            first_mouse = (rng.choice([1, 2]), (lx + rng.randrange(0, 4)) & 0xffff, (ly + rng.randrange(0, 4)) & 0xffff)
        elif aim == 'stale':
            # a left click on a pan button at the first read, the mouse
            # left held by the last screen: the screen clears it first
            x0, y0, x1, y1 = BUTTONS[rng.randrange(4)]
            first_mouse = (1, rng.randrange(x0 + 1, x1), rng.randrange(y0 + 1, y1))
        if data is not None:
            s.d.files[s.d.key(name)] = bytearray(data)
        # the labels' places for the clicks (as 27E4F would put them,
        # without the pan)
        px, py = place(e)
        left, top = px - 0x25, py - 0x14
        labels = []
        if data:
            p = 4
            while p + 4 < len(data) and data[p]:
                x = int.from_bytes(data[p:p + 2], 'little')
                y = int.from_bytes(data[p + 2:p + 4], 'little')
                labels.append(((x - left) * 2 + 10, (y - top) * 2 + 10))
                p += 4
                while data[p]:
                    p += 1
                p += 1
        run_.text = bytes(rng.randrange(0x41, 0x7b) for _ in range(rng.choice([0, 0, 3, 8])))
        run_.events = [event(rng, labels) for _ in range(LIMIT)]
        for c in ARROWS + (1,):
            e.w8(KEYS + c, 0)
        # the mouse and the pick as the last screen left them
        mouse = rng.choice([0, 0, 1, 2, 3])
        if aim == 'stale':
            mouse = rng.choice([1, 3])
        e.w8(0x12AC00, mouse)
        if first_mouse:
            run_.mouse = first_mouse
        picked = rng.choice([0, 0, 1, 2, 5])
        e.w32(0x196D94, picked)
        head = 'case %d | %x %x %x %x %x %x %x%s | file %s %s | text %s | events %s' % (
            n, cx, cz, kind, clock, blink, mouse, picked, ' %d,%x,%x' % first_mouse if first_mouse else '', name, data.hex() if data is not None else '-',
            run_.text.decode() or '-', ';'.join('%d,%d,%d,%d,%d' % ev for ev in run_.events))
        out = run(e, 0x27A10)
        nd = fnv(e.read(e.u32(NOTES), 50000))
        w = written(s, name)
        print('%s | %s | %s | dg %08x notes %08x file %s x %s' % (
            head, ' '.join(run_.calls), out, digests(e), nd, '%08x' % fnv(w) if w is not None else '-',
            others(e)), flush=True)
    return first + count


def prune(s, rng, count, first):
    e = s.e
    run_ = s.run
    hd = cstr(e, HD_PATH)
    for n in range(first, first + count):
        s.restore()
        del run_.calls[:]
        clock = rng.getrandbits(32)
        e.w32(0x195BF4, clock)
        files = []
        for _ in range(rng.choice([0, 1, 3, 5])):
            ext = rng.choice(['atf', 'amf'])
            name = '%sat%05d.%s' % (hd, rng.randrange(0, 100000), ext)
            age = rng.choice([0, 0x1fa40, 0x1fa41, rng.getrandbits(32), rng.randrange(0, 0x40000)])
            data = ((clock - age) & 0xffffffff).to_bytes(4, 'little') + bytes(rng.randrange(0, 8))
            s.d.files[s.d.key(name)] = bytearray(data)
            files.append((name, data))
        out = run(e, 0x28940)
        left = ';'.join('%s,%s' % (nm, '%08x' % fnv(written(s, nm)) if written(s, nm) is not None else '-')
                        for nm, _ in files) or '-'
        print('prune %d | %s | clock %x | %s | %s | dg %08x files %s' % (
            n, ';'.join('%s,%s' % (nm, d.hex()) for nm, d in files) or '-', clock, ' '.join(run_.calls), out,
            digests(e), left), flush=True)
    return first + count


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 60
    n = 0
    for i, start in enumerate(STARTS):
        print('start %d %d %s' % start, flush=True)
        sc = Scene(exe, game, start=start)
        n = block(sc, random.Random(seed + 1000 * i), count, n)
        if i == 0:
            n = prune(sc, random.Random(seed * 31 + 7), max(10, count // 4), n)
    # aimed (own stream, after the rest): the first mouse read a left click
    # on a pan with the last screen's mouse held; a note whose word's low
    # byte is 0 ahead of the one clicked
    print('start %d %d %s' % STARTS[0], flush=True)
    sc = Scene(exe, game, start=STARTS[0])
    block(sc, random.Random(seed * 1000 + 77), 16, n, aimed=True)


if __name__ == '__main__':
    main()
