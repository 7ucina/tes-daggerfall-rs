"""objlib.c's sample cache (85A51 a sample by id, 85BB2 the trim) and
sound.c's wrappers that play a sample by id (69938 from an object, 6998C
as it is, 699D8 from a point, 69A62 looping on channel 3, 69AB8 forced):
tests/sfxcache.rs, src/samples.rs and src/sound.rs.

Per run (argv[3] the seed, argv[4] the ops; three runs from successive
seeds): a fresh boot, ARENA2\\DAGGER.SND (name at 300F00h) opened at [1A9448] by
12E04 (as the game's init), sound on with a digital device (as harness/gen_audiosfx.py:
the four channels free, the camera, the settings and six objects at
300000h). The game clock [1959AC] steps between ops. HMI SOS's digital
calls and DPMI's lock and unlock are stubbed and logged (A2460 answers
"not done", A2504 handles count up); the cache's allocations, its reads
and the checked copies run for real.

After each run's ops, aimed ones (last-4.md): `trim HELD` (85BB2 from
that total: down to exactly 40000h, from 5FFFFh and from 60000h) and
`slot255 K ID` (slot K's entry moved to slot 255, then 85A51 of its id).

Line: `run SEED | the objects' positions (addr:value)`, then per op: op args | the clock
[1959AC] | result | calls | fnv of DGROUP
below 1B4000 | fnv of the cached samples' data (slot order)."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
from fill import fnv  # noqa: E402

seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
nops = int(sys.argv[4]) if len(sys.argv) > 4 else 300
snd = open(os.path.join(sys.argv[2], 'ARENA2', 'DAGGER.SND'), 'rb').read()
n = struct.unpack('<h', snd[:2])[0]
IDS = [struct.unpack('<I', snd[len(snd) - n * 8 + 8 * i:][:4])[0] for i in range(n)]
CHANNELS, FREE = 0x1a3ae8, 0x12345678
CAMERA, SETTINGS, OPTIONS = 0x300000, 0x300100, 0x300180
OBJS = [0x300200 + 0x40 * i for i in range(6)]
SLOTS, HELD = 0x1a842c, 0x1a9434


def cached(e):
    b = b''
    for i in range(0x100):
        data = e.u32(0x1a8438 + 0x10 * i)
        if data:
            b += e.read(data, e.u32(0x1a8434 + 0x10 * i))
    return fnv(b)


for run in range(3):
    seed = seed0 + run
    r = random.Random(seed)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    log = []
    handles = [0x10]

    def started():
        handles[0] += 1
        return handles[0]

    for addr, tag, regs, ret in [(0xa2460, 'done', ('eax', 'edx'), lambda: 0),
                                 (0xa2504, 'start', ('eax', 'edx'), started),
                                 (0xa2687, 'stop', ('eax', 'edx'), None), (0xa20bf, 'pan', ('eax', 'edx', 'ebx'), None),
                                 (0xa1ed5, 'vol', ('eax', 'edx', 'ebx'), None),
                                 (0x994f0, 'lock', ('eax', 'edx'), None), (0x9957d, 'unlock', ('eax', 'edx'), None)]:
        e.record(addr, tag, log, regs=regs, ret=ret)
    e.write(0x300f00, b'ARENA2\\DAGGER.SND\0')
    e.w32(0x1a9448, e.call(0x12e04, eax=0x300f00, edx=0, ebx=0))
    assert e.u32(0x1a9448) < 0x100
    for a, w, v in [(0x1a3f5d, 1, 1), (0x18dd5c, 4, 0xe016), (0x18dd54, 4, 0xa009), (0x18dd60, 4, 1),
                    (0x195aa4, 4, CAMERA), (0x195bf8, 4, SETTINGS), (0x195bec, 4, OPTIONS),
                    (0x1a3f2c, 4, 0x400), (SETTINGS + 2, 2, 0x7f), (CAMERA + 7, 4, 0x1000),
                    (CAMERA + 0xb, 4, 0x40), (CAMERA + 0xf, 4, 0x2000), (0x1959ac, 4, 0x100)]:
        {1: e.w8, 2: e.w16, 4: e.w32}[w](a, v)
    pos = []
    for o in OBJS:
        for k, c in ((7, 0x1000), (0xb, 0x40), (0xf, 0x2000)):
            pos.append((o + k, (c + r.randrange(-0x500, 0x500)) & 0xFFFFFFFF))
            e.w32(*pos[-1])
    for ch in range(4):
        e.w32(CHANNELS + 0x10c * ch + 0xf0, FREE)
    print('run %d | %s' % (seed, ' '.join('%x:%x' % p for p in pos)))
    for k in range(nops):
        e.w32(0x1959ac, e.u32(0x1959ac) + r.choice((0, 0, 1, 5, r.randrange(100))))
        del log[:]
        # mostly a few ids again and again (the cache's hits), some fresh
        sid = r.choice(IDS[:12] if r.random() < 0.5 else IDS)
        x = r.random()
        if x < 0.55:
            op, args, res = 'get', [sid], e.call(0x85a51, eax=sid)
        elif x < 0.7:
            args = [sid, r.choice(OBJS + [0]), r.choice((0, 0x10, 0x5a, 0x7f, 0x80, 0xffffffff, 0xfffffffe))]
            op, res = 'play', e.call(0x69938, eax=args[0], edx=args[1], ebx=args[2])
        elif x < 0.78:
            op, args, res = 'plain', [sid], e.call(0x6998c, eax=sid)
        elif x < 0.9:
            args = [sid, 0x1000 + r.randrange(-0x600, 0x600), 0x40, 0x2000 + r.randrange(-0x600, 0x600),
                    r.choice((0, 0x5a, 0x7f, 0x80))]
            op, res = 'at', e.call(0x699d8, eax=args[0], edx=args[1], ebx=args[2], ecx=args[3], stack=(args[4],))
        else:
            args = [sid, r.choice(OBJS + [0])]
            op = r.choice(('held', 'forced'))
            res = e.call(0x69a62 if op == 'held' else 0x69ab8, eax=args[0], edx=args[1])
        print('%s %s | %x | %x | %s | %08x | %08x' % (op, ' '.join('%x' % a for a in args), e.u32(0x1959ac), res,
                                                   ','.join(log) or '-',
                                              fnv(e.read(0x170000, 0x44000)), cached(e)))
    # aimed, after the run's ops: the trim from exactly 40000h plus the
    # oldest samples' sizes (it stops at exactly 40000h), from 5FFFFh (no
    # trim) and 60000h (a trim); a hit found only in slot 255 (its entry
    # moved there: the scan reads slots 0..255)
    clock = e.u32(0x1959ac)
    old = sorted((e.u32(SLOTS + 0x10 * i), i) for i in range(0x100)
                 if e.u32(SLOTS + 0x10 * i + 0xc) and (e.u32(SLOTS + 0x10 * i) ^ 0x80000000) < (clock ^ 0x80000000))
    held = 0x40000
    for _, i in old:
        held += e.u32(SLOTS + 0x10 * i + 8)
        if held >= 0x60000:
            break
    for op, args in [('trim', [held]), ('trim', [0x5ffff]), ('slot255', None), ('trim', [0x60000])]:
        del log[:]
        if op == 'slot255':
            # the first slot still holding a sample after the trims
            used = [i for i in range(0xff) if e.u32(SLOTS + 0x10 * i + 0xc)]
            if not used:
                continue
            args = [used[0], e.u32(SLOTS + 0x10 * used[0] + 4)]
        if op == 'trim':
            e.w32(HELD, args[0])
            res = e.call(0x85bb2)
        else:
            e.write(SLOTS + 0x10 * 0xff, e.read(SLOTS + 0x10 * args[0], 0x10))
            e.w32(SLOTS + 0x10 * args[0] + 4, 0xffffffff)
            res = e.call(0x85a51, eax=args[1])
        print('%s %s | %x | %x | %s | %08x | %08x' % (op, ' '.join('%x' % a for a in args), e.u32(0x1959ac),
                                                   res if op != 'trim' else 0, ','.join(log) or '-',
                                                   fnv(e.read(0x170000, 0x44000)), cached(e)))
    e.close()
