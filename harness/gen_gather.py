"""The logbook's entries gathered, 6ABA8 with the copy page's 6AD60
(src/logbook.rs `gather`, tests/gather.rs), on a booted machine (Z.CFG):
gen_gather.py FALL.EXE GAME_DIR [seed] [count].

Each case: the player's 32 quest slots (the block +47h's words: a running
quest's number, one no longer running, or 0), each slot's ten message
words (+40h + 14h each: ids from the quest's QRC, others, 0), the list
dwords (+2C0h) and places (+7C0h) filled; the running quests (kind 0Eh
children of [195A00]) named after real QRCs (+4 0: the name at +6) or
numbered; TEXT.RSC open in [195D78]; the work buffer [195C44]; the copy page [1A3FA4] up in some
cases, with copyfile.dat planted under the data path [1917E4] (its strings) or not. 4A748 runs for real
on the QRCs; the quest symbols 2CE9E answer "Tom" at QSTR, the building's
keeper 342E3 0, the fatal box recorded.

Line: gather n seed file | pokes (addr:hex, after the fills of WORK
(seed), the player (seed + 1) and the quest root (seed + 2)) | calls |
result | [1A3FA8] | digests: the entries (88C0h bytes), the player (900h),
QSTR, DGROUP (170000..1B6000 but the C runtime's start-up stack 1B53D8..1B5520,
residue the two sides leave differently).
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
bound.text(e)   # 3D412's endless scan and the expander's frame buffer (text.rs)
seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

WORK, PLAYER, QROOT, QSTR, NAME = 0x280000, 0x3A0000, 0x3B0000, 0x3F0200, 0x3F0000
BLOCK = PLAYER + 0x47
WORKN = 0x4E20 + 0x88C0
QRCS = sorted(f[:-4].encode() for f in os.listdir(ARENA2) if f.upper().endswith('.QRC') and len(f) == 12)


def qrc_ids(name):
    b = dos.host_bytes(os.path.join(ARENA2, name.decode() + '.QRC'))
    n = struct.unpack_from('<h', b, 0)[0] // 6
    return [struct.unpack_from('<H', b, 2 + 6 * k)[0] for k in range(max(n, 0))]


calls = []


def symbol(m):
    calls.append('Q %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx')))
    m.set_reg('eax', QSTR)


def keeper(m):
    calls.append('B %x' % m.reg('eax'))
    m.set_reg('eax', 0)


e.stub(0x2CE9E, symbol)
e.stub(0x342E3, keeper)
e.fatal_box('E', calls)
# the data paths (empty at boot: no data file opens); copyfile.dat under
# the first
HD = b'c:\\dagger\\arena2\\'
e.write(0x1917E4, HD + b'\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
snap = dos.Snapshot(e, d)
CF = d.key(HD.decode() + 'copyfile.dat')


def w16(v):
    return struct.pack('<H', v & 0xFFFF)


def w32(v):
    return struct.pack('<I', v & 0xFFFFFFFF)


r = random.Random(seed0)
for n in range(count):
    snap.restore()
    leakcheck.case(e)
    calls.clear()
    seed = r.getrandbits(32)
    e.write(WORK, fill(seed, WORKN))
    e.write(PLAYER, fill(seed + 1, 0x900))
    e.write(QROOT, fill(seed + 2, 0x800))
    e.write(QSTR, b'Tom\0')
    # TEXT.RSC open in [195D78] (a message's %oth and %n read it, 4A6B5)
    e.write(NAME, b'ARENA2\\TEXT.RSC\0')
    e.w32(0x195D78, e.call(0x9dc59, stack=[NAME, 0x200, 0]))
    e.w32(0x195C44, WORK)
    e.w32(0x1959B0, PLAYER)
    e.w32(0x195A00, QROOT)
    pokes = [(0x1A3FA8, w32(r.choice([0, 0, 5, r.getrandbits(32)])))]
    # the running quests: up to four, named after QRCs or numbered
    quests = []
    nxt = 0
    for k in range(r.choice([0, 1, 2, 3, 4])):
        q = QROOT + 0x100 * (k + 1)
        num = r.choice([1, 2, 3, 0x80, 0xFF80, r.randrange(1, 0x100)])
        named = r.random() < 0.8
        name = r.choice(QRCS) if named else b'ZZZZZZZZ'
        pokes += [(q, b'\x0e' if r.random() < 0.9 else b'\x0d'), (q + 0x37, w32(nxt)),
                  (q + 0x47, w16(num) + bytes(2) + w16(0 if named else r.choice([0, 7, 0x100])) + name)]
        quests.append((num, name))
        nxt = q
    pokes += [(QROOT + 0x3F, w32(nxt))]
    # the slots (running numbers mostly, some ended, some empty) and
    # their ten message words each: one poke over the block's 2C0h bytes
    words = bytearray(0x2C0)
    for i in range(32):
        k = r.random()
        if quests and k < 0.25:
            num, name = r.choice(quests)
        elif k < 0.35:
            num = r.choice([0x7F, 0x55, r.randrange(1, 0x10000)])
            name = None
        else:
            num, name = 0, None
        words[2 * i:2 * i + 2] = w16(num)
        ids = qrc_ids(name) if name and name in QRCS else []
        for j in range(10):
            w = r.choice([0, 0] + ids * 2 + [r.randrange(0x10000)]) if r.random() < 0.6 else 0
            words[0x40 + 0x14 * i + 2 * j:0x42 + 0x14 * i + 2 * j] = w16(w)
    pokes.append((BLOCK, bytes(words)))
    copy = r.random() < 0.2
    pokes.append((0x1A3FA4, w32(r.choice([1, 0x100]) if copy else 0)))
    for a_, b_ in pokes:
        e.write(a_, b_)
    plant = copy and r.random() < 0.7
    data = b''
    if plant:
        lines = [bytes(r.randrange(0x20, 0x7F) for _ in range(r.randrange(1, 30))) for _ in range(r.randrange(0, 12))]
        data = b''.join(x + b'\0' for x in lines) + b'\0' * r.choice([0, 1, 2])
        d.files[CF] = bytearray(data)
    e.exited = None
    try:
        e.call(0x6ABA8, budget=200_000_000)
        res = 'ok'
    except emu.Bound:
        res = 'bound'
    except emu.GameExit as x:
        res = 'exit %d' % x.args[0]
    except emu.Fault:
        res = 'fault'
        if os.environ.get('GATHER_DEBUG'):
            print('fault', n, getattr(e, 'fault', ''), file=sys.stderr)
    print('gather %d %x %s | %s | %s | %s | %x | %08x %08x %08x %08x' % (
        n, seed, data.hex() if plant else '-', ' '.join('%x:%s' % (a_, b_.hex()) for a_, b_ in pokes),
        ','.join(calls) or '-', res, e.u32(0x1A3FA8),
        fnv(e.read(WORK + 0x4E20, 0x88C0)), fnv(e.read(PLAYER, 0x900)), fnv(e.read(QSTR, 0x10)),
        fnv(e.read(0x170000, 0x453D8) + e.read(0x1B5520, 0xAE0))))
