"""FACTION.TXT loading (tests/factxt.rs): 1B69D on synthetic files and on
the real one (kind 'nofile': with both data roots elsewhere), and 1CA8C laying saved faction records over the loaded tree.

Synthetic files use invented keywords (random strings searched to hash
like each table entry), invented names and numbers: no game text. The
real FACTION.TXT case keeps only digests.

Line: case seed kind | file (hex, or 'real') | saved (hex, or '-') |
errors | errno, seed after, digests of DGROUP, the heap arena, the work
buffer and low memory 0..100h [| stale count.record]

1CA8C reads its count into a stack local [ebp-1Ch] and each record into
another [ebp-80h] (5Ch bytes): a read that gives less (a short save)
leaves the stack's stale bytes there. After the random cases (whose
saves are always whole) comes an aimed block on its own stream (seed *
1000 + 1) of short saves - the count cut short, fewer or partial records
than it claims - with a chosen count and record planted in those slots
at 1CAA7 (before the count's read; this session's own stale count is
huge, and the original would repeat the same failed read past any step
budget); those lines end with the planted words, which the test hands
to the port (FactionLoadHooks::saved_stale)."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from unicorn import UC_HOOK_CODE  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EBP  # noqa: E402

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

WORKBUF, WORKLEN = 0x600000, 90001
SAVENAME = 0x3F0000
FACFILE = 'DAGGER\\ARENA2\\FACTION.TXT'
SAVEFILE = 'DAGGER\\SAVE0\\FACVARS.DAT'
DG = (0x170000, 0x44000)

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
e.w32(0x147954, WORKBUF)
snap = dos.Snapshot(e, d)
errors = []
e.fatal_box('E', errors)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600


def khash(s):
    h = 0
    for c in s.encode():
        h = (h * 2 + (c + 0x20 if 0x41 <= c <= 0x5A else c)) & 0xFFFFFFFF
    return h


table = [struct.unpack('<H', e.read(0x179d9c + 6 * i, 2))[0] for i in range(19)]
kr = random.Random(7)
keywords = {}
for i, hv in enumerate(table):
    while i not in keywords:
        s = ''.join(kr.choice('abcdefghijklmnopqrstuvwxyzQ') for _ in range(kr.randrange(2, 8)))
        if khash(s) == hv:
            keywords[i] = s


def number():
    return r.choice(['0', '1', '-1', '5', '12', '100', '-100', '200', '255', '65535', '+7', '3000',
                     str(r.randrange(-500, 500)), str(r.getrandbits(16))])


def synthetic():
    out, ids = [], []
    depth = 0
    # fields 10, 17 and 18 scan to a CR only: with bare LF endings the
    # original runs on through memory, so LF-only files leave them out
    lf_only = r.random() < 0.15
    for k in range(r.randrange(1, 12)):
        if k:
            depth = max(0, min(15, depth + r.choice([-2, -1, 0, 0, 1, 1, 2])))
        fid = r.choice([r.randrange(0, 400), r.randrange(0, 0x10000), 0, 1, 2])
        ids.append(fid)
        lines = ['\t' * depth + '#%d' % fid]
        counts = [0, 0]
        for _ in range(r.randrange(0, 8)):
            i = r.randrange(19)
            if lf_only and i in (10, 17, 18):
                continue
            kw = keywords[i]
            if r.random() < 0.3:
                kw = kw.upper()
            sep = r.choice([': ', ':', ' ', ':\t', ' : '])
            if i == 1:
                # never empty: an empty value at the end of the file makes the
                # original skip past the text (NUL counts as a blank)
                val = r.choice('abcdefgh') + ''.join(r.choice('abcdefgh XYZ') for _ in range(r.randrange(0, 40)))
            elif i == 11:
                val = '%s %s' % (r.choice(['-1', '0', '1', '3', str(r.randrange(0, 600))]), number())
            elif i in (7, 8):
                # allies from +38h, enemies from +44h: past the 5Ch record the
                # original writes over its frame's locals (the port gives
                # None), so a record keeps within it: at most 9 allies (the
                # 4th..9th over the enemy slots) and 6 enemies
                room = 9 - counts[0] if i == 7 else 6 - counts[1]
                for _ in range(min(room, r.choice([1, 1, 2, 3, 4, 5]))):
                    counts[i - 7] += 1
                    lines.append('\t' * depth + kw + sep + str(r.choice(ids + [r.randrange(400)])))
                continue
            else:
                val = number()
            lines.append('\t' * depth + kw + sep + val)
        if r.random() < 0.2:
            lines.append('; ' + ''.join(r.choice('abc #:') for _ in range(r.randrange(0, 20))))
        if r.random() < 0.1:
            lines.append('')
        if r.random() < 0.05:
            lines.append('zzzq' + r.choice(['', ': 5']))  # unknown keyword: the error box
        out += lines
    eol = '\n' if lf_only else '\r\n'
    text = eol.join(out) + r.choice([eol, eol + eol])
    return text.encode(), ids


def saved(ids):
    n = r.choice([0, 1, 2, 4, 6])
    recs = []
    for k in range(n):
        rec = bytearray(fill(r.getrandbits(32), 0x5C))
        fid = r.choice(ids + [r.randrange(0x10000)]) if ids else r.randrange(400)
        rec[0x21:0x23] = struct.pack('<H', fid & 0xFFFF)
        rep = r.choice([0, 50, 100, 101, -100, -101, 300, -300, r.randrange(-0x8000, 0x8000)])
        rec[0x1D:0x1F] = struct.pack('<h', rep)
        recs.append(bytes(rec))
    return struct.pack('<I', n) + b''.join(recs)


PLANT = []
STALE = []


def _saved_stale(uc, addr, size, ud):
    ebp = uc.reg_read(UC_X86_REG_EBP)
    if PLANT:
        count, rec = PLANT
        uc.mem_write(ebp - 0x1c, count.to_bytes(4, 'little'))
        uc.mem_write(ebp - 0x80, rec)
        STALE.append((count, rec))


e.uc.hook_add(UC_HOOK_CODE, _saved_stale, begin=0x1caa7, end=0x1caa7)
e.uc.ctl_flush_tb()  # the boot translated blocks before the hook


def case(n, aim):
    snap.restore()
    errors.clear()
    e.write(WORKBUF, bytes(WORKLEN))
    e.write(0, bytes(0x10000))  # low memory: only wild pointers write here
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    real = r.random() < 0.1
    if real:
        text, ids = None, list(range(0, 400, 7))
    else:
        text, ids = synthetic()
        d.files[FACFILE] = bytearray(text)
    kind = 'saved' if aim else r.choice(['text', 'saved'])
    if kind == 'text' and r.random() < 0.08:
        # neither data root holds the file: the failed open's error box
        kind = 'nofile'
        e.write(0x191834, b'd:\\nowhere\\\0')
        e.write(0x1917E4, b'c:\\nowhere\\\0')
    blob = None
    res = 'ok'
    try:
        if kind != 'saved':
            e.call(0x1b69d)
        else:
            blob = saved(ids)
            if aim:
                # short: the count cut, or records missing or cut
                cut = r.choice([0, 1, 2, 3, 4, 4 + r.randrange(0, 0x5c), r.randrange(4, len(blob) + 1)])
                blob = blob[:cut]
                rec = bytearray(fill(r.getrandbits(32), 0x5c))
                rec[0x21:0x23] = struct.pack('<H', r.choice(ids + [0xffff]) & 0xffff if ids else 0)
                rec[0x1D:0x1F] = struct.pack('<h', r.choice([0, 100, 101, -101, 0x7fff]))
                # the count's bytes past what the read gives: a small or
                # negative count (a huge one repeats past any budget)
                PLANT.extend([r.choice([0, 1, 2, 3, 6, 0xffffffff, 0x80000000, 0xff000000]), bytes(rec)])
            d.files[SAVEFILE] = bytearray(blob)
            e.write(SAVENAME, b'SAVE0\\FACVARS.DAT\0')
            fd = e.call(0x9dc59, stack=[SAVENAME, 0x200, 0])
            e.call(0x1ca8c, eax=fd)
    except emu.GameExit:
        res = 'exit'  # the fatal error box 50069 ended the game
    except (emu.Fault, emu.Hang):
        res = 'fault'
    top = d.arena
    line = '%d %x %s | %s | %s | %s %s | %x %x %08x %08x %08x %08x' % (
        n, seed, kind, 'real' if real else text.hex(), blob.hex() if blob is not None else '-',
        res, ' ; '.join(errors) or '-', e.u32(0x1ad404), e.u32(emu.RAND_SEED),
        fnv(e.read(*DG)), fnv(e.read(0x1000000, top - 0x1000000)), fnv(e.read(WORKBUF, WORKLEN)),
        fnv(e.read(0, 0x100)))
    if aim:
        line += ' | stale ' + (' '.join('%x.%s' % (c, rec.hex()) for c, rec in STALE) or '-')
    print(line)
    PLANT.clear()
    STALE.clear()


for n in range(count):
    case(n, False)

# aimed block: short saves over planted stale counts and records
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 150):
    case(n, True)
