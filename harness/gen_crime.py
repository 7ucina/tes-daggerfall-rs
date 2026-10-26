"""crime.c: opening a case 20C87, the court's steps 2118B, conviction
21603, a lesser offence 21597, the end of the court 21680 and 2171A,
vitals 21775, a persona's coin flips 20BBB, prison 217E7, putting the
player out 9A744, the guards' clearing walk (8E3F7 with 20C55), the music
6974E (tests/crime.rs). After the random cases an aimed block on its own
stream (seed * 1000 + 1) also calls damage.c's leftovers - guards about
40AFD, yielding 40FC1 (death 2ECBE stubbed, the court 20C87 for real),
the hurt flash 2F3FA (with the shake 10F9A), the black-out 2F369 - and the
building keeper 342E3, each on its own.

Every callee outside the court is stubbed and recorded, with scripted
answers (the court and prison pictures' buffers; gold carried is set and
the money routines run for real); the presentation by address (the VGA
page's clears, palette, text box, music driver, clock, XnGine's flash) as
"sADDR args [=answer]" lines; the checked memcpy, the dice, the skill uses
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
import leakcheck  # noqa: E402
import factree  # noqa: E402
import timestubs  # noqa: E402
from fill import fill, fnv  # noqa: E402

P, WORLD, SND, MEMB, IMG, SCR = 0x300000, 0x301000, 0x302000, 0x303000, 0x310000, 0x330000
PEOPLE, CAM, PRIS, AIM = 0x305000, 0x306000, 0x340000, 0x360000
PSIZE, PRIS_SIZE, AIM_SIZE = 0x400, 0xFD00, 0x4000
GLOBALS = [(0x187ca8, 1), (0x190500, 0x20), (0x190c80, 0x180), (0x1940d0, 8), (0x195aa0, 4),
           (0x195b10, 0xf0), (0x195d60, 0x20), (0x195f30, 8), (0x196260, 0x60), (0x196b00, 0x10),
           (0x1a4a70, 8)]
# zeroed every case and digested after the first set: the shake, the
# prison's text, the keeper's current quest, the found marker, the music,
# the deletion queue, the view word, the people, the camera, the aim area
MORE = [(0x18dc00, 0x40), (0x1903a0, 0x40), (0x195d00, 0x50), (0x199780, 4), (0x195f68, 0x20),
        (0x1a3f30, 0x30), (0x1a51e8, 0x40), (0x14294c, 2), (WORLD, 0x1000), (PEOPLE, 0x1000), (CAM, 0x20),
        (AIM, AIM_SIZE), (0x188a90, 0x40)]

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
calls, answers, tlog = [], {}, timestubs.TimeLog()


def ans(key):
    return lambda: answers[key].pop(0)


def outside(ret):
    """Not called from crime.c: from the money routines, the membership
    walks, time passing (all run for real), so the routine runs too."""
    return not 0x20b00 <= ret < 0x219b8


def rec(addr, tag, regs, key=None, pop=0):
    e.record(addr, tag, calls, regs=regs, ret=ans(key) if key else None, pop=pop, unless=outside)


rec(0x876ad, 'leave', ('eax', 'edx', 'ebx', 'ecx'))
rec(0x6cb53, 'img', ('eax', 'edx'), 'img')
rec(0xcdd81, 'show', ('eax',))
rec(0x3f09f, 'msg', ('eax', 'edx'))
rec(0x7d723, 'after', ())
rec(0x1b470, 'event', ('eax', 'edx'))
# the black-out's and the flash's callers are damage.c's; death is not
# reached from crime.c
e.record(0x2ecbe, 'die', calls, regs=('eax',))


def screen(addr, regs=(), nstack=0, pop=0, ret=None, cond=None, extra=None):
    """Presentation reached by address: 'sADDR args [=answer]'."""
    def f(m):
        if cond is not None and not cond(m):
            return emu.PASS
        args = [m.reg(x) for x in regs] + [m.stack_arg(i) for i in range(nstack)]
        if extra is not None:
            args.append(extra(m))
        line = 's%x' % addr + ''.join(' %x' % a for a in args)
        if ret is not None:
            v = ret()
            m.set_reg('eax', v)
            line += ' =%x' % v
        m.pop_args = pop
        calls.append(line)
    e.stub(addr, f)


def clock():
    """C9F08: from the start, each call on by the next step (the last
    step repeats)."""
    c = answers['clk']
    v = c[0]
    c[0] = (v + c[1]) & 0xFFFFFFFF
    if len(c) > 2:
        del c[1]
    return v


# the VGA page's clears (other checked memsets run)
screen(0xa0040, ('eax', 'edx', 'ebx', 'ecx'), 2, 8, cond=lambda m: m.reg('eax') == 0xa0000)
screen(0xcd33a, ('eax', 'edx', 'ebx'))
screen(0x7ca85, ('eax', 'edx', 'ebx', 'ecx'), 1, 4)
screen(0x4ff2e)
screen(0x697e3)
screen(0x11870, (), 1, ret=lambda: 0x5150)
screen(0xa277f, ('eax',), ret=lambda: 0x277f)
screen(0x994f0, ('eax', 'edx'))
screen(0xa27a0, ('eax',))
screen(0xc9f08, ret=clock)
screen(0xcd53c, extra=lambda m: m.u16(0x14294c))
rec(0xa0024, 'free', ('eax', 'edx', 'ebx'))
rec(0x8da91, 'del', ('eax',))
timestubs.install(e, tlog, skip={0x342e3})

# PART 'hitblack' (gen_hitblack.py, tests/vectors/hitblack.txt): a monster's
# hit 2F02C whose fatigue drain (career 10) runs the black-out 2F369 for
# real - time passing (the time stubs) and the screen and clock above -
# and the hit's other callees stubbed as gen_monhit stubs them
PART = globals().get('PART', 'main')
ATT = 0x363c00   # the attacker, inside AIM (zeroed and digested every case)
if PART == 'hitblack':
    e.record(0x65937, 'dis', calls, regs=('eax', 'edx'))
    e.record(0x5b772, 'has', calls, regs=('eax', 'edx'), ret=ans('has'))
    e.record(0x5aae4, 'add', calls, regs=('eax', 'edx', 'ebx'))


def keeper(m):
    """342E3 runs for real (quest.rs building_keeper); a call from time
    passing is noted in the time log first ("342e3 building"), as before."""
    if m.u32(m.reg('esp')) == emu.RET_MAGIC:
        return emu.PASS
    tlog.append('342e3 %x' % m.reg('eax'))
    return emu.PASS


e.stub(0x342e3, keeper)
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
# the aimed block: damage.c's leftovers, the keeper, and the crime.c
# routines called on their own over aimed state
AIMS = ['guards', 'yield', 'yield', 'flash', 'black', 'keeper', 'keeper', 'putout', 'putout', 'song', 'serve',
        'walk', 'walk', 'opensong', 'openesc']
AIM_CALLS = {'guards': (0x40afd, None), 'yield': (0x40fc1, None), 'flash': (0x2f3fa, None),
             'black': (0x2f369, None), 'keeper': (0x342e3, None), 'putout': (0x9a744, 'edx'),
             'song': (0x6974e, None), 'serve': (0x217e7, None), 'walk': (0x8e3f7, 'edx'),
             'opensong': (0x20c87, None), 'openesc': (0x20c87, None)}
# where the player block's reads run off the address space (time passing
# faults)
BAD_PLAYER = 0x1FFFFF80
VIEW, BUILDING, NAME, QROOT = AIM, AIM + 0x40, AIM + 0x60, AIM + 0x100
QUESTS, WHO, GUARDS, OBJS = AIM + 0x200, AIM + 0x2000, AIM + 0x1000, AIM + 0x3000


def aim_setup(kind, n, r, put, seed, rec_at):
    """The aimed state for `kind`; returns (kind, arg, seed)."""
    arg = 0

    def text(a, b):
        for i, c in enumerate(b + b'\0'):
            put(a + i, 1, c)

    # the view: its mode word (bit 0 full screen) and record (+2 height)
    put(0x195bf8, 4, VIEW)
    put(0x195b68, 4, VIEW + 0x10)
    put(VIEW, 2, r.choice([0, 1, 2, 3]))
    put(VIEW + 0x12, 2, r.choice([0, 1, 2, 3, 0x90, 200, 0xFFFF, r.getrandbits(16)]))
    if kind == 'guards':
        cnt = r.choice([0, 1, 2, 3, 5, 0x80000000])
        put(0x195b14, 4, cnt)
        for i in range(min(cnt, 5)):
            o = GUARDS + 0x300 * i
            put(0x190504 + 4 * i, 4, o)
            put(o + 0x1b, 2, r.choice([0xC780, 0xC7FF, 0xC77F, 0xC800, 0xC7AB, r.getrandbits(16)]))
            put(o + 0x270, 1, r.choice([1, 1, 0, 2, 0x81]))
    elif kind == 'yield':
        arg = r.choice([0, 1, 1, 2, 0xFFFFFFFF])
        put(rec_at + 2, 2, r.choice([-21, -20, -19, -1, 0, 1, 2, -100, 50]))
        put(0x19627e, 1, r.randrange(0, 13))
        put(0x196274, 1, r.choice([0, 0, 0, 0x15]))
    elif kind == 'flash':
        arg = r.choice([-5, 0, 3, 4, 5, 0x1f, 0x20, 0x21, 0x100, 0x7FFFFFFF, -0x80000000]) & 0xFFFFFFFF
        put(0x14294c, 2, r.getrandbits(16))
    elif kind == 'black':
        arg = P
        answers['clk'] = [r.getrandbits(32), r.choice([1, 3, 0xB, 0x15, 0x16, 0x17, 0x40])]
        if r.random() < 0.2:
            # a jump past 2^31 first (negative signed), then back to 20h
            answers['clk'] = [r.getrandbits(32), 0x80000000, 0x80000020]
        if r.random() < 0.15:
            put(0x195be0, 4, BAD_PLAYER)
    elif kind == 'keeper':
        put(0x195a00, 4, QROOT)
        want = r.choice([r.getrandbits(32), r.getrandbits(32), 0])  # 0: what a null person's +5Bh reads
        put(BUILDING + 0x14, 4, want)
        ids = [want, want ^ 1, want, r.getrandbits(32)]
        q_prev = QROOT + 0x3f
        for qi in range(r.choice([0, 1, 1, 2, 3])):
            q = QUESTS + 0x400 * qi
            put(q_prev, 4, q)
            q_prev = q + 0x37
            put(q, 1, r.choice([0xE, 0xE, 0xE, 0xD, 0x12]))
            b = q + 0x47
            n4, n3 = r.choice([0, 1, 2, 3, 0xFFFF]), r.choice([0, 1, 2, 3, 0x8000])
            put(b + 0x18, 2, n4)
            put(b + 0x16, 2, n3)
            put(b + 0x24 + 8, 2, 0x100)  # section 4 at block + 100h
            put(b + 0x24 + 6, 2, 0x200)  # section 3 at block + 200h
            for k in range(3):
                rr = b + 0x100 + 0x18 * k
                put(rr + 2, 1, r.choice([0, 0x40, 0xFF, 0xBF]))
                who = 0 if r.random() < 0.2 else WHO + 0x80 * (qi * 8 + k)
                put(rr + 0x10, 4, who)
                if who:
                    put(who + 0x5b, 4, r.choice(ids))
            for k in range(3):
                rr = b + 0x200 + 0x14 * k
                put(rr + 2, 2, r.choice([0, 0x4000, 0xFFFF, 0xBFFF]))
                at = WHO + 0x80 * (qi * 8 + 4 + k)
                put(rr + 0xc, 4, at)
                put(at + 0x5b, 4, r.choice(ids))
    elif kind == 'putout':
        arg = r.choice([4, 8, 0xC, 8, r.randrange(0x20)])
        prev = WORLD + 0x3f
        for k in range(r.choice([0, 1, 2, 4])):
            o = OBJS + 0x60 * k
            put(prev, 4, o)
            prev = o + 0x37
            put(o, 1, r.choice([0x22, 0x22, 0x22, 0x12, 0x21]))
            put(o + 0x1b, 2, (0xC7 << 7) | r.choice([(arg + 2) & 0x1f, (arg + 2) & 0x1f, (arg + 3) & 0x1f]))
            for off in (7, 0xb, 0xf):
                put(o + off, 4, r.getrandbits(32))
        if r.random() < 0.2:
            put(prev, 4, 0x1FFFFFF0)  # a link off the address space: the walk faults
    elif kind == 'song':
        put(0x1a3f5d, 1, r.choice([0, 1, 1, 1]))
        song = r.choice([b'TOWN1.HMI', b'dung2.hmi', b'A'])
        text(0x1a3f50, song)
        text(NAME, r.choice([song, song.lower(), song.upper(), b'OTHER.HMI', b'TOWN10.HMI']))
        put(0x18dc34, 4, r.choice([0, 0, 0x7123]))
    elif kind == 'serve':
        arg = r.choice([0, 1, 2, 3])
        answers['img'] = [r.choice([PRIS, PRIS, 0, 0x97979797])]
        if r.random() < 0.15:
            put(0x195be0, 4, BAD_PLAYER)
    elif kind in ('opensong', 'openesc'):
        put(0x196274, 1, 0)
        put(0x19626f, 1, 0)
        put(0x1789fa, 1, r.choice([0, 1]))
        if kind == 'opensong':
            arg = r.randrange(1, 13)
            put(0x1a3f5d, 1, r.choice([1, 1, 0]))
            text(0x1a3f50, r.choice([b'COURT.HMI', b'X']))
            text(NAME, r.choice([b'COURT.HMI', b'court.hmi', b'TOWN1.HMI']))
            put(SND + 4, 4, NAME)
        else:
            # crime 4 (3) with a guild-0 membership of rank 13h: the roll
            # 0..13h never beats it, so the court is escaped (20FE1)
            arg = 4
            put(0x305000 + 0x3f, 4, MEMB)
            put(0x195aa0, 4, 0x305000)
            put(MEMB, 1, 0xa)
            put(MEMB + 0x37, 4, 0)
            put(MEMB + 0x3f, 4, 0)
            put(MEMB + 0x47, 1, 0x13)
            put(MEMB + 0x49, 1, 0)
            put(MEMB + 0x4a, 2, 0)
            put(WORLD, 1, r.choice([0, 0x12]))
            prev = WORLD + 0x3f
            for k in range(r.choice([0, 1, 3])):
                o = OBJS + 0x60 * k
                put(prev, 4, o)
                prev = o + 0x37
                put(o, 1, r.choice([0x12, 0x12, 2]))
    elif kind == 'walk':
        arg = 0x20c55
        put(WORLD, 1, r.choice([0, 0x12, 2]))
        objs = []
        for k in range(r.choice([0, 1, 3, 6])):
            o = OBJS + 0x60 * k
            parent = r.choice([None] + objs) if objs else None
            slot = (WORLD if parent is None else parent) + 0x3f
            while e.u32(slot):
                slot = e.u32(slot) + 0x37
            put(slot, 4, o)
            put(o, 1, r.choice([0x12, 0x12, 2, 0x22, 0, 0x13]))
            objs.append(o)
    return kind, arg, seed



def case(n, r, aim=None):
    kind = 'black' if aim == 'hitblack' else r.choice(KINDS if aim is None else AIMS)
    e.write(P, fill(n * 8, PSIZE))
    e.write(SCR, bytes(64000))
    e.write(IMG, image(n))
    e.write(0x170000, dgroup)
    for a, k in GLOBALS + MORE:
        e.write(a, bytes(k))
    e.write(PRIS, bytes(fill(n * 8 + 9, PRIS_SIZE)))
    region = r.randrange(0, 62)
    sets = []

    def put(a, size, v):
        v &= (1 << (8 * size)) - 1
        sets.append('%x:%x:%x' % (a, size, v))
        e.write(a, v.to_bytes(size, 'little'))

    rec_at = 0x18f08c + region * 0x50
    put(0x195be0, 4, P)
    put(0x195ac4, 4, WORLD)
    put(0x195aa4, 4, CAM)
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
    answers.update(img=[PRIS] if kind in ('step', 'serve') else [IMG, PRIS], clk=[0, 1])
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
    if aim is not None:
        kind, arg, seed = aim_setup(kind, n, r, put, seed, rec_at)
    if aim == 'hitblack':
        # the attacker's career (10 drains fatigue) and the player's fatigue
        # near the drain's reach (10..30 << 6), the has-effect answer
        kind = 'hitblack'
        put(ATT + 0x8a, 1, r.choice([10, 10, 10, 10, 10, 6, 9, 0]))
        put(P + 0xe2, 2, r.choice([0, 1, 0x27f, 0x280, 0x281, 0x4ff, 0x500, 0x780, 0x781, 0x7c0, 0x800,
                                   r.randrange(0, 0x800), r.getrandbits(16)]))
        answers['has'] = [r.choice([0, 1])]
        anstxt += ' has:%x' % answers['has'][0]
        if r.random() < 0.3:
            # the drain's roll 10..30 (its first draw) from the seed, and the
            # fatigue at exactly roll << 6 (0 left: the black-out), one above
            # (1 left: none) or one below
            k = 10 + ((((seed * 0x41C64E6D + 0x3039) & 0xFFFFFFFF) >> 16) & 0x7FFF) % 21
            put(ATT + 0x8a, 1, 10)
            put(P + 0xe2, 2, (k << 6) + r.choice([0, 1, 1, -1]))
    if aim is not None:
        anstxt += ' clk:' + ':'.join('%x' % v for v in answers['clk'])
        anstxt += ' img:' + ':'.join('%x' % v for v in answers['img'])
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    tlog.clear()
    if aim is None:
        arg = 0
    if kind == 'open' and aim is None:
        arg = r.choice([0, 1, 2, 3, 4, 5, 6, 8, 11, 12, 13, r.randrange(1, 15)])
    elif kind == 'persona' and aim is None:
        arg = r.choice([0, 1])
    try:
        if kind == 'hitblack':
            res = 0
            e.call(0x2f02c, eax=ATT, edx=P, budget=200_000_000)
        elif kind == 'open':
            res = e.call(0x20c87, eax=arg, budget=50_000_000)
        elif kind == 'step':
            res = e.call(0x2118b, budget=1_000_000_000)
        elif kind == 'persona':
            res = e.call(0x20bbb, eax=arg)
        elif kind in AIM_CALLS:
            addr, reg = AIM_CALLS[kind]
            regs = {'eax': {'walk': WORLD, 'putout': WORLD, 'keeper': BUILDING, 'song': NAME}.get(kind, arg)}
            if reg:
                regs[reg] = arg
            res = e.call(addr, budget=200_000_000, **regs)
            if kind not in ('guards', 'putout', 'keeper', 'opensong', 'openesc'):
                res = 0
        else:
            res = e.call({'restore': 0x21775, 'convict': 0x21603, 'offence': 0x21597, 'end': 0x21680,
                          'clear': 0x2171a}[kind], budget=50_000_000)
        if kind != 'open' and kind not in AIM_CALLS:
            res = 0
        result = '%x %s %s' % (res, ' ; '.join(calls) or '-', timestubs.time_digest(tlog))
    except emu.Hang:
        result = 'hang'  # the budget ran out anywhere: the result only
    except emu.Fault:
        # the calls and time passing up to the faulting instruction
        result = 'fault %s %s' % (' ; '.join(calls) or '-', timestubs.time_digest(tlog))
    ds = ' '.join('%08x' % fnv(e.read(a, k)) for a, k in [(P, PSIZE), (rec_at, 0x50), (SCR, 64000)] + GLOBALS
                  + MORE + [(PRIS, PRIS_SIZE)])
    print('%s %d %x %x | %s | %s | %s | %s %x | %s' % (kind, n, seed, arg, ' '.join(sets), anstxt, result,
                                                         ds, e.u32(emu.RAND_SEED), spec))


count = int(sys.argv[3]) if len(sys.argv) > 3 else 5000
if PART == 'main':
    for n in range(count):
        leakcheck.case(e)
        case(n, r)
    r2 = random.Random((int(sys.argv[2]) if len(sys.argv) > 2 else 1) * 1000 + 1)
    for n in range(count, count + (int(sys.argv[4]) if len(sys.argv) > 4 else 600)):
        leakcheck.case(e)
        case(n, r2, aim=True)
else:
    # PART 'hitblack': its own stream (seed * 1000 + 2), argv[3] cases
    r3 = random.Random((int(sys.argv[2]) if len(sys.argv) > 2 else 1) * 1000 + 2)
    for n in range(count):
        leakcheck.case(e)
        case(n, r3, aim='hitblack')
