"""Every LE fixup (harness/le.py applies them) whose target is one of the
given addresses: a routine no fixup targets and no call reaches has no
pointer to it anywhere (rawrefs.py's raw dword hits can be instruction
bytes). Usage: fixrefs.py ADDR... (hex; needs DAGGER_EXE)"""
import os
import sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'harness'))
import le  # noqa: E402
want = {int(a, 16) for a in sys.argv[1:]}
hits, total = [], [0]
orig = le.LE._fixup


def rec(self, d, p, o, pagebase):
    # re-parse just the target (as _fixup does) to record it
    src, flags = d[p], d[p + 1]
    q = p + 2
    if src & 0x20:
        q += 1
    else:
        q += 2
    if flags & 0x40:
        tobj = int.from_bytes(d[q:q + 2], 'little')
        q += 2
    else:
        tobj = d[q]
        q += 1
    toff = 0 if (src & 0xF) == 2 else int.from_bytes(d[q:q + (4 if flags & 0x10 else 2)], 'little')
    t = self.obj_at(tobj).base + toff
    total[0] += 1
    if t in want:
        hits.append((o.base + pagebase, t))
    return orig(self, d, p, o, pagebase)


le.LE._fixup = rec
le.LE(os.environ['DAGGER_EXE'])
print('%d fixup records scanned' % total[0])
for a in sorted(want):
    print('%X: %s' % (a, [('page %x' % pg) for pg, t in hits if t == a] or 'no fixup targets it'))
