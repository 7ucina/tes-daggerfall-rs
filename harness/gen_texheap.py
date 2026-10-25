"""Vectors for XnGine's texture heap (src/texture.rs): on a booted session,
136026 sets a heap of the case's size up, then a random run of the heap's
own routines - 1361B8 alloc, 1360EE alloc-or-evict, 13622F free, 136173
victim, 136145 evict, 1363F8 recount, 135E39 reset, 1360CC release - with
blocks given owners (a record slot and a last-use tick, as 135EAB/135D00
set them; most new blocks at once, as 135EAB does), use counts planted
(at both 135D00's word and the one 136173 wrongly reads) and the clock
moved.

    gen_texheap.py FALL.EXE GAME_DIR [seed [cases]]

Line: n seed size | op ; op ... | ok / fault MSG / hang MSG | calls
      | globals heap arena top
Ops (all numbers hex; pointers absolute):
  a N=r      1361B8(N)            o N=r,f   1360EE(N) (r, [132F58])
  f P        13622F(P)            v=r       136173
  e N        136145(N)            c         1363F8
  r          135E39               x         1360CC
  w P K T    owner: [132F6C+4K]=P, [P-8]=132F6C+4K, [P-4]=T
  u A V      word [133F6C+A]=V    t V       [46C]=V
  U A V      as u, before 136026  G C E     [134BFA]=C, [134BFE]=E, before 136026
A fault or hang stopped the last op (written without a result). A fault (an unowned in-use block's garbage owner read by 136173) ends the
run; the state after it is still compared. A hang (`; hang ...`: the list
gone cyclic after 1361B8's negative-size split, see src/texture.rs) ends it
too, compared on the result only (the port bounds its walks). Calls: the hooks' addresses
in order (15C200, 15C2F0, 15C260; a failed malloc's shutdowns end the case
as `exit CODE`, the DOS exit's code)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

RECORDS, USES, FAILED, HEAP, FREE, HEAD = 0x132F6C, 0x133F6C, 0x132F58, 0x1343DC, 0x1343E0, 0x1343E4
HOOKS = (0x15C200, 0x15C2F0, 0x15C260, 0x142764, 0x152BA8, 0x12A230, 0x143700, 0x149EF8)
GLOBALS = (0x132F58, 0x134C10 - 0x132F58)
OP = 5_000_000              # an op's budget (a cyclic list never ends)


def blocks(e):
    """(header, used) along the list."""
    out, b, n = [], e.u32(HEAD), 0
    seen = set()
    while b and n < 4000 and b not in seen:
        seen.add(b)
        try:
            out.append((b, e.u16(b + 0xC) & 1))
            b, n = e.u32(b), n + 1
        except emu.UcError:
            break
    return out


def own(e, rr, ops, p, tick):
    slot = rr.randrange(0x200)
    t = rr.choice([tick - 1, tick, tick + 1, rr.randrange(tick + 0x100)]) & 0xFFFFFFFF
    e.w32(RECORDS + 4 * slot, p)
    e.w32(p - 8, RECORDS + 4 * slot)
    e.w32(p - 4, t)
    ops.append('w %x %x %x' % (p, slot, t))


def step(e, rr, size, st, ops, aim):
    """One op. False when the run ends."""
    k = rr.random()
    bl = blocks(e)
    used = [b + 0x16 for b, u in bl if u]
    if k < 0.30:
        m = rr.choice([rr.randrange(1, 0x400), rr.randrange(0, size + 0x40), 0, 1, 0x16, 0x17])
        fb = [e.u32(b + 8) for b, u in bl if not u]
        if (aim == 1 or rr.random() < 0.2) and fb:
            # exactly a free block's size, or 15h..17h less (the split's edge)
            # (never below 0: the game asks for a texture file's size)
            m = max(0, rr.choice(fb) - rr.choice([0, 0x15, 0x16, 0x17]))
        if k < 0.18:
            st['pending'] = 'a %x' % m
            p = e.call(0x1361b8, eax=m, budget=OP) & 0xFFFFFFFF
            ops.append('a %x=%x' % (m, p))
        else:
            st['pending'] = 'o %x' % m
            p = e.call(0x1360ee, eax=m, budget=OP) & 0xFFFFFFFF
            ops.append('o %x=%x,%x' % (m, p, e.u8(FAILED)))
        if p and rr.random() < 0.85:
            own(e, rr, ops, p, st['tick'])
    elif k < 0.42 and used:
        own(e, rr, ops, rr.choice(used), st['tick'])
    elif k < 0.52:
        a = min(rr.choice([rr.randrange(0x400), 2 * rr.randrange(0x200)]), 0x3FE)
        v = rr.choice([0, 0, 1, rr.randrange(0x10000)])
        owned = [e.u32(b + 0xE) - RECORDS for b, u in bl if u]
        owned = [o for o in owned if 0 <= o < 0x800]
        if aim == 2 and owned:
            # an owned slot's own use word (2n) or the one 136173 reads (n),
            # often with only the high byte set
            o = rr.choice(owned) >> 2
            a = rr.choice([o, 2 * o])
            v = rr.choice([0, 0x100, 0x8000, 1, rr.randrange(0x10000)])
        e.w16(USES + a, v)
        ops.append('u %x %x' % (a, v))
    elif k < 0.64 and used:
        p = rr.choice(used)
        st['pending'] = 'f %x' % p
        e.call(0x13622f, eax=p, budget=OP)
        ops.append('f %x' % p)
    elif k < 0.71:
        st['pending'] = 'v'
        ops.append('v=%x' % (e.call(0x136173, budget=OP) & 0xFFFFFFFF))
    elif k < 0.79:
        m = max(0, rr.choice([rr.randrange(size + 0x40), e.u32(FREE) + rr.randrange(-2, 3)]))
        st['pending'] = 'e %x' % m
        e.call(0x136145, eax=m, budget=OP)
        ops.append('e %x' % m)
    elif k < 0.86:
        st['tick'] = rr.choice([st['tick'] + rr.randrange(1, 0x100), st['tick']]) & 0xFFFFFFFF
        e.w32(0x46c, st['tick'])
        ops.append('t %x' % st['tick'])
    elif k < 0.92:
        st['pending'] = 'c'
        e.call(0x1363f8, budget=OP)
        ops.append('c')
    elif k < 0.97:
        st['pending'] = 'r'
        e.call(0x135e39)
        ops.append('r')
    else:
        st['pending'] = 'x'
        e.call(0x1360cc)
        ops.append('x')
        return False
    return True


def case(e, d, snap, r, n, aim=False):
    snap.restore()
    # the heap and frames blocks 136026 mallocs lie above the snapshot's
    # arena top: zero what an earlier case left there (the port boots fresh)
    leakcheck.fresh(e, d)
    calls = []
    for a in HOOKS:
        e.record(a, '%x' % a, calls, regs=())
    seed = r.getrandbits(32)
    rr = random.Random(seed)
    size = rr.choice([0x400, 0x2000, rr.randrange(0x200, 0x40000), 0x3C000])
    if aim == 1:
        size = rr.choice([0x2C, 0x2D, 0x42, 0x100, 0x1000])
    pre = []
    if aim == 2:
        # booted zeros: use counts and 1362CF's two globals left nonzero, so
        # 136026's clear (135E90) shows
        for _ in range(rr.randrange(1, 6)):
            a, v = 2 * rr.randrange(0x200), rr.randrange(1, 0x10000)
            e.w16(USES + a, v)
            pre.append('U %x %x' % (a, v))
        a, b = rr.randrange(1, 0x100), rr.randrange(1, 0x800)
        e.w32(0x134BFA, a)
        e.w32(0x134BFE, b)
        pre.append('G %x %x' % (a, b))
        if rr.random() < 0.15:
            size = rr.choice([0x7FFFFFF0, 0x10000000, 0x2000000])
    log0 = len(d.log)
    try:
        e.call(0x136026, eax=size)
    except (emu.GameExit, emu.Hang):
        ex = [x for x in d.log[log0:] if x.startswith('exit')]
        return '%d %x %x | exit %s | %s' % (n, seed, size, ex[-1].split()[1] if ex else '?', ' '.join(calls))
    st = {'tick': 0x1000}
    e.w32(0x46c, st['tick'])
    ops, stop = list(pre), 'ok'
    try:
        for _ in range(rr.randrange(4, 40)):
            if not step(e, rr, size, st, ops, aim):
                break
    except emu.Fault as x:
        ops.append(st['pending'])
        stop = 'fault %s' % x
    except emu.Hang as x:
        ops.append(st['pending'])
        stop = 'hang %s' % x
    heap = e.u32(HEAP)
    hd = fnv(e.read(heap, size)) if heap else 0
    if os.environ.get('TEXHEAP_DUMP') == str(n) and heap:
        sys.stderr.write('heap %x %s\n' % (heap, e.read(heap, size).hex()))
    out = '%08x %08x %08x %x' % (fnv(e.read(*GLOBALS)), hd, fnv(e.read(0x1000000, d.arena - 0x1000000)), d.arena)
    return '%d %x %x | %s | %s | %s | %s' % (n, seed, size, ' ; '.join(ops), stop, ' '.join(calls) or '-', out)


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 800
    e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
    snap = dos.Snapshot(e, d)
    r = random.Random(seed)
    for n in range(count):
        print(case(e, d, snap, r, n), flush=True)
    # aim block 1 (own stream): tiny heaps, requests at the split's edges
    ra = random.Random(seed * 1000 + 1)
    for n in range(count, count + 200):
        print(case(e, d, snap, ra, n, aim=1), flush=True)
    # aim block 2 (own stream): planted use counts and frame globals before
    # 136026, use words at owned slots (136173's wrong word and the right
    # one), heaps too big for malloc (the exit path)
    rb = random.Random(seed * 1000 + 2)
    for n in range(count + 200, count + 400):
        print(case(e, d, snap, rb, n, aim=2), flush=True)


if __name__ == '__main__':
    main()
