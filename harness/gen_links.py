"""links.c's saving side (tests/links.rs): 641CD (is an object linked?),
64337 (the links written to a file) and 64467 (read back), on one booted
session with the object system started (8D8CC), a snapshot restored per
case.

Each case makes objects under the world root (8DCE3) and a links table
(records from fill(), the object +23h one of the objects, 0, or an
object under the quest maps; the sound +03 sometimes 6Ch) with an active
list of record pointers (its count sometimes negative); asks 641CD about
some objects; writes the links to LINKS.DAT (open/64337/close); then
optionally deletes an object (8DA91) or the whole table (filled from
fill()), and reads the file back (open/64467/close).

Line: case seed | objects | links: count active-count | ops (pokes
'ADDR=VALUE' dwords, values @j an object's address) | linked answers |
del j or - | digests: the file, the work buffer, the links area after
saving, the links area after loading, the arena"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
from fill import fill, fnv  # noqa: E402

LINKS, COUNT, ACTIVE, ACOUNT = 0x199d78, 0x1a3a78, 0x1a3978, 0x1a3a7c
AREA = (LINKS, ACOUNT + 4 - LINKS)
WORK, NAME = 0x320000, 0x33f000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
e.w32(0x147954, WORK)
snap = dos.Snapshot(e, d)
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)


def call_file(mode, routine):
    e.write(NAME, b'LINKS.DAT\0')
    fd = e.call(0x9dc59, stack=[NAME, mode, 0x180])
    e.call(routine, eax=fd)
    e.call(0xa3917, eax=fd)


for n in range(int(sys.argv[4]) if len(sys.argv) > 4 else 400):
    snap.restore()
    e.write(WORK, bytes(0x10000))
    seed = r.getrandbits(16)
    world, maps = e.u32(0x195ac4), e.u32(0x1959a8)
    objs = []
    for i in range(r.randrange(1, 8)):
        parent = r.choice(['w', 'w', 'w', 'q'] + list(range(len(objs))))
        p = world if parent == 'w' else maps if parent == 'q' else objs[parent][1]
        a = e.call(0x8dce3, eax=p, edx=0, ebx=0x20)
        e.write(a + 0x47, fill(seed * 100 + i, 0x20))
        objs.append((parent, a))
    cnt = r.choice([0, 1, 2, 3, 5, 9, 20, 0x80])
    ops = []
    e.write(LINKS, fill(seed * 100 + 99, cnt * 0x27))
    for j in range(cnt):
        rec = LINKS + 0x27 * j
        ops.append('%x=%s' % (rec + 0x23, r.choice(['0'] + ['@%d' % i for i in range(len(objs))] * 2)))
        if r.random() < 0.3:
            e.w8(rec + 3, 0x6c)
            ops.append('b%x=6c' % (rec + 3))
    act = r.choice([0, 0, 1, 2, 5, -1, -7]) if cnt else r.choice([0, -1])
    act = min(act, cnt)
    for j in range(max(act, 0)):
        k = r.randrange(cnt)
        ops.append('%x=%x' % (ACTIVE + 4 * j, (LINKS + 0x27 * k + r.choice([0, 0, 0, 1, 0x26, -0x27 * 3])) & 0xffffffff))
    ops += ['%x=%x' % (COUNT, cnt), '%x=%x' % (ACOUNT, act & 0xffffffff)]
    for op in ops:
        k, v = op.split('=')
        v = objs[int(v[1:])][1] if v[0] == '@' else int(v, 16)
        if k[0] == 'b':
            e.w8(int(k[1:], 16), v)
        else:
            e.w32(int(k, 16), v)
    asks = [r.choice([o[1] for o in objs] + [0, 0x1234]) for _ in range(3)]
    answers = ['%x' % e.call(0x641cd, eax=a) for a in asks]
    call_file(0x222, 0x64337)
    saved = '%08x %08x %08x' % (fnv(bytes(d.files.get('DAGGER\\LINKS.DAT', b''))), fnv(e.read(WORK, 0x10000)),
                                fnv(e.read(*AREA)))
    dl = '-'
    k = r.random()
    if k < 0.3 and objs:
        j = r.randrange(len(objs))
        e.call(0x8da91, eax=objs[j][1])
        dl = '%d' % j
    elif k < 0.6:
        e.write(LINKS, fill(seed * 100 + 98, 0x400))
        e.write(ACTIVE, fill(seed * 100 + 97, 0x100))
        dl = 'fill'
    call_file(0x200, 0x64467)
    print('%d %x | %s | %x %x | %s | %s | %s | %s %08x %08x %08x' % (
        n, seed, ' '.join('%s' % p for p, _ in objs), cnt, act & 0xffffffff, ' '.join(ops), ' '.join(
            '%x:%s' % (a, v) for a, v in zip(asks, answers)), dl, saved, fnv(e.read(*AREA)), fnv(e.read(0x170000, 0x44000)),
        fnv(e.read(0x1000000, d.arena - 0x1000000))))
