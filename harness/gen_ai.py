"""The creatures' minds (tests/ai.rs, src/ai.rs): the frame 61E9B, the
choice of foe 61CBC, deciding 615E0, closing in 63512 with its steps
63846/63FCF/63ED8 and the compass 6379A, the animation state 62700/62855,
turning 62229, noises 6310D/633BC, hearing 6328F, taking the player on
631DD, picking spells 629F8/62B0A/62C15 and its twin 62CB6 (8EA20) and
casting 62D57, the knock back 2F824, gravity 80CF9, falling 63B47, settling 2682B and
XnGine's polar point CE6E2.

A pool-backed world (harness/poolworld.py), made in this order every
case: the player (300h) and its containers, the camera (80h) and four
creatures (300h) under the world; then under each creature a spellbook
(kind 16h, 50h) holding the case's number of spells (59h), and under the
player its number of spells (59h). Bodies of the player and creatures get
fill(seed) bytes; spells a record of effect types whose cost formula is
one of the seven (3A0C0 runs for real). Then the case's writes. Low
memory is put back as booted every case.

Stubbed (tag): XnGine's heading C808D "H" (answers (a^b^c^d) & 7FFh);
the collision move 2257C "C" (logs the object, the point, the headings,
the table and the flag; then takes the next scripted report: [196D64]'s
bits 1, 2, 10h replaced, [195AB8], [195C74] and [196277] set, and the
object put at the point unless the report says it stuck); 23C72 "V"
(answers), 9A915 "B" (answers an object), the sound 69938 "S", and the
ported routines with hook sets of their own: 733AD, 73DF9, 5B107, 2E914
(tag = the address). The dword 63512 finds at its ebp-0Ch is read at each
of its calls (`stale`).

Line: n op args | writes | answers | result calls | digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
BUDGET = 20_000_000
LOW = e.read(0, 0x10000)
KINDS = 0x18487E
FORMULA = 0x17B202

calls = []
stales = []
q = {}


def popper(key, default=0):
    return lambda: q[key].pop(0) if q[key] else default


def heading(m):
    a, b, c, d = (m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx'))
    v = (a ^ b ^ c ^ d) & 0x7FF
    calls.append('H %x %x %x %x %x' % (a, b, c, d, v))
    m.set_reg('eax', v)


def collide(m):
    obj, to, flag = m.reg('eax'), m.reg('ebx'), m.reg('ecx')
    v = [m.u32(to + 4 * i) for i in range(7)]
    calls.append('C %x %s %x' % (obj, ' '.join('%x' % x for x in v), flag))
    bits, fall, floor, surf, stuck = q['col'].pop(0) if q['col'] else (0x10, 0, 0, 0, 0)
    m.w16(0x196d64, (m.u16(0x196d64) & ~0x13) | bits)
    m.w32(0x195ab8, fall)
    m.w32(0x195c74, floor)
    m.w8(0x196277, surf)
    if not stuck:
        for i in range(3):
            m.w32(obj + 7 + 4 * i, v[i])


def stale(m):
    stales.append(m.u32(m.reg('esp') - 0x10))
    return emu.PASS


e.stub(0xc808d, heading)
e.stub(0x2257c, collide)
e.stub(0x63512, stale)
e.record(0x23c72, 'V', calls, regs=('eax', 'edx'), ret=popper('sight'))
e.record(0x9a915, 'B', calls, regs=('eax', 'edx'), ret=popper('block'))
e.record(0x69938, 'S', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x733ad, '733ad', calls, regs=('eax',))
e.record(0x73df9, '73df9', calls, regs=('eax', 'edx'))
e.record(0x5b107, '5b107', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: 0)
e.record(0x2e914, '2e914', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: 0)

KIND_FLAGS = {k: e.u16(KINDS + 0x1d * k) for k in range(0, 0x3b)}
RANGED = [k for k, f in KIND_FLAGS.items() if f & 0x20] or [0x12]
FLIERS = [k for k, f in KIND_FLAGS.items() if f & 1] or [0x12]
SWIMMERS = [k for k, f in KIND_FLAGS.items() if f & 0x40] or [0x12]
TYPES = [t for t in range(0x60) if 1 <= e.u8(FORMULA + t) <= 7]


A, C = 0x41C64E6D, 0x3039
AI = pow(A, -1, 1 << 32)


def aim(k, val, first_ok=None):
    """A seed whose k-th rand() (1-based) gives `val`; with `first_ok`,
    one whose first rand() also passes it."""
    for _ in range(64 if first_ok is None else 1 << 17):
        s = (val << 16) | r.getrandbits(16) | (r.getrandbits(1) << 31)
        for _ in range(k):
            s = ((s - C) * AI) & 0xFFFFFFFF
        if first_ok is None or first_ok(((s * A + C) >> 16) & 0x7FFF):
            return s
    return s


def at_dist(o, d):
    """Writes putting `o` d across from the creature c0 (same height)."""
    return [(o + 7, 4, (e.u32(crs[0] + 7) + d) & 0xFFFFFFFF), (o + 0xb, 4, e.u32(crs[0] + 0xb)),
            (o + 0xf, 4, e.u32(crs[0] + 0xf))]


def near(w, o, base, spread):
    for k, v in zip((7, 0xb, 0xf), base):
        w.append((o + k, 4, (v + r.randrange(-spread, spread + 1)) & 0xFFFFFFFF))


def creature(w, c, others, player):
    b = c + 0x47
    kind = r.choice([0x12, 0x15, 0x1d, 0x1d, 0x2a, 0x2b, 0x30, r.choice(RANGED), r.choice(RANGED),
                     r.choice(FLIERS), r.choice(SWIMMERS), r.randrange(0x3b), r.randrange(0x12, 0x2b)])
    flags = r.choice([0, 0x80, 0x100, 0x180, 0x108, 0x188, 0x8000, 0x8180, 0x4000, 0x4180, 0x2180, 0x20, 0x800, 2, 0x182,
                      r.getrandbits(16)])
    w += [(c, 1, 0x12), (b + 0x43, 1, kind), (b + 0x40, 2, flags),
          (b + 0x70, 4, r.choice(others + [player, player, 0, r.choice([0x1d, 0])])),
          (b + 0x74, 4, r.choice([0, 0, 0, 5, 30, 1000, r.getrandbits(32)])),
          (b + 0x4c, 4, r.choice([0, 0, 0, 1, 0x100, 0x1900, 0x8000, 0xEFFF, 0xF000, 0x10000, 0x12000, 0x20000,
                                   -0x200 & 0xFFFFFFFF])),
          (b + 0x8d, 2, r.choice([0, 0, 5, 100, 0xFFF0])), (b + 0x1fd, 4, r.choice([0, 0, 1, 2, 50])),
          (b + 0x229, 1, r.choice([0, 0, 1])), (b + 0x6c, 2, r.randrange(0x10000)),
          (b + 0x6e, 2, r.choice([0, 3, 6, 10, 11, 25, 26, 40, 41, 50, 0xFFF0])),
          (b + 0x21d, 1, r.choice([0, 1, 2, 3, 5, 0xff])), (b + 0x21e, 1, r.choice([2, 4, 8, 1, 0, 3])),
          (b + 0x21f, 1, r.choice([0, 0, 1, 12])), (b + 0x220, 1, r.choice([0, 5, 6, 7])),
          (b + 0x2c, 2, r.choice([0, 1, 8, 40, 60, 100, 200])),
          (b + 0x7c, 2, r.randrange(100)), (b + 0x7e, 2, r.randrange(100)),
          (b + 0x89, 1, r.choice([0, 0, 1, 8, r.getrandbits(8)])),
          (b + 0x8a, 1, r.choice([0, 0, 1, 4, 0x40, r.getrandbits(8)])),
          (b + 0x82, 1, r.randrange(6)), (b + 0x1f8, 1, r.choice([0, 0x18])),
          (b + 0x1fa, 1, r.choice([0, 0x92])), (b + 0x22, 2, r.randrange(101)),
          (b + 0x58, 4, r.getrandbits(32)), (c + 0x24, 2, r.choice([0, 0, 1])),
          (c + 0x241, 1, r.randrange(30)), (c + 0x264, 1, r.getrandbits(8)),
          (c + 0x2d5, 1, r.choice([0xff, 0xff, 8, 0x20, 0x39, 0x18, 0])),
          (c + 0x2d8, 1, r.choice([0, 0x18])), (c + 0x2d1, 2, r.choice([0, 0, 1, 2, 3])),
          (c + 0x2d2, 1, r.getrandbits(8)), (c + 0x15, 2, r.choice([0, 0x10, r.getrandbits(16)]))]


def spell(w, s, player_ids):
    rec = s + 0x47
    for k in range(3):
        if r.random() < 0.6 or k == 0:
            w += [(rec + 2 * k, 1, r.choice(TYPES)), (rec + 2 * k + 1, 1, r.choice([0xff, 0, 1, 2]))]
        else:
            w += [(rec + 2 * k, 1, 0xff)]
    w += [(s, 1, 9), (rec + 7, 1, r.choice([0, 1, 2, 3, 4, 5])), (s + 0x4e, 1, r.choice([0, 1, 2, 3, 4])),
          (s + 0x90, 1, r.choice(player_ids + [0x10, 0x11, 0x12]))]


HEAD = [0.2] * 9 + [0.69, 0.83, 0.64, 0.45, 0.1, 0.36, 0.75, 0.72, 0.9, 0.5]
MODES = ['ranged', 'aimcast', 'strike', 'touch', 'ignore', 'held', 'nearp', 'generic']
HEADN = 800

anys = [0]
for n in range(count):
    pw.restore()
    e.write(0, LOW)
    player = pw.player(size=0x300)
    world = pw.world()
    cam = pw.child(world, 0x80)
    crs = [pw.child(world, 0x300) for _ in range(4)]
    nbook = [r.choice([0, 1, 2, 3]) for _ in crs]
    npl = r.choice([0, 0, 1, 2])
    books, spells, own = [], [], {}
    for c, k in zip(crs, nbook):
        bk = pw.child(c, 0x50)
        books.append(bk)
        own[c] = [pw.child(bk, 0x59) for _ in range(k)]
        spells += own[c]
    pspells = [pw.child(player, 0x59) for _ in range(npl)]
    for k, o in enumerate([player] + crs):
        e.write(o + 0x47, fill(n * 8 + k, 0x300))
    for j, s in enumerate(spells + pspells):
        e.write(s + 0x47, fill(n * 64 + 8 + j, 0x59))
    w = []
    base = [r.randrange(-5000, 5000), r.randrange(-500, 500), r.randrange(-5000, 5000)]
    spread = r.choice([3, 20, 60, 100, 300, 800, 3000])
    for o in [player, cam] + crs:
        near(w, o, base, spread)
        w += [(o + 1, 2, r.randrange(0x10000)), (o + 3, 2, r.randrange(0x10000)), (o + 5, 2, r.randrange(0x10000))]
    for c in crs:
        creature(w, c, [x for x in crs if x != c], player)
    for bk in books:
        w.append((bk, 1, 0x16))
    pids = [r.randrange(0x20) for _ in pspells]
    for s, i in zip(pspells, pids):
        w += [(s, 1, 9), (s + 0x90, 1, i)]
    for s in spells:
        spell(w, s, pids)
    pb = player + 0x47
    w += [(player, 1, r.choice([0x12, 0x2c, 0x22, 0])), (pb + 0x20d, 4, r.choice([0, 7])),
          (pb + 0xfd, 2, r.choice([0, 5, 50, 100])), (pb + 0x89, 2, r.choice([0, 0, 4, 0x1000, 0x2000, 0x3004])),
          (pb + 0x8a, 1, r.choice([0, 0x20])), (pb + 0x81, 1, r.randrange(1, 30)),
          (pb + 0x229, 1, r.choice([0, 1])), (pb + 0x40, 2, r.getrandbits(16))]
    ncr = r.choice([0, 1, 2, 3, 4, 4])
    order = crs[:]
    r.shuffle(order)
    for i in range(ncr):
        w.append((0x190504 + 4 * i, 4, order[i]))
    for i in range(4):
        w += [(0x19552c + 4 * i, 4, crs[i]), (0x19532c + 4 * i, 4, crs[i] + 0x47)]
    w += [(0x195b14, 4, ncr), (0x195ab0, 4, r.choice([1, 16, 33, 70, 88, 100])),
          (0x1789fa, 1, r.choice([0, 2, 3])), (0x195cb0, 4, r.choice([0, 1, 2, 3])),
          (0x195c78, 4, r.choice([0, 0, 1])), (0x187ca8, 1, r.choice([1, 1, 1, 0])),
          (0x12de00, 4, r.choice([10000, 10000, base[1], base[1] + 60])),
          (0x187ca9, 4, r.choice([0, 0, 10])), (0x195bf4, 4, r.choice([7, 8, 9])),
          (0x195f4e, 2, r.choice([0, 20, 100])), (0x187ca4, 4, r.choice([0, 30])),
          (0x46c, 4, r.getrandbits(32)), (0x1940da, 1, r.choice([0, 0x80])), (0x1940db, 1, r.choice([0, 0x20])),
          (0x196d64, 2, r.getrandbits(16)), (0x195ab8, 4, r.getrandbits(32)), (0x195c74, 4, base[1] + r.randrange(-200, 200)),
          (0x196277, 1, r.getrandbits(8)), (0x19627d, 1, r.choice([0, 1])), (0x199d74, 4, r.choice([0, 0, 1])),
          (0x195aa4, 4, cam), (emu.RAND_SEED, 4, r.getrandbits(32))]
    w = [(a, s, v & ((1 << (8 * s)) - 1)) for a, s, v in w]
    for a, s, v in w:
        e.write(a, v.to_bytes(s, 'little'))
    q.update(sight=[r.choice([0, 1, 1]) for _ in range(12)],
             block=[r.choice([world, world, cam, player]) for _ in range(4)],
             col=[(r.choice([0, 0x10, 0x10, 0x11, 2, 0x12, 1]), r.choice([0, 0, 1, 0x2000, 0x8000]),
                   base[1] + r.randrange(-200, 200) & 0xFFFFFFFF, r.getrandbits(8), r.choice([0, 0, 1]))
                  for _ in range(12)])
    calls.clear()
    stales.clear()
    c0 = crs[0]
    # a fixed head of aimed cases, then the random tail
    head = n < HEADN
    k = HEAD[n % len(HEAD)] if head else r.random()
    if k < 0.16:
        op, addr, args = 'frame', 0x61e9b, []
    elif k < 0.34:
        i = r.randrange(4)
        c = crs[i]
        op, addr, args = 'decide', 0x615e0, [c + 0x47, c, r.choice([player, crs[(i + 1) % 4]]), r.randrange(4)]
    elif k < 0.39:
        op, addr, args = 'foe', 0x61cbc, [c0, c0 + 0x47, r.randrange(4)]
    elif k < 0.49:
        a0 = r.randrange(0x800)
        op, addr, args = 'chase', 0x63512, [c0, c0 + 0x47, r.choice([player, crs[1]]), a0,
                                             r.choice([0, 0x1f, 0x20, 0x80, 0x100, 0x101, 0x300])]
    elif k < 0.54:
        op, addr, args = 'step', 0x63846, [c0, r.choice([player, crs[1]]), r.randrange(0x10000)]
    elif k < 0.57:
        op, addr, args = 'slide', 0x63fcf, [c0, (e.u32(c0 + 7) + r.randrange(-50, 50)) & 0xFFFFFFFF,
                                            (e.u32(c0 + 0xf) + r.randrange(-50, 50)) & 0xFFFFFFFF]
    elif k < 0.6:
        op, addr, args = 'square', 0x63ed8, [c0, r.randrange(4)]
    elif k < 0.62:
        op, addr, args = 'octant', 0x6379a, [c0, r.choice([player, crs[1]])]
    elif k < 0.66:
        op, addr, args = 'act', 0x62700, [c0, r.randrange(0x800), r.choice([0, 8, 0x10, 0x18, 0x20, 0x30, 0x39, 0x3b, 0x3c])]
    elif k < 0.68:
        op, addr, args = 'face', 0x62229, [c0, r.randrange(0x800)]
    elif k < 0.7:
        op, addr, args = 'noise', 0x6310d, [c0, c0 + 0x47]
    elif k < 0.74:
        op, addr, args = 'hears', 0x6328f, [r.randrange(0x40), r.choice([0, 0x100]),
                                            r.choice([0, 5, 0x100, 0x3ff, 0x400, 0x401, 0x800]), r.choice([0, 8])]
    elif k < 0.76:
        op, addr, args = 'takes', 0x631dd, [r.randrange(0x40)]
    elif k < 0.81:
        op, addr, args = r.choice(['aimed', 'touch', 'any']), 0, [r.randrange(4)]
        # 'any' alternates 62C15 and its twin 62CB6 (the same code but for
        # its jumps; neither has a caller): any_spell ports both
        if op == 'any':
            anys[0] += 1
        addr = {'aimed': 0x629f8, 'touch': 0x62b0a, 'any': 0x62cb6 if anys[0] % 2 else 0x62c15}[op]
    elif k < 0.86:
        op, addr, args = 'cast', 0x62d57, [c0, r.choice([player, crs[1]])]
    elif k < 0.89:
        op, addr, args = 'knock', 0x2f824, [c0, c0 + 0x47]
    elif k < 0.92:
        o = r.choice([player, c0])
        op, addr, args = 'gravity', 0x80cf9, [o, o + 0x47]
    elif k < 0.96:
        op, addr, args = 'fall', 0x63b47, []
    elif k < 0.98:
        op, addr, args = 'settle', 0x2682b, [c0]
    else:
        op, addr, args = 'child', 0x8ea20, [c0, 9]
    # aimed cases: rolls, distances and turns at their boundaries
    x = []
    if head or r.random() < 0.5 or op == 'noise':
        if op == 'noise':
            if head:
                hk = n // len(HEAD)
                x += at_dist(cam, [0x7f, 0x80, 0x3ff, 0x400][hk % 4])
                x += [(c0 + 0x47 + 0x1fa, 1, 0), (c0 + 0x47 + 0x43, 1, 0x12), (c0 + 0x87, 2, 0x180),
                      (emu.RAND_SEED, 4, aim(2, [2, 32000, 32001, 1, 3][hk // 4 % 5], lambda v: v < 0xc4))]
        if op == 'noise' and not head:
            x += at_dist(cam, r.choice([0x3ff, 0x400, 0x100, 0x7f, 0x80, 0x200]))
            x.append((c0 + 0x47 + 0x1fa, 1, r.choice([0x92, 0x93, 0, 0])))
            x.append((c0 + 0x47 + 0x43, 1, r.choice([0x2a, 0x2b, 0x12, 0x12])))
            x.append((c0 + 0x87, 2, r.choice([0x180, 0x100, 0])))
            x.append((emu.RAND_SEED, 4, aim(1, r.choice([0xc3, 0xc4, 0, 5])) if r.random() < 0.3 else
                      aim(2, r.choice([0, 1, 2, 3, 31999, 32000, 32000, 32000, 32001, 32004]), lambda v: v < 0xc4)))
        elif op == 'hears':
            odds = e.u16(player + 0x47 + 0xfd) * args[2] // 1024 * 2
            x.append((emu.RAND_SEED, 4, aim(1, max(0, (odds - 1 + r.choice([0, 1, -1])) % 100))))
            if r.random() < 0.5:
                x += [(0x195f4e, 2, 60), (0x187ca4, 4, 30)]
        elif op == 'takes':
            n4 = 8 if e.u8(player + 0x47 + 0x8a) & 0x20 else 4
            x.append((player + 0x47 + 0x89, 2, r.choice([0x1000, 0x2000])))
            args[0] = r.choice([0x40, 0x3f, 0x11])
            x.append((emu.RAND_SEED, 4, aim(1, n4 - r.choice([1, 0]))))
        elif op == 'cast':
            half = (e.u16(c0 + 0x47 + 0x22) & 0x7fff) // 2
            x += [(args[1] + 0xd1, 1, e.u8(args[1] + 0xd1) | 4), (c0 + 0x47 + 0x8d, 2, 0x7000),
                  (c0 + 0x47 + 0x8a, 1, e.u8(c0 + 0x47 + 0x8a) & 0xfe)]
            mine = own[c0]
            if mine and r.random() < 0.5:
                # the first spell is cast with exactly (or one off) the
                # points it costs: 3A0C0 asked on a copy of the state
                sp0 = mine[0]
                e.write(sp0 + 0x90, bytes([0x30]))
                saved = [(a3, e.read(a3, n3)) for a3, n3 in ((0x170000, 0x44000), (0x1000000, pw.d.arena - 0x1000000))]
                cost = e.call(0x3a0c0, eax=sp0 + 0x47, edx=c0 + 0x47) & 0xFFFF
                for a3, b3 in saved:
                    e.write(a3, b3)
                x += [(sp0 + 0x90, 1, 0x30), (c0 + 0x47 + 0x8d, 2, (cost + r.choice([0, 0, -1, 1])) & 0xFFFF)]
                cnt = len(mine)
                x.append((emu.RAND_SEED, 4, aim(2, max(0, half - r.choice([1, 2])), lambda v: v % cnt == 0)))
            else:
                x.append((emu.RAND_SEED, 4, aim(2, max(0, half - r.choice([1, 2])))))
        elif op == 'square':
            x.append((c0 + r.choice([7, 0xf]), 4, (e.u32(c0 + 7) & ~0x3f | r.choice([7, 8, 9, 0x1f, 0x20, 0x38, 0x39]))
                      & 0xFFFFFFFF))
        elif op == 'octant':
            f = args[1]
            dx = r.choice([0, 5, -5])
            x += [(f + 7, 4, (e.u32(c0 + 7) + dx) & 0xFFFFFFFF),
                  (f + 0xf, 4, (e.u32(c0 + 0xf) + r.choice([0, abs(dx), -abs(dx)])) & 0xFFFFFFFF)]
        elif op in ('step', 'slide'):
            y = e.u32(c0 + 0xb)
            far = 4000 if op == 'step' else 3000
            x += [(0x195dac, 4, r.choice([1, 0x41, 0x40, 0])), (c0 + 0x47 + 0x4c, 4, 0),
                  (cam + 0xb, 4, (y + r.choice([far, far + 1, -far, -far - 1, 0])) & 0xFFFFFFFF)]
            if op == 'step':
                x += [(args[1] + 0xb, 4, (y + 0x2d + r.choice([10, 11, -10, -11, 0])) & 0xFFFFFFFF),
                      (0x12de00, 4, (y - 0x28 + r.choice([0, 1, -1, 0x10])) & 0xFFFFFFFF)]
        elif op == 'chase' and r.random() < 0.5:
            b0, f = c0 + 0x47, args[2]
            fx_, fz_ = e.u32(f + 7), e.u32(f + 0xf)
            ox_, oz_ = e.u32(c0 + 7), e.u32(c0 + 0xf)

            def sgn(v):
                return v - (1 << 32) if v & 0x80000000 else v
            below = 2 if sgn(fz_) < sgn(oz_) else 0
            v = (abs(sgn((fz_ - oz_) & 0xFFFFFFFF)) < abs(sgn((fx_ - ox_) & 0xFFFFFFFF))) + below
            octn = 7 - v if sgn(fx_) < sgn(ox_) else v
            dr = r.choice([4, 8, 2])
            way = (e.u32(0x186a14 + 4 * octn) + {2: 0, 4: 0x400, 8: 0x600}[dr]) & 0x7ff
            x += [(b0 + 0x40, 2, r.choice([0, 0x80])), (b0 + 0x21d, 1, 1 | dr), (b0 + 0x21e, 1, dr),
                  (b0 + 0x21f, 1, r.choice([0, 3])), (c0 + 3, 2, way)]
            args[4] = 0x200
        elif op == 'chase':
            b0 = c0 + 0x47
            x += [(b0 + 0x40, 2, 0x180), (b0 + 0x21d, 1, 0), (b0 + 0x220, 1, r.choice([5, 6, 7])),
                  (b0 + 0x4c, 4, 0)]
            args[4] = r.choice([0, 0x1f])
            q['col'][0] = (r.choice([0, 0x10]), 0, q['col'][0][2], 0, 1)
        elif op == 'gravity':
            o = args[0]
            y = e.u32(o + 0xb)
            x += [(0x12de00, 4, (y - 0x32 + r.choice([0, -1, 1])) & 0xFFFFFFFF),
                  (0x195c74, 4, (y - 0x50 + r.choice([0, -1, 1])) & 0xFFFFFFFF),
                  (0x195ab8, 4, r.choice([0, 5, -5 & 0xFFFFFFFF])), (o + 0x47 + 0x89, 1, 0),
                  (0x1940db, 1, 0)]
        elif op == 'foe':
            ob, b = args[0], args[1]
            x += [(0x195b14, 4, 4), (b + 0x40, 2, r.choice([2, 0])), (b + 0x229, 1, 0)]
            for j, c in enumerate(crs[1:]):
                d = r.choice([0xb00, 0xb80, 0xaff, 0xf00, 0x1000])
                x += [(c + 0x47 + 0x229, 1, 1), (c + 0x47 + 0x70, 4, r.choice([player, player, 0])),
                      (c + 7, 4, (e.u32(ob + 7) + d) & 0xFFFFFFFF), (c + 0xb, 4, e.u32(ob + 0xb)),
                      (c + 0xf, 4, e.u32(ob + 0xf))]
            q['sight'] = [r.choice([0, 0, 1]) for _ in range(12)]
        elif op == 'frame':
            x.append((0x46c, 4, 200 * r.randrange(1000) + r.choice([3, 4, 5])))
            if r.random() < 0.3:
                x += [(0x195b14, 4, 1), (0x190504, 4, c0), (c0 + 0x87, 2, r.choice([2, 4, 6, 0]))]
            else:
                for c in crs:
                    x += [(c + 0x87, 2, r.choice([0x182, 2, 0x100])), (c + 7, 4, (e.u32(c0 + 7) + 0x1000 * crs.index(c)) & 0xFFFFFFFF)]
                q['sight'] = [0] * 12
        elif op == 'act':
            kd = r.choice([0x3b, 0x3c, 0x3d, 0x40, 0x1d, 0x1d])
            x += [(c0 + 0x47 + 0x43, 1, kd), (c0 + 0x2d5, 1, r.choice([0xff, 0xff, 8, 0x20, 0x39]))]
            if kd == 0x1d:
                x.append((c0 + 0x47 + 0x40, 2, r.choice([0x4000, 0])))
                args[2] = r.choice([8, 0x20, 0, 0x30])
        elif op == 'face':
            args[1] = (e.u16(c0 + 3) + r.choice([0x3f, 0x40, 0x41, -0x3f, -0x40])) & 0x7ff
        elif op == 'decide':
            c = args[1]
            i = crs.index(c)
            if r.random() < 0.7:
                args[2] = crs[(i + 1) % 4]
            foe = args[2]
            b = c + 0x47
            kd = r.choice([0x12, 0x12, r.choice(RANGED), r.choice(FLIERS)])
            x += [(b + 0x43, 1, kd), (b + 0x89, 1, 0), (c + 0x24, 2, 0),
                  (b + 0x40, 2, r.choice([0x180, 0x188, 0x180, 0x8180, 0x4180, 0x2180, 0x100])),
                  (0x195cb0, 4, (args[3] + 1) % 4), (b + 0x1fd, 4, r.choice([0, 0, 5])),
                  (b + 0x8d, 2, r.choice([0, 50])),
                  (b + 0x74, 4, r.choice([0, 0, 10, 100001, 100000, 100002]) + (e.u32(0x195ab0) if r.random() < 0.5 else 0)),
                  (b + 0x1f8, 1, r.choice([0, 0x18])), (c + 0x2d5, 1, r.choice([0x18, 0xff, 0xff])),
                  (c + 0x2d8, 1, r.choice([0x18, 0])), (b + 0x82, 1, r.choice([0, 2, 5])),
                  (player + 0x47 + 0x81, 1, r.choice([10, 30, 1]))]
            mode = MODES[(n // len(HEAD)) % len(MODES)] if head else r.choice(MODES + ['generic'])
            if mode in ('held', 'nearp'):
                args[2] = foe = player if mode == 'nearp' else crs[(i + 1) % 4]
                dd = r.choice([0x5a, 0x5b, 0x5c, 0x168, 0x169, 0x16c]) if mode == 'nearp' else 0x20
                x += [(b + 0x1fd, 4, 5), (b + 0x43, 1, 0x12),
                      (b + 0x40, 2, 0x8180 if mode == 'held' else r.choice([0x180, 0x100])),
                      (foe + 7, 4, (e.u32(c + 7) + dd) & 0xFFFFFFFF), (foe + 0xb, 4, e.u32(c + 0xb)),
                      (foe + 0xf, 4, e.u32(c + 0xf))]
                to = (e.u32(c + 7) ^ e.u32(c + 0xf) ^ ((e.u32(c + 7) + dd) & 0xFFFFFFFF) ^ e.u32(c + 0xf)) & 0x7ff
                x.append((c + 3, 2, (to + r.choice([0x7f, 0x80, -0x7f, -0x80, 0])) & 0x7ff))
                mode = 'held'
            if mode == 'ignore':
                args[2] = foe = player
                to = (e.u32(c + 7) ^ e.u32(c + 0xf) ^ e.u32(player + 7) ^ e.u32(player + 0xf)) & 0x7ff
                x += [(b + 0x1fd, 4, 0), (c + 3, 2, (to + r.choice([0x200, 0x201, -0x200, -0x201])) & 0x7ff)]
            if mode not in ('generic', 'ignore', 'held'):
                args[2] = foe = crs[(i + 1) % 4]
                spd = r.choice([8, 40, 200])
                dd = {'ranged': r.choice([0x200, 0xf0, 0xf1]), 'aimcast': r.choice([0x100, 0x101, 0x200, 0x800, 0x7ff, 0xf0, 0xf1]), 'strike': r.choice([0x20, 0x3c, 0x3d, 0x3e]),
                      'touch': 0x20}[mode]
                fl = r.choice([0x180, 0x4180, 0x2180]) if mode == 'strike' else 0x180
                x += [(b + 0x43, 1, r.choice(RANGED) if mode == 'ranged' else 0x12), (b + 0x40, 2, fl),
                      (b + 0x2c, 2, spd), (foe + 7, 4, (e.u32(c + 7) + dd) & 0xFFFFFFFF),
                      (foe + 0xb, 4, e.u32(c + 0xb)), (foe + 0xf, 4, e.u32(c + 0xf)), (c + 0x2d5, 1, 0xff)]
                to = (e.u32(c + 7) ^ e.u32(c + 0xf) ^ ((e.u32(c + 7) + dd) & 0xFFFFFFFF) ^ e.u32(c + 0xf)) & 0x7ff
                x.append((c + 3, 2, (to + r.choice([0, 0x10, -0x10])) & 0x7ff))
                for sp_ in own[c]:
                    x += [(sp_ + 0x4e, 1, r.choice([2, 4]) if mode == 'aimcast' else r.choice([0, 1])),
                          (sp_ + 0x90, 1, 0x30)]
                if mode == 'ranged':
                    x += [(b + 0x1f8, 1, r.choice([0, 0x18])), (c + 0x2d5, 1, r.choice([0x18, 0xff])),
                          (c + 0x2d8, 1, r.choice([0x18, 0]))]
                    x.append((emu.RAND_SEED, 4, aim(2, r.choice([999, 1000]), lambda v: v >= 0xc4)))
                elif mode == 'aimcast':
                    x.append((b + 0x8d, 2, r.choice([50, 1])))
                    x.append((emu.RAND_SEED, 4, aim(3, r.choice([0, 40, 1, 39, 41, 80]), lambda v: v >= 0xc4)))
                elif mode == 'strike':
                    x += [(b + 0x8d, 2, 0), (b + 0x74, 4, 0), (b + 0x82, 1, r.choice([0, 0, 2])),
                          (player + 0x47 + 0x81, 1, r.choice([30, 30, 10]))]
                    x.append((emu.RAND_SEED, 4, aim(2, r.choice([(spd >> 3) + 5, (spd >> 3) + 6, (spd >> 2) + 5,
                                                                 (spd >> 2) + 6, 30]) % spd, lambda v: v >= 0xc4)))
                else:
                    x += [(b + 0x8d, 2, r.choice([1, 50])), (b + 0x74, 4, r.choice([0, 500, 5000]))]
                    x.append((emu.RAND_SEED, 4, aim(1, 0x7000)))
            sp = e.u16(c + 0x47 + 0x2c) or 1
            if mode in ('generic', 'ignore'):
                vals = [999, 1000, 0, 0x28, 1, 39, 40, 41, ((sp >> 3) + 5) % sp, ((sp >> 3) + 6) % sp]
                x.append((emu.RAND_SEED, 4, aim(r.choice([2, 2, 3]), r.choice(vals), lambda v: v >= 0xc4)))
            if mode == 'generic' and r.random() < 0.6:
                dd = r.choice([0x168, 0x169, 0xf0, 0xf1, 0x800, 0x7ff, 0x100, 0x101, 0x5a, 0x5b, 0x3c, 0x3d, 0x20])
                for a2, s2, v2 in [(foe + 7, 4, (e.u32(c + 7) + dd) & 0xFFFFFFFF), (foe + 0xb, 4, e.u32(c + 0xb)),
                                   (foe + 0xf, 4, e.u32(c + 0xf))]:
                    x.append((a2, s2, v2))
            if mode == 'generic' and r.random() < 0.6:
                fx = dict(((a2, v2) for a2, _, v2 in x))
                to = (e.u32(c + 7) ^ e.u32(c + 0xf) ^ fx.get(foe + 7, e.u32(foe + 7)) ^ e.u32(foe + 0xf)) & 0x7ff
                t = r.choice([0x7f, 0x80, 0x200, 0x201, 0x1f, 0x20])
                x.append((c + 3, 2, (to - t) & 0x7ff if r.random() < 0.5 else (to + t) & 0x7ff))
    for a2, s2, v2 in x:
        e.write(a2, v2.to_bytes(s2, 'little'))
    w += x
    ans = 'nb:%s np:%x sight:%s block:%s col:%s' % (
        ','.join('%x' % k for k in nbook), npl, ','.join('%x' % v for v in q['sight']),
        ','.join('%x' % v for v in q['block']),
        ','.join('%x.%x.%x.%x.%x' % t for t in q['col']))
    stack = []
    if op == 'chase':
        stack = [args[4]]
        regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), args[:4]))
    else:
        regs = dict(zip(('eax', 'edx', 'ebx', 'ecx'), args))
    try:
        res = '%x' % e.call(addr, budget=BUDGET, stack=stack, **regs)
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    except emu.Fault:
        res = 'fault'
    print('%d %s %s | %s | %s stale:%s | %s %s | %s %d' % (
        n, op, ' '.join('%x' % a for a in args), ' '.join('%x:%d:%x' % t for t in w), ans,
        ','.join('%x' % v for v in stales), res, ' ; '.join(calls) or '-',
        pw.digests(), e.u32(emu.RAND_SEED)))
