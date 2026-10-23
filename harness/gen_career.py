"""career.c on the original (tests/career.rs):
  near  25340 nearest standard class to the player's custom class
  bio   24C88 one background-questionnaire effect line

The C library's malloc-debugger wrappers (memset A0040, trace A0ED9,
sprintf A0F5C) are stubbed as plain memset/sprintf; memchr, atoi and
the background person 1C713 (faction::add_person; its 8DCE3 answers OBJ)
run for real. Other systems are stubbed and their calls recorded."""
import os
import random
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

LINE, PLAYER, FACTION, OBJ, CLASS = 0x300000, 0x302000, 0x303000, 0x304000, 0x305000
RECS, WORK, ENTITY = 0x306000, 0x310000, 0x30f000
PSIZE = 0x400
WINDOW, WSIZE = 0x18dd00, 0x3300   # questionnaire globals 18DDD4..190D6A
PERSON = WORK + 0x11170            # AE/AF/AO person + class, digested together
PERSON_SIZE = 0x124f8 + 0x4a - 0x11170

e = emu.Emu(sys.argv[1])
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
e.record(0x8dce3, 'N', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: OBJ)
e.record(0x5e540, 'M', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x972c7, 'G', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x97101, 'S', calls, regs=('eax',))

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
    e.write(LINE, raw + bytes(0x100 - len(raw)))
    for k, (a, size) in enumerate([(PLAYER, PSIZE), (FACTION, 0x40), (OBJ, 0x2D0), (WINDOW, WSIZE)]):
        e.write(a, fill(n * 8 + k, size))
    q = r.choice([r.randrange(12), r.randrange(0x20)])
    region = r.choice([r.randrange(10), r.randrange(40) - 4])
    e.w32(0x190cac, q)
    e.w16(0x190d68, region)
    item = r.random() < 0.3      # the starting-item check: group 3 index 12h
    if item:
        e.w16(OBJ + 0x47 + 0x20, 3)
        e.w16(OBJ + 0x47 + 0x22, 0x12)
    e.write(WORK + 0x11170, fill(n * 8 + 5, PERSON_SIZE))
    e.w32(0x1966fc, n % 9)  # the background's enemies and allies so far (1C713)
    e.w32(0x196700, n // 9 % 9)
    e.w32(0x195be0, PLAYER)
    e.w32(0x195aa0, ENTITY)
    e.w32(0x147954, WORK)
    answer = r.choice([FACTION, 0])
    answers[:] = [answer]
    calls.clear()
    try:
        ret = e.call(0x24c88, eax=LINE)
    except emu.Fault:
        print('bio', n, raw.hex(), '%x %x %x %x' % (q, region, int(item), answer),
              '| fault |', ' ; '.join(calls))
        return
    digests = [fnv(e.read(a, s)) for a, s in
               [(PLAYER, PSIZE), (FACTION, 0x40), (OBJ, 0x2D0), (WINDOW, WSIZE),
                (PERSON, PERSON_SIZE), (0x1903a4, 16)]]
    print('bio', n, raw.hex(), '%x %x %x %x' % (q, region, int(item), answer),
          '|', '%x %02x' % (ret, e.u8(0x1962ab)), ' '.join('%08x' % d for d in digests),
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
