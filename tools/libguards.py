"""Which library routines the game can't reach in play: reachability from
main 10010 and from every routine a trace shows running (tools/
trace_reach.py's DIR/NAME.txt), through direct calls and jumps and through
data tables of routine pointers, with the call sites in tools/lib_guards.tsv
cut. Each guard there is a branch the shipped game never takes (the memory
checker is on only under a MEMCHECK environment variable, a device the
setup never configures...), with its evidence.
Usage: libguards.py LISTING TRACES_DIR [-v] (needs DAGGER_EXE)
LISTING is `coverage.py --classes -v` output; prints, for each library
routine in a none-* or hooked class that no trace runs:
  ADDR unreachable CUTS...   every path to it crosses these: a guard's
                            site, Sxxxxx inside a stubbed routine, Dxxxxx
                            only from a dead one, >xxxxx only taken as
                            an address by xxxxx
  ADDR reachable PATH...            a path from a root, no guard on it"""
import bisect
import collections
import glob
import os
import re
import sys
here = os.path.dirname(os.path.abspath(__file__))
root = os.path.join(here, '..')
# tools/ holds a dis.py that would shadow the standard library's
sys.path[:] = [p for p in sys.path if os.path.abspath(p or '.') != here]
sys.path.insert(0, os.path.join(root, 'harness'))
import capstone  # noqa: E402
import le  # noqa: E402

rows = [line.rstrip('\n').split('\t') for line in open(sys.argv[1]) if line.count('\t') >= 3]
cls = {int(r[0], 16): (int(r[1]), r[2], r[3]) for r in rows}
funcs = {a: n for a, (n, c, m) in cls.items()}
starts = sorted(funcs)
ran = collections.defaultdict(set)
for p in glob.glob(os.path.join(sys.argv[2], '*.txt')):
    for line in open(p):
        if line.strip():
            ran[int(line, 16)].add(os.path.basename(p)[:-4])
# SITE<TAB>WHY: a call site (or a data table's first pointer) never taken;
# =LO[-HI]<TAB>WHY: routines no path reaches at all (entered only from code
# outside any listed routine, a handler or a dispatch table's targets),
# with why that code never runs; >ROUTINE<TAB>WHY: the addresses ROUTINE
# loads with a mov (not its calls) are only taken, never called (the
# bounds of a region it locks)
guards, spans, movers = {}, [], {}
for line in open(os.path.join(root, 'tools/lib_guards.tsv')):
    if line.strip() and not line.startswith('#'):
        site, why = line.rstrip('\n').split('\t')
        if site.startswith('>'):
            movers[int(site[1:], 16)] = why
        elif site.startswith('='):
            lo, _, hi = site[1:].partition('-')
            spans.append((int(lo, 16), int(hi or lo, 16), site, why))
        else:
            guards[int(site, 16)] = why


def owner(x):
    i = bisect.bisect_right(starts, x) - 1
    return starts[i] if i >= 0 and x < starts[i] + funcs[starts[i]] else None


# the image with its 32-bit fixups (where, target): le.LE applies them
# through struct.pack_into, so a stand-in for its struct module notes each
import struct as st  # noqa: E402
rec = []


class Spy:
    unpack_from = staticmethod(st.unpack_from)

    @staticmethod
    def pack_into(fmt, buf, at, *v):
        if fmt == '<I':
            rec.append((id(buf), at, v[0]))
        return st.pack_into(fmt, buf, at, *v)


le.struct, real = Spy, le.struct
exe = le.LE(os.environ['DAGGER_EXE'])
le.struct = real
byid = {id(o.data): o for o in exe.objs}
code = next(o for o in exe.objs if o.base == 0x10000)
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
md.skipdata = True
# a Watcom routine is often entered at its register pushes (50h-57h) just
# before its listed start, and callers name that address (SOS's 9E8BB for
# 9E8C0): each such earlier entry stands for the routine
alias = {}
for a in funcs:
    e = a
    while code.base < e <= code.base + len(code.data) and 0x50 <= code.data[e - 1 - code.base] <= 0x57 and a - e < 7:
        e -= 1
        alias.setdefault(e, a)
for a in funcs:
    alias[a] = a
# edges: (from routine, site, to routine); a site is the instruction (or
# for a data table, the table's first pointer)
edges = collections.defaultdict(list)
consts = collections.defaultdict(set)
movsites = set()
for a, n in funcs.items():
    if a < 0x10000 or a + n > code.base + len(code.data):
        continue
    for i in md.disasm(bytes(code.data[a - code.base:a - code.base + n]), a):
        for h in re.findall(r'0x([0-9a-f]{1,8})\b', i.op_str):
            v = int(h, 16)
            consts[a].add(v)
            if v in alias and alias[v] != a:
                edges[a].append((i.address, alias[v]))
                if i.mnemonic == 'mov':
                    movsites.add(i.address)
# data tables: runs of pointers to routine starts outside any routine's
# code; a table hangs off every routine that names an address in it (or
# up to 100h before it), as tools/coverage.py has it
ps = sorted((byid[b].base + at, alias[t]) for b, at, t in rec if b in byid and t in alias)
ps = [(p, t) for p, t in ps if owner(p) is None]
tabs = []
for p, t in ps:
    if tabs and p - tabs[-1][1] <= 0x40:
        tabs[-1][1] = p
        tabs[-1][2].append(t)
    else:
        tabs.append([p, p, [t]])
for lo, hi, ts in tabs:
    for a, cs in consts.items():
        if any(lo - 0x100 <= c <= hi for c in cs):
            edges[a].extend((lo, t) for t in ts if t != a)


def cut(a, site):
    """Why the edge from routine a at site is never taken, or None: a
    guard, or a caller that never runs (dead) or is stubbed on both sides
    (its callees with it)."""
    if site in guards:
        return guards[site]
    if a in movers and site in movsites:
        return movers[a]
    if cls[a][1] in ('dead', 'stubbed') and a not in ran:
        return '%s %X' % ('inside stubbed' if cls[a][1] == 'stubbed' else 'only from dead', a)
    return None


roots = [0x10010] + sorted(a for a in ran if a in funcs)
prev = {r: None for r in roots}
todo = collections.deque(roots)
while todo:
    a = todo.popleft()
    for site, t in edges.get(a, ()):
        if t in prev or cut(a, site):
            continue
        prev[t] = (a, site)
        todo.append(t)
# for an unreached routine: the cuts whose targets reach it, from routines
# that run or are dead or stubbed (a stubbed routine's own caller may not
# run either): a guard's site, or Sxxxxx / Dxxxxx for the stubbed or dead
# caller
crossed = collections.defaultdict(set)
for a, (n, c, m) in cls.items():
    if a not in prev and c not in ('dead', 'stubbed'):
        continue
    for site, t in edges.get(a, ()):
        if t in prev or not cut(a, site):
            continue
        if site in guards:
            label = '%X' % site
        elif a in movers and site in movsites:
            # a stubbed routine's addresses go with it: its callees' notes
            label = ('S' if c == 'stubbed' else '>') + '%X' % a
        else:
            label = ('S' if c == 'stubbed' else 'D') + '%X' % a
        seen = {t}
        todo = [t]
        while todo:
            x = todo.pop()
            crossed[x].add(label)
            for s2, y in edges.get(x, ()):
                if y not in seen and y not in prev and not cut(x, s2):
                    seen.add(y)
                    todo.append(y)
KEEP = ('hooked', 'none-reached', 'none-table', 'none-linked', 'none-pointed', 'none-unreached')
counts = collections.Counter()
for a in starts:
    n, c, m = cls[a]
    if m != 'lib' or c not in KEEP or a in ran:
        continue
    if a in prev:
        path = []
        x = a
        while prev.get(x):
            x, s = prev[x]
            path.append('%X@%X' % (x, s))
        print('%X reachable %s' % (a, ' <- '.join(path)))
        counts['reachable'] += 1
    elif crossed[a]:
        print('%X unreachable %s' % (a, ' '.join(sorted(crossed[a]))))
        counts['unreachable'] += 1
    else:
        span = [sp for lo, hi, sp, _ in spans if lo <= a <= hi]
        if span:
            print('%X unreachable %s' % (a, span[0]))
            counts['unreachable'] += 1
        else:
            print('%X noroute' % a)
            counts['noroute'] += 1
print('# %s' % ', '.join('%s %d' % kv for kv in sorted(counts.items())))
if '-v' in sys.argv:
    for s in sorted(guards):
        print('# guard %X: %s' % (s, guards[s]))
    for lo, hi, sp, why in spans:
        print('# guard %s: %s' % (sp, why))
    for a in sorted(movers):
        print('# guard >%X: %s' % (a, movers[a]))
