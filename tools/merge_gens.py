"""Resolve a merge conflict in tools/regen_check.sh's GENS line: keep our
side of the hunk and append the other side's generators we lack. A
generator listed on both sides with different arguments takes the side
that changed them since the merge base (the index's stage 1); without a
base, the other side's, since the branch regenerated it. (Taking the
other side blindly once put a stale branch's qcom arguments back over
master's.) A name is listed once: a side that already lists one twice
(services once did, from a hand edit) keeps its first.

`python3 tools/merge_gens.py --selftest` checks the resolution on small
cases."""
import re
import subprocess
import sys


def gens(text):
    m = re.search(r'GENS="([^"]*)"', text)
    return m.group(1).split() if m else []


def name(spec):
    return spec.split(':')[0]


def once(specs):
    """The specs with each name's first only."""
    seen, out = set(), []
    for x in specs:
        if name(x) not in seen:
            seen.add(name(x))
            out.append(x)
    return out


def merged(ours, theirs, base):
    """Our generators, each taking the other side's arguments where only
    the other side changed them, then the other side's we lack."""
    a, b = once(ours), once(theirs)
    bn = {name(x): x for x in b}

    def pick(x):
        t = bn[name(x)]
        return x if base.get(name(x)) == t else t  # only ours changed it

    out = [pick(x) if name(x) in bn else x for x in a]
    names = {name(x) for x in out}
    return out + [x for x in b if name(x) not in names]


def resolve_text(s, base):
    def resolve(m):
        ours, theirs = m.group(1), m.group(2)
        # diff3 markers: the base section sits inside our side
        ours = re.sub(r'\|\|\|\|\|\|\| [^\n]*\n.*', '', ours, flags=re.S)
        out = merged(gens(ours), gens(theirs), base)
        return re.sub(r'GENS="[^"]*"', 'GENS="%s"' % ' '.join(out), ours)

    return re.subn(r'<<<<<<< [^\n]*\n(.*?)=======\n(.*?)>>>>>>> [^\n]*\n', resolve, s, flags=re.S)


def selftest():
    def hunk(ours, theirs, base=None):
        mid = '||||||| base\nGENS="%s"\n' % base if base is not None else ''
        return 'X=1\n<<<<<<< HEAD\nGENS="%s"\n%s=======\nGENS="%s"\n>>>>>>> b\nY=2\n' % (ours, mid, theirs)

    def check(s, base, want):
        got, n = resolve_text(s, base)
        assert n == 1, n
        assert gens(got) == want.split(), (gens(got), want)
        assert got.startswith('X=1\n') and got.endswith('Y=2\n'), got

    # each side adds its own generator
    check(hunk('a b c', 'a b d'), {'a': 'a', 'b': 'b'}, 'a b c d')
    # both add the same new one, with different arguments: theirs
    check(hunk('a s:1:5', 'a s:1:9'), {'a': 'a'}, 'a s:1:9')
    # only ours changed an argument since the base: ours
    check(hunk('a q:1:7', 'a q:1:3 d'), {'a': 'a', 'q': 'q:1:3'}, 'a q:1:7 d')
    # only theirs changed it: theirs
    check(hunk('a q:1:3 c', 'a q:1:8'), {'a': 'a', 'q': 'q:1:3'}, 'a q:1:8 c')
    # a side listing a name twice (the services case) keeps it once
    check(hunk('a services:$G:1:1500 spellshop services:$G:1:1500', 'a w'),
          {'a': 'a'}, 'a services:$G:1:1500 spellshop w')
    check(hunk('a c', 'a d d:1:2'), {'a': 'a'}, 'a c d')
    # diff3-style markers
    check(hunk('a c', 'a d', base='a'), {'a': 'a'}, 'a c d')
    print('merge_gens selftest: ok')


if __name__ == '__main__':
    if sys.argv[1:] == ['--selftest']:
        selftest()
        sys.exit(0)
    p = sys.argv[1] if len(sys.argv) > 1 else 'tools/regen_check.sh'

    def base_gens():
        try:
            text = subprocess.run(['git', 'show', ':1:' + p], capture_output=True, text=True, check=True).stdout
        except (subprocess.CalledProcessError, OSError):
            return {}
        return {name(x): x for x in gens(text)}

    s, n = resolve_text(open(p).read(), base_gens())
    open(p, 'w').write(s)
    print('resolved %d hunk(s)' % n)
