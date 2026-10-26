"""XnGine's preparation of a loaded 3D model, 13FE15 (src/xnmodel.rs,
tests/xnmodel.rs): real ARCH3D.BSA records read (13260) into a cleared
buffer, some altered, then 13FE15 run on them. One booted session with
ARCH3D.BSA open (as gen_model.py's), restored before each case.

The alterations (each "OFF:W:V", a W-byte store at the buffer + OFF after
the read) aim at: the old-version path (a v2.7 record marked v2.5, its
point numbers scaled), both exits (400h vertices or more in an old model,
a plane of more than 18h points, a point that isn't a vertex), the
texture axes' zero lengths (a point repeated), animation frames (+10h,
+14h and a frame table past the record), planes switched between
textured and not, huge coordinates (the divisions' overflow), and a few
random bytes (faults). The buffer sits at BUF, or so the record ends just
under the top of memory (the walks past it fault).

Every page a case writes outside dos.Snapshot's ranges is put back
before the next (a misparsed model writes anywhere). Stubbed: the exits' shut-downs (C addr) and DOS: int 21h AH=9 (M edx),
AH=4Ch (the run ends: "exit").

A case whose original runs out of budget (a count of 0 walks round the 32
bits) is drawn again: the port would walk as long.

Line: case | record buf | alterations | result | calls fnv | digests"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402
from unicorn import UC_HOOK_MEM_WRITE  # noqa: E402

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
BUF, AREA = 0x700000, 0x20000
TOP = 0x2000000
SCRATCH, SCRATCH_LEN = 0x120288, 0x2C
V26 = 0x362E3276

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
for a, v in ((0x1A49FC, DIRS_AREA), (0x1A49F8, DIRS_AREA), (0x1A49F4, FILES_AREA), (0x1A4A00, FILES_AREA),
             (0x1A4A08, 0)):
    e.w32(a, v)
e.write(NAME, b'ARCH3D.BSA\0')
e.call(0x6D491, eax=NAME)
e.write(NAME, b'dummy\0')
e.call(0x6D430, eax=NAME)
e.write(NAME, b'ARCH3D.BSA\0')
bsa = e.call(0x12e04, eax=NAME, edx=0, ebx=0)
nrec = e.u16(0x19632C + 2 * bsa)
dirp = e.u32(0x1962B4 + 4 * bsa)
SIZES = [e.u32(dirp + 8 * i + 4) for i in range(nrec)]
snap = dos.Snapshot(e, d)
# a misparsed model writes anywhere: the pages the snapshot doesn't keep
# (its ranges' gaps up to the top) are put back too, those a case wrote
GAPS = [(0x1B6000, 0x3E0000), (0x400000, 0x1000000), (getattr(d, 'arena', None) or 0x1000000, TOP)]
KEPT = [(a, e.read(a, b - a)) for a, b in GAPS]
dirty = set()


def wrote(uc, access, addr, size, value, _):
    dirty.add(addr & ~0xFFF)
    dirty.add((addr + size - 1) & ~0xFFF)


for a, b in GAPS:
    e.uc.hook_add(UC_HOOK_MEM_WRITE, wrote, begin=a, end=b - 1)


def put_back():
    for pg in sorted(dirty):
        for (a, b), (_, k) in zip(GAPS, KEPT):
            if a <= pg < b:
                e.write(pg, k[pg - a:pg - a + 0x1000])
    dirty.clear()

calls = []
for a in (0x142764, 0x152BA8, 0x12A230, 0x143700, 0x149EF8):
    e.stub(a, lambda m, a=a: calls.append('C %x' % a))   # in order with DOS's lines
orig21 = d._int21


def int21(ah, al, eax):
    if ah == 9:
        calls.append('M %x' % e.reg('edx'))
    elif ah == 0x4C:
        calls.append('X %x' % al)
        e.exited = al
        e.uc.emu_stop()
    else:
        orig21(ah, al, eax)


d._int21 = int21

def model(buf):
    """The loaded record's planes: (offset, count, texture) each."""
    planes, p = [], e.u32(buf + 0x3C)
    for _ in range(min(e.u32(buf + 8), 0x400)):
        if p + 8 > AREA or buf + p + 8 > TOP:
            break
        c = e.u8(buf + p)
        planes.append((p, c, e.u16(buf + p + 2)))
        p += 8 + 8 * c
    return planes


def alter(buf, size):
    """Alterations: a list of (offset, width, value)."""
    out = []
    planes = model(buf)
    nv = e.u32(buf + 4)
    voff = e.u32(buf + 0x30)
    k = r.random()
    if k < 0.45 or not planes:
        pass
    elif k < 0.53:
        out.append((0, 4, 0x352E3276))                        # v2.5: points scaled
        if r.random() < 0.3:
            out.append((4, 4, r.choice([0x400, 0x401, 0x3FF, 0xFFFFFFFF])))
    elif k < 0.58:
        p, c, _ = r.choice(planes)                            # too many points
        out.append((p, 1, r.choice([0x19, 0x18, 0x20])))
    elif k < 0.66:
        p, c, _ = r.choice(planes)                            # a point not a vertex
        if c:
            j = r.randrange(c)
            v = r.choice([nv * 12, nv * 12 - 12, r.randrange(nv) * 12 + r.randrange(1, 12), 0xFFFFFFF4,
                          (nv + r.randrange(4)) * 12])
            out.append((p + 8 + 8 * j, 4, v))
    elif k < 0.74:
        tex = [pl for pl in planes if pl[1] >= 3]             # a repeated point
        if tex:
            p, c, _ = r.choice(tex)
            a, b = r.choice([(0, 1), (1, 2), (0, 2)])
            out.append((p + 8 + 8 * b, 4, e.u32(buf + p + 8 + 8 * a)))
            if e.u16(buf + p + 2) < 0x100:
                out.append((p + 2, 2, 0x100 + r.randrange(0x7F00)))
    elif k < 0.8:
        # frames: a table past the record (vertices, normals, axes)
        n = r.choice([1, 2, 3, 0xFFFFFFFF])
        t = (size + 3) & ~3
        out += [(0x10, 4, n), (0x14, 4, t)]
        base = [e.u32(buf + 0x30), e.u32(buf + 0x34), e.u32(buf + 0x18)]
        for f in range(n if n < 8 else 1):
            ent = list(base)
            if r.random() < 0.4:
                ent[0] = (ent[0] + 12 * r.randrange(-2, 3)) & 0xFFFFFFFF
            if r.random() < 0.3:
                ent[2] = (ent[2] + 0x18 * r.randrange(-2, 3)) & 0xFFFFFFFF
            for j, v in enumerate(ent + [r.getrandbits(32)]):
                out.append((t + 16 * f + 4 * j, 4, v))
    elif k < 0.86:
        for _ in range(r.randint(1, 6)):                      # textured or not
            p, c, t = r.choice(planes)
            out.append((p + 2, 2, r.choice([0xFF, 0x100, t ^ 0x100, r.getrandbits(16)])))
    elif k < 0.94:
        for _ in range(r.randint(1, 4)):                      # huge coordinates
            v = r.randrange(nv)
            for j in range(3):
                if r.random() < 0.7:
                    out.append((voff + 12 * v + 4 * j, 4, r.choice([0x7FFFFFFF, 0x80000000, 0x40000000, 0xFFFF0000,
                                                                    0x10000, 1, r.getrandbits(32)])))
    else:
        for _ in range(r.randint(1, 3)):                      # random bytes
            if r.random() < 0.5:
                out.append((r.randrange(0x40), 1, r.getrandbits(8)))
            else:
                p, c, _ = r.choice(planes)
                out.append((p + r.randrange(8 + 8 * c), 1, r.getrandbits(8)))
    return out


def one(n, rec, buf, muts):
    snap.restore()
    put_back()
    e.write(SCRATCH, bytes(SCRATCH_LEN))
    lo = buf
    # both places a record goes: the archive's reads are DOS's (host)
    # writes, which the snapshot doesn't put back
    e.write(BUF, bytes(AREA))
    e.write(TOP - AREA, bytes(AREA))
    e.call(0x13260, eax=bsa, edx=rec, ebx=buf)
    if muts is None:
        muts = alter(buf, SIZES[rec])
    for off, w, v in muts:
        if buf + off + w <= TOP:
            e.write(buf + off, (v & ((1 << 8 * w) - 1)).to_bytes(w, 'little'))
    del calls[:]
    try:
        e.call(0x13FE15, eax=buf)
        res = 'ok'
    except emu.GameExit:
        res = 'exit'
    except emu.Fault:
        res = 'fault'
    except emu.Hang:
        return None
    if os.environ.get('XN_CALLS'):
        print(n, calls, file=sys.stderr)
    dig = [fnv(e.read(lo, min(AREA, TOP - lo))), fnv(e.read(SCRATCH, SCRATCH_LEN))]
    return '%d | %x %x | %s | %s | %d %08x | %s' % (
        n, rec, buf, ' '.join('%x:%d:%x' % mu for mu in muts) or '-', res, len(calls),
        fnv('\n'.join(calls).encode()), ' '.join('%08x' % x for x in dig))


# the old records (8 v2.5, 134 v2.6), read from the archive's file
OLD = []
with open(os.path.join(sys.argv[2], 'ARENA2', 'ARCH3D.BSA'), 'rb') as f:
    at = 4
    for i in range(nrec):
        f.seek(at)
        if struct.unpack('<I', f.read(4))[0] <= V26:
            OLD.append(i)
        at += SIZES[i]

for n in range(count):
    while True:
        rec = r.choice(OLD) if r.random() < 0.2 else r.randrange(nrec)
        buf = BUF if r.random() < 0.9 else (TOP - SIZES[rec] - r.randrange(0, 0x40)) & ~3
        line = one(n, rec, buf, None)
        if line is not None:
            break
    print(line, flush=True)
