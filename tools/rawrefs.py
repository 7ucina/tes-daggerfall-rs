"""For each unreached game routine in a `coverage.py --classes -v` listing:
raw references anywhere in the image (4-byte values, E8/E9 rel32), and
whether any sits in a routine that is not itself unreached.
Usage: rawrefs.py LISTING [--lib] (needs DAGGER_EXE)
--lib: the libraries' unreached routines instead (the C runtime, SOS), and
dead found to a fixpoint: no reference, or references only from routines
already found dead; prints 'ADDR dead|live ...' per routine."""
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
LIBMODE = '--lib' in sys.argv
un = [a for a, (n, c, m) in cls.items() if c == 'none-unreached' and a < 0xc0000 and (m in LIB) == LIBMODE]
blob = {o.base: bytes(o.data) for o in e.objs}
code = blob[0x10000]


def owner(x):
    i = bisect.bisect_right(st, x) - 1
    return st[i] if i >= 0 and x < st[i] + cls[st[i]][0] else None




# every E8/E9 rel32 in the code, by target (scanned once)
rel = {}
for i in range(len(code) - 5):
    if code[i] in (0xe8, 0xe9):
        rel.setdefault(0x10000 + i + 5 + struct.unpack_from('<i', code, i + 1)[0], []).append(0x10000 + i)


def entries(a):
    """a, and the earlier entries a Watcom routine often has: its register
    pushes (50h-57h) just before the listed start, which callers name
    instead (SOS's 9E8BB for 9E8C0)."""
    out = [a]
    while a - 1 >= 0x10000 and 0x50 <= code[a - 1 - 0x10000] <= 0x57 and len(out) < 8:
        a -= 1
        out.append(a)
    return out


def refs_of(a):
    refs = []
    for e in entries(a):
        k = struct.pack('<I', e)
        for b, d in blob.items():
            i = d.find(k)
            while i >= 0:
                refs.append(b + i)
                i = d.find(k, i + 1)
        refs += rel.get(e, [])
    return refs


if LIBMODE:
    rs = {a: refs_of(a) for a in un}
    dead = {a for a in un if not rs[a]}
    grew = True
    while grew:
        grew = False
        for a in un:
            if a not in dead and all(owner(r) in dead or owner(r) == a for r in rs[a]):
                dead.add(a)
                grew = True
    for a in sorted(un):
        if a in dead:
            why = 'no reference' if not rs[a] else 'only from dead ' + ' '.join(sorted({'%X' % owner(r) for r in rs[a]}))
            print('%X dead %s' % (a, why))
        else:
            print('%X live refs %s owners %s' % (a, ' '.join('%X' % r for r in rs[a]), ' '.join(
                '%X:%s' % (o, cls[o][1]) if o else 'gap' for o in {owner(r) for r in rs[a]})))
    print('%d unreached library routines: %d dead, %d live' % (len(un), len(dead), len(un) - len(dead)))
    sys.exit(0)
none = only_dead = live = 0
for a in un:
    refs = refs_of(a)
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
