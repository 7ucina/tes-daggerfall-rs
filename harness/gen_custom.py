"""custom.c and generate.c on the original (tests/custom.rs): the custom
class's rules and the attribute roll.

Every case starts from the image's DGROUP, a class record, a player
record and a work area rebuilt from fill(seed), the specials lists and
counts written into the line, then runs one routine (or the set-up
52DC3 / 9063D open with, stopped at the first picture they load). The
checked memcpy/memset/strcpy/strcat, sprintf, memchr and rand run for
real; drawing, input, messages, sound and files are stubbed and
recorded, the menu's choices and the mouse buttons scripted.

Line: kind n seed specials counts args routine eax edx ebx | script polls ; buttons | ret |
digests (DGROUP, class, player, description area, screen) | calls

The checked memcpy's copies to the VGA page A0000h (a flip to the
display) are stubbed and recorded: in this flat layout A0000h is code.

PART 'input' (gen_custominput.py, tests/vectors/custominput.txt; argv
exe game seed count): the menus' per-frame input 425F2 runs for real, on
a pool world (harness/poolworld.py: the player, a spellbook holding one
spell under it, for letting go of a held spell and casting again) with
the input's state planted (harness/inputcase.py) - the booted DGROUP
leaves [196272]/[196274] at 0, so 425F2 runs its whole body in these
screens. Its own callees (src/custom.rs Via's addresses) are stubbed
inside 425F2 only, logged as the address and its arguments, answered 0;
42F0F, 135E90 and 9A915 run. Line: the book part's fields, then
| out ret | digests + arena, its top, XnGine's key states and mouse page
| calls | the input's writes | player, book, spell objects."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import inputcase  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

DG = (0x170000, 0x44000)
CLASS, PLAYER, WORK = 0x300000, 0x301000, 0x310000
DESC = (WORK + 55000, 0x1000)
SCREEN, BACK, PICS = 0x320000, 0x330000, 0x340000
VGA = 0xA0000
SPECIALS, COUNT = 0x199820, 0x190d7e
ADV_OPTIONS, DIS_OPTIONS = 0x185370, 0x18549c
ADV_NAMES, DIS_NAMES = 0x18084e, 0x18092e

PART = globals().get('PART', 'book')
if PART == 'input':
    from poolworld import PoolWorld  # noqa: E402
    SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    NCASES = int(sys.argv[4]) if len(sys.argv) > 4 else 300
    AIMS = 120
    pw = PoolWorld(sys.argv[1], sys.argv[2])
    e = pw.e
    r = random.Random(SEED * 1000 + 1)
else:
    r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
    e = emu.Emu(sys.argv[1])
dgroup = bytes(e.read(*DG))
calls = []
polls = []
buttons = []
stop_at = [None]


def cstr(a):
    b = e.read(a, 32)
    return b[:b.index(0)].decode('latin-1') if 0 in b else ''


def strlist(a):
    n = 0
    while e.u32(a + 4 * n):
        n += 1
    return n


ADV_KINDS, DIS_KINDS = strlist(ADV_NAMES), strlist(DIS_NAMES)
OPTS = [[strlist(e.u32(t + 4 * k)) if e.u32(t + 4 * k) else 0 for k in range(n)]
        for t, n in ((ADV_OPTIONS, ADV_KINDS), (DIS_OPTIONS, DIS_KINDS))]


def poll(m):
    v = polls.pop(0) if polls else 0
    calls.append('P %x' % (v & 0xFFFFFFFF))
    m.set_reg('eax', v)


def mouse(m):
    v = buttons.pop(0) if buttons else 0
    calls.append('K %x' % v)
    m.w8(0x12ac00, v)


def load(m):
    name = cstr(m.reg('eax'))
    if name == stop_at[0]:
        m.uc.emu_stop()
        return
    calls.append('L %x %x' % (m.reg('eax'), m.reg('edx')))
    m.set_reg('eax', m.reg('edx'))


def memcpy(m):
    if m.reg('eax') != VGA:
        return emu.PASS
    calls.append('V %x %x' % (m.reg('edx'), m.stack_arg(0)))
    m.pop_args = 8


e.stub(0xa1023, memcpy)
e.stub(0x7d5d9, poll)
e.stub(0x12b136, mouse)
e.stub(0x6cb53, load)
for addr, tag, regs, pop in ((0x3f09f, 'M', ('eax', 'edx'), 0), (0x7d3ca, 'O', ('eax',), 0),
                             (0x425f2, 'F', (), 0), (0x12b2d3, 'C', ('eax', 'edx'), 0),
                             (0x12b2eb, 'H', (), 0), (0x12b3ed, 'S', (), 0),
                             (0x12db50, 'T', ('eax',), 0), (0x3f358, 'R', (), 0),
                             (0x5559c, 'W', (), 0), (0x6998c, 'D', ('eax',), 0)):
    if PART == 'input' and addr in (0x425f2, 0x12db50):
        continue                # 425F2 runs; 12DB50 is shared with it (below)
    e.record(addr, tag, calls, regs=regs, pop=pop)


def stacked(tag):
    def fn(m):
        calls.append('%s %x %x %x %x %x' % (tag, m.reg('eax'), m.reg('edx'), m.reg('ebx'),
                                            m.reg('ecx') if tag != 'X' else 0, m.stack_arg(0)
                                            if tag != 'X' else 0))
        m.pop_args = 4
    return fn


e.stub(0x144f68, stacked('B'))
if PART != 'input':
    e.stub(0x144fb4, stacked('Q'))
    e.stub(0x7ca1f, stacked('X'))
else:
    from unicorn import UC_HOOK_CODE
    inside = {'input': False}

    def into_input(uc, addr, size, _):
        # 425F2 entered, or back at a menu loop's call (540F9, 54484)
        inside['input'] = addr == 0x425f2

    for a in (0x425f2, 0x541a8, 0x54497):
        e.uc.hook_add(UC_HOOK_CODE, into_input, begin=a, end=a)
    REGS = ('eax', 'edx', 'ebx', 'ecx')

    def input_stub(addr, n, k=0, outside=None):
        """425F2's callee `addr` (n register and k stack arguments): logged
        and answered 0 inside the input; `outside` (or the real routine)
        elsewhere."""
        def fn(m):
            if not inside['input']:
                return outside(m) if outside else emu.PASS
            args = [m.reg(x) for x in REGS[:n]] + [m.stack_arg(i) for i in range(k)]
            calls.append(' '.join('%x' % v for v in [addr] + args))
            m.set_reg('eax', 0)
            m.pop_args = 4 * k
        return fn

    def font(m):
        calls.append('T %x' % m.reg('eax'))

    for a, n in {0x417c8: 1, 0x7d53f: 1, 0x41e7d: 1, 0x4bc43: 2, 0x58e15: 2, 0x728d2: 0, 0x4ff57: 1,
                 0x7b222: 1, 0x9a993: 1, 0x784ee: 0, 0x26904: 0, 0x5d486: 0, 0x717ec: 0, 0x438df: 0,
                 0x5d74a: 0, 0x98651: 0, 0x45f25: 0, 0x45f8f: 0, 0x12b49e: 2, 0x7cba1: 1, 0x7cb4f: 1,
                 0x69938: 3, 0x5abe6: 3, 0x3ec2a: 1}.items():
        e.stub(a, input_stub(a, n))
    e.stub(0x8deb4, input_stub(0x8deb4, 4, 3))
    e.stub(0x12db50, input_stub(0x12db50, 1, outside=font))
    e.stub(0x144fb4, input_stub(0x144fb4, 1, outside=stacked('Q')))
    e.stub(0x7ca1f, input_stub(0x7ca1f, 4, 1, outside=stacked('X')))


def specials():
    b = bytearray(0x1c)
    for l, (n, opts) in enumerate(((ADV_KINDS, OPTS[0]), (DIS_KINDS, OPTS[1]))):
        for i in range(7):
            if r.random() < 0.05:
                k, o = r.randrange(256), r.randrange(256)
            else:
                k = r.randrange(n)
                o = r.randrange(opts[k]) if opts[k] else r.choice([0, 0, 0, 1])
            b[l * 14 + 2 * i], b[l * 14 + 2 * i + 1] = k, o
    return b


def counts():
    return [r.choice([r.randrange(8), r.randrange(8), r.randrange(256)]) for _ in range(2)]


def setup(seed, sp, cn):
    if PART != 'input':         # (the pool world's restore put DGROUP back)
        e.write(DG[0], dgroup)
    e.write(CLASS, fill(seed * 16 + 1, 0x4a))
    e.write(PLAYER, fill(seed * 16 + 2, 0x400))
    e.write(DESC[0], fill(seed * 16 + 5, DESC[1]))
    e.write(SCREEN, bytes(64000))
    e.write(BACK, fill(seed * 16 + 3, 64000))
    e.write(PICS, fill(seed * 16 + 4, 0x400))
    e.w32(0x195bec, CLASS)
    e.w32(0x195be0, PLAYER)
    e.w32(0x195c44, WORK)
    e.w32(0x143550, SCREEN)
    e.w32(0x190df4, BACK)
    for k, a in enumerate((0x190e00, 0x190dfc, 0x190dec, 0x190de4)):
        e.w32(a, PICS + k * 0x100)
    e.write(SPECIALS, bytes(sp))
    e.w8(COUNT, cn[0])
    e.w8(COUNT + 1, cn[1])
    e.w32(emu.RAND_SEED, seed)
    calls.clear()


def digests():
    return ' '.join('%08x' % fnv(e.read(a, n)) for a, n in
                    (DG, (CLASS, 0x4a), (PLAYER, 0x400), DESC, (SCREEN, 64000)))


def run(kind, n, seed, sp, cn, args, addr, regs, script=((), ())):
    leakcheck.fresh(e)
    setup(seed, sp, cn)
    for a, size, v in args:
        (e.w8 if size == 1 else e.w16 if size == 2 else e.w32)(a, v)
    polls[:] = list(script[0])
    buttons[:] = list(script[1])
    head = '%s %d %x %s %x %x %s %x %x %x %x | %s ; %s' % (
        kind, n, seed, bytes(sp).hex(), cn[0], cn[1],
        ','.join('%x:%d:%x' % a for a in args) or '-',
        addr, regs.get('eax', 0), regs.get('edx', 0), regs.get('ebx', 0),
        ','.join('%d' % v for v in script[0]) or '-', ','.join('%d' % v for v in script[1]) or '-')
    try:
        ret = e.call(addr, **regs)
    except emu.Hang:
        if stop_at[0] is None:
            raise
        ret = 0
    except emu.Fault:
        print(head, '| fault |', digests(), '|', ' ; '.join(calls))  # the state at the fault
        return
    print(head, '| %x |' % ret, digests(), '|', ' ; '.join(calls))


def rarg():
    return dict(eax=r.choice([r.randrange(8), r.randrange(16), r.getrandbits(32)]),
                edx=r.choice([0, 1, r.getrandbits(32)]))


def mouse_y():
    return r.choice([r.randrange(0x20, 0xb0), r.randrange(0x10000)])


def input_cases():
    """PART 'input': NCASES cases, each a skill slot's menu (53B51.., 540F9)
    or the specials page with a pick open (54526 -> 54484), its menu
    loops running the real 425F2 each frame. Then an aim block (its own
    stream, AIMS cases): the specials page's pick with a kind that has
    options, and either
    - "let go" (action 1Eh) bound to the mouse's bit 1 with a held spell
      past memory, the bit set by the mouse only once the second menu's
      first frame is past - the fault comes inside the second menu; or
    - the recast key through spell 5Ch (the werebeast's change, 67027),
      the player's state and last change planted and in half a
      lycanthropy (a kind-0Bh child of the player, record 65h/66h)."""
    global r
    for n in range(NCASES + AIMS):
        aim = n >= NCASES
        if n == NCASES:
            r = random.Random(SEED * 1000 + 2)
        pw.restore()
        player = pw.player()
        # a spellbook (an item, +67h/+69h = 1Bh/0) holding one spell
        book = pw.child(player, 0x70)
        bspell = pw.child(book, 0x59)
        seed = r.getrandbits(32)
        sp, cn = specials(), [r.randrange(7), r.randrange(7)]
        if aim:
            cases_aimed(n, player, book, bspell, seed, sp, cn)
            continue
        if r.random() < 0.5:
            slot = r.randrange(12)
            kind, addr = 'skill', 0x53b51 + 0x32 * slot
            args = [(CLASS + 0x10 + i, 1, r.choice([0xff, r.randrange(35), r.randrange(35)])) for i in range(12)]
            script = [-1] * r.randrange(4) + [r.choice([r.randrange(20), r.randrange(30)])]
        else:
            page = r.choice([2, 3])
            kinds = ADV_KINDS if page == 2 else DIS_KINDS
            k = r.randrange(kinds)
            o = r.randrange(max(OPTS[page - 2][k], 1))
            kind, addr = 'page', 0x54526
            args = [(0x190d76, 2, page | 0x10), (0x190d82, 2, page - 2), (0x12ac06, 2, mouse_y()),
                    (0x12da44, 2, r.choice([7, 8, 9])), (0x190e0c, 4, ADV_NAMES if page == 2 else DIS_NAMES)]
            script = [-1] * r.randrange(4) + [r.choice([k, k, -2])]
            script += [-1] * r.randrange(3) + [r.choice([o, o, -2])]
        w = inputcase.writes(r)
        if r.random() < 0.15:   # the input's early return: a screen up
            w.append((r.choice([0x196272, 0x196274]), 1, 1))
        if r.random() < 0.3:
            # the recast key (action 1Dh) pressed through the book's spell
            sid = r.randrange(1, 0x5c)
            code = r.randrange(1, 0x58)
            w += [(0x195eb0 + 0x1d, 1, code), (0x142308 + code, 1, 1), (0x190484 + code, 1, 0),
                  (0x142325, 1, 0), (0x196272, 1, 0), (0x196274, 1, 0), (0x195d60, 4, 0),
                  (0x195b40, 4, 0), (0x195b48, 4, 0), (0x185c14, 2, r.choice([sid, sid, 0xffff])),
                  (book, 1, 2), (book + 0x67, 2, 0x1b), (book + 0x69, 2, 0), (bspell, 1, 9),
                  (bspell + 0x90, 1, sid), (bspell + 0x4e, 1, r.choice([0, 0, 1, 2, 5])),
                  (0x195f62, 2, r.choice([0, 5, 30])), (0x1959fc, 4, r.choice([0, 0, 10, 100])),
                  (PLAYER + 0x8d, 2, r.choice([0, 50, 500])), (0x19629a, 1, r.choice([1, 1, 0])),
                  (PLAYER + 0x8a, 1, r.choice([0, 0, 1]))]
        if r.random() < 0.25:   # a held spell (aimed or touch) to let go
            held = pw.child(player, 0x59)
            e.w8(held, 9)
            # a third past memory: deleting it faults inside the input, so
            # the menu stops there
            obj = held if r.random() < 0.67 else 0x7fff0000
            w += [(r.choice([0x195b40, 0x195b48]), 4, obj), (0x195eb0 + 0x1e, 1, 0x2f),
                  (0x142308 + 0x2f, 1, 1)]
        else:
            held = 0
        finish(n, kind, addr, seed, sp, cn, args, w, script, [r.choice([0, 0, 1]) for _ in range(3)],
               (player, book, bspell, held, 0))


def cases_aimed(n, player, book, bspell, seed, sp, cn):
    """One case of input_cases' aim block."""
    page = r.choice([2, 3])
    kinds = ADV_KINDS if page == 2 else DIS_KINDS
    k = r.choice([j for j in range(kinds) if OPTS[page - 2][j]])
    o = r.randrange(OPTS[page - 2][k])
    args = [(0x190d76, 2, page | 0x10), (0x190d82, 2, page - 2), (0x12ac06, 2, mouse_y()),
            (0x12da44, 2, r.choice([7, 8, 9])), (0x190e0c, 4, ADV_NAMES if page == 2 else DIS_NAMES)]
    a = r.randrange(3)
    w = inputcase.writes(r)
    held = dis = 0
    if r.random() < 0.5:
        # the fault inside the second menu: "let go" on the mouse's bit 1,
        # clear until the second menu's first frame is past
        held = pw.child(player, 0x59)
        e.w8(held, 9)
        w += [(0x195eb0 + 0x1e, 1, 0xca), (0x12ac00, 1, 0), (0x196279, 1, 0), (0x196272, 1, 0),
              (0x196274, 1, 0), (r.choice([0x195b40, 0x195b48]), 4, r.choice([0x7fff0000, 0x7fff0000, held]))]
        script = [-1] * a + [k] + [-1] + [o]
        btns = [0] * (a + 1) + [1]
    else:
        # the werebeast's change through the recast key
        code = r.randrange(1, 0x58)
        w += [(0x195eb0 + 0x1d, 1, code), (0x142308 + code, 1, 1), (0x190484 + code, 1, 0),
              (0x142325, 1, 0), (0x196272, 1, 0), (0x196274, 1, 0), (0x195d60, 4, 0),
              (0x195b40, 4, 0), (0x195b48, 4, 0), (0x185c14, 2, 0x5c),
              (book, 1, 2), (book + 0x67, 2, 0x1b), (book + 0x69, 2, 0), (bspell, 1, 9),
              (bspell + 0x90, 1, 0x5c), (bspell + 0x4e, 1, r.choice([0, 0, 1, 2, 5])),
              (0x195f62, 2, r.choice([0, 0, 5])), (0x1959fc, 4, 0), (PLAYER + 0x8d, 2, r.choice([50, 500])),
              (0x19629a, 1, 1), (PLAYER + 0x8a, 1, 0),
              (PLAYER + 0x43, 1, r.choice([0, 7, 8, 9, 0xff])),
              (PLAYER + 0x201, 4, r.choice([0, 1, 0x4af, 0x4b0, 0x4b1, r.getrandbits(32)]))]
        if r.random() < 0.8:
            # nothing worn (the record's fill would be read as items), or
            # the book worn with enchantment 1Ah(3) - or a near miss
            w += [(PLAYER + 0x16f + 4 * i, 4, 0) for i in range(0x1b)]
            if r.random() < 0.3:
                w += [(PLAYER + 0x16f + 4 * r.randrange(0x1b), 4, book), (book + 0x8a, 2, r.choice([0x1a, 0x1a, 0x19])),
                      (book + 0x8c, 2, r.choice([3, 3, 2]))]
        if r.random() < 0.5:
            dis = pw.child(player, 0x59)
            e.w8(dis, 0xb)
            w += [(dis + 0x47, 1, r.choice([0x65, 0x66]))]
        script = [-1] * a + [r.choice([k, -2])] + [-1] * r.randrange(2) + [o]
        btns = [0] * 6
    finish(n, 'page', 0x54526, seed, sp, cn, args, w, script, btns, (player, book, bspell, held, dis))


def finish(n, kind, addr, seed, sp, cn, args, w, script, btns, objs):
    """Set the case up, run it, print its line."""
    setup(seed, sp, cn)
    # the werebeast's last change: drawn as minutes before the clock
    w = [(a, s, (e.u32(0x195bf4) - v) if a == PLAYER + 0x201 else v) for a, s, v in w]
    for a, size, v in args:
        (e.w8 if size == 1 else e.w16 if size == 2 else e.w32)(a, v)
    for a, size, v in w:
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))
    polls[:] = script
    buttons[:] = btns
    head = '%s %d %x %s %x %x %s %x 0 0 0 | %s ; %s' % (
        kind, n, seed, bytes(sp).hex(), cn[0], cn[1], ','.join('%x:%d:%x' % a for a in args),
        addr, ','.join('%d' % v for v in script), ','.join('%d' % v for v in btns))
    inside['input'] = False     # (a fault inside 425F2 never got back)
    try:
        ret, out = e.call(addr, budget=20_000_000), 'ok'
    except emu.GameExit:
        ret, out = 0, 'exit'
    except emu.Hang:
        ret, out = 0, 'hang'
    except emu.Fault:
        ret, out = 0, 'fault'
    digs = '%s %08x %x %08x %08x' % (digests(), fnv(e.read(0x1000000, pw.d.arena - 0x1000000)), pw.d.arena,
                                   fnv(e.read(0x142308, 0x300)), fnv(e.read(0x12ac00, 0x1000)))
    print(head, '| %s %x |' % (out, ret & 0xffffffff), digs, '|', ' ; '.join(calls) or '-', '|',
          ' '.join('%x:%d:%x' % (a, s, v & ((1 << (8 * s)) - 1)) for a, s, v in w), '|',
          ' '.join('%x' % o for o in objs))


if PART == 'input':
    input_cases()
    sys.exit(0)

n = 0
for _ in range(400):            # 54DC5 difficulty
    n += 1
    hp = r.choice([8, r.randrange(1, 40), r.randrange(256)])
    seed = r.getrandbits(32)
    run('diff', n, seed, specials(), counts(), [(CLASS + 0x34, 1, hp)], 0x54dc5, {})
for addr in (0x551b1, 0x553b2):  # apply / clear a special
    for _ in range(300):
        n += 1
        a = rarg()
        a['eax'] = r.choice([r.randrange(7), r.randrange(8)])
        sp = specials()
        if r.random() < 0.15:   # the kinds past the menus' lists (only junk reaches them)
            sp[a['eax'] * 2 % 28] = r.choice([11, 12, 10])
        run('flag', n, r.getrandbits(32), sp, counts(),
            [(0x190d82, 2, r.choice([0, 1, 0, 1, 2]))], addr, dict(eax=a['eax'], edx=a['edx']))
for _ in range(300):            # 549DB duplicate, 555E5 conflict
    n += 1
    sp = specials()
    if r.random() < 0.5:        # plant a duplicate of an earlier entry at the count
        l, c = r.randrange(2), r.randrange(1, 7)
        j = r.randrange(c)
        sp[l * 14 + 2 * c: l * 14 + 2 * c + 2] = sp[l * 14 + 2 * j: l * 14 + 2 * j + 2]
        cn = [c, c] if r.random() < 0.5 else [c, r.randrange(8)]
        run('dup', n, r.getrandbits(32), sp, cn, [], 0x549db, dict(eax=l))
    else:
        run('dup', n, r.getrandbits(32), sp, counts(), [], 0x549db, dict(eax=r.randrange(2)))
for _ in range(300):
    n += 1
    run('conf', n, r.getrandbits(32), specials(), counts(), [], 0x555e5,
        dict(eax=r.choice([0, 1, 0, 1, 5]), edx=r.choice([0, 1, 6, 7, r.randrange(12)]),
             ebx=r.choice([r.randrange(7), r.randrange(7), r.randrange(256), 0xffffffff])))
for _ in range(400):            # attribute trades: custom 5400B/54082, generation 9190C
    n += 1
    addr = r.choice([0x5400b, 0x54082, 0x9190c, 0x9190c])
    ticks = r.getrandbits(32)
    args = [(0x46c, 4, ticks), (0x190be8 if addr != 0x9190c else 0x190be4, 4,
                                r.choice([ticks - r.randrange(10), r.getrandbits(32)]) & 0xFFFFFFFF),
            (0x190d70, 2, r.choice([r.randrange(8), r.randrange(8), 0xffff])),
            (0x190d64, 2, r.choice([0, 1, r.randrange(20), 0xffff]))]
    attr = r.choice([10, 75, 100, 50, r.randrange(0x10000)])
    sel = args[2][2]
    if sel < 8:
        base = CLASS + 0x3a if addr != 0x9190c else PLAYER + 0x20
        args.append((base + 2 * sel, 2, attr))
        args.append((0x190ce4 + sel, 1, r.choice([attr - 1, attr, r.randrange(256)]) & 0xFF))
    run('attr', n, r.getrandbits(32), specials(), counts(), args, addr,
        dict(eax=r.choice([0x1e, 0x1f, 0])))
for _ in range(200):            # 5425C reputation slider, 543F9 leave the page
    n += 1
    if r.random() < 0.5:
        run('rep', n, r.getrandbits(32), specials(), counts(), [(0x12ac06, 2, mouse_y())], 0x5425c,
            dict(eax=r.choice([r.randrange(5), r.randrange(5), 0xffff])))
    else:
        reps = [r.randrange(-6, 7) for _ in range(4)]
        reps.append(-sum(reps) if r.random() < 0.6 else r.randrange(-6, 7))
        if r.random() < 0.3:    # sums whose low byte alone is 0
            reps[0] += r.choice([0x100, -0x100, 0x200])
        args = [(PLAYER + 0x91 + 2 * i, 2, v & 0xFFFF) for i, v in enumerate(reps)]
        run('rep', n, r.getrandbits(32), specials(), counts(), args, 0x543f9, {},
            ((), [r.choice([0, 1, 2]) for _ in range(r.randrange(3))]))
for _ in range(300):            # 539D2 accept
    n += 1
    args = [(CLASS + 0x1c, 1, r.choice([0, 0x41, 0x41, 0x41])),
            (0x190d64, 2, r.choice([0, 0, 0, 1, 0xffff])),
            (0x190d68, 2, r.choice([0x50, 0x51, 0x73, 0xa1, 0xa2, r.randrange(0x10000), 0x90]))]
    for i in range(12):
        args.append((CLASS + 0x10 + i, 1, 0xff if r.random() < 0.04 else r.randrange(35)))
    run('accept', n, r.getrandbits(32), specials(), counts(), args, 0x539d2, {})
for _ in range(300):            # 55748 description
    n += 1
    args = []
    if r.random() < 0.3:
        args.append((CLASS + 4, 2, r.choice([0x1400, 0x0400, 0x0800, 0x1000, 0x1800, 0x1c00])
                     | r.getrandbits(10)))
    run('desc', n, r.getrandbits(32), specials(), counts(), args, 0x55748, {})
for _ in range(200):            # 550D6 remove the hovered special
    n += 1
    run('remove', n, r.getrandbits(32), specials(), counts(),
        [(0x190d84, 2, r.choice([0xffff, r.randrange(7), r.randrange(7)])),
         (0x190d82, 2, r.choice([0, 1]))], 0x550d6, {}, ((), [r.choice([0, 1]) for _ in range(2)]))
for _ in range(250):            # 54526 the specials page: listing, or a pick
    n += 1
    page = r.choice([2, 3])
    picking = r.random() < 0.6
    lst = page - 2 if r.random() < 0.9 else 1 - (page - 2)
    kinds = ADV_KINDS if page == 2 else DIS_KINDS
    k = r.choice([r.randrange(kinds), r.randrange(kinds), r.randrange(kinds + 3)])
    opts = OPTS[page - 2][k] if k < kinds else 0
    o = r.randrange(max(opts, 1))
    sp = specials()
    cn = [r.randrange(7), r.randrange(7)]
    if r.random() < 0.1:
        cn[lst] = 7
    if r.random() < 0.4:        # a resistance-like pick against one already taken
        k = r.choice([0, 1] if page == 2 else [6, 7])
        o = r.randrange(7)
        other = r.randrange(2)
        cn[other] = max(cn[other], 1)
        j = r.randrange(cn[other])
        sp[other * 14 + 2 * j] = r.choice([0, 1] if other == 0 else [6, 7])
        sp[other * 14 + 2 * j + 1] = o
    script = [-1] * r.randrange(3) + [r.choice([k, k, k, -2])]
    script += [-1] * r.randrange(2) + [r.choice([o, o, -2])]
    args = [(0x190d76, 2, page | (0x10 if picking else 0)), (0x190d82, 2, lst),
            (0x12ac06, 2, r.choice([mouse_y(), 0x24 + r.randrange(-1, 15) * r.choice([7, 8, 9])])),
            (0x12da44, 2, r.choice([7, 8, 9])),
            (0x190e0c, 4, ADV_NAMES if page == 2 else DIS_NAMES)]
    run('page', n, r.getrandbits(32), sp, cn, args, 0x54526, {},
        (script, [r.choice([0, 0, 1]) for _ in range(3)]))
for _ in range(120):            # 53B51.. a skill slot's menu
    n += 1
    slot = r.randrange(12)
    args = [(CLASS + 0x10 + i, 1, r.choice([0xff, r.randrange(35), r.randrange(35)])) for i in range(12)]
    script = [-1] * r.randrange(3) + [r.choice([r.randrange(20), r.randrange(30), r.randrange(200)])]
    run('skill', n, r.getrandbits(32), specials(), counts(), args, 0x53b51 + 0x32 * slot, {},
        (script, [r.choice([0, 1]) for _ in range(2)]))
for _ in range(100):            # the set-ups of 52DC3 and 9063D
    n += 1
    if r.random() < 0.5:
        stop_at[0] = 'cust00i0.img'
        args = [(0x195c94, 1, r.choice([0, 0x43])), (0x147964, 1, r.randrange(256)),
                (0x1940d8, 1, r.randrange(256))]
        run('new', n, r.getrandbits(32), specials(), counts(), args, 0x52dc3, {})
    else:
        stop_at[0] = 'char00i0.img'
        args = []
        for _ in range(r.randrange(12)):
            args.append((PLAYER + 0x9d + 6 * r.randrange(35), 2, 0))
        for i in range(12):
            args.append((CLASS + 0x10 + i, 1, r.choice([r.randrange(35), r.randrange(35), r.randrange(256)])))
        run('new', n, r.getrandbits(32), specials(), counts(), args, 0x9063d, {})
    stop_at[0] = None
for _ in range(250):            # generate.c: roll, save, restore, row select; custom row select
    n += 1
    addr = r.choice([0x91a99, 0x91a99, 0x91c91, 0x91bfb, 0x91b80, 0x53e83])
    args = [(0x196279, 1, r.choice([0, 0, 0, 1])), (0x1aa41a, 1, r.choice([1, 4, 0xff, 8])),
            (0x1aa418, 1, r.choice([0, 1])), (0x12ac00, 1, r.randrange(4)),
            (0x190d64, 2, r.randrange(20))]
    for i in range(8):
        args.append((CLASS + 0x3a + 2 * i, 2, r.choice([50, r.randrange(10, 76), r.randrange(85, 100),
                                                        r.randrange(0x10000)])))
        args.append((0x190ce4 + i, 1, r.randrange(256)))
    run('gen', n, r.getrandbits(32), specials(), counts(), args, addr,
        dict(eax=r.choice([r.randrange(8), r.randrange(8), r.getrandbits(16)])))
for _ in range(60):             # page switches and pick helpers
    n += 1
    addr = r.choice([0x53de6, 0x53e24, 0x53e62, 0x54aaf, 0x54d75, 0x54ae0])
    args = [(0x190d76, 2, r.choice([2, 3, 0x12, 0x13])), (0x190d82, 2, r.choice([0, 1])),
            (0x12ac00, 1, r.randrange(2)), (0x190e0c, 4, r.getrandbits(32))]
    run('misc', n, r.getrandbits(32), specials(), counts(), args, addr, {},
        ((), [0]))
for _ in range(120):            # 54F81 / 54FC8 hit points per level (4..30)
    n += 1
    run('hp', n, r.getrandbits(32), specials(), counts(),
        [(CLASS + 0x34, 1, r.choice([4, 30, 8, r.randrange(256)])), (0x190d86, 2, r.choice([0, 0, 1, 0x14]))],
        r.choice([0x54f81, 0x54fc8]), {})
