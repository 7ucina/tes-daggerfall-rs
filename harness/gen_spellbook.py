"""pickbook.c / runspell.c: casting from the spellbook (src/spellbook.rs,
tests/spellbook.rs): the book's frame 4193C, the cost percentage 42380
and readying a spell 5AE5F.

Each case restores one booted object session and builds with the
original's 8DCE3 a player (its block from fill, then the spell points,
the silence bit, the 27 item slots and the enchantment record at +173h
set) and up to six spell objects (records with real effect types, ids,
targets, names perhaps marked '$' after their end) listed at 190DE4,
then calls one routine. The book's screen and input (417C8 open, 144FB4,
7CA1F, 12DB50, 7D53F the pick list, 41E7D, the buttons 37856 and
39993 of 17B6D0; the others and 41D27 close run, with the message box
3F09F, the mouse 12B136 (it lets go), 926AD and 3B1F3 stubbed and the
keyboard interrupt 41D27 waits on modelled), the message line 7CBA1, the sound 69938, the
werebeast's change 67027, the quest event 4BC43, casting 5ABE6 and the
fatal box are stubbed and recorded; spell costs, skills, objects and the
C library run for real.

Line: case op seed | open choice current mode key buttons busy x y | flags4
silence points max free minutes creatures quiet level | slots | enchant |
spells (id target name-mark ; ...) | out eax | calls | digests: DGROUP, the
heap arena, its top, the screen, the list items"""
import os
import random
import struct
import sys

from unicorn import UC_HOOK_CODE

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

DG = (0x170000, 0x1B4000 - 0x170000)
SCREEN = (0x3B0000, 0xFA00)
SAVED = (0x3C0000, 0xFA00)
ITEMS = (0x3A0000, 0x400)
PIC = 0x3A8000
NAMES = 0x182686
TABLE = 0x17b6d0


PART = globals().get('PART', 'book')


def main():
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    e.call(0x8d8cc)
    types = [t for t in range(0x33) if e.u32(NAMES + 4 * t) and 1 <= e.u8(0x17b202 + t) <= 7]
    rects = [struct.unpack('<hhhhI', e.read(TABLE + 12 * i, 12)) for i in range(9)]
    snap = dos.Snapshot(e, d)
    calls = []
    answer = {'open': 0, 'choice': 0}
    e.record(0x417c8, 'O', calls, regs=('eax',), ret=lambda: answer['open'])
    e.record(0x144fb4, 'G', calls, regs=(), pop=4)
    e.record(0x7ca1f, 'T', calls, regs=('eax', 'edx', 'ebx', 'ecx'), pop=4)
    e.record(0x12db50, 'F', calls, regs=('eax',))
    e.record(0x7d53f, 'Q', calls, regs=('eax',), ret=lambda: answer['choice'])
    e.record(0x41e7d, 'S', calls, regs=('eax',))
    e.record(0x69938, 'D', calls, regs=('eax', 'edx', 'ebx'))
    # the buttons 37856 (name entry) and 39993 (icon) stay stubs; the
    # others (spellbook::press), the close 41D27 and their callees run
    for x in rects:
        if x[4] in (0x37856, 0x39993):
            e.record(x[4], 'B %x' % x[4], calls, regs=())
    e.record(0x3f09f, 'X', calls, regs=('eax', 'edx'))
    # back to the inventory: the item window (926AD) runs for real; its
    # drawing
    e.record(0x92349, '92349', calls, regs=())
    e.record(0x3b1f3, 'U', calls, regs=('eax',))

    def mouse(m):
        calls.append('M')
        m.w8(0x12ac00, 0)
    e.stub(0x12b136, mouse)

    def release(uc, addr, size, data):
        e.w8(0x142309, 0)
    e.uc.hook_add(UC_HOOK_CODE, release, begin=0x41d4f, end=0x41d4f)
    e.record(0x7cba1, 'Y', calls, regs=('eax',))
    # the werebeast's change 67027 runs for real; its callees:
    e.record(0x3ec2a, 'N', calls, regs=('eax', 'edx'))
    e.record(0x58e15, 'P', calls, regs=('eax', 'edx'))
    e.record(0x728d2, 'H', calls, regs=())
    e.record(0x4bc43, 'V', calls, regs=('eax', 'edx'))
    e.record(0x5abe6, 'K', calls, regs=('eax', 'edx', 'ebx'))
    e.fatal_box('E', calls)
    if PART == 'input':
        inputs(e, d, snap, calls, types, int(sys.argv[3]) if len(sys.argv) > 3 else 1, count)
        return
    for n in range(count):
        snap.restore()
        op = r.choice(['frame'] * 6 + ['percent', 'ready', 'ready'])
        seed = r.getrandbits(32)
        nsp = r.randrange(1, 7)
        ui = [r.choice([0, 1, 1, 1]), r.choice([0, 0, 1, 2, nsp - 1, 0xfffe, 0xffff, 0xffff]) & 0xffff,
              r.randrange(nsp), r.choice([0, 2, 2, 1]), r.choice([0, 0, 0, 1]), r.choice([0, 1, 2]),
              r.choice([0, 0, 1])]
        rect = r.choice(rects)
        ui += [r.choice([r.randrange(rect[0] + 1, rect[2]), r.randrange(320), rect[0], rect[2]]),
               r.choice([r.randrange(rect[1] + 1, rect[3]), r.randrange(200), rect[1], rect[3]])]
        st = [r.choice([0, 0x80, 0x80, 0xff]), r.choice([0, 0, 0, 1]), r.choice([0, 5, 30, 200, 2000]),
              r.randrange(0x10000), r.choice([0, 0, 3, 100]),
              r.choice([r.getrandbits(32), (32 * r.randrange(50000) + r.choice([0, 7, 8, 15, 16, 23, 24, 31]))
                        * 0x5a0 + r.randrange(0x5a0)]), r.choice([0, 0, 0, 1]),
              r.choice([0, 1]), r.randrange(30)]
        # the werebeast's change (spell 5Ch, 67027 run for real): the
        # state byte (+43h: below 8 human, 9 wolf; FFh left) and the clock
        # set this far past the last change (+201h; FFFFFFFFh left)
        # (its own stream: the other draws stay as they were)
        rw = random.Random(seed ^ 0x5c)
        st += [rw.choice([0xff, 0, 7, 9]), rw.choice([0xffffffff, 0, 0x4af, 0x4b0, rw.randrange(0x4b0)])]
        slots = [r.choice([0, 0, 0, 1]) for _ in range(27)] if r.random() < 0.7 else [0] * 27
        enchant = []
        for _ in range(r.choice([0, 1, 3, 10])):
            enchant.append((r.choice([3, 3, 3, 1, 0x10]), r.choice([0, 1, 2, 3, 4, 5, 6, 7, 11])))
        spells = []
        for _ in range(nsp):
            spells.append((r.choice([0x5c, r.randrange(256), r.randrange(256)]), r.choice([0, 0, 1, 2, 3, 4, 5]),
                           r.choice([0, 0, 0x24]), r.getrandbits(32),
                           [r.choice(types) if r.random() < 0.7 else 0xff for _ in range(3)]))
        e.w32(emu.RAND_SEED, seed)
        answer['open'], answer['choice'] = ui[0], ui[1]
        build(e, seed, ui, st, slots, enchant, spells)
        calls.clear()
        try:
            if op == 'frame':
                eax = e.call(0x4193c, budget=40_000_000)
            elif op == 'percent':
                eax = e.call(0x42380, budget=5_000_000)
            else:
                eax = e.call(0x5ae5f, eax=e.u32(0x190de4 + 4 * ui[2]), budget=5_000_000)
            out = 'ok'
        except emu.GameExit:
            out, eax = 'exit', 0
        except (emu.Fault, emu.Hang):
            out, eax = 'fault', 0
        digs = '%08x %08x %x %08x %08x' % (fnv(e.read(*DG)), fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena,
                                           fnv(e.read(*SCREEN)), fnv(e.read(*ITEMS)))
        print('%d %s %x | %s | %s | %s | %s | %s | %s %x | %s | %s' % (
            n, op, seed, ' '.join('%x' % v for v in ui), ' '.join('%x' % v for v in st),
            ''.join(map(str, slots)), ' '.join('%x,%x' % k for k in enchant) or '-',
            ' ; '.join('%x %x %x %x %s' % (i, t, mk, ns, bytes(ty).hex()) for i, t, mk, ns, ty in spells),
            out, eax & 0xffffffff, ' ; '.join(calls) or '-', digs))
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    runspell(e, d, snap, calls, answer, types, seed0, count)
    runspell2(e, d, snap, calls, types, seed0, count + 600)


def runspell(e, d, snap, calls, answer, types, seed0, n0):
    """The block after the random cases (its own stream, so the lines
    above stay as they were): casting the last spell again (5B24C, with
    5B206) and the active spells' icons (5CB47; CD20E stubbed, 8A4E4 run).
    Each line adds a last field: the block's own set-up (see extra)."""
    r = random.Random(seed0 * 1000 + 1)
    e.record(0xcd20e, 'I', calls, regs=('eax', 'edx', 'ebx'))
    for n in range(n0, n0 + 600):
        snap.restore()
        op = 'recast' if n < n0 + 300 else 'icons'
        seed = r.getrandbits(32)
        nsp = r.randrange(1, 7)
        ui = [0, 0, r.randrange(nsp), r.choice([0, 2, 2, 1]), 0, 0, 0, 0, 0]
        st = [r.choice([0, 0x80]), r.choice([0, 0, 0, 1]), r.choice([0, 5, 30, 200, 2000, 0x8000, 0xffff]),
              r.randrange(0x10000), r.choice([0, 0, 3, 100, 0xffffffff]), r.getrandbits(32), 0,
              r.choice([0, 1]), r.randrange(30), 0xff, 0xffffffff]
        slots = [0] * 27
        spells = []
        for _ in range(nsp):
            spells.append((r.choice([r.randrange(4), r.randrange(256)]), r.choice([0, 0, 1, 2, 3, 4, 5]),
                           0, r.getrandbits(32), [r.choice(types) if r.random() < 0.7 else 0xff for _ in range(3)]))
        ids = [s[0] for s in spells]
        if op == 'recast':
            book = r.choice([1, 1, 1, 1, 0, 2, 3])
            inner = [(r.choice([9, 9, 9, 2]), r.choice(ids + [r.randrange(4), r.randrange(256)]), r.getrandbits(32),
                      r.choice([0, 0, 0, 1])) for _ in range(r.choice([0, 1, 2, 4, 6]))]
            last = r.choice(ids + [i[1] for i in inner] * 2 + [0xffff, 0xffff, r.randrange(4) | 0x100])
            x = [r.choice([0] * 6 + [1]), r.choice([0] * 6 + [1]), last,
                 r.choice([0, 0, 5, 30, 200, 2000, 0x7fff, 0x8000, 0xfff0]), book, inner]
        else:
            x = [r.getrandbits(8), r.choice([0, 0, 1, 0x101]), r.choice([0x50, 0xa0, 0xc8, 0, 0x16]),
                 r.choice([0, 0, 0, 1]),
                 [(r.choice([9, 9, 9, 9, 2]), r.choice(['p', 'p', 'o', 'z']), r.choice([0x23, 0x23, r.randrange(256)]),
                   r.choice([0xff, 0xff, r.randrange(256)]), r.choice([0, 1, r.randrange(0xc8), 0xc8, 0xff]),
                   [r.choice([0, 1, 1, 2, 0xffff]) for _ in range(3)]) for _ in range(nsp)]]
        e.w32(emu.RAND_SEED, seed)
        build(e, seed, ui, st, slots, [], spells)
        extra(e, op, x)
        calls.clear()
        try:
            eax = e.call(0x5b24c if op == 'recast' else 0x5cb47, budget=20_000_000)
            out = 'ok'
        except emu.GameExit:
            out, eax = 'exit', 0
        except (emu.Fault, emu.Hang):
            out, eax = 'fault', 0
        digs = '%08x %08x %x %08x %08x' % (fnv(e.read(*DG)), fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena,
                                           fnv(e.read(*SCREEN)), fnv(e.read(*ITEMS)))
        print('%d %s %x | %s | %s | %s | %s | %s | %s %x | %s | %s | %s' % (
            n, op, seed, ' '.join('%x' % v for v in ui), ' '.join('%x' % v for v in st),
            ''.join(map(str, slots)), '-',
            ' ; '.join('%x %x %x %x %s' % (i, t, mk, ns, bytes(ty).hex()) for i, t, mk, ns, ty in spells),
            out, (eax & 0xffffffff) if op == 'recast' else 0, ' ; '.join(calls) or '-', digs, show(op, x)))


def runspell2(e, d, snap, calls, types, seed0, n0):
    """Aim block 2 (stream seed*1000+2), after block 1: the last id with a
    low byte FFh, a stale search result and icon count, the free pool and
    points around the price, view flags with bit 0 clear, tall views,
    +219h's high bytes, a dozen icons and more (the rows' modulo), and a
    sibling link past memory (a fault). Tagged R2/I2."""
    r = random.Random(seed0 * 1000 + 2)
    for n in range(n0, n0 + 340):
        snap.restore()
        op = 'recast' if n < n0 + 150 else 'icons'
        seed = r.getrandbits(32)
        nsp = r.randrange(1, 7)
        ui = [0, 0, r.randrange(nsp), r.choice([0, 2]), 0, 0, 0, 0, 0]
        points = r.choice([0, 5, 30, 200])
        st = [0x80, 0, points, r.randrange(0x10000), 0, r.getrandbits(32), 0, r.choice([0, 1]), r.randrange(30),
              0xff, 0xffffffff]
        spells = []
        for _ in range(nsp):
            spells.append((r.choice([r.randrange(4), r.randrange(256)]), r.choice([0, 0, 1, 2]), 0,
                           r.getrandbits(32), [r.choice(types) if r.random() < 0.7 else 0xff for _ in range(3)]))
        ids = [s[0] for s in spells]
        if n >= n0 + 300:
            # aim 3, the last 40 lines: a link past memory with no icon
            # counted (no spell object at all), so the original stops at
            # the read before its attribute clamp
            x = [0, 0, 0x50, 0, 0, 0, 0, 1,
                 [(2, 'p', 0x10, 0xff, 1, [5, 5, 5]) for _ in range(nsp)]]
            st[2] = 0
        elif op == 'recast':
            inner = [(9, r.choice(ids + [0xff, r.randrange(4)]), r.getrandbits(32), r.choice([0, 0, 1]))
                     for _ in range(r.choice([1, 2, 4]))]
            last = r.choice([0xff, 0xff, 0x1ff, 0xff00, 0x2ff] + [i[1] for i in inner] + [i[1] | 0x100 for i in inner])
            owed = r.choice([0, 5, 30, 200, 0x7fff])
            free = r.choice([owed - points - 1, owed - points, owed - points + 1, owed, owed - 1, owed + 1, 0,
                             -1, -0x10, 0x7fffffff]) & 0xffffffff
            found = r.choice([0, 0, 1, 1, 2])
            x = [0, 0, last, owed, r.choice([1, 1, 1, 0]), found, free, inner]
        else:
            more = r.choice([0, 0, 6, 11, 12, 13, 23, 24, 30])
            x = [r.choice([0, 8, r.getrandbits(8)]), r.choice([0, 1, 2, 0x100, 0x101, 0xfffe]),
                 r.choice([0x50, 0xc8, 0x8000, 0x8016, 0xffff, 0x15]), r.choice([0, 0x100, 0x1000000, 1]),
                 r.choice([0, 0, 1, 7, 0x80000000]), more, r.randrange(4), r.choice([0, 0, 0, 0, 1]),
                 [(r.choice([9, 9, 9, 2]), r.choice(['p', 'p', 'o', 'z']), r.choice([0x23, 0x23, r.randrange(256)]),
                   r.choice([0xff, 0xff, r.randrange(256)]), r.choice([0, 1, r.randrange(0xc8), 0xc8, 0xff]),
                   [r.choice([0, 1, 2, 0xffff]) for _ in range(3)]) for _ in range(nsp)]]
        e.w32(emu.RAND_SEED, seed)
        build(e, seed, ui, st, [0] * 27, [], spells)
        extra(e, op + '2', x)
        calls.clear()
        try:
            eax = e.call(0x5b24c if op == 'recast' else 0x5cb47, budget=20_000_000)
            out = 'ok'
        except emu.GameExit:
            out, eax = 'exit', 0
        except (emu.Fault, emu.Hang):
            out, eax = 'fault', 0
        digs = '%08x %08x %x %08x %08x' % (fnv(e.read(*DG)), fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena,
                                           fnv(e.read(*SCREEN)), fnv(e.read(*ITEMS)))
        print('%d %s %x | %s | %s | %s | %s | %s | %s %x | %s | %s | %s' % (
            n, op, seed, ' '.join('%x' % v for v in ui), ' '.join('%x' % v for v in st), '0' * 27, '-',
            ' ; '.join('%x %x %x %x %s' % (i, t, mk, ns, bytes(ty).hex()) for i, t, mk, ns, ty in spells),
            out, (eax & 0xffffffff) if op == 'recast' else 0, ' ; '.join(calls) or '-', digs, show(op + '2', x)))


# 425F2's actions, and the scan codes it reads directly
ACTIONS = [0x1d, 0x1b, 0x1a, 0x1e, 0x20, 0xc, 0x22, 0xe, 0xf, 0x10, 0x11, 0xb, 0x1f, 0x13, 0xd, 0x16, 0x17,
           0x14, 0x15, 9]
SCANS = [0x57, 0x44, 2, 0x3b, 0x3e, 0x43, 0x1a, 0x1b]
FLAGS = [0x142325, 0x142335, 0x142332, 0x142338, 0x142340, 0x142314, 0x142315, 0x1a5c27, 0x196272, 0x196274,
         0x195e7a, 0x19627d, 0x1962a0]
HEADING = 0x3a9000


def inputs(e, d, snap, calls, types, seed0, count):
    """PART 'input' (gen_input.py, tests/vectors/input.txt): one frame's
    keys, 425F2, on the book's world (casting again, 5B24C, runs for real;
    3A2AD and 8DA91 too). Its screens, the message line, XnGine's mouse
    12B49E and the camera move 8DEB4 are stubbed and recorded; 42E24's
    sprintf and the checker note run. The bindings, key states, latches,
    mouse and flags are planted as pokes (the booted session's bindings
    are all 0 and its key states garbage), plus dungeon markers (flats of
    archive C7h) under the world. Line: the book's fields, then
    N held last owed book / inner / pokes (size:addr:value) / markers /
    player (paralysis bits, gold, right and left hand)."""
    for a in (0x4ff57, 0x7b222, 0x9a993):
        e.record(a, '%x' % a, calls, regs=('eax',))
    for a in (0x784ee, 0x26904, 0x5d486, 0x717ec, 0x438df, 0x5d74a, 0x98651, 0x45f25, 0x45f8f):
        e.record(a, '%x' % a, calls, regs=())
    e.record(0x7cb4f, '7cb4f', calls, regs=('eax',))
    e.record(0x12b49e, '12b49e', calls, regs=('eax', 'edx'))

    def move(m):
        args = [m.reg(x) for x in ('eax', 'edx', 'ebx', 'ecx')] + [m.stack_arg(i) for i in range(3)]
        calls.append(' '.join('%x' % v for v in [0x8deb4] + args))
        m.pop_args = 12
    e.stub(0x8deb4, move)
    r = random.Random(seed0 * 1000 + 5)
    for n in range(count + 300):
        aim = n >= count
        if n == count:
            # aim block (its own stream, after the random cases): a binding
            # of C7h, recovery other than 0/5, [195E7A] = 2, hands whose
            # +67h is neither 1 nor 3 (or has a high byte), the camera's
            # +1/+3 words set, and dungeon markers inside the area grid so
            # stepping to one runs to its end
            r = random.Random(seed0 * 1000 + 6)
        snap.restore()
        seed = r.getrandbits(32)
        nsp = r.randrange(1, 4)
        ui = [0, 0, r.randrange(nsp), 0, 0, 0, 0, 0, 0]
        st = [0x80, 0, r.choice([0, 5, 30, 200, 0x7ff0]), r.choice([0, 10, 100, 0x7fff, 0x8000]), 0,
              r.getrandbits(32), 0, 0, r.randrange(30), 0xff, 0xffffffff]
        spells = [(r.randrange(4), 0, 0, r.getrandbits(32), [r.choice(types) for _ in range(3)])
                  for _ in range(nsp)]
        ids = [s_[0] for s_ in spells]
        inner = [(9, r.choice(ids + [r.randrange(4)]), r.getrandbits(32), 0) for _ in range(r.choice([0, 1, 2]))]
        held = r.choice(['none'] * 3 + ['aimed', 'touch', 'both'])
        last, owed, book = r.choice(ids + [0xffff]), r.choice([0, 5, 200, 0x7fff, 0x8000, 0xfff0]), r.choice([1, 1, 1, 0])
        pokes = []

        def poke(sz, a, v):
            pokes.append((sz, a, v & {1: 0xff, 2: 0xffff, 4: 0xffffffff}[sz]))
        # the bindings: distinct scan codes, the mouse's codes, junk
        codes = r.sample(range(1, 0x58), 0x30)
        for a in range(0x30):
            c = r.choice([codes[a]] * 6 + [0xc8, 0xc9, 0xca, 0xcb, 0xcc, 0xcd, 0xce, 0xcf, 0xd4, 0xd0, 0xff, 0])
            poke(1, 0x195eb0 + a, c)
        # key states and latches: all clear, then some keys down (1 or
        # another nonzero), some latched
        for k in range(0, 0x100, 4):
            poke(4, 0x142308 + k, 0)
            poke(4, 0x190484 + k, 0)
        wanted = [codes[a] for a in ACTIONS if r.random() < 0.25] + [k for k in SCANS if r.random() < 0.25]
        for k in wanted + [r.randrange(0x58) for _ in range(r.choice([0, 2, 6]))]:
            poke(1, 0x142308 + k, r.choice([1, 1, 1, 0x80]))
            if r.random() < 0.3:
                poke(1, 0x190484 + k, 1)
        for _ in range(r.choice([0, 0, 3])):
            poke(1, 0x190484 + r.randrange(0x58), 1)
        poke(1, 0x152a30, r.choice([0, 0, 1]))
        poke(1, 0x152a31, r.choice([0, 0, 1]))
        poke(1, 0x199704, r.choice([0, 0, 1]))
        poke(1, 0x199705, r.choice([0, 0, 1]))
        poke(1, 0x12ac00, r.choice([0, 0, 1, 2, 4, 7, r.randrange(256)]))
        poke(1, 0x196279, r.choice([0, 0, 0, 1, 2, 4, 7]))
        poke(4, 0x152a20, r.choice([0, 0, 1, 0xffffffff, 0x10, 0xfffffff0, 0x7fffff, 0x800000, r.getrandbits(32)]))
        poke(4, 0x152a24, r.choice([0, 0, 1, 0xffffffff, 0x10, 0xfffffff0, r.getrandbits(32)]))
        poke(2, 0x12ac04, r.randrange(320))
        poke(2, 0x12ac06, r.randrange(200))
        for f in FLAGS:
            poke(1, f, r.choice([0] * (8 if f in (0x196272, 0x196274) else 3) + [1]))
        poke(4, 0x195d60, r.choice([0, 0, 0, 5]))
        poke(1, 0x1940d6, r.choice([0, 0x40, 0x40, r.randrange(256)]))
        poke(1, 0x1940d9, r.randrange(256))
        poke(1, 0x1940da, r.choice([0, 0x40, r.randrange(256)]))
        poke(1, 0x1940db, r.randrange(256))
        poke(1, 0x1940d5, r.randrange(256))
        poke(4, 0x1a4a70, r.choice([0, 0, 0, 1]))
        poke(4, 0x1a4a74, r.choice([0, 0, 0, 0x100]))
        poke(1, 0x19626a, r.choice([0, 1, 1, 2]))
        poke(1, 0x196276, r.choice([0, 1, 2, 3, 4, 0xff]))
        poke(1, 0x195e7f, r.randrange(256))
        poke(4, 0x195ae8, r.getrandbits(32))
        poke(2, 0x187ca9, r.getrandbits(16))
        poke(4, 0x1959b8, r.choice([0, 0x20, 0xe0, 0x100, 0x101, 0xffffff00, 0xfffffeff, 0xffffff20,
                                    r.getrandbits(32)]))
        poke(4, 0x1959bc, r.getrandbits(32))
        poke(4, 0x1959c0, r.getrandbits(32))
        poke(2, 0x195f52, r.getrandbits(16))
        poke(2, 0x195f54, r.getrandbits(16))
        poke(1, 0x1789fa, r.choice([3, 3, 1, 2]))
        markers = []
        for _ in range(r.choice([0, 1, 2, 4])):
            markers.append((r.choice([0xb, 0xb, 0x12, 0x12, 5]), r.getrandbits(32), r.getrandbits(32),
                            r.getrandbits(32), r.getrandbits(16), r.getrandbits(16), r.getrandbits(16)))
        starts = sum(1 for k in markers if k[0] == 0xb)
        poke(4, 0x1950e4, r.choice([starts, starts, starts + 1, 0, 0xffffffff]))
        poke(4, 0x1950e8, r.choice([len(markers) - starts, 0, 1, 0xffffffff]))
        poke(4, 0x199700, r.choice([0, 1, 2, 3, 0xffffffff, r.randrange(8), 0x80000000]))
        pl = [r.choice([0, 0, 0x200, 0x400, 0x600]), r.getrandbits(32),
              r.choice(['0', '0', 'w', 't']), r.choice(['0', '0', 'w', 't']), 0, 0]
        if aim:
            if r.random() < 0.4:
                a = r.choice(ACTIONS)
                poke(1, 0x195eb0 + a, 0xc7)
                poke(1, 0x142308 + 0xc7, r.choice([1, 1, 0]))
                poke(1, 0x190484 + 0xc7, r.choice([0, 0, 1]))
            if r.random() < 0.3:
                poke(4, 0x195d60, r.choice([1, 0xffffffff, 0x80000000]))
            if r.random() < 0.3:
                poke(1, 0x195e7a, r.choice([2, 0x80]))
            pl[2] = r.choice([pl[2], '0', 't', 'v0', 'v2', 'v103', 'v203', 'vffff'])
            pl[3] = r.choice([pl[3], '0', 't', 'v0', 'v2', 'v103', 'v203', 'vffff'])
            pl[4], pl[5] = r.getrandbits(16), r.getrandbits(16)
            if r.random() < 0.6:
                world = e.u32(0x195ac4)
                wx, wz = e.u32(world + 7), e.u32(world + 0xf)
                markers = []
                for _ in range(r.choice([1, 2, 3, 5])):
                    markers.append((r.choice([0xb, 0xb, 0x12, 0x12, 5]),
                                    (wx + r.randrange(0, 32 * 1024)) & 0xffffffff, r.getrandbits(32),
                                    (wz + r.randrange(0, 32 * 1024)) & 0xffffffff,
                                    r.choice([r.getrandbits(16), 0x8000, 0xffff, 0x7fff]),
                                    r.choice([r.getrandbits(16), 0x8000, 0xffff]),
                                    r.choice([r.getrandbits(16), 0x8000, 0xffff])))
                starts = sum(1 for k in markers if k[0] == 0xb)
                poke(4, 0x195ce0, 0)
                poke(4, 0x195ce4, 0)
                poke(1, 0x1789fa, 3)
                poke(1, 0x1a5c27, 1)
                poke(1, 0x196272, 0)
                poke(1, 0x196274, 0)
                key = r.choice([0x1a, 0x1b, 0x1a, 0x1b, None])
                for k in (0x1a, 0x1b):
                    if key is None or k == key:
                        poke(1, 0x142308 + k, 1)
                        poke(1, 0x190484 + k, 0)
                ends = len(markers) - starts
                poke(4, 0x1950e4, r.choice([starts, starts, starts + 1, max(starts - 1, 0)]))
                poke(4, 0x1950e8, r.choice([ends, ends, ends + 1]))
                poke(4, 0x199700, r.choice([0, 1, 2, 3, 4, 0xffffffff]))
        x = [held, last, owed, book, inner, pokes, markers, pl]
        e.w32(emu.RAND_SEED, seed)
        build(e, seed, ui, st, [0] * 27, [], spells)
        apply_input(e, seed, x)
        calls.clear()
        try:
            e.call(0x425f2, budget=20_000_000)
            out = 'ok'
        except emu.GameExit:
            out = 'exit'
        except emu.Hang:
            out = 'hang'  # out of budget anywhere: result only
        except emu.Fault:
            out = 'fault'  # calls and state compared up to the faulting access
        # (+ XnGine's key states and latches, its page at 12AC00h - the
        # mouse, [12B508] - and the texture cache 135E90 clears)
        digs = '%08x %08x %x %08x %08x %08x %08x %08x' % (
            fnv(e.read(*DG)), fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena, fnv(e.read(*SCREEN)),
            fnv(e.read(*ITEMS)), fnv(e.read(0x142308, 0x300)), fnv(e.read(0x12ac00, 0x1000)),
            fnv(e.read(0x133f6c, 0x134c02 - 0x133f6c))) + ' %08x' % fnv(e.read(HEADING, 0x40))
        print('%d input %x | %s | %s | %s | %s | %s | %s 0 | %s | %s | %s' % (
            n, seed, ' '.join('%x' % v for v in ui), ' '.join('%x' % v for v in st), '0' * 27, '-',
            ' ; '.join('%x %x %x %x %s' % (i, t, mk, ns, bytes(ty).hex()) for i, t, mk, ns, ty in spells),
            out, ' ; '.join(calls) or '-', digs, show_input(x)))


def show_input(x):
    held, last, owed, book, inner, pokes, markers, pl = x
    return 'N %s %x %x %x / %s / %s / %s / %s' % (
        held, last, owed, book, ' ; '.join('%x %x %x %x' % i for i in inner) or '-',
        ' '.join('%d:%x:%x' % p for p in pokes), ' ; '.join(' '.join('%x' % v for v in k) for k in markers) or '-',
        ' '.join('%x' % v if isinstance(v, int) else v for v in pl))


def apply_input(e, seed, x):
    """The input case's set-up (tests/spellbook.rs's input does the same)."""
    held, last, owed, book, inner, pokes, markers, pl = x
    extra(e, 'recast', [0, 0, last, owed, book, inner])
    player = e.u32(0x195aa0)
    block = e.u32(0x195be0)
    for i, kind in enumerate(('aimed', 'touch')):
        if held in (kind, 'both'):
            o = e.call(0x8dce3, eax=player, edx=0, ebx=0x59)
            e.w8(o, 9)
            e.write(o + 0x47, bytes(fill(seed ^ (i + 1), 0x59)))
            e.w32(0x195b40 if kind == 'aimed' else 0x195b48, o)
    for sz, a, v in pokes:
        {1: e.w8, 2: e.w16, 4: e.w32}[sz](a, v)
    world = e.u32(0x195ac4)
    for rec, px, py, pz, w1, w3, w5 in markers:
        o = e.call(0x8dce3, eax=world, edx=0, ebx=0)
        e.w8(o, 0x22)
        e.w16(o + 0x1b, (0xc7 << 7) | rec)
        e.w32(o + 7, px)
        e.w32(o + 0xb, py)
        e.w32(o + 0xf, pz)
        e.w16(o + 1, w1)
        e.w16(o + 3, w3)
        e.w16(o + 5, w5)
    para, gold, right, left, cam1, cam3 = pl
    e.w16(block + 0x40, (e.u16(block + 0x40) & ~0x600 & 0xffff) | para)
    e.w32(block + 0x85, gold)
    for slot, how in ((0x13, right), (0x15, left)):
        if how == '0':
            e.w32(block + 0x16f + 4 * slot, 0)
        else:
            it = e.call(0x8dce3, eax=player, edx=0, ebx=0x30)
            e.w16(it + 0x67, {'t': 3, 'w': 1}.get(how) if how in 'tw' else int(how[1:], 16))
            e.w32(block + 0x16f + 4 * slot, it)
    if cam1 or cam3:
        cam = e.u32(0x195aa4)
        e.w16(cam + 1, cam1)
        e.w16(cam + 3, cam3)
    e.w32(0x195a98, HEADING)
    e.write(HEADING, bytes(fill(seed ^ 0x98, 0x40)))
    # the texture cache and its two words filled, so 135E90's clear shows
    e.write(0x133f6c, bytes(fill(seed ^ 0x135, 0x400)))
    e.write(0x134bfa, bytes(fill(seed ^ 0x136, 8)))


def show(op, x):
    if op == 'recast2':
        inner = ' ; '.join('%x %x %x %x' % i for i in x[7]) or '-'
        return 'R2 %s / %s' % (' '.join('%x' % v for v in x[:7]), inner)
    if op == 'icons2':
        sp = ' ; '.join('%x %s %x %x %x %s' % (k, c, t, s, p, ','.join('%x' % v for v in d))
                        for k, c, t, s, p, d in x[8])
        return 'I2 %s / %s' % (' '.join('%x' % v for v in x[:8]), sp)
    if op == 'recast':
        inner = ' ; '.join('%x %x %x %x' % i for i in x[5]) or '-'
        return 'R %x %x %x %x %x / %s' % (x[0], x[1], x[2], x[3], x[4], inner)
    sp = ' ; '.join('%x %s %x %x %x %s' % (k, c, t, s, p, ','.join('%x' % v for v in d)) for k, c, t, s, p, d in x[4])
    return 'I %x %x %x %x / %s' % (x[0], x[1], x[2], x[3], sp)


VIEW_FLAGS = 0x3a8000
VIEW = 0x3a8100


def extra(e, op, x):
    """The block's own set-up (tests/spellbook.rs's extra does the same)."""
    player = e.u32(0x195aa0)
    if op == 'recast2':
        aimed, touch, last, owed, book, found, free, inner = x
        extra(e, 'recast', [aimed, touch, last, owed, book, inner])
        e.w32(0x1959fc, free)
        # a search result left from before: a spell on the player, or the
        # book's first spell
        if found == 1:
            e.w32(0x195b50, e.u32(0x190de4))
        elif found == 2 and book:
            e.w32(0x195b50, e.u32(e.u32(player + 0x3f) + 0x3f) or e.u32(0x190de4))
        return
    if op == 'icons2':
        ticks, wide, height, keep, stale, more, mode, bad, spells = x
        extra(e, 'icons', [ticks, wide, height, keep, spells])
        e.w32(0x199d6c, stale)
        # `more` spells besides: by `mode`, all the player's own, all
        # someone else's, alternating, or ending ones (one round left)
        for i in range(more):
            o = e.call(0x8dce3, eax=player, edx=0, ebx=0x59)
            e.w8(o, 9)
            own = [True, False, i % 2 == 0, True][mode]
            e.w32(o + 0x2f, player if own else player + 0x47)
            e.w8(o + 0x47, 0x10)
            e.w8(o + 0x49, 0xff)
            e.w8(o + 0x47 + 0x48, i)
            for k in range(3):
                e.w16(o + 0x47 + 2 * k + 0x4a, 1 if mode == 3 else 5)
        if bad:
            o = e.u32(player + 0x3f)
            while e.u32(o + 0x37):
                o = e.u32(o + 0x37)
            e.w32(o + 0x37, 0xffffff00)
        return
    if op == 'recast':
        aimed, touch, last, owed, book, inner = x
        e.w32(0x195b40, aimed)
        e.w32(0x195b48, touch)
        e.w16(0x185c14, last)
        e.w16(0x195f62, owed)
        if book:
            b = e.call(0x8dce3, eax=player, edx=0, ebx=0x80)
            e.w8(b, 2 if book != 3 else 3)
            e.w16(b + 0x67, 0x1b)
            e.w16(b + 0x69, 1 if book == 2 else 0)
            prev = b
            for kind, sid, s, nest in inner:
                o = e.call(0x8dce3, eax=prev if nest else b, edx=0, ebx=0x59)
                e.write(o + 0x47, bytes(fill(s, 0x59)))
                e.w8(o, kind)
                e.w8(o + 0x90, sid)
                prev = o
    else:
        ticks, wide, height, keep, spells = x
        e.w8(0x46c, ticks)
        e.w32(0x195bf8, VIEW_FLAGS)
        e.w16(VIEW_FLAGS, wide)
        e.w32(0x195b68, VIEW)
        e.w16(VIEW + 2, height)
        e.w32(e.u32(0x195be0) + 0x219, keep)
        o = e.u32(player + 0x3f)
        for kind, caster, ty, second, pic, durations in spells:
            e.w8(o, kind)
            e.w32(o + 0x2f, {'p': player, 'o': player + 0x47, 'z': 0}[caster])
            e.w8(o + 0x47, ty)
            e.w8(o + 0x49, second)
            e.w8(o + 0x47 + 0x48, pic)
            for i, v in enumerate(durations):
                e.w16(o + 0x47 + 2 * i + 0x4a, v)
            o = e.u32(o + 0x37)


def build(e, seed, ui, st, slots, enchant, spells):
    """The case's world (tests/spellbook.rs builds the same)."""
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=0x200)
    block = player + 0x47
    e.write(block, bytes(fill(seed, 0x200)))
    flags4, silence, points, mx, free, minutes, creatures, quiet, level = st[:9]
    e.w8(block + 0x8a, (e.u8(block + 0x8a) & 0xfe) | silence)
    e.w16(block + 0x8d, points)
    e.w16(block + 0x8f, mx)
    e.w16(block + 0x22, level)
    for i, s in enumerate(slots):
        e.w32(block + 0x16f + 4 * i, s)
    for j in range(10):
        e.w32(block + 0x173 + 0x43 + 4 * j, 0xffffffff)
    for j, (k, s) in enumerate(enchant):
        e.w16(block + 0x173 + 0x43 + 4 * j, k)
        e.w16(block + 0x173 + 0x45 + 4 * j, s)
    e.w32(0x195aa0, player)
    e.w32(0x195be0, block)
    e.w32(0x195aa4, player)
    e.w8(0x1940d4, flags4)
    e.w32(0x1959fc, free)
    e.w32(0x195bf4, minutes)
    e.w32(0x195b14, creatures)
    e.w8(0x19629a, quiet)
    for i, (sid, tgt, mark, nseed, ty) in enumerate(spells):
        o = e.call(0x8dce3, eax=player, edx=0, ebx=0x59)
        e.w8(o, 9)
        rec = bytearray(fill(nseed, 0x59))
        for k in range(3):
            rec[2 * k], rec[2 * k + 1] = ty[k], 0xff
        rec[7] = tgt
        rec[0x2f:0x2f + 8] = b'Spell%02d\0' % i
        rec[0x37] = mark  # the byte after the name's end
        rec[0x49] = sid
        e.write(o + 0x47, bytes(rec))
        e.w32(0x190de4 + 4 * i, o)
    opn, choice, cur, mode, key, buttons, busy, x, y = ui
    e.w16(0x1a9ae1, cur)
    e.w8(0x196270, mode)
    e.w8(0x142309, key)
    e.w8(0x12ac00, buttons)
    e.w8(0x196279, busy)
    e.w16(0x12ac04, x)
    e.w16(0x12ac06, y)
    e.w32(0x143550, SCREEN[0])
    # the saved screen, the list's entries and the picture from the
    # game's allocator (41D27 frees them)
    saved = e.call(0xa00af, eax=SAVED[1], edx=0x170de4, ebx=1)
    e.w32(0x1996f8, saved)
    e.write(saved, bytes(fill(seed ^ 0x5a5a, SAVED[1])))
    e.write(SCREEN[0], bytes(SCREEN[1]))
    items = e.call(0xa00af, eax=ITEMS[1], edx=0x170de4, ebx=2)
    e.w32(0x1a9ae7, items)
    e.write(items, bytes(ITEMS[1]))
    e.w32(0x195be8, e.call(0xa00af, eax=0x40, edx=0x170de4, ebx=3))
    if st[9] != 0xff:
        e.w8(block + 0x43, st[9])
    if st[10] != 0xffffffff:
        e.w32(0x195bf4, (e.u32(block + 0x201) + st[10]) & 0xffffffff)


main()
