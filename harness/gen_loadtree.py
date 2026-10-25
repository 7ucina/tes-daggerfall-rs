"""SAVETREE.DAT round trip (tests/loadtree.rs): a random object world made
by the original's 8DCE3 on a booted session is saved by 7A638's tree part
(7A71E..7A87B, as gen_savetree), then read back by 7A983's tree section
(7AB25..7ACC1: header, area or camera, the area object deleted, the area
records, both trees through 79BE4/79A28/79D0D/7A02A, the links) - either
into the fresh session (every object made anew) or over the same world
(objects merged in place; some kind-22h ones with changed +1Bh made anew).

The links (641CD, 64337, 64467) and the save side's quest swizzle
(2BC80/2BCCF, over a quests' parent with no quest) run for real: a links
table over the world's objects, some in motion, is saved and read back.
Hooks: 20057, 876AD, C2FF5 recorded; 50069 recorded and ends the run
('exit').

Line: case seed mode | objects (root parent size kind f1b, ';') | globals
| calls | result, digests: copy buffer, DGROUP, arena | links: count,
each record's object (index or -1), the active list or -"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

COPYBUF, RECBUF, ARRAY = 0x320000, 0x329000, 0x32A000
QPARENT, WORK = 0x32C000, 0x330000
FRAME = 0x3D0000
DIR = FRAME - 0x440
KINDS = [0, 1, 2, 3, 4, 5, 6, 8, 9, 0xE, 0x10, 0x12, 0x14, 0x17, 0x18, 0x19, 0x1A, 0x20, 0x21, 0x22,
         0x22, 0x2A, 0x2C, 0x33, 0x34]

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
snap = dos.Snapshot(e, d)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
calls = []
for addr, tag, regs in ((0x20057, 'P', ('eax', 'edx')), (0x876ad, 'R', ('eax', 'edx', 'ebx', 'ecx')),
                        (0xc2ff5, 'C', ())):
    e.record(addr, tag, calls, regs=regs)
e.fatal_box('E', calls)


def run(start, end):
    e.set_reg('ebp', FRAME)
    e.set_reg('esp', FRAME - 0x500)
    e.exited = None
    e.uc.emu_start(start, end, count=50_000_000)
    if e.exited is not None:
        raise emu.GameExit(e.exited)
    if e.uc.reg_read(emu.UC_X86_REG_EIP) != end:
        raise emu.Hang('stopped')


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 300):
    snap.restore()
    calls.clear()
    seed = r.getrandbits(16)
    mode = r.choice(['fresh', 'over'])
    e.write(0x1903a4, b'save2\\\0')
    roots = [e.u32(0x195ac4), e.u32(0x1959a8)]
    # the area object [195AA4]: a kind-4 child of the world root
    area = e.call(0x8dce3, eax=roots[0], edx=0, ebx=0x20)
    e.w8(area, 4)
    e.write(area + 0x47, fill(seed * 1000 + 999, 0x20))
    e.w32(0x195aa4, area)
    objs, desc = [], []
    for i in range(r.randrange(0, 14)):
        root = r.randrange(2)
        mine = [j for j, o in enumerate(objs) if desc[j][0] == root]
        parent = r.choice([-1] + mine) if mine else -1
        kind = r.choice(KINDS)
        size = r.choice([0x10, 0x40, 0x1E0]) if kind not in (3, 0x12, 0x2C) else 0x240
        o = e.call(0x8dce3, eax=roots[root] if parent < 0 else objs[parent], edx=0, ebx=size)
        objs.append(o)
        e.write(o + 0x47, fill(seed * 1000 + i, size))
        f1b = r.choice([0, 0xF, 0x10, r.randrange(4), r.getrandbits(16)])
        e.w8(o, kind)
        e.w8(o + 0x26, 0)
        e.w16(o + 0x15, 0)
        e.w16(o + 0x1b, f1b)
        e.w32(o + 0x33, 0)
        if kind == 9:
            e.w32(o + 0x2f, 0)
        if kind in (3, 0x12, 0x2C):
            for s in range(0x1B):
                e.w32(o + 0x47 + 0x16f + 4 * s, 0)
            e.w32(o + 0xb7, 0)
        desc.append([root, parent, size, kind, f1b])
    g187, g1b, out, cnt = r.getrandbits(32), r.getrandbits(16), r.randrange(4), r.randrange(4)
    loc = r.choice([0xFFFF, r.randrange(0x10000)])
    e.w32(0x187b38, g187)
    e.w16(roots[0] + 0x1b, loc)
    e.w8(0x1789fa, out)
    e.write(RECBUF, bytes(0x40))
    e.w16(RECBUF + 0x29, cnt)
    e.w32(RECBUF + 0x2b, ARRAY)
    e.write(ARRAY, fill(seed * 1000 + 901, 0x1a * cnt))
    e.w32(0x195bdc, RECBUF)
    e.w32(0x195c44, COPYBUF)
    e.write(COPYBUF, bytes(0x400))
    e.write(QPARENT, bytes(0x100))
    e.w32(0x195a00, QPARENT)
    e.w32(0x147954, WORK)
    e.write(WORK, bytes(0x8000))
    world = [j for j in range(len(objs)) if desc[j][0] == 0]
    nl = r.choice([0, 0, 1, 3, 6])
    e.write(0x199d78, fill(seed * 1000 + 902, nl * 0x27))
    targets = [r.choice([-1] + world) for _ in range(nl)]
    for j, t in enumerate(targets):
        e.w32(0x199d78 + 0x27 * j + 0x23, 0 if t < 0 else objs[t])
    active = [r.randrange(nl) for _ in range(r.randrange(min(nl, 3) + 1))] if nl else []
    for j, a in enumerate(active):
        e.w32(0x1a3978 + 4 * j, 0x199d78 + 0x27 * a)
    e.w32(0x1a3a78, nl)
    e.w32(0x1a3a7c, len(active))
    links = '%x %s %s' % (nl, ','.join(map(str, targets)) or '-', ','.join(map(str, active)) or '-')
    e.w32(0x3e0000 - 0x18, 0)
    try:
        e.set_reg('ebp', 0x3e0000)
        e.set_reg('esp', 0x3dff00)
        e.uc.emu_start(0x7a71e, 0x7a87b, count=50_000_000)
    except Exception:
        pass
    saved = dict(d.files)
    calls.clear()
    if mode == 'fresh':
        snap.restore(case=False)
        d.files.update(saved)
        e.w32(0x195bdc, RECBUF)
        e.w32(0x195c44, COPYBUF)
        e.write(RECBUF, bytes(0x40))
        e.w16(RECBUF + 0x29, cnt)
        e.w32(RECBUF + 0x2b, ARRAY)
    else:
        # some kind-22h objects change their +1Bh low bits: made anew
        for i, o in enumerate(objs):
            e.w32(o + 0x33, 0x11111111)  # stale partner: the merge copies over it
            if desc[i][3] == 0x22 and r.random() < 0.5:
                e.w16(o + 0x1b, e.u16(o + 0x1b) ^ 1)
                desc[i].append('x')
    e.write(ARRAY, bytes(0x1a * 4))
    e.w8(0x196268, r.randrange(62))
    region = e.u8(0x196268)
    e.write(DIR, b'save2\\\0')
    try:
        run(0x7ab25, 0x7acc1)
        res = 'ok'
    except emu.GameExit:
        res = 'exit'  # the fatal error box 50069 ended the game
    except (emu.Fault, emu.Hang):
        res = 'fault'
    objtxt = ' ; '.join(' '.join('%x' % v if isinstance(v, int) and v >= 0 else str(v) for v in dd)
                        for dd in desc) or '-'
    print('%d %x %s | %s | %x %x %x %x %x %x | %s %s | %08x %08x %08x | %s' % (
        n, seed, mode, objtxt, g187, g1b, out, cnt, loc, region, res, ' ; '.join(calls) or '-',
        fnv(e.read(COPYBUF, 0x400)), fnv(e.read(0x170000, 0x44000)), fnv(e.read(0x1000000, d.arena - 0x1000000)),
        links))
