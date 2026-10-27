"""What the services had left (src/services.rs, tests/services.rs), on a
pool-backed world (harness/poolworld.py) restored per case: the tavern's
room key 1FBF5 / its stash 1F6E2 / 1F4E6, haggling's offer taken back
68731, an offer weighed 68845 and the step 6899B, the bank's yes/no
6C9E2 and amount 6CA5C, the guild hall's menu 7110F and its joins
705D9 / 705FD, and inven.c's cell 96959, rectangle 932C9 and reflexes'
numbers 98BE8. gen_services.py FALL.EXE GAME_DIR [seed] [count].

Run for real: 8DCE3, 70624, the checker's alloc / copy / free, sprintf,
itoa, atoi, 142790.

Stubbed and logged ("tag regs..." hex): 7DDC9 (Q), 12B136 (K: the case's
next mouse state written: button, x, y, held), 6BA50 (A), 3F358 (T),
8059B (D), CDD81 (V: the case's next answer into [196271]; the
FRAMES-th stops the run, a bound line), 8C566 (I), 8C5C9 (Y: the case's
next done flag; on done the case's digits are written at 191020),
144F68 (P, with its stack argument), 7CA85 (C, with its stack argument),
7CA1F (R: the text and the arguments, with its stack argument), 425F2
(N: the case's next mouse state and escape), 81425 (W), 69938 (S),
3EC2A (B). 7110F's escape spin (71203) is a code hook letting escape go
("spin 71203").

Line: case n op args | writes | script | result | calls | digests:
DGROUP, the arena, its top, the screen copy, the work area, the keys
142300..."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500

FRAMES = 8
WORK = 0x3A0000
SCR = 0x3C0000
TOP = 0x2000000
calls = []
script = {'mouse': [], 'answers': [], 'done': [], 'digits': b'', 'frames': 0}


def rec(addr, tag, regs, ret=None, extra=None, pop=0):
    def fn(m):
        parts = [tag] + ['%x' % m.reg(x) for x in regs]
        if extra:
            parts += extra(m)
        v = ret(m) if ret else None
        if v is not None:
            parts.append('%x' % v)
            m.set_reg('eax', v)
        m.pop_args = pop
        calls.append(' '.join(parts))
    e.stub(addr, fn)


def mouse(m):
    st = script['mouse'].pop(0) if script['mouse'] else (0, 0, 0, 0, 0)
    m.w8(0x12ac00, st[0])
    m.w16(0x12ac04, st[1] & 0xFFFF)
    m.w16(0x12ac06, st[2] & 0xFFFF)
    m.w8(0x196279, st[3])
    m.w8(0x142309, st[4])
    return []


def kmouse(m):
    st = script['mouse'].pop(0) if script['mouse'] else (0, 0, 0, 0, 0)
    m.w8(0x12ac00, st[0])
    m.w16(0x12ac04, st[1] & 0xFFFF)
    m.w16(0x12ac06, st[2] & 0xFFFF)
    return []


def frame(m):
    a = script['answers'].pop(0) if script['answers'] else 0
    m.w8(0x196271, a)
    script['frames'] += 1
    if script['frames'] >= FRAMES:
        e.bounded = 'cdd81'
        m.uc.emu_stop()
    return []


def typed(m):
    d = script['done'].pop(0) if script['done'] else 0
    if d:
        m.write(0x191020, script['digits'] + b'\0')
    return d


def text(m):
    a = m.reg('eax')
    s = bytes(m.read(a, 0x10)).split(b'\0')[0] if a < 0x2000000 - 0x10 else b''
    return [s.hex() or '-', '%x' % m.stack_arg(0)]


rec(0x7ddc9, 'Q', ('eax',))
rec(0x12b136, 'K', (), extra=kmouse)
rec(0x6ba50, 'A', ())
rec(0x3f358, 'T', ())
rec(0x8059b, 'D', ())
rec(0xcdd81, 'V', ('eax',), extra=lambda m: frame(m))
rec(0x8c566, 'I', ('eax', 'edx'))
rec(0x8c5c9, 'Y', (), ret=typed)
rec(0x144f68, 'P', ('eax', 'edx', 'ebx', 'ecx'), extra=lambda m: ['%x' % m.stack_arg(0)], pop=4)
rec(0x7ca85, 'C', ('eax', 'edx', 'ebx', 'ecx'), extra=lambda m: ['%x' % m.stack_arg(0)], pop=4)
rec(0x7ca1f, 'R', ('edx', 'ebx', 'ecx'), extra=text, pop=4)
rec(0x425f2, 'N', (), extra=lambda m: mouse(m))
rec(0x81425, 'W', ())
rec(0x69938, 'S', ('eax', 'edx', 'ebx'))
rec(0x3ec2a, 'B', ('eax', 'edx'))
e.fatal_box('X', calls, regs=())


def spin(uc, a, size, _):
    if e.u8(0x142309) != 0:
        e.flush_logs()
        calls.append('spin %x' % a)
        e.w8(0x142309, 0)


e.uc.hook_add(emu.UC_HOOK_CODE, spin, begin=0x71203, end=0x71203)

OPS = ['keydue', 'keydue', 'stash', 'stash', 'taken', 'weigh', 'weigh', 'step', 'yesno', 'amount', 'menu', 'menu',
       'join6c', 'join2a', 'cell', 'rect', 'reflex', 'nothing']
ADDR = {'keydue': 0x1fbf5, 'stash': 0x1f6e2, 'taken': 0x68731, 'weigh': 0x68845, 'step': 0x6899b,
        'yesno': 0x6c9e2, 'amount': 0x6ca5c, 'menu': 0x7110f, 'join6c': 0x705d9, 'join2a': 0x705fd,
        'cell': 0x96959, 'rect': 0x932c9, 'reflex': 0x98be8, 'nothing': 0x1f4e6}
DOUBLES = [0.0, 1.0, -1.0, 0.5, 100.0, 12.7, 2147483647.9, -2147483648.5, 1e10, float('nan'), float('inf')]


def dbl(rr):
    if rr.random() < 0.1:
        return rr.choice(DOUBLES)
    return rr.choice([rr.uniform(0, 2000), rr.uniform(-100, 5000), float(rr.randrange(3000))])


def case(n, op, aim=None):
    pw.restore()
    # the scratch areas outside what the snapshot restores, cleared
    e.write(SCR, bytes(0xfa00))
    e.write(WORK, bytes(0x10000))
    calls.clear()
    writes = []
    rr = aim or r

    def w(a, size, v):
        v &= (1 << (8 * size)) - 1
        writes.append('%x:%d:%x' % (a, size, v))
        e.write(a, v.to_bytes(size, 'little'))

    def wd(a, v):
        b = struct.unpack('<Q', struct.pack('<d', v))[0]
        w(a, 4, b & 0xffffffff)
        w(a + 4, 4, b >> 32)

    def child(parent, size):
        c = pw.child(parent, size)
        writes.append('c:%x:%x:%x' % (parent, size, c))
        return c

    pw.player()
    world = pw.world()
    script['mouse'] = []
    script['answers'] = []
    script['done'] = []
    script['digits'] = b''
    script['frames'] = 0
    w(0x143550, 4, SCR)
    for i in range(0, 0x100, 4):
        w(SCR + rr.randrange(0xfa00 - 4), 4, rr.getrandbits(32))
    args = []
    if op in ('keydue', 'stash'):
        parent = child(world, 0x60)
        w(parent, 1, rr.choice([0x2b, 0x2b, 0x2b, 0x2a, 0]))
        pid = rr.choice([5, 7, 0x1000, rr.getrandbits(32)])
        w(parent + 0x1f, 4, pid)
        obj = child(parent, 0x6b)
        w(obj, 1, rr.choice([2, 2, 2, 1, 3]))
        w(obj + 0x26, 1, rr.choice([0, 0, 0, 1]))
        wid = rr.getrandbits(32)
        w(world + 0x1f, 4, wid)
        w(obj + 0x1f, 4, rr.choice([wid, (wid & 0xffff0000) | rr.getrandbits(16), rr.getrandbits(32)]))
        for k in range(7, 0x13):
            w(obj + k, 1, rr.getrandbits(8))
        w(obj + 0x1b, 2, rr.getrandbits(16))
        for k in range(0x47, 0x47 + 0x6b, 4):
            w(obj + k, 4, rr.getrandbits(32))
        loc = WORK
        recs = WORK + 0x100
        w(0x195bdc, 4, loc)
        nrec = rr.choice([0, 1, 2, 3, 6, 10])
        w(loc + 0x29, 2, nrec)
        w(loc + 0x2b, 4, recs)
        player = e.u32(0x195be0)
        mine = rr.getrandbits(32)
        w(player + 0x74, 4, mine)
        gold = rr.choice([0, 100, 1000, 0x7fffffff, rr.getrandbits(32)])
        w(0x195bf4, 4, gold)
        for i in range(nrec):
            a = recs + 0x1a * i
            match = rr.random() < 0.5
            w(a + 0x14, 4, pid if match else rr.choice([mine, rr.getrandbits(32)]))
            if match and rr.random() < 0.4:
                pass
            elif rr.random() < 0.3:
                w(a + 0x14, 4, mine)
            w(a + 0x18, 1, rr.choice([0xf, 0xf, 1, 1, 0, 2, 0x10]))
            w(a + 0xf, 1, rr.getrandbits(8) | (2 if rr.random() < 0.5 else 0))
            w(a + 2, 4, rr.choice([gold, gold + 1, gold + 2, (gold - 1) & 0xffffffff, rr.randrange(2000),
                                   rr.getrandbits(32)]) & 0xffffffff)
        if rr.random() < 0.3 and nrec:
            # the player's own room the match
            a = recs + 0x1a * rr.randrange(nrec)
            w(a + 0x14, 4, pid)
            w(player + 0x74, 4, pid)
            w(a + 0x18, 1, 1)
        w(0x1959a8, 4, child(world, 0x10))
        args = [obj]
        if aim is not None:
            k = aim.choice(['loc', 'recs', 'parent'])
            if k == 'loc':
                w(0x195bdc, 4, TOP - aim.choice([0x29, 0x2a, 0x2b, 0x2d]))
            elif k == 'recs':
                w(loc + 0x2b, 4, TOP - 0x1a * aim.randrange(1, 4))
                w(loc + 0x29, 2, aim.choice([4, 10]))
            else:
                w(obj + 0x43, 4, TOP - aim.choice([0, 1, 0x1f, 0x20]))
    elif op in ('taken', 'weigh', 'step'):
        wd(0x1a3aac, dbl(rr))
        wd(0x1a3ab4, dbl(rr))
        wd(0x1a3ad4, rr.choice([dbl(rr), rr.uniform(0, 50), rr.uniform(0, 5)]))
        price = e.read(0x1a3ab4, 8)
        pv = struct.unpack('<d', bytes(price))[0]
        merchant = child(world, 0x200)
        w(0x1a3ae0, 4, merchant + 0x47)
        for k in (0x11b, 0x2a, 0x93):
            w(merchant + 0x47 + k, 2, rr.choice([rr.randrange(100), rr.getrandbits(16), 0x7fff, 0x8000]))
        region = child(world, 0x40)
        w(0x195a9c, 4, region)
        w(region + 0x19, 1, rr.getrandbits(8))
        offer = rr.choice([rr.randrange(3000), int(pv) if pv == pv and abs(pv) < 2e9 else 7,
                           rr.getrandbits(32), 0, 0xffffffff])
        w(0x1a3adc, 4, rr.choice([offer, rr.getrandbits(32), 0]))
        if rr.random() < 0.4:
            # whole numbers, the offer at an edge: the low end, the near
            # ends, the price (the ties the compares part on)
            lo, pr, st = rr.randrange(0, 500), rr.randrange(0, 1000), rr.choice([0, 1, 5, 10, rr.randrange(300)])
            wd(0x1a3aac, float(lo))
            wd(0x1a3ab4, float(pr))
            wd(0x1a3ad4, float(st))
            offer = rr.choice([lo, lo + st, pr - st, pr, lo + 1, pr - st - 1, lo + st + 1, lo - 1]) & 0xffffffff
            w(0x1a3adc, 4, (offer + 1) & 0xffffffff)
        if op == 'weigh':
            args = [offer & 0xffffffff]
        if aim is not None:
            if op == 'step':
                w(0x1a3ae0, 4, TOP - aim.choice([0x2a, 0x93, 0x11b, 0x11c]))
            else:
                w(0x195a9c, 4, TOP - aim.choice([0x19, 0x18]))
    elif op == 'yesno':
        args = [rr.randrange(0x2000)]
        for _ in range(FRAMES):
            script['answers'].append(rr.choice([0, 0, 0, 1, 2, 3]))
            script['mouse'].append((rr.getrandbits(8), 0, 0, 0, 0))
        w(0x12ac00, 1, rr.getrandbits(8))
    elif op == 'amount':
        w(0x195c44, 4, WORK - 0xd6d8 if aim is None else TOP - 0xd6d8 - aim.choice([0, 1]))
        script['done'] = [rr.choice([0, 0, 1]) for _ in range(FRAMES)]
        for i in range(0, 0x80, 4):
            w(0x142308 + i, 4, rr.getrandbits(32) if rr.random() < 0.2 else 0)
        w(0x142307, 1, rr.getrandbits(8))
        script['digits'] = rr.choice([b'0', b'12', b'-5', b'99999', b' 42', b'+7', b'', b'2147483648',
                                      bytes(rr.choice(b'0123456789') for _ in range(rr.randrange(1, 11)))])
    elif op == 'menu':
        pic = WORK
        for k, v in enumerate((rr.randrange(0x140), rr.randrange(0xc8), rr.randrange(0x140), rr.randrange(0xc8))):
            w(pic + 2 * k, 2, v)
        txt = WORK + 0x2000
        args = [pic, rr.choice([0, 0, 1]), txt]
        w(0x195aa4, 4, rr.getrandbits(32))
        boxes = [tuple(e.u16(0x187509 + 0xc * i + 2 * k) for k in range(4)) for i in range(4)]
        for _ in range(FRAMES):
            if rr.random() < 0.1:
                script['mouse'].append((0, 0, 0, 0, 1))
                continue
            b = rr.choice(boxes)
            sx = lambda v: v - 0x10000 if v & 0x8000 else v
            x0, y0, x1, y1 = (sx(v) for v in b)
            x = rr.choice([rr.randrange(min(x0, x1), max(x0, x1) + 1), x0, x1, x0 + 1, x1 - 1, rr.randrange(320)])
            y = rr.choice([rr.randrange(min(y0, y1), max(y0, y1) + 1), y0, y1, y0 + 1, y1 - 1, rr.randrange(200)])
            script['mouse'].append((rr.choice([0, 1, 1, 2]), x, y, rr.choice([0, 0, 0, 1]), 0))
        if aim is not None:
            w(0x143550, 4, TOP - aim.choice([0x100, 0xfa00, 0xf9ff]))
    elif op in ('join6c', 'join2a'):
        pass
    elif op == 'cell':
        w(0x195b74, 4, WORK)
        for i in range(0, 0x80, 4):
            w(WORK + rr.randrange(0x3000), 4, rr.getrandbits(32))
        args = [rr.choice([0x29, 0x2a, 0x29 + 0x7c, rr.randrange(0x200)]), rr.choice([5, 6, 0x20, rr.randrange(0x40)])]
        if aim is not None:
            w(0x195b74, 4, TOP - aim.choice([1, 2, 0x7d]))
            args = [0x29, 5]
    elif op == 'rect':
        src = WORK
        for i in range(0, 0x100, 4):
            w(src + rr.randrange(0xfa00 - 4), 4, rr.getrandbits(32))
        args = [rr.choice([rr.randrange(0x14), rr.randrange(0x40)]), src]
        if aim is not None:
            args = [rr.randrange(0x14), TOP - aim.choice([0x40, 0x140, 0x1000])]
    elif op == 'reflex':
        player = e.u32(0x195be0)
        for k in range(7):
            w(player + 0x44 + k, 1, rr.choice([0, 1, 4, 5, 100, 0x7f, 0x80, 0xff, rr.getrandbits(8)]))
        if aim is not None:
            w(0x195be0, 4, TOP - 0x44 - aim.choice([0, 3, 6]))
    regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), args))
    scr = 'answers:%s mouse:%s done:%s digits:%s' % (
        ','.join('%x' % v for v in script['answers']) or '-',
        ','.join('%x.%x.%x.%x.%x' % s for s in script['mouse']) or '-',
        ','.join('%x' % v for v in script['done']) or '-', script['digits'].hex() or '-')
    try:
        v = e.call(ADDR[op], budget=100_000_000, **regs)
        res = 'ok %x' % v
    except emu.Bound:
        res = 'bound'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    keep = op in ('keydue', 'weigh', 'yesno', 'amount', 'menu', 'cell')
    if res.startswith('ok') and not keep:
        res = 'ok'
    dig = '%s %08x %08x %08x' % (pw.digests(), fnv(e.read(SCR, 0xfa00)), fnv(e.read(WORK, 0x10000)),
                                 fnv(e.read(0x142300, 0x100)))
    print('case %x %s %s | %s | %s | %s | %s | %s' % (
        n, op, ' '.join('%x' % a for a in args) or '-', ' '.join(writes), scr, res,
        ' ; '.join(calls) or '-', dig if res != 'hang' else '-'), flush=True)


for n in range(count):
    case(n, r.choice(OPS))

# Aimed block (its own stream, seed * 1000 + 1): a pointer a routine
# reads put at the top of memory, so the read past it faults.
AIM = 200
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + AIM):
    case(n, ra.choice(['keydue', 'stash', 'step', 'weigh', 'amount', 'menu', 'cell', 'rect', 'reflex']), ra)
