"""Load FALL.EXE's LE image: objects at their preferred bases with every
internal fixup applied, so emulator and port see the same flat memory."""
import struct
import sys


class Obj:
    def __init__(self, n, vsize, base, flags, page, npages):
        self.n, self.vsize, self.base, self.flags = n, vsize, base, flags
        self.page, self.npages = page, npages
        self.data = bytearray((vsize + 0xFFF) & ~0xFFF)

    @property
    def code(self):
        return bool(self.flags & 4)


class LE:
    def __init__(self, path):
        d = open(path, 'rb').read()
        self.raw = d
        h = d.find(b'LE\x00\x00')
        if h < 0:
            raise ValueError('no LE header')
        self.hdr = h
        u32 = lambda o: struct.unpack_from('<I', d, h + o)[0]
        self.pagesize = u32(0x28)
        self.lastpage = u32(0x2C)
        npages = u32(0x14)
        self.entry_obj, self.entry_off = u32(0x18), u32(0x1C)
        objtab, nobj, pagemap = u32(0x40), u32(0x44), u32(0x48)
        fixpage, fixrec = u32(0x68), u32(0x6C)
        datapages = u32(0x80)
        self.objs = []
        for k in range(nobj):
            vs, base, fl, pidx, pcnt, _ = struct.unpack_from('<6I', d, h + objtab + 24 * k)
            self.objs.append(Obj(k + 1, vs, base, fl, pidx, pcnt))
        # page number per logical page (LE: 3-byte big-endian number + flags)
        pages = []
        for i in range(npages):
            b = d[h + pagemap + 4 * i: h + pagemap + 4 * i + 4]
            pages.append((b[0] << 16) | (b[1] << 8) | b[2])
        for o in self.objs:
            for j in range(o.npages):
                lp = o.page + j  # 1-based logical page
                pn = pages[lp - 1]
                size = self.lastpage if lp == npages else self.pagesize
                src = datapages + (pn - 1) * self.pagesize
                o.data[j * self.pagesize: j * self.pagesize + size] = d[src: src + size]
        self.fixups = 0
        fp = [u32(fixpage + 4 * i) for i in range(npages + 1)]
        for o in self.objs:
            for j in range(o.npages):
                lp = o.page + j
                p, end = h + fixrec + fp[lp - 1], h + fixrec + fp[lp]
                while p < end:
                    p = self._fixup(d, p, o, j * self.pagesize)

    def obj_at(self, n):
        return self.objs[n - 1]

    def _fixup(self, d, p, o, pagebase):
        src, flags = d[p], d[p + 1]
        p += 2
        if src & 0x20:
            cnt = d[p]; p += 1
            offs = None
        else:
            offs = [struct.unpack_from('<h', d, p)[0]]; p += 2
        if flags & 3 != 0:
            raise ValueError('non-internal fixup %x' % flags)
        if flags & 0x40:
            tobj = struct.unpack_from('<H', d, p)[0]; p += 2
        else:
            tobj = d[p]; p += 1
        if (src & 0xF) == 2:
            toff = 0
        elif flags & 0x10:
            toff = struct.unpack_from('<I', d, p)[0]; p += 4
        else:
            toff = struct.unpack_from('<H', d, p)[0]; p += 2
        if offs is None:
            offs = list(struct.unpack_from('<%dh' % cnt, d, p)); p += 2 * cnt
        target = self.obj_at(tobj).base + toff
        for so in offs:
            at = pagebase + so
            if at < 0 or at >= len(o.data):
                continue  # piece of a fixup straddling into the other page; that page applies it
            kind = src & 0xF
            if kind == 7:
                struct.pack_into('<I', o.data, at, target & 0xFFFFFFFF)
            elif kind == 8:
                struct.pack_into('<i', o.data, at, target - (o.base + at + 4))
            elif kind == 5:
                struct.pack_into('<H', o.data, at, toff & 0xFFFF)
            elif kind == 2:
                struct.pack_into('<H', o.data, at, SELECTOR)
            elif kind in (3, 6):
                struct.pack_into('<IH' if kind == 6 else '<HH', o.data, at,
                                 target & (0xFFFFFFFF if kind == 6 else 0xFFFF), SELECTOR)
            else:
                raise ValueError('fixup source type %x' % src)
            self.fixups += 1
        return p

    @property
    def entry(self):
        return self.obj_at(self.entry_obj).base + self.entry_off


SELECTOR = 0x10  # 16-bit selector fixups hold the flat data selector, = DS


def main():
    le = LE(sys.argv[1])
    print('entry %x, %d fixups' % (le.entry, le.fixups))
    for o in le.objs:
        print('obj %d base %x size %x flags %x' % (o.n, o.base, o.vsize, o.flags))
    if len(sys.argv) > 2:
        # one flat file from the lowest base, for Ghidra raw import
        lo = min(o.base for o in le.objs)
        hi = max(o.base + len(o.data) for o in le.objs)
        img = bytearray(hi - lo)
        for o in le.objs:
            img[o.base - lo: o.base - lo + len(o.data)] = o.data
        open(sys.argv[2], 'wb').write(img)
        print('wrote %s at base %x' % (sys.argv[2], lo))


if __name__ == '__main__':
    main()
