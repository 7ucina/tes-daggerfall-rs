"""itemmakr.c's buttons and pick handlers on a booted object session
(src/enchanting.rs, tests/imbuttons.rs): gen_imbuttons.py FALL.EXE GAME_DIR
[seed] [count].

Each case starts from the session as booted (8D8CC run), makes the player
object and its children with the original's own 8DCE3 (the test makes the
same): items (blocks at +47h: +20h kind, +2Ah flags, +3Dh capacity, +43h
the enchantments), captured souls (kind 14h, +1Bh the soul) and objects
under them. Then the maker's state: the ten choices ([190CE4] side,
[199910] preset, [1998E0] type and parameter words, the exclusion rows at
199868 and 1998CC), the slot and type being chosen ([190D64], [190D66]),
the item and its object, the four shown items [1AA568], the item list
[1AA57C], the found souls' bytes [190FE4], the lists' rows (190CEE,
190D02), the mouse's y, the gold, the equipment slots, [195AE8], the dump
file [195C5C], the maker's kind [190D68]; and runs one routine with its
argument. The fonts are the game's (57903 selects font 3), the pick
list's picture is loaded at [195AFC] (or 0: then 6CB53 is asked).

Run for real: the routines, 57147, 5742F, 57485, 57903 (12DB50), 571C7,
58473, 574DA, 576FF, 57342 (8E3F7 with 57266), 57DCA (8DA91, 8DA4D),
57F8B, 57111, 57F42, the item rules (57AB4, 57CFB, 58A31, 57E76, 57EDB,
58890), 7F2A8 / 7F1E3, 55F0F, 7D3CA (8CA9A, 8CCC8), A0040, A0AD9.
Stubbed and logged ("addr regs"): 3F09F, 3EC2A, 97101, 69938, 8C566,
A0B42, 9DEA7, 6CE0D (answers 7), 39E5F (answers a list of names the case
wrote), 6CB53 (answers the picture), 3A0C0 (spell costs as gen_itemmaker).

Line: imbuttons n seed | nodes (parent size) ; ... | writes | op arg |
calls | result | digests: DGROUP (with [147964]), the heap arena, the work buffer, the
case region.
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
SNAP_TOP = d.arena
SNAP = [(0x12da00, e.read(0x12da00, 0x100)), (0x170000, e.read(0x170000, 0x46000)), (0x1000000, e.read(0x1000000, SNAP_TOP - 0x1000000))]

# the case region: fonts, the pick list's picture, the work buffer, the
# spell names 39E5F answers and their strings, a stand-in item
FONTBASE, PICK, WORK, SPELLNAMES, TEXTS, LOOSE = 0x1E40000, 0x1EA0000, 0x1E70000, 0x1EC0000, 0x1EC1000, 0x1ED0000
# the player's spellbook (57BAE prices a spell enchantment by it)
BOOK = 0x1EB0000
CASE = (0x1E40000, 0xA0000)
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
PICKPIC = open(os.path.join(ARENA2, 'PICK00I0.IMG'), 'rb').read()

# the captured souls with presets (57F8B's table 185AC4)
SOUL_IDS = [27, 25, 26, 29, 31, 35, 36, 37, 38, 32, 23, 18]
OPS = {'droprow': (0x568b1, 0), 'dropright': (0x56b88, 0), 'positive': (0x56b40, 0), 'negative': (0x56e5c, 0),
       'dropitem': (0x56ea7, 0), 'make': (0x56ef0, 0), 'next': (0x58679, 0), 'item': (0x586af, 9),
       'name': (0x5681f, 0), 'psub': (0x568d6, 0), 'ptype': (0x569d7, 0), 'nsub': (0x56bb0, 0),
       'ntype': (0x56cf8, 0)}

calls = []
for a, regs in [(0x3f09f, ('eax', 'edx')), (0x3ec2a, ('eax', 'edx')), (0x97101, ('eax',)),
                (0x69938, ('eax', 'edx', 'ebx')), (0x8c566, ('eax', 'edx')), (0xa0b42, ('eax', 'edx', 'ebx')),
                (0x9dea7, ('eax',))]:
    e.record(a, '%x' % a, calls, regs=regs)


def answer(addr, v):
    def fn(m):
        e.flush_logs()
        calls.append('%x %x' % (addr, m.reg('eax')))
        m.set_reg('eax', v)
    e.stub(addr, fn)


answer(0x6ce0d, 7)
answer(0x39e5f, SPELLNAMES)
answer(0x6cb53, PICK)


def spell_cost(m):
    v = ((m.reg('eax') * 0x9E3779B1) & 0xFFFFFFFF) >> 22
    e.flush_logs()
    calls.append('3a0c0 %x %x=%x' % (m.reg('eax'), m.reg('edx'), v))
    m.set_reg('eax', v)


e.stub(0x3a0c0, spell_cost)


def word(rr):
    return rr.choice([0, 0, 1, 2, 5, 0xe, 0xf, 0x10, 0x14, 0x19, 0x63, 0x64, 0xff, 0x7fff, 0x8000, 0xffff,
                      rr.randrange(0x10000)])


def case(n, aim=False):
    del calls[:]
    leakcheck.case(e, d)
    for a, b in SNAP:
        e.write(a, b)
    if d.arena > SNAP_TOP:
        e.write(SNAP_TOP, bytes(d.arena - SNAP_TOP))
    d.arena = SNAP_TOP
    seed = r.getrandbits(32)
    e.write(CASE[0], bytes(fill(seed, CASE[1])))
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
    e.write(PICK, PICKPIC)
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=0x200)
    objs = [player]
    nodes = []
    souls, items = [], []
    # now and then more souls than the walk keeps (3Fh)
    many = r.random() < 0.05
    for k in range(r.randrange(64, 72) if many else r.randrange(0, 9)):
        parent = r.choice(objs) if r.random() < 0.4 and not many else player
        size = r.choice([0x70, 0xc0, 0xc0])
        nodes.append('%x %x' % (objs.index(parent), size))
        o = e.call(0x8dce3, eax=parent, edx=0, ebx=size)
        objs.append(o)
        (souls if many or r.random() < 0.5 else items).append(o)
    writes = []

    def w(a, size, v):
        v &= (1 << (8 * size)) - 1
        writes.append('%x:%d:%x' % (a, size, v))
        e.write(a, v.to_bytes(size, 'little'))

    for i in range(5):
        w(0x12da54 + 4 * i, 4, FONTBASE + i * 0x4000)
    pb = player + 0x47
    w(0x195aa0, 4, player)
    w(0x195be0, 4, pb)
    w(pb + 0x85, 4, r.choice([0, 5, 1000, 100000, r.getrandbits(20), r.getrandbits(32)]))
    for s in range(0x1b):
        w(pb + 0x16f + 4 * s, 4, r.choice(items) if items and r.random() < 0.2 else 0)
    for o in souls:
        w(o, 1, 0x14 if many else r.choice([0x14, 0x14, 0x14, 2, 0x34]))
        # (creature ids in the names' table 1830E6: 0..48h; past it the
        # pointers lead outside what both sides set)
        w(o + 0x1b, 2, r.choice([0, 1, 2, 3, 5, 0xb, r.randrange(0x49)]))
    for o in items:
        w(o, 1, r.choice([2, 0x34, 0x14]))
        b = o + 0x47
        w(b + 0x20, 2, r.choice([3, 3, 0, 1, 2, r.randrange(0x10000)]))
        w(b + 0x2a, 1, r.getrandbits(8))
        w(b + 0x3d, 2, r.choice([0, 1, 10, 100, 500, word(r)]))
        w(b + 0x43, 2, r.choice([0xffff, 0xffff, 0, 3]))
        w(o + 0x8a, 2, r.choice([0x1a, 0, 5, word(r)]))
    for o in objs:
        if o not in souls and o not in items and o != player:
            w(o + 0x8a, 2, r.choice([0x1a, 0, word(r)]))
    # the item being made: one of the items, the stand-in, or none
    choice = r.random()
    if items and choice < 0.6:
        it = r.choice(items)
        w(0x199908, 4, it + 0x47)
        w(0x19990c, 4, it)
    elif choice < 0.85:
        w(0x199908, 4, LOOSE + 0x47)
        w(0x19990c, 4, LOOSE)
        w(LOOSE + 0x47 + 0x20, 2, r.choice([3, 0, 1]))
        w(LOOSE + 0x47 + 0x3d, 2, r.choice([0, 10, 100, 1000, word(r)]))
    else:
        w(0x199908, 4, 0)
        w(0x19990c, 4, r.choice([0, LOOSE]))
    for k in range(4):
        w(0x1aa568 + 4 * k, 4, r.choice(items + [0, LOOSE]) if items else r.choice([0, LOOSE]))
    w(0x1aa57c, 4, r.choice(objs[1:] + [LOOSE]) if len(objs) > 1 else LOOSE)
    # the choices
    for i in range(10):
        side = r.choice([0xff, 0xff, 0, 0, 1, 1, r.getrandbits(8)])
        w(0x190ce4 + i, 1, side)
        w(0x199910 + i, 1, r.choice([0, 0, 0, 1]))
        # (types inside their side's cost table: past it the cost entries
        # are pointers into memory neither side sets alike - low memory)
        w(0x1998e0 + 4 * i, 2, r.choice([r.randrange(0xf), 0, 0xffff]) if side in (0, 0xff) else r.randrange(0xb))
        w(0x1998e2 + 4 * i, 2, r.choice([0xffff, 0, 1, 2, 3, 5, r.randrange(0x20)]))
    for a in range(0x199868, 0x1998cc, 4):
        w(a, 4, r.choice([0xffffffff, 0xffffffff, r.getrandbits(32), 0xff00ff00 | r.randrange(0x10000)]))
    # the soul's spell rows: (side, spell) pairs a spell list may meet
    for a in range(0x1998cc, 0x1998e0, 2):
        w(a, 1, r.choice([0, 1, 2, 0xff]))
        w(a + 1, 1, r.choice([r.randrange(8), 0xff]))
    w(0x190d64, 2, r.choice([0, 1, 5, 9, r.randrange(10), r.randrange(10), 0xffff, word(r)]))
    w(0x190d66, 2, r.choice([r.randrange(0xf), r.randrange(0xb), 0xb, 0xc, word(r)]))
    for i in range(0x40):
        w(0x190fe4 + i, 1, r.choice(SOUL_IDS + [0, 1, 2, 0xb, r.getrandbits(8)]))
    for i in range(0x1e):
        w(0x190cee + i, 1, r.choice([0xff, r.randrange(10), r.getrandbits(8)]))
        w(0x190d02 + i, 1, r.choice([0xff, r.randrange(10), r.getrandbits(8)]))
    w(0x12ac06, 2, r.choice([0, 0x3b, 0x3c, 0x3d, 0x40, 0x50, 0x60, 0x80, 0xc0, r.randrange(200), word(r)]))
    w(0x195ae8, 1, r.choice([0, 0, 4, r.getrandbits(8)]))
    w(0x147964, 1, r.getrandbits(8))
    w(0x190be4, 4, r.choice([0, r.getrandbits(16), r.getrandbits(32)]))
    w(0x195c5c, 1, r.choice([0, 0, 0, 0x41]))
    w(0x190d68, 2, r.choice([1, 2, 0x10003 & 0xffff, word(r)]))
    w(0x195afc, 4, r.choice([PICK, PICK, PICK, 0]))
    w(0x195c44, 4, WORK)
    w(0x195b04, 4, BOOK)
    for k in range(0x80):
        if r.random() < 0.15:
            w(BOOK + k * 0x59 + 0x2f, 1, r.randrange(0x41, 0x5b))
            w(BOOK + k * 0x59 + 0x49, 1, r.choice([r.getrandbits(8), r.randrange(0x30)]))
    w(0x195aa4, 4, r.getrandbits(32))
    w(0x190d63, 1, r.getrandbits(8))
    # the soul found last (57DCA deletes it and what +43h points to even
    # when the walk finds none: not 0, whose +43h is low memory)
    w(0x195b50, 4, r.choice(souls + [LOOSE]))
    w(LOOSE + 0x43, 4, r.choice(objs))
    w(0x1940d8, 1, r.getrandbits(8))
    # the names 39E5F answers
    k = r.choice([0, 1, 3, 6, r.randrange(20)])
    for j in range(k):
        w(SPELLNAMES + 4 * j, 4, TEXTS + 0x20 * j)
        name = bytes(r.randrange(0x41, 0x5b) for _ in range(r.randrange(1, 12)))
        for c, ch in enumerate(name + b'\0'):
            w(TEXTS + 0x20 * j + c, 1, ch)
    w(SPELLNAMES + 4 * k, 4, 0)
    op = r.choice(list(OPS))
    if many and r.random() < 0.7:
        op = 'ntype'
    addr, arg = OPS[op]
    # (types and parameters within the game's tables, as above)
    if op in ('psub', 'nsub'):
        arg = r.choice([0, 1, 2, 3, 5, r.randrange(0x20), r.randrange(0x40), 0xffff, 0xfffe])
        if op == 'nsub' and r.random() < 0.5:
            # a soul's slot (negative type 0): its presets
            slot = e.u16(0x190d64)
            if slot < 10:
                w(0x1998e0 + 4 * slot, 2, 0)
            arg = r.choice([arg, r.randrange(0x40), r.randrange(8)])
            if arg < 0x40 and r.random() < 0.5:
                # a soul with presets, and room for them (soul 29: five,
                # one of type 0Eh)
                w(0x190fe4 + arg, 1, r.choice([29, 29] + SOUL_IDS))
                for i in r.sample(range(10), r.randrange(4, 10)):
                    w(0x190ce4 + i, 1, 0xff)
    elif op == 'ptype':
        arg = r.choice([r.randrange(0xf)] * 6 + [0, 3, 0xb, 0xc])
    elif op == 'ntype':
        arg = 0 if many else r.choice([r.randrange(0xb)] * 6 + [0, 8, 9])
    elif op == 'item':
        arg = r.choice([9, 10, 11, 12, 9, r.randrange(0x20)])
    if aim:
        kind = r.choice(['item', 'work', 'list'])
        if kind == 'item':
            w(0x199908, 4, 0x1ffffc0 + r.randrange(0x40))
        elif kind == 'work':
            w(0x195c44, 4, 0x1ff0000 + r.randrange(0x10000))
        else:
            w(0x1aa57c, 4, 0x1ffffc0 + r.randrange(0x40))
    try:
        e.call(addr, eax=arg, budget=100_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    e.flush_logs()
    dig = [fnv(e.read(0x170000, 0x44000) + e.read(0x147964, 1)), fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(WORK, 0x10000)),
           fnv(e.read(*CASE)), '%x' % d.arena]
    print('imbuttons %d %x | %s | %s | %s %x | %s | %s | %s' % (
        n, seed, ' ; '.join(nodes) or '-', ' '.join(writes), op, arg, ' ; '.join(calls) or '-', result,
        ' '.join(v if isinstance(v, str) else '%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + count // 10):
    case(n, True)
