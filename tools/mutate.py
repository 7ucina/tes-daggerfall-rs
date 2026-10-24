"""Mutation check: each OLD=>NEW edit to FILE (applied alone) must make the
tests fail, or the vectors don't reach it.

Usage: mutate.py FILE TESTS [-f LIST] ['old=>new' ...]
  TESTS  one test name or a comma list (keep,saveload): a mutant counts as
         caught when any of them fails; they run in order and stop at the
         first failure
  LIST   a file with one mutant per line (blank lines skipped)
A mutant is OLD=>NEW, or OLD@@NEW when the code holds '=>'; \\n in either
part stands for a newline. OLD must occur exactly once in FILE.

Builds with the `mutate` profile (release + incremental, Cargo.toml):
~3 s per one-line rebuild instead of ~15 s. The tests are run once
unmutated first; if they fail there, every mutant would look caught, so
the script stops. Prints one line per mutant (caught/MISSED/??) and a
summary; exit status 1 if any were missed."""
import subprocess
import sys
import time

args = sys.argv[1:]
path, tests = args[0], args[1].split(',')
muts = []
rest = args[2:]
while rest:
    a = rest.pop(0)
    if a == '-f':
        muts += [l for l in open(rest.pop(0)).read().split('\n') if l.strip()]
    else:
        muts.append(a)


def fails():
    for t in tests:
        r = subprocess.run(['cargo', 'test', '--profile', 'mutate', '--test', t],
                           capture_output=True, text=True, timeout=900)
        if r.returncode != 0:
            return True
    return False


orig = open(path).read()
if fails():
    sys.exit('baseline fails: the tests must pass unmutated before a sweep means anything')
missed = bad = 0
start = time.time()
try:
    for m in muts:
        old, new = m.split('@@', 1) if '@@' in m else m.split('=>', 1)
        old, new = old.replace('\\n', '\n'), new.replace('\\n', '\n')
        if orig.count(old) != 1:
            print('?? %d %s' % (orig.count(old), m[:160]), flush=True)
            bad += 1
            continue
        open(path, 'w').write(orig.replace(old, new))
        caught = fails()
        print('caught' if caught else 'MISSED', m[:160], flush=True)
        missed += not caught
finally:
    open(path, 'w').write(orig)
print('%d mutants: %d missed, %d not applied (%.0f s)' % (len(muts), missed, bad, time.time() - start))
sys.exit(1 if missed or bad else 0)
