"""loadsave.c's writers (tests/save.rs): SAVEVARS.DAT with the factions
7BEFC (1C960/1C9A5/1BAB4), SAVENAME.TXT 7A5A0, IMAGE.RAW 7A4F9, on one
booted machine (DGROUP and the DOS files reset per case).

Every SAVEVARS global is filled from fill(seed*100 + i); the faction
records from fill(seed*100 + 80 + i); the thumbnail and the name from
fill(seed*100 + 98/99). The faction tree's shape and links are written
into the line.

Line: op case seed dir count | tree | ret | files (KEY:len:digest ...)
| digests of the factions and of DGROUP"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
from fill import fill, fnv  # noqa: E402

FAC, FSIZE = 0x310000, 0x60
THUMB = 0x300000
NAME = 0x308000
DIRS = ['save0\\', 'SAVE3\\', 'c:\\dagger\\save1\\', 'save5\\']
VARS = []


def vars_table(e):
    """The writer's (address, length) list, read from its code."""
    import capstone
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    ebx = edx = None
    for i in md.disasm(e.read(0x7befc, 0x7c432 - 0x7befc), 0x7befc):
        if i.mnemonic == 'mov' and i.op_str.startswith('ebx, '):
            ebx = int(i.op_str.split(', ')[1], 0)
        if i.mnemonic == 'mov' and i.op_str.startswith('edx, '):
            edx = int(i.op_str.split(', ')[1], 0)
        if i.mnemonic == 'call' and i.op_str == '0xa0b42':
            VARS.append((edx, ebx))
            ebx = edx = None


def tree(r, n):
    """n factions: parent index (-1 top), id, allies, enemies (indices or -1)."""
    out = []
    for i in range(n):
        parent = r.randrange(-1, i) if i else -1
        fid = r.choice([r.randrange(1, 400), r.randrange(0x8000, 0x10000), i + 1])
        links = [r.choice([-1, -1, r.randrange(n)]) for _ in range(6)]
        out.append((parent, fid, links))
    return out


def place(e, n_case, facs):
    addr = lambda i: 0 if i < 0 else FAC + FSIZE * i
    kids = [[j for j, f in enumerate(facs) if f[0] == i] for i in range(len(facs))]
    tops = [j for j, f in enumerate(facs) if f[0] == -1]
    for i, (parent, fid, links) in enumerate(facs):
        a = addr(i)
        e.write(a, fill(n_case * 100 + 80 + i % 18, 0x5C))
        e.w16(a + 0x21, fid)
        for s in range(3):
            e.w32(a + 0x38 + 4 * s, addr(links[s]))
            e.w32(a + 0x44 + 4 * s, addr(links[3 + s]))
        sibs = kids[parent] if parent >= 0 else tops
        k = sibs.index(i)
        e.w32(a + 0x50, addr(sibs[k + 1]) if k + 1 < len(sibs) else 0)
        e.w32(a + 0x54, addr(kids[i][0]) if kids[i] else 0)
        e.w32(a + 0x58, addr(parent))
    e.w32(0x19672c, addr(tops[0]) if tops else 0)


e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
vars_table(e)
assert len(VARS) == 60
DG = (0x170000, 0x44000)
dgroup = e.read(*DG)
devices = {h: d.handles[h] for h in range(5)}
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
errors = []
e.record(0x50069, 'E', errors, regs=('eax',))
for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 600):
    e.write(DG[0], dgroup)
    d.files.clear()
    d.handles.clear()
    d.handles.update(devices)
    errors.clear()
    op = r.choice(['vars', 'vars', 'name', 'image'])
    seed = r.getrandbits(16)
    savedir = r.choice(DIRS)
    e.write(0x1903a4, savedir.encode() + b'\0')
    for i, (a, k) in enumerate(VARS):
        e.write(a, fill(seed * 100 + i, k))
    nf = r.choice([0, 1, 2, 5, 12])
    facs = tree(r, nf)
    place(e, seed, facs)
    count = r.choice([nf, r.randrange(0, 100)])
    e.w32(0x196710, count)
    e.w32(0x147954, THUMB)
    e.write(THUMB + 0x5dc0, fill(seed * 100 + 98, 0xfa0))
    e.write(NAME, fill(seed * 100 + 99, 0x20))
    if op == 'vars':
        ret = e.call(0x7befc)
    elif op == 'name':
        ret = e.call(0x7a5a0, eax=NAME)
    else:
        ret = e.call(0x7a4f9)
    files = ' '.join('%s:%x:%08x' % (k, len(v), fnv(v)) for k, v in sorted(d.files.items()))
    desc = ' '.join('%d,%x,%s' % (p, fid, ','.join(map(str, links))) for p, fid, links in facs) or '-'
    print('%s %d %x %s %x | %s | %x %s | %s | %08x %08x' % (
        op, n, seed, savedir.encode('unicode_escape').decode(), count, desc,
        ret if op == 'name' else 0, ' '.join(errors) or '-', files or '-',
        fnv(e.read(FAC, FSIZE * max(nf, 1))), fnv(e.read(0x170000, 0x44000))))
