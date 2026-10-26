"""The modal message box 3EC2A run whole on a booted machine (src/msgbox.rs
`open`, tests/boxrun.rs): gen_boxrun.py FALL.EXE GAME_DIR [seed] [count].

Each case opens a box of a random text (printable characters, no expander
codes, with the box's own F8h..FDh codes among them) of a random kind (1
a notice, 2 a typed answer, 4 closed from outside, 5 buttons, others and
words with high bits now and then; sometimes a box is already open). Real
art: the fonts, SPOP.RCI / MPOP.RCI (a style made current by 3F630) and
BUTTONS.RCI at [195B90]. Everything of text.c runs for real: 3EC2A, 3D9B1,
3DCF4, the buttons 3F71B, the loop 3F25E, its frame 3F358, the hit test
3F89F, the close 3F557, the mode stack 7D0DA / 7D12D and 7D068.

Stubbed and logged: 4FF57, 81425, 6987B, 69938, 5F50B; 12B136, the mouse
read, lets the buttons go ([12AC00] cleared); 8C5C9 answers from the
case's list (then 0); CDD81 logs a digest of the whole 320 x 200 screen
and, as input arriving between frames, sets the case's next event (the
buttons [12AC00], x, y and a few scan codes' states: enter, escape, the
buttons' keys, 1Dh/2Dh/2Ah); on the eighth frame it clears the mode
[196274] so a box nobody closes ends there.

Line: boxrun n seed text kind style | writes | text hex | events | typed | calls | result |
digests: the screen, DGROUP, the colours, the mouse, the scan codes, the heap.
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
# the expander's bounds (a box code's operand byte can be '_' or '=')
bound.text(e)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, FONTBASE, SPOP, MPOP, BUTTONS, TEXT = 0x1E00000, 0x1E10000, 0x1E30000, 0x1E40000, 0x1E48000, 0x1E50000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
RCI = [open(os.path.join(ARENA2, f), 'rb').read() for f in ('SPOP.RCI', 'MPOP.RCI', 'BUTTONS.RCI')]
NBUTTONS = len(RCI[2]) // 0x200
LIMIT = 8
KEYS = 0x142308
# the scan codes an event sets: enter, escape, the buttons' keys (picked
# from these) and 4FF57's three
CODES = [0x1c, 0x01, 0x15, 0x31, 0x2e, 0x1d, 0x2d, 0x2a]

calls = []
script = {'events': [], 'typed': [], 'frames': 0}
for a, regs in ((0x4ff57, ('eax',)), (0x81425, ()), (0x6987b, ()), (0x69938, ('eax', 'edx', 'ebx')),
                (0x5f50b, ())):
    e.record(a, '%x' % a, calls, regs=regs)


def mouse(m):
    calls.append('12b136')
    m.w8(0x12ac00, 0)


def typed(m):
    v = script['typed'].pop(0) if script['typed'] else 0
    calls.append('8c5c9 %x' % v)
    m.set_reg('eax', v)


def present(m):
    script['frames'] += 1
    calls.append('cdd81 %x %08x' % (m.reg('eax'), fnv(m.read(SCREEN, 64000))))
    if script['frames'] == LIMIT:
        m.w8(0x196274, 0)
    if script['events']:
        b, x, y, keys, held, rel = script['events'].pop(0)
        m.w8(0x12ac00, b)
        m.w16(0x12ac04, x)
        m.w16(0x12ac06, (y + (m.u16(0x195f38) if rel else 0)) & 0xffff)
        for c, v in zip(CODES, keys):
            m.w8(KEYS + c, v)
        if held is not None:
            m.w8(0x196279, held)


e.stub(0x12b136, mouse)
e.stub(0x8c5c9, typed)
e.stub(0xcdd81, present)

TEXT_CHARS = [c for c in range(0x20, 0x7f) if chr(c) not in '%_=']


def text_bytes(r):
    """A text: characters with the box's codes among them, NUL-ended."""
    out = bytearray()
    for _ in range(r.choice([1, 3, 8, 20, 40, r.randrange(1, 120), r.randrange(100, 400)])):
        k = r.random()
        if k < 0.88:
            out.append(r.choice(TEXT_CHARS))
        elif k < 0.91:
            out += bytes([0xf9, r.choice([0, 1, 2, 3, 4, 4])])
        elif k < 0.93:
            out += bytes([0xfa, r.getrandbits(8) | 1])
        elif k < 0.95:
            out += bytes([0xfb, r.randrange(1, 0x100)])
        elif k < 0.98:
            out.append(r.choice([0xfc, 0xfd]))
        else:
            out.append(0xf8)
    return bytes(out) + b'\0'


def event(r):
    b = r.choice([0, 0, 0, 1, 1, 2, 3, r.getrandbits(8)])
    x = r.choice([r.randrange(0, 320), r.randrange(0x60, 0xe0), r.randrange(0x60, 0xe0), r.getrandbits(16)])
    y = r.choice([r.randrange(0, 200), r.randrange(0x50, 0xa0), r.getrandbits(16)])
    keys = [1 if r.random() < p else 0 for p in (0.15, 0.08, 0.1, 0.1, 0.1, 0.3, 0.3, 0.3)]
    return b, x, y, keys, None, 0


def aimed_event(r):
    """A click with nothing held, on or beside a button's edge: x by the
    lefts of one, two or three buttons, y relative to the buttons' y
    [195F38]."""
    left = r.choice([0x60, 0x70, 0x90, 0xb0, 0xc0])
    x = left + r.choice([-1, 0, 1, 0x10, 0x1f, 0x20, 0x21])
    y = r.choice([-1, 0, 1, 8, 0xf, 0x10, 0x11])
    keys = [0] * 8
    return r.choice([1, 1, 2, 0]), x & 0xffff, y & 0xffff, keys, r.choice([0, 0, 0, 1]), 1


def case(n, r, aim=False):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(0x1ff0000, bytes(fill(seed ^ 0x7f7f, 0x10000)))
    e.write(KEYS, bytes(0x100))
    e.write(0x190484, bytes(0x100))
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
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.write(SPOP, RCI[0])
    e.write(MPOP, RCI[1])
    e.write(BUTTONS, RCI[2])
    w(0x199648, 4, SPOP)
    w(0x19964c, 4, MPOP)
    style = r.choice([0, 0, 1])
    w(0x143550, 4, SCREEN)
    e.call(0x3f630, eax=style)
    w(0x195b90, 4, BUTTONS)
    w(0x12b508, 1, r.getrandbits(8))
    w(0x12b504, 1, r.getrandbits(8))
    w(0x1940d4, 1, r.getrandbits(8))
    w(0x1940d5, 1, r.getrandbits(8))
    w(0x1940d6, 1, r.choice([0, 0, r.getrandbits(8)]))
    w(0x178a08, 2, r.choice([e.u16(0x178a08), 0x100, 0xc0, 0x60, 0x20, r.getrandbits(16)]))
    w(0x196270, 1, 0 if r.random() < 0.95 else r.randrange(1, 6))
    mode = r.choice([0, 0, 1, 7, 10, 0x15, 8, r.getrandbits(8)])
    w(0x196274, 1, mode)
    w(0x196272, 1, r.getrandbits(8))
    depth = r.choice([0, 0, 1, 2, 5])
    w(0x1a5a52, 2, depth)
    for k in range(depth):
        w(0x1a53e8 + 2 * k, 2, r.getrandbits(16))
    w(0x19626f, 1, r.getrandbits(8))
    pics = [r.randrange(1, NBUTTONS + 1) for _ in range(3)]
    nb = r.choice([1, 2, 3, 3])
    for k in range(3):
        w(0x19608f + k, 1, pics[k] if k < nb else 0)
    for k in range(3):
        w(0x196033 + k, 1, r.choice([0, 0x15, 0x31, 0x2e, 0x1c]))
    w(0x195f2e, 2, r.choice([0, 0, 0, 1, 2, 5, r.getrandbits(16)]))
    w(0x195f34, 2, r.choice([0xc8, 0xa0, r.randrange(0, 200), r.getrandbits(16)]))
    w(0x1959ac, 4, r.getrandbits(32))
    w(0x12ac00, 1, r.choice([0, 0, 1, 2]))
    w(0x12ac04, 2, r.randrange(0, 320))
    w(0x12ac06, 2, r.randrange(0, 200))
    for c in CODES:
        if r.random() < 0.1:
            w(KEYS + c, 1, 1)
        if r.random() < 0.1:
            w(0x190484 + c, 1, 1)
    kind = r.choice([1, 1, 1, 2, 2, 4, 5, 5, 5, 0, 3, 0x105, 0x10001, 0xff]) if not aim else r.choice([5, 5, 5, 1])
    if aim:
        if r.random() < 0.5:
            # scan code 0 down: a button whose key is 0 has none
            w(KEYS, 1, 1)
        # the button left from before (kind 5 clears it), the BIOS ticks
        w(0x196271, 1, r.getrandbits(8))
        w(0x46c, 4, r.getrandbits(32))
        w(0x470, 4, r.getrandbits(32))
    txt = text_bytes(r)
    if aim and r.random() < 0.15:
        # texts either side of 1000h characters (3EC2A's work blocks)
        txt = bytes(r.choice(TEXT_CHARS) for _ in range(r.choice([0xfff, 0x1000, 0x1001]))) + b'\0'
        w(0x178a08, 2, 0x100)
    at = TEXT + r.randrange(0, 0x100)
    k = r.random()
    if k < 0.02:
        w(0x143550, 4, 0x1ff0000 + r.randrange(0, 0x10000))
    elif k < 0.04:
        w(0x195b90, 4, 0x1fff000 + r.randrange(0, 0x1000))
    elif k < 0.05:
        at = 0x2000000 - len(txt) + r.randrange(1, len(txt) + 1)
        txt = txt[:0x2000000 - at]
    e.write(at, txt)
    if aim:
        script['events'] = [aimed_event(r) for _ in range(r.randrange(1, 8))]
    else:
        script['events'] = [event(r) for _ in range(r.choice([0, 1, 2, 4, 6, r.randrange(12)]))]
    script['typed'] = [r.choice([0, 0, 0, 1, r.getrandbits(8)]) for _ in range(r.randrange(6))]
    script['frames'] = 0
    events = ' '.join('%x,%x,%x,%s,%s,%d' % (b, x, y, ''.join(map(str, keys)), '-' if held is None else '%x' % held, rel)
                      for b, x, y, keys, held, rel in script['events']) or '-'
    typed_s = ' '.join('%x' % v for v in script['typed']) or '-'
    try:
        e.call(0x3ec2a, eax=at, edx=kind, budget=200_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    except emu.Bound:
        result = 'bound'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x12ac00, 0x10)), fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000))]
    print('boxrun %d %x %x %x %x | %s | %s | %s | %s | %s | %s | %s' % (
        n, seed, at, kind, style, ' '.join(writes), txt.hex(), events, typed_s, ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r)
# aimed (their own stream): clicks by the buttons' edges with nothing
# held (the input code between frames noting [196279] let go), scan code
# 0 down
ar = random.Random(0x3EC2A)
for n in range(count, count + 120):
    case(n, ar, True)
