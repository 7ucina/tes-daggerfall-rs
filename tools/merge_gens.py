"""Resolve a merge conflict in tools/regen_check.sh's GENS line: keep our
side of the hunk and append the other side's generators we lack. A
generator listed on both sides with different arguments takes the side
that changed them since the merge base (the index's stage 1); without a
base, the other side's, since the branch regenerated it. (Taking the
other side blindly once put a stale branch's qcom arguments back over
master's.)"""
import re
import subprocess
import sys

p = sys.argv[1] if len(sys.argv) > 1 else 'tools/regen_check.sh'
s = open(p).read()


def gens(text):
    m = re.search(r'GENS="([^"]*)"', text)
    return m.group(1).split() if m else []


def base_gens():
    try:
        text = subprocess.run(['git', 'show', ':1:' + p], capture_output=True, text=True, check=True).stdout
    except (subprocess.CalledProcessError, OSError):
        return {}
    return {x.split(':')[0]: x for x in gens(text)}


BASE = base_gens()


def pick(ours, theirs):
    if BASE.get(ours.split(':')[0]) == theirs:
        return ours  # only our side changed it since the base
    return theirs


def resolve(m):
    ours, theirs = m.group(1), m.group(2)
    a, b = gens(ours), gens(theirs)
    bn = {x.split(':')[0]: x for x in b}
    out = [pick(x, bn[x.split(':')[0]]) if x.split(':')[0] in bn else x for x in a]
    names = {x.split(':')[0] for x in out}
    out += [x for x in b if x.split(':')[0] not in names]
    return re.sub(r'GENS="[^"]*"', 'GENS="%s"' % ' '.join(out), ours)


s, n = re.subn(r'<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n', resolve, s, flags=re.S)
open(p, 'w').write(s)
print('resolved %d hunk(s)' % n)
