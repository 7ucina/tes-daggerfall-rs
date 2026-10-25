"""moninit.c's outfitting on booted object sessions (tests/monster.rs):
health dice 78D28 / 78D83, spells 7909F, a chance item 7921F, equipment
tiers 792C1, the weapon poison 7977F and the dispatcher 78DDD. 4D195 (after
equipment) is stubbed; item making (5E37F...) and the object system run
for real.

Each case restores one booted session (8D8CC started), makes a player and a
creature with the original's 8DCE3, plants a spellbook, sets fields, runs
one op.

Line: case seed | setup | op args | result calls | digests (creature
block, player block, spellbook, heap arena) seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

BOOK = 0x330000
CSIZE, PSIZE = 0x300, 0x200
LIST = 0x340000

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
snap = dos.Snapshot(e, d)
# the book and list area as the session has it: a case fills only its own
# book, and a read past it must not find an earlier case's bigger one
AREA0 = e.read(BOOK, 0x20000)
calls = []
e.record(0x4d195, 'O', calls, regs=('eax',))

for n in range(count):
    snap.restore()
    e.write(BOOK, AREA0)
    seed = r.getrandbits(32)
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=PSIZE)
    cre = e.call(0x8dce3, eax=world, edx=0, ebx=CSIZE)
    pb, cb = player + 0x47, cre + 0x47
    e.write(cb, fill(n * 2, CSIZE - 0x47))
    e.write(pb, fill(n * 2 + 1, PSIZE - 0x47))
    career = r.choice([0, 1, 7, 8, 0xC, 0x12, 0x15, 0x16, 0x17, 0x18] + list(range(0x19, 0x22)) +
                      [0x22, 0x2A, 0x2B, 0x2C, 0x30, 0x34, 0x37, 0x3A, 0x3D, r.randrange(0x2B, 0x3F)])
    level = r.choice([0, 1, 2, 3, 5, 9, 12, 18, 20, 30, r.randrange(256)])
    plevel = r.choice([0, 1, 2, 3, 10, r.randrange(256)])
    own = r.choice([0, 7, 8, 0xC, 0x10, 0x80, 0x8B, 0x8B, 0x90, r.randrange(256)])
    cid = (r.choice([0x12, 0x12, 8, 0x35]) << 16) | r.randrange(1, 0x100)
    nbook = r.choice([0, 3, 40, 256, 256, 256])
    ids = list(range(256))
    r.shuffle(ids)
    ids = ids[:nbook]
    sex = r.choice([0, 1])
    setup = [(cre + 0x1f, 4, cid), (cb + 0x43, 1, career), (cb + 0x81, 1, level), (cb + 0x1fa, 1, own),
             (pb + 0x81, 1, plevel), (pb + 0x40, 2, sex), (pb + 0x43, 1, r.randrange(9)), (0x195be0, 4, pb), (0x195b04, 4, BOOK)]
    for k in range(7):
        setup.append((cb + 0x44 + k, 1, r.choice([0, 0x32, 0x33, 0x50, 0x7F, 0x80, 0xFF, r.randrange(256)])))
    for a, w, v in setup:
        e.write(a, v.to_bytes(w, 'little'))
    e.write(BOOK, fill(n + 900000, max(nbook, 1) * 0x59))
    for i, sid in enumerate(ids):
        e.w8(BOOK + i * 0x59 + 0x49, sid)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    op = '?'
    k = r.random()
    try:
        if k < 0.12:
            dice, base = r.choice([0, 1, 3, 10, -2 & 0xFFFFFFFF]), r.randrange(-50, 300) & 0xFFFFFFFF
            op = 'hp %x %x' % (dice, base)
            res = e.call(0x78d28, eax=dice, edx=base)
        elif k < 0.24:
            die, base, lv = r.choice([0, 1, 4, 8, 12, 30]), r.randrange(0, 100), r.choice([0, 1, 5, 20, 40])
            op = 'chp %x %x %x' % (die, base, lv)
            res = e.call(0x78d83, eax=die, edx=base, ebx=lv)
        elif k < 0.38:
            lst = [r.randrange(256) if r.random() < 0.05 or not ids else r.choice(ids)
                   for _ in range(r.randrange(0, 6))] + [0xFF]
            if 0xFF in lst[:-1]:
                lst = lst[:lst.index(0xFF) + 1]
            e.write(LIST, bytes(lst))
            op = 'spells %s' % bytes(lst).hex()
            res = e.call(0x7909f, eax=cre, edx=LIST)
        elif k < 0.5:
            g, lo, hi = r.choice([(3, 5, 7), (2, 7, 8), (3, 0, 3), (2, 5, 5), (3, 9, 0xE), (2, 0, 0)])
            ex, ch = r.choice([0xFFFFFFFF, 2, 0xFFFFFFFF]), r.choice([0, 1, 50, 75, 100, 101])
            op = 'maybe %x %x %x %x %x' % (g, lo, hi, ex, ch)
            res = e.call(0x7921f, eax=cre, edx=g, ebx=lo, ecx=hi, stack=[ex, ch])
        elif k < 0.62:
            tier = r.choice([0, 1, 2, 3])
            op = 'equip %x' % tier
            res = e.call(0x792c1, eax=cre, edx=cb, ebx=tier)
        elif k < 0.67:
            op = 'poison'
            res = e.call(0x7977f, eax=cre)
        else:
            op = 'outfit'
            res = e.call(0x78ddd, eax=cre)
        res = '%x' % res
    except (emu.Fault, emu.Hang) as x:
        if os.environ.get('MONSTER_DEBUG'):
            sys.stderr.write('%d %s: %s\n' % (n, op, x))
        res = 'fault'
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in ((cb, CSIZE - 0x47), (pb, PSIZE - 0x47),
                                                         (BOOK, max(nbook, 1) * 0x59), (0x1000000, top - 0x1000000)))
    print('%d %x | %s | %s | %s %s | %s %x' % (
        n, seed, ' '.join('%x:%d:%x' % (a, w, v) for a, w, v in setup) + ' book:' + bytes(ids).hex(),
        op, res, ' ; '.join(calls) or '-', ds, e.u32(emu.RAND_SEED)))
