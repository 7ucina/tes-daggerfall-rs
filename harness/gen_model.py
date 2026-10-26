"""objlib.c's model cache (src/model.rs, tests/model.rs): 850EF init and
85141 free, the lookups 85163 and 8523E, with 85407's node allocation, the
load 852A6, the age pass 85612 (85714, 8579F), the full eviction 85666,
the release walk 8600F/85EF8 and the game's texture remap 14518/145CD -
on one booted object session (the object system started, the disk tables
listing ARCH3D.BSA, ARCH3D.BSA open at [1A9444]), restored before each
case.

Each case sets the cache's surroundings (the frame counter [1959AC], the
region [19627B], the area's climate index [1A94C8], the area kind
[1789FA], the weather table 195E2A.., [196280], [1962AA], low memory's
first two dwords - the age pass reads them as the root's parent) and
calls 850EF(SIZE); then ops:
  l ID          85163            p A B C   8523E(A, B, C)
  t N           [1959AC] += N
  o KIND REFS   a world object (8DCE3 under the world, 200h bytes) of
                KIND holding models: REFS are node slots (their data at
                the time) or hex values; 2Bh's records go in LIST
  a             85612 on the root      x  85666 on the root
  f             85141
Each op's result (hex; "exit" when the fatal box ended the game, "fault"
at a fault, "hang" out of budget: the case stops). 13FE15 (XnGine's
preparation of the loaded model, src/xnmodel.rs) runs. Stubbed: the fatal
box (E msg), and 13FE15's exits: the shut-downs (C addr) and DOS's int 21h
AH=9 (M edx) and AH=4Ch (the run ends: "exit").

Line: case | setup | ops | results | calls | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
MSG, LIST = 0x372000, 0x374000
ROOT_NODES, NODE_BYTES = 0x1A5C2C, 0x14 * 0x201
GLOBALS = [(0x1A942C, 4), (0x1A9430, 4), (0x1A944C, 8), (0x1A949D, 1), (0x1959AC, 4), (0x1889F0, 4),
           (0x190CE4, 2), (0x190DE4, 4), (0x187CAD, 4)]

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 300

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
for a, v in ((0x1A49FC, DIRS_AREA), (0x1A49F8, DIRS_AREA), (0x1A49F4, FILES_AREA), (0x1A4A00, FILES_AREA),
             (0x1A4A08, 0)):
    e.w32(a, v)
e.write(NAME, b'ARCH3D.BSA\0')
e.call(0x6D491, eax=NAME)
e.write(NAME, b'dummy\0')
e.call(0x6D430, eax=NAME)
e.write(NAME, b'ARCH3D.BSA\0')
bsa = e.call(0x12e04, eax=NAME, edx=0, ebx=0)
e.w32(0x1A9444, bsa)
e.w32(0x195C44, MSG)
nrec = e.u16(0x19632C + 2 * bsa)
dirp = e.u32(0x1962B4 + 4 * bsa)
IDS = [e.u32(dirp + 8 * i) for i in range(nrec)]
SIZES = {e.u32(dirp + 8 * i): e.u32(dirp + 8 * i + 4) for i in range(nrec)}
snap = dos.Snapshot(e, d)

calls = []
e.fatal_box('E', calls)
for a in (0x142764, 0x152BA8, 0x12A230, 0x143700, 0x149EF8):
    e.stub(a, lambda m, a=a: calls.append('C %x' % a))   # in order with DOS's lines
orig21 = d._int21


def int21(ah, al, eax):
    if ah == 9:
        calls.append('M %x' % e.reg('edx'))
    elif ah == 0x4C:
        calls.append('X %x' % al)
        e.exited = al
        e.uc.emu_stop()
    else:
        orig21(ah, al, eax)


d._int21 = int21


def u(x):
    return x & 0xFFFFFFFF


def model_id(r):
    k = r.random()
    if k < 0.003:
        return r.randrange(1 << 20)                  # not in the archive
    i = r.choice(IDS)
    if k < 0.1:
        i |= r.randrange(1, 8) << 17                 # high bits: the same record
    return i


def case(n):
    snap.restore()
    e.write(MSG, bytes(0x100))
    e.write(LIST, bytes(0x1000))
    del calls[:]
    setup = [(0x1959AC, 4, r.choice([0, 5, 1000, r.getrandbits(32)])), (0x19627B, 1, r.randrange(62)),
             (0x1A94C8, 4, r.randrange(12)), (0x1789FA, 1, r.choice([0, 1, 1, 2, 2, 3, 3, 4])),
             (0x196280, 1, r.randrange(2)), (0x1962AA, 1, 1 if r.random() < 0.15 else 0),
             (0x1889F0, 4, r.getrandbits(32))]
    for i in range(16):
        setup.append((0x195E2A + i, 1, r.choice([0, 1, 2, 3, 4, 5, 5])))
    low = r.random()
    if low < 0.1:
        v = r.getrandbits(32) | 1
        setup += [(0, 4, v), (4, 4, v)]
    elif low < 0.3:
        setup += [(0, 4, r.getrandbits(32)), (4, 4, r.getrandbits(32))]
    else:
        setup += [(0, 4, 0), (4, 4, 0)]
    for a, w, v in setup:
        e.write(a, (v & ((1 << 8 * w) - 1)).to_bytes(w, 'little'))
    big = r.random() < 0.06
    # a big case loads past the 200h nodes in a shuffled order (a bushy
    # tree), its pool just short when they run out (the age pass runs)
    order = r.sample(IDS, len(IDS)) if big else IDS
    if big:
        size = sum(((SIZES[i] + 1) & ~1) + 0x12 for i in order[:0x1FF]) + r.randrange(0x4000, 0x30000)
    else:
        size = r.choice([0x3000, 0x8000, 0x20000, 0x20000, 0x33000, 0x60000, 0x60000, 0x200000])
    ops, res, objs = [], [], []
    world = e.u32(0x195AC4)
    try:
        e.call(0x850ef, eax=size)
        ids = [model_id(r) for _ in range(r.randint(1, 12))]
        nops = r.randint(560, 620) if big else r.randint(1, 50)
        for k in range(nops):
            x = r.random()
            if ops and ops[-1] == 'f' and x < 0.5:
                op = 'f'                                 # 85141 twice
            elif big:
                op = 'l %x' % (order[k % len(order)] if x < 0.85 else r.choice(order)) if x < 0.93 else 't 40'
            elif x < 0.55:
                op = 'l %x' % (r.choice(ids) if r.random() < 0.6 else model_id(r))
            elif x < 0.6:
                op = 'p %x %x %x' % (r.choice([4, 4, r.randrange(500)]), r.choice([0x2E, 0x2F, r.randrange(100)]),
                                     r.randrange(4))
            elif x < 0.8:
                op = 't %x' % r.choice([1, 3, 50, 100, 200, 400, r.getrandbits(32)])
            elif x < 0.9 and len(objs) < 6:
                kind = r.choice([6, 0x20, 0x2B, 0x38, 0x21, 5])
                refs = ' '.join(r.choice(['n%x' % r.randrange(1, 40), 'n%x' % r.randrange(1, 4), '%x' % r.getrandbits(32)])
                                for _ in range(r.randint(1, 3)))
                op = 'o %x %s' % (kind, refs)
            elif x < 0.95:
                op = 'a'
            elif x < 0.98:
                op = 'x'
            else:
                op = 'f'
            ops.append(op)
            w = op.split(' ')
            if w[0] == 'l':
                v = e.call(0x85163, eax=int(w[1], 16))
            elif w[0] == 'p':
                v = e.call(0x8523e, eax=int(w[1], 16), edx=int(w[2], 16), ebx=int(w[3], 16))
            elif w[0] == 't':
                v = u(e.u32(0x1959AC) + int(w[1], 16))
                e.w32(0x1959AC, v)
            elif w[0] == 'o':
                o = e.call(0x8dce3, eax=world, edx=0, ebx=0x200)
                objs.append(o)
                kind = int(w[1], 16)
                vals = [e.u32(ROOT_NODES + 0x14 * int(t[1:], 16) + 0x10) if t[0] == 'n' else int(t, 16) for t in w[2:]]
                e.w8(o, kind)
                if kind == 0x2B:
                    lst = LIST + 0x200 * (len(objs) - 1)
                    e.w8(o + 0x47, len(vals))
                    e.w32(o + 0x4C, lst)
                    for i, v in enumerate(vals):
                        e.w32(lst + 0x42 * i + 4, v)
                elif kind == 0x38:
                    e.w16(o + 0x1B, len(vals))
                    for i, v in enumerate(vals):
                        e.w32(o + 0x47 + 0x42 * i + 4, v)
                else:
                    e.w32(o + 0x47, vals[0])
                v = o
            elif w[0] == 'a':
                v = e.call(0x85612, eax=e.u32(0x1A9430))
            elif w[0] == 'x':
                v = e.call(0x85666, eax=e.u32(0x1A9430))
            else:
                v = e.call(0x85141)
            res.append('%x' % u(v) if w[0] in 'lpo' else '-')
            if w[0] == 'f' and r.random() < 0.4:
                break
    except emu.GameExit:
        res.append('exit')
    except emu.Fault:
        res.append('fault')
    except emu.Hang:
        # a link written into a node the full eviction cleared can close a
        # loop: the lookup walks it for ever (the port's bound)
        res.append('hang')
    if os.environ.get('MODEL_CALLS'):
        print(n, calls, file=sys.stderr)
    dig = [fnv(e.read(ROOT_NODES, NODE_BYTES))] + [fnv(e.read(a, w)) for a, w in GLOBALS]
    blk, sz = e.u32(0x1A944C + 4), size
    dig.append(fnv(e.read(blk, min(sz, 0x2000000 - blk))) if 0x100000 <= blk < 0x2000000 else 0)
    dig += [fnv(e.read(o, 0x200)) for o in objs]
    dig += [fnv(e.read(LIST, 0x1000)), fnv(e.read(MSG, 0x100))]
    st = ' '.join('%x:%d:%x' % s for s in setup)
    print('%d | %x %s | %s | %s | %d %08x | %s' % (
        n, size, st, ';'.join(ops), ' '.join(res), len(calls), fnv('\n'.join(calls).encode()),
        ' '.join('%08x' % x for x in dig)), flush=True)


for n in range(count):
    case(n)
