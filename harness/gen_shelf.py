"""picklist.c and the spellbook's own routines (src/picklist.rs,
src/spellbook.rs, tests/shelf.rs): the pick list's set-up 8CA9A, adding
8CCC8, the scroll bar 8CC33 and freeing 8CF0E; swapping siblings 8E152;
the book's list 42112 (41672 per spell), its buttons (4204E by
420AF/420CE/420F0, delete 422B1, move 422EE/42337, close 41D27),
opening 417C8 and casting a listed spell 5A91A.

Each case restores one booted object session and builds with the
original's 8DCE3 a player (its block from fill), perhaps a spellbook
item (kind 2, words +67h/+69h = 1Bh/0) with spells (kind 9, records with
real effect types; names from a few words, some starting '!', some
marked '$' after their end; now and then an object of another kind) and
perhaps a kind-1Ch object with more; the pictures the book frees come
from the game's own allocator (A00AF). A "press" case lists the book
first (42112), as the frame does before a click. Stubbed and recorded:
the list's drawing 144E84, the message box 3F09F, keys 42F0F, the
message bar 7CB4F, the font 12DB50, picture loads 6CB53, the sound
69938, the mouse 12B136 (it lets go: [12AC00] cleared), the way back
926AD / 3B1F3, the unported buttons, and 5AE5F's callees (67027's,
4BC43, 5ABE6, 7CBA1) as gen_spellbook does. The keyboard interrupt that
41D27 waits on is modelled by clearing [142309] when the wait starts.

Line: case op seed | world | args | out eax | calls | digests: DGROUP,
the heap arena, its top, the sibling chain (swap)"""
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
SCREEN = 0x3B0000
TABLE = 0x3A4000
NAMES = 0x182686
LIST = 0x1a9ab8
WORDS = [b'Fire', b'fire', b'Ice', b'Light', b'Heal', b'Zap', b'Bolt', b'heal', b'A', b'']
HANDLERS = [0x420af, 0x420ce, 0x420f0, 0x422b1, 0x422ee, 0x42337, 0x41d27, 0x37856]
FREED = 0x97979797
TYPES = []


def main():
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    e.call(0x8d8cc)
    types = [t for t in range(0x33) if e.u32(NAMES + 4 * t) and 1 <= e.u8(0x17b202 + t) <= 7]
    TYPES[:] = types
    snap = dos.Snapshot(e, d)
    calls = []
    key = {'down': 0}

    def blit(m):
        calls.append('L %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'),
                                           m.stack_arg(0)))
        m.pop_args = 8
    e.stub(0x144e84, blit)

    def mouse(m):
        calls.append('M')
        m.w8(0x12ac00, 0)
    e.stub(0x12b136, mouse)
    e.record(0x3f09f, 'X', calls, regs=('eax', 'edx'))
    e.record(0x42f0f, 'K', calls, regs=('eax',), ret=lambda: key['down'])
    e.record(0x7cb4f, 'R', calls, regs=('eax',))
    e.record(0x12db50, 'F', calls, regs=('eax',))
    e.record(0x6cb53, 'P', calls, regs=('eax',), ret=lambda: 0x3a8000 + 0x100 * len(calls))
    e.record(0x69938, 'D', calls, regs=('eax', 'edx', 'ebx'))
    # back to the inventory: the item window (926AD) runs for real; its
    # drawing
    e.record(0x92349, '92349', calls, regs=())
    e.record(0x3b1f3, 'S', calls, regs=('eax',))
    e.record(0x37856, 'B 37856', calls, regs=())
    e.record(0x7cba1, 'Y', calls, regs=('eax',))
    e.record(0x3ec2a, 'N', calls, regs=('eax', 'edx'))
    e.record(0x58e15, 'Q', calls, regs=('eax', 'edx'))
    e.record(0x728d2, 'H', calls, regs=())
    e.record(0x4bc43, 'V', calls, regs=('eax', 'edx'))
    e.record(0x5abe6, 'C', calls, regs=('eax', 'edx', 'ebx'))
    e.fatal_box('E', calls)

    def release(uc, addr, size, data):
        e.w8(0x142309, 0)
    e.uc.hook_add(UC_HOOK_CODE, release, begin=0x41d4f, end=0x41d4f)

    def case(n, op, seed, w, args):
        snap.restore()
        e.w32(emu.RAND_SEED, seed)
        key['down'] = args[1] if op == 'open' else 0
        chain = build(e, seed, w, op, args)
        calls.clear()
        out, eax = 'ok', 0
        try:
            eax = run(e, op, args)
        except emu.GameExit:
            out = 'exit'
        except (emu.Fault, emu.Hang) as x:
            if os.environ.get('WHY'):
                sys.stderr.write('%d %s %s\n' % (n, op, x))
            out = 'fault'
        cd = fnv(b''.join(struct.pack('<III', e.u32(o + 0x37), e.u32(o + 0x3b), e.u32(o + 0x43)) for o in chain)) \
            if chain else 0
        digs = '%08x %08x %x %08x' % (fnv(e.read(*DG)), fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena, cd)
        print('%d %s %x | %s | %s | %s %x | %s | %s' % (
            n, op, seed, enc_world(w), ' '.join('%x' % v for v in args), out, eax & 0xffffffff,
            ' ; '.join(calls) or '-', digs))

    for n in range(count):
        op = r.choice(['pick'] * 3 + ['swap'] * 2 + ['list'] * 2 + ['press'] * 4 + ['open'] * 3 + ['close'] * 2
                      + ['cast'] * 2)
        seed = r.getrandbits(32)
        w = world(r, types)
        args = arguments(r, op, w)
        case(n, op, seed, w, args)

    # aim 1 (its own stream): closing back to the inventory (41D27 with
    # [1940D8] bit 80h; 20h sends it to the spellmaker first) with the
    # item window (926AD, invwin) let open: the filler player block's
    # byte +43h is above 8 in most random cases (the window refuses) and
    # its weapon slots +1BBh/+1C3h hold filler pointers (it faults). Here
    # +43h is 0..9 and each slot empty or the book object (close2's args).
    ra = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
    for n in range(count, count + 120):
        seed = ra.getrandbits(32)
        w = world(ra, types)
        w['book'] = 1
        w['st'][1] = ra.choice([0x80, 0x80, 0x82, 0x81, 0xa0])
        w['st'][4] = ra.choice([0, 0, 0, 0, 1, 0xffffffff])
        # [195D38] the window's shop kind: 0 makes how 2 differ from how 1
        # (no ground pile)
        w['st'][10] = ra.choice([0, 0, w['st'][10]])
        args = [ra.choice([0, 0, 3, 8, 8, 9]), ra.choice([0, 0, 1]), ra.choice([0, 0, 1])]
        case(n, 'close2', seed, w, args)

def world(r, types):
    """The book and the state around it (tests/shelf.rs decodes the same)."""
    def spells(k):
        out = []
        for _ in range(k):
            kind = 9 if r.random() < 0.9 else r.choice([2, 8])
            word = r.choice(WORDS)
            first = r.choice([0, 0, 0, ord('!')])
            mark = r.choice([0, 0, 0x24])
            ty = [r.choice(types) if r.random() < 0.7 else 0xff for _ in range(3)]
            out.append((kind, WORDS.index(word), first, mark, r.getrandbits(32), bytes(ty).hex()))
        return out
    book = r.choice([0, 1, 1, 1, 1])
    w = {
        'book': book,
        'spells': spells(r.choice([0, 1, 2, 3, 5, 8])) if book else [],
        'extra': r.choice([0, 0, 1]),
        'xspells': spells(r.choice([0, 1, 3])) if r.random() < 0.5 else None,
        'st': [r.choice([0, 4, 0x80, 0x84]), r.choice([0, 1, 0x20, 0x80, 0xa0, 2]), r.choice([0, 0, 5, 8]),
               r.choice([0, 5, 8]), r.choice([0, 0, 0, 1, -1]) & 0xffffffff, r.choice([0, 0, 0, 30, 0xffffffff]),
               r.choice([0, 0, 1]), r.choice([0, 0, 1, 3]), r.choice([0, 7, 0xffff]),
               r.choice([0, 1, 2]), r.getrandbits(32), r.randrange(256)],
        'pics': [r.choice([0, 1, 1, 2]) for _ in range(3)],
    }
    return w


def enc_world(w):
    def sp(lst):
        return ','.join('%x.%x.%x.%x.%x.%s' % s for s in lst) or '-'
    return '%x %s %x %s %s %s' % (w['book'], sp(w['spells']), w['extra'],
                                  'n' if w['xspells'] is None else sp(w['xspells']),
                                  ' '.join('%x' % v for v in w['st']), ''.join(map(str, w['pics'])))


def arguments(r, op, w):
    if op == 'pick':
        # (a 40-letter text fills an entry's 28h bytes, its NUL in the next)
        texts = [r.randrange(len(WORDS) + 1) for _ in range(r.choice([0, 1, 2, 4, 9, 20]))]
        return ([r.choice([0, 0, 1, 0x80]), r.choice([0, 1])]
                + [r.randrange(-5, 300) & 0xffff for _ in range(16)] + [r.randrange(256) for _ in range(4)]
                + [r.choice([0, 0, 1, 7, 0xffff, 0xfffe]), r.choice([0, 1])] + texts)
    if op == 'swap':
        k = r.randrange(1, 6)
        i, j = r.randrange(k), r.randrange(k)
        if r.random() < 0.4 and k > 1:
            i = r.randrange(k - 1)
            j = i + 1
            if r.random() < 0.5:
                i, j = j, i
        return [k, i, j]
    if op == 'press':
        return [r.choice(HANDLERS), r.randrange(8)]
    if op == 'open':
        return [r.choice([0, 0, 1, 0x10000]), r.choice([0, 1])]
    if op == 'cast':
        return [r.randrange(4), r.choice([0, 1, 2, 3, 0x5c, 0x40]), r.getrandbits(32), r.choice([0, 1, 3]),
                r.choice(TYPES), r.choice([0, 1, 2, 3, 5])]
    return []


def put_spells(e, parent, lst, prefix):
    out = []
    for i, (kind, word, first, mark, nseed, ty) in enumerate(lst):
        o = e.call(0x8dce3, eax=parent, edx=0, ebx=0x59)
        e.w8(o, kind)
        rec = bytearray(fill(nseed, 0x59))
        t = bytes.fromhex(ty)
        for k in range(3):
            rec[2 * k], rec[2 * k + 1] = t[k], 0xff
        name = (bytes([first]) if first else b'') + WORDS[word] + b'%c%d' % (prefix, i)
        rec[0x2f:0x2f + len(name) + 1] = name + b'\0'
        rec[0x2f + len(name) + 1] = mark
        e.write(o + 0x47, bytes(rec))
        out.append(o)
    return out


def build(e, seed, w, op, args):
    """The case's world (tests/shelf.rs builds the same); the swap's chain."""
    world_ = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world_, edx=0, ebx=0x200)
    block = player + 0x47
    e.write(block, bytes(fill(seed, 0x200)))
    st = w['st']
    e.w16(block + 0x40, (e.u16(block + 0x40) & ~4 & 0xffff) | (4 * w['extra']))
    e.w32(0x195aa0, player)
    e.w32(0x195be0, block)
    e.w32(0x195aa4, player)
    objs = []
    if w['book']:
        book = e.call(0x8dce3, eax=player, edx=0, ebx=0x40)
        e.w8(book, 2)
        e.w16(book + 0x67, 0x1b)
        e.w16(book + 0x69, 0)
        objs += put_spells(e, book, w['spells'], ord('b'))
    if w['xspells'] is not None:
        x = e.call(0x8dce3, eax=player, edx=0, ebx=0x10)
        e.w8(x, 0x1c)
        objs += put_spells(e, x, w['xspells'], ord('x'))
    e.w8(0x1940d4, st[0])
    e.w8(0x1940d8, st[1])
    e.w8(0x196274, st[2])
    e.w8(0x19626f, st[3])
    e.w32(0x195d7c, st[4])
    e.w32(0x195d60, st[5])
    e.w8(0x142309, st[6])
    e.w8(0x12ac00, st[7])
    e.w16(0x12da44, st[8])
    e.w8(0x1940d5, st[9])
    e.w32(0x195d38, st[10])
    e.w8(0x196288, st[11])
    e.w32(0x143550, SCREEN)
    e.write(SCREEN, bytes(fill(seed ^ 0x5a5a, 0xfa00)))
    for at, kind in zip((0x195be8, 0x195b58, 0x1996f8), w['pics']):
        e.w32(at, [0, 0, FREED][kind] if kind != 1 else e.call(0xa00af, eax=0x40, edx=0x170de4, ebx=1))
    e.w32(0x178a0a, 0)
    if op == 'press' and objs:
        e.w32(0x178a0a, objs[args[1] % len(objs)] + 0x47)
        e.call(0x42112)
    elif op in ('close', 'close2') and objs:
        e.call(0x42112)
    if op == 'close2':
        # the window's refusal byte and the weapons in hand (the book object
        # or none)
        e.w8(block + 0x43, args[0])
        e.w32(block + 0x1bb, book if args[1] else 0)
        e.w32(block + 0x1c3, book if args[2] else 0)
    if op == 'swap':
        chain = []
        for _ in range(args[0]):
            o = e.call(0x8dce3, eax=player, edx=0, ebx=0x10)
            chain.append(o)
        e.w32(0x3a7ff0, chain[args[1]])
        e.w32(0x3a7ff4, chain[args[2]])
        return chain
    if op == 'cast':
        k, sid, tseed, extra, ty, target = args
        names = r_names(tseed, k + 1 + extra)
        for i in range(k + 1 + extra):
            rec = bytearray(fill(tseed + i, 0x59))
            rec[0x2f] = names[i]
            rec[0:6] = bytes([ty, 0xff, 0xff, 0xff, 0xff, 0xff])
            rec[7] = target
            if i == k:
                rec[0x2f] = 0x41
                rec[0x49] = sid
            elif rec[0x49] == sid:
                rec[0x49] ^= 1
            e.write(TABLE + 0x59 * i, bytes(rec))
        e.w32(0x195b04, TABLE if k < 3 else 0x1ffff00)
    return []


def r_names(seed, n):
    return [(seed >> (i % 32)) & 1 and 0x42 or 0 for i in range(n)]


def run(e, op, args):
    if op == 'pick':
        drawn, sort = args[0], args[1]
        regs, words, bts = args[2:5], args[5:18], args[18:22]
        height, free = args[22], args[23]
        e.w16(0x12da44, height)
        e.w8(0x1940d8, (e.u8(0x1940d8) & 0xfe) | sort)
        e.call(0x8ca9a, eax=LIST, edx=regs[0], ebx=regs[1], ecx=regs[2],
               stack=list(words) + list(bts) + [drawn])
        for t in args[24:]:
            e.write(0x3a7f00, (WORDS[t] if t < len(WORDS) else b'X' * 40) + b'\0')
            e.call(0x8ccc8, eax=LIST, edx=0x3a7f00, ebx=t * 0x101)
        if free:
            e.call(0x8cf0e, eax=LIST)
        return 0
    if op == 'swap':
        e.call(0x8e152, eax=e.u32(0x3a7ff0), edx=e.u32(0x3a7ff4))
        return 0
    if op == 'list':
        return e.call(0x42112)
    if op == 'press':
        if e.u32(0x178a0a) == 0:
            return 0
        e.call(args[0], budget=20_000_000)
        return 0
    if op == 'open':
        return e.call(0x417c8, eax=args[0])
    if op in ('close', 'close2'):
        return e.call(0x41d27)
    return e.call(0x5a91a, eax=args[1], budget=20_000_000)


main()
