"""XnGine's picture drawing (src/image.rs; tests/sprite.rs), each routine
called directly on a screen of its own:

- sprite: C0700, the scaled sprite (it compiles each row into x86 code at
  [147954] - C094A - and runs it once a screen row), pictures 1..300 on a
  side scaled to 3..400, flags with bit 8 (rows coded: unpacked into the
  work buffer [195C44] by C0A36 / C8017 first) and bit 8000h (the shade
  table [195B80]), corners about the clip rectangle's edges; ECX's high
  half (the height argument's) now and then nonzero - the compiled code's
  pair loop counts with all of ECX. A column scaled past ~34 pixels gets
  a skip of 80h or more, which doesn't fit its je's byte: the original
  then jumps into the code (garbage, the result only); so does a division
  the handler steps over (16-bit, prefixed: it resumes mid-instruction).
- mirror: CDB7A, a run-length frame drawn with its mirror image about the
  screen's middle - synthetic CIFs (a few frames, rows sometimes missing
  their width) and the game's five casting CIFs (FIRE/FRST/MJIC/POIS/
  SHOK00C6.CIF, read from the game directory), moved down -40..200 rows.
  A row whose counts miss its width runs on: both sides stop at the
  100001st segment (bound.count; Machine::count_bound).
- block: CE31C, the copy 92ED8 puts the paper doll on the screen with.
- fit: 7D19B, a picture's size shrunk to fit a box.

After each case: the screen's region, the source, the work buffer, the
code buffer, C0700's state (C0600..C0620) and its patched immediates
(C08A8..C08C0).

Line: op seed a b c d e f g h | x0 y0 x1 y1 | result | digests
(sprite: x y w h sw sh flags hi; mirror: frame dy file frames - - - -
(file FF: synthetic, FE: aimed - one frame x 0 w h of literal or run
rows, from e f g h = x w h kind); block: w h stride dst-offset - - - -; fit: w h bw bh - - - -;
result: ok, fault, bound, garbage)."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e = emu.Emu(sys.argv[1])
GAME = sys.argv[2] if len(sys.argv) > 2 else 're/game'
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000

ROWS, PITCH, CLIP, SCREENP = 0x142950, 0x142930, 0x142940, 0x143550
CODEP, WORKP, SHADEP = 0x147954, 0x195C44, 0x195B80
SCR, SRC, WORK, CODE, SHADE = 0x1E00000, 0x1C00000, 0x1B00000, 0x1A00000, 0x19F0000
FITW, FITH = 0x19E0000, 0x19E0002
MARGIN = 0x400
SCRN = 320 * 200 + 0x24000      # the screen and what far stores reach
SRCN, WORKN, CODEN = 0x60000, 0x40000, 0x40000
SEGMENTS = 100_000
bound.count(e, 0xCDBD8, SEGMENTS)
bound.count(e, 0xC8029, SEGMENTS)

CASTING = ['FIRE00C6.CIF', 'FRST00C6.CIF', 'MJIC00C6.CIF', 'POIS00C6.CIF', 'SHOK00C6.CIF']
CIFS = []
for name in CASTING:
    path = os.path.join(GAME, 'ARENA2', name)
    CIFS.append(open(path, 'rb').read())
# C0700's state and its patched immediates live in its code object, which
# the per-case restore leaves alone (code pages): every case starts them
# from the image's bytes (tests/image.rs does the same)
STATE, PATCHES = (0xC0600, 0x20), (0xC08A8, 0x18)
STATE0, PATCHES0 = e.read(*STATE), e.read(*PATCHES)
OPS = ['sprite', 'sprite', 'sprite', 'mirror', 'mirror', 'block', 'fit']


def coord(lo, hi):
    return r.choice([lo, lo - 1, lo + 1, hi, hi - 1, hi + 1, r.randrange(lo - 80, hi + 80),
                     r.randrange(lo, max(lo + 1, hi)), r.randrange(-0x200, 0x200)])


class Stream:
    """Choices drawn from fill(seed): the tests rebuild the same data
    from the same bytes (tests/image.rs Stream)."""

    def __init__(self, seed):
        self.buf, self.pos = fill(seed, 1 << 20), 0

    def b(self):
        v = self.buf[self.pos]
        self.pos += 1
        return v

    def below(self, n):
        hi = self.b()
        return ((hi << 8) | self.b()) % n


def coded_row(s, width, good):
    """C8017's row: the length word, then counts (negative: a byte
    repeated; positive: bytes copied); a bad row's counts miss its
    length."""
    out, left = bytearray(), width
    while left > 0:
        n = min(left, 1 + s.below(39))
        if s.b() < 128:
            k, v = s.b() % 3, s.b()
            out += struct.pack('<hB', -n, (0, 0xFF, v)[k])
        else:
            out += struct.pack('<h', n) + bytes(s.b() for _ in range(n))
        left -= n
    if not good:
        out += struct.pack('<h', 1 + s.below(7)) + bytes(8)
    total = width if good else width + 1 + s.below(8)
    return struct.pack('<H', total & 0xFFFF) + bytes(out)


def picture_data(sw, sh, coded, seed):
    """The picture at SRC: plain rows 100h apart, or (coded) a row table -
    each row's dword an offset from 1Ch before the table, bit 31 for a
    coded row - and the rows."""
    if not coded:
        return bytes(b if b >= 0x30 else (0 if b < 0x18 else 0xFF) for b in fill(seed, SRCN))
    s = Stream(seed)
    table, body = [], bytearray()
    start = 0x1C + 4 * sh + s.below(16)
    for _ in range(sh):
        at = start + len(body)
        if s.b() < 154:
            body += coded_row(s, sw, s.b() != 0)
            table.append(at | 0x80000000)
        else:
            body += bytes(s.b() for _ in range(sw))
            table.append(at)
    data = struct.pack('<%dI' % sh, *table) + bytes(start - 0x1C - 4 * sh) + bytes(body)
    return data + bytes(fill(seed ^ 0x77, SRCN - len(data)))


def mirror_cif(frames, seed):
    """A CIF of `frames` run-length records: header x y w h, -, size."""
    s = Stream(seed)
    out = bytearray()
    for _ in range(frames):
        x, y = s.below(160), s.below(190)
        k = s.b() % 3
        w = (1, 2, 1 + s.below(79))[k] if k == 2 else (1, 2)[k]
        h = 1 if s.b() % 2 == 0 else 1 + s.below(59)
        data = bytearray()
        for _row in range(h):
            left = w
            while left > 0:
                n = min(left, 1 + s.below(127))
                if s.b() < 128:
                    v = s.b()
                    data += bytes([0x80 | (n - 1), 0 if v < 64 else v])
                else:
                    data.append(n - 1)
                    for _i in range(n):
                        v = s.b()
                        data.append(0 if v < 64 else v)
                left -= n
            if s.b() < 3:
                data.append(s.b())
        out += struct.pack('<6H', x, y, w, h, 0, len(data)) + data
    return bytes(out)


def aimed_cif(x, w, h, kind):
    """One frame at x (row 0), w wide: per row (h of them, 4 when h is 0)
    a literal of w bytes 80h + i (kind bit 0 clear) or a run of w bytes
    kind >> 1."""
    data = bytearray()
    for row in range(h or 4):
        if kind & 1:
            data += bytes([0x80 | (w - 1), (kind >> 1) & 0xFF])
        else:
            data += bytes([w - 1]) + bytes(0x80 + ((i + row) & 0x7F) for i in range(w))
    return struct.pack('<6H', x, 0, w, h, 0, len(data)) + bytes(data)


def wild(flags):
    """Does the compiled code hold a column whose skip doesn't fit its
    je's byte (a column longer than 89h)? Its layout: 8A 86 d32 0A C0 74 j
    3C FF 74 j [D7] [88 87 d32] [8A E0 (66 89 87 d32)...], then C3."""
    a = e.u32(CODEP)
    for _ in range(0x20000):
        b = e.read(a, 2)
        if b[0] == 0xC3:
            return False
        if b != b'\x8a\x86':
            return False
        start = a
        a += 14
        if flags & 0x8000 and e.read(a, 1)[0] == 0xD7:
            a += 1
        if e.read(a, 2) == b'\x88\x87':
            a += 6
        if e.read(a, 2) == b'\x8a\xe0':
            a += 2
            while e.read(a, 3) == b'\x66\x89\x87':
                a += 7
        if a - start - 10 > 0x7F:
            return True
    return False


def case(n, r, aim):
    leakcheck.case(e)
    e.write(STATE[0], STATE0)
    e.write(PATCHES[0], PATCHES0)
    op = OPS[n % len(OPS)] if n < 70 else r.choice(OPS)
    if aim:
        op = (None, 'sprite', 'mirror', 'mirror', 'fit')[aim]
    seed = r.getrandbits(32)
    c = r.random()
    if c < 0.5:
        x0, y0, x1, y1 = 0, 0, 320, 200
    elif c < 0.85:
        x0, y0 = r.randrange(0, 200), r.randrange(0, 120)
        x1, y1 = x0 + r.randrange(1, 120), y0 + r.randrange(1, 80)
    else:
        x0, y0 = r.randrange(-40, 40), r.randrange(-30, 30)
        x1, y1 = r.randrange(x0, 330), r.randrange(y0, 210)
    m32 = 0xFFFFFFFF
    e.write(SCR - MARGIN, bytes(fill(seed, SCRN + 2 * MARGIN)))
    for i in range(400):
        e.w32(ROWS + 4 * i, 320 * i)
    for i, v in enumerate((x0, y0, x1, y1)):
        e.w32(CLIP + 4 * i, v & m32)
    e.w32(PITCH, 320)
    e.w32(SCREENP, SCR)
    e.w32(CODEP, CODE)
    e.w32(WORKP, WORK)
    e.w32(SHADEP, SHADE)
    e.write(WORK, bytes(fill(seed ^ 0x1111, WORKN)))
    e.write(CODE, bytes(fill(seed ^ 0x2222, CODEN)))
    e.write(SHADE, bytes(fill(seed ^ 0x3333, 0x100)))
    e.write(FITW, bytes(fill(seed ^ 0x4444, 4)))
    # fit leaves the picture alone: wiped, not an earlier case's
    e.write(SRC, bytes(SRCN))
    args = [0] * 8
    divs = e.divide_errors
    try:
        if op == 'sprite':
            sw = r.choice([1, 2, 3, 8, 16, 32, r.randrange(1, 70), r.randrange(1, 300), 0])
            sh = r.choice([1, 2, 3, 8, 16, 32, r.randrange(1, 70), r.randrange(1, 250), 0])
            k = r.random()
            if k < 0.6:  # shrunk (the game's inventory pictures)
                w, h = r.randrange(1, max(2, sw + 1)), r.randrange(1, max(2, sh + 1))
            elif k < 0.9:
                w, h = r.randrange(1, 3 * max(sw, 1) + 2), r.randrange(1, 3 * max(sh, 1) + 2)
            else:
                w, h = r.choice([0, 1, 2, 3, r.randrange(-5, 400)]), r.choice([0, 1, 2, 3, r.randrange(-5, 400)])
            flags = r.choice([0, 0, 8, 8, 0x8000, 0x8008, r.getrandbits(16)])
            coded = flags & 8 and sh > 0 and sw > 0
            hi = 1 if r.random() < 0.03 else 0
            x, y = coord(x0, x1), coord(y0, y1)
            if aim:
                # the scale quotients at their 16-bit ends: 7FFFh (w or h
                # 32767 over 256) and -8000h (128 over FFFFh); a wide one
                # left of the clip (the cut gives up before compiling)
                k = r.randrange(4)
                flags &= 0x8000
                coded = False
                if k == 0:
                    w, sw, x = 32767, 256, x0 - 32767 - r.randrange(0, 40)
                elif k == 1:
                    h, sh = 32767, 256
                    w, sw = r.randrange(3, 60), r.randrange(8, 60)
                elif k == 2:
                    w, sw = 128, 0xFFFF
                else:
                    h, sh = 128, 0xFFFF
                    w, sw = r.randrange(3, 60), r.randrange(8, 60)
                hi = 0
            e.write(SRC, picture_data(sw, sh, coded, seed ^ 0x5A5A))
            args = [x & m32, y & m32, w & m32, (h & 0xFFFF) | (hi << 16), sw, sh, flags, hi]
            e.call(0xC0700, stack=(sw, sh, flags, SRC), eax=x & m32, edx=y & m32, ebx=w & m32,
                   ecx=(h & 0xFFFF) | (hi << 16))
            res = 'garbage' if e.divide_errors != divs or wild(flags) else 'ok'
        elif op == 'mirror':
            real = r.random() < 0.3
            if aim:
                # aim 2: a literal ending on the screen's first byte (x + n
                # = 320 a row above the screen) or near it; aim 3: a
                # height of 0 (2^32 rows: the counts' high half)
                if aim == 2:
                    x = r.randrange(192, 320)
                    w = 320 - x + r.choice([0, 0, 0, -1, 1])
                    w = max(1, min(128, w))
                    h = r.choice([1, 1, 2, 3])
                    dy = -r.choice([1, 1, h, r.randrange(1, 4)])
                else:
                    # past the screen's first 10000h by the second row: the
                    # high half's counts then copy forward to the top of
                    # memory (a skipped literal would step ESI back 64K at a
                    # time through memory no case restores)
                    x, w, h = r.randrange(0, 200), r.randrange(1, 129), 0
                    dy = r.randrange(210, 380)
                kind = r.choice([0, 1, 1, 2 * r.getrandbits(8) + 1])
                frame, frames, fi = 0, 1, 0xFE
                data, extra = aimed_cif(x, w, h, kind), [x, w, h, kind]
                if h == 0:
                    # the stream runs on past the picture and the copy up to
                    # the top of memory: the gaps filled (no restore reaches)
                    e.write(SRC + SRCN, bytes(fill(seed ^ 0x88, SCR - MARGIN - SRC - SRCN)))
                    e.write(SCR + SCRN + MARGIN, bytes(fill(seed ^ 0x89, 0x2000000 - SCR - SCRN - MARGIN)))
            elif real:
                fi = r.randrange(len(CIFS))
                data, frames = CIFS[fi], 6
            else:
                fi, frames = 0xFF, r.randrange(1, 5)
                data = mirror_cif(frames, seed ^ 0x6B6B)
            if not aim:
                frame = r.randrange(frames)
                dy = r.choice([0, 0, r.randrange(-40, 200), -r.randrange(0, 250)])
                extra = [0, 0, 0, 0]
            e.write(SRC, data + bytes(fill(seed ^ 0x77, SRCN - len(data))))
            args = [frame, dy & m32, fi, frames] + extra
            e.call(0xCDB7A, eax=SRC, edx=frame, ebx=dy & m32)
            res = 'ok'
        elif op == 'block':
            w, h = r.randrange(1, 200), r.randrange(1, 120)
            stride = r.choice([w, 0x70, 0x100, r.randrange(1, 400)])
            e.write(SRC, bytes(fill(seed ^ 0x99, SRCN)))
            at = r.randrange(0, 0x4000)
            args = [w, h, stride, at, 0, 0, 0, 0]
            e.call(0xCE31C, stack=(stride,), eax=SRC, edx=SCR + at, ebx=w, ecx=h)
            res = 'ok'
        else:
            w, h = r.choice([0, 1, r.randrange(1, 300), r.randrange(-300, 0)]), r.choice([0, 1, r.randrange(1, 300)])
            bw, bh = r.choice([0, 1, r.randrange(1, 200), w]), r.choice([0, 1, r.randrange(1, 200), h])
            if aim:
                # negative sides: the dividends' sign (sar edx,1Fh)
                w, h = r.randrange(-300, 300), r.randrange(-300, 300)
                bw, bh = r.randrange(-300, 300), r.randrange(-300, 300)
                if r.random() < 0.5:
                    bw = -abs(bw) - 1
                else:
                    bh = -abs(bh) - 1
            e.w16(FITW, w & 0xFFFF)
            e.w16(FITH, h & 0xFFFF)
            args = [w & 0xFFFF, h & 0xFFFF, bw & m32, bh & m32, 0, 0, 0, 0]
            e.call(0x7D19B, eax=FITW, edx=FITH, ebx=bw & m32, ecx=bh & m32)
            res = 'ok'
    except emu.Fault:
        res = 'fault'
    except emu.Bound:
        res = 'bound'
    except emu.Hang:
        res = 'hang'
    if op == 'sprite' and res in ('fault', 'hang') and (e.divide_errors != divs or wild(args[6])):
        res = 'garbage'
    if res in ('garbage', 'hang'):
        dig = '-'
    else:
        dig = '%08x %08x %08x %08x %08x %08x %08x' % (
            fnv(e.read(SCR - MARGIN, SCRN + 2 * MARGIN)), fnv(e.read(SRC, SRCN)), fnv(e.read(WORK, WORKN)),
            fnv(e.read(CODE, CODEN)), fnv(e.read(0xC0600, 0x20)), fnv(e.read(0xC08A8, 0x18)),
            fnv(e.read(FITW, 4)))
    print('%s %x %s | %x %x %x %x | %s | %s' % (
        op, seed, ' '.join('%x' % (a & m32) for a in args), x0 & m32, y0 & m32, x1 & m32, y1 & m32, res, dig))
    sys.stdout.flush()


for n in range(count):
    case(n, r, 0)

# aimed, on their own stream (the lines above are unchanged): C0700's
# quotient ends, CDB7A's literal end at the screen's first byte and its
# height-0 frames, 7D19B's negative sides
ar = random.Random(0x5C4)
for n in range(160):
    case(count + n, ar, 1 + n % 4)
