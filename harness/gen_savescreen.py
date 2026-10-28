"""The save and load screen (loadsave.c 7B222..7B9A0; src/savescreen.rs,
tests/savescreen.rs) on a booted machine:
gen_savescreen.py FALL.EXE GAME_DIR [seed] [count].

Each case runs 7B222 (or one of its parts: 7B75C the drawing, 7B5AF a
slot's button, 7B624 the act, 7B72D cancel) with LOAD00I0.IMG and
SAVE00I0.IMG handed out by the 6CB53 stub, the screen and the thumbnails'
and names' buffers random, the fonts loaded, and:
- the six slots: each of savex\\image.raw and savex\\savename.txt opens
  (9DC59: a handle 10h + slot) or not (-1); a read (A00CB) fills its
  buffer with fill(seed ^ (40h | slot)) (a thumbnail) or a name (letters
  from fill(seed ^ (80h | slot)), cut at a length from its first byte);
- the mouse: each 12B136 takes the next (buttons, x, y); once spent the
  buttons read 0;
- the keys: each CDD81 (the frame shown) sets the next key (or none); the
  13th frame stops the run (bound);
- the box (3EC2A) answers the case's [19966C];
- aim block 1 (40 cases after the random ones, own stream): 7B222 with
  LOAD00I0.IMG or SAVE00I0.IMG not found (6CB53 gives 0; the writes'
  `nofile:NAME`).
Stubbed and logged: 6CB53, 9DC59, A00CB, 9DEA7, 12B136, 69938, CDD81,
3EC2A, 7A638, 7A983. Real: the checked copies, free, the picture copies,
the centred text, the lines, the key edges (7D068), the text field's
set-up (8C566) and sprintf.

Line: savescreen n seed addr eax edx ebx ecx | writes | images names
answer | mouse | keys | calls | result | digests: the screen, DGROUP, the
colours, the scan codes and their latches, the heap, the font's state,
XnGine's pen, the thumbnails and the names (with the box's text), and
the mouse's state (12AC00: the buttons, enter's act flag, x and y).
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
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
r = random.Random(SEED)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, THUMBS, NAMES, FONTBASE, ARROW = 0x1E00000, 0x1E20000, 0x1E30000, 0x1E70000, 0x1E40000
FILES = {'load00i0.img': 0x1E10000, 'save00i0.img': 0x1E1FC00}
DATA = {n: open(os.path.join(ARENA2, n.upper()), 'rb').read() for n in FILES}
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
KEYS, LATCH = 0x142308, 0x190484
LIMIT = 12
BUTTONS = []
for i in range(14):
    b = e.read(0x187a90 + 0xc * i, 0xc)
    BUTTONS.append(tuple(int.from_bytes(b[k:k + 2], 'little', signed=True) for k in (0, 2, 4, 6)))

calls = []
state = {'mouse': [], 'keys': [], 'frames': 0, 'images': 0, 'names': 0, 'answer': 1, 'seed': 0, 'nofile': None}

for a, regs in [(0x69938, ('eax', 'edx', 'ebx')), (0x7a638, ('eax', 'edx')), (0x7a983, ('eax',))]:
    e.record(a, '%x' % a, calls, regs=regs)


def cstr(a):
    s = b''
    while e.u8(a) != 0 and len(s) < 64:
        s += bytes([e.u8(a)])
        a += 1
    return s.decode('latin-1')


def name_bytes(seed, slot):
    b = fill(seed ^ (0x80 | slot), 0x20)
    n = b[0] % 0x1f
    return bytes(0x61 + (x % 26) for x in b[1:n + 1]) + bytes(0x20 - n)


def load(m):
    name = cstr(m.reg('eax')).lower()
    v = 0 if state['nofile'] == name else FILES.get(name, 0)
    calls.append('6cb53 %x %x %x' % (m.reg('eax'), m.reg('edx'), v))
    m.set_reg('eax', v)


e.stub(0x6cb53, load)


def opened(m):
    path = cstr(m.u32(m.reg('esp') + 4))
    slot = ord(path[4]) - 0x30 if len(path) > 4 else 0
    which = 'images' if path.lower().endswith('image.raw') else 'names'
    v = 0x10 + slot if 0 <= slot < 6 and state[which] >> slot & 1 else 0xffffffff
    calls.append('9dc59 %s %x %x' % (path, m.u32(m.reg('esp') + 8), v))
    state['open'] = (which, slot)
    m.set_reg('eax', v)


e.stub(0x9dc59, opened)


def read(m):
    h, buf, n = m.reg('eax'), m.reg('edx'), m.reg('ebx')
    which, slot = state['open']
    data = fill(state['seed'] ^ (0x40 | slot), n) if which == 'images' else name_bytes(state['seed'], slot)[:n]
    calls.append('a00cb %x %x %x' % (h, buf, n))
    e.write(buf, bytes(data))
    m.set_reg('eax', n)


e.stub(0xa00cb, read)


def close(m):
    calls.append('9dea7 %x' % m.reg('eax'))
    m.set_reg('eax', 0)


e.stub(0x9dea7, close)


def mouse(m):
    calls.append('12b136')
    if state['mouse']:
        b, x, y = state['mouse'].pop(0)
        m.w8(0x12ac00, b)
        m.w16(0x12ac04, x & 0xffff)
        m.w16(0x12ac06, y & 0xffff)
    else:
        m.w8(0x12ac00, 0)


e.stub(0x12b136, mouse)


def frame(m):
    calls.append('cdd81 %x' % m.reg('eax'))
    state['frames'] += 1
    if state['frames'] > LIMIT:
        e.bounded = 'cdd81'
        m.uc.emu_stop()
        return
    if state['keys']:
        k = state['keys'].pop(0)
        if k is not None:
            m.w8(KEYS + k[0], k[1])


e.stub(0xcdd81, frame)


def box(m):
    calls.append('3ec2a %x %x %s' % (m.reg('eax'), m.reg('edx'), cstr(m.reg('eax'))))
    m.w8(0x19966c, state['answer'])


e.stub(0x3ec2a, box)


def point(t, edge=False):
    x0, y0, x1, y1 = t
    if edge:
        return r.choice([x0, x1, x0 + 1, x1 - 1]), r.choice([y0, y1, y0 + 1, y1 - 1])
    return r.randrange(x0 + 1, max(x0 + 2, x1)), r.randrange(y0 + 1, max(y0 + 2, y1))


def clicks():
    out = []
    for _ in range(r.randrange(0, 6)):
        if r.random() < 0.2:
            out.append((0, r.randrange(0, 320), r.randrange(0, 200)))
        x, y = point(r.choice(BUTTONS), r.random() < 0.15)
        b = r.choice([1, 1, 2, 0])
        out.append((b, x, y))
        if r.random() < 0.5:
            out.append((0, x, y))
    return out


writes = []


def case(n, aim=None):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    state['seed'] = seed
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(THUMBS, bytes(fill(seed ^ 2, 6 * 4000)))
    e.write(NAMES, bytes(fill(seed ^ 3, 0xd800)))
    e.write(ARROW, bytes(fill(seed ^ 4, 100)))
    e.write(KEYS, bytes(0x100))
    e.write(LATCH, bytes(0x100))
    for name, at in FILES.items():
        e.write(at, DATA[name])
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
    del writes[:]

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    w(0x143550, 4, SCREEN)
    w(0x147954, 4, THUMBS)
    w(0x195c44, 4, NAMES)
    w(0x195be4, 4, ARROW)
    w(0x195aa4, 4, r.getrandbits(32))
    w(0x196279, 1, r.choice([0, 0, 1]))
    w(0x12ac02, 1, r.choice([0, 0, 0, 1]))
    w(0x190d16, 1, r.getrandbits(8))
    w(0x12b508, 1, r.getrandbits(8))
    state['images'] = r.choice([0, 0x3f, r.getrandbits(6), r.getrandbits(6)])
    state['names'] = r.choice([state['images'], 0x3f, r.getrandbits(6)])
    state['answer'] = r.choice([1, 1, 2, 0])
    state['nofile'] = None
    save = r.choice([0, 1, 1])
    if aim is not None:
        # a picture that doesn't load (6CB53 gives 0): the screen draws from
        # address 0 and its end frees only what isn't 0
        state['nofile'] = r.choice(sorted(FILES))
        writes.append('nofile:%s' % state['nofile'])
    addr = aim if aim is not None else r.choice([0x7b222] * 6 + [0x7b75c, 0x7b5af, 0x7b624, 0x7b72d])
    eax, edx, ebx, ecx = save, 0, 0, 0
    if addr == 0x7b75c:
        edx, ebx = r.getrandbits(6), r.randrange(0, 6)
    elif addr == 0x7b5af:
        eax, edx, ebx, ecx = r.randrange(0, 14), save, r.randrange(0, 6), r.getrandbits(6)
    elif addr == 0x7b624:
        eax, edx, ebx = r.getrandbits(32), save, r.randrange(0, 6)
    if addr != 0x7b222:
        # the screen's pictures as 7B222 leaves them loaded
        w(0x195be8, 4, FILES['load00i0.img'])
        w(0x195b5c, 4, FILES['save00i0.img'])
    mouse_script = clicks()
    keys = []
    for _ in range(r.randrange(0, 8)):
        keys.append(None if r.random() < 0.4 else (r.choice([0xf, 0xf, 1, 0x1c, 0x1c, 0, r.randrange(0, 0x80)]),
                                                     r.choice([1, 1, 0])))
    b0, x0, y0 = (r.choice([0, 0, 1]), *point(r.choice(BUTTONS), r.random() < 0.2))
    w(0x12ac00, 1, b0)
    w(0x12ac04, 2, x0)
    w(0x12ac06, 2, y0)
    state['mouse'] = list(mouse_script)
    state['keys'] = list(keys)
    state['frames'] = 0
    try:
        v = e.call(addr, eax=eax, edx=edx, ebx=ebx, ecx=ecx, budget=400_000_000)
        result = 'ok' if addr in (0x7b222, 0x7b75c) else 'ok %x' % v
    except emu.Bound:
        result = 'bound'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(KEYS, 0x100)), fnv(e.read(LATCH, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
           fnv(e.read(0x12da00, 0x100)), fnv(e.read(0x142928, 8)), fnv(e.read(THUMBS, 6 * 4000)),
           fnv(e.read(NAMES, 0xd800)), fnv(e.read(0x12ac00, 8))]
    print('savescreen %d %x %x %x %x %x %x | %s | %x %x %x | %s | %s | %s | %s | %s' % (
        n, seed, addr, eax, edx, ebx, ecx, ' '.join(writes), state['images'], state['names'], state['answer'],
        ' '.join('%x,%x,%x' % (b, x & 0xffff, y & 0xffff) for b, x, y in mouse_script) or '-',
        ' '.join('-' if k is None else '%x,%x' % k for k in keys) or '-',
        ' ; '.join(calls) or '-', result, ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
# aim block 1 (own stream; the lines above unchanged): 7B222 with one of its
# pictures missing
r = random.Random(SEED * 1000 + 1)
for n in range(40):
    case(count + n, 0x7b222)
