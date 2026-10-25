"""region.c on one booted session (tests/region.rs replays it line by
line): loading POLITIC.PAK, CLIMATE.PAK and REGFLAT.BIN (1FE74, through
6CB53 load_file and A1235 filelength), the run-length lookups (201B8 via
region 20089, terrain 2010F/20057/2001F, climate kind 1FFF1), entering a
region (1FF92/1FF3F, with 86314 and 1DF7F stubbed), expiring timed
quest-map objects (1FE4D/1FD7C on the real object system), freeing the
tables (1FEBD), and last a missing file (the original faults).

Lines (in order):
  load | heap-top digests
  terrain X Z | kind region climate-kind 19627B 196285
  here X Z | kind 19627B 196285
  check X Z CUR | result calls
  expire NODES | digests     (NODES: parent:kind:n:due,due..;...)
  free | digests
  missing | fault|ok"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import leakcheck  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

NAME, FILES_AREA, DIRS_AREA, PLAYER = 0x3F0000, 0x360000, 0x368000, 0x330000
GLOBALS = [(0x196b00, 8), (0x0c0ba8, 4), (0x19627b, 1), (0x196285, 1), (0x196268, 2), (0x195b30, 4),
           (0x196abc, 4), (0x188a40, 0x90)]

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
e.w32(0x1A49FC, DIRS_AREA)
e.w32(0x1A49F8, DIRS_AREA)
e.w32(0x1A49F4, FILES_AREA)
e.w32(0x1A4A00, FILES_AREA)
e.w32(0x1A4A08, 0)
for fn, s in ((0x6D491, 'POLITIC.PAK'), (0x6D491, 'CLIMATE.PAK'), (0x6D491, 'REGFLAT.BIN'),
              (0x6D430, 'dummy')):
    e.write(NAME, s.encode() + b'\0')
    e.call(fn, eax=NAME)
e.call(0x8d8cc)

def rows01(f):
    """Columns where map rows 0 and 1 differ (the row clamp's edge)."""
    data = open(os.path.join(sys.argv[2], 'ARENA2', f), 'rb').read()

    def row(n):
        p, out = int.from_bytes(data[4 * n:4 * n + 4], 'little'), []
        while len(out) < 1004:
            ln = int.from_bytes(data[p:p + 2], 'little', signed=True)
            out += [data[p + 2]] * max(ln, 0)
            p += 3
        return out[:1004]
    a, b = row(0), row(1)
    # 201B8 counts columns from 1 (x = 1 is a run's first entry)
    return [c - 2 for c in range(2, 1004) if a[c - 1] != b[c - 1]]


EDGE = sorted(set(rows01('POLITIC.PAK') + rows01('CLIMATE.PAK')))
calls = []
e.fatal_box('E', calls)
e.record(0x86314, 'L', calls, regs=())
e.record(0x1df7f, 'R', calls, regs=('eax',))


def digests():
    out = ['%08x' % fnv(b''.join(e.read(a, n) for a, n in GLOBALS))]
    out.append('%x %08x' % (d.arena, fnv(e.read(0x1000000, d.arena - 0x1000000))))
    out.append('%08x' % fnv(e.read(0x1a94d4, 0x600)))
    return ' '.join(out)


e.call(0x1fe74)
print('load |', digests(), ' ; '.join(calls) or '-')
calls.clear()

for n in range(count):
    leakcheck.fresh(e, d)
    k = r.random()
    col = r.choice([r.randrange(-2, 1002), r.randrange(0, 1000), 0, 999, 1000, -1])
    row = r.choice([r.randrange(-3, 504), r.randrange(0, 500), 0, 499, 500, 1])
    if r.random() < 0.1 and EDGE:  # the top rows, where the clamp matters
        col, row = r.choice(EDGE), r.choice([499, 500, 501])
    x = (col * 0x8000 + r.randrange(0x8000)) & 0xFFFFFFFF
    z = (row * 0x8000 + r.randrange(0x8000)) & 0xFFFFFFFF
    if k < 0.55:
        kind = e.call(0x20057, eax=x, edx=z) & 0xFF
        reg = e.call(0x20089, eax=x, edx=z) & 0xFF
        ck = e.call(0x1fff1)
        print('terrain %x %x | %x %x %x %x %x' % (x, z, kind, reg, ck, e.u8(0x19627b), e.u8(0x196285)))
    elif k < 0.62:
        # travel's pixel cost 9D242 on the real terrain (the sea flag
        # 196285 the lookup sets is travel's "at sea")
        px, pz = r.randrange(0, 1000), r.randrange(0, 500)
        if r.random() < 0.1 and EDGE:
            px, pz = r.choice(EDGE), r.choice([0, 499])
        speed = r.choice([0x80, 0xC0, 0x100, r.randrange(0, 0x200)])
        opts = r.choice([0, 8, 0x20, 0x28, 2])
        ship = r.choice([0, 0, 1])
        e.w32(0x1aa69c, speed)
        e.w16(0x178a0e, opts)
        e.w32(0x195be0, PLAYER + 0x100)
        e.w32(PLAYER + 0x100 + 0x78, ship)
        e.w32(0x1aa674, 0)
        cost = e.call(0x9d242, eax=px, edx=pz)
        print('cost %x %x %x %x %x | %x %x %x' % (px, pz, speed, opts, ship, cost, e.u32(0x1aa674),
                                                 e.u8(0x196285)))
    elif k < 0.7:
        e.w32(0x195aa4, PLAYER)
        e.w32(PLAYER + 7, x)
        e.w32(PLAYER + 0xF, z)
        kind = e.call(0x2001f)
        print('here %x %x | %x %x %x' % (x, z, kind, e.u8(0x19627b), e.u8(0x196285)))
    elif k < 0.85:
        e.w32(0x195aa4, PLAYER)
        e.w32(PLAYER + 7, x)
        e.w32(PLAYER + 0xF, z)
        cur = r.choice([r.randrange(0, 62), e.call(0x20089, eax=x, edx=z) & 0xFF, 0x1F, 0xFF])
        e.w8(0x196268, cur)
        calls.clear()
        res = e.call(0x1ff92)
        print('check %x %x %x | %x %s %x %x %x' % (x, z, cur, res, ' ; '.join(calls) or '-',
                                                  e.u8(0x196268), e.u8(0x196269), e.u32(0x195b30)))
    else:
        # a few timed objects under the quest-map root
        clock = r.getrandbits(32) if r.random() < 0.2 else r.randrange(0, 10 ** 7)
        e.w32(0x195bf4, clock)
        root = e.u32(0x1959a8)
        objs = [root]
        spec = []
        for _ in range(r.randrange(0, 8)):
            pi = r.randrange(len(objs))
            kind = r.choice([0x39, 0x39, 0x3A, 0x3A, 2, 0x26])
            nrec = r.choice([0, 1, 2, 3, 5])
            dues = [r.choice([clock, clock + 1, clock - 1 & 0xFFFFFFFF, r.getrandbits(32), 0])
                    for _ in range(nrec)]
            due3a = r.choice([clock, clock + 1, (clock - 1) & 0xFFFFFFFF, r.getrandbits(32)])
            size = 6 + 0x1A * max(nrec, 1)
            o = e.call(0x8dce3, eax=objs[pi], edx=0, ebx=size)
            e.w8(o, kind)
            e.w16(o + 0x17, nrec)
            e.w32(o + 0x2B, due3a)
            for i, t in enumerate(dues):
                e.w32(o + 0x47 + 0x1A * i + 2, t)
            objs.append(o)
            spec.append('%d:%x:%x:%x:%s' % (pi, kind, size, due3a, ','.join('%x' % t for t in dues) or '-'))
        calls.clear()
        try:
            e.call(0x1fe4d)
            res = 'ok'
        except (emu.Fault, emu.Hang):
            res = 'fault'
        print('expire %x %s | %s %s' % (clock, ';'.join(spec) or '-', res, digests()))
        if res == 'fault':
            break

e.call(0x1febd)
print('free |', digests())
# last: a file that is not there (the fatal error box ends the game; with
# it returning the original would zero from address 0)
e.write(NAME, b'NOFILE.PAK\0')
calls.clear()
try:
    e.call(0x6cb53, eax=NAME, edx=0x320000)
    res = 'ok'
except emu.GameExit:
    res = 'exit'
except (emu.Fault, emu.Hang):
    res = 'fault'
print('missing |', res, ' ; '.join(calls) or '-')
