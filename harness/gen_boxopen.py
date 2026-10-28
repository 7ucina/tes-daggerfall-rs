"""The message box's other openers run whole on a booted machine
(src/msgbox.rs `open_record`, `open_quest`, `open_named`;
tests/boxopen.rs): gen_boxopen.py FALL.EXE GAME_DIR [seed] [count].

- record: 3F09F, TEXT.RSC's record (3E8A8: 3D412 on [195D6C], 3DCF4);
- quest: 3EDF4, a quest's message (3EAB4: "<name>.qrc" of the quest's
  eight characters at +6, opened by 6CD6E into [195D6C] for 3D412, then
  closed and the handle put back);
- named: 3EEE0, the same for a bare name (copied into a quest record of
  its own on the stack);
- up: 3F181, 3F09F's box only put up (its loop left to the caller's
  frames) - a block of count/4 cases after the rest.
A box whose text runs past the box ([199650]) is shown a page at a time
(3E942: each page's own loop over the screen kept at [147954], then the
last page's). The records are real ones without expander codes (TEXT.RSC
and the QRC files of ARENA2), now and then an id the file lacks; kinds
as gen_boxrun's. TEXT.RSC is opened once (9DC59) before the cases; the
data paths are set so the QRC files open. Real art: the fonts,
SPOP.RCI / MPOP.RCI (a style made current by 3F630) and BUTTONS.RCI.

Stubbed and logged: 80637, 425F2, 4FF57, 81425, 6987B, 69938, 5F50B;
12B136 lets the buttons go; 8C5C9 answers from the case's list (then 0);
CDD81 logs a digest of the whole screen and sets the case's next event
(as gen_boxrun); every eighth frame it clears the mode [196274] so a box
nobody closes ends there.

Line: boxopen n seed op id kind style | writes | events | typed | calls |
result | digests: the screen, DGROUP, the colours, the mouse, the scan
codes, the heap, the scratch block.
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
bound.text(e)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, FONTBASE, SPOP, MPOP, BUTTONS, AREA, SCR = (0x1E00000, 0x1E10000, 0x1E30000, 0x1E40000, 0x1E48000,
                                                   0x1E50000, 0x1E60000)
NAME, QUEST, QNAME = AREA, AREA + 0x100, AREA + 0x200
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
RCI = [open(os.path.join(ARENA2, f), 'rb').read() for f in ('SPOP.RCI', 'MPOP.RCI', 'BUTTONS.RCI')]
NBUTTONS = len(RCI[2]) // 0x200
LIMIT = 8
RECORD = 0x3effa0   # 3EEE0's record on the stack ([ebp-58h] from the top)
KEYS = 0x142308
CODES = [0x1c, 0x01, 0x15, 0x31, 0x2e, 0x1d, 0x2d, 0x2a]


def records(path):
    b = open(path, 'rb').read()
    n = struct.unpack_from('<h', b, 0)[0] // 6
    dr = [struct.unpack_from('<HI', b, 2 + 6 * k) for k in range(n)]
    return [(i, b[a:z]) for (i, a), (_, z) in zip(dr, dr[1:]) if i != 0xffff]


def plain(t):
    return b'%' not in t and b'_' not in t and b'=' not in t


_rsc = records(os.path.join(ARENA2, 'TEXT.RSC'))
RSC = [(i, len(t)) for i, t in _rsc if plain(t)]
RSC_MISSING = sorted(set(range(0x10000)) - {i for i, _ in _rsc})
RSC_LONG = [i for i, n in RSC if 300 < n < 2000]
QRCS, QRC_LONG = [], []
for f in sorted(os.listdir(ARENA2)):
    if f.upper().endswith('.QRC') and len(f) == 12 and f[0] != '$':
        every = records(os.path.join(ARENA2, f))
        recs = [(i, t) for i, t in every if plain(t)]
        if recs:
            # (and ids it lacks)
            QRCS.append((f[:8], [i for i, _ in recs], [i for i in range(1000, 1100) if i not in {j for j, _ in every}]))
            QRC_LONG += [(f[:8], i) for i, t in recs if len(t) > 400]

calls = []
script = {'events': [], 'typed': [], 'frames': 0}
for a, regs in ((0x80637, ()), (0x425f2, ()), (0x4ff57, ('eax',)), (0x81425, ()), (0x6987b, ()),
                (0x69938, ('eax', 'edx', 'ebx')), (0x5f50b, ())):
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
    if script['frames'] % LIMIT == 0:
        m.w8(0x196274, 0)
    if script['events']:
        b, x, y, keys, held = script['events'].pop(0)
        m.w8(0x12ac00, b)
        m.w16(0x12ac04, x)
        m.w16(0x12ac06, y)
        for c, v in zip(CODES, keys):
            m.w8(KEYS + c, v)
        if held is not None:
            m.w8(0x196279, held)


e.stub(0x12b136, mouse)
e.stub(0x8c5c9, typed)
e.stub(0xcdd81, present)

# TEXT.RSC, opened once
e.write(NAME, b'ARENA2\\TEXT.RSC\0')
RSC_FD = e.call(0x9dc59, stack=[NAME, 0x200, 0])
e.w32(0x195d78, RSC_FD)


def event(r):
    b = r.choice([0, 0, 0, 1, 1, 2, 3])
    x = r.choice([r.randrange(0, 320), r.randrange(0x60, 0xe0)])
    y = r.choice([r.randrange(0, 200), r.randrange(0x50, 0xa0)])
    keys = [1 if r.random() < p else 0 for p in (0.15, 0.08, 0.1, 0.1, 0.1, 0.3, 0.3, 0.3)]
    return b, x, y, keys, r.choice([None, None, 0])


def case(n, r):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(AREA, bytes(0x1000))
    e.write(SCR, bytes(0x10000))
    e.write(KEYS, bytes(0x100))
    e.write(0x190484, bytes(0x100))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def text(at, b):
        e.write(at, b)
        writes.append('text:%x:%s' % (at, b.hex()))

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
    w(0x147954, 4, SCR)
    w(0x195d6c, 4, RSC_FD)
    text(0x1917e4, b'c:\\dagger\\arena2\\\0')
    text(0x191834, b'd:\\dagger\\arena2\\\0')
    w(0x12b508, 1, r.getrandbits(8))
    w(0x12b504, 1, r.getrandbits(8))
    w(0x1940d4, 1, r.getrandbits(8))
    w(0x1940d5, 1, r.getrandbits(8))
    w(0x1940d6, 1, r.choice([0, 0, r.getrandbits(8)]))
    w(0x178a08, 2, r.choice([e.u16(0x178a08), 0x100, 0xc0, 0x60, 0x120]))
    w(0x196270, 1, 0 if r.random() < 0.95 else r.randrange(1, 6))
    w(0x196274, 1, r.choice([0, 0, 1, 7, 10, 8]))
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
    w(0x195f2e, 2, r.choice([0, 0, 0, 1, 2, 5]))
    w(0x195f34, 2, r.choice([0xc8, 0xa0, r.randrange(0, 200)]))
    w(0x1959ac, 4, r.getrandbits(32))
    w(0x196295, 1, r.choice([0, 0, 0, 1]))
    w(0x12ac00, 1, r.choice([0, 0, 1, 2]))
    w(0x12ac04, 2, r.randrange(0, 320))
    w(0x12ac06, 2, r.randrange(0, 200))
    for c in CODES:
        if r.random() < 0.1:
            w(KEYS + c, 1, 1)
    kind = r.choice([1, 1, 1, 2, 4, 5, 5, 5, 0, 3, 0x105, 0x10005, 0xffff0005])
    w(0x196279, 1, r.choice([0, 0, 1]))
    op = r.choice(['record', 'record', 'quest', 'named'])
    if UP[0]:
        op = 'up'
    if STACK[0]:
        op = 'named'
    if op in ('record', 'up'):
        rid = r.choice([r.choice(RSC)[0], r.choice(RSC)[0], r.choice(RSC_LONG), r.choice(RSC_LONG),
                        r.choice(RSC_LONG), r.choice(RSC_MISSING)])
        args = dict(eax=rid, edx=kind)
        addr = 0x3f09f if op == 'record' else 0x3f181
    else:
        name, ids, missing = r.choice(QRCS)
        rid = r.choice([r.choice(ids), r.choice(ids), r.choice(missing)])
        if rid in missing:
            # 3D412's quiet 0 for a missing record leaves the quest file
            # open: the DOS model's next handle would then depend on the
            # cases before (LEAKCHECK); the quiet flag is kept off here
            w(0x196295, 1, 0)
        if r.random() < 0.4:
            name, rid = r.choice(QRC_LONG)
        if r.random() < 0.15:
            # a handle word past 7FFFh: put back as a signed word
            w(0x195d6c, 4, r.choice([0x8005, 0xfffe, 0x12345]))
        if op == 'quest':
            text(QUEST, bytes(4) + b'\0\0' + name.encode() + bytes(r.randrange(2)))
            args = dict(eax=QUEST, edx=rid, ebx=kind)
            addr = 0x3edf4
        else:
            text(QNAME, name.encode() + b'\0')
            args = dict(eax=QNAME, edx=rid, ebx=kind)
            addr = 0x3eee0
            if STACK[0]:
                # what a caller's frames left where 3EEE0's record lands:
                # its blank (the memset) is what makes +4 0, the bare name
                for i in range(0, 0x3c, 4):
                    w(RECORD + i, 4, r.getrandbits(32) | (0x10001 if i == 4 else 0))
    script['events'] = [event(r) for _ in range(r.choice([0, 1, 2, 4, 6, r.randrange(12)]))]
    script['typed'] = [r.choice([0, 0, 0, 1, r.getrandbits(8)]) for _ in range(r.randrange(6))]
    script['frames'] = 0
    events = ' '.join('%x,%x,%x,%s,%s' % (b, x, y, ''.join(map(str, keys)), '-' if held is None else '%x' % held)
                      for b, x, y, keys, held in script['events']) or '-'
    typed_s = ' '.join('%x' % v for v in script['typed']) or '-'
    try:
        e.call(addr, budget=400_000_000, **args)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    except emu.Bound:
        result = 'bound'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(0x12ac00, 0x10)), fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
           fnv(e.read(SCR, 0x10000))]
    print('boxopen %d %x %s %x %x %x | %s | %s | %s | %s | %s | %s' % (
        n, seed, op, rid, kind, style, ' '.join(writes), events, typed_s, ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


UP = [0]
STACK = [0]
for n in range(count):
    case(n, r)
UP[0] = 1
for n in range(count, count + count // 4):
    case(n, r)
# aim 1 (its own stream, after the cases above): 3EEE0 over a stack whose
# record was left nonzero by earlier frames (the game's case: 94FA8 opens a
# quest item's message from deep in a frame's calls)
UP[0] = 0
STACK[0] = 1
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count + count // 4, count + count // 4 + 40):
    case(n, ra)
