"""inven.c: giving an item to the player 97101 and an item breaking 96F95,
on booted object sessions (tests/giveitem.rs).

Each case restores one booted session with the object system started,
builds with the original's 8DCE3 a player, four inventory containers
(1959D8 + 4k) and items (group, kind, enchantments, a plain name, perhaps
a partner, perhaps equipped), then gives or breaks one item. Stubbed and
recorded: the message line 7CBA1, the soul's creature 63495 (hands out
SOUL), the weapon pictures 728D2, the screen refresh 4F3F6, and the
effect ending 8A4E4 / numbered message 3F09F the equipped-effects undo
(96B77) reaches.

Line: case seed | items (parent group kind ench name partner slots condition ; ...)
| spells (id:slot) | op index | calls | digests: player block, DGROUP below the stack, the
heap arena, SOUL"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

PLAYER_SIZE = 0x200
ITEM_SIZE = 0x6B
SOUL = 0x330000
DG = (0x170000, 0x1B4000 - 0x170000)

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
snap = dos.Snapshot(e, d)
calls = []
e.record(0x7cba1, 'S', calls, regs=('eax',))
e.record(0x63495, 'C', calls, regs=('eax',), ret=lambda: SOUL)
e.record(0x728d2, 'W', calls, regs=())
e.record(0x4f3f6, 'R', calls, regs=())
e.record(0x8a4e4, 'X', calls, regs=('eax',))
e.record(0x3f09f, 'M', calls, regs=('eax', 'edx'))

for n in range(count):
    snap.restore()
    e.write(SOUL, bytes(0x300))
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=PLAYER_SIZE)
    conts = [e.call(0x8dce3, eax=world, edx=0, ebx=0x10) for _ in range(4)]
    for k, c in enumerate(conts):
        e.w32(0x1959d8 + 4 * k, c)
    e.w32(0x195aa0, player)
    e.w32(0x195be0, player + 0x47)
    owners = [world, player] + conts
    items, objs = [], []
    for _ in range(r.randrange(1, 7)):
        pi = r.randrange(len(owners) + len(objs))
        parent = (owners + objs)[pi]
        group = r.choice([r.randrange(29), 0x1B, 0x1B, 2, 3, 4, 0x1C])
        kind = r.choice([0, 0, 1, 2, r.randrange(0x30)])
        ench = []
        if r.random() < 0.5:
            ench = [(r.choice([0xF, 0xF, 1, 1, 0xA, 0x17, 3, 5, 9, r.randrange(0x20)]), r.randrange(0, 0x30))
                    for _ in range(r.randrange(1, 11))]
        name = ''.join(r.choice('abcdefgh XYZ') for _ in range(r.randrange(1, 20)))
        o = e.call(0x8dce3, eax=parent, edx=0, ebx=ITEM_SIZE)
        e.w8(o, 2)
        b = o + 0x47
        e.write(b, name.encode() + b'\0')
        e.w16(b + 0x20, group)
        e.w16(b + 0x22, kind)
        cond = r.randrange(0x10000)
        e.w16(b + 0x2C, cond)
        for i in range(10):
            t, p = ench[i] if i < len(ench) else (0xFFFF, 0)
            e.w16(b + 0x43 + 4 * i, t)
            e.w16(b + 0x45 + 4 * i, p)
        items.append([pi, group, kind, ench, name, -1, [], cond])
        objs.append(o)
    for i, o in enumerate(objs):  # partners, both ways
        if r.random() < 0.25 and len(objs) > 1:
            j = r.randrange(len(objs))
            if j != i:
                e.w32(o + 0x33, objs[j])
                e.w32(objs[j] + 0x33, o)
                items[i][5], items[j][5] = j, i
    pb = player + 0x47
    for s in range(27):
        if r.random() < 0.12:
            i = r.randrange(len(objs))
            e.w32(pb + 0x16F + 4 * s, objs[i])
            items[i][6].append(s)
    # active cast-when-held spells for some equipped type-1 enchantments
    # (what 96B77 finds and ends): kind 9 under the player, id byte +90,
    # caster kind (slot + C8h) +8F
    spells = []
    for i, it in enumerate(items):
        for ei, (t, prm) in enumerate(it[3]):
            if t == 1 and it[6] and r.random() < 0.7:
                sl = r.choice(it[6])
                so = e.call(0x8dce3, eax=player, edx=0, ebx=0x60)
                e.w8(so, 9)
                e.w8(so + 0x90, prm)
                e.w8(so + 0x8f, sl + 0xC8)
                spells.append('%d:%d' % (prm, sl))
    op = r.choice(['give', 'break', 'break'])
    target = r.randrange(len(objs))
    calls.clear()
    try:
        e.call(0x97101 if op == 'give' else 0x96f95, eax=objs[target])
        out = 'ok'
    except (emu.Fault, emu.Hang):
        out = 'fault'
    spec = ' ; '.join('%d %x %x %s %s %d %s %x' % (pi, g, k, ','.join('%x:%x' % t for t in en) or '-',
                                                 nm.encode().hex(), pa, ','.join(map(str, sl)) or '-', c)
                      for pi, g, k, en, nm, pa, sl, c in items)
    digs = '%08x %08x %08x %08x' % (fnv(e.read(pb, PLAYER_SIZE)), fnv(e.read(*DG)),
                                    fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(SOUL, 0x300)))
    print('%d %x | %s | %s | %s %d | %s %s | %s %x' % (n, seed, spec, ','.join(spells) or '-', op, target, out,
                                                      ' ; '.join(calls) or '-', digs, d.arena))
