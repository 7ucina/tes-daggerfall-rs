"""Ported-routine coverage: function entries that start a doc comment in
src/ (`/// 2F02C: ...`, the convention for a ported routine) against
Ghidra's function list,
grouped by source module (tools/modules.py ranges, re/modules.txt).
Addresses cited inside a `pub trait` (hooks: callees) don't count;
addresses listed in src/*_ported.txt (handler tables) do.
With --classes (needs DAGGER_EXE), every routine is put in one class
instead (see classify() below): tested, ported-untested, hooked,
unreferenced; totals by routine and by byte, then per module.
Usage: coverage.py [--classes] [re/decomp/functions.tsv] [re/modules.txt]"""
import bisect
import glob
import os
import re
import sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
classes = '--classes' in sys.argv
args = [a for a in sys.argv[1:] if not a.startswith('-')]
ftsv = args[0] if args else os.path.join(root, 're/decomp/functions.tsv')
mtxt = args[1] if len(args) > 1 else os.path.join(root, 're/modules.txt')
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


def module_of(a):
    i = bisect.bisect_right(starts, a) - 1
    if a >= 0xc0000:
        return 'XnGine'
    if i < 0:
        return '?'
    return mods[i][2] if a <= mods[i][1] else mods[i][2] + '+'


def literals(paths, pat):
    """Function starts written as hex literals in these files."""
    out = set()
    for p in paths:
        for h in re.findall(pat, open(p, errors='replace').read()):
            v = int(h.replace('_', ''), 16)
            if v in funcs:
                out.add(v)
    return out


def classify():
    """Each routine's class, from static evidence (an approximation):
    tested   ported, and reached from a routine a generator names (a hex
             literal in harness/*.py) through direct calls between ported
             routines - a generator runs the original there and the port
             is compared against it (callees left unported are stubbed);
    ported   ported but not reached that way: no differential test is
             known to run it (it may still run inside Engine tests);
    hooked   not ported, but the port or a generator names it (an answer
             arm, a hook, a stub): something stands in for it;
    none     named nowhere in src/ or harness/; split by whether the
             original reaches it from main 10010 through direct calls
             (calls through tables aren't followed, so 'unreached' is an
             upper bound on dead code)."""
    # tools/ (this script's directory) holds a dis.py that would shadow
    # the standard library's, which capstone imports
    sys.path[:] = [p for p in sys.path if os.path.abspath(p or '.') != os.path.dirname(os.path.abspath(__file__))]
    sys.path.insert(0, os.path.join(root, 'harness'))
    import capstone
    import le
    exe = le.LE(os.environ['DAGGER_EXE'])
    o = exe.obj_at(1)
    data = bytes(o.data)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    calls = {}
    for a, n in funcs.items():
        lo = a - o.base
        if lo < 0 or lo + n > len(data):
            continue
        # a direct call or jump, or any immediate that is a function start
        # (an address taken: a callback, a handler stored in a table)
        es = set()
        for i in md.disasm(data[lo:lo + n], a):
            for h in re.findall(r'0x([0-9a-f]{5,6})\b', i.op_str):
                v = int(h, 16)
                if v in funcs and v != a:
                    es.add(v)
        calls[a] = es
    # a dispatch table's entries (data, not code): the text expander's %code
    # handlers and the like, listed in src/*_ported.txt, hang off whatever
    # names any of their table's ported entries
    for p in glob.glob(os.path.join(root, 'src/*_ported.txt')):
        tab = literals([p], r'\b([0-9A-Fa-f]{5,6})\b')
        for a in tab:
            calls.setdefault(a, set()).update(tab - {a})
    gens = glob.glob(os.path.join(root, 'harness/*.py'))
    srcs = glob.glob(os.path.join(root, 'src/**/*.rs'), recursive=True)
    # a generator names a routine in code (0x154e20) or in its docstring
    # and comments (`the sphere test 15CF18`)
    named_h = literals(gens, r'0x([0-9A-Fa-f_]{5,8})\b') | literals(gens, r'\b([0-9A-F]{5,6})\b')
    named_s = literals(srcs, r'0x([0-9A-Fa-f_]{5,8})\b') | literals(srcs, r'\b([0-9A-F]{5,6})\b')
    tested = set()
    todo = [a for a in named_h if a in cited]
    while todo:
        a = todo.pop()
        if a in tested:
            continue
        tested.add(a)
        todo.extend(c for c in calls.get(a, ()) if c in cited)
    reach = set()
    todo = [0x10010]
    while todo:
        a = todo.pop()
        if a in reach:
            continue
        reach.add(a)
        todo.extend(calls.get(a, ()))
    cls = {}
    for a in funcs:
        if a in tested:
            cls[a] = 'tested'
        elif a in cited:
            cls[a] = 'ported'
        elif a in named_h or a in named_s:
            cls[a] = 'hooked'
        elif a in reach:
            cls[a] = 'none-reached'
        else:
            cls[a] = 'none-unreached'
    return cls


if classes:
    cls = classify()
    names = ('tested', 'ported', 'hooked', 'none-reached', 'none-unreached')
    for part, keep in (('game (below C0000h)', lambda a: a < 0xc0000),
                       ('XnGine (C0000h on)', lambda a: a >= 0xc0000)):
        xs = [a for a in funcs if keep(a)]
        tot_n, tot_b = len(xs), sum(funcs[a] for a in xs)
        print('%s: %d routines, %d bytes' % (part, tot_n, tot_b))
        for c in names:
            ys = [a for a in xs if cls[a] == c]
            b = sum(funcs[a] for a in ys)
            print('  %-15s %5d routines %5.1f%%  %7d bytes %5.1f%%' % (
                c, len(ys), 100 * len(ys) / tot_n, b, 100 * b / tot_b))
    print()
    print('%-14s %s' % ('module', '  '.join('%-15s' % c for c in names)) + '  (routines/bytes)')
    per = {}
    for a, c in cls.items():
        m = per.setdefault(module_of(a), {k: [0, 0] for k in names})
        m[c][0] += 1
        m[c][1] += funcs[a]
    for m in sorted(per, key=lambda m: (m == 'XnGine', m)):
        print('%-14s %s' % (m, '  '.join('%4d/%-10d' % tuple(per[m][c]) for c in names)))
    if '-v' in sys.argv or os.environ.get('COVERAGE_LIST'):
        for a in sorted(cls):
            print('%X\t%d\t%s\t%s' % (a, funcs[a], cls[a], module_of(a)))
    sys.exit(0)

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
