"""Ported-routine coverage: function entries that start a doc comment in
src/ (`/// 2F02C: ...`, the convention for a ported routine) against
Ghidra's function list,
grouped by source module (tools/modules.py ranges, re/modules.txt).
Addresses cited inside a `pub trait` (hooks: callees) don't count;
addresses listed in src/*_ported.txt (handler tables) do.
With --classes (needs DAGGER_EXE), every routine is put in one class
instead (see classify() below): tested, ported-untested, hooked,
unreferenced; totals by routine and by byte, then per module.
tools/coverage_notes.tsv adds what the doc convention can't show (inline
ports, modelled start-up, stubbed hardware, dead code), each with a test;
a doc comment opening with a span (`3937B..3988A:`) cites every routine
inside it.
Usage: coverage.py [--classes [-v [--why]] [--traces DIR]]
                   [re/decomp/functions.tsv] [re/modules.txt]"""
import bisect
import glob
import os
import re
import sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
classes = '--classes' in sys.argv
traces_dir = sys.argv[sys.argv.index('--traces') + 1] if '--traces' in sys.argv else None
args = [a for a in sys.argv[1:] if not a.startswith('-') and a != traces_dir]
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
        # a doc comment opening with a span, `3937B..3988A: the cost
        # formulas`: every routine wholly inside it is ported there
        r = re.match(r'\s*///\s*([0-9A-F]{5,6})\.\.([0-9A-F]{5,6})\b', line)
        if trait_depth is None and opening and r:
            lo, hi = int(r.group(1), 16), int(r.group(2), 16)
            for a, n in funcs.items():
                if lo <= a and a + n <= hi:
                    cited.add(a)
# handler tables keep their ported addresses in src/*_ported.txt
for p in glob.glob(os.path.join(root, 'src/*_ported.txt')):
    for line in open(p):
        for h in re.findall(r'\b([0-9A-Fa-f]{5,6})\b', line.split('#')[0]):
            if int(h, 16) in funcs:
                cited.add(int(h, 16))
# tools/coverage_notes.tsv: routines the doc convention can't show, each
# with its evidence (see that file's header). Every entry names a test
# that exists and a port function that exists, or the run fails.
NOTE_KINDS = ('inline', 'modelled', 'stubbed', 'dead', 'unreachable')
notes = {}
note_errors = []
srcs_text = {p: open(p).read() for p in glob.glob(os.path.join(root, 'src/**/*.rs'), recursive=True)}
for n, line in enumerate(open(os.path.join(root, 'tools/coverage_notes.tsv')), 1):
    if not line.strip() or line.startswith('#'):
        continue
    f = line.rstrip('\n').split('\t')
    if len(f) != 5:
        note_errors.append('line %d: %d fields, want 5' % (n, len(f)))
        continue
    addr, kind, port, test, why = f
    a = int(addr, 16)
    if a not in funcs:
        note_errors.append('line %d: %s is not a function start' % (n, addr))
    if kind not in NOTE_KINDS:
        note_errors.append('line %d: kind %r' % (n, kind))
    if kind not in ('dead', 'unreachable'):
        # the test: tests/NAME.rs, or NAME::fn inside it
        tname = test.split('::')[0]
        tpath = os.path.join(root, 'tests', tname + '.rs')
        if not os.path.exists(tpath):
            note_errors.append('line %d: no tests/%s.rs' % (n, tname))
        elif '::' in test and ('fn ' + test.split('::')[1] + '(') not in open(tpath).read():
            note_errors.append('line %d: no fn %s in tests/%s.rs' % (n, test.split('::')[1], tname))
        # the port: module::function, which must be defined in src/
        mod, _, fn = port.partition('::')
        if not any(('fn ' + fn + '(') in t or ('fn ' + fn + '<') in t
                   for p, t in srcs_text.items() if os.path.basename(p) == mod + '.rs'):
            note_errors.append('line %d: no fn %s in src/%s.rs' % (n, fn, mod))
    elif test != '-' and not os.path.exists(os.path.join(root, test)):
        # a dead or unreachable routine's evidence: '-' or a file showing
        # it (a listing)
        note_errors.append('line %d: no %s' % (n, test))
    notes[a] = (kind, port, test, why)
if note_errors:
    sys.exit('tools/coverage_notes.tsv:\n  ' + '\n  '.join(note_errors))
# --traces DIR: which differential generator runs each routine in the
# original (tools/trace_reach.py's output, one file per generator)
ran_under = {}
if traces_dir:
    for p in sorted(glob.glob(os.path.join(traces_dir, '*.txt'))):
        name = os.path.basename(p)[:-4]
        if not os.path.exists(os.path.join(root, 'tests', name + '.rs')):
            continue
        for line in open(p):
            line = line.strip()
            if line:
                ran_under.setdefault(int(line, 16), name)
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
    name = mods[i][2] if a <= mods[i][1] else mods[i][2] + '+'
    # past travel.c's last routine (9D986) the image is libraries: HMI SOS
    # and the Watcom C runtime, interleaved (xxdef.c and xerftrc.c are two
    # string-citing sources inside them)
    if name in ('travel.c+', 'xxdef.c+', 'xerftrc.c+'):
        return 'lib'
    return name


def literals(paths, pat):
    """Function starts written as hex literals in these files."""
    out = set()
    for p in paths:
        for h in re.findall(pat, open(p, errors='replace').read()):
            v = int(h.replace('_', ''), 16)
            if v in funcs:
                out.add(v)
    return out


def closure(edges, roots):
    seen = set()
    todo = list(roots)
    while todo:
        a = todo.pop()
        if a in seen:
            continue
        seen.add(a)
        todo.extend(edges.get(a, ()))
    return seen


def load_le(le):
    """The image, with every 32-bit fixup recorded as (where, target):
    le.LE applies them through struct.pack_into, so a stand-in for its
    struct module notes each one."""
    import struct as st
    rec = []

    class Spy:
        unpack_from = staticmethod(st.unpack_from)

        @staticmethod
        def pack_into(fmt, buf, at, *v):
            if fmt == '<I':
                rec.append((id(buf), at, v[0]))
            return st.pack_into(fmt, buf, at, *v)
    real = le.struct
    le.struct = Spy
    try:
        exe = le.LE(os.environ['DAGGER_EXE'])
    finally:
        le.struct = real
    byid = {id(o.data): o for o in exe.objs}
    exe.pointers = [(byid[b].base + at, t) for b, at, t in rec if b in byid]

    def bytes_at(a, n):
        for o in exe.objs:
            if o.base <= a and a + n <= o.base + len(o.data):
                return bytes(o.data[a - o.base:a - o.base + n])
        return None
    exe.bytes_at = bytes_at
    return exe


_tables = None


def tables(exe, starts_sorted):
    """Runs of data pointers to routine starts: (first, last, targets).
    A pointer inside a routine's code is an instruction's operand (or a
    jump table into its own body), not data, and is left out."""
    global _tables
    if _tables is not None:
        return _tables
    def in_code(p):
        i = bisect.bisect_right(starts_sorted, p) - 1
        return i >= 0 and p < starts_sorted[i] + funcs[starts_sorted[i]]
    ps = sorted((p, t) for p, t in exe.pointers if t in funcs and not in_code(p))
    out = []
    for p, t in ps:
        if out and p - out[-1][1] <= 0x40:
            out[-1][1] = p
            out[-1][2].add(t)
        else:
            out.append([p, p, {t}])
    _tables = [tuple(x) for x in out]
    return _tables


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
    (tools/coverage_notes.tsv, each entry with its evidence:)
    tested   also an 'inline' note: ported inside a tested caller's port;
    modelled the C runtime's start-up and the like, modelled as a whole
             (boot.rs) and checked by the named test;
    stubbed  hardware or extender calls stubbed the same way on both sides;
    exercised (with --traces DIR: DIR/NAME.txt from tools/trace_reach.py
             per generator) not cited as a port, but the original runs it
             under generator NAME whose tests/NAME.rs compares the port
             against that run: the port reproduces whatever of its effects
             that test compares (inside a caller's port, or as a stub the
             generator also stubs - see -v for the generator);
    dead     no reference anywhere in the image (or only from other dead
             routines), confirmed with tools/rawrefs.py;
    unreachable referenced, but every path to it crosses a branch the
             shipped game never takes (the memory checker's MEMCHECK, an
             SOS device it never configures...): tools/libguards.py with
             the guards in tools/lib_guards.tsv;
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
    exe = load_le(le)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    # past bytes that don't decode (a jump table inside a routine, padding)
    # rather than stopping there: a stop dropped every later call
    md.skipdata = True
    calls, consts = {}, {}
    starts_sorted = sorted(funcs)
    for a, n in funcs.items():
        code = exe.bytes_at(a, n)
        if code is None:
            continue
        # a direct call or jump, or any immediate that is a function start
        # (an address taken: a callback, a handler stored in a table);
        # every other constant too (a table's base, for tables() below)
        es, cs = set(), set()
        for i in md.disasm(code, a):
            for h in re.findall(r'0x([0-9a-f]{1,8})\b', i.op_str):
                v = int(h, 16)
                cs.add(v)
                if v in funcs and v != a:
                    es.add(v)
        calls[a] = es
        consts[a] = cs
    # a dispatch table's entries (data, not code): the text expander's %code
    # handlers and the like, listed in src/*_ported.txt, hang off whatever
    # names any of their table's ported entries
    for p in glob.glob(os.path.join(root, 'src/*_ported.txt')):
        tab = literals([p], r'\b([0-9A-Fa-f]{5,6})\b')
        for a in tab:
            calls.setdefault(a, set()).update(tab - {a})
    direct = {a: set(es) for a, es in calls.items()}
    # function pointers held in data: tables of handlers (menus' buttons,
    # the text expander's %codes, sound drivers' entries...), found from
    # the LE fixups (a 32-bit pointer at a place that isn't inside any
    # routine's code); each table hangs off every routine that names an
    # address in or just before it
    for tab in tables(exe, starts_sorted):
        lo, hi, targets = tab
        for a, cs in consts.items():
            if any(lo - 0x100 <= c <= hi for c in cs):
                calls[a].update(targets - {a})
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
    reach = closure(calls, [0x10010])
    reach_direct = closure(direct, [0x10010])
    # every routine the port ports or names (an answer arm, a hook, a
    # generator's stub) was found on one of the original's paths, so what
    # it calls is reached too, though main's static graph misses the link
    # (a call through a pointer the fixups don't show)
    linked = closure(calls, [0x10010] + sorted(cited | named_h | named_s))
    pointed = set().union(*(t[2] for t in tables(exe, starts_sorted)))
    cls = {}
    for a in funcs:
        note = notes.get(a, ('',))[0]
        # a note wins over the static rule: a routine reached through
        # ported calls but noted dead or stubbed (its port a stand-in, or
        # a shadowed copy) runs under no generator (audit-6)
        if note in ('modelled', 'stubbed', 'dead', 'unreachable'):
            cls[a] = note
        elif a in tested or note == 'inline':
            cls[a] = 'tested'
        elif a in cited:
            cls[a] = 'ported'
        elif a in ran_under:
            cls[a] = 'exercised'
        elif a in named_h or a in named_s:
            cls[a] = 'hooked'
        elif a in reach_direct:
            cls[a] = 'none-reached'
        elif a in reach:
            cls[a] = 'none-table'
        elif a in linked:
            cls[a] = 'none-linked'
        elif a in pointed:
            cls[a] = 'none-pointed'
        else:
            cls[a] = 'none-unreached'
    return cls


if classes:
    cls = classify()
    names = ('tested', 'ported', 'modelled', 'stubbed', 'exercised', 'hooked', 'none-reached', 'none-table',
             'none-linked', 'none-pointed', 'none-unreached', 'dead', 'unreachable')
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
            row = '%X\t%d\t%s\t%s' % (a, funcs[a], cls[a], module_of(a))
            # --why: a fifth column with the evidence (the note's test, the
            # generator a routine ran under); without it the listing keeps
            # the four columns tools/rawrefs.py reads
            if '--why' in sys.argv:
                why = notes[a][2] if a in notes else ran_under.get(a, '')
                row += '\t' + why
            print(row)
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
