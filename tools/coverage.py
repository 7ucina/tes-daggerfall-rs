"""Ported-routine coverage: function entries that start a doc comment in
src/ (`/// 2F02C: ...`, the convention for a ported routine) against
Ghidra's function list,
grouped by source module (tools/modules.py ranges, re/modules.txt).
Addresses cited inside a `pub trait` (hooks: callees) don't count;
addresses listed in src/*_ported.txt (handler tables) do.
Usage: coverage.py [re/decomp/functions.tsv] [re/modules.txt]"""
import bisect
import glob
import os
import re
import sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
ftsv = sys.argv[1] if len(sys.argv) > 1 else os.path.join(root, 're/decomp/functions.tsv')
mtxt = sys.argv[2] if len(sys.argv) > 2 else os.path.join(root, 're/modules.txt')
funcs = {}
for line in open(ftsv):
    a, n, _ = line.split('\t')
    funcs[int(a, 16)] = int(n)
cited = set()
for p in glob.glob(os.path.join(root, 'src/**/*.rs'), recursive=True):
    trait_depth = None  # inside a hooks trait: cited routines are callees, not ports
    depth = 0
    prev_doc = False
    for line in open(p):
        opening = not prev_doc  # first line of a doc comment
        prev_doc = line.lstrip().startswith('///')
        if trait_depth is None and re.match(r'\s*pub trait ', line):
            trait_depth = depth
        depth += line.count('{') - line.count('}')
        if trait_depth is not None and depth <= trait_depth and '}' in line:
            trait_depth = None
            continue
        # a doc comment opens with its routine(s): `2BC80 (`save`) / 2BCCF:`,
        # `57E76 / 57EDB:`; later lines are prose and may begin with a callee
        m = re.match(r'\s*///\s*((?:[0-9A-F]{5,6}(?:\s*\([^)]*\))?\s*(?:/|and)\s*)*'
                     r'[0-9A-F]{5,6})\b', line)
        if trait_depth is None and opening and m:
            for h in re.findall(r'\b[0-9A-F]{5,6}\b', re.sub(r'\([^)]*\)', '', m.group(1))):
                if int(h, 16) in funcs:
                    cited.add(int(h, 16))
# handler tables keep their ported addresses in src/*_ported.txt
for p in glob.glob(os.path.join(root, 'src/*_ported.txt')):
    for line in open(p):
        for h in re.findall(r'\b([0-9A-Fa-f]{5,6})\b', line.split('#')[0]):
            if int(h, 16) in funcs:
                cited.add(int(h, 16))
mods = []
for line in open(mtxt):
    name, _, _, span = line.split()
    lo, hi = (int(x, 16) for x in span.split('..'))
    mods.append((lo, hi, name))
mods.sort()
starts = [m[0] for m in mods]
game = [a for a in funcs if a < 0xc0000]
print('ported %d of %d game functions (%d of %d bytes)' % (
    len([a for a in cited if a < 0xc0000]), len(game),
    sum(funcs[a] for a in cited if a < 0xc0000), sum(funcs[a] for a in game)))
# XnGine (C0000h on) is the engine, outside the game's total; its ported
# routines (e.g. CE7BB, the frame counter) are counted on their own.
# A routine ported only in part (10010: main's loop from 10178 on, its
# boot not) is cited by an address inside it and so not counted.
engine = [a for a in cited if a >= 0xc0000]
print('plus %d XnGine routines (%d bytes)' % (len(engine), sum(funcs[a] for a in engine)))
per = {}
for a in sorted(cited):
    i = bisect.bisect_right(starts, a) - 1
    name = mods[i][2] if i >= 0 else '?'
    if i >= 0 and a > mods[i][1]:
        name += '+'  # past the module's last string-citing function
    per.setdefault(name, []).append('%X' % a)
for name, xs in per.items():
    print('  %-12s %s' % (name, ' '.join(xs)))
