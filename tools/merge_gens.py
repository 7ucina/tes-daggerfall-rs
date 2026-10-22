"""Resolve a merge conflict in tools/regen_check.sh's GENS line: keep our
side of the hunk and append the other side's generators we lack (a
generator listed on both sides keeps the other side's arguments when they
differ, since the branch regenerated it)."""
import re
import sys

p = sys.argv[1] if len(sys.argv) > 1 else 'tools/regen_check.sh'
s = open(p).read()


def gens(text):
    m = re.search(r'GENS="([^"]*)"', text)
    return m.group(1).split() if m else []


def resolve(m):
    ours, theirs = m.group(1), m.group(2)
    a, b = gens(ours), gens(theirs)
    bn = {x.split(':')[0]: x for x in b}
    out = [bn.get(x.split(':')[0], x) for x in a]
    names = {x.split(':')[0] for x in out}
    out += [x for x in b if x.split(':')[0] not in names]
    return re.sub(r'GENS="[^"]*"', 'GENS="%s"' % ' '.join(out), ours)


s, n = re.subn(r'<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n', resolve, s, flags=re.S)
open(p, 'w').write(s)
print('resolved %d hunk(s)' % n)
