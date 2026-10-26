"""init.c's start-up 4ED36 (src/gameinit.rs), run whole against the
original (tests/gameinit.rs).

Usage: gen_gameinit.py FALL.EXE GAME_DIR [seed] [n]

The session: dos.boot with Z.CFG, then main's steps before 4ED36 that the
port has - the configuration 827C3 (config.rs), the clip window 5A661 and
XnGine's init 4FDB8 (xninit.rs). Main's 9DC59 (an open the dos model
refuses) and 44D03 (a version file read through it) aren't run: the port
has neither, and 4ED36 doesn't read what they leave.

Lines (init | plants | answers | outcome | log | digests):
- plants: ADDR:HEX bytes written on both sides before 4ED36 ([46C] the
  clock srand and [195C40] take, [185208] texture memory's size,
  [153404] XnGine's driver number, [1962AA] the error-being-reported flag
  the fatal boxes return on, [196281] the flag 7EEAF clears);
- answers: the sound start-up 68A1D's result, the carry 153500's
  driver call gives, 1 when dagger.grd is made under the hard-disk
  root (in both DOS models), and XnGine's PIT count CE8B2 answers;
- outcome: ok, exit N (a fatal box's 10, an exit's code), fault, hang,
  garbage (the original ran a fill over its own code: result only);
- log: the routines 4ED36 reaches by address ("c ADDR", stubbed on both
  sides, the port's GameInitHooks::game_call), XnGine's shut-down
  routines on the exits ("t ADDR"; C's exit 9DB11 ends the run at its
  call), the driver call
  ("d TARGET EAX"), XnGine's timer waits ("w TICKS"), the fatal boxes
  ("box MSG"), and "f rumor" when the game's ARENA2\\RUMOR.DAT is still
  there after (4ED36 removes it), as count + fnv;
- digests: memory in 1 MB blocks (the emulator's stack 3E0000..400000 and
  the C start-up's leftovers at 1B5000 left out, as gen_xninit does).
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
N = int(sys.argv[4]) if len(sys.argv) > 4 else 40
r = random.Random(seed)

# the routines 4ED36 reaches by address (src/gameinit.rs's module doc)
# (the game's set-ups run for real since setups.rs: only XnGine's timer
# driver start-ups are left)
BY_ADDRESS = [0x152B00, 0x152C40]
# XnGine's PIT count CE8B2 (7E066's timer start): answered per case
PIT = 0xCE8B2
SOUND = 0x68A1D

e, d, _, argv = dos.boot(exe, game, ['Z.CFG'])
log = []
ANSWER = {'sound': 1, 'carry': 0, 'pit': 0}


def wait(m):
    e.flush_logs()
    log.append('w %x' % m.reg('eax'))
    e.w32(0x46C, (e.u32(0x46C) + m.reg('eax')) & 0xFFFFFFFF)


e.stub(0xCE918, wait)
e.call(0x827C3, eax=e.u32(argv + 4))
e.call(0x5A661, eax=0, edx=0, ebx=0x13F, ecx=199)
e.call(0x4FDB8, budget=300_000_000)
log.clear()

# (EAX there is what the previous call left, which the port doesn't model)
for a in BY_ADDRESS:
    e.record(a, 'c %x' % a, log, regs=())
e.record(PIT, 'c %x' % PIT, log, regs=(), ret=lambda: ANSWER['pit'])
e.record(SOUND, 'c %x' % SOUND, log, regs=(), ret=lambda: ANSWER['sound'])
# XnGine's shut-down routines, reached only on the exits (texture memory's
# failed malloc, an empty font slot): "t ADDR", the port's TexHooks::call
# and XnHooks::call (15C200, the span buffer after texture memory's
# mallocs, runs for real)
for a in [0x142764, 0x152BA8, 0x12A230, 0x143700, 0x149EF8]:
    e.record(a, 't %x' % a, log, regs=())
e.fatal_box('box', log)


def exit_prog(m):
    # C's exit 9DB11 (XnGine's file loader's error C0E8C): the run ends at
    # the call - the C library's own clean-ups (its streams, the heap) after
    # it aren't the game's (gen_config stops there too)
    m.exited = m.reg('eax')
    m.uc.emu_stop()


e.stub(0x9DB11, exit_prog)


def driver(uc, addr, size, _):
    # 153500's `call [edx + 153419]`: logged, answered with the carry, skipped
    target = e.u32((e.reg('edx') + 0x153419) & 0xFFFFFFFF)
    # the native logging stubs buffer their lines: put them in first
    e.flush_logs()
    log.append('d %x %x' % (target, e.reg('eax')))
    fl = uc.reg_read(UC_X86_REG_EFLAGS)
    uc.reg_write(UC_X86_REG_EFLAGS, (fl | 1) if ANSWER['carry'] else (fl & ~1))
    uc.reg_write(UC_X86_REG_EIP, 0x153511)


e.uc.hook_add(UC_HOOK_CODE, driver, begin=0x15350B, end=0x15350B)
snap = dos.Snapshot(e, d)

STACK = (0x3E0000, 0x400000)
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


def logged():
    return '%d %08x' % (len(log), fnv('\n'.join(log).encode()))


def plant(ps):
    for a, b in ps:
        e.write(a, b)
    return ' '.join('%x:%s' % (a, b.hex()) for a, b in ps) or '-'


def run(fn):
    e.exited = None
    k = len(d.log)
    try:
        fn()
    except emu.GameExit as x:
        return 'exit %s' % x
    except emu.Fault:
        # a fill from address 0 (6CB53's memset of a -1 length into a failed
        # malloc's 0, once its box returns) runs over the game's own code
        # and stops where it smashes the memset itself: where the code sits is
        # the emulator's layout, not DOS/4GW's - compared on the result only
        if e.read(0x10000, 0x40) == bytes(0x40):
            return 'garbage'
        return 'fault'
    except emu.Hang:
        # dos.py's int 21h 4Ch stops the run where it is
        ex = [x for x in d.log[k:] if x.startswith('exit ')]
        return ex[-1] if ex else 'hang'
    if getattr(e, 'exited', None):
        return 'exit %d' % e.exited
    return 'ok'


def begin():
    """Each case starts from the session: dos.Snapshot's ranges, then the
    shared per-case reset (its pages outside them, 300000.. among them, and
    the arena; one call site for both blocks). The test builds a fresh
    session per case."""
    snap.restore()
    leakcheck.fresh(e, d)
    e.uc.ctl_flush_tb()
    log.clear()


def case(k):
    begin()
    ps = [(0x46C, r.getrandbits(32).to_bytes(4, 'little'))]
    if r.random() < 0.3:
        # texture memory in KB (Z.CFG's 0DACh); 0 and huge sizes fail its malloc
        v = r.choice([0, 1, 0x100, 0x400, 0xDAC, 0x3FFFFF, 0x400000, r.randrange(1, 0x2000)])
        ps.append((0x185208, v.to_bytes(4, 'little')))
    if r.random() < 0.3:
        ps.append((0x153404, r.choice([1, 2, 1, 5, 0xFFFFFFFF]).to_bytes(4, 'little')))
    if r.random() < 0.15:
        ps.append((0x1962AA, bytes([1])))
    if r.random() < 0.3:
        # 7EEAF's flag, which it clears
        ps.append((0x196281, bytes([r.choice([1, 0xFF])])))
    pl = plant(ps)
    ANSWER['sound'] = 0 if r.random() < 0.25 else r.choice([1, 1, 2, 0xFFFFFFFF])
    ANSWER['carry'] = r.choice([0, 1])
    ANSWER['pit'] = r.getrandbits(16)
    return finish(k, pl, 0)


GRD = d.key('c:\\dagger\\arena2\\dagger.grd')
# the game's own rumor.dat under the hard-disk root, which 4ED36 removes
RUMOR = d.key('c:\\dagger\\arena2\\rumor.dat')


def finish(k, pl, grd):
    # dos.Snapshot keeps files added to the model: dagger.grd from an
    # earlier case would leak into this one
    d.files.pop(GRD, None)
    # and one removed by an earlier case would be missing from this one
    d.deleted.discard(RUMOR)
    if grd:
        # dagger.grd under the hard-disk root (6CE7E finds it)
        d.files[GRD] = bytearray(b'grd')
    out = run(lambda: e.call(0x4ED36, budget=1_000_000_000))
    if RUMOR not in d.deleted:
        e.flush_logs()
        log.append('f rumor')
    if os.environ.get('GAMEINIT_DUMP'):
        open('%s.%d' % (os.environ['GAMEINIT_DUMP'], k), 'wb').write(e.read(0, 0x2000000))
    if os.environ.get('GAMEINIT_LOG'):
        sys.stderr.write('case %d: %r\n' % (k, log))
    return 'init | %s | %x %d %d %x | %s | %s | %s' % (pl, ANSWER['sound'], ANSWER['carry'], grd, ANSWER['pit'],
                                                        out, logged(), blocks())


# names 4ED36 loads (6CB53), a font's name (XnGine's, digits at 12DA04 of
# "FONT0000.FNT"), archives (12E04)
NAMES = [0x175055, 0x175061, 0x175079, 0x1750C6, 0x175107, 0x17517A, 0x1751B8, 0x1751C2, 0x1751CB,
         0x12DA00, 0x175184, 0x17518F, 0x175198, 0x1751A3]


def aim_case(k, ra):
    """Aim block 1 (its own stream): a file that isn't there (a name's first
    letter changed), the controls file missing ([1788E4] at "init.c", so
    CE8A0's path), dagger.grd present, the error flag that lets boxes return."""
    begin()
    ps = [(0x46C, ra.getrandbits(32).to_bytes(4, 'little'))]
    kind = ra.choice(['name', 'name', 'controls', 'grd'])
    if kind == 'name':
        ps.append((ra.choice(NAMES), b'q'))
    elif kind == 'controls':
        ps.append((0x1788E4, (0x175040).to_bytes(4, 'little')))
    if kind == 'grd' and ra.random() < 0.5:
        # 6CE7E's hit ORs 4 into [[195BF8]]
        ps.append((0x195BF8, ra.choice([0x300000, 0x1A0000]).to_bytes(4, 'little')))
    if ra.random() < 0.4:
        ps.append((0x1962AA, bytes([1])))
    pl = plant(ps)
    ANSWER['sound'] = ra.choice([0, 1])
    ANSWER['carry'] = 0
    ANSWER['pit'] = ra.getrandbits(16)
    return finish(k, pl, kind == 'grd')


N2 = 40


def main():
    for k in range(N):
        print(case(k), flush=True)
    ra = random.Random(seed * 1000 + 1)
    for k in range(N2):
        print(aim_case(N + k, ra), flush=True)


if __name__ == '__main__':
    main()
