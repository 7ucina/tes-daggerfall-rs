"""A whole save and load against the original (tests/saveload.rs): on a
booted session a world is built (a building holding the player's area and
its doors, the player with items, the quests' parent and quests, the
settings object, creatures with equipment and targets, spells, kind-22h
doubles, kind-34h groups, partners between the world and the quest maps,
random others), the SAVEVARS globals filled, files put under the hard-disk
root (the map save archive, RUMOR.DAT, BIO.DAT, automaps, dagger.grd) and
in the save slot; then 7A638 saves the game, and 7A983 loads it - into a
fresh session ('fresh': the snapshot restored, the files kept, a new area
object), over the saved world ('over'), or with SAVETREE.DAT gone
('gone'). Some saves carry a bad version (the load's error box) or a
region missing from the map save archive (the save's).

The running quests' blocks are small and well formed (items, people,
foes and a place naming quest-map objects, mostly of the quest's number)
and a links table names world objects, some links in motion: the quest
data swizzle (2BC80/2BCCF) and the links (641CD, 64337, 64467) run for
real.

Stubbed (recorded): 6A654 G, 12B136 I (sets [12AC00] on every third
call), 86D37 M, 20057 P, 876AD R, C2FF5 C, 78C79 O, 72AA0 W, 4F3F6 S,
28F56 U, 12A2D0 V, 12A274 T, 698AF D, 69D36 F, C010F X, 310E1 Q; 50069 E
(ends the run: 'exit').

The world is written as objects 'parent kind size pokes...' (parent: w,
q or an earlier object's index; data filled from fill(seed*1000+i)) and
pokes 'b|w|d|s<offset>=<value>' applied after all objects exist (value:
hex, @j[+off] an object's address, #j its id; s a string); globals the
same with absolute addresses. Files 'key:len:seed'; the map save archive
by its records' sizes.

Line: case seed mode slot records | objects | globals | files | maps | save result
calls | load result calls | digests: after the save (files, DGROUP, arena),
after the load (files, DGROUP, arena, copy buffer)"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from savevars import vars_table  # noqa: E402

COPYBUF, RECBUF, ARRAY = 0x320000, 0x329000, 0x32A000
LOCS, AUTOMAPBUF, PTRBUF, NAME = 0x330000, 0x334000, 0x338000, 0x33F000
WORKBUF = 0x600000
ARENA2 = 'DAGGER\\ARENA2\\'
FACTEXT = b'#1\r\n\t#2\r\n\t\t#3\r\n#4\r\n'
EXTRA_KINDS = [0, 1, 2, 5, 6, 8, 9, 0xE, 0x14, 0x19, 0x1A, 0x20, 0x21, 0x22, 0x24, 0x2A, 0x2D, 0x33]

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
e.write(0x1917e4, b'c:\\dagger\\arena2\\\0')
e.write(0x191834, b'd:\\dagger\\arena2\\\0')
e.w32(0x147954, WORKBUF)
e.write(0x1a5b88, b'MAPSAVE.SAV\0')
e.w32(0x195bdc, RECBUF)
e.w32(0x195c44, COPYBUF)
VARS = vars_table(e)
WORLD_KIND = e.u32(e.u32(0x195ac4) + 0x1f) & 0xffff0000
snap = dos.Snapshot(e, d)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
log = []
state = {'poll': 0}
e.fatal_box('E', log)
for addr, tag, regs in ((0x6a654, 'G', ('eax',)), (0x86d37, 'M', ('eax',)), (0x20057, 'P', ('eax', 'edx')),
                        (0x876ad, 'R', ('eax', 'edx', 'ebx', 'ecx')), (0xc2ff5, 'C', ()),
                        (0x78c79, 'O', ()), (0x72aa0, 'W', ()), (0x4f3f6, 'S', ()),
                        (0x28f56, 'U', ()), (0x12a2d0, 'V', ('eax', 'edx', 'ebx', 'ecx')),
                        (0x12a274, 'T', ('eax', 'edx')), (0x698af, 'D', ('eax',)), (0x69d36, 'F', ()),
                        (0xc010f, 'X', ('eax',)), (0x310e1, 'Q', ('eax', 'edx'))):
    e.record(addr, tag, log, regs=regs)


def poll(m):
    state['poll'] += 1
    m.w8(0x12ac00, 1 if state['poll'] % 3 == 1 else 0)
    log.append('I')


e.stub(0x12b136, poll)


def mapsave(sizes):
    """The map save archive: named records MAPSAVE.000.. of these sizes,
    their bytes from fill(7000+i)."""
    body = b''.join(fill(7000 + i, n) for i, n in enumerate(sizes))
    names = b''.join(('MAPSAVE.%03d' % i).encode().ljust(0xE, b'\0') + struct.pack('<I', n)
                     for i, n in enumerate(sizes))
    return struct.pack('<HH', len(sizes), 0x100) + body + names


def files_digest():
    return fnv('\n'.join('%s:%x:%08x' % (k, len(v), fnv(bytes(v))) for k, v in sorted(d.files.items())).encode())


def state_digest():
    return '%08x %08x %08x' % (files_digest(), fnv(e.read(0x170000, 0x44000)),
                               fnv(e.read(0x1000000, d.arena - 0x1000000)))


def build(seed):
    """A random world: object specs and global pokes."""
    objs, glob = [], []

    def new(parent, kind, size, *pokes):
        objs.append([parent, kind, size] + list(pokes))
        return len(objs) - 1

    def creature_pokes(items, target):
        p = ['d%x=0' % (0x1b6 + 4 * s) for s in range(0x1b)] + ['db7=0', 'w15=0', 'd33=0']
        for it in items:
            p.append('d%x=#%d' % (0x1b6 + 4 * r.randrange(0x1b), it))
        if target is not None:
            p.append('db7=@%d' % target)
        return p

    cnt = r.randrange(1, 5)
    rec = r.randrange(cnt)
    house = r.random() < 0.3
    b = new('w', 0x2b, 0x40, 'b26=1', 'w15=1', 'w1b=%x' % r.choice([rec, rec, 0xffff]), 'd33=0',
            'b47=%x' % r.randrange(4), 'd4c=%x' % (PTRBUF + 0x100 * r.randrange(4)))
    area = new(b, 4, 0x20, 'b26=0', 'd33=0', 'w15=0')
    glob.append('d195aa4=@%d' % area)
    for _ in range(r.randrange(4)):
        new(area, 8, 0x20, 'b26=%x' % r.randrange(2), 'w15=%x' % r.choice([0, 0x200, 0x800, 0xa00]), 'd33=0')
    p = new('w', 3, 0x240)
    items = [new(p, 2, 0x40, 'b26=0', 'w15=0', 'd33=0') for _ in range(r.randrange(4))]
    objs[p] += creature_pokes(items[:r.randrange(len(items) + 1)], None) + ['b26=0']
    glob += ['d195aa0=@%d' % p, 'd195be0=@%d+47' % p, 'd195bec=@%d+277' % p]
    q10 = new(p, 0x10, 0x20, 'b26=0', 'w15=0', 'd33=0')
    glob.append('d195a00=@%d' % q10)
    qns = []
    for _ in range(r.randrange(4)):
        qn = new(q10, 0xe, 0x100, 'b26=%x' % r.choice([0, 1, 2, 3, 0x81]), 'w15=0', 'd33=0')
        qns.append(qn)
        if r.random() < 0.4:
            objs[qn].append('s4d=S0000021')
    s17 = new(p, 0x17, 0x20, 'b26=0', 'w15=0', 'd33=0')
    glob.append('d195bf8=@%d+47' % s17)
    if house:
        glob.append('d%x=#%d' % (ARRAY + 0x1a * rec + 0x14, b))
        objs[p].append('d%x=#%d' % (0x47 + 0x74, b))
    world = [b, area, p] + items
    creatures = []
    # not saved (kind 5, +26h clear): a target or partner that won't load
    ghost = new('w', 5, 0x10, 'b26=0', 'w15=0', 'd33=0')
    for _ in range(r.randrange(3)):
        c = new('w', r.choice([0x12, 0x2c]), 0x240)
        tgt = r.choice([None, None, p] + items + ([ghost] if r.random() < 0.15 else []))
        objs[c] += creature_pokes(r.sample(items, min(len(items), r.randrange(3))), tgt) + \
            ['b26=%x' % r.randrange(2)]
        creatures.append(c)
        world.append(c)
    for _ in range(r.randrange(4)):
        host = r.choice([p] + creatures + [b])
        new(host, 9, 0x40, 'b26=0', 'd33=0', 'w15=%x' % r.choice([0, 0x2000]),
            'd2f=%s' % r.choice(['@%d' % p, '0'] + ['@%d' % c for c in creatures]))
    if r.random() < 0.5:
        holder = new('w', r.choice([0x2f, 0x26]), 0x20, 'b26=1', 'w15=0', 'd33=0')
        for _ in range(r.randrange(1, 3)):
            new(holder, 9, 0x40, 'b26=0', 'd33=0', 'w15=%x' % r.choice([0, 0x2000]),
                'd2f=%s' % r.choice(['@%d' % p, '0']))
    for c in creatures:
        if r.random() < 0.5:
            new('w', 0x22, 0x20, 'b26=0', 'd33=0', 'w15=0', 'w1b=f', 'd1f=#%d' % c)
    for _ in range(r.randrange(3)):
        g = new('w', 0x34, 0x20, 'b26=0', 'd33=0', 'w15=0', 'w1b=%x' % r.randrange(6))
        for _ in range(r.randrange(3)):
            new(g, 0x21, 0x20, 'b26=0', 'd33=0', 'w15=0', 'w19=1')
    if r.random() < 0.5:
        new('w', 0x38, 0x200, 'b26=1', 'd33=0', 'w15=0', 'w1b=%x' % r.randrange(6))
    quests = []
    for i in range(r.randrange(6)):
        mine = [j for j in quests]
        parent = r.choice(['q'] + mine)
        kind = r.choice([2, 5, 9, 0xe, 0x14, 0x22, 0x29, 0x2a])
        quests.append(new(parent, kind, 0x40, 'b26=%x' % r.randrange(2), 'd33=0', 'w15=0', 'w1b=%x' % r.randrange(0x20)))
        if kind == 9:
            objs[quests[-1]].append('d2f=0')
    for _ in range(r.randrange(8)):
        parent = r.choice(['w'] + world)
        kind = r.choice(EXTRA_KINDS)
        size = r.choice([0x10, 0x40, 0x1e0])
        o = new(parent, kind, size, 'b26=%x' % r.randrange(2), 'w15=%x' % r.choice([0, 0x200]), 'd33=0',
                'w1b=%x' % r.choice([0, 0xf, 0x10, r.getrandbits(16)]))
        if kind == 9:
            objs[o].append('d2f=0')
        world.append(o)
    # partners across the trees
    for _ in range(r.randrange(3)):
        if not quests:
            break
        a, qb = r.choice(world[3:] or world), r.choice(quests)
        if objs[a][1] in (3, 0x12, 0x2c, 4, 0x2b) or a == b:
            continue
        objs[a] += ['b26=1', 'd33=@%d' % qb]
        objs[qb] += ['b26=1', 'd33=@%d' % a]
    # quest-map objects tied by id to a world object of the same kind
    if quests and r.random() < 0.3:
        qb = r.choice(quests)
        objs[qb].append('d1f=#%d' % r.choice(world))
    if quests and r.random() < 0.1:
        objs[r.choice(quests)] += ['b26=1', 'd33=@%d' % ghost]
    if quests and r.random() < 0.3:
        # the world's id kind, no such object: 310E1
        objs[r.choice(quests)].append('d1f=%x' % (WORLD_KIND | 0xfff0))
    # the running quests' blocks (+47h): number 1; items at 40h (13h
    # bytes, object +0B), people at 70h (18h, +10, +03 not 0Ah), foes at
    # A0h (0Eh, +0A), a place at B0h (14h, +0C), no clocks or actions;
    # their objects quest-map ones, mostly of quest 1 (+26h)
    for qn in qns:
        b = lambda off: 0x47 + off
        ni, np_, nf, npl = (r.randrange(3), r.randrange(3), r.randrange(2), r.randrange(2)) if quests else (0,) * 4
        pk = ['w%x=1' % b(0), 'w%x=%x' % (b(0x10), ni), 'w%x=%x' % (b(0x16), npl), 'w%x=%x' % (b(0x18), np_),
              'w%x=0' % b(0x1c), 'w%x=%x' % (b(0x1e), nf), 'w%x=0' % b(0x20), 'w%x=40' % b(0x24),
              'w%x=b0' % b(0x2a), 'w%x=70' % b(0x2c), 'w%x=c8' % b(0x30), 'w%x=a0' % b(0x32),
              'w%x=c8' % b(0x34), 'd%x=0' % b(0x38)]

        def ref(at):
            if r.random() < 0.15:
                pk.append('d%x=0' % b(at))
                return
            j = r.choice(quests)
            pk.append('d%x=@%d' % (b(at), j))
            if r.random() < 0.9:
                objs[j].append('b26=1')
        for i in range(ni):
            ref(0x40 + 0x13 * i + 0xb)
        for i in range(np_):
            pk.append('b%x=0' % b(0x70 + 0x18 * i + 3))
            ref(0x70 + 0x18 * i + 0x10)
        for i in range(nf):
            ref(0xa0 + 0xa)
        for i in range(npl):
            ref(0xb0 + 0xc)
        objs[qn] += pk
    # the links: objects of the world, some in motion
    nl = r.choice([0, 0, 1, 3, 5])
    for j in range(nl):
        rec_ = 0x199d78 + 0x27 * j
        glob.append('d%x=%s' % (rec_ + 0x23, r.choice(['0'] + ['@%d' % w for w in world])))
        glob.append('b%x=%x' % (rec_ + 3, r.choice([0x6c, 0x64, 0])))
    na = r.randrange(min(nl, 3) + 1) if nl else 0
    for j in range(na):
        glob.append('d%x=%x' % (0x1a3978 + 4 * j, 0x199d78 + 0x27 * r.randrange(nl)))
    glob += ['d1a3a78=%x' % nl, 'd1a3a7c=%x' % na]
    return objs, glob, cnt, rec


def addr_of(addrs, tok):
    if tok[0] == '@':
        j, _, off = tok[1:].partition('+')
        return addrs[int(j)] + int(off or '0', 16)
    if tok[0] == '#':
        return e.u32(addrs[int(tok[1:])] + 0x1f)
    return int(tok, 16)


def poke(base, tok, addrs):
    k, v = tok.split('=', 1)
    at = base + int(k[1:], 16)
    if k[0] == 's':
        e.write(at, v.encode() + b'\0')
        return
    v = addr_of(addrs, v)
    {'b': e.w8, 'w': e.w16, 'd': e.w32}[k[0]](at, v & {'b': 0xff, 'w': 0xffff, 'd': 0xffffffff}[k[0]])


def run(addr, eax, edx=0):
    log.clear()
    try:
        ret = e.call(addr, eax=eax, edx=edx)
        res = '%x' % ret
    except emu.GameExit:
        res = 'exit'
    except (emu.Fault, emu.Hang):
        res = 'fault'
    return res, ' ; '.join(log) or '-'


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 200):
    snap.restore()
    state['poll'] = 0
    seed = r.getrandbits(16)
    slot = r.randrange(6)
    mode = r.choice(['fresh', 'fresh', 'over', 'over', 'gone'])
    objs, glob, cnt, rec = build(seed)
    roots = {'w': e.u32(0x195ac4), 'q': e.u32(0x1959a8)}
    addrs = []
    for i, o in enumerate(objs):
        parent = roots[o[0]] if isinstance(o[0], str) else addrs[o[0]]
        a = e.call(0x8dce3, eax=parent, edx=0, ebx=o[2])
        e.write(a + 0x47, fill(seed * 1000 + i, o[2]))
        e.w8(a, o[1])
        addrs.append(a)
    for i, (at, k) in enumerate(VARS):
        e.write(at, fill(seed * 100 + i, k))
    region = r.choice([0, 1, 2, 3, 0, 1, 2, 3, 4])
    version = r.choice([0x126] * 8 + [0x125, 0x127, 0x200])
    outdoors = r.randrange(4)
    glob += ['b196268=%x' % region, 'd187b38=%x' % version, 'b1789fa=%x' % outdoors,
             'b196280=%x' % r.randrange(2), 'b195a15=%x' % r.choice([0x81, 1, 2, 0x40]), 'b195303=%x' % r.randrange(2), 'b19530d=%x' % r.randrange(2),
             'd195bf4=%x' % r.getrandbits(24), 'd196710=0', 'd19672c=0',
             'd196a28=%x' % r.randrange(0x20), 'd196a9c=%x' % LOCS,
             'd196da0=%x' % r.choice([0, AUTOMAPBUF]),
             'w%x=%x' % (roots['w'] + 0x1b, r.choice([0xffff, r.getrandbits(16)])),
             'w%x=%x' % (ARRAY + 0x1a * rec + 0x12, r.choice([0x6c, 0x2a, 0x29, 0x28, 1])),
             'b%x=%x' % (ARRAY + 0x1a * rec + 0x18, r.randrange(0x16))]
    e.write(RECBUF, bytes(0x40))
    e.w16(RECBUF + 0x29, cnt)
    e.w32(RECBUF + 0x2b, ARRAY)
    e.write(ARRAY, fill(seed * 1000 + 901, 0x1a * cnt))
    e.write(LOCS, fill(seed * 1000 + 902, 0x11 * 0x20))
    e.write(AUTOMAPBUF, fill(seed * 1000 + 903, 0x2800))
    e.write(PTRBUF, bytes(0x400))
    e.write(COPYBUF, bytes(0x4000))
    e.write(NAME, fill(seed * 1000 + 904, 0x20))
    e.write(WORKBUF, fill(seed * 1000 + 905, 0x1a000))
    for i, o in enumerate(objs):
        for tok in o[3:]:
            poke(addrs[i], tok, addrs)
    for tok in glob:
        poke(0, tok, addrs)
    # files
    flist = ['%sFACTION.TXT:%x:0' % (ARENA2, len(FACTEXT))]
    for name in ('RUMOR.DAT', 'BIO.DAT'):
        if r.random() < 0.6:
            flist.append('%s%s:%x:%x' % (ARENA2, name, r.choice([0, 0x10, 0x19000, 0x19010]), r.getrandbits(16)))
    for name in ('AT00001.AMF', 'XY.ATF', 'DAGGER.GRD'):
        if r.random() < 0.4:
            flist.append('%s%s:%x:%x' % (ARENA2, name, r.randrange(1, 0x40), r.getrandbits(16)))
    if r.random() < 0.5:
        flist.append('DAGGER\\SAVE%d\\OLD.DAT:10:%x' % (slot, r.getrandbits(16)))
    for f in flist:
        k, ln, s = f.split(':')
        d.files[k] = bytearray(FACTEXT if k.endswith('FACTION.TXT') else fill(int(s, 16), int(ln, 16)))
    sizes = [r.choice([0x10, 0x20, 0x40]) for _ in range(4)]
    d.files[ARENA2 + 'MAPSAVE.SAV'] = bytearray(mapsave(sizes))
    save_res, save_calls = run(0x7a638, slot, NAME)
    saved = state_digest()
    load_res, load_calls = '-', '-'
    if save_res == '0' and version == 0x125:
        # a save of version 125h lacks the last three globals (the reader
        # skips them; left in, the factions read misaligned and the
        # original runs on past any budget)
        key = 'DAGGER\\SAVE%d\\SAVEVARS.DAT' % slot
        cut = sum(k for _, k in VARS[:-3])
        del d.files[key][cut:cut + sum(k for _, k in VARS[-3:])]
    if save_res == '0':
        if mode == 'fresh':
            files, deleted = dict(d.files), set(d.deleted)
            snap.restore()
            d.files.update(files)
            d.deleted |= deleted
            area = e.call(0x8dce3, eax=e.u32(0x195ac4), edx=0, ebx=0x20)
            e.w8(area, 4)
            e.write(area + 0x47, fill(seed * 1000 + 999, 0x20))
            e.w32(0x195aa4, area)
        elif mode == 'gone':
            del d.files['DAGGER\\SAVE%d\\SAVETREE.DAT' % slot]
        state['poll'] = 0
        load_res, load_calls = run(0x7a983, slot)
    loaded = state_digest() + ' %08x' % fnv(e.read(COPYBUF, 0x4000))
    otxt = ' ; '.join(' '.join(str(x) if not isinstance(x, int) else '%x' % x for x in o) for o in objs)
    print('%d %x %s %d %x | %s | %s | %s | %s | %s %s | %s %s | %s | %s' % (
        n, seed, mode, slot, cnt, otxt, ' '.join(glob), ' '.join(flist), ' '.join('%x' % s for s in sizes),
        save_res, save_calls, load_res, load_calls, saved, loaded))
