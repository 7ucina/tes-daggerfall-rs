"""Opening and closing the bank and a book (src/bankscreen.rs open /
close, src/book.rs open / close, tests/bankbook.rs): 6B376, 6B510, 59B7B
and 59E2B run for real on a booted machine:
gen_bankbook.py FALL.EXE GAME_DIR [seed] [count].

Ops:
- bankopen: 6B376 with `forced` (a dword); the modes, the mouse's buttons
  [12AC00] (12B136 lets them go, logged), the screen [143550] (a buffer
  of random bytes, or one by the top of memory), the region and its
  records [195A04]. 6CB53 answers a buffer per load (logged with the
  name); 8E3F7 and 6B987 are logged; 12A2D0, A00AF and A1023 run.
- bankclose: 6B510; the key [142309] (the spin 6B51E lets it go,
  logged "release"), the settings word ([195BF8] bit 0: the large view),
  the five blocks - real heap blocks, 0, the freed mark or a stray
  address - and the knightly targets (6CB02: up to four, their objects'
  +34h put back).
- bookopen: 59B7B of a book number - one of the install's
  (ARENA2\\BOOKS\\BOK000nn.TXT), one past them, a negative word - read
  through the DOS model; 6CB53 and 69938 logged; the pages' pictures
  [199C2C] ([199D5E] of them) freed for real.
- bookclose: 59E2B of a handle that is no open file (0, negative, 63h,
  7FFFh): the spin 59E39 as the bank's, [1940D8] bit 80h (926AD logged).
- bookcycle: 59B7B then 59E2B on the book it opened, the key [142309]
  set between them (the op's third field).
A book's handle left open ([199D5A] 5..FFh after bookopen or bookcycle)
is closed again outside the case (both sides), so the DOS model's handles
stay as they were.

Line: bankbook n seed op arg | writes (addr:size:value) | calls | result
eax | digests: DGROUP, the heap, XnGine's view and its patched code
(C0000..160000), the buffers."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
r = random.Random(SEED)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600

LOADS, SCREEN, REGIONS, TARGETS, SETTINGS = 0x1F00000, 0x1F10000, 0x1F20000, 0x1F30000, 0x1F31000
SLOT = 0x100
FREED = 0x97979797
BOOKS = len([f for f in os.listdir(os.path.join(sys.argv[2], 'ARENA2', 'BOOKS')) if f.upper().startswith('BOK')])

calls = []
state = {'load': 0}


def load(m):
    at = LOADS + state['load'] * SLOT
    state['load'] += 1
    calls.append('6cb53 %x %x %x' % (m.reg('eax'), m.reg('edx'), at))
    m.set_reg('eax', at)


def mouse(m):
    calls.append('12b136')
    m.w8(0x12ac00, 0)


def release(uc, addr, size, _):
    # 6B51E / 59E39: cmp byte [142309], 0; jne - the keyboard interrupt
    # lets go of the key
    if e.u8(0x142309):
        calls.append('release')
        e.w8(0x142309, 0)


e.stub(0x6cb53, load)
e.stub(0x12b136, mouse)
e.record(0x8e3f7, '8e3f7', calls, regs=('eax', 'edx'))
e.record(0x6b987, '6b987', calls, regs=())
e.record(0x69938, '69938', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x926ad, '926ad', calls, regs=('eax', 'edx', 'ebx'))
e.fatal_box('E', calls)
e.uc.hook_add(UC_HOOK_CODE, release, begin=0x6b51e, end=0x6b51e)
e.uc.hook_add(UC_HOOK_CODE, release, begin=0x59e39, end=0x59e39)
e.uc.ctl_flush_tb()
# real heap blocks for the bank's and the book's pictures; made once,
# after boot, and kept by every case's restore
BLOCKS = [e.call(0xa00af, eax=0x40, edx=0x175cc4, ebx=0x59) for _ in range(6)]
# the disk tables as XnGine's init builds them (6D4DD) from Z.CFG's path,
# so the books (ARENA2\BOOKS) are found where the game finds them
HD_PATH = b'c:\\dagger\\arena2\\'
e.write(0x1917e4, HD_PATH + b'\0')
e.call(0x6d4dd, budget=200_000_000)


def case(n, aim=False):
    del calls[:]
    state['load'] = 0
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(LOADS, bytes(fill(seed ^ 1, 4 * SLOT)))
    e.write(SCREEN, bytes(fill(seed ^ 2, 0xfa00)))
    e.write(REGIONS, bytes(fill(seed ^ 3, 0x1000)))
    e.write(TARGETS, bytes(fill(seed ^ 4, 0x1000)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def ptr():
        return r.choice([BLOCKS[r.randrange(6)], BLOCKS[r.randrange(6)], 0, FREED, r.getrandbits(32)])

    op = r.choice(['bankopen', 'bankopen', 'bankclose', 'bankclose', 'bookopen', 'bookopen', 'bookclose', 'bookcycle',
                   'bookcycle'])
    w(0x196274, 1, r.choice([0, 0, 8, 8, 0xb, 0xf, r.getrandbits(8)]))
    w(0x19626f, 1, r.choice([0, 0xf, 0xf, 3, r.getrandbits(8)]))
    w(0x196272, 1, r.getrandbits(8))
    w(0x187ca8, 1, r.getrandbits(8))
    w(0x1940d8, 1, r.getrandbits(8))
    w(0x12ac00, 1, r.choice([0, 0, 1, 2, r.getrandbits(8)]))
    w(0x142309, 1, r.choice([0, 0, 1, r.getrandbits(8)]))
    w(0x143550, 4, SCREEN)
    w(0x196268, 1, r.getrandbits(8))
    w(0x195a04, 4, REGIONS + r.randrange(0, 0x100))
    w(0x195ac4, 4, r.getrandbits(32))
    w(0x195aa4, 4, r.getrandbits(32))
    w(0x195d38, 4, r.getrandbits(32))
    w(0x196288, 1, r.getrandbits(8))
    # what the opens clear or the closes read past: left set from before
    w(0x196269, 1, r.getrandbits(8))
    w(0x196289, 1, r.getrandbits(8))
    w(0x1a41e4, 4, r.getrandbits(32))
    w(0x1a413c, 4, r.getrandbits(32))
    w(0x1a41e0, 4, r.getrandbits(32))
    w(0x190d68, 2, r.getrandbits(16))
    w(0x199d60, 2, r.choice([0, 3, 0x7fff, 0x8000, 0xfffe, r.getrandbits(16)]))
    e.write(0x190fe4, bytes(fill(seed ^ 5, 0x800)))
    w(0x195bf8, 4, SETTINGS)
    w(SETTINGS, 2, r.getrandbits(16))
    for at in (0x1a4144, 0x195be8, 0x195b5c, 0x1a41e8, 0x1a4140, 0x199c6c):
        w(at, 4, ptr())
    # the knightly targets: entry +0 a pointer whose +5 is the object
    k = r.choice([0, 0, 1, 2, 4])
    w(0x1a41f3, 1, k)
    for i in range(k):
        ent = 0x1a3fac + 0x14 * i
        p = TARGETS + 0x40 * i
        w(ent, 4, p)
        w(p + 5, 4, TARGETS + 0x800 + 0x40 * i)
        w(ent + 0x10, 4, r.getrandbits(32))
    # the pages' pictures
    pics = r.choice([0, 0, 1, 3, 5])
    w(0x199d5e, 2, pics)
    for i in range(pics):
        w(0x199c2c + 4 * i, 4, ptr())
    arg = 0
    if op == 'bankopen':
        arg = r.choice([0, 0, 1, 1, 0x10000, r.getrandbits(32)])
    elif op in ('bookopen', 'bookcycle'):
        arg = r.choice([r.randrange(BOOKS), r.randrange(BOOKS), r.randrange(BOOKS), BOOKS, 0xffff, r.getrandbits(16)])
    elif op == 'bookclose':
        arg = r.choice([0, 0xffff, 0x63, 0x7fff])
        w(0x199d5a, 2, arg)
    if aim:
        # faults: the screen by the top of memory (the bank's copy), the
        # targets' objects or the pictures' list stray
        kind = r.choice(['screen', 'target', 'pictures'])
        if kind == 'screen':
            op = 'bankopen'
            arg = 1
            w(0x143550, 4, 0x1ff0000 + r.randrange(0, 0x10000))
        elif kind == 'target':
            op = 'bankclose'
            w(0x1a41f3, 1, 1)
            w(0x1a3fac, 4, r.choice([0x1fffffc, r.getrandbits(32)]))
        else:
            op = r.choice(['bookclose', 'bookcycle'])
            arg = 0x63 if op == 'bookclose' else r.randrange(BOOKS)
            if op == 'bookclose':
                w(0x199d5a, 2, arg)
            w(0x199d5e, 2, r.choice([1, 0x7fff, 0x8000]))
    # bookcycle: the key [142309] as the close comes (on the line's op)
    key = r.choice([0, 1]) if op == 'bookcycle' else None
    result = []
    try:
        if op == 'bankopen':
            v = e.call(0x6b376, eax=arg, budget=5_000_000)
            result.append('ok %x' % (v & 0xffffffff))
        elif op == 'bankclose':
            e.call(0x6b510, budget=5_000_000)
            result.append('ok')
        elif op == 'bookclose':
            e.call(0x59e2b, budget=5_000_000)
            result.append('ok')
        else:
            e.call(0x59b7b, eax=arg, budget=20_000_000)
            result.append('ok %x' % e.u16(0x199d5a))
            if op == 'bookcycle':
                e.w8(0x142309, key)
                e.call(0x59e2b, budget=5_000_000)
                result.append('ok')
    except emu.Fault:
        result.append('fault')
    except emu.Hang:
        result.append('hang')
    except emu.GameExit:
        result.append('exit')
    dig = [fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
           fnv(e.read(0xc0000, 0xa0000)), fnv(e.read(LOADS, 4 * SLOT)), fnv(e.read(TARGETS, 0x1000))]
    print('bankbook %d %x %s %x%s | %s | %s | %s | %s' % (
        n, seed, op, arg, '' if key is None else ' %x' % key, ' '.join(writes), ' ; '.join(calls) or '-',
        ' '.join(result),
        ' '.join('%08x' % v for v in dig)), flush=True)
    # a book's file left open closed again outside the case (the standard
    # handles 0..4 are never a book's)
    left = e.u16(0x199d5a)
    if op in ('bookopen', 'bookcycle') and 4 < left < 0x100:
        e.call(0xa3917, eax=left)


for n in range(count):
    case(n)
r = random.Random(SEED * 1000 + 1)
for n in range(count, count + 40):
    case(n, True)
