"""Map functions to the original source files: the code references
"name.c" strings (asserts, error messages); functions between two that
cite the same file most likely came from it. Prints address ranges per file.
Usage: modules.py FALL.EXE re/decomp/functions.tsv"""
import bisect
import os
import re
import struct
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'harness'))
import le  # noqa: E402

L = le.LE(sys.argv[1])
code, data = L.obj_at(1), L.obj_at(2)
funcs = sorted(int(l.split('\t')[0], 16) for l in open(sys.argv[2]))
funcs = [f for f in funcs if f < data.base]
names = {}
for o in L.objs[1:]:
    for m in re.finditer(rb'[A-Za-z0-9_\\:.]{1,40}\.[cC]\x00', bytes(o.data)):
        s = m.group()[:-1].decode()
        names[o.base + m.start()] = s.split('\\')[-1].lower()
refs = {}
cd = bytes(code.data)
for i in range(len(cd) - 3):
    v = struct.unpack_from('<I', cd, i)[0]
    if v in names:
        f = funcs[bisect.bisect_right(funcs, code.base + i) - 1]
        refs.setdefault(names[v], set()).add(f)
for n, fs in sorted(refs.items(), key=lambda kv: min(kv[1])):
    fs = sorted(fs)
    print('%-14s %3d fns  %06x..%06x' % (n, len(fs), fs[0], fs[-1]))
