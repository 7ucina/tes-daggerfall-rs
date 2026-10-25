"""Shop prices and haggling (tests/trade.rs): region price 977F2, shop
price 97BD9, the offer 9784E, the basket 97764, the remark 97A85 (the question
7DDC9 real, its 3F09F stubbed), the deal 97B2A, the spell price 7069D; and, on booted object
sessions, buying a spell 6F9EF (3F09F message stubbed; spell cost,
objects, memcpy and the money routines 7F2A8 can-pay / 7F1E3 pay real,
on gold carried and maybe a letter of credit).

Plain line: P n op arg | state | result calls | digests
Session line: S n state | record(hex) book gold letter | result calls | digests"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

SHOPB, PBLOCK, BASK, REC = 0x300000, 0x301000, 0x302000, 0x303000
GLOBALS = [0x195d2c, 0x195d30, 0x1aa5f7]

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
calls = []


def stubs(e):
    e.record(0x3f09f, 'M', calls, regs=('eax', 'edx'))


e = emu.Emu(sys.argv[1])
stubs(e)
days = [struct.unpack_from('<h', e.read(0x17ca24 + 2 * i, 2))[0] for i in range(0x35)]
regions = [e.u8(0x17ca8e + i) for i in range(0x35)]
kinds = e.read(0x17b202, 0x100)
valid = [t for t in range(0xff) if 1 <= kinds[t] <= 7]


def state(n):
    """Random shop/player state; returns its text (the test sets the same)."""
    q = r.choice([1, 5, 10, 14, 20, r.randrange(26), r.randrange(256)])
    region = r.choice([0, 17, r.randrange(62), r.randrange(256)])
    merc = r.choice([0, 5, 50, 100, r.randrange(-20, 130), r.randrange(65536)]) & 0xFFFF
    pers = r.choice([0, 40, 100, r.randrange(-20, 130)]) & 0xFFFF
    clock = r.getrandbits(32)
    if r.random() < 0.3:  # the price holiday (index 2Ah), in a region it covers
        i = 0x2A
        clock = r.randrange(0, 300) * 518400 + (days[i] - 1) * 1440 + r.randrange(1440)
        if regions[i] != 0xFF:
            region = regions[i] - 1
    kind = r.choice([0, 1, 2, 4, 4, r.randrange(8)])
    flag = r.choice([0, 0, 0, 0x80, r.randrange(256)])
    b274 = r.choice([0, 0, 8, r.randrange(16)])
    b271 = r.choice([0, 0, 2, r.randrange(4)])
    sf = r.choice([256, 128, 300, r.randrange(1000), r.getrandbits(32)])
    hag = r.choice([0, 1])
    # the region's price factor (per mille): 0 in the image, set at run time
    pf = r.choice([1000, r.randrange(800, 1201), r.randrange(800, 1201), 0, 1, 0xFFFF, r.randrange(65536)])
    return [q, region, merc, pers, clock, kind, flag, b274, b271, sf, hag, pf]


def apply(m, s):
    q, region, merc, pers, clock, kind, flag, b274, b271, sf, hag, pf = s
    m.w16(0x18f092 + 0x50 * region, pf)
    m.write(SHOPB, fill(n * 5, 0x100))
    m.write(PBLOCK, fill(n * 5 + 1, 0x400))
    m.w32(0x195a9c, SHOPB)
    m.w8(SHOPB + 0x19, q)
    m.w8(0x196268, region)
    m.w32(0x195be0, PBLOCK)
    m.w16(PBLOCK + 0xF1, merc)
    m.w16(PBLOCK + 0x2A, pers)
    m.w32(0x195bf4, clock)
    m.w32(0x195d38, kind)
    m.w8(0x1940db, flag)
    m.w8(0x196274, b274)
    m.w8(0x196271, b271)
    m.w32(0x1788df, sf)
    m.w8(0x1aa5f7, hag)
    m.w32(0x195d2c, r.getrandbits(32))
    m.w32(0x195d30, r.getrandbits(32))


def digests(m):
    g = ' '.join('%x' % m.u32(a) for a in GLOBALS[:2]) + ' %x' % m.u8(GLOBALS[2])
    return '%s %08x' % (g, fnv(m.read(PBLOCK, 0x400)))


VALUES = [0, 1, 7, 99, 100, 1000, 12345, 250000, 0x7FFFFFFF, 0xFFFFFFFF, 0x80000000]
for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 6000):
    leakcheck.case(e)
    s = state(n)
    apply(e, s)
    s += [e.u32(0x195d2c), e.u32(0x195d30)]
    op = r.choice('rsoobmdpp')
    arg = r.choice(VALUES + [r.randrange(100000), r.getrandbits(32)])
    calls.clear()
    if op == 'b':  # a basket of up to 6 items
        items = [(r.choice([0, 0, 0x20, r.getrandbits(16)]), r.choice([r.randrange(5000), r.getrandbits(32)]))
                 for _ in range(r.randrange(0, 7))]
        e.w32(0x195b34, BASK)
        prev = BASK + 0x3F
        for i, (fl, v) in enumerate(items):
            a = BASK + 0x100 * (i + 1)
            e.write(a, fill(n * 5 + 2 + i, 0x80))
            e.w16(a + 0x15, fl)
            e.w32(a + 0x6B, v)
            e.w32(prev, a)
            prev = a + 0x37
        e.w32(prev, 0)
        arg = ' '.join('%x.%x' % it for it in items) or '-'
        res = e.call(0x97764)
    elif op == 'r':
        res = e.call(0x977f2, eax=arg)
    elif op == 's':
        res = e.call(0x97bd9, eax=arg)
    elif op == 'o':
        sel = r.choice([0, 1, r.getrandbits(32)])
        res = e.call(0x9784e, eax=arg, edx=sel)
        arg = '%x/%x' % (arg, sel)
    elif op == 'm':
        res = e.call(0x97a85)
    elif op == 'd':
        res = e.call(0x97b2a)
    else:
        res = e.call(0x7069d, eax=arg)
    print('P %d %s %s | %s | %x %s | %s' % (n, op, arg if isinstance(arg, str) else '%x' % arg,
                                          ' '.join('%x' % x for x in s), res, ' ; '.join(calls) or '-',
                                          digests(e)))

# buying a spell, on booted object sessions
for n in range(int(sys.argv[5]) if len(sys.argv) > 5 else 200):
    b, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    stubs(b)
    b.call(0x8d8cc)
    world = b.u32(0x195ac4)
    po = b.call(0x8dce3, eax=world, edx=0, ebx=0x100)
    b.w32(0x195aa0, po)
    book = r.random() < 0.9
    if book:
        bk = b.call(0x8dce3, eax=po, edx=0, ebx=0x80)
        b.w8(bk, 2)
        b.w16(bk + 0x67, 0x1B)
        b.w16(bk + 0x69, 0)
    letter = r.choice([0, 0, 0, 1, 50, 300, 5000, r.randrange(100000)])
    if letter:  # a letter of credit to pay with
        lt = b.call(0x8dce3, eax=po, edx=0, ebx=0x80)
        b.w8(lt, 2)
        b.w16(lt + 0x67, 0x1B)
        b.w16(lt + 0x69, 2)
        b.w32(lt + 0x6b, letter)
    s = state(10000 + n)
    apply(b, s)
    s += [b.u32(0x195d2c), b.u32(0x195d30)]
    # the spell on sale: three effects (type, subtype) and their bytes
    rec = bytearray(fill(20000 + n, 0x59))
    for i in range(3):
        if i and r.random() < 0.3:
            rec[2 * i] = 0xFF
            continue
        rec[2 * i] = r.choice(valid)
        rec[2 * i + 1] = r.choice([0xFF, r.randrange(12)])
        for o in (0xE + 3 * i, 0x17 + 3 * i):
            for k in range(3):
                rec[o + k] = r.randrange(0, 40)
        for k in range(5):
            rec[0x20 + 5 * i + k] = r.randrange(0, 40)
    rec[7] = r.choice([0, 1, 2, 3, 4])
    for sk in range(0x23):  # skills by formula (tests/trade.rs builds the same)
        b.w16(PBLOCK + 0x9D + 6 * sk, ((n * 31 + sk * 7) % 106 - 5) & 0xFFFF)
    b.w16(PBLOCK + 0xF1, s[2])
    b.write(REC, bytes(rec))
    b.w32(0x178a0a, REC)
    gold = r.choice([0, 1, 50, 300, 1000, 5000, 100000, r.randrange(1 << 20)])
    b.w32(PBLOCK + 0x85, gold)
    calls.clear()
    try:
        b.call(0x6f9ef)
        res = 'ok'
    except (emu.Fault, emu.Hang):
        res = 'fault'
    top = d.arena
    print('S %d | %s | %s %d %x %x | %s %s | %s %x %08x' % (
        n, ' '.join('%x' % x for x in s), bytes(rec).hex(), book, gold, letter, res, ' ; '.join(calls) or '-',
        digests(b), top, fnv(b.read(0x1000000, top - 0x1000000))))
