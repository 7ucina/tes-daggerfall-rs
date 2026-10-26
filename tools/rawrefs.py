"""For each unreached game routine in a `coverage.py --classes -v` listing:
raw references anywhere in the image (4-byte values, E8/E9 rel32), and
whether any sits in a routine that is not itself unreached.
Usage: rawrefs.py LISTING (needs DAGGER_EXE)"""
import bisect
import os
import struct
import sys
here = os.path.dirname(os.path.abspath(__file__))
sys.path[:] = [p for p in sys.path if os.path.abspath(p or '.') != here]
sys.path.insert(0, os.path.join(here, '../harness'))
import le  # noqa: E402
e = le.LE(os.environ['DAGGER_EXE'])
rows = [l.rstrip('\n').split('\t') for l in open(sys.argv[1]) if l.count('\t') == 3]
cls = {int(a, 16): (int(n), c, m) for a, n, c, m in rows}
st = sorted(cls)
LIB = ('travel.c+', 'xxdef.c+', 'xerftrc.c+', 'lib')
un = [a for a, (n, c, m) in cls.items() if c == 'none-unreached' and a < 0xc0000 and m not in LIB]
blob = {o.base: bytes(o.data) for o in e.objs}
code = blob[0x10000]


def owner(x):
    i = bisect.bisect_right(st, x) - 1
    return st[i] if i >= 0 and x < st[i] + cls[st[i]][0] else None


none = only_dead = live = 0
for a in un:
    refs = []
    k = struct.pack('<I', a)
    for b, d in blob.items():
        i = d.find(k)
        while i >= 0:
            refs.append(b + i)
            i = d.find(k, i + 1)
    for i in range(len(code) - 5):
        if code[i] in (0xe8, 0xe9) and 0x10000 + i + 5 + struct.unpack_from('<i', code, i + 1)[0] == a:
            refs.append(0x10000 + i)
    owners = {owner(r) for r in refs}
    if not refs:
        none += 1
    elif all(o is not None and cls[o][1] == 'none-unreached' for o in owners):
        only_dead += 1
    else:
        live += 1
        print('%X %s refs %s owners %s' % (a, cls[a][2], ' '.join('%X' % r for r in refs),
              ' '.join('%X:%s' % (o, cls[o][1]) if o else 'gap' for o in owners)))
print('%d unreached game routines: %d no reference, %d only from unreached, %d other' % (len(un), none, only_dead, live))
