"""A dungeon's blocks (src/dungeonblock.rs, tests/dungeonblock.rs): fs2df.c
35D6D with 36233, 367E5, 361B7, 369A0, 36A41, 36AA7, 36C6F, 36DC9, 36F18
and XnGine's 135E90 - on regionworld's session (a real region loaded,
MAPS.BSA open, the object system started), restored before each case.

Each case first reads dungeon D of the region's list as 86794 does (1E0C6
into 196A88, its object and block copied over the world and [195BDC]) and
opens BLOCKS.BSA ([196AA0]); then
  block D I      35D6D(19676C + 4 I)
  blocks D I N   35D6D for blocks I .. I+N-1 in turn (the action records'
                 count carries on from one to the next)
Steps (after the read, before the call): w/h/b AT V, f AT SEED N (fill
bytes), P SEED (135D00's answers: 16 picture records at PICS, 20h apart,
each +0Ch pointing to its 40h-byte part at SUB, SUB filled from SEED).

Set every case: XnGine's texture cache (133F6C, 400h; 134BFA, 8 bytes)
filled, so 135E90's clearing shows.

Stubbed (answers): 135D00 PIC (0 for the case's first K calls, else
PICS + 20h x ((file x 31 + frame) & 15)), 135E39 TW, C7F07 OR, and the
fatal box X. The calls go into the line as their count and FNV digest.

Line: case K | op args | steps | K | ncalls digest | result | digests"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from regionworld import RegionWorld  # noqa: E402

BLOCK = 0x630000            # [195BDC] (the location's block copy)
PICS, SUB = 0x620000, 0x621000
WORK = (0x600000, 0x10000)  # [195C44] (the RDB; 361B7 patches it)
CACHE = (0x133F6C, 0x400)
CACHE_WORDS = (0x134BFA, 8)
NAME = 0x3F0000
CURRENT = 0x196a88

exe, game = sys.argv[1], sys.argv[2]
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 400
REGIONS = [17, 23, 5, 26]
# dungeons with a tower block (gen_arrive's TOWERS)
TOWERS = {17: [227], 23: [17], 26: [2, 35], 5: [10, 114, 130]}

calls = []
st = {'nils': 0, 'n': 0}


def pic(uc=None):
    e = st['e']
    a, d = e.reg('eax'), e.reg('edx')
    i = st['n']
    st['n'] += 1
    v = 0 if i < st['nils'] else PICS + 0x20 * ((a * 31 + d) & 15)
    return v & 0xFFFFFFFF


def session(region):
    rw = RegionWorld(exe, game, region)
    e = rw.e
    st['e'] = e
    e.record(0x135d00, 'PIC', calls, regs=('eax', 'edx', 'ebx'), ret=pic)
    e.record(0x135e39, 'TW', calls, regs=())
    e.record(0xc7f07, 'OR', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
    e.fatal_box('X', calls, regs=())
    return rw


def read_dungeon(e, dn):
    """1E0C6 and 86794's copies, BLOCKS.BSA opened; the block count."""
    e.call(0x1e0c6, eax=CURRENT, edx=dn)
    o, b = e.u32(CURRENT + 0xc), e.u32(CURRENT + 0x10)
    e.write(e.u32(0x195ac4), e.read(o, 0x37))
    e.w32(0x195bdc, BLOCK)
    e.write(BLOCK, e.read(b, 0x30))
    e.write(NAME, b'BLOCKS.BSA\0')
    e.w32(0x196aa0, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    return e.u8(0x196ab3)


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
        elif k == 'P':
            for i in range(16):
                e.w32(PICS + 0x20 * i + 0xc, SUB + 0x40 * i)
            e.write(SUB, bytes(fill(a[0], 0x400)))


def common_steps(steps):
    steps.append(['f', '%x' % CACHE[0], '%x' % r.getrandbits(32), '%x' % CACHE[1]])
    steps.append(['f', '%x' % CACHE_WORDS[0], '%x' % r.getrandbits(32), '8'])
    steps.append(['P', '%x' % r.getrandbits(32)])


def digests(rw):
    e = rw.e
    return '%s %08x %08x %08x' % (rw.digests(), fnv(e.read(*WORK)), fnv(e.read(*CACHE) + e.read(*CACHE_WORDS)),
                                  fnv(e.read(0, 0x100)))


def run(rw, k, op, args, steps):
    e = rw.e
    calls.clear()
    st['n'] = 0
    st['nils'] = r.choice([0, 0, 0, 1, 2])
    build(e, steps)
    head = 'case %x | %s %s | %s | %x' % (k, op, ' '.join('%x' % a for a in args),
                                         ' '.join(':'.join(s) for s in steps) or '-', st['nils'])
    try:
        if op == 'block':
            e.call(0x35d6d, eax=0x19676c + 4 * args[1], budget=1_000_000_000)
        else:
            for i in range(args[1], args[1] + args[2]):
                e.call(0x35d6d, eax=0x19676c + 4 * i, budget=1_000_000_000)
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
        sys.stderr.write('%x %s %s %s: %s\n' % (k, op, args, res, log[:300]))
    print('%s | %x %08x | %s | %s' % (head, len(calls), fnv(log.encode()), res,
                                       digests(rw) if res not in ('fault', 'hang') else '-'))


def pick_dungeon(rw, region):
    if region in TOWERS and r.random() < 0.25:
        return r.choice(TOWERS[region])
    return r.randrange(rw.dungeons)


k = 0
per = count // len(REGIONS)
for region in REGIONS:
    rw = session(region)
    print('region %x | -' % region)
    for _ in range(per):
        rw.restore()
        e = rw.e
        # outside the snapshot: low memory and the work buffer
        e.write(0, bytes(0x100))
        e.write(WORK[0], bytes(WORK[1]))
        dn = pick_dungeon(rw, region)
        nb = read_dungeon(e, dn)
        steps = []
        common_steps(steps)
        if nb == 0:
            continue
        if r.random() < 0.8:
            op, args = 'block', [dn, r.randrange(nb)]
        else:
            i = r.randrange(nb)
            op, args = 'blocks', [dn, i, min(nb - i, r.choice([2, 2, 3]))]
        run(rw, k, op, args, steps)
        k += 1
    rw.e.close()
