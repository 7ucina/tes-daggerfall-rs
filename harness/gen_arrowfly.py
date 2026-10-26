"""An arrow a frame in flight, 73B3E (src/attack.rs `arrow_flight`,
tests/arrowfly.rs), on the scene session (harness/scene.py; Engine::scene).

Each case restores the session and builds in the scratch at 1F00000: the
arrow (kind 2, model 3E6h, the player's or a creature's: +19h) at +0, a
creature (kind 12h, its block +47h fill(seed)'s)
at +400h - now and then holding an arrows stack (kind 2, 3E6h) at +800h
-, and a thing (kind 8) at +C00h; the creatures' list holds the creature
(or nothing). The camera is moved about the arrow (near, about 7Dh, about
800h), the arrow's direction (+8Eh) is any unit-ish vector.

Run for real: C7FD9, C7FF4, C2043, the delete queue 7D6EA, the nearest
creature 73F5D, the blow 2D62F (its unported callees logged: the
routines tests/arrowfly.rs's hooks answer 0) and 972C7. 219B8 (the move
with collisions) is the case's: its arguments logged (the object, the
point and the headings by value), its flags answered and [195C48] set
to the case's (the creature, the thing, the player or 0).

Lines:
  case N SEED | ARROW camera(dx dy dz) flags hit-kind stack nlisted |
    set ADDR:N:V ... (the case's writes; fADDR:LEN fill(seed)) | ok|fault EAX | diff COUNT DIGEST | calls ...
`diff`: every byte of memory the call changed (outside the stack and
the port's stand-ins 3D0000..400000), as (address, value) pairs:
their count and FNV digest (tests/arrowfly.rs the same) - the two
sessions' memory needn't agree where the routine doesn't write.

    gen_arrowfly.py FALL.EXE GAME_DIR [seed [count]]"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from scene import Scene  # noqa: E402

U = 0xFFFFFFFF
BUF, BUF_LEN = 0x1F00000, 0x1000
ARROW, CREATURE, STACK, THING = BUF, BUF + 0x400, BUF + 0x800, BUF + 0xC00
CAMERA, PLAYER_OBJ, WORLD = 0x195AA4, 0x195AA0, 0x195AC4
CREATURES, COUNT, HIT = 0x190504, 0x195B14, 0x195C48
SKIP = (0x3D0000, 0x400000)
MEM = 0x2000000
PAGE = 0x1000
# the blow's unported callees (frame.rs ByCall's addresses), logged with
# EAX and answered 0
STUBS = [0x3F09F, 0x3EC2A, 0x69938, 0x65937, 0x5B772, 0x5AAE4, 0x2F369, 0x40AFD, 0x40FC1, 0x20C87,
         0x1B470, 0x2F3FA, 0x797E2, 0x7CBA1, 0x2257C, 0x96F95, 0x5A9F8, 0x601ED, 0xCD53C, 0x40C87, 0x41347, 0x135DE4, 0x7E31C,
         0x3EDF4, 0x7DE23, 0x64589, 0x144D00]
# the register arguments logged (1 for the others): tests/arrowfly.rs the same
ARGS = {0x40AFD: 0, 0x69938: 3, 0x64589: 2}


SETS = []


def put(e, a, n, v):
    v &= (1 << (8 * n)) - 1
    e.write(a, v.to_bytes(n, 'little'))
    SETS.append('%x:%x:%x' % (a, n, v))


def diff(before, after):
    """(count, digest) of the (address, value) pairs that changed."""
    out = bytearray()
    n = 0
    for p in range(0, MEM, PAGE):
        if SKIP[0] <= p < SKIP[1]:
            continue
        a, b = after[p:p + PAGE], before[p:p + PAGE]
        if a == b:
            continue
        for i in range(PAGE):
            if a[i] != b[i]:
                out += struct.pack('<IB', p + i, a[i])
                n += 1
    return n, fnv(bytes(out))


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
    rng = random.Random(seed0)
    s = Scene(exe, game)
    e = s.e
    calls = []
    for a in STUBS:
        e.record(a, '%x' % a, calls, regs=('eax', 'edx', 'ebx')[:ARGS.get(a, 1)], set_eax=0)
    move = {}

    def mover(m):
        o, p, h = m.reg('eax'), m.reg('edx'), m.reg('ebx')
        vals = [m.u32(p), m.u32(p + 4), m.u32(p + 8), m.u32(h), m.u32(h + 4), m.u32(h + 8)]
        calls.append('219b8 %x %s' % (o, ' '.join('%x' % v for v in vals)))
        m.set_reg('eax', move['flags'])
        m.write(HIT, move['hit'].to_bytes(4, 'little'))
    e.stub(0x219B8, mover)

    def blow_entry(uc, a, size, _):
        # 2D62F's uninitialised word (ebp-2Ch: below the return address
        # and the saved EBP) made 0, the tests' `stale`
        e.w32(e.reg('esp') - 0x30, 0)
    from unicorn import UC_HOOK_CODE
    e.uc.hook_add(UC_HOOK_CODE, blow_entry, begin=0x2D62F, end=0x2D62F)

    for n in range(count):
        seed = (seed0 << 20) + n
        s.restore()
        calls.clear()
        SETS.clear()
        e.write(BUF, bytes(BUF_LEN))
        mine = rng.randrange(3) != 0
        ax, ay, az = rng.randint(-0x4000, 0x4000), rng.randint(-0x400, 0x200), rng.randint(-0x4000, 0x4000)
        put(e, ARROW, 1, 2)
        put(e, ARROW + 7, 4, ax)
        put(e, ARROW + 0xB, 4, ay)
        put(e, ARROW + 0xF, 4, az)
        put(e, ARROW + 1, 2, rng.randrange(0x10000))
        put(e, ARROW + 3, 2, rng.randrange(0x10000))
        put(e, ARROW + 0x19, 2, 1 if mine else rng.choice((0, 0, 0, 2, 0x100)))
        put(e, ARROW + 0x1D, 2, 0x3E6)
        put(e, ARROW + 0x43, 4, e.u32(WORLD))
        put(e, ARROW + 0x78, 1, 1)
        k = rng.randrange(4)
        for i in range(3):
            v = rng.choice((0, 0x10000000, -0x10000000, rng.randint(-0x10000000, 0x10000000))) if k else \
                rng.randrange(1 << 32)
            put(e, ARROW + 0x8E + 4 * i, 4, v)
        # the camera about the arrow
        r = rng.choice((0x40, 0x7C, 0x7D, 0x7E, 0x200, 0x7FF, 0x800, 0x801, 0x2000))
        cdx, cdy, cdz = rng.randint(-r, r), rng.randint(-r // 2, r // 2), rng.randint(-r, r)
        if rng.randrange(5) == 0:
            # exactly at the edges the distances are tested at (and one
            # past 2^31: a negative estimate)
            cdx, cdy, cdz = rng.choice(((0x7FF, 0, 0), (0x800, 0, 0), (0x801, 0, 0), (0x7C, 0, 0), (0x7D, 0, 0),
                                        (0x7E, 0, 0), (0x80000000, 0, 0), (0, 0x80000000, 0)))
        cam = e.u32(CAMERA)
        put(e, cam + 7, 4, ax + cdx)
        put(e, cam + 0xB, 4, ay + cdy)
        put(e, cam + 0xF, 4, az + cdz)
        # the creature near the arrow
        cr = rng.choice((0x20, 0x8B, 0x8C, 0x8D, 0x100, 0x400))
        put(e, CREATURE, 1, 0x12)
        e.write(CREATURE + 0x47, bytes(fill(seed, 0x300)))
        SETS.append('f%x:300' % (CREATURE + 0x47))
        crd = (rng.randint(-cr, cr), rng.randint(-cr // 2, cr // 2), rng.randint(-cr, cr))
        if rng.randrange(4) == 0:
            crd = (rng.choice((0x8B, 0x8C, 0x8D)), 0, 0)
        put(e, CREATURE + 7, 4, ax + crd[0])
        put(e, CREATURE + 0xB, 4, ay + crd[1])
        put(e, CREATURE + 0xF, 4, az + crd[2])
        put(e, CREATURE + 0x37, 4, 0)
        put(e, CREATURE + 0x3F, 4, 0)
        put(e, CREATURE + 0x43, 4, e.u32(WORLD))
        stack = rng.randrange(3) == 0
        if stack:
            put(e, CREATURE + 0x3F, 4, STACK)
            put(e, STACK, 1, 2)
            put(e, STACK + 0x1D, 2, 0x3E6)
            put(e, STACK + 0x43, 4, CREATURE)
            put(e, STACK + 0x78, 1, rng.choice((1, 50, 198, 199)))
            put(e, STACK + 0x47 + 0x20, 2, 3)
            put(e, STACK + 0x47 + 0x22, 2, 0x12)
        put(e, THING, 1, 8)
        # the player's weapon in slot 13h (the blow's): none or one
        weapon = rng.choice((0, BUF + 0xE00, BUF + 0xE00))
        put(e, e.u32(PLAYER_OBJ) + 0x47 + 0x1BB, 4, weapon)
        if weapon:
            put(e, weapon + 0x47 + 0x20, 2, rng.choice((2, 3)))
            put(e, weapon + 0x47 + 0x22, 2, rng.randrange(0x12))
        listed = rng.choice((0, 1, 1, 1))
        if listed:
            put(e, CREATURES, 4, CREATURE)
        put(e, COUNT, 4, listed)
        flags = rng.choice((0, 0, 2, 8, 8, 0xA, 1, 4, rng.randrange(0x10)))
        hk = rng.randrange(4)
        move['flags'] = flags
        move['hit'] = (CREATURE, THING, e.u32(PLAYER_OBJ), 0)[hk]
        g = [ax & U, ay & U, az & U, cdx & U, cdy & U, cdz & U, flags, hk, int(stack), listed]
        pre = e.read(0, MEM)
        try:
            v = e.call(0x73B3E, eax=ARROW, budget=50_000_000)
            out = 'ok %x' % v
        except emu.Fault:
            out = 'fault -'
        except emu.Hang as x:
            out = 'hang %s' % x
        except emu.GameExit as x:
            out = 'exit %s' % x
        e.flush_logs()
        c, d = diff(pre, e.read(0, MEM))
        print('case %d %x | %s | set %s | %s | diff %x %08x | calls %s' % (
            n, seed, ' '.join('%x' % v for v in g), ' '.join(SETS), out, c, d, ';'.join(calls)), flush=True)


if __name__ == '__main__':
    main()
