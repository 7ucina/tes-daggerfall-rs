"""XnGine's init 4FDB8 (src/xninit.rs) and its table builders, against the
original on a booted session (tests/xninit.rs).

Usage: gen_xninit.py FALL.EXE GAME_DIR [seed] [n]

Lines (OP | args | plants | outcome | log | digests):
- init: 4FDB8 run whole after the plants (ADDR:HEX bytes, written on both
  sides first); entry EBX/ECX as args. The outcome is ok, exit N (the
  fatal box's 10 or an exit's code), fault or hang (the budget spent:
  compared on the outcome only); the log - each int 21h (21:AH) and int
  31h (31:AX) the init made, the timer waits (w:TICKS) and fatal boxes
  (box MSG) - goes in as its count and the fnv of its lines; the digests are fnv's of memory in 1 MB
  blocks (the stack's 3E0000..400000 left out: the port keeps no stack).
- load TABLES NAME DEST: C0E24 (after 6D4DD when TABLES); [C0BA8], the
  path at C0B52 and the memory blocks.
- kbd EBX ECX: 142700 (the int 9 handler) with [1893D6] planted.
- view X Y W H FX FY: 12A2D0 then 12A274; digests of the pages they write.
- focal FX FY: 12A274 alone.
- digits V WIDTH: 153900 into 3F0000; the 16 bytes there.
- drawers MODE: 12A254; the five dwords at 12A009 and [CEA48].
- path NAME: C0ED0 (the data directory planted); the 60h bytes at C0B52.
- normal A B C: 14BDF7; EAX EDX EBX after.
- align V A, shrow, rng K, marks/smap/stars/joy/noise/jitter S (S the
  fill of 300000..320000), font S N SLOT: 4ED36's XnGine pieces (CE66C,
  C9EA7, 153990, C9EB2, CDC4B, C9BF7, 152BDC, C5200, 12F500, 12DB28 then
  12DB50); the values or page digests they write.
Unchecked here: the out-of-memory exits (a malloc failing).
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from unicorn.x86_const import UC_X86_REG_EIP  # noqa: E402

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

exe, game = sys.argv[1], sys.argv[2]
seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
N = int(sys.argv[4]) if len(sys.argv) > 4 else 400
N2 = 120
r = random.Random(seed)

e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
log = []

orig21, orig31 = d._int21, d._int31


def mine():
    """An interrupt the port makes through XnHooks: from XnGine's code, or
    from the runtime's _dos_getvect/_dos_setvect (A1272, A970F) 142700
    calls. The runtime's own (malloc, the disk walk's find-first/next, the
    palette load's reads) go through the port's clib model instead."""
    eip = e.uc.reg_read(UC_X86_REG_EIP)
    return eip >= 0xC0000 or 0xA1272 <= eip < 0xA12A6 or 0xA970F <= eip < 0xA973A


# What each interrupt's log line carries besides its function: the
# registers that function reads (tests/xninit.rs makes the same lines).
ARGS21 = {0x3D: 'al edx', 0x3F: 'bx cx edx', 0x3E: 'bx', 0x42: 'al bx cx dx', 0x25: 'al dx', 0x35: 'al'}
ARGS31 = {0x100: 'bx', 0x101: 'dx', 0x2: 'bx', 0x6: 'bx', 0x202: 'bl', 0x203: 'bl cx edx', 0x300: 'bl cx edi',
          0x600: 'bx cx si di', 0x800: 'bx cx si di'}


def regs(names):
    out = []
    for n in names.split():
        v = e.reg('e' + n[0] + ('x' if n[1] in 'lx' else n[1]) if len(n) == 2 else n)
        if n == 'al' or n == 'bl':
            v &= 0xFF
        elif len(n) == 2:
            v &= 0xFFFF
        out.append('%x' % v)
    return ':'.join(out)


def int21(ah, al, eax):
    if mine():
        a = ARGS21.get(ah)
        log.append('21:%x' % ah + (':' + regs(a) if a else ''))
    orig21(ah, al, eax)


def int31(ax):
    if mine():
        a = ARGS31.get(ax)
        log.append('31:%x' % ax + (':' + regs(a) if a else ''))
    orig31(ax)


d._int21, d._int31 = int21, int31


def wait(m):
    log.append('w:%x' % m.reg('eax'))
    e.w32(0x46C, (e.u32(0x46C) + m.reg('eax')) & 0xFFFFFFFF)


e.stub(0xCE918, wait)
e.fatal_box('box', log)
# the game's divide-error handler (docs/HARNESS.md's DIV0) on the star
# field's two `div cx`, which functions.tsv (the division sites) misses.
# Both are 66 F7 F1: the handler skips 2 bytes and resumes on the F1, an
# ICEBP, whose #DB the extender's default handler returns from at the
# next instruction - unicorn can't run F1, so it is stepped over here.
STAR_DIVS = [0xC9C1C, 0xC9C43]


def star_division(uc, addr, size, _):
    e._division(uc, addr, size, _)
    if uc.reg_read(UC_X86_REG_EIP) == addr + 2 and e.read(addr + 2, 1) == b'\xf1':
        uc.reg_write(UC_X86_REG_EIP, addr + 3)


def divisions():
    import capstone
    from unicorn import UC_HOOK_CODE
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    md.detail = True
    for a in STAR_DIVS:
        ins = next(md.disasm(e.read(a, 8), a))
        assert ins.mnemonic == 'div', hex(a)
        emu._SITES[a] = emu.Division(ins)
        e.uc.hook_add(UC_HOOK_CODE, star_division, begin=a, end=a)


divisions()
snap = dos.Snapshot(e, d)

STACK = (0x3E0000, 0x400000)
VIEW_PAGES = [(0xCE000, 0x1000), (0x120000, 0xB000), (0x13E000, 0x1000), (0x140000, 0x1000),
              (0x155000, 0x4000), (0x15B000, 0x1000)]


# left out of the digests: the emulator's stack, and the C start-up's
# stack leftovers below 1B6000h (the port's boot doesn't reproduce them,
# and the init doesn't touch them)
SKIP = [(0x1B5000, 0x1B6000), STACK]


def blocks():
    out = []
    for a in range(0, 0x2000000, 0x100000):
        b = bytearray(e.read(a, 0x100000))
        for lo, hi in SKIP:
            if a <= lo < a + 0x100000:
                b[lo - a:hi - a] = bytes(hi - lo)
        out.append('%08x' % fnv(bytes(b)))
    return ' '.join(out)


def pages(rs):
    return ' '.join('%08x' % fnv(e.read(a, n)) for a, n in rs)


def logged():
    """The log as 'COUNT DIGEST' (the disk tables' walk makes ~20000 DOS
    calls)."""
    return '%d %08x' % (len(log), fnv('\n'.join(log).encode()))


def plant(ps):
    for a, b in ps:
        e.write(a, b)
    return ' '.join('%x:%s' % (a, b.hex()) for a, b in ps) or '-'


def run(fn):
    """'ok', 'exit N', 'fault' or 'hang' (the budget spent) for a call."""
    e.exited = None
    k = len(d.log)
    try:
        fn()
    except emu.GameExit as x:
        return 'exit %s' % x
    except emu.Fault:
        return 'fault'
    except emu.Hang:
        # dos.py's int 21h 4Ch stops the run where it is
        ex = [x for x in d.log[k:] if x.startswith('exit ')]
        return ex[-1] if ex else 'hang'
    if getattr(e, 'exited', None):
        return 'exit %d' % e.exited
    return 'ok'


DIRS = ['', '', '', 'c:\\dagger\\arena2\\', 'c:\\dagger\\arena2', 'c:\\nope\\', 'ARENA2\\', 'x' * 0x4E + '\\',
        'y' * 0x60]


def word(choices):
    v = r.choice(choices)
    return v if v is not None else r.getrandbits(32)


def init_case():
    ebx, ecx = r.getrandbits(32), r.getrandbits(32)
    ps = [(0x417, bytes([r.getrandbits(8)])), (0x46C, r.getrandbits(32).to_bytes(4, 'little'))]
    for a in (0x142306, 0x149D86):
        if r.random() < 0.3:
            ps.append((a, bytes([r.choice([1, 1, 2, 0xFF])])))
    if r.random() < 0.3:
        ps.append((0x14291F, r.choice([1, 3, 0x13, r.getrandbits(32)]).to_bytes(4, 'little')))
    if r.random() < 0.5:
        for a in (0xCEA28, 0xCEA2C, 0xCEA30, 0xCEA34):
            v = word([0, 1, 0xA0, 0x4D, 0x140, 0xC8, 0x7FFFFFFF, 0xFFFFFFFF, None, None])
            ps.append((a, v.to_bytes(4, 'little')))
    if r.random() < 0.5:
        # positive: 0 or less makes the malloc fail, an out-of-memory exit
        # through clean-ups the port calls by address (unchecked)
        v = r.choice([1, 0x10, 0x90, 0x1000, 0x1E8480, 0x1E8481, 0x7FFFFFFF, r.randrange(1, 0x200000)])
        ps.append((0xC2346, v.to_bytes(4, 'little')))
    if r.random() < 0.25:
        # long names run disk.c's walk off its stack buffer: path_case only
        dd = r.choice(DIRS[:7])
        ps.append((0x1917E4, dd.encode() + b'\0'))
    pl = plant(ps)
    out = run(lambda: e.call(0x4FDB8, ebx=ebx, ecx=ecx, budget=100_000_000))
    if os.environ.get('XNINIT_DUMP'):
        open('%s.%d' % (os.environ['XNINIT_DUMP'], CASE[0]), 'wb').write(e.read(0, 0x2000000))
    return 'init | %x %x | %s | %s | %s | %s' % (ebx, ecx, pl, out, logged(), blocks())


def kbd_case():
    # 142700 alone: [1893D6] (the C runtime's extender type) picks A1272's
    # and A970F's DOS calls; planting it for a whole init would send the
    # runtime's own allocations elsewhere
    ps = [(0x1893D6, bytes([r.choice([0, 1, 2, 5, 8, 9])])), (0x142306, bytes([r.choice([0, 0, 1, 2, 0xFF])])),
          (0x188A42, bytes([r.getrandbits(8)])), (0x188ACB, bytes([r.choice([0, 1, 2])])),
          (0x188AC3, bytes([r.getrandbits(8)])), (0x1AD3D0, r.getrandbits(16).to_bytes(2, 'little'))]
    pl = plant(ps)
    ebx, ecx = r.getrandbits(32), r.getrandbits(32)
    out = run(lambda: e.call(0x142700, ebx=ebx, ecx=ecx))
    return 'kbd | %x %x | %s | %s | %s | %s' % (ebx, ecx, pl, out, ' '.join(log) or '-',
                                                pages([(0x142000, 0x1000), (0x188000, 0x1000), (0x1AD000, 0x1000)]))


# focal length and centre pairs where fx² + 1 + x² is a square: 14BDF7's
# root crosses there if the middle term changes
NEAR = [(fx, x) for fx in range(1, 60) for x in range(1, 400)
        if int((fx * fx + x * x + 1) ** 0.5) ** 2 == fx * fx + x * x + 1]


LOAD_NAMES = {'light': 0x13652F, 'shade': 0x136525, 'pal': 0x175214}


def load_case():
    # C0E24 alone: the length counter planted (each load starts it at 0),
    # dest 0 (a new block of the file's length) or a buffer, the disk
    # tables built first or not (then the path isn't resolved)
    tables = r.random() < 0.8
    nm = r.choice(['light', 'shade', 'pal', 'missing'])
    dest = r.choice([0, 0x300000])
    ps = [(0xC0BA8, r.getrandbits(32).to_bytes(4, 'little'))]
    if nm == 'missing':
        ps.append((0x3F0000, b'nope.dat\0'))
    pl = plant(ps)
    name = LOAD_NAMES.get(nm, 0x3F0000)
    out = run(lambda: (e.call(0x6D4DD) if tables else None, e.call(0xC0E24, eax=name, edx=dest)))
    return 'load | %x %x %x | %s | %s | %s | %x %s %s' % (
        int(tables), name, dest, pl, out, logged(), e.u32(0xC0BA8), e.read(0xC0B52, 0x60).hex(), blocks())


def view_case():
    x, y, w, h = (word([0, 1, 0xA0, 0x4D, 0x140, 0xC8, 0x80000000, None, r.randrange(0x400)]) for _ in range(4))
    fx, fy = (word([0, 1, 0x40, 0x41, 0xC8, 0xB4, 0x80000000, None, r.randrange(1, 0x400)]) for _ in range(2))
    if r.random() < 0.3:
        fx, x = r.choice(NEAR)
    out = run(lambda: (e.call(0x12A2D0, eax=x, edx=y, ebx=w, ecx=h), e.call(0x12A274, eax=fx, edx=fy)))
    return 'view | %x %x %x %x %x %x | - | %s | - | %s' % (x, y, w, h, fx, fy, out, pages(VIEW_PAGES))


def focal_case():
    fx, fy = (word([0, 1, 0x40, 0x41, 0xC8, 0xB4, 0x80000000, None, r.randrange(1, 0x400)]) for _ in range(2))
    out = run(lambda: e.call(0x12A274, eax=fx, edx=fy))
    return 'focal | %x %x | - | %s | - | %s' % (fx, fy, out, pages(VIEW_PAGES))


def digits_case():
    v = word([0, 1, 9, 10, 99, 100, 999, 1000, 0x80000000, 0xFFFFFFFF, None, r.randrange(100000)])
    width = r.choice([0, 1, 2, 3, 3, 4, 5, 6])
    e.write(0x3F0000, bytes(16))
    out = run(lambda: e.call(0x153900, eax=v, edx=0x3F0000, ebx=width))
    return 'digits | %x %x | - | %s | - | %s' % (v, width, out, e.read(0x3F0000, 16).hex())


def drawers_case():
    mode = r.choice([0, 4, 8, 0xC, 0x10, 0x14, 0x18, 0x1C, 0x20, 1, 2, 3, r.randrange(0x40)])
    out = run(lambda: e.call(0x12A254, eax=mode))
    v = ' '.join('%x' % e.u32(0x12A009 + 4 * i) for i in range(5))
    return 'drawers | %x | - | %s | - | %s %x' % (mode, out, v, e.u32(0xCEA48))


def path_case():
    dd = r.choice(DIRS + ['a\\', 'z' * r.randrange(0x50)])
    nm = r.choice(['light.dat', 'shade.000', 'x', '', 'n' * r.randrange(0x60)])
    ps = [(0x1917E4, dd.encode() + b'\0'), (0x3F0000, nm.encode() + b'\0'), (0xC0B52, bytes([r.choice([0, 0x5C, 0x41])]))]
    pl = plant(ps)
    out = run(lambda: e.call(0xC0ED0, edx=0x3F0000))
    return 'path | - | %s | %s | - | %s' % (pl, out, e.read(0xC0B52, 0xD0).hex())


def normal_case():
    a, b, c = (word([0, 1, 0xFFFFFFFF, 0x7FFFFFFF, 0x80000000, 0x10000, 0xC8, 0xA0, None, r.randrange(-0x400, 0x400) & 0xFFFFFFFF])
               for _ in range(3))
    out = run(lambda: e.call(0x14BDF7, eax=a, edx=b, ebx=c))
    return 'normal | %x %x %x | - | %s | - | %x %x %x' % (a, b, c, out, e.reg('eax'), e.reg('edx'), e.reg('ebx'))


OPS = [(init_case, 1), (load_case, 0.5), (kbd_case, 2), (view_case, 4), (focal_case, 2), (digits_case, 3), (drawers_case, 1), (path_case, 3),
       (normal_case, 4)]
weights = [w for _, w in OPS]
def loadsyn_case():
    # C0E24 on a file of a chosen size (made in the DOS model): sizes at
    # the reads' FFFFh step, so the short read is aimed
    size = r.choice([0, 1, 0xFFFE, 0xFFFF, 0x10000, 0x1FFFD, 0x1FFFE, 0x1FFFF])
    dest = r.choice([0, 0x300000])
    d.files[d.key('\\SYNTH.DAT')] = bytearray((i * 7 + size) & 0xFF for i in range(size))
    e.write(0x3F0000, b'synth.dat\0')
    out = run(lambda: e.call(0xC0E24, eax=0x3F0000, edx=dest))
    return 'loadsyn | %x %x | - | %s | %s | %x %s %s' % (
        size, dest, out, logged(), e.u32(0xC0BA8), e.read(0xC0B52, 0x60).hex(), blocks())


def near_normal_case():
    # 14BC34's borrow: (a, b, c) = 10000h each sums to 3 * 2^32, and the
    # candidate 2^17's square is 2^32 more with equal low dwords
    a, b, c = (r.choice([0x10000, 0xFFFF0000]) for _ in range(3))
    if r.random() < 0.3:
        a, b, c = (r.choice([0x10000, 0xFFFF0000, 0x8000, r.randrange(0x20000)]) for _ in range(3))
    out = run(lambda: e.call(0x14BDF7, eax=a, edx=b, ebx=c))
    return 'normal | %x %x %x | - | %s | - | %x %x %x' % (a, b, c, out, e.reg('eax'), e.reg('edx'), e.reg('ebx'))


CASE = [0]
for n in range(N):
    CASE[0] = n
    snap.restore()
    # the load op's buffer is outside the snapshot's ranges: the case's to reset
    e.write(0x300000, bytes(0x40000))
    del log[:]
    fn = OPS[0][0] if n < 40 else r.choices([f for f, _ in OPS[1:]], weights[1:])[0]
    print(fn(), flush=True)


# aim block 1 (its own stream, after the cases above, which it leaves as they were)
r = random.Random(seed * 1000 + 1)
for n in range(60):
    CASE[0] = N + n
    snap.restore()
    del log[:]
    e.write(0x300000, bytes(0x40000))
    print((loadsyn_case if n < 36 else near_normal_case)(), flush=True)


# aim block 2 (own stream): the XnGine pieces of the game's init 4ED36
FILL = 0x300000, 0x20000


def fill(s):
    # the same pattern tests/xninit.rs makes: (i * 9E3779B1h + s) >> 13
    e.write(FILL[0], bytes((((i * 0x9E3779B1 + s) & 0xFFFFFFFF) >> 13) & 0xFF for i in range(FILL[1])))


def dw(v):
    return (v & 0xFFFFFFFF).to_bytes(4, 'little')


def piece_case():
    op = r.choice(['align', 'shrow', 'rng', 'marks', 'smap', 'stars', 'stars', 'stars', 'joy', 'noise', 'jitter', 'font', 'font'])
    seedv = word([0, 1, 0x1002, 0x1003, 0xFFFF, 0x10000, None, r.randrange(0x1003)])
    if op == 'align':
        v, a = word([0, 1, 0xFFFFFFFF, 0x7FFFFFFF, None]), r.choice([1, 2, 4, 0x10, 0x1000, 0, 3])
        out = run(lambda: e.call(0xCE66C, eax=v, edx=a))
        return 'align | %x %x | - | %s | - | %x' % (v, a, out, e.reg('eax'))
    if op == 'shrow':
        pl = plant([(0x136915, dw(word([0, 0x300000, None])))])
        out = run(lambda: e.call(0xC9EA7))
        return 'shrow | - | %s | %s | - | %x' % (pl, out, e.reg('eax'))
    if op == 'rng':
        k = r.randrange(1, 6)
        pl = plant([(0x153800, dw(seedv))])
        out = run(lambda: [e.call(0x153990) for _ in range(k)])
        return 'rng | %x | %s | %s | - | %x %x' % (k, pl, out, e.reg('eax'), e.u32(0x153800))
    s = r.getrandbits(32)
    fill(s)
    if op in ('marks', 'smap'):
        a = r.choice([0x300000, 0x300004, 0x300100])
        b = r.choice([0x310000, 0x300080, 0x3000FF, 0x303000, 0x302F00])
        pl = plant([(0x136915, dw(a)), (0x195D18, dw(b))])
        out = run(lambda: e.call(0xC9EB2) if op == 'marks' else e.call(0xCDC4B, eax=b))
        return '%s | %x | %s | %s | - | %s' % (op, s, pl, out, pages([FILL]))
    if op == 'stars':
        w = [word([0, 1, 0x14, 0x15, 0x13F, 0xC7, 0xFFFF, None, r.randrange(0x200)]) for _ in range(4)]
        # zero divisors (the handler's remainder 0), one axis or both
        if r.random() < 0.35:
            w[3] = (w[1] + 0x14) & 0xFFFF
        if r.random() < 0.35:
            w[2] = w[0]
        pl = plant([(0x153800, dw(seedv)), (0x142940, dw(w[0])), (0x142944, dw(w[1])), (0x142948, dw(w[2])),
                    (0x14294C, dw(w[3]))])
        out = run(lambda: e.call(0xC9BF7))
        return 'stars | %x | %s | %s | - | %s %x' % (s, pl, out, pages([(0xC7000, 0x1000)]), e.u32(0x153800))
    if op == 'joy':
        pl = plant([(0x152A00, bytes(r.getrandbits(8) for _ in range(0x70)))])
        out = run(lambda: e.call(0x152BDC))
        return 'joy | %x | %s | %s | - | %s' % (s, pl, out, pages([(0x152000, 0x1000)]))
    if op in ('noise', 'jitter'):
        pl = plant([(0x153800, dw(seedv))])
        out = run(lambda: e.call(0xC5200 if op == 'noise' else 0x12F500))
        return '%s | %x | %s | %s | - | %s %x' % (op, s, pl, out, pages([(0xC4000, 0x2000), (0x12D000, 0x3000)]),
                                                  e.u32(0x153800))
    # font: 12DB28 (font N into slot), then 12DB50 selects the slot
    n, slot = r.choice([0, 1, 2, 3, 4, 4, 5, 0x10]), r.randrange(5)
    pl = plant([(0x153800, dw(seedv))])
    out = run(lambda: (e.call(0x6D4DD), e.call(0x12DB28, eax=n, edx=slot), e.call(0x12DB50, eax=slot)))
    return 'font | %x %x %x | %s | %s | %s | %s' % (s, n, slot, pl, out, logged(), blocks())


r = random.Random(seed * 1000 + 2)
for n in range(N2):
    CASE[0] = N + 60 + n
    snap.restore()
    del log[:]
    e.write(0x300000, bytes(0x40000))
    print(piece_case(), flush=True)

# the plain init harness/xninit.py runs (no plants, EBX = ECX = 0):
# tests/xninit.rs checks xninit::init_default against it
snap.restore()
del log[:]
e.write(0x300000, bytes(0x40000))
out = run(lambda: e.call(0x4FDB8, budget=100_000_000))
print('init | 0 0 | - | %s | %s | %s' % (out, logged(), blocks()), flush=True)
