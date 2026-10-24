"""A town's blocks (src/townblock.rs, tests/townblock.rs): maploads.c 1EC32
with 1E576/1E614/1E7A8/1E854/1E928, 888C2/88551 and objlib.c 84F8F,
84A7C, 849E4, 848CA, 847BC, 845F1, 844FB, 84480, 843E0, 84E5E, 8302D -
on gen_arrive's pool-backed session with a real region loaded (booted,
data paths and disk tables set, MAPS.BSA open, the object system
started, region R's tables read by 1DD39), restored before each case.

Ops (each first reads town T: 1E3D3 into 196A88, its object and block
copied over the world and [195BDC] as 86B0B does):
  blocks T       1EC32
  building T I   84F8F(block, I) on a synthetic RMB (steps fill it; the
                 block a new child of the world)
  flat T X F C   845F1(world, X, F, C) (C 1: flat, light or marker)
  door T A B C   843E0(world, A, B, C)
  ground T X Z   88551(X, Z) on a synthetic RMB
  misc T         1E928(block) on a synthetic RMB (the block a new child
                 of the world)
Steps (after the op's set-up, before the call): w/h/b AT V and f AT SEED N
(fill bytes) as gen_arrive.

Set every case: the RMB buffer [147954] (RMB), the automap buffer
[196DA4], XnGine's two terrain maps [C28C0]/[C28C4] and the quarters
(C2893.., [1A94C4]), the flags word [195BF8] points to, a building-kind
table (zero after boot: [195C90] entries at 1918D4, kinds aimed at the
texture words the RMBs use), the climate bytes and [1A94D0].

Stubbed (answers): 14B45B Y (the base plus 13h per call), CE808 SZ (base
plus 101h per call), 85163 MDL (base xor the call count), 135DE4 PIC (0
for the case's first K calls, then PICREC), 135E39 TW, C7F07 OR, and the
fatal box X. The calls go into the line as their count and FNV digest.

The object system's pool allocator and find-by-id run natively
(harness/fastobj.py): same results, a third of the time.

Line: case K | op args | steps | answers | ncalls digest | result | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import fastobj  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
WORK = 0x600000             # [195C44]
NAMEBUF = 0x610000          # [147954] as gen_arrive (replaced below)
BLOCK = 0x630000            # [195BDC]
RMB = 0x700000              # the RMB buffer (up to 17800h)
AUTOMAP = 0x720000          # [196DA4] (8 x 8 blocks of 1000h)
TB, TC = 0x760000, 0x780000  # [C28C0], [C28C4] (12000h each)
FLAGS = 0x79F000            # [195BF8]'s word
PICREC = 0x79F100           # 135DE4's record
SCRATCH = (0x700000, 0xA0000)
DGROUP = (0x170000, 0x1B4000 - 0x170000)
KINDS, KIND_COUNT = 0x1918D4, 0x195C90

exe, game = sys.argv[1], sys.argv[2]
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
REGIONS = [17, 23, 5, 20]
# texture words of flats and people the RMBs use most (scanned from
# BLOCKS.BSA), for the building-kind table
TEXTURES = [0x6394, 0x690d, 0x6388, 0x691b, 0x6392, 0x6916, 0x691a, 0x6393, 0x638b, 0x6396, 0x6680, 0x6600,
            0x5c1c, 0x5c14, 0x5c16, 0x5c13, 0x5c1d, 0x5c17, 0x5c11, 0x5c19, 0x5c02, 0x5b10, 0x5c07, 0x5c04]
# blocks naming a section KRAVE01.HS2, and a few others, for [1A5C26]
FIXED = ['KRAVAL00.RMB', 'KRAVGL00.RMB', 'KRAVBL00.RMB', 'TVRNAL01.RMB', 'NOSUCH00.RMB']

calls = []
st = {'y': 0, 'sz': 0, 'mdl': 0, 'pic': 0, 'nils': 0, 'n': [0, 0, 0, 0]}


def session(region):
    e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
    e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    e.w32(0x1A49FC, DIRS_AREA)
    e.w32(0x1A49F8, DIRS_AREA)
    e.w32(0x1A49F4, FILES_AREA)
    e.w32(0x1A4A00, FILES_AREA)
    e.w32(0x1A4A08, 0)
    for fn, s in ((0x6D491, 'MAPS.BSA'), (0x6D491, 'BLOCKS.BSA'), (0x6D491, 'HAZE.000'), (0x6D430, 'dummy')):
        e.write(NAME, s.encode() + b'\0')
        e.call(fn, eax=NAME)
    e.write(0x1a5b88, b'MAPSAVE.SAV\0')
    e.w32(0x195c44, WORK)
    e.w32(0x147954, NAMEBUF)
    e.write(NAME, b'MAPS.BSA\0')
    e.w32(0x196aac, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    e.call(0x8d8cc)
    log = []
    e.record(0x1dc12, 'S', log, regs=('eax',))
    e.record(0xc2d81, 'C', log, regs=('eax', 'edx'), ret=lambda: 0)
    e.w8(0x196268, region)
    e.call(0x1dd39, eax=region)
    stubs(e)
    fastobj.install(e)
    return e, d, dos.Snapshot(e, d)


def answer(tag):
    def f(uc=None):
        i = st['n']
        if tag == 'Y':
            v = st['y'] + 0x13 * i[0]
            i[0] += 1
        elif tag == 'SZ':
            v = st['sz'] + 0x101 * i[1]
            i[1] += 1
        elif tag == 'MDL':
            v = st['mdl'] ^ i[2]
            i[2] += 1
        else:
            v = 0 if i[3] < st['nils'] else PICREC
            i[3] += 1
        return v & 0xFFFFFFFF
    return f


def stubs(e):
    for a, tag, regs in ((0x14b45b, 'Y', ('eax', 'edx')), (0xce808, 'SZ', ('eax',)), (0x85163, 'MDL', ('eax',)),
                         (0x135de4, 'PIC', ('eax', 'edx'))):
        e.record(a, tag, calls, regs=regs, ret=answer(tag))
    e.record(0x135e39, 'TW', calls, regs=())
    e.record(0xc7f07, 'OR', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
    e.fatal_box('X', calls, regs=())


def common_steps(steps, e):
    def w(k, at, v):
        steps.append([k, '%x' % at, '%x' % (v & 0xFFFFFFFF)])
    w('w', 0x147954, RMB)
    w('w', 0x196da4, AUTOMAP)
    w('w', 0xc28c0, TB)
    w('w', 0xc28c4, TC)
    w('w', 0x195bf8, FLAGS)
    w('h', FLAGS, r.choice([0, 4, 0xfffb, 0xffff, 0x1234]))
    # the quarters' location ids and the one at the camera
    q = [r.getrandbits(32) for _ in range(4)]
    for i in range(4):
        w('w', 0xc2893 + 4 * i, q[i])
    w('w', 0x1a94c4, r.choice(q + q + [r.getrandbits(32)]))
    if r.random() < 0.3:
        w('w', 0xc2893 + 4 * r.randrange(4), e.u32(0x1a94c4) if False else q[0])
    # a building-kind table: kinds the RMBs' flats and people use, some
    # hiding (+6 bit 1)
    n = r.choice([0, r.randrange(1, 12), r.randrange(1, 40)])
    w('w', KIND_COUNT, n)
    for i in range(n):
        w('h', KINDS + 0x28 * i, r.choice(TEXTURES + [r.getrandbits(16)]))
        w('b', KINDS + 0x28 * i + 6, r.choice([0, 2, 2, 3, 0xfd, 0xff]))
    w('b', 0x1a949c, r.randrange(4))
    w('b', 0x19627b, r.choice([0, 1, 2, r.randrange(0xdf, 0xea)]))
    w('h', 0x1a94d0, r.getrandbits(16))
    w('b', 0x196280, r.choice([0, 1]))
    w('b', 0x1962aa, r.choice([0] * 9 + [1]))
    w('h', PICREC + 6, r.choice([0, 1, 0xfe, 0xff, 0x100, r.getrandbits(16)]))


def town_steps(steps, e, info):
    def w(k, at, v):
        steps.append([k, '%x' % at, '%x' % (v & 0xFFFFFFFF)])
    w('b', 0x1968bb, e.u8(0x1968bb) ^ r.choice([0, 0, 0x10]))
    if r.random() < 0.08:
        w('b', 0x1a5c26, 1)
        name = r.choice(FIXED).encode() + b'\0'
        for i, c in enumerate(name):
            w('b', 0x1a5b38 + i, c)
    if r.random() < 0.1 and info['nlist']:
        # a building list entry whose id is not the building's
        i = r.randrange(info['nlist'])
        w('w', info['list'] + 0x1a * i + 0x14, r.getrandbits(32))
    if r.random() < 0.15:
        # the location's kind (+22h: the closing odds)
        w('b', BLOCK + 0x22, r.choice([0, 1, 2, 3]))


def build(e, steps):
    for s in steps:
        k = s[0]
        a = [int(x, 16) for x in s[1:]]
        if k == 'w':
            e.w32(a[0], a[1])
        elif k == 'h':
            e.w16(a[0], a[1])
        elif k == 'b':
            e.w8(a[0], a[1])
        elif k == 'f':
            e.write(a[0], bytes(fill(a[1], a[2])))


def read_town(e, t):
    """1E3D3 and 86B0B's copies; returns the building list's address and
    length."""
    e.call(0x1e3d3, eax=0x196a88, edx=t)
    o, b = e.u32(0x196a88 + 0xc), e.u32(0x196a88 + 0x10)
    e.write(e.u32(0x195ac4), e.read(o, 0x37))
    e.w32(0x195bdc, BLOCK)
    e.write(BLOCK, e.read(b, 0x30))
    return {'list': e.u32(BLOCK + 0x2b), 'nlist': e.u16(BLOCK + 0x29), 'w': e.u8(BLOCK + 0x20),
            'h': e.u8(BLOCK + 0x21)}


def synthetic_rmb(steps):
    """A small RMB for the building op: N sections at 1A78h, each with
    random small counts; kinds and guild words aimed."""
    def w(k, at, v):
        steps.append([k, '%x' % at, '%x' % (v & 0xFFFFFFFF)])
    steps.append(['f', '%x' % RMB, '%x' % r.getrandbits(32), '%x' % 0x1a78])
    nsec = r.randrange(1, 4)
    w('b', RMB, nsec)
    p = RMB + 0x1a78
    secs = []
    for s in range(nsec):
        start = p
        for part in range(2):
            c = [r.choice([0, 0, 1, 2]), r.choice([0, 1, 2, 3]), r.choice([0, 1]), r.choice([0, 1, 2]),
                 r.choice([0, 1])]
            if part == 0 and r.random() < 0.1:
                c[:3] = [0, 0, 0]
            size = 0x11 + c[0] * 0x42 + c[1] * 0x11 + c[2] * 0x10 + c[3] * 0x11 + c[4] * 0x13
            steps.append(['f', '%x' % p, '%x' % r.getrandbits(32), '%x' % size])
            for i in range(5):
                w('b', p + i, c[i])
            q = p + 0x11
            for i in range(c[0]):
                w('h', q, r.choice([0, 5, 10, 11, 0x1f4, r.getrandbits(16)]))
                w('w', q + 0x28, r.choice([0, 1, -1, 0x100, -0x100, r.getrandbits(32)]))
                q += 0x42
            for i in range(c[1]):
                t = r.choice([0x6394, 0x6380 | r.choice([0xa, 0xb, 0xc, 0xf, 0x10, 0x11, 0x12, 0x13, 0x14, 0, 1, 2]),
                              r.choice(TEXTURES), r.getrandbits(16)])
                w('h', q + 0xc, t)
                q += 0x11
            q += c[2] * 0x10
            for i in range(c[3]):
                w('h', q + 0xc, r.choice(TEXTURES + [r.getrandbits(16)]))
                w('h', q + 0xe, r.choice([0, 0, r.getrandbits(16)]))
                q += 0x11
            p = q + c[4] * 0x13
        w('w', RMB + 0x5c3 + 4 * s, start)
        w('b', RMB + 0x295 + 0x1a * s + 6, r.choice([0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0, 5]))
        w('h', RMB + 0x295 + 0x1a * s, r.choice([0, 0, 0x2a, 0x6c, 0x1fe]))
        secs.append(s)
    return secs


def digests(e, d):
    return '%08x %08x %x %08x %08x' % (fnv(e.read(*DGROUP)), fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena,
                                       fnv(e.read(*SCRATCH)), fnv(e.read(0, 0x100)))


def run(e, d, k, op, args, steps):
    calls.clear()
    st['n'] = [0, 0, 0, 0]
    st['y'], st['sz'], st['mdl'] = r.getrandbits(16), r.getrandbits(12), r.getrandbits(32)
    st['nils'] = r.choice([0, 0, 0, 1, 2])
    build(e, steps)
    head = 'case %x | %s %s | %s | %x %x %x %x' % (
        k, op, ' '.join('%x' % a for a in args), ' '.join(':'.join(s) for s in steps) or '-',
        st['y'], st['sz'], st['mdl'], st['nils'])
    world = e.u32(0x195ac4)
    try:
        if op == 'blocks':
            e.call(0x1ec32, budget=1_000_000_000)
        elif op == 'building':
            # the block the buildings go under: a child of the world
            blk = e.call(0x8dce3, eax=world, edx=0, ebx=0x1ad)
            e.call(0x84f8f, eax=blk, edx=args[1])
        elif op == 'flat':
            e.call(0x845f1, eax=world, edx=args[1], ebx=args[2], ecx=args[3])
        elif op == 'door':
            e.call(0x843e0, eax=world, edx=args[1], ebx=args[2], ecx=args[3])
        elif op == 'ground':
            e.call(0x88551, eax=args[1], edx=args[2])
        elif op == 'misc':
            blk = e.call(0x8dce3, eax=world, edx=0, ebx=0x1ad)
            e.call(0x1e928, eax=blk)
        res = '-'
    except emu.Fault:
        res = 'fault'
    except emu.GameExit:
        res = 'exit'
    except emu.Hang as x:
        res = 'hang'
        if os.environ.get('LOG'):
            sys.stderr.write('hang %s\n' % x)
    log = ' ; '.join(calls)
    if os.environ.get('LOG'):
        sys.stderr.write('%x %s %s: %s\n' % (k, op, res, log[:600]))
    print('%s | %x %08x | %s | %s' % (head, len(calls), fnv(log.encode()), res,
                                       digests(e, d) if res not in ('fault', 'hang') else '-'))


k = 0
per = count // len(REGIONS)
for region in REGIONS:
    e, d, snap = session(region)
    print('region %x | -' % region)
    nloc = e.u32(0x196a28)
    towns = {}
    for _ in range(per):
        op = r.choice(['blocks'] * 6 + ['building', 'building', 'flat', 'door', 'ground'])
        snap.restore()
        e.write(0, bytes(0x100))
        e.write(SCRATCH[0], bytes(SCRATCH[1]))
        steps = []
        args = []
        if op == 'blocks':
            t = r.randrange(nloc)
            info = read_town(e, t)
            if info['w'] * info['h'] > 16 and r.random() < 0.7:
                # mostly small towns (speed); the big ones sometimes
                for _ in range(20):
                    t = r.randrange(nloc)
                    snap.restore()
                    info = read_town(e, t)
                    if info['w'] * info['h'] <= 16:
                        break
            common_steps(steps, e)
            town_steps(steps, e, info)
        else:
            # a town read for the world and block (ids, counters, lists)
            t = r.randrange(nloc)
            read_town(e, t)
            common_steps(steps, e)
            if op == 'building':
                secs = synthetic_rmb(steps)
                args = [r.choice(secs)]
                for at, v in ((0x1967f8, r.getrandbits(20)), (0x1967f0, r.getrandbits(20)),
                              (0x1967f4, r.getrandbits(16)), (0x1967fc, r.choice([0, 0x200, 0x400, 0x7ff, 0x801,
                                                                                    r.getrandbits(32)])),
                              (0x196808, r.randrange(4)), (0x196800, r.choice([0, 0x21, 0x32, 0x42, 100]))):
                    steps.append(['w', '%x' % at, '%x' % v])
                steps.append(['w', '196a2c', '%x' % RMB])
            elif op == 'flat':
                args = [r.choice([0xc7 << 7 | r.randrange(0x80), 0xd2 << 7 | r.randrange(0x80), r.choice(TEXTURES),
                                  r.getrandbits(16), 0xffff0000 | r.getrandbits(16)]),
                        r.choice([0, r.getrandbits(16), 0xffff8000 | r.getrandbits(15), 0x1ff]), r.choice([0, 1, 1])]
            elif op == 'door':
                args = [r.getrandbits(16), r.getrandbits(8), r.choice([0, 1])]
            else:
                steps.append(['f', '%x' % (RMB + 0x6cb), '%x' % r.getrandbits(32), '200'])
                for i in range(r.randrange(8)):
                    steps.append(['b', '%x' % (RMB + 0x6cb + r.randrange(0x200)),
                                  '%x' % r.choice([0xff, 0x37, 0x38, 0x3f, 0x77, 0x83, 0x84, 0x87, 0])])
                steps.append(['w', '196a2c', '%x' % RMB])
                args = [r.getrandbits(17), r.choice([r.getrandbits(17), r.getrandbits(17) & ~0x7fff | 1,
                                                     r.getrandbits(32)])]
        run(e, d, k, op, [t] + args, steps)
        k += 1
    e.close()


def aim1(e, nloc):
    """Aim block 1: the building counter not 0 on entry, towns of 64
    squares (the 42h odds; the block sizes stepped over the real list, so
    the first mismatch usually ends the run), a fixed name whose 9th
    character is not the record's, terrain maps filled (the scenery's FFh
    keeps the low 2 bits) and, with no quarter at the camera, map
    pointers that put a wrong quarter's writes into the digested area."""
    op = r.choice(['blocks', 'blocks', 'blocks', 'ground'])
    t = r.randrange(nloc)
    info = read_town(e, t)
    if op == 'blocks' and info['w'] * info['h'] > 16:
        for _ in range(20):
            t = r.randrange(nloc)
            snap.restore()
            info = read_town(e, t)
            if info['w'] * info['h'] <= 16:
                break
    steps = []
    common_steps(steps, e)
    args = []
    if op == 'blocks':
        town_steps(steps, e, info)
        steps.append(['w', '196808', '%x' % r.choice([1, 5, 0x100, 0xffff])])
        x = r.random()
        if x < 0.3:
            wd, ht = r.choice([(8, 8), (4, 16), (16, 4), (8, 8), (7, 9)])
            steps.append(['b', '%x' % (BLOCK + 0x20), '%x' % wd])
            steps.append(['b', '%x' % (BLOCK + 0x21), '%x' % ht])
            steps.append(['b', '%x' % (BLOCK + 0x22), '%x' % r.choice([0, 0, 1])])
        elif x < 0.45:
            name = r.choice(['TVRNAL01XRMB', 'TVRNAL01.RMB', 'GENRAL03ZRMB']).encode() + b'\0'
            steps.append(['b', '1a5c26', '1'])
            for i, c in enumerate(name):
                steps.append(['b', '%x' % (0x1a5b38 + i), '%x' % c])
    else:
        steps.append(['f', '%x' % (RMB + 0x6cb), '%x' % r.getrandbits(32), '200'])
        for i in range(r.randrange(40)):
            steps.append(['b', '%x' % (RMB + 0x7cb + r.randrange(0x100)), 'ff'])
        steps.append(['w', '196a2c', '%x' % RMB])
        args = [r.getrandbits(17), r.choice([r.getrandbits(17), r.getrandbits(17) & ~0x7fff | 1])]
    # the terrain maps not empty
    steps.append(['f', '%x' % TB, '%x' % r.getrandbits(32), '12000'])
    steps.append(['f', '%x' % TC, '%x' % r.getrandbits(32), '12000'])
    if r.random() < 0.4:
        # no quarter at the camera; a wrong quarter (4: C2879h from
        # 187F40) would write at 740000h on
        steps.append(['w', '1a94c4', '%x' % r.getrandbits(32)])
        for i in range(4):
            steps.append(['w', '%x' % (0xc2893 + 4 * i), '%x' % r.getrandbits(32)])
        steps.append(['w', 'c28c0', '%x' % (0x740000 - 0xc2879)])
        steps.append(['w', 'c28c4', '%x' % (0x760000 - 0xc2879)])
    return op, [t] + args, steps


def aim2(e, nloc):
    """Aim block 2: 1E928 (the block's own models and flats) directly on a
    synthetic RMB: flat textures of the archives it tells apart (1F5h..
    1F9h, 1FEh, D2h, others), +0Eh words 0 with +0Fh/+10h bytes not."""
    t = r.randrange(nloc)
    read_town(e, t)
    steps = []
    common_steps(steps, e)
    nm, nf = r.randrange(4), r.randrange(1, 10)
    steps.append(['f', '%x' % RMB, '%x' % r.getrandbits(32), '%x' % 0x1a78])
    steps.append(['b', '%x' % (RMB + 1), '%x' % nm])
    steps.append(['b', '%x' % (RMB + 2), '%x' % nf])
    models, flats = RMB + 0x10000, RMB + 0x11000
    steps.append(['w', '%x' % (RMB + 0x6c3), '%x' % models])
    steps.append(['w', '%x' % (RMB + 0x6c7), '%x' % flats])
    steps.append(['f', '%x' % models, '%x' % r.getrandbits(32), '%x' % (nm * 0x42 + 1)])
    steps.append(['f', '%x' % flats, '%x' % r.getrandbits(32), '%x' % (nf * 0x11 + 1)])
    for i in range(nf):
        f = flats + 0x11 * i
        c = r.choice([0x1f5, 0x1f6, 0x1f7, 0x1f8, 0x1f9, 0x1fd, 0x1fe, 0x1ff, 0xd2, 0xd2, 0xd1, 0xd3, 0xc7])
        steps.append(['h', '%x' % (f + 0xc), '%x' % (c << 7 | r.randrange(0x80))])
        if r.random() < 0.7:
            steps.append(['h', '%x' % (f + 0xe), '0'])
            steps.append(['b', '%x' % (f + 0x10), '%x' % r.choice([0, 1, 0x80, 0xff])])
    for at, v in ((0x196aa4, r.getrandbits(24)), (0x196aa8, r.getrandbits(24)), (0x196a2c, RMB)):
        steps.append(['w', '%x' % at, '%x' % v])
    return 'misc', [t], steps


# aimed blocks: after every random case, each from its own stream, so the
# lines above stay as they were
for blk, (fn, n) in enumerate([(aim1, 80), (aim2, 60)], 1):
    r = random.Random(int(sys.argv[3]) * 1000 + blk if len(sys.argv) > 3 else 1000 + blk)
    region = REGIONS[blk % len(REGIONS)]
    e, d, snap = session(region)
    print('region %x | -' % region)
    nloc = e.u32(0x196a28)
    for _ in range(n):
        snap.restore()
        e.write(0, bytes(0x100))
        e.write(SCRATCH[0], bytes(SCRATCH[1]))
        op, args, steps = fn(e, nloc)
        run(e, d, k, op, args, steps)
        k += 1
    e.close()
