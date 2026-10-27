"""kludge.c's live routines (src/kludge.rs, tests/kludge.rs): the new
game's kit 4579D (with the race's spells 45FFB and 45EB1, run for real),
45FFB and 45EB1 alone, and the debug pick list's dispatch CAE1C with its
handlers. gen_kludge.py FALL.EXE [seed] [count].

Stubbed and logged (eax edx ebx ecx; planned answers from the case's
queue, logged after): 45A1D, 973B3, 8E6C5, 4F3F6, 8DCE3, 8EB88, 78566,
1374D, 8DA1C, 8DA4D, 7CBA1, 3B1F3, 1D739 and the table's unported
targets 66352, 6691F, 66D3C, 67309, 1EE84. rand, the checker's site note,
sprintf and the checked memcpy run for real. The table's empty rows
(13 on: a jump to address 0) are not drawn.

Line: op n seed | arg queue | writes | result | calls | digests: DGROUP, the
item area, the table area, the top page."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
count = int(sys.argv[3]) if len(sys.argv) > 3 else 1200

ITEMS, TABLE, TOP = 0x302000, 0x310000, 0x1fff000
calls = []
queue = []


def planned():
    return queue.pop(0) if queue else 0


REGS = ('eax', 'edx', 'ebx', 'ecx')
for a, regs, ret in ((0x45a1d, REGS, True), (0x973b3, ('eax', 'edx'), False), (0x8e6c5, ('eax', 'edx', 'ebx'), True),
                     (0x4f3f6, (), False), (0x8dce3, ('eax', 'edx', 'ebx'), True), (0x8eb88, ('eax',), True),
                     (0x78566, ('eax', 'edx'), False), (0x1374d, ('eax',), False), (0x8da1c, ('eax',), False),
                     (0x8da4d, ('eax',), False), (0x7cba1, ('eax',), False), (0x3b1f3, ('eax',), False),
                     (0x1d739, (), False), (0x66352, ('eax',), False), (0x6691f, ('eax',), False),
                     (0x66d3c, ('eax',), False), (0x67309, ('eax',), False), (0x1ee84, ('eax',), False)):
    e.record(a, '%x' % a, calls, regs=regs, ret=planned if ret else None)

DG = (0x170000, 0x40000)
BASE = e.read(*DG)
RACE_ITEMS = e.read(0x17babc, 0x40)
RACE_SPELLS = e.read(0x17bb3f, 0x80)
SPELL_IDS = e.read(0x17bb39, 6)


def spells_of(race):
    out = []
    for i in range(0x40):
        b = RACE_SPELLS[(race * 6 + i) % 0x80] if 0 <= race * 6 + i < 0x80 else 0xff
        if b == 0xff:
            break
        out.append(b)
    return out


def case(n, aim):
    leakcheck.case(e)
    del calls[:]
    del queue[:]
    seed = r.getrandbits(32)
    e.write(DG[0], BASE)
    for a, k, s in ((ITEMS, 0x4000, 1), (TABLE, 0x4000, 2), (TOP, 0x1000, 3)):
        e.write(a, bytes(fill(seed ^ s, k)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def obj(k):
        return ITEMS + 0x400 + 0x100 * k if not (aim and r.random() < 0.3) else TOP + r.randrange(0x1000)

    op = r.choice(['kit', 'kit', 'spells', 'has', 'key', 'key'])
    arg = 0
    w(0x195be0, 4, ITEMS if not (aim and r.random() < 0.3) else TOP + r.randrange(0x1000))
    w(ITEMS + 0x40, 2, r.getrandbits(16))
    w(0x1940d9, 1, r.getrandbits(8))
    for a in (0x1959e0, 0x1959d8, 0x1959dc, 0x195ac4):
        w(a, 4, r.choice([TABLE + 0x200, r.getrandbits(32)]))
    w(0x195aa0, 4, TABLE if not (aim and r.random() < 0.3) else TOP + r.randrange(0x1000))
    w(TABLE + 0x3f, 4, TABLE + 0x800)
    race = r.choice([r.randrange(7), r.randrange(0x14), 0x12, 0x12, r.randrange(0x40)])
    if aim and r.random() < 0.3:
        race = r.choice([0x7fffffff, 0x80000000, 0xffffffff, r.getrandbits(32)])
    w(0x199634, 4, race)
    # 45EB1's twelve bytes: one of the six ids among them, or none
    p = TABLE + 0x400
    w(0x195bec, 4, p if not (aim and r.random() < 0.3) else TOP + 0xff0 + r.randrange(0x10))
    hit = r.random() < 0.6
    for i in range(12):
        b = r.getrandbits(8)
        while b in SPELL_IDS:
            b = r.getrandbits(8)
        w(p + 0x10 + i, 1, b)
    if hit:
        w(p + 0x10 + r.randrange(12), 1, SPELL_IDS[r.randrange(6)])
    # the spell records: the race's ids among filler, the first match kept
    recs = TABLE + 0x1000
    w(0x195b04, 4, recs)
    row = 1 if race == 0x12 else race
    ids = spells_of(row) if row < 0x14 else []
    nrec = 0x40
    for k in range(nrec):
        v = r.getrandbits(8)
        while v in ids:
            v = r.getrandbits(8)
        w(recs + 0x59 * k + 0x49, 1, v)
    for v in ids:
        if r.random() < 0.95 or aim:
            w(recs + 0x59 * r.randrange(nrec) + 0x49, 1, v)
    # the stubs' answers, in their call order
    for k in range(24):
        queue.append(r.choice([obj(k), obj(k), r.getrandbits(32) if r.random() < 0.1 else obj(k)]))
    if op == 'kit':
        call = (0x4579d, {})
    elif op == 'spells':
        arg = r.choice([TABLE + 0x800, r.getrandbits(32)])
        call = (0x45ffb, {'eax': arg})
    elif op == 'has':
        arg = r.choice([p, p, TOP + 0xff0 + r.randrange(0x10), r.getrandbits(32)])
        call = (0x45eb1, {'eax': arg})
    else:
        arg = r.randrange(13)
        if arg == 10:
            w(0x195ac4, 4, TABLE + 0x200)
        call = (0xcae1c, {'eax': arg})
        for a in (0x1940d6, 0x1940d9, 0x1940da):
            w(a, 1, r.getrandbits(8))
        w(0x195bf4, 4, r.getrandbits(32))
    q = ' '.join('%x' % v for v in queue)
    try:
        v = e.call(call[0], **call[1])
        res = '%x' % (v & 0xffffffff) if op == 'has' else 'ok'
    except emu.Fault:
        res = 'fault'
    dig = [fnv(e.read(*DG)), fnv(e.read(ITEMS, 0x4000)), fnv(e.read(TABLE, 0x4000)), fnv(e.read(TOP, 0x1000))]
    print('%s %d %x | %x %s | %s | %s | %s | %s' % (
        op, n, seed, arg, q, ' '.join(writes) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n, r.random() < 1 / 6)
