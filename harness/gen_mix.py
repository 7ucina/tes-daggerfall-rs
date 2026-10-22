"""potions.c: mixing a potion 8EEBC on booted object sessions
(tests/mix.rs).

Each case restores one booted session with the object system started,
builds with the original's 8DCE3 a player, four inventory containers and
ingredient objects (some with children), fills the chosen list 1A9BBC
(when full, perhaps some of the offered list 1A9BDC after it, which the
recipe path's unbounded delete loop runs on into), and the per-slot
identity/rarity/effect bytes - either a recipe's ingredients or not -
then mixes. Recipe matching 8FCE7, the custom potion 8FE48, item making
5E540, giving 97101, objects and the checked memcpy run for real; magic
items, artifacts, books (60430, 6077F, 5F75B), the fatal box 50069, the
notice 3EC2A and the sound 69938 are stubbed and recorded.

Line: case seed sound-source | ingredients (parent group kind children ; ...) | chosen
| offered | count ids rarities effects seconds | out calls | digests: DGROUP
below the stack, the heap arena, the arena top"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402

RECIPES = 0x180b3a
DG = (0x170000, 0x1B4000 - 0x170000)
SCR = 0x330000

r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
e.call(0x8d8cc)
nrec = 0
while nrec < 64 and e.u8(RECIPES + nrec * 0x6d + 0x43):
    nrec += 1
pairs = sorted({(e.u8(RECIPES + k * 0x6d + 0xa + i), e.u8(RECIPES + k * 0x6d + i))
                for k in range(nrec) for i in range(8) if e.u8(RECIPES + k * 0x6d + i) != 0xfe})
snap = dos.Snapshot(e, d)
ident, rarity = {}, {}
for g, k in pairs:
    e.call(0x5e540, eax=g, edx=k, ebx=SCR)
    ident[(g, k)] = e.u8(SCR + 0x41)
    rarity[(g, k)] = e.u8(0x19626d)
calls = []
for addr, tag, regs in ((0x60430, 'M', ('eax', 'edx')), (0x6077f, 'A', ('eax', 'edx')),
                        (0x5f75b, 'B', ('eax', 'edx')), (0x50069, 'E', ('eax',)),
                        (0x3ec2a, 'N', ('eax', 'edx')), (0x69938, 'D', ('eax', 'edx', 'ebx'))):
    e.record(addr, tag, calls, regs=regs)

for n in range(count):
    snap.restore()
    e.write(SCR, bytes(0x100))
    seed = r.getrandbits(32)
    e.w32(emu.RAND_SEED, seed)
    at = r.getrandbits(32)
    e.w32(0x195aa4, at)
    world = e.u32(0x195ac4)
    player = e.call(0x8dce3, eax=world, edx=0, ebx=0x200)
    for k in range(4):
        e.w32(0x1959d8 + 4 * k, e.call(0x8dce3, eax=world, edx=0, ebx=0x10))
    e.w32(0x195aa0, player)
    e.w32(0x195be0, player + 0x47)
    owners = [world, player]
    ings, objs = [], []
    for _ in range(r.randrange(1, 13)):
        pi = r.choice([1, 1, 0])
        g, k = r.choice(pairs)
        ch = r.choice([0, 0, 1, 2])
        o = e.call(0x8dce3, eax=owners[pi], edx=0, ebx=0x6b)
        e.w8(o, 2)
        e.w16(o + 0x67, g)
        e.w16(o + 0x69, k)
        for _ in range(ch):
            e.call(0x8dce3, eax=o, edx=0, ebx=0x20)
        ings.append('%d %x %x %d' % (pi, g, k, ch))
        objs.append(o)
    # the chosen list: a prefix of distinct ingredients, or all 8 (then
    # perhaps the offered list after it)
    order = list(range(len(objs)))
    r.shuffle(order)
    nch = min(len(objs), r.choice([0, 1, 2, 3, 4, 8, 8]))
    chosen, offered = order[:nch], []
    if nch == 8:
        offered = order[8:8 + r.randrange(0, 5)]
    for i in range(8):
        e.w32(0x1a9bbc + 4 * i, objs[chosen[i]] if i < len(chosen) else 0)
    for i in range(0x200):
        e.w32(0x1a9bdc + 4 * i, objs[offered[i]] if i < len(offered) else 0)
    # the slots' bytes: a recipe's ingredients (perhaps short or with a
    # stray), or random
    cnt = r.randrange(0, 9)
    if r.random() < 0.55:
        k = r.randrange(nrec)
        want = [(e.u8(RECIPES + k * 0x6d + 0xa + i), e.u8(RECIPES + k * 0x6d + i)) for i in range(8)]
        want = [w for w in want if w[1] != 0xfe]
        ids = [ident[w] for w in want if r.random() < 0.95]
        if r.random() < 0.2:
            ids.append(ident[r.choice(pairs)])
        r.shuffle(ids)
        ids = (ids + [0xfe] * 8)[:8]
        rar = [r.choice([r.randrange(256), r.randrange(30, 256)]) for _ in range(8)]
    else:
        ids = [r.choice([0xfe, r.randrange(256), ident[r.choice(pairs)]]) for _ in range(8)]
        rar = [r.randrange(256) for _ in range(8)]
    kinds = r.choice([4, 8, 32])
    eff = [r.randrange(kinds) for _ in range(8)]
    sec = [r.randrange(12) for _ in range(8)]
    e.write(0x1a9bb4, bytes(ids))
    e.write(0x1a9bac, bytes(rar))
    e.write(0x1a9b8c, bytes(eff))
    e.write(0x1a9b94, bytes(sec))
    e.w16(0x1aa3ec, cnt)
    calls.clear()
    try:
        e.call(0x8eebc, budget=20_000_000)
        out = 'exit' if any(c.startswith('E') for c in calls) else 'ok'
    except (emu.Fault, emu.Hang):
        out = 'fault'
    digs = '%08x %08x %x' % (fnv(e.read(*DG)), fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena)
    print('%d %x %x | %s | %s | %s | %x %s %s %s %s | %s %s | %s' % (
        n, seed, at, ' ; '.join(ings),
        ','.join(map(str, chosen)) or '-', ','.join(map(str, offered)) or '-',
        cnt, bytes(ids).hex(), bytes(rar).hex(), bytes(eff).hex(), bytes(sec).hex(),
        out, ' ; '.join(calls) or '-', digs))
