"""moninit.c's creature creation 78566 with the animation-slot finder
63003, the chance scroll 79867 and the treasure tables 5FA0E, on one
booted object session (tests/creature.rs): the disk tables list
MONSTER.BSA and CLASS00..18.CFG, MONSTER.BSA is open with its handle at
195AC8, then a snapshot is restored before each case.

Also monster.c's spawn 63495 (78566's stale class word, read on entry,
is logged with the op). Stubbed and recorded: placement 77960, textures 135D00 (answers 0 a scripted number of
times, then a planted record) and 135E39, extra pictures CDC99, the
animation state 62700, the treasure extra 614FB (45A1D runs for real), 4D195 (after
equipment), magic items 60430, artifacts 6077F, books 5F75B, the error box
50069. Everything else runs for real: the object system, heap, archive,
disk, item maker, outfitting.

Line: case seed | setup | op args | result calls | digests seed"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
BOOK, TEX, MSG = 0x330000, 0x370000, 0x372000
CSIZE, PSIZE = 0x300, 0x200
STALE = emu.STACK_TOP - 0x24     # 78566's [ebp-1Ch] when called directly

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
for a, v in ((0x1A49FC, DIRS_AREA), (0x1A49F8, DIRS_AREA), (0x1A49F4, FILES_AREA), (0x1A4A00, FILES_AREA),
             (0x1A4A08, 0)):
    e.w32(a, v)
FILES = ['MONSTER.BSA'] + ['CLASS%02d.CFG' % i for i in range(19)]
for f in FILES:
    e.write(NAME, f.encode() + b'\0')
    e.call(0x6D491, eax=NAME)
e.write(NAME, b'dummy\0')
e.call(0x6D430, eax=NAME)
e.write(NAME, b'MONSTER.BSA\0')
bsa = e.call(0x12e04, eax=NAME, edx=0, ebx=0)
e.w32(0x195AC8, bsa)
e.w32(0x195C44, MSG)
snap = dos.Snapshot(e, d)

calls = []
waits = [0]


def texture():
    if waits[0] > 0:
        waits[0] -= 1
        return 0
    return TEX


e.record(0x135d00, 'T', calls, regs=('eax', 'edx', 'ebx'), ret=texture)
e.record(0x135e39, 'W', calls, regs=())
e.record(0xcdc99, 'X', calls, regs=('eax',))
e.record(0x62700, 'A', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x614fb, 'E', calls, regs=('eax',))
e.record(0x4d195, 'O', calls, regs=('eax',))
e.record(0x60430, 'M', calls, regs=('eax', 'edx'))
e.record(0x6077f, 'R', calls, regs=('eax', 'edx'))
e.record(0x5f75b, 'B', calls, regs=('eax', 'edx'))
e.fatal_box('Err', calls)
places = [1]
e.record(0x77960, 'P', calls, regs=('eax', 'edx', 'ebx'), ret=lambda: places[0])
stale = [0]


def enter_create(m):
    # 78566's class word [ebp-1Ch]: below the return address and saved EBP
    stale[0] = m.u32(m.reg('esp') - 0x20)
    return emu.PASS


e.stub(0x78566, enter_create)

MONSTERS = list(range(0x2B)) + [0x62, 0x63]
def case(n, r, aim=False):
    snap.restore()
    # the case's own buffers lie outside the snapshot: the texture record
    # and the message buffer (find's "not found" text)
    e.write(TEX, bytes(0x100))
    e.write(MSG, bytes(0x100))
    seed = r.getrandbits(32)
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=PSIZE)
    cre = e.call(0x8dce3, eax=world, edx=0, ebx=CSIZE)
    pb, cb = player + 0x47, cre + 0x47
    e.write(cb, fill(n * 2, CSIZE - 0x47))
    e.write(pb, fill(n * 2 + 1, PSIZE - 0x47))
    nbook = r.choice([0, 40, 256, 256])
    ids = list(range(256))
    r.shuffle(ids)
    ids = ids[:nbook]
    setup = [(cre + 0x1f, 4, (0x12 << 16) | r.randrange(1, 0x100)), (pb + 0x81, 1, r.choice([1, 2, 5, 9, 15, 30])),
             (pb + 0x40, 2, r.choice([0, 1])), (0x195be0, 4, pb), (0x195aa4, 4, player), (0x195b04, 4, BOOK),
             (0x196293, 1, r.choice([0, 0, 1, 2])), (TEX + 0xC, 4, TEX + 0x20),
             (TEX + 0x36, 2, r.randrange(0x10000)), (STALE, 4, r.choice([0, 3, 0x11, 0x12, 18, r.randrange(19)])),
             (player + 0x43, 4, world)]
    # some animation slots hold records (released unless a kind-12h
    # creature in the world marks them), some creatures mark slots: ops
    # the test replays in order (a:SIZE:SLOT heap block, o:SLOT creature)
    pre = []
    for _ in range(r.choice([0, 0, 2, 5])):
        slot, size = r.randrange(0, 12), r.choice([0x20, 0x100])
        blk = e.call(0xa00af, eax=size, edx=0x175934, ebx=1)
        e.w32(0x190704 + 4 * slot, blk)
        pre.append('a:%x:%x' % (size, slot))
    for _ in range(r.choice([0, 1, 3])):
        slot = r.randrange(0, 12)
        o = e.call(0x8dce3, eax=world, edx=0, ebx=0x100)
        e.w8(o, 0x12)
        e.w8(o + 0x92, slot)
        pre.append('o:%x' % slot)
    for a, w, v in setup:
        e.write(a, v.to_bytes(w, 'little'))
    # the whole book area, as the test's restored session has it: the
    # unbounded spell search runs past a short book into what follows
    e.write(BOOK, bytes(256 * 0x59))
    e.write(BOOK, fill(n + 900000, max(nbook, 1) * 0x59))
    for i, sid in enumerate(ids):
        e.w8(BOOK + i * 0x59 + 0x49, sid)
    e.w32(emu.RAND_SEED, seed)
    calls.clear()
    waits[0] = r.choice([0, 0, 0, 1, 3])
    places[0] = r.choice([1, 1, 1, 0])
    stale[0] = 0
    k = r.random()
    if aim:
        # 797E2's cases: the struck creature's +40h word (bit 1000h: not
        # turned) and health, the weapon (the player object) worn back
        flags = r.choice([0, 0x1000, 0x1001, 0xEFFF, r.randrange(0x10000)])
        health = r.choice([0, 1, 5, 0x50, 0x7FFF, 0x8000, r.randrange(0x10000)])
        cond = r.choice([0, 1, 0x50, 0x7FFF, 0xFFFF])
        for a, w, v in ((cb + 0x40, 2, flags), (cb + 0x7E, 2, health), (pb + 0x2C, 2, cond)):
            e.write(a, v.to_bytes(w, 'little'))
            setup.append((a, w, v))
        if flags & 0x1000 == 0 and r.random() < 0.4:
            # a probe run learns the health 78566 will give, then the case
            # starts with that health (no change: 60270 isn't called) and
            # the weapon at condition 0 (where a wear of 0 would break it)
            probe = dos.Snapshot(e, d)
            keep = (waits[0], places[0], e.u32(emu.RAND_SEED))
            try:
                e.call(0x797e2, eax=player, edx=cre)
                new = e.u16(cb + 0x7E)
            except (emu.GameExit, emu.Fault, emu.Hang):
                new = health
            probe.restore()
            waits[0], places[0] = keep[0], keep[1]
            e.w32(emu.RAND_SEED, keep[2])
            calls.clear()
            for a, w, v in ((cb + 0x7E, 2, new), (pb + 0x2C, 2, 0)):
                e.write(a, v.to_bytes(w, 'little'))
                setup.append((a, w, v))
    try:
        if aim:
            op = 'turn %x' % waits[0]
            res = e.call(0x797e2, eax=player, edx=cre)
        elif k < 0.12:
            kind = r.choice(MONSTERS + list(range(0x2B, 0x3E)) + [0x80, 0x85, 0x92, 0x93])
            op = 'spawn %x %x %x' % (kind, waits[0], places[0])
            res = e.call(0x63495, eax=kind)
        elif k < 0.7:
            kind = r.choice(MONSTERS * 2 + list(range(0x2B, 0x40)) + list(range(0x80, 0x98)) + [0x93, 0x92])
            op = 'create %x %x' % (kind, waits[0])
            res = e.call(0x78566, eax=cre, edx=kind)
        elif k < 0.85:
            table, lv, sex = r.randrange(21), r.choice([1, 2, 5, 9, 15, 30]), r.choice([0, 1])
            op = 'treasure %x %x %x' % (table, lv, sex)
            res = e.call(0x5fa0e, eax=table, edx=cre, ebx=lv, ecx=sex)
        elif k < 0.93:
            op = 'slot'
            res = e.call(0x63003)
        else:
            own = r.choice([0, 7, 0x12, 0x2a, 0x80, 0x8b, 0x92, r.randrange(256)])
            op = 'scroll %x' % own
            res = e.call(0x79867, eax=cre, edx=own)
        res = '%x' % res
    except emu.GameExit:
        res = 'exit'  # the fatal error box 50069 ended the game
    except (emu.Fault, emu.Hang) as x:
        if os.environ.get('CREATURE_DEBUG'):
            sys.stderr.write('%d %s: %s\n' % (n, op, x))
        res = 'fault'
    if op.startswith('spawn'):
        op += ' %x' % stale[0]
    top = d.arena
    ds = ' '.join('%08x' % fnv(e.read(a, s)) for a, s in (
        (cre, CSIZE), (pb, PSIZE - 0x47), (0x190704, 0x200), (0x190fe4, 0x80), (0x1903a4, 0x40),
        (0x188a40, 0x90), (MSG, 0x80), (0x1000000, top - 0x1000000)))
    print('%d %x | %s | %s | %s %s | %s %x' % (
        n, seed, ' '.join(pre + ['%x:%d:%x' % (a, w, v) for a, w, v in setup]) + ' book:' + bytes(ids).hex(),
        op, res, ' ; '.join(calls) or '-', ds, e.u32(emu.RAND_SEED)))


for n in range(count):
    case(n, r)
# Aim block 1 (its own stream): 797E2, a 1Ah/6 weapon turning what it
# strikes, called directly (the weapon is the player object)
rr = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + (int(sys.argv[5]) if len(sys.argv) > 5 else 300)):
    case(n, rr, aim=True)
