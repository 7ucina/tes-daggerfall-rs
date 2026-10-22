"""List the text expander's %code handlers not yet ported (not in
src/text_ported.txt): address, size, codes, callees.
Usage: text_unported.py FALL.EXE"""
import bisect
import os
import struct
import sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
sys.path.insert(0, os.path.join(root, 'harness'))
import capstone  # noqa: E402
import emu  # noqa: E402

e = emu.Emu(sys.argv[1])
ported = set(open(os.path.join(root, 'src', 'text_ported.txt')).read().split())
fs = sorted(int(line.split()[0], 16) for line in open(os.path.join(root, 're', 'decomp', 'functions.tsv')))
codes = {}
for ch in range(0x61, 0x7b):
    i = ch - 0x61
    n = struct.unpack('<h', e.read(0x17c4f2 + 2 * i, 2))[0]
    arr = e.u32(0x17c47e + 4 * i)
    for k in range(max(n, 0)):
        a = arr + 9 * k
        name = e.read(a, 5).split(b'\0')[0].decode()
        f = e.u32(a + 5)
        if name and '%x' % f not in ported:
            codes.setdefault(f, []).append(name)
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
o = e.le.obj_at(1)
d = bytes(o.data)
for f, names in sorted(codes.items()):
    end = fs[bisect.bisect_right(fs, f)]
    calls = sorted({i.op_str for i in md.disasm(d[f - o.base:end - o.base], f) if i.mnemonic == 'call'})
    print('%x %4d %-24s %s' % (f, end - f, ','.join(names), ' '.join(calls)))
