"""qinit.c's quest set-up 332F7 with its item 32EC8, foe 3323C and
record-object 336EE initialisers and the membership count 1CBBD
(tests/qinit.rs), on one booted object session like gen_creature.py's
(disk tables listing MONSTER.BSA and CLASS00..18.CFG, MONSTER.BSA open),
a snapshot restored before each case.

Each case builds a synthetic quest block (its bytes are in the line: no
game text), a faction tree, the player's memberships, the quest-item
table and the action-text digits, then calls 332F7 on it. Places 31B8A
and people 32A05 are stubbed with scripted answers (return value, object
written at +0C / +10, whether to ask for another pass); creature
creation's own hooks are stubbed as in gen_creature.py, and 78566's stale
class word is logged on entry. Everything else runs for real.

Line: case seed | setup | block hex | answers | result calls | stales |
digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import factree  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
BOOK, TEX, MSG = 0x330000, 0x370000, 0x372000
QB, QBSIZE = 0x340000, 0x800
QITEMS, TEXT = 0x34C000, 0x34E000
PSIZE = 0x200
SIZES = [0x13, 0x10, 0x10, 0x14, 0x18, 0x10, 0x21, 0xE, 0x57]

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
for a, v in ((0x1A49FC, DIRS_AREA), (0x1A49F8, DIRS_AREA), (0x1A49F4, FILES_AREA), (0x1A4A00, FILES_AREA),
             (0x1A4A08, 0)):
    e.w32(a, v)
for f in ['MONSTER.BSA'] + ['CLASS%02d.CFG' % i for i in range(19)]:
    e.write(NAME, f.encode() + b'\0')
    e.call(0x6D491, eax=NAME)
e.write(NAME, b'dummy\0')
e.call(0x6D430, eax=NAME)
e.write(NAME, b'MONSTER.BSA\0')
bsa = e.call(0x12e04, eax=NAME, edx=0, ebx=0)
e.w32(0x195AC8, bsa)
e.w32(0x195C44, MSG)
snap = dos.Snapshot(e, d)


def kinds(g):
    """How many kinds group g's template list has (the itemgen port gives
    None past the list, where the original reports an error and reads on)."""
    lst = e.u32(0x185F88 + 4 * g)
    n = 0
    while lst and e.u16(lst + 2 * n) != 0xFFFF:
        n += 1
    return n


KINDS = {g: kinds(g) for g in range(0x1C)}
calls = []
e.record(0x135d00, 'T', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: TEX)
e.record(0x135e39, 'W', calls, regs=())
e.record(0xcdc99, 'X', calls, regs=('eax',))
e.record(0x62700, 'A', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x614fb, 'E', calls, regs=('eax',))
e.record(0x45a1d, 'Q', calls, regs=('eax', 'edx', 'ebx', 'ecx'))
e.record(0x4d195, 'O', calls, regs=('eax',))
e.record(0x60430, 'M', calls, regs=('eax', 'edx'))
e.record(0x6077f, 'R', calls, regs=('eax', 'edx'))
e.record(0x5f75b, 'B', calls, regs=('eax', 'edx'))
e.record(0x50069, 'Err', calls, regs=('eax',))
e.record(0x77960, 'P', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: 1)
answers = []


def scripted(tag, at):
    def fn(m):
        rec = m.reg('eax')
        ret, obj, bump = answers.pop(0) if answers else (1, 0, 0)
        if obj:
            m.w32(rec + at, obj)
        if bump:
            m.w8(0x1970DC, m.u8(0x1970DC) + 1)
        calls.append('%s %x %x' % (tag, rec, ret))
        m.set_reg('eax', ret)
    return fn


e.stub(0x31b8a, scripted('L', 0xC))
e.stub(0x32a05, scripted('N', 0x10))
stales = []


def enter_create(m):
    stales.append(m.u32(m.reg('esp') - 0x20))
    return emu.PASS


e.stub(0x78566, enter_create)


def block(n):
    """The quest block's bytes: fill(), then the header and records."""
    b = bytearray(fill(n * 3 + 1, QBSIZE))
    w16 = lambda a, v: b.__setitem__(slice(a, a + 2), (v & 0xFFFF).to_bytes(2, 'little'))
    w32 = lambda a, v: b.__setitem__(slice(a, a + 4), (v & 0xFFFFFFFF).to_bytes(4, 'little'))
    w16(0, r.randrange(256))
    counts = {0: r.choice([0, 1, 2, 4, 6]), 3: r.choice([0, 1, 2, 3]), 4: r.choice([0, 1, 2]),
              7: r.choice([0, 0, 1, 2]), 8: r.choice([0, 1, 2, 4])}
    for k, off in ((0, 0x10), (3, 0x16), (4, 0x18), (7, 0x1E), (8, 0x20)):
        w16(off, counts[k])
    at = 0x40
    for k in range(9):
        w16(0x24 + 2 * k, at)
        at += SIZES[k] * counts.get(k, 0)
    for i in range(counts[0]):
        rec = 0x40 + SIZES[0] * i
        kind = r.random()
        if kind < 0.3:                                   # gold
            b[rec + 2] = (b[rec + 2] | 2) & 0xFF
            if r.random() < 0.6:
                w16(rec + 5, -1)
            else:
                lo = r.choice([0, 1, 10, 100, -5])
                w16(rec + 5, lo)
                w16(rec + 3, lo + r.choice([0, 1, 50, 1000]))
        elif kind < 0.45:                                # a quest item
            b[rec + 2] &= 0xFD
            w16(rec + 3, 100)
            w16(rec + 5, r.randrange(4))
        else:
            b[rec + 2] &= 0xFD
            g = r.choice([-1, -1, 2, 3, 9, 0x1B, r.randrange(0x1C)])
            w16(rec + 3, g)
            # a given kind only where the group has templates and the kind
            # is in its list (a random group with a given kind is allowed
            # for kind 0, which every group with templates has)
            if g >= 0 and KINDS[g] and r.random() < 0.6:
                w16(rec + 5, r.randrange(KINDS[g]))
            elif g < 0 and r.random() < 0.3:
                w16(rec + 5, 0)
            else:
                w16(rec + 5, -1)
            if r.random() < 0.3 and KINDS[9] > 5:
                w16(rec + 3, 9)
                w16(rec + 5, 5)
            w16(rec + 0x11, r.choice([0, 0, r.randrange(1, 0x1000)]))
    foes = 0x40 + sum(SIZES[k] * counts.get(k, 0) for k in range(7))
    for i in range(counts[7]):
        b[foes + SIZES[7] * i + 3] = r.choice(list(range(0x2B)) + [0x2B, 0x30, 0x80, 0x85])
    acts = foes + SIZES[7] * counts[7]
    for i in range(counts[8]):
        act = acts + SIZES[8] * i
        w16(act, r.randrange(64))
        for j in range(5):
            ref = act + 6 + 0xF * j
            k = r.random()
            if k < 0.15:
                w32(ref + 1, 0x12345678)
            elif k < 0.3:
                w32(ref + 7, r.choice([-1, -2]))
            else:
                kind = r.choice([0, 3, 4, 7, 7, 1, 6, 8, 0x55, -1])
                w32(ref + 1, (kind << 8) | r.randrange(4))
                if r.random() < 0.9:
                    w32(ref + 7, r.getrandbits(31))
    table = 0
    if r.random() < 0.5:
        table = 0x700
        for t in range(r.randrange(0, 4)):
            ent = table + 0x1B * t
            b[ent] = r.randrange(1, 256)
            b[ent + 0x14] = r.choice([0, 3, 4, 7, 6, r.randrange(256)])
            w16(ent + 0x15, r.choice([0, 1, 2, -1]))
        # the list ends at the first 0 byte after the entries made
        n_ent = next((t for t in range(5) if b[table + 0x1B * t] == 0), 4)
        b[table + 0x1B * n_ent] = 0
    w32(0x38, table)
    return bytes(b)


for n in range(count):
    snap.restore()
    for a, s in ((TEX, 0x100), (MSG, 0x100), (QB, QBSIZE), (QITEMS, 0x200), (TEXT, 0x100),
                 (factree.BASE, factree.SIZE * factree.MAX)):
        e.write(a, bytes(s))
    seed = r.getrandbits(32)
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=PSIZE)
    pb = player + 0x47
    e.write(pb, fill(n * 3, PSIZE - 0x47))
    spec = factree.random_spec(r, r.randrange(1, 12))
    factree.build(e, spec)
    fids = [int(s.split('.')[6], 16) for s in spec.split(';')]
    setup = [(pb + 0x81, 1, r.choice([1, 2, 5, 9, 15, 30])), (pb + 0x40, 2, r.choice([0, 1])),
             (0x195be0, 4, pb), (0x195aa4, 4, player), (0x195aa0, 4, player), (0x195b04, 4, BOOK),
             (0x196293, 1, r.choice([0, 1, 2])), (TEX + 0xC, 4, TEX + 0x20), (player + 0x43, 4, world),
             (0x196268, 1, r.randrange(62)), (0x195da4, 4, TEXT), (0x178a10, 4, r.randrange(0x10000))]
    setup += [(0x199788 + 2 * k, 2, s) for k, s in enumerate(SIZES)]
    setup += [(0x195984 + 4 * i, 4, QITEMS + 0x20 * i) for i in range(4)]
    for a, w, v in setup:
        e.write(a, v.to_bytes(w, 'little'))
    for i in range(4):
        e.write(QITEMS + 0x20 * i, fill(n * 3 + 2 + i * 1000003, 0x13))
    text = bytes(r.choice(b'0123456') for _ in range(64))
    e.write(TEXT, text)
    e.write(BOOK, bytes(256 * 0x59))
    # memberships: kind-0Ah children of the player (+4A faction, rank +47)
    mems = []
    for _ in range(r.choice([0, 0, 1, 2])):
        fid = r.choice(fids + [r.randrange(1, 0x400)])
        rank = r.randrange(10)
        o = e.call(0x8dce3, eax=player, edx=0, ebx=0x20)
        e.w8(o, 0xA)
        e.w16(o + 0x4A, fid)
        e.w8(o + 0x47, rank)
        mems.append('m:%x:%x' % (fid, rank))
    # alliances and enmities (+38 / +44, 3 each), mostly from a membership's
    # faction to another node, which the quest then often names
    linked = []
    for _ in range(r.choice([0, 2, 6])):
        mfid = [int(t.split(':')[1], 16) for t in mems]
        a = fids.index(mfid[0]) if mfid and mfid[0] in fids and r.random() < 0.7 else r.randrange(len(fids))
        b = r.randrange(len(fids))
        linked.append(b)
        link = (factree.BASE + factree.SIZE * a + r.choice([0x38, 0x44]) + 4 * r.randrange(3), 4,
                factree.BASE + factree.SIZE * b)
        e.w32(link[0], link[2])
        setup.append(link)
    b = block(n)
    if linked and r.random() < 0.5:
        b = b[:2] + (fids[r.choice(linked)] & 0xFFFF).to_bytes(2, 'little') + b[4:]
    elif r.random() < 0.7 and fids:
        b = b[:2] + (r.choice(fids) & 0xFFFF).to_bytes(2, 'little') + b[4:]
    elif r.random() < 0.5:
        b = b[:2] + b'\0\0' + b[4:]
    e.write(QB, b)
    answers[:] = []
    script = []
    # some places keep asking for another pass (the 21-pass cap)
    stubborn = r.random() < 0.08
    for _ in range(r.randrange(20, 40) if stubborn else r.randrange(0, 12)):
        ans = (1, 0, 1) if stubborn else (r.choice([1, 1, 1, 1, 0]), r.choice([0, QB + 0x7F0, r.getrandbits(32)]),
                                         1 if r.random() < 0.15 else 0)
        answers.append(ans)
        script.append('%x:%x:%x' % ans)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    stales.clear()
    try:
        res = '%x' % e.call(0x332f7, eax=QB)
    except (emu.Fault, emu.Hang) as x:
        if os.environ.get('QINIT_DEBUG'):
            sys.stderr.write('%d: %s\n' % (n, x))
        res = 'fault'
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        (QB, QBSIZE), (pb, PSIZE - 0x47), (QITEMS, 0x200), (0x188a40, 0x90), (MSG, 0x80),
        (0x1970d8, 0x10), (0x178a10, 4), (0x1a4a14, 4), (0x195b84, 4), (0x19671c, 4), (0x199764, 4),
        (0x1000000, top - 0x1000000)))
    print('%d %x | %s | %s | %s | %s %s | %s | %s %x' % (
        n, seed, ' '.join(mems + ['%x:%d:%x' % (a, w, v) for a, w, v in setup]) + ' text:' + text.hex() +
        ' tree:' + spec,
        b.hex(), ' '.join(script) or '-', res, ' ; '.join(calls) or '-',
        ' '.join('%x' % s for s in stales) or '-', ds, e.u32(emu.RAND_SEED)))
