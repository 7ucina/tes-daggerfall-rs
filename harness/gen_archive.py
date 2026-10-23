"""disk.c's path builder and opens, and archive.c's BSA routines, on a
booted machine with the config state set explicitly (tests/archive.rs).

Each case: the roots (Z.CFG's path/pathcd), hard-disk tables built through
6D430/6D491 (root files, directories with files, "dummy"), then a run of
operations:
  p NAME=PATH        6D13E (the path it builds, hex)
  d NAME=H           6CD6E open
  o NAME DIR HD=H    12E04 archive open (DIR 0 = onto the heap)
  f H NAME N=I       12FCE find by name     i H ID=I  find by id
  z H I=SIZE 13131   q H I=OFF 131A5        l H I BUF=PTR 13260
  c H                12F27 close
and the error hook's calls (E MSG). Names are written hex.
Then: errno, crc32 of the runtime/checker variables, the archive tables,
the path and message buffers, the fixed buffers and the used DPMI arena;
last the message buffer [195C44] (0 in a fifth of the cases), low memory's
crc32 and the files written (name:length:crc32)."""
import os
import random
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402

FILES_AREA, DIRS_AREA = 0x360000, 0x368000
NAME, MSG, DIRBUF, LOADBUF = 0x3F0000, 0x3A0000, 0x380000, 0x390000
REGIONS = [(0x188A40, 0x90), (0x18D750, 0x20), (0x1962B4, 0x196354 + 13 * 20 - 0x1962B4), (0x1A41F4, 0x80),
           (MSG, 0x100), (DIRBUF, 0x10000), (LOADBUF, 0x10000), (0x1AD400, 8)]
HD, CD = b'c:\\dagger\\arena2\\', b'd:\\dagger\\arena2\\'
BSAS = ['MONSTER.BSA', 'MIDI.BSA', 'ARCH3D.BSA', 'BLOCKS.BSA', 'MAPS.BSA']


def hx(s):
    return s.encode().hex()


exe, game = sys.argv[1], sys.argv[2]
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 300
alpha = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcxyz0123456789_'


def word(lo, hi):
    return ''.join(r.choice(alpha) for _ in range(r.randint(lo, hi)))


for n in range(count):
    e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
    calls = []
    e.fatal_box('E', calls)
    e.write(0x1917E4, HD + b'\0')
    e.write(0x191834, CD + b'\0')
    # [195C44] unset: the not-found message's sprintf reports the null buffer
    # (MEMCHECK.LOG, stdout) and writes the message into low memory
    msgp = MSG if r.random() < 0.8 else 0
    e.w32(0x195C44, msgp)
    for a, k in [(FILES_AREA, 0x8000), (DIRS_AREA, 0x1000), (MSG, 0x100), (DIRBUF, 0x10000), (LOADBUF, 0x10000)]:
        e.write(a, bytes(k))
    e.w32(0x1A49FC, DIRS_AREA); e.w32(0x1A49F8, DIRS_AREA)
    e.w32(0x1A49F4, FILES_AREA); e.w32(0x1A4A00, FILES_AREA); e.w32(0x1A4A08, 0)

    def add(fn, s):
        e.write(NAME, s.encode() + b'\0')
        e.call(fn, eax=NAME)
    # tables: root files, then directories with their files, then "dummy"
    root = r.sample(BSAS, r.randint(0, len(BSAS))) + [word(1, 8) + '.' + word(0, 3) for _ in range(r.randint(0, 6))]
    r.shuffle(root)
    dirs = [(word(1, 8), [word(1, 8) + '.' + r.choice(['TXT', 'IMG', 'atf', 'AMF', 'DAT']) for _ in range(r.randint(0, 5))])
            for _ in range(r.randint(0, 4))]
    for f in root:
        add(0x6D491, f)
    for dn, fs in dirs:
        add(0x6D430, dn)
        for f in fs:
            add(0x6D491, f)
    add(0x6D430, 'dummy')
    tables = ','.join(hx(f) for f in root) + ';' + ';'.join(hx(dn) + ':' + ','.join(hx(f) for f in fs) for dn, fs in dirs)
    known = root + [f for _, fs in dirs for f in fs]

    ops, live = [], {}
    pending = None
    try:
        for _ in range(r.randint(1, 14)):
            k = r.random()
            if k < 0.25:
                pick = r.random()
                if pick < 0.4 and known:
                    nm = r.choice(known)
                    nm = r.choice([nm, nm.lower(), word(1, 14) + '\\' + nm])
                elif pick < 0.55:
                    nm = word(1, 8) + r.choice(['.atf', '.AMF', '.Atf', 'atf'])
                elif pick < 0.65:
                    nm = 'c:\\' + word(1, 8) + '\\' + word(1, 8)
                else:
                    nm = word(1, 14) + r.choice(['', '\\', '\\x.y', '\\\\z']) + word(0, 9)
                e.write(NAME, nm.encode() + b'\0')
                if r.random() < 0.7:
                    pending = 'p %s' % hx(nm)
                    p = e.call(0x6D13E, eax=NAME)
                    ops.append('p %s=%s' % (hx(nm), e.read(p, 0x80).split(b'\0')[0].hex()))
                else:
                    pending = 'd %s' % hx(nm)
                    h = e.call(0x6CD6E, eax=NAME)
                    ops.append('d %s=%x' % (hx(nm), h))
                    if h != 0xFFFFFFFF:
                        e.call(0xA3917, eax=h)
                        ops.append('x %x' % h)
            elif k < 0.45 or not live:
                nm = r.choice(BSAS + ['NOPE.BSA', 'ARENA2\\MIDI.BSA'])
                hd = 1 if nm in BSAS and r.random() < 0.3 else 0
                dirbuf = DIRBUF if r.random() < 0.2 and nm in ('MONSTER.BSA', 'MIDI.BSA') else 0
                e.write(NAME, nm.encode() + b'\0')
                pending = 'o %s %x %d' % (hx(nm), dirbuf, hd)
                h = e.call(0x12E04, eax=NAME, edx=dirbuf, ebx=hd)
                ops.append('o %s %x %d=%x' % (hx(nm), dirbuf, hd, h))
                if 1 <= h < 0x80000000:
                    live[h] = nm
            else:
                h = r.choice(list(live))
                cnt = e.u16(0x19632C + 2 * h)
                cnt = cnt - 0x10000 if cnt & 0x8000 else cnt
                named = e.u16(0x196304 + 2 * h) == 0x100
                dirp = e.u32(0x1962B4 + 4 * h)
                i = r.randrange(cnt) if cnt > 0 else 0
                k = r.random()
                if k < 0.3:
                    if named:
                        rec = e.read(dirp + 0x12 * i, 14).split(b'\0')[0].decode('latin-1')
                        nm = r.choice([rec, rec.lower(), rec[:-1] + 'Q', 'NOTHERE.X'])
                        ln = r.choice([len(nm) + 1, len(nm), max(0, len(nm) - 3), 0, 14])
                        e.write(NAME, nm.encode('latin-1') + b'\0')
                        pending = 'f %x %s %x' % (h, nm.encode('latin-1').hex(), ln)
                        got = e.call(0x12FCE, eax=h, edx=NAME, ebx=ln)
                        ops.append('f %x %s %x=%x' % (h, nm.encode('latin-1').hex(), ln, got))
                    else:
                        rid = r.choice([e.u32(dirp + 8 * i), r.getrandbits(32), 0])
                        pending = 'i %x %x' % (h, rid)
                        got = e.call(0x12FCE, eax=h, edx=NAME, ebx=rid)
                        ops.append('i %x %x=%x' % (h, rid, got))
                elif k < 0.45:
                    ops.append('z %x %x=%x' % (h, i, e.call(0x13131, eax=h, edx=i)))
                elif k < 0.6:
                    ops.append('q %x %x=%x' % (h, i, e.call(0x131A5, eax=h, edx=i)))
                elif k < 0.85:
                    size = e.call(0x13131, eax=h, edx=i)
                    buf = LOADBUF if size <= 0x10000 and r.random() < 0.4 else 0
                    pending = 'l %x %x %x' % (h, i, buf)
                    ops.append('l %x %x %x=%x' % (h, i, buf, e.call(0x13260, eax=h, edx=i, ebx=buf)))
                else:
                    e.call(0x12F27, eax=h)
                    ops.append('c %x' % h)
                    del live[h]
    except emu.GameExit:  # 50069 ended the game: the session stops
        ops.append(pending + '=exit')
    top = d.arena
    sums = [zlib.crc32(e.read(a, k)) for a, k in REGIONS] + [zlib.crc32(e.read(0x1000000, top - 0x1000000))]
    files = ' '.join('%s:%x:%08x' % (k, len(v), zlib.crc32(bytes(v))) for k, v in sorted(d.files.items()))
    print(n, '|', tables, '|', ' ; '.join(ops), '|', ' ; '.join(calls), '| %x %x' % (e.u32(0x1AD404), top),
          ' '.join('%08x' % s for s in sums), '| %x %08x %s' % (msgp, zlib.crc32(e.read(0, 0x100)), files or '-'))
