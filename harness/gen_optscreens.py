"""The options screen's handlers and sub-screens (options.c 4374C..44CA0;
src/optscreens.rs, tests/optscreens.rs) on a booted machine:
gen_optscreens.py FALL.EXE GAME_DIR [seed] [count].

Each case calls one routine (a handler of the options screen, the
controls, details or joystick screen, or one of their drawers) with the
screen random, the options screen's saved screen random, the real
pictures (CNFG*.IMG/CIF at fixed addresses, handed out by the 6CB53 stub
by name), the settings, the controls' block and bindings, the joystick's
axes and buttons, and two scripts:
- the mouse: each 12B136 (the mouse read) takes the next (buttons, x, y);
  once the script is spent the buttons read 0;
- the keys: each CDD81 (the frame shown) sets the next key (or none);
  the 13th frame stops the run (bound: the screens run on until a
  handler answers).
Stubbed and logged: 434F2, 7B222, 7DDC9, 4FF57, 698AF, 12A2D0, 12A274,
6CB53, 12B136, 8059B, 69938, CDD81, 152D00, 152C40, CE88D, CE8A0 (writes
the case's two sensitivities), 6CE0D, A0B42, 9DEA7, 3EC2A; the spin on
escape 43E0F lets escape go. Real: the checked memcpy/memset, free, the
picture copies, fills and the centred text.

Line: optscreens n seed addr eax edx | writes | mouse | keys | calls |
result | digests: the screen, DGROUP, the colours, the scan codes, the
heap, the font's state, XnGine's joystick and mouse words (152A00..40).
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
count = int(sys.argv[4]) if len(sys.argv) > 4 else 900
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, SAVED, SET, FONTBASE = 0x1E00000, 0x1E40000, 0x1E60000, 0x1E70000
FILES = {'cnfg00i0.img': 0x1E10000, 'cnfg00i1.img': 0x1E20000, 'cnfg01i0.img': 0x1E28000,
         'cnfg02i0.img': 0x1E30000, 'cnfg03i0.img': 0x1E31000, 'cnfg04i0.img': 0x1E32000,
         'cnfg05i0.cif': 0x1E36000, 'cnfg06i0.img': 0x1E3A000}
DATA = {n: open(os.path.join(ARENA2, n.upper()), 'rb').read() for n in FILES}
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
KEYS = 0x142308
LIMIT = 12


def table(base, n):
    out = []
    for i in range(n):
        b = e.read(base + 0xc * i, 0xc)
        out.append(tuple(int.from_bytes(b[k:k + 2], 'little', signed=True) for k in (0, 2, 4, 6)))
    return out


OPTS, CTRL, DET, JOY = table(0x17b790, 10), table(0x17b808, 0x2a), table(0x17ba0c, 7), table(0x17ba60, 6)

calls = []
state = {'mouse': [], 'keys': [], 'frames': 0, 'sens': (0, 0)}

for a, regs in [(0x434f2, ()), (0x7b222, ('eax',)), (0x7ddc9, ('eax',)), (0x4ff57, ('eax',)),
                (0x698af, ('eax',)), (0x12a2d0, ('eax', 'edx', 'ebx', 'ecx')), (0x12a274, ('eax', 'edx')),
                (0x8059b, ()), (0x69938, ('eax', 'edx', 'ebx')), (0x152d00, ()), (0x152c40, ()),
                (0xce88d, ('eax', 'edx')), (0xa0b42, ('eax', 'edx', 'ebx')), (0x3ec2a, ('eax', 'edx'))]:
    e.record(a, '%x' % a, calls, regs=regs)
e.record(0x6ce0d, '6ce0d', calls, regs=('eax',), ret=lambda: 0x77)
e.record(0x9dea7, '9dea7', calls, regs=('eax',), ret=lambda: 0)


def cstr(a):
    s = b''
    while e.u8(a) != 0 and len(s) < 64:
        s += bytes([e.u8(a)])
        a += 1
    return s.decode('latin-1')


def load(m):
    name = cstr(m.reg('eax')).lower()
    v = 0 if state.get('nofile') == name else FILES.get(name, 0)
    calls.append('6cb53 %x %x %x' % (m.reg('eax'), m.reg('edx'), v))
    m.set_reg('eax', v)


e.stub(0x6cb53, load)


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


def sens(m):
    calls.append('ce8a0 %x %x' % (m.reg('eax'), m.reg('edx')))
    m.w8(m.reg('eax'), state['sens'][0])
    m.w8(m.reg('edx'), state['sens'][1])


e.stub(0xce8a0, sens)


def spin(uc, a, size, _):
    if e.u8(KEYS + 1) != 0:
        calls.append('spin %x' % a)
        e.w8(KEYS + 1, 0)


e.uc.hook_add(emu.UC_HOOK_CODE, spin, begin=0x43e0f, end=0x43e0f)

# the routines and how often
HANDLERS = [0x4374c, 0x43783, 0x437b7, 0x437f1, 0x43818, 0x4384d, 0x43883, 0x438df, 0x43958, 0x43978,
            0x43eda, 0x43f64, 0x443c9, 0x443f2, 0x4441b, 0x4449c, 0x4451d, 0x4456a, 0x44593, 0x44990,
            0x44ae5, 0x44b1c, 0x44b53, 0x44b8a, 0x44ca0]
# (no value returned: EAX is left over)
VOID = {0x4374c, 0x43783, 0x437b7, 0x437f1, 0x43818, 0x4384d, 0x438df, 0x43958, 0x43978, 0x43b55, 0x441b6,
        0x4478b}
SCREENS = [0x43990, 0x43b55, 0x43cd6, 0x43f9c, 0x441b6, 0x445b5, 0x4478b, 0x449d8]


def point(t, edge=False):
    x0, y0, x1, y1 = t
    if edge:
        return r.choice([x0, x1, x0 + 1, x1 - 1]), r.choice([y0, y1, y0 + 1, y1 - 1])
    return r.randrange(x0 + 1, max(x0 + 2, x1)), r.randrange(y0 + 1, max(y0 + 2, y1))


def click_on(tab, done=None):
    """A click script over the table, ending (usually) on the `done`
    button (the table index that answers)."""
    out = []
    for _ in range(r.randrange(0, 5)):
        if r.random() < 0.2:
            out.append((0, r.randrange(0, 320), r.randrange(0, 200)))
        x, y = point(r.choice(tab), r.random() < 0.15)
        b = r.choice([1, 1, 2, 4, 0])
        out.append((b, x, y))
        if r.random() < 0.5:
            out.append((0, x, y))
    if done is not None and r.random() < 0.85:
        x, y = point(tab[done])
        out += [(0, x, y), (1, x, y)]
    return out


def edges(addr, w, mouse_script, keys):
    """The third stream: a picture not found (0 from 6CB53), mouse and
    joystick inputs at their bounds, bindings by the input names' first
    entries."""
    if r.random() < 0.2:
        state['nofile'] = r.choice(sorted(FILES))
        writes.append('nofile:%s' % state['nofile'])
    if r.random() < 0.3:
        w(0x195eb0 + r.randrange(0x26), 1, r.randrange(0xc0, 0xd6))
    w(0x12ac04, 2, r.choice([r.randrange(0x7e, 0x88), r.randrange(0x50, 0x60), r.randrange(0x88, 0x110)]))
    for a in (0x152a20, 0x152a24):
        w(a, 4, r.choice([0x800, -0x800, 0x801, -0x801, 0x7ff, -0x7ff, 0, r.randrange(-0x2000, 0x2000)]))
    w(0x152a02, 1, r.choice([1, 1, 2]))
    w(0x152a30, 1, r.choice([0, 0, 0, 1]))
    w(0x152a31, 1, r.choice([0, 0, 0, 1]))
    for i, (b, x, y) in enumerate(mouse_script):
        if b and r.random() < 0.3:
            mouse_script[i] = (r.choice([8, 0x10, 6, 0xfe, 3, 5]), x, y)


writes = []


def case(n, aim=None):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(SAVED, bytes(fill(seed ^ 3, 64000)))
    e.write(0x1ff0000, bytes(fill(seed ^ 0x7f7f, 0x10000)))
    e.write(KEYS, bytes(0x100))
    e.write(0x190484, bytes(0x100))
    for name, at in FILES.items():
        e.write(at, DATA[name])
    e.write(SET, bytes(fill(seed ^ 2, 0x10)))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    # (the options screen's frame has selected font 4)
    e.call(0x12DB50, eax=4)
    del writes[:]

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    w(0x143550, 4, SCREEN)
    w(0x199710, 4, SAVED)
    w(0x195bf8, 4, SET)
    w(0x195aa4, 4, r.getrandbits(32))
    w(0x196271, 1, r.choice([0, 1, 1, 2]))
    w(0x196279, 1, r.choice([0, 0, 1]))
    # the controls' block
    w(0x195e7a, 1, r.choice([0, 1, 1, r.getrandbits(8)]))
    w(0x195e7b, 1, r.choice([r.randrange(0, 0x10), r.randrange(0, 0x10) | 0x80, r.getrandbits(8)]))
    w(0x195e7c, 1, r.randrange(0, 0x10))
    w(0x195e7d, 1, r.randrange(0, 0x10))
    w(0x195e7e, 1, r.choice([1, 2, 2, 0, r.getrandbits(8)]))
    w(0x195e80, 2, r.choice([0xa, 0x14, 0x28, r.getrandbits(16)]))
    binds = list(range(2, 0x54))
    r.shuffle(binds)
    binds = binds[:0x26]
    for i in range(0x26):
        v = binds[i]
        if r.random() < 0.03:
            v = binds[r.randrange(0x26)]
        elif r.random() < 0.05:
            v = r.choice([0xc8, 0xc9, 0xca, 0xcb, 0xcc, 0xcd, 0xce, 0xcf, 0xd4])
        w(0x195eb0 + i, 1, v)
    # the joystick
    w(0x152a02, 1, r.choice([1, 1, 2, 0]))
    w(0x152a30, 1, r.choice([0, 0, 0, 1]))
    w(0x152a31, 1, r.choice([0, 0, 0, 1]))
    for a in (0x152a20, 0x152a24):
        w(a, 4, r.choice([0, r.randrange(-0x1000, 0x1000), r.choice([0x800, -0x800, 0x801, -0x801, 0x7ff, -0x7ff]),
                          r.getrandbits(32)]))
    w(SET, 2, r.getrandbits(16))
    w(SET + 2, 2, r.getrandbits(16))
    w(SET + 4, 2, r.getrandbits(16))
    state['sens'] = (r.getrandbits(8), r.getrandbits(8))
    writes.append('ce8a0:%x:%x' % state['sens'])

    addr = aim if isinstance(aim, int) else r.choice(HANDLERS + SCREENS + SCREENS)
    if aim == 'axes':
        addr = 0x43990
    if aim == 'edges':
        addr = r.choice([0x43990, 0x43990, 0x43990, 0x44b8a, 0x4441b, 0x4449c, 0x4384d, 0x43958, 0x43b55, 0x43cd6,
                         0x43f9c, 0x445b5, 0x4478b, 0x449d8])
    eax = edx = 0
    tab = {0x43cd6: CTRL, 0x43990: CTRL, 0x43f9c: DET, 0x445b5: JOY, 0x449d8: JOY}.get(addr, OPTS + DET + JOY)
    done = {0x43cd6: 41, 0x43f9c: 6, 0x445b5: 5, 0x449d8: 1}.get(addr)
    mouse_script = click_on(tab, done)
    keys = []
    for _ in range(r.randrange(0, 6)):
        keys.append(None if r.random() < 0.5 else (r.choice([1, 1, 0x10, 0x1e, 0x44, 0, r.randrange(0, 0x54), r.randrange(0, 0x80)]),
                                                     r.choice([1, 1, 0])))
    if addr == 0x43990:
        eax = r.randrange(0, 0x26) if aim != 'edges' else r.choice([5, 6, 7, r.randrange(0, 0x26)])
        if aim == 'axes':
            eax = r.randrange(0, 6)
        edx = FILES['cnfg00i0.img']
    elif addr == 0x43b55:
        eax = r.choice([0xffffffff, r.randrange(0, 0x26)])
        edx = FILES['cnfg00i0.img']
    elif addr == 0x441b6:
        eax = FILES['cnfg01i0.img']
        w(0x195b5c, 4, FILES['cnfg02i0.img'])
        w(0x195b60, 4, FILES['cnfg03i0.img'])
    elif addr in (0x4478b, 0x449d8):
        eax = r.choice([0, 1])
        edx = FILES['cnfg04i0.img']
        w(0x195b5c, 4, FILES['cnfg05i0.cif'])
        w(0x195b60, 4, FILES['cnfg06i0.img'])
    elif addr == 0x44ca0:
        eax = r.randrange(0, 0x26)
    if addr in (0x43cd6, 0x43990) or r.random() < 0.3:
        w(KEYS + 1, 1, r.choice([0, 0, 1]))
    if addr == 0x43cd6:
        w(0x199708, 4, 0)
    # the mouse as the routine starts
    b0, x0, y0 = (r.choice([0, 0, 1]), *point(r.choice(tab), r.random() < 0.2))
    if r.random() < 0.3:
        x0 = r.randrange(-20, 340)
    w(0x12ac00, 1, b0)
    w(0x12ac04, 2, x0)
    w(0x12ac06, 2, y0)
    if isinstance(aim, int):
        # pointers at the top of memory, keys past the names' table, the
        # mouse far out
        top = lambda: 0x2000000 - r.choice([1, 2, 4, 8, 0xc, 0x100, 0x1000, 0xfa00])
        for _ in range(r.randrange(1, 3)):
            k = r.randrange(6)
            if k == 0:
                w(0x195bf8, 4, top())
            elif k == 1:
                w(0x199710, 4, top())
            elif k == 2:
                w(0x143550, 4, top())
            elif k == 3:
                w(r.choice([0x195b5c, 0x195b60, 0x199708]), 4, top())
            elif k == 4:
                w(0x195eb0 + r.randrange(0x26), 1, r.randrange(0x54, 0x100))
            else:
                w(0x12ac04, 2, r.choice([0, 0x7fff, 0x8000, 0xffff, r.getrandbits(16)]))
    state['nofile'] = None
    if aim == 'axes':
        # a key assigned by the stick alone: axes by 800h
        w(0x152a02, 1, 1)
        w(0x152a30, 1, 0)
        w(0x152a31, 1, 0)
        w(0x152a20, 4, r.choice([0, 0x7ff, -0x7ff, 0x800, -0x800, 0x801, -0x801]))
        w(0x152a24, 4, r.choice([0x800, -0x800, 0x801, -0x801, 0x7ff]))
        del mouse_script[:]
        del keys[:]
    if aim == 'edges':
        edges(addr, w, mouse_script, keys)
    state['mouse'] = list(mouse_script)
    state['keys'] = list(keys)
    state['frames'] = 0
    try:
        v = e.call(addr, eax=eax, edx=edx, budget=400_000_000)
        result = 'ok' if addr in VOID else 'ok %x' % v
    except emu.Bound:
        result = 'bound'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(0x12da00, 0x100)),
           fnv(e.read(0x152a00, 0x40)), fnv(e.read(SET, 0x10))]
    print('optscreens %d %x %x %x %x | %s | %s | %s | %s | %s | %s' % (
        n, seed, addr, eax, edx, ' '.join(writes),
        ' '.join('%x,%x,%x' % (b, x & 0xffff, y & 0xffff) for b, x, y in mouse_script) or '-',
        ' '.join('-' if k is None else '%x,%x' % k for k in keys) or '-',
        ' ; '.join(calls) or '-', result, ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random(SEED * 1000 + 1)
AIMED = [a for a in HANDLERS + SCREENS if a not in (0x43cd6, 0x43f9c, 0x445b5)] + [0x43cd6, 0x43f9c, 0x445b5]
for n in range(count, count + 300):
    case(n, r.choice(AIMED))
r = random.Random(SEED * 1000 + 2)
for n in range(count + 300, count + 600):
    case(n, 'edges')
r = random.Random(SEED * 1000 + 3)
for n in range(count + 600, count + 660):
    case(n, 'axes')
