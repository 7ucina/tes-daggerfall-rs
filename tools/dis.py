"""Disassemble FALL.EXE (fixups applied): dis.py START END (hex)."""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'harness'))
import capstone  # noqa: E402
import le  # noqa: E402

exe = os.environ.get('DAGGER_EXE', 're/game/FALL.EXE')
L = le.LE(exe)
a, b = int(sys.argv[1], 16), int(sys.argv[2], 16)
o = next(o for o in L.objs if o.base <= a < o.base + len(o.data))
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
for i in md.disasm(bytes(o.data[a - o.base:b - o.base]), a):
    print('%x %s %s' % (i.address, i.mnemonic, i.op_str))
