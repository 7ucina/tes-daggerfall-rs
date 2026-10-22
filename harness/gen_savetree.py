"""SAVETREE.DAT (tests/savetree.rs): 7A638's tree file (its lines 22Eh on:
header, the world tree through 79CB9/79E6E/79C75, the quest-map tree
through 8E357 with 79A6E, the 7A325 id conversion) on random object
worlds made by the original's 8DCE3 on one booted session (DGROUP and
the heap arena restored per case).

Hooks: 641CD (linked?) answers from the line, 2BC80/2BCCF/64337/50069
recorded.

Line: case seed | objects (root parent size kind f26 f15 f19 f1b partner
caster slots target, ';') | globals | linked answers | calls | files |
digests: copy buffer, DGROUP, arena"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
from fill import fill, fnv  # noqa: E402

COPYBUF, HEADBUF, RECBUF, ARRAY = 0x320000, 0x328000, 0x329000, 0x32A000
KINDS = list(range(0, 0x37))

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
SNAP_TOP = d.arena
SNAP = [(0x170000, e.read(0x170000, 0x46000)), (0x1000000, e.read(0x1000000, SNAP_TOP - 0x1000000))]
devices = {h: d.handles[h] for h in range(5)}
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)

calls, answers = [], []


def linked(m):
    v = answers.pop(0) if answers else 0
    calls.append('L %x %x' % (m.reg('eax'), v))
    m.set_reg('eax', v)


e.stub(0x641cd, linked)
e.record(0x2bc80, 'B', calls, regs=('eax',))
e.record(0x2bccf, 'A', calls, regs=('eax',))
e.record(0x64337, 'K', calls, regs=('eax',))
e.fatal_box('E', calls)

for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 300):
    for a, b in SNAP:
        e.write(a, b)
    if d.arena > SNAP_TOP:
        e.write(SNAP_TOP, bytes(d.arena - SNAP_TOP))
    d.arena = SNAP_TOP
    d.files.clear()
    d.handles.clear()
    d.handles.update(devices)
    calls.clear()
    seed = r.getrandbits(16)
    e.write(0x1903a4, b'save2\\\0')
    roots = [e.u32(0x195ac4), e.u32(0x1959a8)]
    objs, desc = [], []
    for i in range(r.randrange(0, 16)):
        root = r.randrange(2)
        mine = [j for j, o in enumerate(objs) if desc[j][0] == root]
        parent = r.choice([-1] + mine) if mine else -1
        kind = r.choice(KINDS + [3, 0x12, 0x2C, 9, 9, 2, 0x21, 0x22])
        size = r.choice([0x10, 0x40, 0x1E0, 0x240]) if kind in (3, 0x12, 0x2C) else r.choice([0, 0x10, 0x40, 0x1E0])
        if kind in (3, 0x12, 0x2C):
            size = max(size, 0x1E0)  # room for the 27 slots at block +16Fh
        o = e.call(0x8dce3, eax=roots[root] if parent < 0 else objs[parent], edx=0, ebx=size)
        objs.append(o)
        e.write(o + 0x47, fill(seed * 1000 + i, size))
        desc.append([root, parent, size, kind])
    for i, o in enumerate(objs):
        kind = desc[i][3]
        others = [-1] + list(range(len(objs)))
        f26 = r.choice([0, 0, 1])
        f15 = r.choice([0, 0x200, r.getrandbits(16)])
        f19 = r.choice([0, 0, 1])
        f1b = r.choice([0, 0xF, 0x10, 0x2F, r.getrandbits(16)])
        partner = r.choice(others)
        caster = r.choice(others[1:]) if kind == 9 and objs else -1
        slots = [r.choice(others) if r.random() < 0.2 else -1 for _ in range(0x1B)] if kind in (3, 0x12, 0x2C) else []
        target = r.choice(others) if kind in (3, 0x12, 0x2C) else -1
        ptr = lambda j: 0 if j < 0 else objs[j]
        e.w8(o, kind)
        e.w8(o + 0x26, f26)
        e.w16(o + 0x15, f15)
        e.w16(o + 0x19, f19)
        e.w16(o + 0x1b, f1b)
        e.w32(o + 0x33, ptr(partner))
        if kind == 9:
            e.w32(o + 0x2f, ptr(caster))
        for s, j in enumerate(slots):
            e.w32(o + 0x47 + 0x16f + 4 * s, ptr(j))
        if kind in (3, 0x12, 0x2C):
            e.w32(o + 0xb7, ptr(target))
        desc[i] += [f26, f15, f19, f1b, partner, caster, ','.join(map(str, slots)) or '-', target]
    g187, g1b, out, cnt, x = r.getrandbits(32), r.getrandbits(16), r.randrange(256), r.randrange(4), r.getrandbits(32)
    e.w32(0x187b38, g187)
    e.write(HEADBUF, fill(seed * 1000 + 900, 0x20))
    e.w32(0x195aa4, HEADBUF)
    e.w16(roots[0] + 0x1b, g1b)
    e.w8(0x1789fa, out)
    e.write(RECBUF, bytes(0x40))
    e.w16(RECBUF + 0x29, cnt)
    e.w32(RECBUF + 0x2b, ARRAY)
    e.write(ARRAY, fill(seed * 1000 + 901, 0x1a * cnt))
    e.w32(0x195bdc, RECBUF)
    e.w32(0x195a00, x)
    e.w32(0x195c44, COPYBUF)
    e.write(COPYBUF, bytes(0x400))
    answers[:] = [r.choice([0, 0, 1]) for _ in range(40)]
    ans = ''.join(map(str, answers))
    # the tree part of 7A638, from its call-site note to the close
    # (7A71E..7A87B), which uses only its frame's ebp-18h: run it in a
    # frame of its own
    e.w32(0x3e0000 - 0x18, 0)
    try:
        e.set_reg('ebp', 0x3e0000)
        e.set_reg('esp', 0x3dff00)
        e.exited = None
        e.uc.emu_start(0x7a71e, 0x7a87b, count=50_000_000)
        res = 'exit' if e.exited is not None else 'ok'
    except Exception as x_:  # noqa: F841
        res = 'fault'
    files = ' '.join('%s:%x:%08x' % (k, len(v), fnv(v)) for k, v in sorted(d.files.items())) or '-'
    objtxt = ' ; '.join(' '.join(str(v) if isinstance(v, int) and v < 0 else ('%x' % v if isinstance(v, int) else v)
                                 for v in dd) for dd in desc) or '-'
    print('%d %x | %s | %x %x %x %x %x | %s | %s %s | %s | %08x %08x %08x' % (
        n, seed, objtxt, g187, g1b, out, cnt, x, ans, res, ' ; '.join(calls) or '-', files,
        fnv(e.read(COPYBUF, 0x400)), fnv(e.read(0x170000, 0x44000)), fnv(e.read(0x1000000, d.arena - 0x1000000))))
