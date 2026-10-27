"""Cache key for one regen_check entry: python3 tools/regen_key.py SPEC EXE

Prints a hash of everything the generator's output can depend on: the
spec (name and arguments), the source of harness/gen_<name>.py and of
every harness module it imports, directly or through other harness
modules (found by scanning import lines, including ones inside
functions; the C helpers' sources are strings inside those modules),
the src/*.txt lists they read (named as string literals: text_ported.txt
and the like), the game executable, re/decomp/functions.tsv (division sites), and the
unicorn version. The game's data files under
re/game are taken as fixed. regen_check skips a generator whose key and
vector file both match a run that reproduced it."""
import hashlib
import os
import re
import sys

spec, exe = sys.argv[1], sys.argv[2]
name = spec.split(':', 1)[0]
here = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'harness')
IMPORT = re.compile(r'^\s*(?:from\s+(\w+)|import\s+([\w, ]+))', re.M)


def deps(start):
    seen, todo = set(), [start]
    while todo:
        mod = todo.pop()
        if mod in seen:
            continue
        path = os.path.join(here, mod + '.py')
        if not os.path.exists(path):
            continue  # standard library or site package
        seen.add(mod)
        for frm, imp in IMPORT.findall(open(path).read()):
            names = [frm] if frm else [n.strip().split(' ')[0] for n in imp.split(',')]
            todo += [n for n in names if n]
    return sorted(seen)


h = hashlib.sha256()
h.update(spec.encode() + b'\0')
# the src/*.txt lists a generator reads (text_ported.txt and the like:
# which handlers count as ported) - named as string literals
LISTS = re.compile(r"'(\w+\.txt)'")
lists = set()
for mod in deps('gen_' + name):
    src = open(os.path.join(here, mod + '.py'), 'rb').read()
    h.update(mod.encode() + b'\0')
    h.update(src)
    lists |= set(LISTS.findall(src.decode('utf-8', 'replace')))
for lst in sorted(lists):
    path = os.path.join(here, '..', 'src', lst)
    if os.path.exists(path):
        h.update(lst.encode() + b'\0')
        h.update(open(path, 'rb').read())
h.update(open(exe, 'rb').read())
# the division sites every Emu scans come from the decompile's function list
h.update(open(os.path.join(here, '..', 're', 'decomp', 'functions.tsv'), 'rb').read())
try:
    import unicorn
    h.update(unicorn.__version__.encode())
except ImportError:
    pass
print(h.hexdigest()[:24])
