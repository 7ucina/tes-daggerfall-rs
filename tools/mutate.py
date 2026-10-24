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
the script stops. A mutant that doesn't compile is
reported BUILD, never caught: rewrite it. A test run that takes 3x the
unmutated run (+60 s) is a hang and counts as caught; its whole process
group is killed. Prints one line per mutant (caught/MISSED/??/BUILD) and
a summary; exit status 1 unless every mutant was applied, built and
caught. Only one sweep runs per checkout at a time (target/mutate.lock)."""
import sys

# tools/ holds dis.py, which would shadow the standard library's dis
# (traceback and inspect import it): drop the script's own directory
# from the import path before anything else is imported
del sys.path[0]

import fcntl  # noqa: E402
import os  # noqa: E402
import signal  # noqa: E402
import subprocess  # noqa: E402
import time  # noqa: E402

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


def builds():
    """Compile the test binaries without running them. A mutant that
    doesn't compile is not a catch: the tests never ran."""
    cmd = ['cargo', 'test', '--profile', 'mutate', '--no-run']
    for t in tests:
        cmd += ['--test', t]
    return subprocess.run(cmd, capture_output=True, timeout=900).returncode == 0


def fails():
    for t in tests:
        p = subprocess.Popen(['cargo', 'test', '--profile', 'mutate', '--test', t],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
        try:
            rc = p.wait(timeout=TIMEOUT)
        except subprocess.TimeoutExpired:
            # a mutant that makes the port loop forever is caught (the
            # unmutated run finished). Kill the whole group: killing cargo
            # alone leaves the hung test binary running.
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
            return True
        if rc != 0:
            return True
    return False


# One sweep per checkout: a sweep edits FILE in place, so a second sweep
# in the same tree builds with the first one's mutant, and two sweeps of
# one file can each take the other's mutant for the original and leave it
# in the file. The lock lives in target/ (per checkout, not in git).
os.makedirs('target', exist_ok=True)
lock = open('target/mutate.lock', 'w')
try:
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
except BlockingIOError:
    sys.exit('another mutate.py sweep is running in this checkout; run sweeps one after another')
orig = open(path).read()
# the unmutated run sets the time limit: a mutant taking 3x as long (and
# at least 60 s more) is hung
TIMEOUT = 900
if not builds():
    sys.exit('the unmutated tree does not build')
t0 = time.time()
if fails():
    sys.exit('baseline fails: the tests must pass unmutated before a sweep means anything')
TIMEOUT = 3 * (time.time() - t0) + 60
missed = bad = nobuild = 0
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
        if not builds():
            print('BUILD', m[:160], flush=True)
            nobuild += 1
            continue
        caught = fails()
        print('caught' if caught else 'MISSED', m[:160], flush=True)
        missed += not caught
finally:
    open(path, 'w').write(orig)
print('%d mutants: %d missed, %d not applied, %d did not build (%.0f s)'
      % (len(muts), missed, bad, nobuild, time.time() - start))
sys.exit(1 if missed or bad or nobuild else 0)
