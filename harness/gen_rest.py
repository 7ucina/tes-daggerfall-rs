"""rest.c: an hour's recovery 71606, fatigue 7242F, a moment's fatigue
72360, breath 72517, may-I-rest 7269F, room expired 72851, starting a
rest 717EC (tests/rest.rs). Passing out lets time pass for real (4AC01,
time.rs), its callees stubbed as gen_time.py's (harness/timestubs.py,
logged apart: the line holds the log's length and digest; the notice
3EC2A goes to this generator's own stub). DGROUP is restored from the
image every case. Other callees outside rest.c are stubbed and
recorded; skill uses 3D01C, the dice, the sunlight check and the
membership lookup 702A0 (over memberships set under the player object)
run for real.

Line: kind case seed | overrides addr:size:value ... | result calls |
digests player object creature building, globals (hex bytes), seed.
Buffers start as fill(case*4 + k), the compared globals as zeros; the
overrides go on top."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
import timestubs  # noqa: E402
import bound  # noqa: E402
from fill import fill, fnv  # noqa: E402

PREC, OBJ, CRE, BLD, ITEM, WORLD, HERE, AREA = (0x300000, 0x301000, 0x302000, 0x303000, 0x304000, 0x305000,
                                                0x306000, 0x307000)
SIZE = 0x400
GLOBALS = [(0x12b508, 1), (0x1962a4, 1), (0x195cdc, 4), (0x1a4a24, 4), (0x19627e, 1), (0x195af0, 4),
           (0x1a4a2c, 1), (0x1a4a28, 4), (0x196274, 1), (0x196272, 1), (0x190d1a, 1), (0x190dd0, 2),
           (0x190cbc, 4), (0x187ca8, 1), (0x196299, 1), (0x195f6a, 0x47), (0x195b84, 4), (0x1aa644, 4),
           (0x1aa648, 4)]
KINDS = {'recover': 0x71606, 'fatigue': 0x7242f, 'tick': 0x72360, 'breath': 0x72517,
         'canrest': 0x7269f, 'expired': 0x72851, 'start': 0x717ec}

e = emu.Emu(sys.argv[1])
# passing out while out of fatigue recurses for ever when STR+END isn't
# positive; the port gives up before the 65th nested message 42Fh (724DC)
bound.install(e, 0x724dc, 64)
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
calls = []
tlog = timestubs.TimeLog()
ans = {}


def rec(addr, tag, regs, key=None):
    e.record(addr, tag, calls, regs=regs, ret=(lambda: ans[key]) if key else None)


rec(0x3f09f, 'M', ('eax', 'edx'))
rec(0x3ec2a, 'N', ('eax', 'edx'))
rec(0x69938, 'S', ('eax', 'edx', 'ebx'))  # the player's death (2ECBE, run for real) sounds
rec(0x144d00, 'B', ('eax', 'edx', 'ebx', 'ecx'))
rec(0x7df35, 'G', ('eax',), 'building')
# time passing's own guard call (4AC01, run for real) reaches the ported 40C87
e.record(0x40c87, 'W', calls, regs=('eax',), unless=lambda ret: 0x4ab2f <= ret < 0x4b0c3)
rec(0x6cb53, 'I', ('eax', 'edx'), 'image')
timestubs.install(e, tlog, skip={0x3ec2a, 0x72360})  # 72360 is rest.c's own
image = e.read(0x170000, 0x46000)


def w(over, a, size, v):
    over.append((a, size, v & ((1 << (8 * size)) - 1)))


for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 6000):
    leakcheck.case(e)
    kind = r.choice(list(KINDS) + ['recover', 'fatigue', 'tick', 'breath'])
    bufs = (PREC, OBJ, CRE, BLD)
    e.write(0x170000, image)
    for k, a in enumerate(bufs):
        e.write(a, fill(n * 4 + k, SIZE))
    over = []
    player_obj = r.choice([OBJ, OBJ, CRE])
    w(over, 0x195be0, 4, PREC)
    w(over, 0x195aa0, 4, player_obj)
    w(over, 0x195aa4, 4, player_obj)
    w(over, 0x195ac4, 4, WORLD)
    w(over, 0x195a9c, 4, HERE)
    w(over, 0x195bdc, 4, BLD)
    sane = r.random() < 0.93
    # the player record's attributes, fatigue, skills, race
    for off in (0x20, 0x28, 0x30, 0x38):
        w(over, PREC + off, 2, r.choice([r.randrange(5, 101), 100, 120]) if sane else r.choice([0, -5, 30, -100]))
    w(over, PREC + 0x9b, 2, r.choice([0, 1, 63, 64, r.randrange(0, 0x3000), 0xFFFF]))
    w(over, PREC + 0x9d, 2, r.randrange(0, 101))
    w(over, PREC + 0x103, 2, r.randrange(0, 101))
    w(over, PREC + 0x43, 1, r.choice([0, 1, 7, 7, 8, 8, 3]))
    w(over, PREC + 0x8b, 1, r.choice([0, 8, r.randrange(256)]))
    w(over, PREC + 0x89, 1, r.choice([0, 8, r.randrange(256)]))
    clock = r.choice([r.getrandbits(32), r.randrange(0, 518400 * 3)])
    w(over, 0x195bf4, 4, clock)
    w(over, PREC + 0x1fd, 4, (clock - r.choice([0, 960, 961, 5000, r.randrange(2000)])))
    w(over, 0x1789fa, 1, r.choice([0, 1, 2, 3]))
    # the resting creature's block (object + 47h)
    for obj in (OBJ, CRE):
        b = obj + 0x47
        mx = r.choice([1, 10, 100, 300, r.randrange(-5, 500)])
        w(over, b + 0x7e, 2, mx)
        w(over, b + 0x7c, 2, r.randrange(-10, max(mx, 1) + 10))
        spm = r.choice([0, 8, 50, 200, r.randrange(-5, 300)])
        w(over, b + 0x8f, 2, spm)
        w(over, b + 0x8d, 2, r.randrange(-10, max(spm, 1) + 10))
        w(over, b + 0x28, 2, r.randrange(0, 101) if sane else r.randrange(-200, 200))
        w(over, b + 0x43, 1, r.choice([0, 7, 8, 8, r.randrange(256)]))
        w(over, b + 0x236, 1, r.choice([0, 1, 2, 3, 4, 7, r.randrange(256)]))
        w(over, b + 0x234, 2, r.choice([0, 8, r.randrange(0x10000)]))
    w(over, 0x195d7c, 4, r.choice([0, 0, 0, 1]))
    w(over, 0x195b14, 4, r.choice([0, 0, 1]))
    # states
    w(over, 0x196274, 1, r.choice([0, 0x10, 0x13, 8, 0x15]))
    w(over, 0x18dde4, 4, r.choice([0, 0, 1]))
    w(over, 0x1959ac, 1, r.randrange(4))
    w(over, 0x19627d, 1, r.choice([0, 0, 1]))
    w(over, 0x1962a0, 1, r.choice([0, 0, 1]))
    w(over, 0x1940d9, 1, r.choice([0, 0, 0x10]))
    w(over, 0x1940db, 1, r.choice([0, 0, 0x20]))
    w(over, 0x187ca8, 1, r.choice([0, 1, 1]))
    w(over, 0x196283, 1, r.choice([0x6b, 0x6b, 0]))
    w(over, 0x195cdc, 4, r.choice([0, 0, 1, 5, 30, r.randrange(80)]))
    ticks = r.getrandbits(32)
    w(over, 0x46c, 4, ticks)
    w(over, 0x1a4a24, 4, ticks - r.choice([0, 18, 19, 100]))
    w(over, 0x195ae8, 1, r.choice([0, 0x20]))
    w(over, 0x195ab8, 4, r.choice([0, 0, 1]))
    w(over, 0x196277, 1, r.choice([0, 1]))
    w(over, PREC + 0x78, 4, r.choice([0, 0, 7]))
    w(over, PREC + 0x74, 4, r.choice([0x11, 0x22]))
    w(over, WORLD + 0x1f, 4, r.choice([999 << 16, 1000 << 16, r.getrandbits(32)]))
    w(over, WORLD + 0x1b, 2, r.choice([0xFFFF, 3]))
    w(over, BLD + 0x22, 1, r.choice([0, 3, 4, 7, 9, 10, 0x20]))
    w(over, HERE + 0x18, 1, r.choice([0xF, 0xF, 2]))
    w(over, HERE + 0x12, 2, r.choice([0x29, 0x29, 3]))
    w(over, HERE + 0x14, 4, r.choice([0x11, 0x33]))
    w(over, BLD + 0x18, 1, r.choice([0xF, 0xF, 1]))
    w(over, BLD + 0xf, 1, r.choice([2, 0, 3]))
    w(over, BLD + 2, 4, (clock + r.choice([-1, 0, 1, 1000])))
    # the tavern's room in the record here (1F5FD, run for real) and the
    # area's beds (markers of kind 2 under [camera+43h], 1F525's 9A0A0)
    w(over, HERE + 0xf, 1, r.choice([2, 0, 3, 0xff]))
    w(over, HERE + 2, 4, (clock + r.choice([-1, 0, 1, 1000])))
    w(over, HERE + 7, 1, r.choice([0, 1, 2, 5]))
    w(over, player_obj + 0x43, 4, r.choice([AREA, AREA, AREA, 0]))
    nb = r.choice([0, 1, 3])
    w(over, AREA + 0x3f, 4, AREA + 0x80 if nb else 0)
    w(over, WORLD + 7, 4, 0x10000)
    w(over, WORLD + 0xf, 4, 0x20000)
    w(over, 0x195ce0, 4, 0)
    w(over, 0x195ce4, 4, 0)
    for i in range(nb):
        b = AREA + 0x80 * (i + 1)
        w(over, b, 1, 0x22)
        w(over, b + 0x37, 4, b + 0x80 if i + 1 < nb else 0)
        w(over, b + 0x3f, 4, 0)
        w(over, b + 0x15, 2, 0)
        w(over, b + 0x1b, 2, 0xc7 << 7 | r.choice([4, 4, 3]))
        w(over, b + 7, 4, 0x10000 + r.randrange(0x7c00))
        w(over, b + 0xb, 4, r.getrandbits(32))
        w(over, b + 0xf, 4, 0x20000 + r.randrange(0x7c00))
        w(over, b + 0x1f, 4, r.getrandbits(32))
    # the player object's memberships (kind 0Ah: guild byte +49h, faction
    # word +4Ah; 702A0 hands back the block, whose first byte rest reads)
    nm = r.choice([0, 0, 1, 2])
    w(over, player_obj + 0x3f, 4, ITEM if nm else 0)
    for i in range(nm):
        o = ITEM + 0x80 * i
        w(over, o, 1, 0xa)
        w(over, o + 0x37, 4, o + 0x80 if i + 1 < nm else 0)
        w(over, o + 0x3f, 4, 0)
        w(over, o + 0x47, 1, r.randrange(256))
        w(over, o + 0x49, 1, r.choice([2, 2, 0, 0x95, r.randrange(256)]))
        w(over, o + 0x4a, 2, r.choice([0, 0x10, r.randrange(0x10000)]))
    for a, size in GLOBALS:  # a cut-off case leaves them as it stopped
        e.write(a, bytes(size))
    for a, size, v in over:
        e.write(a, v.to_bytes(size, 'little'))
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    ans.update(building=r.choice([0, BLD, BLD]), image=r.getrandbits(32))
    calls.clear()
    tlog.clear()
    args = {}
    if kind == 'recover':
        args = dict(eax=r.choice([player_obj, CRE, OBJ]))
    elif kind == 'fatigue':
        args = dict(eax=r.choice([-11, -44, -1000, -0x3000, 1, 300, 0x7000, r.randrange(-5000, 5000)]) & 0xFFFFFFFF)
    try:
        res = '%x' % e.call(KINDS[kind], budget=20_000_000, **args)
    except emu.Hang:
        res = 'hang'
    except emu.Bound:
        res = 'bound'  # stopped where the port gives up: calls and state kept
    except emu.Fault:
        res = 'fault'  # the calls and state at the fault are kept
    if res == 'hang':  # how far it got depends on the budget: nothing else kept
        calls[:] = []
    ds = ' '.join('%08x' % fnv(e.read(a, SIZE)) for a in bufs)
    gl = ''.join(e.read(a, s).hex() for a, s in GLOBALS)
    print('%s %d %x %s | %s | %s %s | %s %s %s' % (
        kind, n, seed, ' '.join('%x' % v for v in args.values()) or '-',
        ' '.join('%x:%d:%x' % o for o in over), res, ' ; '.join(calls) or '-',
        ds if res != 'hang' else '-', gl if res != 'hang' else '-',
        ('%x %s' % (e.u32(emu.RAND_SEED), timestubs.time_digest(tlog))) if res != 'hang' else 0))
