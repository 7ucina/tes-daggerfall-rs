"""Does each test compare the state on its fault lines?

Usage: python3 -I tools/faultcheck.py [vector-name ...]   (default: all)

For each vector file with fault lines (a ' | ' field whose first word is
`fault` or `F`), every 8-hex-digit token (a digest) in that field and
the fields after it (or a longer run of hex digits, raw bytes) has its last digit changed, the test that reads the
file runs against the edited file, and the file is put back. A test that
still passes doesn't compare the state on its fault lines. Files whose
fault lines carry no digest token are reported as `no-digests` (the
check can't tell; look at the test). Runs one test at a time; don't run
it alongside a mutation sweep (test_all.sh's lock is respected the same
way: it refuses if target/mutate.lock is held)."""
import fcntl
import os
import re
import shutil
import subprocess
import sys

VEC = 'tests/vectors'
# an 8-digit digest, or a longer run of hex (raw bytes printed as hex):
# either way its last digit is changed
HEX8 = re.compile(r'\b[0-9a-f]{8,}\b')
LABELS = ('fault', 'F')


def fault_field(fields):
    for i, f in enumerate(fields):
        w = f.split(' ', 1)[0]
        if w in LABELS:
            return i
    return None


def perturb(line):
    fields = line.split(' | ')
    i = fault_field(fields)
    if i is None:
        return line, 0
    n = 0
    for j in range(i, len(fields)):
        def flip(m):
            nonlocal n
            n += 1
            t = m.group(0)
            return t[:-1] + ('0' if t[-1] != '0' else '1')
        fields[j] = HEX8.sub(flip, fields[j])
    return ' | '.join(fields), n


def readers():
    """vector file name -> test names that read it"""
    out = {}
    for t in sorted(os.listdir('tests')):
        if not t.endswith('.rs'):
            continue
        src = open(os.path.join('tests', t)).read()
        # common::vectors("x.txt"), or a name passed in a variable: any
        # string literal naming a vector file
        for v in sorted(set(re.findall(r'"([a-z0-9_]+\.txt)"', src))):
            if os.path.exists(os.path.join(VEC, v)):
                out.setdefault(v, []).append(t[:-3])
    return out


def run(test):
    r = subprocess.run(['cargo', 'test', '--release', '--test', test], capture_output=True, text=True,
                       timeout=1800)
    return r.returncode == 0


def main():
    os.makedirs('target', exist_ok=True)
    lock = open('target/mutate.lock', 'w')
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        sys.exit('a mutate.py sweep is running in this checkout')
    want = set(a if a.endswith('.txt') else a + '.txt' for a in sys.argv[1:])
    rd = readers()
    for v in sorted(os.listdir(VEC)):
        if want and v not in want:
            continue
        path = os.path.join(VEC, v)
        lines = open(path).read().split('\n')
        new, faults, digests = [], 0, 0
        for ln in lines:
            p, n = perturb(ln)
            if p != ln or fault_field(ln.split(' | ')) is not None:
                faults += fault_field(ln.split(' | ')) is not None
            digests += n
            new.append(p)
        if not faults:
            continue
        tests = rd.get(v, [])
        if not tests:
            print('%-18s %5d fault lines  no test reads it' % (v, faults), flush=True)
            continue
        if not digests:
            print('%-18s %5d fault lines  no-digests  (%s)' % (v, faults, ' '.join(tests)), flush=True)
            continue
        backup = path + '.faultcheck'
        shutil.copyfile(path, backup)
        try:
            open(path, 'w').write('\n'.join(new))
            verdict = []
            for t in tests:
                passed = run(t)
                BAD.extend([t] if passed else [])
                verdict.append('%s:%s' % (t, 'PASSES (state not compared)' if passed else 'fails (compared)'))
        finally:
            os.replace(backup, path)
        print('%-18s %5d fault lines %6d digests  %s' % (v, faults, digests, '  '.join(verdict)), flush=True)



BAD = []
main()
# exit 1 when any test still passes with its fault lines' digests changed
# (tools/gate.sh relies on it)
sys.exit(1 if BAD else 0)
