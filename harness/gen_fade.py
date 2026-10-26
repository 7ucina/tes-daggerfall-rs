"""XnGine's palette fade 12D8BD (src/enginedraw.rs `fade`) and the
dying's end 2FA97 (src/damage.rs `death_ending`), tests/fade.rs.

The VGA status port 3DAh's retrace bit 3 alternates read by read (as
gen_turns.py's IN hook): the fade's waits each come and go.

Usage: gen_fade.py FALL.EXE [seed] [n]

Lines:
  fade CUR TARGET STEPS | ok|fault | sent <[12B500]> | <fnv 12BB78..12D378>
    the palette [12B500] = CUR faded to TARGET (EAX) over STEPS (EDX);
    both palettes in LOW..TOP (or reaching past TOP: fault). Each case's
    LOW..TOP is fill(case number) (fill.py, common::fill).
  end SCREEN HELD | calls <..> | ok|fault | dg <fnv DGROUP> | <fnv LOW..TOP>
    2FA97 with [143550] = SCREEN (LOW, or the VGA page A0000h) and the
    mouse's [12AC00] held for HELD reads of 12B136 at each wait (the read
    lets it go then). Stubbed and logged: 12D8BD, 4FF2E, 6D13E (answers
    6D13E_ANSWER), 12B136, C1500, and A0040 where it clears the VGA page
    (the screen's clear runs for real otherwise)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill  # noqa: E402
from unicorn import UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_IN  # noqa: E402

e = emu.Emu(sys.argv[1])
r = random.Random(int(sys.argv[2]) if len(sys.argv) > 2 else 1)
N = int(sys.argv[3]) if len(sys.argv) > 3 else 600
TOP = emu.MEM_TOP
LOW = TOP - 0x20000
DG, DG_END = 0x170000, 0x1B6000
MOVIE = 0x3_1234
retrace = {'v': 0}
DATA = bytes(fill(0, TOP - LOW))


def vga_in(uc, port, size, _):
    if port != 0x3DA:
        return 0
    retrace['v'] ^= 8
    return retrace['v']


e.uc.hook_add(UC_HOOK_INSN, vga_in, None, 1, 0, UC_X86_INS_IN)


def fnv(b):
    h = 0x811C9DC5
    for x in b:
        h = ((h ^ x) * 0x01000193) & 0xFFFFFFFF
    return h


calls = []
held = {'n': 0, 'k': 0}
REGS = ('eax', 'edx', 'ebx', 'ecx')


def logged(addr, k=0, answer=0):
    def fn(m):
        calls.append(' '.join('%x' % v for v in [addr] + [m.reg(x) for x in REGS[:k]]))
        m.set_reg('eax', answer)
    return fn


def vga(m):
    if m.reg('eax') != 0xA0000:
        return emu.PASS
    args = [m.reg(x) for x in REGS] + [m.stack_arg(0), m.stack_arg(1)]
    calls.append(' '.join('%x' % v for v in [0xa0040] + args))
    m.pop_args = 8
    m.set_reg('eax', 0xA0000)


def mouse(m):
    calls.append('12b136')
    held['k'] += 1
    if held['k'] >= held['n']:
        m.w8(0x12AC00, 0)
        held['k'] = 0
    m.set_reg('eax', 0)


stubs = {0x12d8bd: logged(0x12d8bd, 2), 0x4ff2e: logged(0x4ff2e), 0x6d13e: logged(0x6d13e, 1, MOVIE),
         0xc1500: logged(0xc1500, 4), 0x12b136: mouse, 0xa0040: vga}
active = {'on': False}


def only_active(f):
    def fn(m):
        return f(m) if active['on'] else emu.PASS
    return fn


for a, f in stubs.items():
    e.stub(a, only_active(f))


def palette_at():
    k = r.random()
    if k < 0.05:
        return TOP - r.randrange(1, 0x300)     # runs past the top
    return LOW + r.randrange(0, 0x1F000 - 0x300)


DG0 = e.read(DG, DG_END - DG)    # DGROUP as loaded: put back each case (the
                                  # checker's records, [195D48]: as the test's fresh_case)
for n in range(N):
    leakcheck.case(e)
    e.write(DG, DG0)
    e.write(LOW, DATA)
    e.write(0x12BB78, bytes(0x1800))
    retrace['v'] = 0
    if n % 3 != 2:
        active['on'] = False
        cur, target = palette_at(), palette_at()
        steps = r.choice([1, 2, 3, r.randrange(1, 0x40), 0x32, r.randrange(0x40, 0x100)])
        e.w32(0x12B500, cur)
        try:
            e.call(0x12D8BD, eax=target, edx=steps)
            res = 'ok'
        except emu.Fault:
            res = 'fault'
        print('fade %x %x %x | %s | sent %x | %08x' % (cur, target, steps, res, e.u32(0x12B500),
                                                     fnv(e.read(0x12BB78, 0x1800))))
        continue
    screen = r.choice([LOW + r.randrange(0, 0x10000), 0xA0000, TOP - r.randrange(0, 0xFA00)])
    held['n'] = r.choice([0, 0, 1, 2, 3])
    held['k'] = 0
    e.w8(0x12AC00, 1 if held['n'] else 0)
    e.w32(0x143550, screen)
    calls.clear()
    active['on'] = True
    try:
        e.call(0x2FA97)
        res = 'ok'
    except emu.Fault:
        res = 'fault'
    print('end %x %x | calls %s | %s | dg %08x | %08x' % (screen, held['n'], ', '.join(calls), res,
                                                         fnv(e.read(DG, DG_END - DG)), fnv(e.read(LOW, TOP - LOW))))
