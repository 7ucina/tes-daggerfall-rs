"""Disassemble whole functions (Ghidra's bounds): disfns.py FALL.EXE ADDR..."""
import bisect
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'harness'))
import capstone  # noqa: E402
import le  # noqa: E402

L = le.LE(sys.argv[1])
here = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
fs = sorted(int(line.split()[0], 16) for line in open(os.path.join(here, 're/decomp/functions.tsv')))
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
for spec in sys.argv[2:]:
    a = int(spec, 16)
    end = fs[bisect.bisect_right(fs, a)]
    o = [o for o in L.objs if o.base <= a < o.base + len(o.data)][0]
    print('==== %x (%d)' % (a, end - a))
    for i in md.disasm(bytes(o.data[a - o.base:end - o.base]), a):
        pre = ' [%s]' % i.bytes.hex() if i.bytes[0] in (0xf2, 0xf3) else ''
        print('%x %s %s%s' % (i.address, i.mnemonic, i.op_str, pre))
