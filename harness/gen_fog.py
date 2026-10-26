"""The light of the hour and its kin (src/fog.rs, src/pace.rs, tests/fog.rs):
50C23 (the far distance, the fog and the background), XnGine's fog set-up
14D23C, 3478D in a dungeon or a building (the light [136911], the block
under the camera) and C9C70 (the frame's turning steps).

Usage: gen_fog.py FALL.EXE [seed] [n]

Lines:
  OP ARG | pokes | calls | result | state
- OP: light (50C23), fog ARG (14D23C with EAX = ARG), inside BLOCK (3478D;
  9A915 answers BLOCK), pace (C9C70).
- pokes: `addr:size:value` (hex) written before the call, in order.
- calls: what 3478D asked by address (9A915 x z / 8DD46 parent p), `;`
  separated, or `-`.
- result: ok, or fault.
- state: the bytes of every output (OUT, in order), hex."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 2000
BUF = 0x300000
TOP = emu.MEM_TOP

FAR, POST = 0xCEA24, 0xCEA58
# (address, size) of everything the four write
OUT = [(FAR, 4), (POST, 4), (0x14CC0C, 4), (0x14CC10, 4), (0x14CC14, 4), (0x14CC18, 4),
       (0x150056, 4), (0x150071, 4), (0x1500FA, 4), (0x15009B, 4), (0x1500BC, 4), (0x150103, 4),
       (0x1500D7, 4), (0x15010A, 4), (0x1500DF, 4), (0x15011C, 4),
       (0x196283, 1), (0x199808, 4), (0x136911, 4), (0x12DE00, 4), (0x1962A1, 1),
       (0xC7DE3, 4), (0xC7DE7, 4), (0xC7DEB, 4), (0xC7DEF, 2), (0xC7DF1, 2)]
MINUTES, SETTINGS, AREA, FLOOR, CAMERA = 0x195BF4, 0x195BF8, 0x1789FA, 0x12DE00, 0x195AA4
CLIMATE, CLASSES, CLIMATES = 0x19627B, 0x179D74, 0x195E2A
SKY_ON, RATE = 0x187CA8, 0x195AB0


def word():
    k = r.random()
    if k < 0.2:
        return r.choice([0, 1, 2, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 0x100, 0x200, 0x10000])
    if k < 0.6:
        return r.randrange(0x100000)
    return r.getrandbits(32)


def ptr(n):
    """A buffer of n bytes: mostly well inside, sometimes straddling the top."""
    if r.random() < 0.04:
        return TOP - r.randrange(0, n + 2)
    return BUF + r.randrange(0, 0x400)


def minutes():
    k = r.random()
    m = r.choice([0x168, 0x169, 0x195, 0x196, 0x40B, 0x40C, 0x437, 0x438, 0, 0x59F]) if k < 0.3 \
        else r.randrange(0x5A0)
    return (m + 0x5A0 * r.randrange(0, 0x10000)) & 0xFFFFFFFF if r.random() < 0.9 else r.getrandbits(32)


def case_light(p):
    p.append((MINUTES, 4, minutes()))
    s = ptr(2)
    p.append((SETTINGS, 4, s))
    if s + 2 <= TOP:
        p.append((s, 2, r.getrandbits(16)))
    p.append((AREA, 1, r.choice([1, 1, 2, 3, 3, 0, 4, r.getrandbits(8)])))
    floor = r.choice([10000, 10000, word(), r.randrange(-0x400, 0x400) & 0xFFFFFFFF])
    p.append((FLOOR, 4, floor))
    c = ptr(0xF)
    p.append((CAMERA, 4, c))
    if c + 0xF <= TOP:
        # the camera's height about 4Ch above the floor: the tie and its
        # neighbours (a signed compare)
        near = (floor + 0x4C + r.randrange(-1, 2)) & 0xFFFFFFFF
        p.append((c + 0xB, 4, r.choice([word(), r.randrange(-0x400, 0x400) & 0xFFFFFFFF, near, near])))
    for t in (0x195D20, 0x195CF4, 0x195D18):
        p.append((t, 4, word()))
    # the climate's class and the classes' flags, all written each case
    # (an earlier case's would stay in the session)
    cl = r.randrange(0x100)
    p.append((CLIMATE, 1, cl))
    p.append((CLASSES + cl, 1, r.randrange(0x10)))
    for i in range(0x10):
        p.append((CLIMATES + i, 1, r.choice([3, 0x83, 0x80, 4, 0, 1, r.getrandbits(8)])))
    p.append((FAR, 4, word()))


def case_fog(p):
    far = r.choice([word(), r.randrange(0x100000), r.randrange(0x400) << 8, r.randrange(0x101)])
    p.append((FAR, 4, far))
    p.append((0x14CC0C, 4, word()))
    k = r.random()
    if k < 0.1:
        return 0xFFFFFFFF
    if k < 0.25:
        return r.choice([0, 1, 2, 4, 8])
    if k < 0.45:   # at or about the far end (signed, as 14D23C compares)
        return ((far >> 8) + r.randrange(-3, 3)) & 0xFFFFFFFF
    if k < 0.6:
        return r.randrange(-0x400, 0x400) & 0xFFFFFFFF
    return word()


def case_inside(p):
    p.append((SKY_ON, 1, 0 if r.random() < 0.08 else r.randrange(1, 0x100)))
    p.append((AREA, 1, r.choice([2, 3, 3])))
    p.append((MINUTES, 4, minutes() if r.random() < 0.7 else
              0x5A0 * r.randrange(0x100) + r.choice([0x168, 0x169, 0x437, 0x438])))
    c = ptr(0x47)
    p.append((CAMERA, 4, c))
    block = ptr(0x1B)
    if r.random() < 0.1:
        block = r.choice([0, 1, TOP - 0x10])
    if c + 0x47 <= TOP:
        p.append((c + 7, 4, word()))
        p.append((c + 0xF, 4, word()))
        p.append((c + 0x43, 4, block if r.random() < 0.4 else word()))
    if 0x100 <= block and block + 0x1B <= TOP:
        p.append((block + 0x13, 1, r.getrandbits(8)))
        light = r.getrandbits(16)
        p.append((block + 0x17, 2, light))
        p.append((block + 0x19, 2, r.getrandbits(16)))
    else:
        light = r.getrandbits(16)
    cur = r.random()
    if cur < 0.3:   # the high parts already alike
        p.append((0x136911, 4, (light << 8 | r.getrandbits(8)) & 0xFFFFFFFF))
    elif cur < 0.5:
        p.append((0x136911, 4, ((light << 8) + r.randrange(-0x3000, 0x3000)) & 0xFFFFFFFF))
    else:
        p.append((0x136911, 4, word()))
    p.append((RATE, 4, r.choice([word(), r.randrange(0x800), 0x400, 0])))
    return block


def case_pace(p):
    p.append((RATE, 4, r.choice([word(), r.randrange(0x800), 0x3E8])))


def state():
    out = []
    for a, n in OUT:
        out.append(e.read(a, n).hex())
    return ''.join(out)


calls = []


def on_block(m):
    calls.append('9a915 %x %x' % (m.reg('eax'), m.reg('edx')))
    m.set_reg('eax', block_answer[0])


def on_move(m):
    calls.append('8dd46 %x %x' % (m.reg('eax'), m.reg('edx')))
    m.set_reg('eax', m.reg('edx'))


block_answer = [0]
e.stub(0x9A915, on_block)
e.stub(0x8DD46, on_move)

for n in range(N):
    leakcheck.case(e)
    e.write(BUF, bytes(0x500))
    # every output random first, so a missed write shows
    pokes = [(a, k, r.getrandbits(8 * k)) for a, k in OUT]
    k = r.random()
    arg = 0
    if k < 0.35:
        op = 'light'
        case_light(pokes)
    elif k < 0.6:
        op = 'fog'
        arg = case_fog(pokes)
    elif k < 0.9:
        op = 'inside'
        arg = case_inside(pokes)
    else:
        op = 'pace'
        case_pace(pokes)
    for a, size, v in pokes:
        e.write(a, (v & ((1 << 8 * size) - 1)).to_bytes(size, 'little')[:max(0, min(size, TOP - a))])
    calls.clear()
    block_answer[0] = arg
    try:
        if op == 'light':
            e.call(0x50C23)
        elif op == 'fog':
            e.call(0x14D23C, eax=arg)
        elif op == 'inside':
            e.call(0x3478D)
        else:
            e.call(0xC9C70)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    head = op if op in ('light', 'pace') else '%s %x' % (op, arg)
    print('%s | %s | %s | %s | %s' % (head, ','.join('%x:%x:%x' % (a, s, v & ((1 << 8 * s) - 1)) for a, s, v in pokes),
                                     ';'.join(calls) or '-', res, state()))
