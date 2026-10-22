"""Mutation check: each OLD=>NEW edit to FILE (applied alone) must make
`cargo test --release --test TEST` fail, or the vectors don't reach it.
Usage: mutate.py FILE TEST 'old=>new' ...   (old must occur exactly once;
use 'old@@new' when the code holds '=>')"""
import subprocess
import sys

path, test, muts = sys.argv[1], sys.argv[2], sys.argv[3:]
orig = open(path).read()
weak = 0
try:
    for m in muts:
        # '@@' separates when the code itself holds '=>' (match arms)
        old, new = m.split('@@') if '@@' in m else m.split('=>')
        if orig.count(old) != 1:
            print('?? %r occurs %d times' % (old, orig.count(old)))
            weak += 1
            continue
        open(path, 'w').write(orig.replace(old, new))
        r = subprocess.run(['cargo', 'test', '--release', '--test', test], capture_output=True, text=True,
                           timeout=900)
        caught = 'test result: FAILED' in r.stdout or r.returncode != 0
        print('caught' if caught else 'MISSED', m)
        weak += not caught
finally:
    open(path, 'w').write(orig)
sys.exit(1 if weak else 0)
