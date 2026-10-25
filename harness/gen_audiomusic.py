"""The music chooser (tests/audiomusic.rs, src/music.rs): 77B03 the song
tables for the device, 77B9E which song plays where the player is, 78463
a quest dungeon's song.

One boot; each case puts DGROUP and the scratch page back, writes the
globals and blocks the chooser reads, then runs 77B03 and one op (choose
= 77B9E, quest = 78463). 6974E (play by name) is stubbed and logged.

Line: case | op fm | writes (addr:width:value ...) | result ; plays ;
seed after ; the six table pointers"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000

WORLD, CAMERA, LOCATION, BUILDING = 0x300000, 0x300100, 0x300200, 0x300300
TABLES = [0x1a4fb0, 0x1a4fa8, 0x1a4fac, 0x1a4fa4, 0x1a4fb4, 0x1a4fa0]
QUEST_IDS = [-15534, -15532, -15522, -15518, -15516, -15512, -15510, -15510, -15508, -15504]
FACTIONS = [0x52, 0x54, 0x58, 0x5c, 0x5e, 0x62, 0x6a, 0x24, 0x15, 0x16, 0x18, 0x1a, 0x1b, 0x1d, 0x21, 0x23]
SEED = 0x1889f0

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
SNAP = [(0x170000, e.read(0x170000, 0x46000)), (0x300000, bytes(0x1000))]
log = []
e.record(0x6974e, 'p', log, regs=('eax',))


def edge(lo, n):
    return r.choice([lo - 1, lo, lo + 1, lo + n - 1, lo + n, lo + n + 1, r.randrange(lo - 0x3000, lo + n + 0x3000)])


def case(n, r, aim):
    leakcheck.case(e, d)
    for a, b in SNAP:
        e.write(a, b)
    del log[:]
    op = r.choice(['choose'] * 9 + ['quest'])
    fm = r.choice([0, 1])
    w = [(0x1a3f5e, 1, fm), (0x187ca8, 1, r.choice([1] * 9 + [0])),
         (0x1789fa, 1, r.choice([1, 1, 1, 3, 3, 3, 2, 2, 0, 4, 5])),
         (0x1962a1, 1, r.choice([0, 0, 0, 1])), (0x195ac4, 4, WORLD), (0x195aa4, 4, CAMERA),
         (0x195bdc, 4, LOCATION), (0x195a9c, 4, BUILDING),
         (0x196268, 1, r.randrange(256)), (0x195bf4, 4, r.choice([0, 0x59f, 0x5a0, r.getrandbits(32)])),
         (0x196280, 1, r.choice([0, 1, 1])), (0x195f5e, 2, r.getrandbits(16)),
         (0x195c78, 4, r.choice([0, 0, 0, 1, 0x80000000])), (0x196263, 1, r.choice([0, 0, 0, 1])),
         (0x19627b, 1, r.randrange(0, 12)), (SEED, 4, r.getrandbits(32))]
    for i in range(16):
        w.append((0x195e2a + i, 1, r.choice([0, 1, 2, 3, 4, 5, 6, 7, 0x85, 0x80])))
    wx, wz = r.getrandbits(20), r.getrandbits(20)
    qid = r.choice(QUEST_IDS + [r.getrandbits(16) - 0x8000, 0])
    w += [(WORLD + 7, 4, wx), (WORLD + 0xf, 4, wz),
          (WORLD + 0x1b, 2, r.choice([0xffff, r.getrandbits(16), r.getrandbits(16)])),
          (WORLD + 0x1f, 4, ((qid & 0xffff) << 16) | r.getrandbits(16))]
    bw, bh = r.randrange(0, 9), r.randrange(0, 9)
    w += [(LOCATION + 0x20, 1, bw), (LOCATION + 0x21, 1, bh),
          (LOCATION + 0x22, 1, r.choice([0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 0xff])),
          (CAMERA + 7, 4, edge(wx, bw << 12) & 0xffffffff), (CAMERA + 0xf, 4, edge(wz, bh << 12) & 0xffffffff),
          (BUILDING + 0x18, 1, r.choice(list(range(0x13)) + [0xb, 0xe, 0xe, 0xf, 0x10, 0xff])),
          (BUILDING + 0x12, 2, r.choice(FACTIONS + [0x28, 0x28, r.getrandbits(16), 0x128]))]
    if aim:
        # daytime outdoors, the camera inside the town's rectangle, the
        # town kinds about 77B9E's 9 and 4 tests; the word after the
        # building seed set (77B9E seeds with a word)
        w = [t for t in w if t[0] not in (0x187ca8, 0x1789fa, 0x196280, LOCATION + 0x22, CAMERA + 7, CAMERA + 0xf)]
        bw, bh = max(bw, 1), max(bh, 1)
        w += [(0x187ca8, 1, 1), (0x1789fa, 1, r.choice([1, 1, 1, 2])), (0x196280, 1, 1),
              (LOCATION + 0x20, 1, bw), (LOCATION + 0x21, 1, bh),
              (LOCATION + 0x22, 1, r.choice([4, 8, 9, 9, 9, 10, 0xff])),
              (CAMERA + 7, 4, wx + r.randrange(1, bw << 12)), (CAMERA + 0xf, 4, wz + r.randrange(1, bh << 12)),
              (WORLD + 0x1b, 2, r.getrandbits(15)), (0x195f60, 2, r.getrandbits(16) | 1)]
    for a, width, v in w:
        {1: e.w8, 2: e.w16, 4: e.w32}[width](a, v)
    e.call(0x77b03)
    res = e.call(0x77b9e if op == 'choose' else 0x78463)
    shown = '%x' % res if op == 'quest' else '-'
    print('%d | %s %d | %s | %s ; %s ; %x ; %s' % (
        n, op, fm, ' '.join('%x:%d:%x' % t for t in w), shown, ','.join(log) or '-',
        e.u32(SEED), ' '.join('%x' % e.u32(t) for t in TABLES)))


for n in range(count):
    case(n, r, False)
# aimed block on its own stream (earlier lines unchanged)
ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for k in range(300):
    case(count + k, ra, True)
