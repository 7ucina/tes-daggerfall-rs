"""Disassemble address ranges of the loaded image: dis.py FALL.EXE A-B [A-B ...]"""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'harness'))
import capstone  # noqa: E402
import le  # noqa: E402

L = le.LE(sys.argv[1])
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
for spec in sys.argv[2:]:
    a, b = [int(x, 16) for x in spec.split('-')]
    o = [o for o in L.objs if o.base <= a < o.base + len(o.data)][0]
    for i in md.disasm(bytes(o.data[a - o.base:b - o.base]), a):
        print('%x %s %s' % (i.address, i.mnemonic, i.op_str))
    print('--')
