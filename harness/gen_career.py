"""career.c on the original (tests/career.rs):
  near  25340 nearest standard class to the player's custom class
  bio   24C88 one background-questionnaire effect line

The C library's malloc-debugger wrappers (memset A0040, trace A0ED9,
sprintf A0F5C) are stubbed as plain memset/sprintf; memchr, atoi, the
background person 1C713 (faction::add_person) and the starting items -
new objects 8DCE3, the item maker 5E540, the arrows stack 972C7 and the
inventory 97101 - run for real, on a pool-backed world
(harness/poolworld.py: each bio case restores the booted session, and
the player object [195AA0] and its containers are pool objects). The
item maker's magic items 60430, artifacts 6077F and books 5F75B are
stubbed and recorded (I, A, B), as are the other systems. The DGROUP
digest leaves out the memory checker's record of the last call
(poolworld.CHECKER): with the debugging wrappers' trace A0ED9 stubbed
here, the original records fewer checked calls than it does in play
(and than the port, which records faction.c's copies in 1C713).

bio line: bio case text q region answer | ret byte digests (player,
faction, window, person, 1903A4, then DGROUP, the arena and its top) |
calls"""
import os
import random
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
import poolworld  # noqa: E402
from poolworld import PoolWorld  # noqa: E402

LINE, PLAYER, FACTION, CLASS = 0x300000, 0x302000, 0x303000, 0x305000
RECS, WORK = 0x306000, 0x310000
PSIZE = 0x400
SCRATCH = 0x30000  # LINE..330000h: the buffers, WORK and its person
WINDOW, WSIZE = 0x18dd00, 0x3300   # questionnaire globals 18DDD4..190D6A
PERSON = WORK + 0x11170            # AE/AF/AO person + class, digested together
PERSON_SIZE = 0x124f8 + 0x4a - 0x11170

pw = PoolWorld(sys.argv[1], sys.argv[2])
e = pw.e
calls = []
answers = []


def cstr(a):
    b = e.read(a, 64)
    return b[:b.index(0)].decode('latin-1')


def memset(m):
    m.write(m.reg('eax'), bytes([m.reg('edx') & 0xFF]) * m.reg('ebx'))
    m.pop_args = 8


def trace(m):
    m.pop_args = 8


def sprintf(m):
    buf, fmt = m.stack_arg(0), cstr(m.stack_arg(1))
    v = m.stack_arg(2)
    v = v - (1 << 32) if v & 0x80000000 else v
    s = re.sub(r'%(\d*)d', lambda g: ('%' + g.group(1) + 'd') % v, fmt).encode('latin-1')
    m.write(buf, s + b'\0')
    m.set_reg('eax', len(s))


def load(m):
    calls.append('L %s %x' % (cstr(m.reg('eax')), m.reg('edx')))


e.stub(0xa0040, memset)
e.stub(0xa0ed9, trace)
e.stub(0xa0f5c, sprintf)
e.stub(0x6cb53, load)
e.record(0x192ee, 'F', calls, regs=('eax',), ret=lambda: answers.pop(0))
e.record(0x4633f, 'X', calls)
e.record(0x60430, 'I', calls, regs=('eax', 'edx'))
e.record(0x6077f, 'A', calls, regs=('eax', 'edx'))
e.record(0x5f75b, 'B', calls, regs=('eax', 'edx'))
# the fatal error box (5DE74's template past the table): the run ends with
# an "exit" line. Unstubbed, the real box faulted in the emulator and the
# line read "fault". The port's box records no call, so neither does this.
e.fatal_box('E', [])

r = random.Random(1)


def num():
    return r.choice(['%d' % r.randint(-20, 20), '+%d' % r.randint(0, 99), '-%d' % r.randint(0, 99),
                     '%d' % r.getrandbits(32), str(r.randint(0, 40)), '', 'x'])


def ws():
    return r.choice(['', ' ', '  ', '\t', ' \t '])


def token():
    k = r.randrange(22)
    sep = r.choice([' ', '\t', '  '])
    if k == 0:
        return 'GP' + sep + num()
    if k == 1:
        return 'rf' + str(r.choice([r.randint(0, 400), r.randint(-40000, 70000)])) + sep + num()
    if k == 2:
        return 'rr' + sep + num()
    if k == 3:
        return 'MI' + sep + r.choice(['+', '']) + num()
    if k in (4, 5, 6, 7, 8, 9):
        return ['RR', 'RD', 'MR', 'TH', 'RP', 'FT'][k - 4] + sep + num()
    if k in (10, 11):
        return ('A' + r.choice('EFO') + sep + r.choice(['F', 'M', 'O', 'x']) + sep + num() + sep
                + str(r.choice([r.randint(0, 17), r.randint(-5, 120)])) + sep + num())
    if k in (12, 13):
        if r.random() < 0.6:
            # IT group index count: mostly real groups, the arrows (3/12h) often
            g = r.choice([3, 3, 3, 0, 1, 2, 4, 5, 6, 7, 0x1b, r.randint(0, 0x1b)])
            i = r.choice([18, 18, r.randint(0, 20)]) if g == 3 else r.randint(0, 8)
            return 'IT' + sep + str(g) + sep + str(i) + sep + str(r.randint(0, 30))
        return 'IT' + sep + num() + sep + num() + sep + num()
    if k == 14:
        return r.choice('&#!?') + num()
    if k in (15, 16, 17):
        return str(r.choice([r.randint(0, 34), r.randint(0, 60), r.getrandbits(32)])) + sep + num()
    if k == 18:
        return 'r' + str(r.choice([r.randint(0, 10), r.randint(0, 1000)])) + sep + num()
    if k == 19:
        return r.choice(['r', 'rx 5', 'G', 'xyz 3', 'Mx', '\xe9\xe9 4'])
    return r.choice(['GP', 'RD', 'AE', 'IT', '5'])  # command without arguments


def bio(n):
    text = ws() + token() + r.choice(['', ' ', ' junk 7']) + '\n' + r.choice(['', 'GP 5', '\t3 4']) + '\nZ\n'
    raw = text.encode('latin-1')
    pw.restore()
    pw.player()
    # the case's buffers start from zero (a line read past its end walks
    # on through them; the near cases leave their records behind)
    e.write(LINE, bytes(SCRATCH))
    e.write(LINE, raw + bytes(0x100 - len(raw)))
    for k, (a, size) in enumerate([(PLAYER, PSIZE), (FACTION, 0x40), (WINDOW, WSIZE)]):
        e.write(a, fill(n * 8 + k, size))
    q = r.choice([r.randrange(12), r.randrange(0x20)])
    region = r.choice([r.randrange(10), r.randrange(40) - 4])
    e.w32(0x190cac, q)
    e.w16(0x190d68, region)
    e.write(WORK + 0x11170, fill(n * 8 + 5, PERSON_SIZE))
    e.w32(0x1966fc, n % 9)  # the background's enemies and allies so far (1C713)
    e.w32(0x196700, n // 9 % 9)
    e.w32(0x195be0, PLAYER)
    e.w32(0x147954, WORK)
    answer = r.choice([FACTION, 0])
    answers[:] = [answer]
    calls.clear()
    def state():
        return ' '.join('%08x' % fnv(e.read(a, s)) for a, s in
                        [(PLAYER, PSIZE), (FACTION, 0x40), (WINDOW, WSIZE), (PERSON, PERSON_SIZE),
                         (0x1903a4, 16)]) + ' ' + pw.digests(skip=poolworld.CHECKER)
    try:
        ret = e.call(0x24c88, eax=LINE)
    except emu.Fault:
        # the state at the fault (the port writes nothing past its own)
        print('bio', n, raw.hex(), '%x %x %x' % (q, region, answer),
              '| fault %02x %s |' % (e.u8(0x1962ab), state()), ' ; '.join(calls))
        return
    except emu.GameExit:
        print('bio', n, raw.hex(), '%x %x %x' % (q, region, answer), '| exit |', ' ; '.join(calls))
        return
    digests = [fnv(e.read(a, s)) for a, s in
               [(PLAYER, PSIZE), (FACTION, 0x40), (WINDOW, WSIZE), (PERSON, PERSON_SIZE), (0x1903a4, 16)]]
    print('bio', n, raw.hex(), '%x %x %x' % (q, region, answer),
          '|', '%x %02x' % (ret, e.u8(0x1962ab)), ' '.join('%08x' % d for d in digests),
          pw.digests(skip=poolworld.CHECKER),
          '|', ' ; '.join(calls))


def near(n):
    mod = r.choice([0, 0x23, 8, 4])
    recs = fill(n * 8, 18 * 0x4a)
    cls = fill(n * 8 + 1, 0x4a)
    if mod:
        for c in range(18):
            for i in range(12):
                recs[c * 0x4a + 0x10 + i] %= mod
        for i in range(12):
            cls[0x10 + i] %= mod
    e.write(RECS, recs)
    e.write(CLASS, cls)
    e.w32(0x195c44, RECS)
    e.w32(0x195bec, CLASS)
    calls.clear()
    got = e.call(0x25340)
    print('near', n, '%x' % mod, '|', got, '%08x' % fnv(e.read(0x1903a4, 16)), '|', ' ; '.join(calls))


for n in range(1500):
    near(n)
for n in range(6000):
    bio(n)
