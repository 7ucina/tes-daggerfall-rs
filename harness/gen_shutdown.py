"""init.c's shut-down 4F5F3 and its caller 5003D (src/shutdown.rs) against
the original (tests/shutdown.rs).

Usage: gen_shutdown.py FALL.EXE GAME_DIR [seed] [n]

The session (once): gen_gameinit's - dos.boot with Z.CFG, 827C3, the clip
window 5A661, XnGine's init 4FDB8 - then the game's init 4ED36 whole with
the clock [46C] at 12345678h, the sound start-up 68A1D answering 1,
153500's driver call taken and the PIT read CE8B2 answering 0. Each case
then plants pointers and runs 4F5F3 or 5003D.

Lines (op | plants | outcome | log | digests):
- op: 4f5f3 or 5003d;
- plants: ADDR:HEX bytes written before the run: freed pointers left at 0
  or 97979797h, blocks moved into objlib's sample slots (85CFC frees them),
  a pointer at the top of memory (the free faults);
- outcome: ok or fault;
- log: what the shut-down reaches by address ("c ADDR args"), as count +
  fnv;
- digests: memory in 1 MB blocks (the emulator's stack and the C
  start-up's leftovers at 1B5000 left out, as gen_gameinit does).
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from unicorn import UC_HOOK_CODE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EFLAGS, UC_X86_REG_EIP  # noqa: E402

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

exe, game = sys.argv[1], sys.argv[2]
seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
N = int(sys.argv[4]) if len(sys.argv) > 4 else 300
r = random.Random(seed)

e, d, _, argv = dos.boot(exe, game, ['Z.CFG'])
log = []


def wait(m):
    m.w32(0x46C, (m.u32(0x46C) + m.reg('eax')) & 0xFFFFFFFF)


e.stub(0xCE918, wait)
e.call(0x827C3, eax=e.u32(argv + 4))
e.call(0x5A661, eax=0, edx=0, ebx=0x13F, ecx=199)
e.call(0x4FDB8, budget=300_000_000)

# 4ED36 as gen_gameinit's plain case runs it
init_log = []
for a in (0x152B00, 0x152C40):
    e.record(a, 'c', init_log, regs=())
e.record(0xCE8B2, 'c', init_log, regs=(), ret=lambda: 0)
e.record(0x68A1D, 'c', init_log, regs=(), ret=lambda: 1)


def driver(uc, addr, size, _):
    fl = uc.reg_read(UC_X86_REG_EFLAGS)
    uc.reg_write(UC_X86_REG_EFLAGS, fl & ~1)
    uc.reg_write(UC_X86_REG_EIP, 0x153511)


e.uc.hook_add(UC_HOOK_CODE, driver, begin=0x15350B, end=0x15350B)
e.w32(0x46C, 0x12345678)
e.call(0x4ED36, budget=1_000_000_000)

# what the shut-down reaches by address (src/shutdown.rs)
BY_ADDRESS = {0x152BA8: (), 0x12A230: (), 0xCE88D: ('eax', 'edx'), 0x86314: (), 0x7EF20: (),
              0x68B1B: (), 0x9957D: ('eax', 'edx'), 0x143700: (), 0x142764: (), 0xC0580: (),
              0x149EF8: ()}
for a, regs in BY_ADDRESS.items():
    e.record(a, 'c %x' % a, log, regs=regs)


def console_note(m):
    # 9DA1C (line, file on the stack)
    sp = m.reg('esp')
    m.flush_logs()
    log.append('c 9da1c %x %x' % (m.u32(sp + 4), m.u32(sp + 8)))


def console(m):
    # 9DAEE (format, and the build number after "%d.\n")
    sp = m.reg('esp')
    fmt = m.u32(sp + 4)
    m.flush_logs()
    log.append('c 9daee %x' % fmt + (' %x' % m.u32(sp + 8) if fmt == 0x17105D else ''))


def exit_prog(m):
    # C's exit 9DB11: the run ends at the call (gen_gameinit's)
    m.flush_logs()
    log.append('c 9db11 %x' % m.reg('eax'))
    m.exited = m.reg('eax')
    m.uc.emu_stop()


e.stub(0x9DA1C, console_note)
e.stub(0x9DAEE, console)
e.stub(0x9DB11, exit_prog)
snap = dos.Snapshot(e, d)

STACK = (0x3E0000, 0x400000)
SKIP = [(0x1B5000, 0x1B6000), STACK]
FREED = 0x97979797
# the pointers 4F5F3 frees (src/shutdown.rs), and those of its callees
POINTERS = ([0x195DA4] + [0x195B78, 0x1AA5FC, 0x195B04, 0x195B90, 0x195B88, 0x195C7C, 0x195C80, 0x195C84,
                          0x190904, 0x190908, 0x19090C, 0x190910, 0x195D4C, 0x199804, 0x1997F0, 0x195D24,
                          0x195CF8, 0x195B64, 0x195B74, 0x195D74, 0x1940DC, 0x1940E0, 0x195D9C, 0x195D88,
                          0x195B6C, 0x195B68, 0x195AFC, 0x195C44, 0x1997F4]
            + [0x195D04 + 4 * k for k in range(5)]
            + [0x1A5B18, 0x195BE4, 0x199648, 0x19964C, 0x198500, 0x198504, 0x1970E0, 0x1970E4,
               0x195E1C, 0x1A4A58, 0x1A4A5C, 0x195CBC, 0x195CC0, 0x195CCC, 0x195CC4, 0x195CC8])


def blocks():
    out = []
    for a in range(0, 0x2000000, 0x100000):
        b = bytearray(e.read(a, 0x100000))
        for lo, hi in SKIP:
            if a <= lo < a + 0x100000:
                b[lo - a:hi - a] = bytes(hi - lo)
        out.append('%08x' % fnv(bytes(b)))
    return ' '.join(out)


def logged():
    return '%d %08x' % (len(log), fnv('\n'.join(log).encode()))


def plant(ps):
    for a, b in ps:
        e.write(a, b)
    return ' '.join('%x:%s' % (a, b.hex()) for a, b in ps) or '-'


def run(fn):
    e.exited = None
    try:
        fn()
    except emu.GameExit as x:
        return 'exit %s' % x
    except emu.Fault:
        return 'fault'
    if e.exited is not None:
        return 'exit %d' % e.exited
    return 'ok'


def case(k, aimed):
    snap.restore()
    leakcheck.fresh(e, d)
    e.uc.ctl_flush_tb()
    log.clear()
    ps = []
    live = [a for a in POINTERS if e.u32(a) not in (0, FREED)]
    for a in POINTERS:
        x = r.random()
        if x < 0.12:
            ps.append((a, (0).to_bytes(4, 'little')))
        elif x < 0.24:
            ps.append((a, FREED.to_bytes(4, 'little')))
    # blocks handed to objlib's sample slots instead (85CFC unlocks and
    # frees them): their old owners left at 0
    taken = [a for a, _ in ps]
    pool = [a for a in live if a not in taken]
    r.shuffle(pool)
    for a in pool[:r.choice([0, 0, 1, 2, 4])]:
        slot = 0x1A8430 + 0x10 * r.randrange(0x100)
        if any(s == slot + 8 for s, _ in ps):
            continue
        ps.append((slot, r.getrandbits(32).to_bytes(4, 'little')))
        ps.append((slot + 4, r.choice([0, 0x100, r.getrandbits(16)]).to_bytes(4, 'little')))
        ps.append((slot + 8, e.read(a, 4)))
        ps.append((a, (0).to_bytes(4, 'little')))
    # live blocks moved into the creature pictures (entry 7Eh, the last
    # one freed, and 7Fh, past it, among them) and the hands' pictures
    pool = [a for a in pool if a not in [x for x, _ in ps]]
    r.shuffle(pool)
    for a in pool[:r.choice([0, 1, 2, 3])]:
        to = r.choice([0x190704 + 4 * r.randrange(0x7F), 0x190704 + 4 * 0x7E, 0x190704 + 4 * 0x7F,
                       0x1A4A58, 0x1A4A5C])
        if any(x == to for x, _ in ps):
            continue
        ps.append((to, e.read(a, 4)))
        ps.append((a, (0).to_bytes(4, 'little')))
    if r.random() < 0.2:
        # a sample slot whose data is already freed (85CFC unlocks it, then
        # only empties it)
        slot = 0x1A8430 + 0x10 * r.randrange(0x100)
        if not any(slot <= x < slot + 0x10 for x, _ in ps):
            ps.append((slot + 4, r.getrandbits(16).to_bytes(4, 'little')))
            ps.append((slot + 8, FREED.to_bytes(4, 'little')))
    # the sample count and the mouse's two saved sensitivities
    ps.append((0x1A9434, r.getrandbits(8).to_bytes(4, 'little')))
    ps.append((0x1997FC, r.getrandbits(16).to_bytes(4, 'little')))
    ps.append((0x199800, r.getrandbits(16).to_bytes(4, 'little')))
    if aimed:
        # a pointer the free faults on (the heap header read past the top)
        a = r.choice(POINTERS)
        ps.append((a, r.choice([0x1FFFFFF0, 0x1FFFFFFC, 0x2000004]).to_bytes(4, 'little')))
    pl = plant(ps)
    op = r.choice([0x4F5F3, 0x4F5F3, 0x5003D])
    out = run(lambda: e.call(op, budget=200_000_000))
    e.flush_logs()
    return '%x | %s | %s | %s | %s' % (op, pl, out, logged(), blocks())


def quit_case(k, rq):
    """The clean exit 4FF57 (its own stream after the shut-downs): its
    message 0 or one of the game's strings, verstr.dat found or not (its
    name's format changed), freed pointers planted as above."""
    snap.restore()
    leakcheck.fresh(e, d)
    e.uc.ctl_flush_tb()
    log.clear()
    ps = []
    for a in POINTERS:
        if rq.random() < 0.1:
            ps.append((a, rq.choice([0, FREED]).to_bytes(4, 'little')))
    if rq.random() < 0.25:
        # verstr.dat's name changed: neither root has it
        ps.append((0x17104D + 2, b'q'))
    # the flags 4FF57 clears
    ps.append((0x18DC24, rq.choice([0, 1, 2]).to_bytes(4, 'little')))
    ps.append((0x187CAD, rq.choice([0, 1]).to_bytes(4, 'little')))
    msg = rq.choice([0, 0, 0x17523C, 0x175226, 0x1752A0])
    pl = plant(ps)
    # bethesda.inf under the hard-disk root (4FF57 removes it): there or not
    d.files.pop(INF, None)
    inf = rq.random() < 0.5
    if inf:
        d.files[INF] = bytearray(b'inf')
    out = run(lambda: e.call(0x4FF57, eax=msg, budget=300_000_000))
    e.flush_logs()
    if INF in d.files:
        log.append('f inf')
    pl += ' | %d' % inf
    return '4ff57 %x | %s | %s | %s | %s' % (msg, pl, out, logged(), blocks())


N2 = 60
INF = d.key('c:\\dagger\\arena2\\bethesda.inf')


def main():
    for k in range(N):
        print(case(k, k % 10 == 9), flush=True)
    rq = random.Random(seed * 1000 + 7)
    for k in range(N2):
        print(quit_case(N + k, rq), flush=True)


main()
