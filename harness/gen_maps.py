"""maploads.c's region tables on one booted session (tests/maps.rs
replays it line by line): loading a region's location table from the real
MAPS.BSA (1DD39: the old region's bits saved through 1DC12, stubbed; the
counts per kind and dungeon kind; the saved discovery bits 1DAED from a
synthetic MAPSAVE.SAV in the modelled DOS; the location under the player
by XnGine's C2D81, stubbed, and the binary search 8649F), the names
1DF08/1DFA2, and 86560 (is a position inside the current location).

Lines: save REGIONS | (the MAPSAVE.SAV built: region:seed:len,...)
       region R X Z | calls | digests
       names R | calls | digest
       find ID | result
       inside X Z REC | result
       drop | -
A load that reaches the fatal error box prints '| calls | exit' and the
session ends there."""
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
GLOBALS = [(0x196a9c, 4), (0x196a28, 4), (0x196aba, 2), (0x196734, 0x80), (0x196a30, 0x50),
           (0x196a84, 4), (0x196a80, 4), (0x196a7c, 4), (0x1903a4, 0x20), (0x188a40, 0x90)]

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

# a synthetic MAPSAVE.SAV (type 100h): a record for every region, as the
# game's own has (a missing one is the fatal error box), of varied lengths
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


def digests():
    out = ['%08x' % fnv(b''.join(e.read(a, n) for a, n in GLOBALS))]
    out.append('%x %08x' % (d.arena, fnv(e.read(0x1000000, d.arena - 0x1000000))))
    out.append('%08x' % fnv(e.read(WORK, 0x1000)))
    return ' '.join(out)


def table_ids():
    t, n = e.u32(0x196a9c), e.u32(0x196a28)
    if t in (0, 0x97979797) or n > 5000:
        return []
    return [e.u32(t + 0x11 * i) & 0xFFFFF for i in range(n)]




def call(fn, **regs):
    """Run fn; False when the fatal error box ended the game (the
    session, one game, stops there)."""
    global ended
    try:
        e.call(fn, **regs)
        return True
    except emu.GameExit:
        ended = True
        return False


ended = False
print('bsa %x | -' % bsa)
for k in range(count):
    op = r.random()
    if os.environ.get('MAPS_DEBUG'):
        sys.stderr.write('%d %.2f %d\n' % (k, op, len(table_ids())))
    if op < 0.35 or not table_ids():
        # regions with a table (62 and up have none: the lookup falls back
        # to record 0, whose counts run over the globals - last, below)
        reg = r.choice([r.randrange(0, 62), 0, 17, 61])
        x, z = r.getrandbits(25), r.getrandbits(24)
        e.w32(PLAYER + 7, x)
        e.w32(PLAYER + 0xF, z)
        ids = table_ids()
        # C2D81's answer: an id of the table about to be loaded is unknown
        # here, so mostly ids of the current table (often shared), or junk
        answer[0] = r.choice(ids + [0, r.getrandbits(20)]) if ids and r.random() < 0.7 else r.getrandbits(20)
        e.write(WORK, bytes(0x1000))
        calls.clear()
        if not call(0x1dd39, eax=reg):
            print('region %x %x %x %x | %s | exit' % (reg, x, z, answer[0], ' ; '.join(calls)))
            break
        if os.environ.get('MAPS_DEBUG'):
            sys.stderr.write('  reg %x t %x n %d calls %s name %s\n' % (
                reg, e.u32(0x196a9c), e.u32(0x196a28), calls, e.read(0x1903a4, 14)))
        print('region %x %x %x %x | %s | %s' % (reg, x, z, answer[0], ' ; '.join(calls) or '-', digests()))
    elif op < 0.5:
        reg = r.randrange(0, 62)
        e.write(NAMEBUF, bytes(0x10000))
        calls.clear()
        if not call(0x1df08, eax=reg):
            print('names %x | %s | exit' % (reg, ' ; '.join(calls)))
            break
        print('names %x | %s | %08x %08x' % (reg, ' ; '.join(calls) or '-', fnv(e.read(NAMEBUF, 0x10000)),
                                             fnv(b''.join(e.read(a, n) for a, n in GLOBALS))))
    elif op < 0.75:
        ids = table_ids()
        key = r.choice(ids + [r.getrandbits(20), 0, 0xFFFFF] if r.random() < 0.8 else [r.getrandbits(20)])
        print('find %x | %x' % (key, e.call(0x8649f, eax=key)))
    elif op < 0.95:
        t, n = e.u32(0x196a9c), e.u32(0x196a28)
        i = r.randrange(n)
        rec = t + 0x11 * i
        x0, w = e.u32(rec + 4) & 0x1FFFFFF, e.u32(rec + 8)
        z0 = w & 0xFFFFFF
        x = r.choice([x0, x0 - 1, x0 + 1, x0 + (((w << 4) & 0xFFFFFFFF) >> 28 << 12) - 1,
                      x0 + (((w << 4) & 0xFFFFFFFF) >> 28 << 12), r.getrandbits(25)]) & 0xFFFFFFFF
        z = r.choice([z0, z0 - 1, z0 + 1, z0 + ((w >> 28) << 12) - 1, z0 + ((w >> 28) << 12),
                      r.getrandbits(24)]) & 0xFFFFFFFF
        e.w32(0x196a80, rec)
        print('inside %x %x %x | %x' % (x, z, i, e.call(0x86560, eax=x, edx=z)))
    else:
        e.call(0x1dfa2)
        print('drop | %08x' % fnv(e.read(0x196a7c, 4)))

# last: a region without a table (record 0 read as one; its dungeon-kind
# counts overrun the globals, MAPS.BSA's handle among them - the archive
# lookup that follows fails, and the fatal error box ends the game)
for reg in (62, 69) if not ended else ():
    e.w32(PLAYER + 7, 0x123456)
    e.w32(PLAYER + 0xF, 0x234567)
    answer[0] = 0x12345
    e.write(WORK, bytes(0x1000))
    calls.clear()
    if not call(0x1dd39, eax=reg):
        print('region %x %x %x %x | %s | exit' % (reg, 0x123456, 0x234567, answer[0], ' ; '.join(calls)))
        break
    print('region %x %x %x %x | %s | %s' % (reg, 0x123456, 0x234567, answer[0], ' ; '.join(calls) or '-',
                                           digests()))
