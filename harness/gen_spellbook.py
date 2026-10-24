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
