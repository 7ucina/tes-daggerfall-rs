"""sheet.c skill advancement on the original (tests/progress.rs):
  adv    3D2B6 skill-advance check (x87, CW 127Fh)
  uses   3D01C add skill uses
  tally  3CCA3 the whole tally and level step

Strip/restore of skill modifiers (66B7A/66C5B), message 7CBA1, popup
3F09F and sound 69938 are stubbed and recorded; sprintf A0F5C and the
trace A0ED9 are stubbed as plain sprintf (%s only here)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

PLAYER, CLASS = 0x302000, 0x305000
PSIZE = 0x400
e = emu.Emu(sys.argv[1])
calls = []


def cstr(a):
    b = e.read(a, 128)
    return b[:b.index(0)]


def sprintf(m):
    buf, fmt, arg = m.stack_arg(0), cstr(m.stack_arg(1)), m.stack_arg(2)
    s = fmt.replace(b'%s', cstr(arg), 1)
    m.write(buf, s + b'\0')
    m.set_reg('eax', len(s))


def trace(m):
    m.pop_args = 8


e.stub(0xa0ed9, trace)
e.stub(0xa0f5c, sprintf)
e.record(0x66b7a, 'K', calls, regs=())
e.record(0x66c5b, 'R', calls, regs=())
e.stub(0x7cba1, lambda m: calls.append('T ' + cstr(m.reg('eax')).decode('latin-1')))
e.record(0x3f09f, 'U', calls, regs=('eax', 'edx'))
e.record(0x69938, 'S', calls, regs=('eax', 'edx', 'ebx'))

r = random.Random(1)


def setup(n, shaped):
    """Player and class from fill(n*4+k); shaped = values a game would hold
    (shape() in tests/progress.rs does the same)."""
    p = fill(n * 4, PSIZE)
    c = fill(n * 4 + 1, 0x4a)
    if shaped:
        for s in range(0x23):
            a = 0x9d + 6 * s
            p[a:a + 2] = (int.from_bytes(p[a:a + 2], 'little') % 106).to_bytes(2, 'little')
            p[a + 2:a + 4] = (int.from_bytes(p[a + 2:a + 4], 'little') % 3000).to_bytes(2, 'little')
        for i in range(16):
            a = 0x20 + 2 * i
            p[a:a + 2] = (int.from_bytes(p[a:a + 2], 'little') % 110).to_bytes(2, 'little')
        for i in range(12):
            c[0x10 + i] %= 0x23
    return p, c


def tally(n):
    shaped = r.random() < 0.85
    p, c = setup(n, shaped)
    level = r.choice([r.randint(1, 30), r.randrange(256)])
    reflex = r.choice([r.randrange(5), r.randrange(256)])
    start = r.choice([r.randint(150, 350), r.getrandbits(32)])
    mult = r.choice([r.randint(0x4000, 0x30000), r.getrandbits(32), 0x10000])
    p[0x81], p[0x82] = level, reflex
    p[0x58:0x5c] = start.to_bytes(4, 'little')
    c[0x36:0x3a] = mult.to_bytes(4, 'little')
    e.write(PLAYER, p)
    e.write(CLASS, c)
    e.w32(0x195be0, PLAYER)
    e.w32(0x195bec, CLASS)
    e.w32(0x195aa4, 0x30f000)
    e.w32(0x199640, 0x1234)
    e.w8(0x1940d9, n & 0xff)
    calls.clear()
    e.call(0x3cca3)
    print('tally', n, int(shaped), '%x %x %x %x' % (level, reflex, start, mult), '|',
          '%08x %x %02x %08x' % (fnv(e.read(PLAYER, PSIZE)), e.u32(0x199640), e.u8(0x1940d9),
                                 fnv(e.read(0x1903a4, 64))),
          '|', ' ; '.join(calls))


def adv(n):
    p, c = setup(n, False)
    level = r.choice([0, 1, r.randint(1, 30), r.randrange(256)])
    reflex = r.choice([2, r.randrange(5), r.randrange(256)])
    mult = r.choice([r.randint(0x4000, 0x30000), r.getrandbits(32), 0x10000, 0])
    value = r.choice([r.randint(0, 100), r.randint(-40000, 40000), r.getrandbits(32)])
    uses = r.choice([r.randint(0, 3000), r.randint(-32768, 32767), r.getrandbits(32)])
    skill = r.choice([r.randrange(0x23), r.randrange(0x60)])
    p[0x81], p[0x82] = level, reflex
    c[0x36:0x3a] = mult.to_bytes(4, 'little')
    e.write(PLAYER, p)
    e.write(CLASS, c)
    e.w32(0x195be0, PLAYER)
    e.w32(0x195bec, CLASS)
    v = e.call(0x3d2b6, eax=value & 0xffffffff, edx=uses & 0xffffffff, ebx=mult, ecx=skill)
    print('adv', n, '%x %x %x %x %x %x' % (level, reflex, mult, value & 0xffffffff, uses & 0xffffffff, skill),
          '|', v)


def uses(n):
    shaped = r.random() < 0.5
    p, _ = setup(n, shaped)
    skill = r.choice([r.randrange(0x23), r.randrange(0x60)])
    add = r.choice([r.randint(-5, 50), r.randint(-40000, 40000), r.getrandbits(32)])
    e.write(PLAYER, p)
    e.w32(0x195be0, PLAYER)
    e.call(0x3d01c, eax=skill, edx=add & 0xffffffff)
    print('uses', n, '%x %x %d' % (skill, add & 0xffffffff, shaped), '|', '%08x' % fnv(e.read(PLAYER, PSIZE)))


def bar(table, value, mult, level):
    """3D2B6's bar in f64 (precision control is 53 bits)."""
    d1 = float(table) * float(value)
    d2 = float(mult) * d1 * (1.0 / 65536.0)
    d3 = (1.04 ** 0 if level == 0 else powi(1.04, level)) * d2
    return d3 * 2.0 / 5.0 + 1.0


def powi(x, n):
    r = None
    while True:
        c = n & 1
        n >>= 1
        if c:
            break
        if n == 0:
            return 1.0
        x *= x
    r = p = x
    while n:
        p *= p
        c = n & 1
        n >>= 1
        if c:
            r *= p
    return r


def edge(n):
    """Uses right at the bar (reflexes 2: counted 1:1)."""
    p, c = setup(n + 100000, False)
    while True:
        skill = r.randrange(0x23)
        table = int.from_bytes(e.read(0x17b4c0 + 2 * skill, 2), 'little', signed=True)
        level = r.choice([0, r.randint(1, 40)])
        mult = r.choice([r.randint(1, 0x40000), r.randint(1, 8) << 15])
        value = r.randint(1, 100)
        b = bar(table, value, mult, level)
        if abs(b) > 30000:
            continue
        break
    uses = int(b) + r.choice([-1, 0, 0, 1])
    p[0x81], p[0x82] = level, 2
    c[0x36:0x3a] = mult.to_bytes(4, 'little')
    e.write(PLAYER, p)
    e.write(CLASS, c)
    e.w32(0x195be0, PLAYER)
    e.w32(0x195bec, CLASS)
    v = e.call(0x3d2b6, eax=value, edx=uses & 0xffffffff, ebx=mult, ecx=skill)
    print('adv', n + 100000, '%x %x %x %x %x %x' % (level, 2, mult, value, uses & 0xffffffff, skill), '|', v)


for n in range(20000):
    leakcheck.fresh(e)
    adv(n)
for n in range(4000):
    leakcheck.fresh(e)
    edge(n)
for n in range(1000):
    leakcheck.fresh(e)
    uses(n)
for n in range(4000):
    leakcheck.fresh(e)
    tally(n)
