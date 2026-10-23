"""The C runtime's clock and write side, and the memory checker's report
(src/crt.rs, src/stdio.rs; tests/crt.rs), on a booted machine restored per
case. Each case sets the DOS model's clock and its writes, then runs one
kind of operation:
  time      B6E97 time(T)
  mktime    B8ADA on a struct tm at TM (fields odd and out of range too)
  ctime     B6FF9 on a time_t at T (daylight saving's edges aimed at)
  report    1-3 sprintf A0F5C calls, buffer and/or format below 10h among
            them: the checker's report (MEMCHECK.LOG and its header,
            stdout through the handler [189330]) under random settings
  stream    fopen A3093 a file for writing (or Z.CFG for reading), then
            fputc AD34B / fputs B6E16 / fprintf B702B / printf 9DAEE /
            fflush B704C, and maybe fclose A31C7

Line: op n | clock (8 hex) | writes (addr:hex, ...) | operations (';') |
results (',') | digests: DGROUP below the start-up stack, the used arena,
low memory (1000h), each file written (name:length:fnv)."""
import calendar
import datetime
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

T, TM, STRS, ARGV = 0x300000, 0x300100, 0x301000, 0x302000
NAME = 0x303000

exe, game = sys.argv[1], sys.argv[2]
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000

e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
snap = dos.Snapshot(e, d)


def w32(v):
    return (v & 0xFFFFFFFF).to_bytes(4, 'little')


def w16(v):
    return (v & 0xFFFF).to_bytes(2, 'little')


def clock():
    k = r.random()
    if k < 0.3:  # around daylight saving's edges (first Sunday in April, last in October)
        y = r.randrange(1980, 2100)
        if r.random() < 0.5:
            dd = datetime.date(y, 4, 1)
            dd += datetime.timedelta((6 - dd.weekday()) % 7)
        else:
            dd = datetime.date(y, 10, 31)
            dd -= datetime.timedelta((dd.weekday() + 1) % 7)
        dd += datetime.timedelta(r.choice([0, 0, 0, -1, 1]))
        h, mi = r.choice([(1, 59), (2, 0), (2, 1), (0, 0), (3, 0), (1, 0), r.choice([(r.randrange(24), r.randrange(60))])])
    elif k < 0.4:  # the years' ends, leap days
        y = r.randrange(1980, 2108)
        dd = r.choice([datetime.date(y, 1, 1), datetime.date(y, 12, 31), datetime.date(y, 2, 28),
                       datetime.date(y, 3, 1)] + ([datetime.date(y, 2, 29)] if calendar.isleap(y) else []))
        h, mi = r.choice([(0, 0), (23, 59), (r.randrange(24), r.randrange(60))])
    else:
        dd = datetime.date(1980, 1, 1) + datetime.timedelta(r.randrange(46000))
        h, mi = r.randrange(24), r.randrange(60)
    return [dd.year, dd.month, dd.day, (dd.weekday() + 1) % 7, h, mi, r.choice([0, 59, r.randrange(60)]),
            r.choice([0, 49, 50, 99, r.randrange(100)])]


def edge_time():
    """A time_t near a daylight-saving change (local 2:00 EST/EDT)."""
    y = r.randrange(1970, 2106)
    if r.random() < 0.5:
        dd = datetime.date(y, 4, 1)
        dd += datetime.timedelta((6 - dd.weekday()) % 7)
        utc = 7  # 2:00 EST
    else:
        dd = datetime.date(y, 10, 31)
        dd -= datetime.timedelta((dd.weekday() + 1) % 7)
        utc = 6  # 2:00 EDT
    base = (dd - datetime.date(1970, 1, 1)).days * 86400 + utc * 3600
    return (base + r.choice([0, -1, 1, -3600, 3600, -86400, 86400, r.randrange(-7200, 7200)])) & 0xFFFFFFFF


free = [STRS]


def strs(writes, items):
    """Strings from STRS on (each case starts again there); their addresses."""
    out = []
    for s in items:
        writes.append((free[0], s + b'\0'))
        out.append(free[0])
        free[0] += len(s) + 1
    return out


def text(lo, hi):
    alpha = b'abcXYZ019 .,:\\%\n\t'
    return bytes(r.choice(alpha) for _ in range(r.randint(lo, hi))).replace(b'%', b'%%')


def fmt_and_args():
    """A format with a few conversions and their arguments (no strings)."""
    parts, args = [], []
    for _ in range(r.randrange(4)):
        parts.append(text(0, 6))
        c = r.choice([b'%d', b'%u', b'%x', b'%04X', b'%c', b'%-5d', b'%%'])
        parts.append(c)
        if c != b'%%':
            args.append(r.choice([0, 1, 0x41, 0xFFFFFFFF, r.getrandbits(32)]))
    parts.append(text(0, 4))
    return b''.join(parts), args


for n in range(count):
    snap.restore()
    e.write(0, bytes(0x10000))  # low memory: dos.Snapshot keeps 10000h up
    free[0] = STRS
    clk = clock()
    d.clock = list(clk)
    writes = []
    op = r.choice(['time', 'mktime', 'ctime', 'report', 'report', 'report', 'stream', 'stream'])
    ops, res = [], []
    if op == 'time':
        writes.append((T, w32(r.getrandbits(32))))
    elif op == 'mktime':
        k = r.random()
        if k < 0.5:
            v = [r.randrange(60), r.randrange(60), r.randrange(24), r.randrange(1, 32), r.randrange(12),
                 r.randrange(70, 207)]
        elif k < 0.85:
            v = [r.randrange(-200, 200), r.randrange(-200, 200), r.randrange(-50, 50), r.randrange(-40, 70),
                 r.randrange(-30, 40), r.randrange(-10, 220)]
        else:
            v = [r.choice([0, -1, 0x7FFFFFFF, -0x80000000, r.getrandbits(32)]) for _ in range(6)]
        v += [r.getrandbits(32), r.getrandbits(32), r.choice([-1, -1, 0, 1, 5])]
        writes.append((TM, b''.join(w32(x) for x in v)))
    elif op == 'ctime':
        t = edge_time() if r.random() < 0.5 else r.choice([0, 0xFFFFFFFF, 0x7FFFFFFF, r.getrandbits(32),
                                                            r.randrange(315532800, 2147483647)])
        writes.append((T, w32(t)))
        writes.append((0x1AD4C0, w32(r.getrandbits(32)) * 9))
    elif op == 'report':
        # the checker's settings, the log's state, the call site
        opts = 0xBA ^ r.choice([0, 0, 0x20, 0x08, 0x80, 0x01, 0x10, r.randrange(256)])
        writes.append((0x188A43, bytes([opts])))
        if r.random() < 0.5:
            writes.append((0x188A42, bytes([r.randrange(256) & ~2])))
        writes.append((0x189330, w32(r.choice([0xADE60, 0xADE60, 0x9DBF9]))))
        if r.random() < 0.4:
            path = r.choice([b'C:\\SRC\\MAGIC.C', b'FILE.C', b'\\A\\B\\', b'X' * 17])  # the site is built in 20h bytes of stack
            fp, = strs(writes, [path])
            writes.append((0x188AA4, w32(fp)))
            writes.append((0x188AA8, w32(r.choice([0, 1, 1234, 0xFFFFFFFF]))))
        writes.append((0x188AAC, bytes([r.choice([0, 0, 0x15, 0x16, r.randrange(0x40)])])))
        writes.append((0x188AAD, bytes([r.choice([0, 0, 1, 2])])))
        writes.append((0x188ACC, bytes([r.choice([0, 0, 1, 2])])))
        writes.append((0x188ACE, bytes([r.choice([0, 0, 1, 3])])))
        if r.random() < 0.3:
            argv = strs(writes, [b'C:\\DAGGER\\FALL.EXE', b'Z.CFG', b'-x', b'arg three'][:r.randrange(1, 5)])
            argc = r.choice([len(argv), 0, 1])
            writes.append((ARGV, b''.join(w32(a) for a in argv) + w32(0)))
            writes.append((0x1889FC, w32(argc)))
            writes.append((0x188A00, w32(r.choice([ARGV, ARGV, 0]))))
        if r.random() < 0.3:
            writes += [(0x188A4A, w16(r.getrandbits(16))), (0x188A48, w16(r.getrandbits(16))),
                       (0x188A72, w16(r.getrandbits(16))), (0x188A74, w16(r.getrandbits(16))),
                       (0x188A76, bytes([r.randrange(256)])), (0x18D85C, bytes([r.randrange(2)])),
                       (0x18D958, bytes([r.randrange(2)])), (0x18929C, w32(r.randrange(2))),
                       (0x1AA6E4, w32(r.getrandbits(20)))]
        if r.random() < 0.2:
            writes.append((0x1892F4, bytes([0xFF] if r.random() < 0.5 else [r.randrange(255), 0, 0, 0, 0, 0, 0, 0xFF])))
        # a format in low memory: no %s or %n (random pointers), NUL-ended
        low = bytes(r.choice(b'AB%dxu9-. ') for _ in range(r.randrange(15))) + b'\0'
        writes.append((0, low))
        calls = r.randrange(1, 4)
        for _ in range(calls):
            f, args = fmt_and_args()
            fa, = strs(writes, [f])
            ba = 0x304000 + 0x100 * len(ops)
            # one of the two below 10h (both: the output runs over the format
            # it is reading and on through memory)
            k = r.random()
            if k < 0.45:
                ba = r.randrange(16)
            elif k < 0.8:
                fa = r.randrange(16)
            ops.append('s %x %x %s' % (ba, fa, ' '.join('%x' % a for a in args)))
    else:
        writes.append((NAME, b'OUT.TXT\0'))
        writes.append((NAME + 0x10, r.choice([b'w', b'wb', b'w+', b'wt', b'r+b']) + b'\0'))
        writes.append((NAME + 0x20, b'Z.CFG\0'))
        writes.append((NAME + 0x28, b'r\0'))
        ops.append('o' if r.random() < 0.85 else 'or')
        for _ in range(r.randrange(1, 8)):
            k = r.random()
            if k < 0.3:
                ops.append('c %x' % r.choice([0x0A, 0x41, 0x0D, 0x1A, r.randrange(256)]))
            elif k < 0.6:
                s = text(0, r.choice([10, 200, 0x1100]))
                at = 0x304000 + 0x2000 * len(ops)
                writes.append((at, s + b'\0'))
                ops.append('p %x' % at)
            elif k < 0.8:
                f, args = fmt_and_args()
                at = 0x304000 + 0x2000 * len(ops)
                writes.append((at, f + b'\0'))
                ops.append(('f %x ' % at) + ' '.join('%x' % a for a in args))
            elif k < 0.9:
                f, args = fmt_and_args()
                at = 0x304000 + 0x2000 * len(ops)
                writes.append((at, f + b'\n\0'))
                ops.append(('P %x ' % at) + ' '.join('%x' % a for a in args))
            else:
                ops.append('F')
        if r.random() < 0.7:
            ops.append('C')
    for a, b in writes:
        e.write(a, b)
    try:
        if op == 'time':
            res.append(e.call(0xB6E97, eax=T))
        elif op == 'mktime':
            res.append(e.call(0xB8ADA, eax=TM))
        elif op == 'ctime':
            res.append(e.call(0xB6FF9, eax=T))
        elif op == 'report':
            for o in ops:
                f = o.split(' ')
                vals = [int(x, 16) for x in f[1:] if x]
                res.append(e.call(0xA0F5C, stack=vals))
        else:
            fp = 0
            for o in ops:
                f = o.split(' ')
                if f[0] == 'o':
                    fp = e.call(0xA3093, eax=NAME, edx=NAME + 0x10)
                    res.append(fp)
                elif f[0] == 'or':
                    fp = e.call(0xA3093, eax=NAME + 0x20, edx=NAME + 0x28)
                    res.append(fp)
                elif fp == 0:
                    res.append(0)
                elif f[0] == 'c':
                    res.append(e.call(0xAD34B, eax=int(f[1], 16), edx=fp))
                elif f[0] == 'p':
                    res.append(e.call(0xB6E16, eax=int(f[1], 16), edx=fp))
                elif f[0] == 'f':
                    res.append(e.call(0xB702B, stack=[fp] + [int(x, 16) for x in f[1:] if x]))
                elif f[0] == 'P':
                    res.append(e.call(0x9DAEE, stack=[int(x, 16) for x in f[1:] if x]))
                elif f[0] == 'F':
                    res.append(e.call(0xB704C, eax=fp))
                elif f[0] == 'C':
                    res.append(e.call(0xA31C7, eax=fp))
                    fp = 0
        out = ','.join('%x' % (v & 0xFFFFFFFF) for v in res)
    except (emu.Fault, emu.Hang) as x:
        print(n, repr(x)[:200], file=sys.stderr)
        out = 'fault'
    files = ' '.join('%s:%x:%08x' % (k, len(v), fnv(bytes(v))) for k, v in sorted(d.files.items()))
    digs = '%08x %08x %08x' % (fnv(e.read(0x170000, 0x44000)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
                               fnv(e.read(0, 0x1000)))
    print('%s %d | %s | %s | %s | %s | %s %s' % (
        op, n, ' '.join('%x' % c for c in clk), ','.join('%x:%s' % (a, b.hex()) for a, b in writes),
        ';'.join(ops) or '-', out, digs, files or '-'))
