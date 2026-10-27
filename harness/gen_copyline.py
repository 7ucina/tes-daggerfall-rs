"""Talk's copy to the logbook: 15F1E (the button) and 6B130 (the text
appended to copyfile.dat), with its trim 6B24F (src/logbook.rs
`copy_button`, `copy_append`, `copy_trim`; tests/copyline.rs), on a booted
machine (Z.CFG): gen_copyline.py FALL.EXE GAME_DIR [seed] [count].

Each case: the hard-disk and CD paths [1917E4] / [191834] (the same
directory mostly, now and then apart: the trim loads through the data
path, 6CB53), copyfile.dat planted under the hard disk or not (its
strings, sized round the trim's 8000h), a font's widths (a synthetic
table at FONT, [12DA74], the space's [12DA40] and the spacing
[12DA48]), the copy work buffer [147954] = WORK (filled from the seed)
and the text at WORK + 95000 (words, long runs without a space, the
width's edge at F0h), [1966BB] on or off. A fifth of the cases aim: the
text at the top of memory (the read faults).

Line: copyline n seed | pokes (addr:hex) | file planted (hex or -) |
calls | result | [C0BA8] | digests: the files written (name:len:fnv),
WORK (A0000h bytes), DGROUP (170000..1B6000 but the C runtime's start-up
stack 1B53D8..1B5520).
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 900

WORK, WORKN, FONT = 0x280000, 0xA0000, 0x3F0000
TEXT = WORK + 95000
HD = b'c:\\dagger\\arena2\\'
OTHER = b'd:\\dagger\\arena2\\'
calls = []
e.fatal_box('E', calls)
snap = dos.Snapshot(e, d)


def w32(v):
    return struct.pack('<I', v & 0xFFFFFFFF)


def w16(v):
    return struct.pack('<H', v & 0xFFFF)


def words(r, n):
    out = bytearray()
    while len(out) < n:
        k = r.random()
        if k < 0.1:
            out += bytes(r.randrange(0x21, 0x7F) for _ in range(r.randrange(20, 90)))
        else:
            out += bytes(r.randrange(0x21, 0x7F) for _ in range(r.randrange(1, 12)))
        out += b' ' * r.choice([1, 1, 1, 2, 3])
    return bytes(out[:n])


r = random.Random(seed0)
for n in range(count):
    snap.restore()
    leakcheck.case(e)
    calls.clear()
    seed = r.getrandbits(32)
    aim = r.random() < 0.2
    e.write(WORK, fill(seed, WORKN))
    pokes = []
    same = r.random() < 0.8
    pokes.append((0x1917E4, HD + b'\0'))
    pokes.append((0x191834, (HD if same else OTHER) + b'\0'))
    # the font: widths 0..9 (now and then negative), the space's and the
    # spacing
    widths = b''.join(w16(r.choice([r.randrange(0, 10), r.randrange(0, 10), 0xFFFF, 0x20])) + bytes(2)
                      for _ in range(0x100))
    pokes += [(FONT, widths), (0x12DA74, w32(FONT - 6 + 4 * 0x21)),
              (0x12DA40, w16(r.choice([3, 4, 5, 0, 0x10]))), (0x12DA48, w16(r.choice([0, 1, 1, 2, 0xFFFF])))]
    text = words(r, r.choice([0, 1, r.randrange(2, 60), r.randrange(60, 400), r.randrange(400, 1500)]))
    pokes.append((TEXT, text + b'\0'))
    work = WORK
    if aim:
        # the text runs to the top of memory (its read faults)
        work = emu.MEM_TOP - 95000 - r.randrange(1, 40)
        pokes.append((work + 95000, words(r, emu.MEM_TOP - work - 95000)))
    pokes.append((0x147954, w32(work)))
    pokes.append((0x1966BB, bytes([r.choice([1, 1, 1, 0, 0x80])])))
    for a_, b_ in pokes:
        e.write(a_, b_)
    plant = r.random() < 0.75
    data = b''
    if plant:
        size = r.choice([r.randrange(0, 0x100), r.randrange(0x7E00, 0x8200), 0x8000, 0x8001,
                         r.randrange(0x8000, 0x9000)])
        while len(data) < size:
            data += bytes(r.randrange(0x20, 0x7F) for _ in range(r.randrange(0, 60))) + b'\0'
        data = data[:size]
        d.files[d.key(HD.decode() + 'copyfile.dat')] = bytearray(data)
    e.exited = None
    try:
        e.call(0x15F1E, budget=100_000_000)
        res = 'ok'
    except emu.GameExit as x:
        res = 'exit %d' % x.args[0]
    except emu.Fault:
        res = 'fault'
    files = ' '.join('%s:%x:%08x' % (k, len(v), fnv(bytes(v))) for k, v in sorted(d.files.items())) or '-'
    print('copyline %d %x | %s | %s | %s | %s | %x | %s %08x %08x' % (
        n, seed, ' '.join('%x:%s' % (a_, b_.hex()) for a_, b_ in pokes), data.hex() if plant else '-',
        ','.join(calls) or '-', res, e.u32(0xC0BA8), files,
        fnv(e.read(WORK, WORKN)), fnv(e.read(0x170000, 0x453D8) + e.read(0x1B5520, 0xAE0))))


# quests-4: custom.c's class save 5559C on a stream of its own: the name
# at 195C94 (empty: nothing written), the class block [195BEC] (now and
# then running past the top of memory), the hard-disk path (now and then
# one that won't open), a file of that name planted or not. Line:
# saveclass n seed | pokes | planted | calls | result | [C0BA8] | digests
# as above.
NAMES = [b'', b'', b'MYCLASS.CFG', b'CLASS00.CFG', b'a', b'X' * 8 + b'.' + b'Y' * 3, b'odd name.txt']
r = random.Random(seed0 ^ 0x5559c)
for n in range(count // 4):
    snap.restore()
    leakcheck.case(e)
    calls.clear()
    seed = r.getrandbits(32)
    e.write(WORK, fill(seed, WORKN))
    pokes = []
    hd = r.choice([HD, HD, HD, b'q:\\nowhere\\'])
    pokes.append((0x1917E4, hd + b'\0'))
    name = r.choice(NAMES)
    pokes.append((0x195C94, name + b'\0'))
    block = r.choice([WORK + r.randrange(0x1000), WORK, emu.MEM_TOP - r.randrange(1, 0x4A)])
    pokes.append((0x195BEC, w32(block)))
    for a_, b_ in pokes:
        e.write(a_, b_)
    plant = name != b'' and r.random() < 0.3
    data = bytes(r.randrange(256) for _ in range(r.randrange(0, 0x100))) if plant else b''
    if plant:
        d.files[d.key(HD.decode() + name.decode())] = bytearray(data)
    e.exited = None
    try:
        e.call(0x5559C, budget=10_000_000)
        res = 'ok'
    except emu.GameExit as x:
        res = 'exit %d' % x.args[0]
    except emu.Fault:
        res = 'fault'
    files = ' '.join('%s:%x:%08x' % (k, len(v), fnv(bytes(v))) for k, v in sorted(d.files.items())) or '-'
    print('saveclass %d %x | %s | %s | %s | %s | %x | %s %08x %08x' % (
        n, seed, ' '.join('%x:%s' % (a_, b_.hex()) for a_, b_ in pokes), data.hex() if plant else '-',
        ','.join(calls) or '-', res, e.u32(0xC0BA8), files,
        fnv(e.read(WORK, WORKN)), fnv(e.read(0x170000, 0x453D8) + e.read(0x1B5520, 0xAE0))))
