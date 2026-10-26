"""sound.c's sound-effect channels and music controls (tests/audiosfx.rs,
src/sound.rs): 68C06 the frame update, 68F5E play from an object, 69281/
694B8 play as is, 68BA8 the source, 696A3 stop, 696F9 finished, 697E3
stop the song, 6987B/698AF the music volume, 698EC replay the song.

One boot; each case puts DGROUP and the scratch page back, writes the four
channel records, the camera, the settings and the globals, then runs one
op. HMI SOS's calls are stubbed and logged; their answers (A2460 done,
A2504's handle, A277F, A2941) are drawn per case and logged after the
registers. The heading (C808D) and the checked copies run for real.

Line: case | op args | writes (addr:width:value ...) | result ; calls ;
fnv of DGROUP below 1B4000 (above it the boot's stack: the two boots differ)"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000

CHANNELS, FREE = 0x1a3ae8, 0x12345678
CAMERA, SETTINGS, OPTIONS = 0x300000, 0x300100, 0x300180
OBJS = [0x300200 + 0x40 * i for i in range(6)]
OPS = {'update': 0x68c06, 'at': 0x68f5e, 'ui': 0x69281, 'low': 0x694b8, 'source': 0x68ba8,
       'stop': 0x696a3, 'finished': 0x696f9, 'stopmusic': 0x697e3, 'volagain': 0x6987b,
       'setvol': 0x698af, 'replay': 0x698ec}
DG = (0x170000, 0x46000)

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
SNAP = [(DG[0], e.read(*DG)), (0x300000, bytes(0x1000))]
log = []
answers = []


def answer():
    return answers.pop(0) if answers else 0


for addr, tag, regs, ret in [(0xa2460, 'done', ('eax', 'edx'), True), (0xa2504, 'start', ('eax', 'edx'), True),
                             (0xa2687, 'stop', ('eax', 'edx'), False), (0xa20bf, 'pan', ('eax', 'edx', 'ebx'), False),
                             (0xa1ed5, 'vol', ('eax', 'edx', 'ebx'), False), (0xa2857, 'mstop', ('eax',), False),
                             (0xa0517, 'munload', ('eax',), False), (0xa277f, 'mchan', ('eax',), True),
                             (0x9957d, 'unlock', ('eax', 'edx'), False), (0xa0024, 'free', ('eax', 'edx', 'ebx'), False),
                             (0xa1d3c, 'mvol', ('eax',), False), (0xa2941, 'mdone', ('eax',), True),
                             (0xa27a0, 'mstart', ('eax',), False)]:
    e.record(addr, tag, log, regs=regs, ret=answer if ret else None)


def coord():
    return r.choice([0, 0x18, 0x19, 0x100, 0x300, 0x400, r.getrandbits(12), r.getrandbits(16), r.getrandbits(32)])


def case(n, r, aim):
    leakcheck.case(e, d)
    for a, b in SNAP:
        e.write(a, b)
    del log[:]
    del answers[:]
    w = [(0x1a3f5d, 1, r.choice([1] * 12 + [0])), (0x18dd5c, 4, r.choice([0xe016] * 9 + [0xffffffff])),
         (0x18dd54, 4, r.choice([0xa009] * 9 + [0xffffffff])), (0x18dd60, 4, r.randrange(4)),
         (0x195aa4, 4, CAMERA), (0x195bf8, 4, SETTINGS), (0x195bec, 4, OPTIONS),
         (0x1962b3, 1, r.choice([0, 0, 1])), (0x1a3f1c, 4, r.choice(OBJS + [0])),
         (0x1a3f2c, 4, r.choice([0x300, 0x400, 0x140, 0, r.getrandbits(12)])),
         (0x186dec, 4, r.randrange(0x80)), (0x1a3f48, 4, r.choice([0, 0x300800, 0x97979797])),
         (0x1a3f30, 4, r.randrange(8)), (0x18dc34, 4, r.choice([0, 0x300900]))]
    w += [(SETTINGS + 2, 2, r.choice([0, 1, 0x40, 0x7f, 0x80, r.getrandbits(16)])),
          (OPTIONS + 4, 2, r.getrandbits(16)),
          (CAMERA + 3, 2, r.getrandbits(11) | r.choice([0, 0, 0x8000])),
          (CAMERA + 7, 4, coord()), (CAMERA + 0xb, 4, coord()), (CAMERA + 0xf, 4, coord())]
    for o in OBJS:
        near = r.random() < 0.5
        for k in (7, 0xb, 0xf):
            base = e.u32(CAMERA + k) if False else None
            w.append((o + k, 4, coord() if not near else r.choice([0, 1, 0x10, 0x18, 0x40, 0x200])))
    for ch in range(4):
        rec = CHANNELS + 0x10c * ch
        w += [(rec + 0xf0, 4, r.choice([FREE, FREE, r.randrange(1, 40), 0])),
              (rec + 0xf4, 4, r.choice([0, 0x10, 0x5a, 0x5b, 0x7e, 0x7f, 0x80, 0xffffffff])),
              (rec + 0xfc, 4, r.choice(OBJS + [0, 0])),
              (rec + 0x100, 4, coord()), (rec + 0x104, 4, coord()), (rec + 0x108, 4, coord())]
    if aim:
        # the camera and the sources near each other (inside the falloff),
        # every channel busy, priorities about the plays' own
        w = [t for t in w if not (CAMERA + 7 <= t[0] <= CAMERA + 0x12 or t[0] in OBJS)]
        cx, cy, cz = r.getrandbits(16), r.getrandbits(8), r.getrandbits(16)
        w += [(CAMERA + 7, 4, cx), (CAMERA + 0xb, 4, cy), (CAMERA + 0xf, 4, cz)]
        for o in OBJS:
            w += [(o + 7, 4, cx + r.randrange(-0x300, 0x300)), (o + 0xb, 4, cy + r.randrange(-0x40, 0x40)),
                  (o + 0xf, 4, cz + r.randrange(-0x300, 0x300))]
        for ch in range(4):
            w.append((CHANNELS + 0x10c * ch + 0xf0, 4, r.randrange(1, 40)))
    edge = None
    if aim == 2:
        # the edges the first blocks miss: a source exactly 19h away (the
        # near test), one exactly at a large range (d * 7FFFh wraps), and
        # priority -2 with every channel busy and none below 7Fh
        o = r.choice(OBJS)
        cx, cy, cz = r.getrandbits(20), r.getrandbits(8), r.getrandbits(20)
        far = r.choice([0x19, 0x18, 0x1a, 0x10001, 0x20000, 0x7ffff])
        edge = r.choice(['near', 'range', 'forced'])
        w = [t for t in w if t[0] not in (CAMERA + 7, CAMERA + 0xb, CAMERA + 0xf, o + 7, o + 0xb, o + 0xf, 0x1a3f2c)]
        w += [(CAMERA + 7, 4, cx), (CAMERA + 0xb, 4, cy), (CAMERA + 0xf, 4, cz),
              (o + 7, 4, cx + far), (o + 0xb, 4, cy), (o + 0xf, 4, cz),
              (0x1a3f2c, 4, far if edge == 'range' else r.choice([far, far + 1, 0x300]))]
        for ch in range(4):
            rec = CHANNELS + 0x10c * ch
            w += [(rec + 0xf0, 4, r.randrange(1, 40)), (rec + 0xfc, 4, o),
                  (rec + 0xf4, 4, r.choice([0x7f, 0x80, 0x7f]) if edge == 'forced' else r.choice([0, 0x7f]))]
    for a, width, v in w:
        {1: e.w8, 2: e.w16, 4: e.w32}[width](a, v & ((1 << (8 * width)) - 1))
    op = r.choice(['update'] * 4 + ['at'] * 4 + ['ui', 'low', 'source', 'stop', 'finished', 'stopmusic',
                                                   'volagain', 'setvol', 'replay'])
    args = []
    if op == 'at':
        args = [r.getrandbits(20) | 0x200000, r.randrange(1, 0x8000), r.choice(OBJS + [0]),
                r.choice([0xffffffff, 0xfffffffe, 0, 0x10, 0x5a, 0x7f, 0x80])]
    elif op in ('ui', 'low'):
        args = [r.getrandbits(20) | 0x200000, r.randrange(1, 0x8000)]
    elif op == 'source':
        args = [r.choice(OBJS + [0]), r.randrange(4)]
    elif op in ('stop', 'finished'):
        args = [r.randrange(4)]
    elif op == 'setvol':
        args = [r.randrange(0x80)]
    if edge is not None:
        op = 'update' if edge == 'near' and r.random() < 0.5 else 'at'
        args = [r.getrandbits(20) | 0x200000, r.randrange(1, 0x8000), o,
                0xfffffffe if edge == 'forced' else r.choice([0x10, 0x7f, 0x80])]
        if op == 'update':
            args = []
    answers.extend((0 if edge is not None else r.choice([0, 0, 1, 0x10000, 0xffff, 0x10001, r.randrange(1, 60)]))
                   for _ in range(12))
    regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), args))
    res = e.call(OPS[op], **regs)
    print('%d | %s %s | %s | %x ; %s ; %08x' % (
        n, op, ' '.join('%x' % a for a in args) or '-', ' '.join('%x:%d:%x' % (a, wd, v & 0xffffffff) for a, wd, v in w),
        res, ','.join(log) or '-', fnv(e.read(0x170000, 0x44000))))


for n in range(count):
    case(n, r, False)
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for k in range(400):
    case(count + k, ra, True)
rb = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 2)
for k in range(300):
    case(count + 400 + k, rb, 2)
