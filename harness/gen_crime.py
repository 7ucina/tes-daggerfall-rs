"""crime.c: opening a case 20C87, the court's steps 2118B, conviction
21603, a lesser offence 21597, the end of the court 21680 and 2171A,
vitals 21775, a persona's coin flips 20BBB (tests/crime.rs).

Every callee outside the court is stubbed and recorded, with scripted
answers (the court picture's buffer; gold carried is set and the money
routines run for real); the checked memcpy, the dice, the skill uses
3D01C, the membership lookup 702A0 (over memberships set under the
player object) and the region's faction 191DA (on a faction tree,
harness/factree.py) run for real, and so does time passing (4AB2F at
the court's end, time.rs): its callees stubbed as gen_time.py's
(harness/timestubs.py), logged apart, their count and digest ending the
result. This generator's stubs only take calls from crime.c itself.
DGROUP is restored from the image every case; a case where the original
faults has the result 'fault' and nothing else compared.

Line: kind case seed arg | sets (ADDR:SIZE:VALUE, hex) | answers |
result calls | digests | tree spec"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import factree  # noqa: E402
import timestubs  # noqa: E402
from fill import fill, fnv  # noqa: E402

P, WORLD, SND, MEMB, IMG, SCR = 0x300000, 0x301000, 0x302000, 0x303000, 0x310000, 0x330000
PSIZE = 0x400
GLOBALS = [(0x187ca8, 1), (0x190500, 0x20), (0x190c80, 0x180), (0x1940d0, 8), (0x195aa0, 4),
           (0x195b10, 0xf0), (0x195d60, 0x20), (0x195f30, 8), (0x196260, 0x60), (0x196b00, 0x10),
           (0x1a4a70, 8)]

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
calls, answers, tlog = [], {}, timestubs.TimeLog()


def ans(key):
    return lambda: answers[key].pop(0)


def outside(ret):
    """Not called from crime.c: from the money routines, the membership
    walks, time passing (all run for real), so the routine runs too."""
    return not 0x20b00 <= ret < 0x21900


def rec(addr, tag, regs, key=None, pop=0):
    e.record(addr, tag, calls, regs=regs, ret=ans(key) if key else None, pop=pop, unless=outside)


rec(0x6974e, 'snd', ('eax',))
rec(0x876ad, 'leave', ('eax', 'edx', 'ebx', 'ecx'))
rec(0x6cb53, 'img', ('eax', 'edx'), 'img')
rec(0xcdd81, 'show', ('eax',))
rec(0x3f09f, 'msg', ('eax', 'edx'))
rec(0x8e3f7, 'walk', ('eax', 'edx'))
rec(0x7d723, 'after', ())
rec(0x9a744, 'out', ('eax', 'edx'))
rec(0x217e7, 'serve', ('eax',))
rec(0x1b470, 'event', ('eax', 'edx'))
rec(0xa0024, 'free', ('eax', 'edx', 'ebx'))
rec(0x8da91, 'del', ('eax',))
timestubs.install(e, tlog)
dgroup = e.read(0x170000, 0x46000)


def ask(m):
    calls.append('ask %x %x %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                                m.stack_arg(0), m.stack_arg(1), m.stack_arg(2)))
    m.pop_args = 12


e.stub(0x7d62b, ask)


def image(n):
    """The court picture: fill(n, 256) tiled to 64000 bytes."""
    return bytes(fill(n * 8 + 7, 256)) * 250


KINDS = ['open'] * 5 + ['step'] * 6 + ['persona', 'restore', 'convict', 'offence', 'end', 'clear']
for n in range(int(sys.argv[3]) if len(sys.argv) > 3 else 5000):
    kind = r.choice(KINDS)
    e.write(P, fill(n * 8, PSIZE))
    e.write(SCR, bytes(64000))
    e.write(IMG, image(n))
    e.write(0x170000, dgroup)
    for a, k in GLOBALS:
        e.write(a, bytes(k))
    region = r.randrange(0, 62)
    sets = []

    def put(a, size, v):
        v &= (1 << (8 * size)) - 1
        sets.append('%x:%x:%x' % (a, size, v))
        e.write(a, v.to_bytes(size, 'little'))

    rec_at = 0x18f08c + region * 0x50
    put(0x195be0, 4, P)
    put(0x195ac4, 4, WORLD)
    put(0x1a4fa0, 4, SND)
    put(SND + 4, 4, r.getrandbits(32))
    put(WORLD + 0x1b, 2, r.getrandbits(16))
    put(0x196268, 1, region)
    put(rec_at + 1, 1, r.choice([0, 1, 2, 3]))
    put(rec_at + 2, 2, r.choice([0, 5, -5, -30, -60, -100, 40, 99, r.randrange(-200, 200)]))
    put(0x1789fa, 1, r.choice([0, 1, 2, 2, 3]))
    put(0x196274, 1, r.choice([0, 0, 0, 0x15, 8]) if kind != 'step' else r.choice([0x15, 0x15, 0x15, 8, 0]))
    put(0x19626f, 1, r.choice([0, 0, 0, 0x15]))
    put(0x143550, 4, SCR)
    put(0x195be8, 4, r.choice([IMG, IMG, 0, 0x97979797]) if kind != 'step' else IMG)
    who = r.choice([P, 0x305000])
    put(0x195aa0, 4, who)
    # the player carries no letters of credit here, but memberships (kind
    # 0Ah: guild byte +49h, faction word +4Ah; 702A0 reads the first byte)
    nm = r.choice([0, 0, 1, 2])
    put(who + 0x3f, 4, MEMB if nm else 0)
    for i in range(nm):
        o = MEMB + 0x80 * i
        put(o, 1, 0xa)
        put(o + 0x37, 4, o + 0x80 if i + 1 < nm else 0)
        put(o + 0x3f, 4, 0)
        put(o + 0x47, 1, r.randrange(0, 0x20))
        put(o + 0x49, 1, r.choice([0, 3, 3, 1, r.randrange(256)]))
        put(o + 0x4a, 2, r.choice([0, 0x10, r.randrange(0x10000)]))
    put(0x19627e, 1, r.randrange(0, 12))
    cnt = r.choice([0, 0, 1, 3, 5])
    put(0x195b14, 4, cnt)
    for i in range(cnt):
        put(0x190504 + 4 * i, 4, r.choice([P, 0x305000 + 0x100 * i, 0x305000]))
    # the player's stats and skill values in range (skill values index 3D01C)
    for off in (0x20, 0x28, 0x2a):
        put(P + off, 2, r.randrange(1, 101))
    for off in (0xa3, 0xa9):
        put(P + off, 2, r.choice([r.randrange(0, 101), r.randrange(0, 101), 0]))
    if kind == 'step':
        put(0x190d18, 1, r.choice([1, 1, 1, 2, 3, 4, 5, 6, 7, 8, 8, 8, 9, 100, 0x37]))
        put(0x196271, 1, r.choice([0, 1, 1, 2]))
        put(0x190d16, 1, r.choice([0, 1, 2, 2]))
        put(0x190cac, 4, r.choice([0, 40, 80, 400, 2000, r.getrandbits(16)]))
        put(0x190dc8, 2, r.choice([0, 3, 6, 30, r.randrange(0, 200)]))
        put(0x196b08, 4, r.choice([0, 1, 5, 20, -10, r.randrange(-50, 50)]))
    if kind in ('convict', 'end'):
        put(0x196b08, 4, r.choice([0, 1, 5, 20, -10, r.randrange(-50, 50)]))
    gold = r.choice([0, 10, 100, 1000, 100000, r.getrandbits(20)])
    put(P + 0x85, 4, gold)  # gold carried: the money routines run for real
    answers.clear()
    answers.update(img=[IMG])
    anstxt = '%x' % gold
    # the faction tree 191DA searches for the region's type-0Fh faction
    spec = factree.random_spec(r, focus=e.u8(0x196268), want=0xf)
    factree.build(e, spec)
    seed = r.getrandbits(32)
    if kind == 'step' and r.random() < 0.1:
        # the persuasion roll's cap: step 8 with a chance above 95 and a
        # seed whose next roll is exactly 96
        put(0x190d18, 1, 8)
        put(P + 0x2a, 2, 100)
        put(P + 0xa3, 2, 100)
        put(P + 0xa9, 2, 100)
        put(rec_at + 2, 2, r.randrange(0, 60))
        while ((((seed * 0x41C64E6D + 0x3039) & 0xFFFFFFFF) >> 16) & 0x7FFF) % 100 != 95:
            seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    tlog.clear()
    arg = 0
    if kind == 'open':
        arg = r.choice([0, 1, 2, 3, 4, 5, 6, 8, 11, 12, 13, r.randrange(1, 15)])
    elif kind == 'persona':
        arg = r.choice([0, 1])
    try:
        if kind == 'open':
            res = e.call(0x20c87, eax=arg, budget=50_000_000)
        elif kind == 'step':
            res = e.call(0x2118b, budget=50_000_000)
        elif kind == 'persona':
            res = e.call(0x20bbb, eax=arg)
        else:
            res = e.call({'restore': 0x21775, 'convict': 0x21603, 'offence': 0x21597, 'end': 0x21680,
                          'clear': 0x2171a}[kind], budget=50_000_000)
        if kind != 'open':
            res = 0
        result = '%x %s %s' % (res, ' ; '.join(calls) or '-', timestubs.time_digest(tlog))
    except (emu.Fault, emu.Hang):
        result = 'fault'
    ds = ' '.join('%08x' % fnv(e.read(a, k)) for a, k in [(P, PSIZE), (rec_at, 0x50), (SCR, 64000)] + GLOBALS)
    print('%s %d %x %x | %s | %s | %s | %s %x | %s' % (kind, n, seed, arg, ' '.join(sets), anstxt, result,
                                                         ds, e.u32(emu.RAND_SEED), spec))
