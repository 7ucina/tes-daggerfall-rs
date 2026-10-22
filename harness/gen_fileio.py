"""The C library's file layer on a booted machine: random sequences of
open (9DC59, stack arguments), read (A00CB), write (A0B42), lseek (A006E) and close
(A3917) over real install files (text with CRs and ^Z, binary), missing
names, odd paths and bad handles (tests/fileio.rs).

Line: case fmode | ops (o PATH OFLAG PMODE=R, r H N=R, w H OFF N=R, s H OFF WHENCE=R, c H=R)
| errno doserrno, digests of the mode table and of the read buffer."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
from fill import fnv  # noqa: E402

BUF, BUFLEN, NAME = 0x300000, 0x20000, 0x3F0000
# the buffer starts as text with newlines (tests/fileio.rs builds the same)
PATTERN = (b"abc\nde\n\nfghij klm\n" * (BUFLEN // 18 + 1))[:BUFLEN]
assert len(PATTERN) == BUFLEN
TABLE = (0x189350, 80)
PATHS = ['Z.CFG', 'z.cfg', '  Z.CFG', 'SETUP.INI', 'INSTALL.SCR', 'HMISET.CFG', 'FIXSAVE.TXT',
         'ARENA2\\BIOG00T0.TXT', 'arena2\\biog03t0.txt', 'ARENA2\\CLASS00.CFG', 'ARENA2\\FACTION.TXT',
         'c:\\dagger\\arena2\\class01.cfg', 'D:\\DAGGER\\ARENA2\\BIOG06T0.TXT', '\\DAGGER\\Z.CFG',
         'ARENA2\\..\\Z.CFG', 'ARENA2\\MONSTER.BSA', 'ARENA2\\MIDI.BSA', 'MISSING.TXT',
         'ARENA2\\NOPE\\X', 'ARENA2', 'NEW.TMP', 'C:\\NEW2.TMP']
FLAGS = [0, 0x200, 0x100, 0x300, 0x2, 0x202, 0x22, 0x222, 0x21, 0x422, 0x242, 0x212, 0x1, 0x10, 0x80,
         0x122, 0x112, 0x312, 0x101]

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
base = e.uc.context_save()
mem = {a: e.read(a, n) for a, n in [(0x170000, 0x46000), (0x1000000, 0x1000)]}
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 600):
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    e.write(BUF, PATTERN)
    fmode = r.choice([0x100, 0x200])  # _fmode: text by default, or binary
    e.w32(0x189291, fmode)
    ops, live = [], []
    for _ in range(r.randrange(1, 25)):
        k = r.random()
        if k < 0.3 or not live:
            path = r.choice(PATHS)
            flags = r.choice(FLAGS) | (r.choice([0, 0x200]) if r.random() < 0.2 else 0)
            pmode = r.choice([0, 0x180, 0x100, 0x80])
            e.write(NAME, path.encode() + b'\0')
            h = e.call(0x9dc59, stack=[NAME, flags, pmode])
            ops.append('o %s %x %x=%x' % (path.encode('unicode_escape').decode().replace(' ', '_'), flags, pmode, h))
            if h != 0xFFFFFFFF:
                live.append(h)
        elif k < 0.45:
            h = r.choice(live + [r.choice([0, 1, 19, 25, 3])] if r.random() < 0.1 else live)
            cnt = r.choice([0, 1, 3, 20, 0x1ff, 0x200, 0x201, 1000, r.randrange(0x3000)])
            off = r.randrange(0, BUFLEN - cnt)
            got = e.call(0xa0b42, eax=h, edx=BUF + off, ebx=cnt)
            ops.append('w %x %x %x=%x' % (h, off, cnt, got))
        elif k < 0.7:
            h = r.choice(live + [r.choice([0, 1, 19, 25, 3])] if r.random() < 0.1 else live)
            cnt = r.choice([0, 1, 2, 7, 64, 300, 1000, 5000, r.randrange(0x10000)])
            off = r.randrange(0, BUFLEN - cnt)
            got = e.call(0xa00cb, eax=h, edx=BUF + off, ebx=cnt)
            ops.append('r %x %x %x=%x' % (h, off, cnt, got))
        elif k < 0.9:
            h = r.choice(live)
            whence = r.choice([0, 1, 2])
            off = r.choice([0, 1, 10, 100, 3000, -1, -5, -100, -5000, r.randrange(-50000, 50000)]) & 0xFFFFFFFF
            got = e.call(0xa006e, eax=h, edx=off, ebx=whence)
            ops.append('s %x %x %x=%x' % (h, off, whence, got))
        else:
            h = r.choice(live + [r.choice([7, 30])])
            got = e.call(0xa3917, eax=h)
            if h in live:
                live.remove(h)
            ops.append('c %x=%x' % (h, got))
    print('%d %x' % (n, fmode), '|', ' ; '.join(ops), '| %x %x %08x %08x' % (
        e.u32(0x1ad404), e.u32(0x1ad400), fnv(e.read(*TABLE)), fnv(e.read(BUF, BUFLEN))))
