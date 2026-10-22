"""Every div/idiv in the ported routines, with how the game's divide-error
handler (149FC8) resumes after it: the handler skips 6, 3 or 2 bytes by
the ModRM byte (see harness/emu.py _divide_error); where that is not the
instruction's real length, a division by zero resumes mid-instruction.
Usage: divsites.py FALL.EXE [ADDR ...]  (default: every ported routine)"""
import bisect
import glob
import os
import re
import sys

root = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..')
sys.path.insert(0, os.path.join(root, 'harness'))
import capstone  # noqa: E402
import le  # noqa: E402

L = le.LE(sys.argv[1])
funcs = {}
for line in open(os.path.join(root, 're/decomp/functions.tsv')):
    a, n, _ = line.split('\t')
    funcs[int(a, 16)] = int(n)
if len(sys.argv) > 2:
    wanted = [int(a, 16) for a in sys.argv[2:]]
else:
    wanted = set()
    for p in glob.glob(os.path.join(root, 'src/**/*.rs'), recursive=True):
        for line in open(p):
            m = re.match(r'\s*///\s*([0-9A-F]{5,6})\b', line)
            if m and int(m.group(1), 16) in funcs:
                wanted.add(int(m.group(1), 16))
    for p in glob.glob(os.path.join(root, 'src/*_ported.txt')):
        for line in open(p):
            for h in re.findall(r'\b([0-9A-Fa-f]{5,6})\b', line.split('#')[0]):
                if int(h, 16) in funcs:
                    wanted.add(int(h, 16))
    wanted = sorted(wanted)
md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)


def handler_skip(modrm):
    if modrm in (0x35, 0x3D) or (0xB0 <= modrm <= 0xBF and modrm not in (0xB4, 0xBC)):
        return 6
    if 0x70 <= modrm <= 0x7F and modrm not in (0x74, 0x7C):
        return 3
    return 2


for f in wanted:
    o = [o for o in L.objs if o.base <= f < o.base + len(o.data)][0]
    code = bytes(o.data[f - o.base:f - o.base + funcs[f]])
    for i in md.disasm(code, f):
        if i.mnemonic in ('div', 'idiv'):
            b = i.bytes
            skip = handler_skip(b[1])
            ok = skip == i.size and b[0] in (0xF7,)
            note = 'ok' if ok else 'MISRESUME' if skip != i.size else '8-bit or prefixed'
            print('%x %x %-4s %-28s %s skip %d len %d %s' % (f, i.address, i.mnemonic, i.op_str, b.hex(),
                                                         skip, i.size, note))
