"""Vectors for XnGine's picture path (src/picture.rs): on a booted session,
136026 sets a texture heap of the case's size up (with 15C200's drawer pool,
both real), the tables XnGine's init would fill are planted (the size masks
at 129EC0, the scratch buffer [147954], the texture directory 191884), then
a run of the picture path's entries on the user's TEXTURE.nnn files:
135D00 (fetch: load, use count, tick, animation frame, drawer), 135DE4 (a
header), 135E90 (clear the uses and the frame atlas, as every frame does),
135E39 (drop every picture), the animation clock and the tick moved.

    gen_picture.py FALL.EXE GAME_DIR [seed [cases]]

Line: n seed size dir | op ; op ... | ok / fault MSG / bound AT / hang MSG / exit CODE
      | calls | digests (globals heap frames pool template scratch poolglobals
        arena lowMB) hHANDLES arena-top
Plants (aimed blocks, after 136026): P v  [15C158]=v     G c e  [134BFA]=c, [134BFE]=e
           B i f o h  band i (1343FA + 8i): free width f, base [1343D0] + o, height h
           S o v  the byte at the path buffer 134378 + o set to v
Ops (hex): F s r f=x  135D00(s, r, f) gave x     H s r b=x  135DE4(s, r; EBX b) gave x
           E  135E90     R  135E39     C v  [1343C0]=v     T v  [46C]=v
           Z  1360CC (the heap and the drawer pool's block freed; a run's last)
A bound (a loop past LOOP_LIMIT visits, stopped where the port stops), a
fault or a game exit stops the last op (written without a result); its
state is still compared (an exit before any op: 136026's or 15C200's
malloc failed). Calls: X msg (the fatal box: a TEXTURE file that doesn't open) and
the shutdowns 142764 152BA8 12A230 143700 149EF8 / 9DB11 (the frame atlas
or the drawer pool full)."""
import ctypes
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fnv  # noqa: E402

GAME = None
HOOKS = (0x142764, 0x152BA8, 0x12A230, 0x143700, 0x149EF8, 0x9DB11)
GLOBALS = (0x132F58, 0x135C02 - 0x132F58)   # records, uses, args, name/path, bands, cache, offsets
SCRATCH = 0x300000
SIZE_BITS = 0x129EC0
OP = 80_000_000
# the port's LOOP_LIMIT (src/picture.rs): visits, in one call, of the scan's
# row loop (13600D) and the decoders' run loops (1362A1, 136434) together
LOOP_LIMIT = 0x10000
LOOPS = (0x13600D, 0x1362A1, 0x136434)
# Machine's count is one per run, shared with the texture heap's walks
# (src/texture.rs WALK_LIMIT, counted per block visited: 136184 in 136173,
# 1361C5 in 1361B8, 136405 in 1363F8), each site checking its own limit
WALK_LIMIT = 0x100000
WALKS = (0x136184, 0x1361C5, 0x136405)
EXISTING = []


def files(game):
    d = os.path.join(game, 'ARENA2')
    out = []
    for nm in os.listdir(d):
        u = nm.upper()
        if u.startswith('TEXTURE.') and u[8:].isdigit():
            p = os.path.join(d, nm)
            data = open(p, 'rb').read(2)
            out.append((int(u[8:]), os.path.getsize(p), int.from_bytes(data, 'little')))
    return sorted(out)


ANIMATED = set()
WIDE = set()        # files with a picture wider than 100h (the scan's skip)
INFO = {}           # (slot, record) -> (frames, frame time, first frame's width) of animated records


def record_info(game):
    """Animated records' frame counts, times and frame widths, and the files
    holding a picture wider than 100h, read as 135EAB lays them out."""
    d = os.path.join(game, 'ARENA2')
    for nm in os.listdir(d):
        u = nm.upper()
        if not (u.startswith('TEXTURE.') and u[8:].isdigit()):
            continue
        slot = int(u[8:])
        b = open(os.path.join(d, nm), 'rb').read()
        if len(b) < 2:
            continue
        for i in range(int.from_bytes(b[:2], 'little')):
            r = 0x1A + 0x14 * i
            if r + 6 > len(b):
                break
            off = int.from_bytes(b[r + 2:r + 6], 'little')
            if not off or off + 0x20 > len(b):
                continue
            w = int.from_bytes(b[off + 4:off + 6], 'little')
            if w > 0x100:
                WIDE.add(slot)
            frames = int.from_bytes(b[off + 0x14:off + 0x16], 'little')
            ftime = int.from_bytes(b[off + 0x16:off + 0x18], 'little')
            if frames > 1:
                fo = int.from_bytes(b[off + 0x1C:off + 0x20], 'little') + off + 0x1C
                fw = int.from_bytes(b[fo:fo + 2], 'little') if fo + 2 <= len(b) else 0
                INFO[(slot, i)] = (frames, ftime, fw)


def animated(game):
    """TEXTURE files with a record of more than one frame (the header's
    word +14h), read from the files as 135EAB lays them out."""
    out = set()
    d = os.path.join(game, 'ARENA2')
    for nm in os.listdir(d):
        u = nm.upper()
        if not (u.startswith('TEXTURE.') and u[8:].isdigit()):
            continue
        b = open(os.path.join(d, nm), 'rb').read()
        if len(b) < 2:
            continue
        n = int.from_bytes(b[:2], 'little')
        for i in range(min(n, 0x80)):
            r = 0x1A + 0x14 * i
            if r + 6 > len(b):
                break
            off = int.from_bytes(b[r + 2:r + 6], 'little')
            if off and off + 0x16 <= len(b) and int.from_bytes(b[off + 0x14:off + 0x16], 'little', signed=True) > 1:
                out.add(int(u[8:]))
                break
    return out


def plant(e, rr):
    """What XnGine's init 4FDB8 leaves that the picture path reads."""
    for n in range(0x101):
        e.w8(SIZE_BITS + n, (n - 1) if n and n & (n - 1) == 0 else 0xFF)
    e.w32(0x147954, SCRATCH)
    d = rr.choice([b'ARENA2', b'ARENA2', b'ARENA2\\', b'arena2'])
    e.write(0x191884, d + b'\0')
    return d.decode()


def step(e, rr, slots, st, ops, aim=0):
    if aim == 5 and st.get('anim'):
        # the clock-picked frame at its edges: quotient == frames, a quotient
        # of 10000h and more whose low word is below or at the frame count
        s, rec = rr.choice(st['anim'])
        frames, ftime, _ = INFO[(s, rec)]
        q = rr.choice([frames, frames - 1, frames + 1, 0x10000 + rr.randrange(frames + 1), 0x10000 + frames,
                       rr.randrange(0x20000)])
        v = (q * ftime + rr.choice([0, 0, ftime - 1 if ftime else 0])) & 0xFFFFFFFF
        e.w32(0x1343C0, v)
        ops.append('C %x' % v)
        st['pending'] = 'F %x %x ffffffff' % (s, rec)
        x = e.call(0x135d00, eax=s, edx=rec, ebx=0xFFFFFFFF, budget=OP) & 0xFFFFFFFF
        ops.append('F %x %x ffffffff=%x' % (s, rec, x))
        return
    if aim == 6 and st.get('anim'):
        # one record's frames one after another, never cleared: frames of one
        # width fill a band exactly (the free width equal to the frame's)
        s, rec = st['anim'][0]
        f = st.setdefault('next', 0)
        st['next'] = f + 1
        st['pending'] = 'F %x %x %x' % (s, rec, f)
        x = e.call(0x135d00, eax=s, edx=rec, ebx=f, budget=OP) & 0xFFFFFFFF
        ops.append('F %x %x %x=%x' % (s, rec, f, x))
        return
    k = rr.random()
    if aim in (2, 9):
        # the frame atlas filling: fetches of animated records' frames, never
        # cleared (no E or R)
        k = 0 if rr.random() < 0.9 else 0.9
    if k < 0.62:
        s, size, count = rr.choice(slots)
        rec = rr.randrange(count) if count and rr.random() < 0.93 else rr.randrange(max(1, count) + 3)
        f = rr.choice([0, 0, 1, 2, 3, rr.randrange(0x20), 0xFFFFFFFF, 0xFFFFFFFF, 0x80000000])
        if aim in (2, 9):
            f = rr.choice([rr.randrange(8), 0xFFFFFFFF])
        st['pending'] = 'F %x %x %x' % (s, rec, f)
        x = e.call(0x135d00, eax=s, edx=rec, ebx=f, budget=OP) & 0xFFFFFFFF
        ops.append('F %x %x %x=%x' % (s, rec, f, x))
    elif k < 0.72:
        s, size, count = rr.choice(slots)
        rec = rr.randrange(max(1, count))
        # EBX: only saved (135D00's frame argument's slot); callers leave
        # whatever they had there
        b = rr.choice([0, 0, rr.randrange(0x20), 0xFFFFFFFF])
        st['pending'] = 'H %x %x %x' % (s, rec, b)
        x = e.call(0x135de4, eax=s, edx=rec, ebx=b, budget=OP) & 0xFFFFFFFF
        ops.append('H %x %x %x=%x' % (s, rec, b, x))
    elif k < 0.82:
        st['pending'] = 'E'
        e.call(0x135e90)
        ops.append('E')
    elif k < 0.86:
        st['pending'] = 'R'
        e.call(0x135e39)
        ops.append('R')
    elif k < 0.94:
        v = rr.choice([st['clock'] + rr.randrange(1, 0x40), rr.randrange(0x100000), 0, 0xFFFFFFFF]) & 0xFFFFFFFF
        st['clock'] = v
        e.w32(0x1343C0, v)
        ops.append('C %x' % v)
    else:
        st['tick'] = (st['tick'] + rr.randrange(1, 0x100)) & 0xFFFFFFFF
        e.w32(0x46c, st['tick'])
        ops.append('T %x' % st['tick'])


def case(e, d, snap, r, n, aim=0):
    snap.restore()
    leakcheck.fresh(e, d)
    # a decoder running away (a bound line) writes far above the arena's
    # top, where fresh doesn't look; the test boots each case afresh, so
    # that memory must start zero here too
    ctypes.memset(e.ram_base + d.arena, 0, emu.MEM_TOP - d.arena)
    calls = []
    for a in HOOKS:
        e.record(a, '%x' % a, calls, regs=())
    e.fatal_box('X', calls)
    seed = r.getrandbits(32)
    rr = random.Random(seed)
    size = rr.choice([0x20000, 0x80000, rr.randrange(0x10000, 0x200000), 0x200000])
    if aim == 3:
        size = rr.choice([0x400, 0x2000, rr.randrange(0x2000, 0x20000)])
    if aim in (5, 6, 7):
        size = 0x200000
    dirname = plant(e, rr)
    small = [x for x in EXISTING if x[1] < size // 2] or EXISTING[:4]
    if aim == 3:
        small = EXISTING
    if aim in (2, 9):
        small = [x for x in EXISTING if x[0] in ANIMATED and x[1] < size // 2] or small
    anim = []
    if aim in (5, 6):
        recs = [k for k in INFO if INFO[k][1] or aim == 6]
        if aim == 6:
            # frames whose width divides 256, so a band fills exactly
            recs = [k for k in recs if INFO[k][2] and 0x100 % INFO[k][2] == 0 and INFO[k][0] > 0x100 // INFO[k][2]] or recs
        byslot = {x[0]: x for x in EXISTING}
        recs = [k for k in recs if k[0] in byslot and byslot[k[0]][1] < size // 2]
        anim = [rr.choice(recs) for _ in range(rr.randrange(1, 4))] if recs else []
        small = [byslot[k[0]] for k in anim] or small
    if aim == 7:
        # the files with a picture wider than 100h (the scan's skip wraps)
        small = [x for x in EXISTING if x[0] in WIDE and x[1] < size] or small
    slots = [rr.choice(small) for _ in range(rr.randrange(1, 6))]
    if rr.random() < 0.06:
        slots.append((rr.choice([s for s in range(0x200) if s not in {x[0] for x in EXISTING}]), 0, 1))
    if aim == 8:
        # a slot of four or five digits: the name's hundreds digit past '9',
        # and (from 6400h) a quotient over FFh in AH - what the failed open
        # leaves at CDE2F
        slots.append((rr.choice([rr.randrange(0x3E8, 0x6400), rr.randrange(0x6400, 0x10000)]), 0, 1))
    slots = [(s, sz, c) for s, sz, c in slots]
    log0 = len(d.log)
    stop = 'ok'
    ops = []
    st = {'tick': 0x1000, 'clock': 0, 'pending': None, 'anim': anim}
    e.w32(0x46c, st['tick'])
    try:
        e.call(0x136026, eax=size)
        if aim == 1:
            # the drawer pool nearly full: a load's drawers run out
            v = rr.choice([0x2F0, 0x2FA, 0x2FD, 0x2FE, 0x2FF, 0x300, 0x301])
            e.w32(0x15C158, v)
            ops.append('P %x' % v)
        if aim == 4:
            # bands counted but no cache entries: 1363D9 compares the first
            # entry, then runs on until its index meets [134BFE] exactly
            c, en = rr.choice([1, 2, 5]), rr.choice([0, 4, 0x7F8, 0x800])
            e.w32(0x134BFA, c)
            e.w32(0x134BFE, en)
            ops.append('G %x %x' % (c, en))
        if aim == 10:
            # a byte left past where the path will end (135EAB copies the
            # name without its NUL: that byte ends up in the path)
            o = len(dirname) + (0 if dirname.endswith('\\') else 1) + 11
            v = rr.choice([0x41, 0x5A, 0x2E, 0x31])
            e.w8(0x134378 + o, v)
            ops.append('S %x %x' % (o, v))
        if aim == 9:
            # one full band whose height puts the next band's base at the
            # atlas's end (C0000h on): exactly there, a row before, a row past
            hgt = rr.choice([0xC00, 0xC00, 0xBFF, 0xC01])
            e.w16(0x1343FA, 0)
            e.w32(0x1343FC, e.u32(0x1343D0))
            e.w16(0x134400, hgt)
            ops.append('B 0 0 0 %x' % hgt)
            # one cache entry (the image's: no key of these records), so
            # 1363D9 stops after it
            e.w32(0x134BFA, 1)
            e.w32(0x134BFE, 8)
            ops.append('G 1 8')
        for _ in range(rr.randrange(3, 24) if aim not in (2, 6) else rr.randrange(20, 80)):
            step(e, rr, slots, st, ops, aim)
        if rr.random() < 0.15:
            # the heap released (1360CC: its blocks freed, then the drawer
            # pool's 15C260)
            st['pending'] = 'Z'
            e.call(0x1360cc)
            ops.append('Z')
    except emu.GameExit:
        if st['pending']:
            ops.append(st['pending'])
        ex = [x for x in d.log[log0:] if x.startswith('exit')]
        stop = 'exit %s' % (ex[-1].split()[1] if ex else '10')
    except emu.Fault as x:
        if st['pending']:
            ops.append(st['pending'])
        stop = 'fault %s' % x
    except emu.Bound as x:
        if st['pending']:
            ops.append(st['pending'])
        stop = 'bound %s' % x
    except emu.Hang as x:
        if st['pending']:
            ops.append(st['pending'])
        # a DOS exit (int 21h AH 4Ch: the shutdowns' path) stops the run
        # without Emu.exited; dos.py logs it
        ex = [y for y in d.log[log0:] if y.startswith('exit')]
        stop = ('exit %s' % ex[-1].split()[1]) if ex else 'hang %s' % x
    heap, frames, pool = e.u32(0x1343DC), e.u32(0x1343D0), e.u32(0x15C14C)
    if os.environ.get('PICTURE_DUMP') == str(n):
        sys.stderr.write('globals %s\n' % e.read(*GLOBALS).hex())
        sys.stderr.write('low %s\n' % e.read(0, 0x100000).hex())
        fr = e.u32(0x1343D0)
        sys.stderr.write('frames %x %s\n' % (fr, e.read(fr, 0xC0000).hex()))
    dg = ' '.join('%08x' % v for v in (
        fnv(e.read(*GLOBALS)),
        fnv(e.read(heap, size)) if heap else 0,
        fnv(e.read(frames, 0xC0000)) if frames else 0,
        fnv(e.read(pool, 0x4E620)) if pool else 0,
        fnv(e.read(0x15C300, 0x1A2)),
        fnv(e.read(SCRATCH, 0x10000)),
        fnv(e.read(0x15C14C, 0x10)),
        fnv(e.read(0x1000000, d.arena - 0x1000000)),
        fnv(e.read(0, 0x100000))))
    dg += ' h' + (','.join('%d' % h for h in sorted(d.handles)) or '-')
    return '%d %x %x %s | %s | %s | %s | %s %x' % (n, seed, size, dirname, ' ; '.join(ops) or '-', stop,
                                                  ' '.join(calls) or '-', dg, d.arena)


def bound_loops(e):
    """Stop the original where the port's count_bound gives up: one count
    per call over the loop heads and the heap walks, each site checking its
    own limit (texture::LOOPS: the port shares its count the same way)."""
    from unicorn import UC_HOOK_CODE
    n = [0]

    def hit(uc, a, size, limit):
        n[0] += 1
        if n[0] > limit:
            e.bounded = '%x' % a
            uc.emu_stop()
    for a in LOOPS:
        e.uc.hook_add(UC_HOOK_CODE, hit, LOOP_LIMIT, begin=a, end=a)
    for a in WALKS:
        e.uc.hook_add(UC_HOOK_CODE, hit, WALK_LIMIT, begin=a, end=a)
    e.bound_resets.append(lambda: n.__setitem__(0, 0))


def main():
    global EXISTING
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
    EXISTING = files(game)
    ANIMATED.update(animated(game))
    record_info(game)
    e, d, _, _ = dos.boot(exe, game, ['Z.CFG'])
    bound_loops(e)
    snap = dos.Snapshot(e, d)
    r = random.Random(seed)
    for n in range(count):
        print(case(e, d, snap, r, n), flush=True)
    # aimed blocks, each on its own stream after the random cases (the
    # earlier lines stay as they are): 1 the drawer pool nearly full, 2 the
    # frame atlas filling, 3 tiny heaps (eviction, loads that don't fit), 4
    # bands with no cache entries, 5 the clock-picked frame at its edges, 6
    # one record's frames in turn (a band filled exactly), 7 the files with
    # a picture wider than 100h, 8 slots of four or five digits, 9 the next
    # band's base at the atlas's end, 10 a byte past where the path ends
    blocks = ((1, 60), (2, 80), (3, 80), (4, 40), (5, 60), (6, 40), (7, 30), (8, 30), (9, 30), (10, 10))
    for aim, k in blocks:
        ra = random.Random(seed * 1000 + aim)
        for i in range(k):
            print(case(e, d, snap, ra, count + sum(x for a, x in blocks if a < aim) + i, aim), flush=True)


if __name__ == '__main__':
    main()
