"""spells.c: the spellmaker's rules (src/spellmaker.rs, tests/spellmaker.rs).

Each case restores one booted session with the object system started,
builds with the original's 8DCE3 a player (its block from fill, the gold
set), perhaps a spellbook (an item of group 1Bh) holding spells with given
ids, the spell library at [195B04] (fill, each name cleared below a
density, each id modulo a range), the work buffer [195C44] (fill), the
spell record being made at 196036 ([178A0A]), the mouse buttons, the
library permission, the effect slot [195F30] and an id list at 380000h,
then calls one routine. The messages 3F09F, the notice 3EC2A, the sound
69938, the pick list 7D24F, the library pick 39C09 (answering a work
buffer record or 0), the setting page's drawing (3F181, CB552, 3F358,
12B49E, 7CA1F, 7CAEB), the frame's (12DB50, CE31C, CD20E, 5A5D2, 7EC8F,
the list 392AD, the menu 7D62B, the name entry 37856) and the fatal box
50069 are stubbed and recorded;
objects, money, the files (SPELLS.STD, the pictures) and the heap run for
real. SPELLS.STD is read back afterwards to compare what was written.

Line: case op arg seed buttons allowed slot gold pick | record | book spell
ids (- for no book) | lseed density idrange wseed | ids | out eax | calls
| digests: DGROUP, the heap arena, its top, the work buffer (and the
18000h after it), the library, SPELLS.STD as read back | the setting page:
its groups, mode, held button, flags, arrow, drag, step, mouse x y, drag
start x y | the frame: mode, mode at 19626F, menu answer and slot, list
open, font height, the list's choice and callback, a key down. Under 7D00h in the
work buffer (the list's types) every case has the effects with a cost
formula in turn."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

DG = (0x170000, 0x1B4000 - 0x170000)
WORK = (0x340000, 0x8000)
GAP = (0x348000, 0x18000)  # after the work buffer: a library search may run on
LIB = (0x360000, 0x2C80)
IDS = 0x380000
READBACK = 0x390000
REC = 0x196036
NAMES = 0x182686

# (name, address, argument kind)
OPS = [('open', 0x36f69, 'flag'), ('close', 0x37732, None),
       ('elem0', 0x378d1, None), ('elem1', 0x37934, None), ('elem2', 0x37997, None),
       ('elem3', 0x379fa, None), ('elem4', 0x37a5d, None), ('eclass', 0x37ab7, None),
       ('tgt0', 0x37b6a, None), ('tgt1', 0x37bce, None), ('tgt2', 0x37c31, None),
       ('tgt3', 0x37c94, None), ('tgt4', 0x37cf7, None), ('tclass', 0x37d5a, None),
       ('buy', 0x37e07, None), ('buy', 0x37e07, None), ('buy', 0x37e07, None),
       ('new', 0x38067, None), ('sub', 0x3817f, 'sub'), ('effect', 0x38228, 'type'),
       ('effect', 0x38228, 'type'), ('menu', 0x383cc, None), ('slot', 0x3853c, 'slottype'),
       ('set0', 0x3859f, 'delta'), ('set1', 0x385de, 'delta'), ('set2', 0x3861e, 'delta'),
       ('set3', 0x38660, 'delta'), ('set4', 0x3869f, 'delta'), ('set5', 0x386df, 'delta'),
       ('set6', 0x38721, 'delta'), ('set7', 0x38763, 'delta'), ('set8', 0x387a6, 'delta'),
       ('set9', 0x387eb, 'delta'), ('set10', 0x38830, 'delta'), ('text', 0x39224, 'slot'),
       ('icon', 0x39993, None), ('iconup', 0x399fd, None), ('icondown', 0x39a46, None),
       ('id', 0x39a8f, None), ('id', 0x39a8f, None), ('inbook', 0x39b93, 'id'),
       ('libnames', 0x39d24, 'filter'), ('libids', 0x39e5f, 'ids'), ('libdel', 0x39f94, None),
       ('libload', 0x39fd6, None), ('libsave', 0x3a036, None), ('practice', 0x3a2ad, 'n')] + \
    [('page', 0x38911, None)] * 8 + [('frame', 0x37014, None)] * 8


def main():
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    e.call(0x8d8cc)
    e.write(0x1917e4, b'c:\\dagger\\arena2\\\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    types = [t for t in range(0x33) if e.u32(NAMES + 4 * t)]
    costed = [t for t in types if 1 <= e.u8(0x17b202 + t) <= 7]
    boxes = [struct.unpack('<hhhh', e.read(0x17b317 + 12 * i, 8)) for i in range(0x21)] + [(0x119, 0x5e, 0x130, 0x6d)]
    buttons_at = [struct.unpack('<hhhh', e.read(0x17b23f + 12 * i, 8)) for i in range(0x12)]
    rows = [(0, 0x1e + 0x20 * i, 320, 0x1e + 0x20 * i + 8) for i in range(3)]
    snap = dos.Snapshot(e, d)
    calls = []
    pick = [0]

    # 37732 spins at 37740 until the key byte [142309] clears - the
    # keyboard interrupt's work, absent here: a code hook at the spin is
    # that interrupt letting the key go (logged 'K'; the port's release_key)
    def key_release(uc, addr, size, data):
        if e.u8(0x142309) != 0:
            e.flush_logs()
            calls.append('K')
            e.w8(0x142309, 0)
    e.uc.hook_add(UC_HOOK_CODE, key_release, begin=0x37740, end=0x37740)
    e.record(0x3f09f, 'M', calls, regs=('eax', 'edx'))
    e.record(0x3ec2a, 'N', calls, regs=('eax', 'edx'))
    e.record(0x69938, 'D', calls, regs=('eax', 'edx', 'ebx'))
    e.record(0x7d24f, 'L', calls, regs=('eax',))
    pickreal = [False]
    e.record(0x39c09, 'P', calls, regs=(), ret=lambda: pick[0], unless=lambda ra: pickreal[0])
    # the library pick itself (39C09, the 'pickrun' stream): its popup,
    # input, mouse, answer, pointer and screen copy, only while it runs
    answers = []
    real = lambda ra: not pickreal[0]  # noqa: E731
    e.record(0x7d3ca, 'Q', calls, regs=('eax',), unless=real)
    e.record(0x425f2, 'W', calls, regs=(), unless=real)
    e.record(0x12b136, 'O', calls, regs=(), unless=real)
    e.record(0x7d5d9, 'A', calls, regs=(), ret=lambda: answers.pop(0) if answers else 0xfffe, unless=real)
    e.record(0x12b2d3, 'V', calls, regs=('eax', 'edx'), unless=real)
    e.record(0xa1023, 'S', calls, regs=('eax', 'edx', 'ebx', 'ecx'), pop=8, unless=real)
    e.record(0x3f181, 'H', calls, regs=('eax',))
    e.record(0xcb552, 'G', calls, regs=('eax',))
    e.record(0x3f358, 'R', calls, regs=())
    e.record(0x12b49e, 'C', calls, regs=('eax', 'edx'))

    def text(m):
        calls.append('T %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
        m.pop_args = 4
    e.stub(0x7ca1f, text)

    def number(m):
        calls.append('U %x %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx'), m.stack_arg(0)))
        m.pop_args = 12
    e.stub(0x7caeb, number)
    e.record(0x12db50, 'F', calls, regs=('eax',))
    e.record(0xce31c, 'I', calls, regs=('eax', 'edx', 'ebx', 'ecx'), pop=4)
    e.record(0xcd20e, 'J', calls, regs=('eax', 'edx', 'ebx'))
    e.record(0x5a5d2, 'K', calls, regs=('eax', 'edx', 'ebx'))
    e.record(0x7ec8f, 'X', calls, regs=('eax', 'edx', 'ebx', 'ecx'), pop=4)
    e.record(0x392ad, 'Z', calls, regs=(), ret=lambda: frame_state[6])
    e.record(0x7d62b, 'Y', calls, regs=('eax',), pop=12)
    e.record(0x37856, 'B 37856', calls, regs=('eax',))
    frame_state = [0] * 8
    e.fatal_box('E', calls)
    for n in range(count):
        snap.restore()
        name, addr, kind = r.choice(OPS)
        arg = {None: 0, 'flag': r.randrange(2), 'sub': r.choice([0, 1, 2, r.randrange(12)]),
               'type': r.choice(types + [r.randrange(0x33)]),
               'slottype': r.choice([0xff, 0xff] + types),
               'delta': r.choice([1, -1, 5, -5, r.randrange(-100, 101)]) & 0xffff,
               'slot': r.randrange(3), 'id': r.randrange(12),
               'filter': r.choice([0, IDS]), 'ids': IDS, 'n': r.randrange(1, 4)}[kind]
        seed = r.getrandbits(32)
        buttons = r.choice([0, 0, 0, 1, 2, 2, 3])
        allowed = r.choice([0, 1, 1, 0xff])
        slot = r.choice([0, 1, 2, 2] + [0xffff] * (name not in ('page', 'frame')))
        gold = r.choice([0, 50, 500, 5000, 100000, r.getrandbits(32)] + [10 ** 7] * 3 * (name == 'buy'))
        pk = r.choice([0, r.randrange(0x80), r.randrange(0x59)])
        pick[0] = 0 if pk == 0 else WORK[0] + pk * 0x59
        # the record: effects, settings, costs, name, icon, id
        rec = bytearray(fill(r.getrandbits(32), 0x59))
        for i in range(3):
            if r.random() < 0.4:
                rec[2 * i], rec[2 * i + 1] = 0xff, 0xff
            else:
                rec[2 * i] = r.choice(types + [r.randrange(0x33)])
                rec[2 * i + 1] = r.choice([0xff, 0xff, r.randrange(12)])
        if name == 'text' and r.random() < 0.3:
            rec[2 * arg], rec[2 * arg + 1] = 0x1d, r.randrange(4)
        if name == 'page':
            rec[2 * slot] = r.choice(costed)
        if name == 'frame':
            # every effect with a cost formula, one slot free unless all
            # three are set (the list's callback then puts its effect in
            # the free slot, 38911 prices the slot being set)
            free = r.choice([k for k in range(3) if k != slot] + [None])
            for k in range(3):
                rec[2 * k] = 0xff if k == free else r.choice(costed)
        rec[6] = r.randrange(5)
        rec[7] = r.randrange(5)
        for i in range(3):
            rec[8 + 2 * i:10 + 2 * i] = r.choice([0, 3, 40, 300, r.randrange(0x10000)]).to_bytes(2, 'little')
        if r.random() < 0.2:
            rec[0x2f] = 0
        rec[0x48] = r.choice([0, 0x44, r.randrange(0x45)])
        # full books (80h, 81h spells) only where the count matters
        sizes = [0, 1, 3, 8] + ([0x80, 0x81] if name in ('buy', 'id', 'libsave') else [])
        book = None if r.random() < 0.15 else [r.randrange(16) for _ in range(r.choice(sizes))]
        lseed, wseed = r.getrandbits(32), r.getrandbits(32)
        density = r.choice([0, 0x40, 0xc0, 0xff])
        idrange = r.choice([4, 12, 40, 256])
        ids = bytes(r.randrange(16) for _ in range(r.randrange(6)))
        if r.random() < 0.85:
            ids += b'\xff'
        # the setting page's state, and the mouse on one of its boxes
        bx = boxes[-1] if name == 'page' and r.random() < 0.25 else \
            r.choice(boxes + buttons_at * 3 + [buttons_at[17]] * 8 + rows * 12) if name == 'frame' \
            else r.choice(boxes)  # [-1]: the close box
        page = [r.choice([0, 1, 2, 3, 4, 5, 6, 7]), r.choice([0, 4]), r.choice([0, 0, 1, buttons]), r.choice([0, 4]),
                r.randrange(11), r.choice([r.randrange(-120, 121), 30, -30, 31, -29, 60, 61, -60]) & 0xffff,
                r.choice([1, 0xffff, 0, 3]),
                r.choice([r.randrange(bx[0] + 1, bx[2]), bx[0], bx[2], r.randrange(320)]),
                r.choice([r.randrange(bx[1] + 1, bx[3]), bx[1], bx[3], r.randrange(200)]), r.randrange(320), r.randrange(200)]
        # the frame's state: modes, the menu's answer and slot, the list
        # open, the font height, the list's choice and callback
        fs = [r.choice([0, 2, 2, 2, 8]), r.choice([0, 0, 2]), r.choice([0, 0, 1, 2]),
              r.choice([0xffff, 0xffff, slot]), r.choice([0, 0, 4]), r.choice([8, 8, 8, 7]),
              r.choice([0xffff, 0xfffe, r.randrange(8)]), r.choice([0x38228, 0x3817f])]
        if name == 'frame' and r.random() < 0.5:
            page[0] = 0  # no setting page: the slots' clicks and the buttons
        if name == 'frame' and r.random() < 0.4:
            # a fresh click on the main screen, nothing else open
            page[0], page[2], fs[0], fs[4] = 0, 0, 2, 0
            buttons = r.choice([1, 2, 3])
        # a key down: 37732 waits for its release, so only with a setting
        # page open (which keeps the frame from closing)
        key = 1 if name == 'frame' and page[0] and r.random() < 0.25 else 0
        fs.append(key)
        frame_state[:] = fs
        # the session
        e.w32(emu.RAND_SEED, seed)
        e.w8(0x12ac00, buttons)
        e.w8(0x195ae8, allowed)
        e.w16(0x195f30, slot)
        e.w8(0x142309, fs[8])
        e.write(REC, bytes(rec))
        e.w32(0x178a0a, REC)
        put_page(e, page)
        put_frame(e, fs)
        build(e, seed, gold, book, lseed, density, idrange, wseed, ids)
        e.write(WORK[0] + 0x7d00, bytes(costed[k % len(costed)] for k in range(0x40)))
        calls.clear()
        try:
            eax = e.call(addr, eax=REC if name == 'practice' else arg, edx=arg if name == 'practice' else 0,
                         budget=40_000_000)
            out = 'exit' if any(c.startswith('E') for c in calls) else 'ok'
        except emu.GameExit:
            out, eax = 'exit', 0
        except emu.Hang:
            out, eax = 'hang', 0  # out of budget anywhere: result only
        except emu.Fault:
            out, eax = 'fault', 0  # calls and digests compared up to the faulting access
        digs = '%08x %08x %x %08x %08x' % (fnv(e.read(*DG)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
                                           d.arena, fnv(e.read(WORK[0], WORK[1] + GAP[1])), fnv(e.read(*LIB)))
        if out == 'ok':
            e.write(READBACK, bytes(0x2c80))
            e.call(0x6cb53, eax=0x170b69, edx=READBACK)
            digs += ' %08x' % fnv(e.read(READBACK, 0x2c80))
        print('%d %s %x %x %x %x %x %x %x | %s | %s | %x %x %x %x | %s | %s %x | %s | %s | %s | %s' % (
            n, name, arg, seed, buttons, allowed, slot, gold, pk, bytes(rec).hex(),
            '-' if book is None else ','.join(map(str, book)) or 'empty',
            lseed, density, idrange, wseed, ids.hex() or '-', out, eax & 0xffffffff,
            ' ; '.join(calls) or '-', digs, ' '.join('%x' % v for v in page), ' '.join('%x' % v for v in fs)))
    # defaults-9: the library pick 39C09 itself, on its own stream: the
    # popup answers -1 (still choosing: the pointer drawn, the screen
    # copied) a few times, then a row or -2; out of answers, -2. Rows stay
    # under 100h (inside the work buffer's own records): further, the walk
    # crosses the zeroed gap and its word index wraps
    # below the work buffer, into memory (stack, code) the two sides don't
    # share
    r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 39)
    pickreal[0] = True
    for n in range(count, count + count // 10):
        snap.restore()
        seed = r.getrandbits(32)
        rec = bytes(fill(r.getrandbits(32), 0x59))
        lseed, wseed = r.getrandbits(32), r.getrandbits(32)
        density = r.choice([0, 0x40, 0xc0, 0xc0, 0xff, 0xff])
        idrange = r.choice([4, 12, 256])
        page = [0, 0, 0, 0, 0, 0, 1, r.choice([r.randrange(320), 0xffe0]), r.choice([r.randrange(200), 0xfff8]), 0, 0]
        fs = [2, 0, 0, 0xffff, r.choice([0, 1, 4, 0xff]), 8, 0xffff, 0x38228, 0]
        # (other negative words keep it choosing, as -1 does)
        script = [r.choice([0xffff, 0xffff, 0xffff, 0x8000, 0xfff0])] * r.choice([0, 0, 1, 2, 5]) + [r.choice([0, 1, 2, 5, 0x20, 0x7f, 0x80, 0x100, 0xfffe, 0xfffe,
                                                                 r.randrange(0x100)])]
        if r.random() < 0.1:
            script = script[:-1]
        answers[:] = script
        frame_state[:] = fs
        e.w32(emu.RAND_SEED, seed)
        e.w8(0x12ac00, 0)
        e.w8(0x195ae8, 1)
        e.w16(0x195f30, 0)
        e.w8(0x142309, 0)
        e.write(REC, rec)
        e.w32(0x178a0a, REC)
        put_page(e, page)
        put_frame(e, fs)
        build(e, seed, 0, None, lseed, density, idrange, wseed, b'')
        e.write(WORK[0] + 0x7d00, bytes(costed[k % len(costed)] for k in range(0x40)))
        calls.clear()
        try:
            eax = e.call(0x39c09, budget=40_000_000)
            out = 'exit' if any(c.startswith('E') for c in calls) else 'ok'
        except emu.GameExit:
            out, eax = 'exit', 0
        except emu.Hang:
            out, eax = 'hang', 0
        except emu.Fault:
            out, eax = 'fault', 0
        digs = '%08x %08x %x %08x %08x' % (fnv(e.read(*DG)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
                                           d.arena, fnv(e.read(WORK[0], WORK[1] + GAP[1])), fnv(e.read(*LIB)))
        if out == 'ok':
            e.write(READBACK, bytes(0x2c80))
            e.call(0x6cb53, eax=0x170b69, edx=READBACK)
            digs += ' %08x' % fnv(e.read(READBACK, 0x2c80))
        print('%d %s %x %x %x %x %x %x %x | %s | %s | %x %x %x %x | %s | %s %x | %s | %s | %s | %s | %s' % (
            n, 'pickrun', 0, seed, 0, 1, 0, 0, 0, rec.hex(), '-', lseed, density, idrange, wseed, '-', out,
            eax & 0xffffffff, ' ; '.join(calls) or '-', digs, ' '.join('%x' % v for v in page),
            ' '.join('%x' % v for v in fs), ' '.join('%x' % v for v in script) or '-'))


def put_frame(e, fs):
    """The frame's state (tests/spellmaker.rs sets the same)."""
    mode, mode2, answer, menu, listing, height, _, callback, _ = fs
    e.w8(0x196274, mode)
    e.w8(0x19626f, mode2)
    e.w8(0x196271, answer)
    e.w16(0x19962c, menu)
    e.w8(0x1940d4, listing)
    e.w16(0x12da44, height)
    e.w32(0x195b7c, callback)


def put_page(e, page):
    """The setting page's state (tests/spellmaker.rs sets the same)."""
    groups, mode, held, flags5, arrow, drag, step, x, y, dx, dy = page
    e.w8(0x19962e, groups)
    e.w8(0x196270, mode)
    e.w8(0x196279, held)
    e.w8(0x1940d5, flags5)
    e.w16(0x19962a, arrow)
    e.w16(0x199628, drag)
    e.w16(0x195f66, step)
    e.w16(0x12ac04, x)
    e.w16(0x12ac06, y)
    e.w16(0x195f54, dx)
    e.w16(0x195f52, dy)


def build(e, seed, gold, book, lseed, density, idrange, wseed, ids):
    """The case's world (tests/spellmaker.rs builds the same)."""
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=0x200)
    e.write(player + 0x47, bytes(fill(seed, 0x200)))
    e.w32(player + 0x47 + 0x85, gold)
    e.w32(0x195aa0, player)
    e.w32(0x195be0, player + 0x47)
    e.w32(0x195aa4, player)
    if book is not None:
        b = e.call(0x8dce3, eax=player, edx=0, ebx=0x6b)
        e.w8(b, 2)
        e.w16(b + 0x67, 0x1b)
        e.w16(b + 0x69, 0)
        for i in book:
            o = e.call(0x8dce3, eax=b, edx=0, ebx=0x59)
            e.w8(o, 9)
            e.w8(o + 0x90, i)
    lib = fill(lseed, LIB[1])
    for s in range(0x80):
        if lib[s * 0x59 + 0x2f] < density:
            lib[s * 0x59 + 0x2f] = 0
        lib[s * 0x59 + 0x49] %= idrange
    e.write(LIB[0], bytes(lib))
    e.w32(0x195b04, LIB[0])
    e.write(WORK[0], bytes(fill(wseed, WORK[1])))
    e.write(GAP[0], bytes(GAP[1]))
    e.w32(0x195c44, WORK[0])
    e.write(IDS, ids + bytes(0x100 - len(ids)))


main()
