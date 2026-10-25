"""A location's area read from MAPS.BSA (maploads.c 1DFCD and its users
1E0C6, 1E1F1, 1E34D, 1E3D3, 1E502; maplogic.c 86397, 8795D, 87D71, 87E68,
87F76) on one booted session like gen_maps.py's (tests/area.rs replays it
line by line): region tables loaded by the real 1DD39 (1DC12 and C2D81
stubbed as there), then areas read into the current area 196A88 or
another, freed, and picked by kind, by building flag and at random.

Lines: save REGIONS | (the MAPSAVE.SAV built: region:seed:len,...)
       bsa H | -
       region R X Z ID | calls | digests      (as gen_maps.py)
       town A N | calls | digests             (1E3D3)
       dungeon A N | calls | digests          (1E0C6)
       byid A ID BOX | calls | digests        (1E1F1; BOX: [1962AA] set)
       dkind A K N | calls | digests          (1E34D)
       lkind A K N | calls | digests          (1E502)
       free A | - | digests                   (86397)
       offers SEED K SUB | result             (8795D on 4 bytes from SEED)
       offering A K SUB | calls | digests     (87D71)
       random A | calls | digests             (87E68)
       load A MODE KIND RETRY W | calls | digests (87F76; W: the world's +1Bh)
A call that reaches the fatal error box prints 'exit' for the digests and
the session ends there."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA, PLAYER, WORK, NAMEBUF = (
    0x3F0000, 0x360000, 0x368000, 0x330000, 0x340000, 0x350000)
OTHER, WORLD, FLAGS = 0x3A0000, 0x3B0000, 0x3C0000
CURRENT = 0x196a88
GLOBALS = [(0x196a9c, 4), (0x196a28, 4), (0x196aba, 2), (0x196734, 0x80), (0x196a30, 0x50),
           (0x196a84, 4), (0x196a80, 4), (0x196a7c, 4), (0x1903a4, 0x20), (0x188a40, 0x90),
           (CURRENT, 0x14), (0x19688c, 0x19c), (0x196ab0, 10), (0x19676c, 0x80), (OTHER, 0x14)]

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
e.w32(0x1A49FC, DIRS_AREA)
e.w32(0x1A49F8, DIRS_AREA)
e.w32(0x1A49F4, FILES_AREA)
e.w32(0x1A4A00, FILES_AREA)
e.w32(0x1A4A08, 0)
for fn, s in ((0x6D491, 'MAPS.BSA'), (0x6D430, 'dummy')):
    e.write(NAME, s.encode() + b'\0')
    e.call(fn, eax=NAME)
e.write(0x1a5b88, b'MAPSAVE.SAV\0')
e.w32(0x195c44, WORK)
e.w32(0x147954, NAMEBUF)
e.w32(0x195aa4, PLAYER)
e.w32(0x195ac4, WORLD)

saved = []
for reg in range(0, 70):
    saved.append((reg, r.getrandbits(32), r.choice([0, 1, 50, r.randrange(0, 0x400)])))
body = b''.join(bytes(fill(seed, n)) for _, seed, n in saved)
dirb = b''.join(('MAPSAVE.%03d' % reg).encode().ljust(14, b'\0') + struct.pack('<I', n)
                for reg, _, n in saved)
d.files['DAGGER\\ARENA2\\MAPSAVE.SAV'] = bytearray(struct.pack('<HH', len(saved), 0x100) + body + dirb)
print('save', ','.join('%x:%x:%x' % s for s in saved) or '-', '| -')

calls = []
answer = [0]
e.fatal_box('E', calls)
e.record(0x1dc12, 'S', calls, regs=('eax',))
e.record(0xc2d81, 'C', calls, regs=('eax', 'edx'), ret=lambda: answer[0])

e.write(NAME, b'MAPS.BSA\0')
bsa = e.call(0x12e04, eax=NAME, edx=0, ebx=0)
e.w32(0x196aac, bsa)
print('bsa %x | -' % bsa)


def digests():
    out = ['%08x' % fnv(b''.join(e.read(a, n) for a, n in GLOBALS))]
    out.append('%x %08x' % (d.arena, fnv(e.read(0x1000000, d.arena - 0x1000000))))
    out.append('%08x %04x' % (fnv(e.read(WORK, 0x2000)), e.u16(WORLD + 0x1b)))
    return ' '.join(out)


def table():
    t, n = e.u32(0x196a9c), e.u32(0x196a28)
    if t in (0, 0x97979797) or n > 5000:
        return t, 0
    return t, n


def run(head, fn, budget=50_000_000, **regs):
    """Run fn and print the line; False when the session ends (the fatal
    error box ended the game, or a pick that never ends)."""
    calls.clear()
    try:
        e.call(fn, budget=budget, **regs)
    except emu.GameExit:
        print('%s | %s | exit' % (head, ' ; '.join(calls) or '-'))
        return False
    except (emu.Hang, emu.Fault) as x:
        print('%s | %s | %s' % (head, ' ; '.join(calls) or '-', 'hang' if isinstance(x, emu.Hang) else 'fault'))
        return False
    print('%s | %s | %s' % (head, ' ; '.join(calls) or '-', digests()))
    return True


def area():
    return r.choice([CURRENT, CURRENT, OTHER])


def region():
    reg = r.choice([r.randrange(0, 62), 17, 23, 44])
    x, z = r.getrandbits(25), r.getrandbits(24)
    e.w32(PLAYER + 7, x)
    e.w32(PLAYER + 0xF, z)
    t, n = table()
    answer[0] = r.choice([e.u32(t + 0x11 * r.randrange(n)) & 0xFFFFF, 0]) if n else r.getrandbits(20)
    e.write(WORK, bytes(0x2000))
    e.w8(0x196268, reg)
    return run('region %x %x %x %x' % (reg, x, z, answer[0]), 0x1dd39, eax=reg)


def dungeon_ids():
    # the MAPDITEM list 1E0C6/1E1F1 left in the work buffer
    n = e.u32(0x196a84)
    return [e.u32(WORK + 8 * i + 4) for i in range(min(n, 0x200))]


alive = region()
seen_ids = []
for k in range(count):
    if not alive:
        break
    t, n = table()
    op = r.random()
    if op < 0.1 or n == 0:
        alive = region()
        seen_ids = []
    elif op < 0.24:
        a = area()
        i = r.randrange(n)
        alive = run('town %x %x' % (a, i), 0x1e3d3, eax=a, edx=i)
    elif op < 0.34:
        dn = e.u32(0x196a84)
        if dn == 0:
            continue
        a = area()
        i = r.randrange(dn)
        alive = run('dungeon %x %x' % (a, i), 0x1e0c6, eax=a, edx=i)
        seen_ids = dungeon_ids()
    elif op < 0.42:
        if not seen_ids or e.u32(0x196a84) == 0:
            continue
        a = area()
        i = r.choice(seen_ids)
        alive = run('byid %x %x 0' % (a, i), 0x1e1f1, eax=a, edx=i)
    elif op < 0.5:
        a = area()
        kinds = [e.u8(t + 0x11 * j + 0xC) for j in range(n)]
        kk = r.choice(kinds + [r.randrange(0x13), 0xFF])
        nn = r.choice([0, 0, 1, r.randrange(4), kinds.count(kk), kinds.count(kk) - 1 if kinds.count(kk) else 0])
        alive = run('dkind %x %x %x' % (a, kk, nn), 0x1e34d, eax=a, edx=kk, ebx=nn)
    elif op < 0.58:
        a = area()
        kinds = [(e.u32(t + 0x11 * j + 4) << 2 & 0xFFFFFFFF) >> 27 for j in range(n)]
        kk = r.choice(kinds + [r.randrange(32)])
        c = kinds.count(kk)
        nn = r.choice([0, 0, r.randrange(max(c, 1)), c, max(c - 1, 0)])
        alive = run('lkind %x %x %x' % (a, kk, nn), 0x1e502, eax=a, edx=kk, ebx=nn)
    elif op < 0.68:
        a = area()
        calls.clear()
        e.call(0x86397, eax=a)
        print('free %x | - | %s' % (a, digests()))
    elif op < 0.78:
        seed = r.getrandbits(32)
        e.write(FLAGS, bytes(fill(seed, 4)))
        kk = r.choice(list(range(0x29)) + [0xD, 0xE] * 6 + [r.getrandbits(32)])
        sub = r.choice(list(range(-2, 0x25)) + [r.getrandbits(32)])
        res = e.call(0x8795d, eax=FLAGS, edx=kk, ebx=sub)
        print('offers %x %x %x | %x' % (seed, kk, sub & 0xFFFFFFFF, res & 0xFF))
    elif op < 0.84:
        a = area()
        kk = r.choice([0, 1, 3, 5, 6, 7, 8, 0xA, 0xB, 0xC, 0xD, 0xE, 0xF, 0x19, 0x24, 0x25, 0x26, 0x27, 2])
        sub = r.choice([-1, r.randrange(8), 0x15, 0x16, 0x18, 0x1A, 0x1B, 0x1D, 0x21, 0x23, 9])
        alive = run('offering %x %x %x' % (a, kk, sub & 0xFFFFFFFF), 0x87d71, eax=a, edx=kk, ebx=sub)
    elif op < 0.88:
        a = area()
        alive = run('random %x' % a, 0x87e68, eax=a)
    else:
        a = area()
        mode = r.choice([0, 0, 1, 1, 2])
        kind = r.choice([-1, 1, r.randrange(0x15), r.randrange(0x13), 0x11, 0x14, 0])
        retry = r.choice([0, 1, 1, 2]) if mode < 2 else r.choice([0, 2])
        w = r.getrandbits(16)
        o = e.u32(a + 0xC)
        if r.random() < 0.3 and o not in (0, 0x97979797):
            w = e.u16(o + 0x1b)
        if retry == 0:
            w = r.randrange(n)
        e.w16(WORLD + 0x1b, w)
        alive = run('load %x %x %x %x %x' % (a, mode, kind & 0xFFFFFFFF, retry, w), 0x87f76,
                    budget=20_000_000, eax=a, edx=mode, ebx=kind, ecx=retry)

# aim block 1 (its own stream, so every line above is unchanged): talk.c's
# 17DE3, whether a town offering topic place P is known - 87D71 into its
# stack-local area (kind [179CC8 + 2P], sub [179C8E + 2P]); found, the
# town's name into 19572C (strcpy, 20h noted) and the area let go (86397).
# Lines: known P SEED | calls | result, the name's digest, digests
# (19572C filled from SEED first)
r1 = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for reg in (17, 23, 44, 5):
    if not alive:
        break
    e.w32(PLAYER + 7, r1.getrandbits(25))
    e.w32(PLAYER + 0xF, r1.getrandbits(24))
    answer[0] = 0
    e.write(WORK, bytes(0x2000))
    e.w8(0x196268, reg)
    alive = run('region %x %x %x %x' % (reg, e.u32(PLAYER + 7), e.u32(PLAYER + 0xF), 0), 0x1dd39, eax=reg)
    for place in list(range(0x1D)) + [r1.randrange(0x1D) for _ in range(6)]:
        if not alive:
            break
        seed = r1.getrandbits(32)
        e.write(0x19572c, bytes(fill(seed, 0x20)))
        calls.clear()
        try:
            res = e.call(0x17de3, eax=place)
        except emu.GameExit:
            print('known %x %x | %s | exit' % (place, seed, ' ; '.join(calls) or '-'))
            alive = False
            break
        print('known %x %x | %s | %x %08x %s' % (place, seed, ' ; '.join(calls) or '-', res,
                                             fnv(e.read(0x19572c, 0x20)), digests()))

# last: a dungeon id not in the list, with an error already being
# reported (the box returns: the entry past the list is read), then not
if alive and e.u32(0x196a84):
    e.call(0x86397, eax=OTHER)
    print('free %x | - | %s' % (OTHER, digests()))
    e.w8(0x1962aa, 1)
    alive = run('byid %x %x 1' % (OTHER, 0xFFFF0001), 0x1e1f1, eax=OTHER, edx=0xFFFF0001)
    e.w8(0x1962aa, 0)
if alive:
    run('byid %x %x 0' % (OTHER, 0xFFFF0002), 0x1e1f1, eax=OTHER, edx=0xFFFF0002)

# last of all, after the session's end: 1E1F1 with the work buffer
# [195C44] off memory. The original faults at the list's read (or the
# first id it looks at); the port's guarded reads give 0 there and would
# run on to the 'not in the list' box - Machine::fatal_box's latch
# guard keeps that box from ending the game.
for reg, did in ((17, 0x12345), (23, 0xFFFF0003), (44, 7)):
    e.w8(0x196268, reg)
    e.w32(0x195c44, 0x7FFFF000)
    calls.clear()
    try:
        e.call(0x1e1f1, eax=OTHER, edx=did)
        res = 'ok'
    except emu.GameExit:
        res = 'exit'
    except emu.Hang:
        res = 'hang'
    except emu.Fault:
        # the state up to the faulting access is compared too
        res = 'fault ' + digests()
    print('wild %x %x %x | %s | %s' % (OTHER, did, reg, ' ; '.join(calls) or '-', res))
