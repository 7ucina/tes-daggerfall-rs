"""main's two file steps around XnGine's init (src/gameinit.rs's
copy_check and version; tests/mainchecks.rs): its copyfile.dat check
(10010's 100B2..100FB, run in place with a frame of its own) and the
version read 44D03(0), on a booted machine with Z.CFG read (827C3).

Usage: gen_mainchecks.py FALL.EXE GAME_DIR [seed] [n]

Lines (kind | plants | files | outcome | log | written | digests):
- kind: copy or version;
- plants: ADDR:HEX bytes written on both sides first (the roots [1917E4]
  and [191834], the copy check's name at 170035);
- files: what the DOS model holds before the run: "c=HEX" / "d=HEX" a
  verstr.dat under the hard-disk / CD root (its bytes), "c-" the game's
  own one removed, "k=HEX" a copyfile.dat already there;
- outcome: ok, exit N (9DB11's code);
- log: the message 9DAEE ("p MSG"), as count + fnv;
- written: the files the model holds that the run made or changed
  (sorted name and bytes), as count + fnv;
- digests: memory in 1 MB blocks below 2 MB (the stack 3E0000..400000
  and the C start-up's leftovers at 1B5000 left out)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

exe, game = sys.argv[1], sys.argv[2]
seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
N = int(sys.argv[4]) if len(sys.argv) > 4 else 200
r = random.Random(seed)

e, d, _, argv = dos.boot(exe, game, ['Z.CFG'])
e.call(0x827C3, eax=e.u32(argv + 4))
log = []


def show(m):
    log.append('p %x' % m.stack_arg(0))


def leave(m):
    x = m.reg('eax')
    m.exited = x - (1 << 32) if x & 0x80000000 else x
    m.uc.emu_stop()


e.stub(0x9DAEE, show)
e.stub(0x9DB11, leave)
snap = dos.Snapshot(e, d)

SKIP = [(0x1B5000, 0x1B6000), (0x3E0000, 0x400000)]
VER_C = d.key('c:\\dagger\\arena2\\verstr.dat')
VER_D = d.key('d:\\dagger\\arena2\\verstr.dat')


def blocks():
    out = []
    for a in range(0, 0x200000, 0x100000):
        b = bytearray(e.read(a, 0x100000))
        for lo, hi in SKIP:
            if a <= lo < a + 0x100000:
                b[lo - a:hi - a] = bytes(hi - lo)
        out.append('%08x' % fnv(bytes(b)))
    return ' '.join(out)


def counted(lines):
    return '%d %08x' % (len(lines), fnv('\n'.join(lines).encode()))


def text():
    k = r.choice(['build', 'digits', 'junk', 'short', 'empty'])
    if k == 'build':
        s = b'Daggerfall Build #\x00   %d\x00' % r.randrange(0, 100000) + b' ' * r.randrange(0, 0x50)
    elif k == 'digits':
        s = bytes(r.choice(b'0123456789 -+\t') for _ in range(r.randrange(1, 0x70)))
    elif k == 'junk':
        s = bytes(r.getrandbits(8) for _ in range(r.randrange(1, 0x70)))
    elif k == 'short':
        s = b'213'
    else:
        s = b''
    return s


def case():
    snap.restore()
    leakcheck.fresh(e, d)
    e.uc.ctl_flush_tb()
    log.clear()
    before = {k: bytes(v) for k, v in d.files.items()}
    kind = r.choice(['copy', 'version', 'version'])
    ps, fs = [], []
    if kind == 'version':
        if r.random() < 0.3:
            ps.append((0x1917E4, r.choice([b'c:\\nowhere\\\x00', b'c:\\dagger\\arena2\\\x00', b'\x00'])))
        if r.random() < 0.3:
            ps.append((0x191834, r.choice([b'd:\\dagger\\arena2\\\x00', b'c:\\dagger\\arena2\\\x00', b'q:\\\x00'])))
        c = r.choice(['real', 'real', 'plant', 'gone'])
        if c == 'plant':
            fs.append(('c', VER_C, text()))
        elif c == 'gone':
            fs.append(('c-', VER_C, None))
        if r.random() < 0.5:
            fs.append(('d', VER_D, text()))
    else:
        if r.random() < 0.3:
            ps.append((0x170035, r.choice([b'ARENA2\\copyfile.dat\x00', b'copyfile.dat\x00', b'arena2\\c\x00'])))
        if r.random() < 0.4:
            name = (ps[0][1] if ps else b'arena2\\copyfile.dat\x00').rstrip(b'\x00').decode()
            fs.append(('k', d.key(name), text()))
    for a, b in ps:
        e.write(a, b)
    for tag, k, data in fs:
        if data is None:
            d.deleted.add(k)
        else:
            d.files[k] = bytearray(data)
    pl = ' '.join('%x:%s' % (a, b.hex()) for a, b in ps) or '-'
    fl = ' '.join(t if data is None else '%s=%s' % (t, data.hex()) for t, _, data in fs) or '-'
    base = {k: bytes(v) for k, v in d.files.items()}
    try:
        if kind == 'copy':
            # main's own code, with a frame: [ebp-44h] holds the handle
            e.set_reg('esp', 0x3F0000)
            e.set_reg('ebp', 0x3F0100)
            e.exited = None
            e.uc.emu_start(0x100B2, 0x10100, count=50_000_000)
            out = 'exit %d' % e.exited if e.exited is not None else 'ok'
        else:
            e.call(0x44D03, eax=0)
            out = 'ok'
    except emu.GameExit as x:
        out = 'exit %s' % x
    written = sorted('%s %s' % (k, bytes(v).hex()) for k, v in d.files.items() if base.get(k) != bytes(v))
    for k in list(d.files):
        if k not in before:
            del d.files[k]
        else:
            d.files[k] = bytearray(before[k])
    d.deleted.discard(VER_C)
    return '%s | %s | %s | %s | %s | %s | %s' % (kind, pl, fl, out, counted(log), counted(written), blocks())


for _ in range(N):
    print(case(), flush=True)
