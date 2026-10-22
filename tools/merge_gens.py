"""Resolve a merge conflict in tools/regen_check.sh's GENS line: keep our
side of the hunk with the union of both sides' generators. For a
generator both sides list with different arguments, take the side that
changed it from the merge base (git's stage 1 of the file); without a base
(or if both changed it) take ours. Preferring the branch blindly once put
back a stale argument list that master had since fixed (qcom)."""
import re
import subprocess
import sys

p = sys.argv[1] if len(sys.argv) > 1 else 'tools/regen_check.sh'
s = open(p).read()


def gens(text):
    m = re.search(r'GENS="([^"]*)"', text)
    return m.group(1).split() if m else []


def by_name(specs):
    return {x.split(':')[0]: x for x in specs}


try:
    base = by_name(gens(subprocess.run(['git', 'show', ':1:' + p], capture_output=True, text=True,
                                       check=True).stdout))
except (subprocess.CalledProcessError, FileNotFoundError):
    base = {}


def resolve(m):
    ours, theirs = m.group(1), m.group(2)
    a, b = gens(ours), gens(theirs)
    bn = by_name(b)
    out = []
    for x in a:
        n = x.split(':')[0]
        y = bn.get(n, x)
        # theirs only when they changed it and we did not
        out.append(y if n in base and base[n] == x and y != x else x)
    names = {x.split(':')[0] for x in out}
    out += [x for x in b if x.split(':')[0] not in names]
    return re.sub(r'GENS="[^"]*"', 'GENS="%s"' % ' '.join(out), ours)


s, n = re.subn(r'<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n', resolve, s, flags=re.S)
open(p, 'w').write(s)
print('resolved %d hunk(s)' % n)
