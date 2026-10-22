"""Magic items 60430, artifacts 6077F and books 5F75B (tests/magicitem.rs),
on one booted session with (dummy) disk tables, DGROUP restored per case.

The magic item table and the book list are filled at run time by the
game; here they are synthetic (fill() records with the fields set from
the case's choices, written into the line). Books name real files
(books\\bok000NN.txt). The spell-cost hook 3A0C0 and the error report
50069 are stubbed and recorded; everything else runs for real.

Line: case op item which seed | world | result | calls | digests of the
item, the globals and the read buffer; seed after; errno"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

PLAYER, DUNGEON, ITEM, TABLE, SBOOK, RBUF = 0x302000, 0x303000, 0x304000, 0x305000, 0x308000, 0x30C000
NAME, DIRS_AREA, FILES_AREA = 0x30E000, 0x30F000, 0x30F800
PSIZE, DSIZE, ISIZE, RSIZE = 0x200, 0x40, 0x80, 0x3E
DGROUP = (0x170000, 0x46000)
GLOBALS = [(0x190cf2, 1), (0x19626d, 2), (0x195f28, 2), (0x1962ab, 1), (0x188a40, 0x90), (0x1903a4, 0x40),
           (0x1a41f4, 0x60)]

calls, costs = [], []


def session():
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
    e.write(0x191834, b'd:\\dagger\\arena2\\\0')
    e.w32(0x1A49FC, DIRS_AREA)
    e.w32(0x1A49F8, DIRS_AREA)
    e.w32(0x1A49F4, FILES_AREA)
    e.w32(0x1A4A00, FILES_AREA)
    e.w32(0x1A4A08, 0)
    e.write(NAME, b'dummy\0')
    e.call(0x6D430, eax=NAME)

    def spell_cost(m):
        v = costs.pop(0) if costs else 0
        calls.append('S %x %x %x' % (m.reg('eax'), m.reg('edx'), v))
        m.set_reg('eax', v)
    e.stub(0x3a0c0, spell_cost)
    e.record(0x50069, 'E', calls, regs=('eax',))
    return e, e.read(*DGROUP)


e, snap = session()
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 3000
GROUPS = [0, 1, 2, 3, 6, 7, 8, 9, 0xA, 0xC, 0xD, 0xE, 0x10, 0x11, 0x14, 0x15, 0x1A, 0x1B]
for n in range(count):
    e.write(DGROUP[0], snap)
    world = []

    def put(a, w, v):
        (e.w8 if w == 1 else e.w16 if w == 2 else e.w32)(a, v)
        world.append('%x:%d:%x' % (a, w, v))
    player = fill(n * 5, PSIZE)
    e.write(PLAYER, player)
    e.write(DUNGEON, fill(n * 5 + 1, DSIZE))
    e.write(ITEM, fill(n * 5 + 2, ISIZE))
    e.write(SBOOK, fill(n * 5 + 3, 0x4000))
    e.write(RBUF, bytes(0x100))
    put(PLAYER + 0x40, 2, r.randrange(0x10000))
    put(PLAYER + 0x43, 1, r.randrange(10))
    put(PLAYER + 0x81, 1, r.choice([1, 5, 10, 15, 20, 30]))
    put(PLAYER + 0x1f2, 1, r.randrange(8))
    put(0x195be0, 4, PLAYER)
    put(0x195a9c, 4, DUNGEON)
    put(0x1789fa, 1, r.choice([0, 1, 2]))
    put(0x195b04, 4, SBOOK)
    put(0x195c44, 4, RBUF)
    # the magic item table: records from fill(), fields set here
    nrec = r.choice([1, 2, 5, 12, 30, r.randrange(1, 60)])
    put(0x195d40, 4, nrec)
    put(0x195d4c, 4, TABLE)
    for i in range(nrec):
        rec = TABLE + RSIZE * i
        e.write(rec, fill(n * 1000 + 50000 + i, RSIZE))
        art = r.random() < 0.4
        put(rec + 0x20, 1, r.randrange(1, 256) if art else 0)
        put(rec + 0x21, 1, r.choice(GROUPS) if art else r.choice([0, 0, 1, 1, 2]))
        put(rec + 0x22, 1, r.randrange(0, 4))
        npairs = r.randrange(0, 11)
        for j in range(npairs):
            put(rec + 0x23 + 2 * j, 1, r.choice([0, 1, 2, 3, 5, 8, 9, 0xC, 0xE, 0x10, 0x1C, r.randrange(0x1F)]))
            put(rec + 0x24 + 2 * j, 1, r.choice([0xFF, 0, 1, 2, r.randrange(0x30)]))
        if npairs < 10:
            put(rec + 0x23 + 2 * npairs, 1, 0xFF)
        put(rec + 0x3d, 1, r.choice([0, 0, r.randrange(1, 11)]))
    # the book list
    nb = r.choice([0, 1, 4, 20, r.randrange(1, 60)])
    put(0x195f22, 2, nb)
    for i in range(nb):
        put(0x18e044 + 4 * i, 2, r.choice([r.randrange(91), r.randrange(91), 999]))
        put(0x18e046 + 4 * i, 2, r.choice([0, 1, 5, 10, r.randrange(30)]))
    costs[:] = [r.choice([0, 5, 50, r.randrange(500)]) for _ in range(30)]
    op = r.choice(['magic', 'magic', 'artifact', 'artifact', 'book'])
    if op == 'book':
        which = r.choice([0, 1, 5, 10, 20, r.randrange(40)])
    else:
        which = r.choice([0xFFFFFFFF] * 3 + [0, 1, r.randrange(30)])
        if op == 'magic' and which != 0xFFFFFFFF:
            # past the table the category byte is whatever follows it, and
            # one above 2 leaves the group as stale stack (the port: None)
            have = sum(1 for i in range(nrec) if e.u8(TABLE + RSIZE * i + 0x20) == 0)
            which = which % have if have else 0xFFFFFFFF
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    e.w32(0x1ad404, 0)
    calls.clear()
    addr = {'magic': 0x60430, 'artifact': 0x6077f, 'book': 0x5f75b}[op]
    # with no ordinary record to pick, the dice's empty range divides by
    # zero (the divide-error handler makes it 0) and 60430 takes the record
    # just past the table, whose category byte is whatever follows it: one
    # above 2 leaves the group as stale stack, which the port cannot model
    stale = (op == 'magic' and which == 0xFFFFFFFF and not any(
        e.u8(TABLE + RSIZE * i + 0x20) == 0 for i in range(nrec)) and e.u8(TABLE + RSIZE * nrec + 0x21) > 2)
    try:
        e.call(addr, eax=ITEM, edx=which, budget=5_000_000)
        result = 'stale' if stale else 'ok'
    except (emu.Fault, emu.Hang):
        result = 'fault'
    g = b''.join(e.read(a, k) for a, k in GLOBALS)
    print('%d %s %x %x | %s | %s | %s | %08x %08x %08x %x %x' % (
        n, op, which, seed, ' '.join(world), result, ' ; '.join(calls) or '-',
        fnv(e.read(ITEM, ISIZE)), fnv(g), fnv(e.read(RBUF, 0x100)), e.u32(emu.RAND_SEED), e.u32(0x1ad404)))
    if result == 'fault':
        e, snap = session()
