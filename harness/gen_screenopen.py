"""Opening and closing the character sheet and the logbook
(src/charsheet.rs open / close, src/logbook.rs open / key,
tests/screenopen.rs): 3B1F3, 3B436, 6A683 and 6A852 run for real on a
booted machine: gen_screenopen.py FALL.EXE GAME_DIR [seed] [count].

Each case: the creatures' count [195D7C], the modes [196274] / [19626F],
the points ([1940D9] bit 4, [190D64]), a player block (the attributes,
endurance, health, the raised-skill flags) and a class record (its hit
die), the three pictures' pointers - real heap blocks (A00AF), 0, the
freed mark 97979797h, or a stray address - and the key [142309]. 3B1F3
takes `forced` (0, 32h, other words; the high half ignored) and 42F0F's
answer; 6CB53 answers a buffer per load (a header of random width and
height; logged with it); 69938 and 3EC2A are logged; the wait for the key to be let go
(3B4AF) is answered by clearing [142309] once, logged "release". The
random draws 7D6AE, the copy A1023, 3C5A4 and the free A0024 run for real.
The logbook's ops (logopen, logkey): its modes, `forced` (a dword), the
copy page [1A3FA4], [1940D8] bit 20h (opened from the sheet) and the
background; 6ABA8 (the entries gathered) and 6B0ED (back from the copy
page) are logged, as is 3B1F3 when 6A852 calls it; its key wait (6A86A)
as 3B436's.

Line: screenopen n seed op forced | writes (addr:size:value) | answers |
calls | result eax | digests: DGROUP, the heap, the player block, the
pictures' buffers."""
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

PLAYER, CLASS, LOADS, SRCOBJ = 0x1F00000, 0x1F01000, 0x1F10000, 0x1F20000
SLOT = 0x100
FREED = 0x97979797

calls = []
state = {'key': 0, 'load': 0}


def key(m):
    calls.append('42f0f %x' % m.reg('eax'))
    m.set_reg('eax', state['key'])


def load(m):
    at = LOADS + state['load'] * SLOT
    if state['top'] and state['load'] == 1:
        at = 0x1fffffc  # the frame picture's height past the top
    state['load'] += 1
    calls.append('6cb53 %x %x %x' % (m.reg('eax'), m.reg('edx'), at))
    m.set_reg('eax', at)


def release(uc, addr, size, _):
    # 3B4AF: cmp byte [142309], 0; jne 3B4AF - the keyboard interrupt
    # lets go of the key
    if e.u8(0x142309):
        calls.append('release')
        e.w8(0x142309, 0)


e.stub(0x42f0f, key)
e.stub(0x6cb53, load)
e.record(0x69938, '69938', calls, regs=('eax', 'edx', 'ebx'))
e.record(0x3ec2a, '3ec2a', calls, regs=('eax', 'edx'))
e.fatal_box('E', calls)
e.uc.hook_add(UC_HOOK_CODE, release, begin=0x3b4af, end=0x3b4af)
e.uc.hook_add(UC_HOOK_CODE, release, begin=0x6a86a, end=0x6a86a)
e.record(0x6aba8, '6aba8', calls, regs=())
e.record(0x6b0ed, '6b0ed', calls, regs=())


def sheet(m):
    # 3B1F3 runs for real but where 6A852 reopens the sheet
    if m.u32(m.reg('esp')) != 0x6a8ea:
        return emu.PASS
    calls.append('3b1f3 %x' % m.reg('eax'))
    m.set_reg('eax', 0)


e.stub(0x3b1f3, sheet)
e.uc.ctl_flush_tb()
# real heap blocks for the pictures (as an open sheet left them); made
# once, after boot, and kept by every case's restore
BLOCKS = [e.call(0xa00af, eax=0x40, edx=0x170c67, ebx=0x99) for _ in range(3)]
snap = None


def case(n, aim=False, edge=False):
    del calls[:]
    state['load'] = 0
    state['top'] = False
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    e.write(PLAYER, bytes(fill(seed ^ 1, 0x200)))
    e.write(CLASS, bytes(fill(seed ^ 2, 0x40)))
    e.write(LOADS, bytes(fill(seed ^ 3, 3 * SLOT)))
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    op = r.choice(['open', 'open', 'open', 'close', 'close', 'logopen', 'logopen', 'logkey', 'logkey'])
    w(0x195be0, 4, PLAYER)
    w(0x195bec, 4, CLASS)
    w(0x195aa4, 4, SRCOBJ)
    w(0x195d7c, 4, r.choice([0, 0, 0, 0, 1, 3, -1, r.getrandbits(32)]))
    w(0x196274, 1, r.choice([0, 0, 0, 3, 3, 8, 0xe, r.getrandbits(8)]))
    w(0x19626f, 1, r.choice([0, 3, 3, 5, 0xe, 0xe, r.getrandbits(8)]))
    w(0x1940d8, 1, r.getrandbits(8))
    w(0x1a3fa4, 4, r.choice([0, 0, 1, 0x10000, r.getrandbits(32)]))
    w(0x1a3fa0, 4, r.getrandbits(32))
    w(0x195d94, 4, r.getrandbits(32))
    w(0x187ca8, 1, r.getrandbits(8))
    w(0x1940d9, 1, r.getrandbits(8))
    w(0x19626c, 1, r.getrandbits(8))
    w(0x196272, 1, r.getrandbits(8))
    w(0x190d64, 2, r.choice([0, 0, 1, 5, 0x1e, r.getrandbits(16)]))
    # the attributes: summing about 800 either side
    base = r.choice([95, 100, 101, 99, 50, r.randrange(0, 200)])
    flat = r.random() < 0.3  # all equal: 100 sums to exactly 800
    for i in range(8):
        w(PLAYER + 0x20 + 2 * i, 2, base if flat else r.choice([base, base, base + 1, base - 1, r.getrandbits(16)]))
    w(PLAYER + 0x28, 2, r.choice([40, 55, 70, 99, 0, r.getrandbits(16)]))
    w(CLASS + 0x34, 1, r.choice([8, 10, 12, 16, 20, 0, 1, r.getrandbits(8)]))
    for k in range(3):
        hdr = LOADS + k * SLOT
        w(hdr + 4, 2, r.choice([0x40, 0x41, 0x60, 0, 1, r.getrandbits(16)]))
        w(hdr + 6, 2, r.choice([0x20, 0x21, 0x48, 0, 1, r.getrandbits(16)]))
    for k, at in enumerate((0x195be8, 0x199638, 0x195b5c)):
        w(at, 4, r.choice([BLOCKS[k], BLOCKS[k], 0, FREED, r.getrandbits(32)]))
    w(0x142309, 1, r.choice([0, 0, 1, 0x1c, r.getrandbits(8)]))
    state['key'] = r.choice([0, 0, 1, 0x24, r.getrandbits(32)])
    forced = r.choice([0, 0, 0, 1, 0x32, 0x32, 0x10032, 0x10000, r.getrandbits(32)])
    if op == 'logkey':
        # the logbook's background: its own heap block (line 50h's free)
        w(0x195be8, 4, r.choice([BLOCKS[0], BLOCKS[0], 0, FREED, r.getrandbits(32)]))
    w(0x1889f0, 4, r.getrandbits(32))  # rand's seed (7D6AE)
    if edge:
        # closing while points are left, the attributes summing to 799,
        # 800 or 801 (3B436's refusal below 800)
        op = 'close'
        w(0x1940d9, 1, e.u8(0x1940d9) | 4)
        w(0x190d64, 2, r.choice([1, 5, 0x1e]))
        total = r.choice([799, 800, 800, 801])
        for i in range(8):
            w(PLAYER + 0x20 + 2 * i, 2, 100 + (total - 800 if i == 0 else 0))
    if aim:
        # faults: the player or class record, or the frame picture, at
        # the top of memory
        k = r.choice(['player', 'class', 'frame'])
        if k == 'player':
            w(0x195be0, 4, 0x1fffff0 + r.randrange(0, 0x10))
        elif k == 'class':
            w(0x195bec, 4, 0x1ffffd0 + r.randrange(0, 0x30))
            w(0x1940d9, 1, e.u8(0x1940d9) | 4)
        else:
            state['top'] = True
    try:
        v = e.call({'open': 0x3b1f3, 'close': 0x3b436, 'logopen': 0x6a683, 'logkey': 0x6a852}[op],
                   eax=forced, budget=2_000_000)
        result = 'ok %x' % (v & 0xffffffff)
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    except emu.GameExit:
        result = 'exit'
    dig = [fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
           fnv(e.read(PLAYER, 0x200)), fnv(e.read(LOADS, 3 * SLOT))]
    print('screenopen %d %x %s %x | %s | %x | %s | %s | %s' % (
        n, seed, op, forced, ' '.join(writes), state['key'], ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random(SEED * 1000 + 1)
for n in range(count, count + 40):
    case(n, True)
# closing at the sum's edge (their own stream)
r = random.Random(SEED * 1000 + 2)
for n in range(count + 40, count + 70):
    case(n, edge=True)
