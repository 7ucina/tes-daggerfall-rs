"""The game's set-ups 4ED36 calls (src/setups.rs; tests/setups.rs), each
run alone on main's session after 4ED36 (gen_gameinit's session, 4ED36
run once with its answers: no sound box, no carry, PIT 1234h), with its
inputs planted: the pop-up selection 3F630 with any EAX, the casting
animations 50A90 with their slots 0 / freed / loaded, FLATS.CFG 503AD and
MAGIC.DEF 60FC3 with made-up files, the save directory 50F81 with roots
that aren't there, the dungeon classes 5F81F with the count and
[[195BF8]] planted, the timer start 7E066, the step bob 277FC, the colour
tables 99689, the sky 346C4 and the pointer 802B2.

Usage: gen_setups.py FALL.EXE GAME_DIR [seed] [n]

Lines (routine | eax | plants | files | answers | outcome | log | digests):
- plants: ADDR:HEX bytes written first; files: "NAME=HEX" files put in
  ARENA2 under the hard-disk root;
- answers: the PIT count CE8B2 gives;
- outcome: ok, exit N, fault;
- log: "c ce8b2 PIT", the fatal boxes ("box MSG"), as count + fnv;
- digests: memory in 1 MB blocks (as gen_gameinit)."""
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
N = int(sys.argv[4]) if len(sys.argv) > 4 else 120
r = random.Random(seed)

e, d, _, argv = dos.boot(exe, game, ['Z.CFG'])
log = []
PIT = {'v': 0x1234}


def wait(m):
    e.flush_logs()
    log.append('w %x' % m.reg('eax'))
    e.w32(0x46C, (e.u32(0x46C) + m.reg('eax')) & 0xFFFFFFFF)


e.stub(0xCE918, wait)
e.call(0x827C3, eax=e.u32(argv + 4))
e.call(0x5A661, eax=0, edx=0, ebx=0x13F, ecx=199)
e.call(0x4FDB8, budget=300_000_000)
for a in [0x152B00, 0x152C40]:
    e.record(a, 'c %x' % a, log, regs=())
e.record(0xCE8B2, 'c ce8b2', log, regs=(), ret=lambda: PIT['v'])
e.record(0x68A1D, 'c 68a1d', log, regs=(), ret=lambda: 1)
for a in [0x142764, 0x152BA8, 0x12A230, 0x143700, 0x149EF8]:
    e.record(a, 't %x' % a, log, regs=())
e.fatal_box('box', log)


def driver(uc, addr, size, _):
    e.flush_logs()
    log.append('d %x %x' % (e.u32((e.reg('edx') + 0x153419) & 0xFFFFFFFF), e.reg('eax')))
    uc.reg_write(UC_X86_REG_EFLAGS, uc.reg_read(UC_X86_REG_EFLAGS) & ~1)
    uc.reg_write(UC_X86_REG_EIP, 0x153511)


e.uc.hook_add(UC_HOOK_CODE, driver, begin=0x15350B, end=0x15350B)
e.w32(0x46C, 0x12345678)
e.call(0x4ED36, budget=1_000_000_000)
snap = dos.Snapshot(e, d)

SKIP = [(0x1B5000, 0x1B6000), (0x3E0000, 0x400000)]
CASTS = [0x195CBC, 0x195CC0, 0x195CCC, 0x195CC4, 0x195CC8]
ROUTINES = ['popup', 'casts', 'flats', 'flats', 'flats', 'magic', 'savedir', 'dungeons', 'timer', 'bob',
            'colours', 'sky', 'pointer']
ADDR = {'popup': 0x3F630, 'casts': 0x50A90, 'flats': 0x503AD, 'magic': 0x60FC3, 'savedir': 0x50F81,
        'dungeons': 0x5F81F, 'timer': 0x7E066, 'bob': 0x277FC, 'colours': 0x99689, 'sky': 0x346C4,
        'pointer': 0x802B2}


def blocks():
    out = []
    for a in range(0, 0x2000000, 0x100000):
        b = bytearray(e.read(a, 0x100000))
        for lo, hi in SKIP:
            if a <= lo < a + 0x100000:
                b[lo - a:hi - a] = bytes(hi - lo)
        out.append('%08x' % fnv(bytes(b)))
    return ' '.join(out)


def word():
    return r.choice([b'0', b'7', b'12', b'-3', b'255', b'65537', b'x', b'?2', b'2', b'?', b'??2', b'ab'])


def flats_text():
    out = b''
    for _ in range(r.randrange(0, 6)):
        f = [word(), word(), r.choice([b'tree', b'a long name', b'']), r.choice([b'?2', b'2', b'?', b'x', b'?x']),
             word(), word(), word()]
        out += b''.join(r.choice([b' ', b'\t', b'  ']) + x + r.choice([b'\r\n', b'\r\n', b' \r\n'])
                        if i in (2, 3) else r.choice([b' ', b'\r\n']) + x
                        for i, x in enumerate(f))
    if r.random() < 0.3:
        out = out[:r.randrange(0, len(out) + 1)]
    return out


def case():
    snap.restore()
    leakcheck.fresh(e, d)
    e.uc.ctl_flush_tb()
    log.clear()
    name = r.choice(ROUTINES)
    eax = 0
    ps, fs = [], []
    if name == 'popup':
        eax = r.choice([0, 1, 0x10000, 0x18000, 0xFFFF, r.getrandbits(32)]) if r.random() < 0.5 else r.choice([0, 1])
        ps.append((0x199648, r.getrandbits(64).to_bytes(8, 'little')))
        ps.append((0x17B630, bytes(r.getrandbits(8) for _ in range(4))))
    elif name == 'casts':
        for at in CASTS:
            if r.random() < 0.4:
                ps.append((at, r.choice([0, 0x97979797]).to_bytes(4, 'little')))
    elif name == 'flats':
        fs.append(('FLATS.CFG', flats_text()))
        if r.random() < 0.5:
            # earlier records' bytes, which the flags OR into
            ps.append((0x1918D4, bytes(r.getrandbits(8) for _ in range(0x50))))
    elif name == 'magic':
        fs.append(('MAGIC.DEF', bytes(r.getrandbits(8) for _ in range(r.choice([4, 5, 8, 0x40, 0x123])))))
    elif name == 'savedir':
        ps.append((0x1917E4, r.choice([b'c:\\nowhere\\\x00', b'c:\\dagger\\\x00', b'c:\\dagger\\arena2\\\x00'])))
    elif name == 'dungeons':
        ps.append((0x195F22, r.getrandbits(16).to_bytes(2, 'little')))
        ps.append((0x195BF8, r.choice([0x3F0000, 0x3F0000, 0x195BFC]).to_bytes(4, 'little')))
        ps.append((0x3F0000, r.choice([0, 4, 0xFFFF, 0xFB]).to_bytes(2, 'little')))
        if r.random() < 0.3:
            ps.append((0x195D80, r.choice([0x191834, 0x1917E4]).to_bytes(4, 'little')))
    elif name == 'timer':
        PIT['v'] = r.getrandbits(16)
        ps.append((0x195B00, r.getrandbits(32).to_bytes(4, 'little')))
        ps.append((0x46C, r.getrandbits(32).to_bytes(4, 'little')))
    elif name == 'bob':
        ps.append((0x196279, bytes([r.choice([0, 0, 1])])))
        ps.append((0x1789FA, bytes([r.choice([3, 3, 2, 0])])))
        ps.append((0x196DB8, bytes([r.choice([0, 1, 5])])))
    elif name == 'colours':
        ps.append((0x1886A8, bytes(r.getrandbits(8) for _ in range(0x20))))
        if r.random() < 0.5:
            ps.append((0x1886D2, bytes(r.getrandbits(8) for _ in range(0xA0))))
    elif name == 'sky':
        ps.append((0x17A294, bytes(r.getrandbits(8) for _ in range(0x60))))
    for a, b in ps:
        e.write(a, b)
    for f, data in fs:
        d.files[d.key('c:\\dagger\\arena2\\' + f)] = bytearray(data)
    pl = ' '.join('%x:%s' % (a, b.hex()) for a, b in ps) or '-'
    fl = ' '.join('%s=%s' % (f, data.hex()) for f, data in fs) or '-'
    e.exited = None
    try:
        e.call(ADDR[name], eax=eax, budget=200_000_000)
        out = 'ok'
    except emu.GameExit as x:
        out = 'exit %s' % x
    except emu.Fault:
        out = 'fault'
    except emu.Hang:
        out = 'hang'
    e.flush_logs()
    if os.environ.get('SETUPS_DUMP'):
        open(os.environ['SETUPS_DUMP'], 'wb').write(e.read(0, 0x2000000))
    for f, _ in fs:
        d.files.pop(d.key('c:\\dagger\\arena2\\' + f), None)
    lg = '%d %08x' % (len(log), fnv('\n'.join(log).encode()))
    return '%s | %x | %s | %s | %x | %s | %s | %s' % (name, eax, pl, fl, PIT['v'], out, lg, blocks())


for _ in range(N):
    print(case(), flush=True)
