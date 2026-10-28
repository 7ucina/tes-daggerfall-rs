"""Facts about the shipped TEXTURE.nnn files that decide whether some
picture-path mutants can show on the game's data (docs/rounds/fin-h.md):

- wide: every record wider than 100h - does 135FCF's scan stop in its
  first row (a 0 before the row's last byte)? Its first frame decoded as
  13641D lays it out (rows 100h apart) for an animated one. Only a row
  scanned past uses the skip (`& 0xFFFF`).
- sizes: any picture whose width is 0 with a height, or a side of 300h or
  more (what 7D19B can't bring to a scale of at most 1, or what makes
  C0700's step under 1)?

    tools/texture_facts.py GAME_DIR/ARENA2"""
import os
import sys


def records(d):
    for nm in sorted(os.listdir(d)):
        u = nm.upper()
        if not (u.startswith('TEXTURE.') and u[8:].isdigit()):
            continue
        b = open(os.path.join(d, nm), 'rb').read()
        if len(b) < 2:
            continue
        for i in range(int.from_bytes(b[:2], 'little')):
            r = 0x1A + 0x14 * i
            if r + 6 > len(b):
                break
            off = int.from_bytes(b[r + 2:r + 6], 'little')
            if off and off + 0x20 <= len(b):
                yield u, i, b, off


def first_frame(b, off):
    """13641D: the first frame's rows, 100h apart, as the scan reads them."""
    fo = off + 0x1C + int.from_bytes(b[off + 0x1C:off + 0x20], 'little')
    fw = int.from_bytes(b[fo:fo + 2], 'little')
    fh = int.from_bytes(b[fo + 2:fo + 4], 'little')
    buf = bytearray([0xEE]) * (0x100 * (fh + 4) + fw + 0x100)
    src, dst = fo + 4, 0
    for _ in range(fh):
        row, left = dst, fw
        while left > 0:
            z = b[src]
            src += 1
            left -= z
            buf[dst:dst + z] = bytes(z)
            dst += z
            k = b[src]
            src += 1
            left -= k
            buf[dst:dst + k] = b[src:src + k]
            src += k
            dst += k
        dst = row + 0x100
    return buf


d = sys.argv[1]
wide = stops = n = 0
odd = []
for u, i, b, off in records(d):
    n += 1
    w = int.from_bytes(b[off + 4:off + 6], 'little')
    h = int.from_bytes(b[off + 6:off + 8], 'little')
    if (w == 0 and h != 0) or w >= 0x300 or h >= 0x300:
        odd.append('%s/%d %dx%d' % (u, i, w, h))
    if w <= 0x100:
        continue
    wide += 1
    if int.from_bytes(b[off + 0x14:off + 0x16], 'little', signed=True) > 1:
        row = bytes(first_frame(b, off)[:w])
    else:
        px = off + int.from_bytes(b[off + 0xE:off + 0x12], 'little')
        row = b[px:px + w]
    stop = any(v == 0 for v in row[:w - 1])
    stops += stop
    print('wide %s/%d %xx%x stops in row 0: %s' % (u, i, w, h, stop))
print('records %d; wider than 100h %d, stopping in row 0 %d' % (n, wide, stops))
print('sizes: width 0 with a height, or a side of 300h+: %s' % (', '.join(odd) or 'none'))
