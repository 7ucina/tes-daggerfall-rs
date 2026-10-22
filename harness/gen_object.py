"""object.c / jmem.c on a booted machine after the object system's own
start-up 8D8CC (tests/object.rs): random sessions of object operations -
creation, links, deletion, traversals with a recording callback, searches,
ids - kept acyclic by checking ancestry in memory.

Line: session | ops (NAME args=result[/visits]) | digests of the heap arena
and of the object globals, arena top."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

CB = 0x3E8000  # the traversal callback (a stub)
GLOBALS = [(0x195ac4, 4), (0x1959a8, 4), (0x195bdc, 4), (0x195af4, 4), (0x199770, 4), (0x187fdc, 4),
           (0x1a9b00, 0x50), (0x188a40, 0x90), (0x195e18, 0x10)]
TRAV = {'post': 0x8e3f7, 'post2': 0x8e3a7, 'pre': 0x8e357, 'post4': 0x8e447, 'preopen': 0x8e4a8,
        'preuntil': 0x8e509, 'search': 0x8e55f, 'searchopen': 0x8e5c4}

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
visits, rule = [], [0, 0]


def callback(m):
    o = m.reg('eax')
    visits.append(o)
    # answer nonzero for objects of the chosen kind (rule[0] = -1: never)
    m.set_reg('eax', 1 if rule[0] >= 0 and m.u8(o) == rule[0] else 0)


def links(e, o):
    return [e.u32(o + k) for k in (0x37, 0x3b, 0x3f, 0x43)]


def ancestors(e, o):
    out, seen = set(), 0
    while o and o < emu.MEM_TOP - 0x50 and seen < 1000:
        out.add(o)
        o = e.u32(o + 0x43)
        seen += 1
    return out


def subtree(e, o, acc):
    c = e.u32(o + 0x3f)
    while c and c < emu.MEM_TOP - 0x50 and c not in acc:
        acc.add(c)
        subtree(e, c, acc)
        c = e.u32(c + 0x37)
    return acc


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 200):
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    e.stub(CB, callback)
    e.call(0x8d8cc)
    world, maps = e.u32(0x195ac4), e.u32(0x1959a8)
    live = [world, maps]
    ops = []
    for _ in range(r.randrange(10, 70)):
        k = r.choice(['new', 'child', 'child', 'child', 'make', 'clone', 'unlink', 'detach', 'insert',
                      'add', 'move', 'delete', 'delone', 'deltree', 'delkids', 'trav', 'trav', 'find',
                      'newid', 'kind', 'count', 'item', 'poke', 'size'])
        pick = lambda: r.choice(live)  # noqa: E731
        size = r.choice([0, 1, 2, 7, 0x10, 0x2f, 0x40, r.randrange(0x200)])
        res, extra = None, ''
        if k == 'new':
            after = r.choice([0, 0, pick()])
            tpl = r.choice([0, 0, pick()])
            if tpl:
                size = min(size, e.u32(tpl - 6) - 0x47) if e.u32(tpl - 6) >= 0x47 else 0
            if after and e.u32(after + 0x37) == after:
                after = 0
            res = e.call(0x8db21, eax=after, edx=tpl, ebx=size)
            args = (after, tpl, size)
        elif k == 'child':
            p = pick()
            tpl = r.choice([0, 0, 0, pick()])
            if tpl:
                size = max(0, e.u32(tpl - 6) - 0x47)
            res = e.call(0x8dce3, eax=p, edx=tpl, ebx=size)
            args = (p, tpl, size)
        elif k == 'make':
            p = r.choice([0, pick(), pick()])
            kind, w1b, w13 = r.randrange(256), r.getrandbits(16), r.getrandbits(16)
            res = e.call(0x8e828, eax=p, edx=kind, ebx=size, ecx=w1b, stack=[w13])
            args = (p, kind, size, w1b, w13)
        elif k == 'clone':
            p = r.choice([o for o in live if e.u32(o + 0x43)] or [0])
            if not p:
                continue
            res = e.call(0x8dc58, eax=p)
            args = (p,)
        elif k in ('unlink', 'detach'):
            p = r.choice([o for o in live if o not in (world, maps)] or [0])
            if not p:
                continue
            res = e.call(0x8e005 if k == 'unlink' else 0x8dadd, eax=p)
            args = (p,)
        elif k in ('insert', 'add', 'move'):
            a, b = pick(), r.choice([o for o in live if o not in (world, maps)] or [0])
            if not b or a == b or b in ancestors(e, a) or (k != 'move' and any(links(e, b)[i] for i in (0, 1, 3))):
                continue
            if k == 'insert' and a in (world, maps):
                continue
            addr = {'insert': 0x8e09a, 'add': 0x8e0f5, 'move': 0x8dd46}[k]
            res = e.call(addr, eax=a, edx=b)
            args = (a, b)
        elif k in ('delete', 'delone', 'deltree', 'delkids'):
            p = r.choice([o for o in live if o not in (world, maps)] or [0])
            if not p:
                continue
            gone = {p} | (subtree(e, p, set()) if k in ('deltree',) else set())
            if k == 'delkids':
                gone = subtree(e, p, set())
            if k in ('delete', 'delone'):
                gone = {p}
            addr = {'delete': 0x8d9db, 'delone': 0x8da4d, 'deltree': 0x8da91, 'delkids': 0x8da1c}[k]
            res = e.call(addr, eax=p)
            args = (p,)
            # deleting alone leaves the children pointing at freed memory:
            # whatever hangs below a deleted object leaves play too
            orphans = set()
            for o in live:
                if o in gone:
                    continue
                if ancestors(e, o) & gone:
                    orphans.add(o)
            live = [o for o in live if o not in gone and o not in orphans]
        elif k == 'trav':
            name = r.choice(list(TRAV))
            rule[0] = r.choice([-1, -1, r.randrange(4)])
            visits.clear()
            root = r.choice([world, world, maps, pick()])
            res = e.call(TRAV[name], eax=root, edx=CB)
            args = (root, rule[0] & 0xFFFFFFFF)
            k = name
            extra = '/' + ','.join('%x' % v for v in visits)
        elif k == 'find':
            root = r.choice([0, 0, world, maps, pick()])
            ident = r.choice([e.u32(pick() + 0x1f), r.getrandbits(32), 0x10000 + r.randrange(10000, 10050)])
            res = e.call(0x8e925, eax=root, edx=ident)
            args = (root, ident)
        elif k == 'newid':
            if r.random() < 0.2:
                e.w32(0x187fdc, r.choice([62998, 62999, 63000, 9999, 10000]))
                ops.append('w 187fdc %x' % e.u32(0x187fdc))
            kind = r.randrange(4)
            res = e.call(0x8eb88, eax=kind)
            args = (kind,)
        elif k == 'kind':
            root, kind = pick(), r.choice([0, 1, 2, 0xb, 0x27, r.randrange(256)])
            res = e.call(0x8e767, eax=root, edx=kind)
            args = (root, kind)
        elif k == 'count':
            root, kind = pick(), r.choice([0, 1, 2, 0xb, 0x27, r.randrange(256)])
            res = e.call(0x8e7e0, eax=root, edx=kind)
            args = (root, kind)
        elif k == 'item':
            root = pick()
            a, b = r.choice([0, 1, 0x8001, r.getrandbits(16)]), r.choice([0, 1, 0x8001, 0xFFFF, r.getrandbits(16)])
            big = [o for o in live if e.u32(o - 6) >= 0x6b and e.u8(o) == 2]
            if big and r.random() < 0.6:  # an item's own words, from it
                o = r.choice(big)
                root, a, b = o, e.u16(o + 0x67), e.u16(o + 0x69)
            res = e.call(0x8e6c5, eax=root, edx=a, ebx=b)
            args = (root, a, b)
        elif k == 'poke':
            o = pick()
            what = r.choice(['kind', 'flags', 'item'])
            if what == 'kind':
                v = r.choice([0, 1, 2, 2, 2, 4, 0xb, r.randrange(256)])
                e.w8(o, v)
                ops.append('b %x %x' % (o, v))
            elif what == 'flags':
                v = r.getrandbits(16)
                e.w16(o + 0x15, v)
                ops.append('h %x %x' % (o + 0x15, v))
            elif e.u32(o - 6) >= 0x6b:
                for off in (0x67, 0x69):
                    v = r.choice([0, 1, 0x8001, r.getrandbits(16)])
                    e.w16(o + off, v)
                    ops.append('h %x %x' % (o + off, v))
            continue
        else:  # size
            o = pick()
            res = e.call(0x6a0a4, eax=o)
            args = (o,)
        ops.append('%s %s=%x%s' % (k, ' '.join('%x' % a for a in args), res, extra))
        if k in ('new', 'child', 'make', 'clone') and res:
            live.append(res)
    top = d.arena
    g = b''.join(e.read(a, n_) for a, n_ in GLOBALS)
    print(n, '|', ' ; '.join(ops), '| %08x %08x %x' % (fnv(e.read(0x1000000, top - 0x1000000)), fnv(g), top))
