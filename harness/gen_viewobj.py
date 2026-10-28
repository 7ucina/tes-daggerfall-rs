"""One object into XnGine's queues, 830C7 (src/view.rs `object`,
tests/viewobj.rs), on synthetic objects of every kind: the scenes
(gen_view) hold few kinds and those only one way.

On the scene session (harness/scene.py, Privateer's Hold;
Engine::scene) each case restores the session, builds one object in the
scratch at 1F00000 (its parent at +800h, a creature's script at +900h, a
block's lists at +A00h), sets the globals 830C7 reads, and calls 830C7
with EAX the object and EBX 0. The object is placed about the camera, so
some land in view; its models (kinds 2Bh's and 38h's lists, kinds
6/20h) are the scene's own blocks' models or, now and then, any number;
its pictures the scene's flats', file 0D2h's (lit) or 0C7h's (markers),
or any.

Run for real: the model cache 8523E, the pictures 135DE4/135E39, the
queues, lights, headings, the creature animation C013B, 7E1A7/7E246,
7D6EA, record 3E6h's heading 73ADF and the town flats' sounds 85DE4
(rand 9DC25). Answered here and logged (unported, or a sound): 73B3E
(the case's answer), 5C6A2 and 699D8.

    gen_viewobj.py FALL.EXE GAME_DIR [seed [count]]

Lines:
  case N | KIND | redraw markers climate lights clock bios frame r73 seed
    area camhead turn ident or lights objects flats sun table flags | mem OFF:HEX ...
    | slots S*16 | ok | eax E xn X buf B q Q | calls C;...
`ident`: the view matrix [136E24] made the identity (diagonal 2^20), and
then most places are in front of the camera (+z), on and about the sides;
`or`: the headings' or [C5404] before the call; then the counts of
lights [13690D], objects [13F76C] and flats [154C48] (mostly 0). `q`: the doors' list
1AA604 (40h bytes), the deletion count [195D68] and queue 1A51E8 (40h),
and the surfaces queued from [CEA64] (up to 10h).
Every eighth case (KIND 100) is the moving doors 99A37 instead: up to four
doors (+2Eh's bits, +2Bh's start about [46Ch] less 0, 1, 23, 24 ticks...,
no model at +47h) in the list's 16 slots at 1AA604; EAX `-`. The sounds
69938/699D8 are logged. And every eighth from the fourth (KIND 101) is the
player's light 86149: the camera's heading +3 and [1959BC] as the case's
(the camera's own or any), EAX `-`.
After the `count` random cases, the aimed ones (`aimed`): record 3E6h's
own record, models 262h/20h's heading or, kind 7's levels, kind 9 in
flight, a town block's lit and sounding flats, flying creatures on their
floor's tie and across its sign; the whole objects pass (KIND 102,
`OBJS`: `sun table flags` as there); then (audit-8) creatures whose script
is xnanim's op 9 with the flags' 8000h already set and b+1 0 (the clear). `q` holds the model cache's nodes
and record 3E6h's own record (1A5C2C..1A949C) too.
`mem`: the scratch's non-zero runs (offsets from 1F00000). `xn`: XnGine's
data and code C0000..160000 (the DOS model's last read length [C0BA8] as
0); `buf`: the scratch. A fault: `| fault ...`; a creature script that
runs on without a frame: `| bound ...` (state and calls compared)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bound  # noqa: E402
from unicorn import UC_HOOK_CODE  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402

BUDGET = 20_000_000
BUF = 0x1F00000
BUF_LEN = 0x1000
O, PARENT, SCRIPT, LISTS = BUF, BUF + 0x800, BUF + 0x900, BUF + 0xA00
XN, XN_END = 0xC0000, 0x160000
REDRAW, MARKERS, CLIMATE = 0x1A949D, 0x1A5C25, 0x1A949C
TOWN_LIGHTS, CLOCK, BIOS, FRAME_NO = 0x199808, 0x1343C0, 0x46C, 0x1959AC
QUEUED = 0x195D68
RAND_SEED = 0x1889F0
AREA, MOVING = 0x1789FA, 0x1AA604
# a case of the doors 99A37 (every eighth): its kind field
DOORS = 0x100
# ... and of the player's light 86149 (every eighth, from the fourth)
PLIGHT = 0x101
# ... and (aimed only) the whole objects pass 82DF6 on the scene: the area,
# the sun's count, the climate table's two bytes at its kind and the world's
# first objects' flags bit 0 the case's (g[17], g[18], g[19])
OBJS = 0x102
SUN = 0x19857C
CLIMATE_NOW, CLIMATE_KINDS, CLIMATE_TABLE = 0x19627B, 0x179D74, 0x195E2A
TURN = 0x1959BC
# the model cache's node table .. record 3E6h's own record 1A945E
CACHE, CACHE_END = 0x1A5C2C, 0x1A949C
VIEW, HEADING_OR, QUEUE = 0x136E24, 0xC5404, 0x1A51E8
# the queues' counts (the session's are past their limits: nothing would
# be queued)
LIGHTS, OBJECTS, FLATS_ON = 0x13690D, 0x13F76C, 0x154C48
SURFACES = 0xCEA64
CAMERA_OBJ, WORLD = 0x195AA4, 0x195AC4
# the creature script's ops past which the run is bounded (xnanim::STEPS)
STEPS = 10_000
HANDLERS = {0xC020A, 0xC0221, 0xC023B, 0xC027F, 0xC029C, 0xC026B, 0xC027B, 0xC02A7, 0xC02C5, 0xC0253,
            0xC0248, 0xC02DF}
KINDS = [2, 6, 0x20, 7, 8, 9, 0x12, 0x21, 0x22, 0x2A, 0x2B, 0x2C, 0x35, 0x38]
U = 0xFFFFFFFF


def scene_data(e):
    """The scene's models (kinds 6/20h's, blocks' lists: kind word, number)
    and flats' pictures."""
    models, pics = set(), set()
    seen = set()
    todo = [e.u32(e.u32(WORLD) + 0x3F)]
    while todo and len(seen) < 20000:
        o = todo.pop()
        while o and o not in seen and len(seen) < 20000:
            seen.add(o)
            k = e.u8(o)
            if k == 0x2B:
                ml, fl = e.u32(o + 0x4C), e.u32(o + 0x50)
                for i in range(e.u8(o + 0x47)):
                    models.add((e.u16(ml + 0x42 * i), e.u8(ml + 0x42 * i + 2)))
                for i in range(e.u8(o + 0x48)):
                    p = e.u16(fl + 0x11 * i + 0xC)
                    if p not in (0, 0xFFFF):
                        pics.add(p)
            elif k in (6, 0x20) and e.u16(o + 0x1D):
                models.add((e.u16(o + 0x1D), e.u16(o + 0x1B) & 0xFF))
            elif k in (8, 0x21, 0x2C, 0x22):
                p = e.u16(o + 0x1B)
                if p not in (0, 0xFFFF):
                    pics.add(p)
            todo.append(e.u32(o + 0x3F))
            o = e.u32(o + 0x37)
    return sorted(models), sorted(pics)


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 700
    rng = random.Random(seed)
    s = Scene(exe, game)
    e = s.e
    models, pics = scene_data(e)
    cam = e.u32(CAMERA_OBJ)
    cx, cy, cz = (emu_s32(e.u32(cam + 7)), emu_s32(e.u32(cam + 0xB)), emu_s32(e.u32(cam + 0xF)))
    climate = e.u8(CLIMATE)
    cam_head, cam_turn = e.u16(cam + 3), e.u32(TURN)
    view = e.read(VIEW, 36)
    front = [0]
    calls = []
    r73 = [0]

    def log(tag, regs, ret=None, pop=0):
        def fn(m):
            parts = [tag] + ['%x' % m.reg(r) for r in regs]
            if pop:
                parts.append('%x' % m.stack_arg(0))
            if ret is not None:
                m.set_reg('eax', ret[0])
            m.pop_args = pop
            calls.append(' '.join(parts))
        return fn
    e.stub(0x73B3E, log('73b3e', ('eax',), ret=r73))
    e.stub(0x699D8, log('699d8', ('eax', 'edx', 'ebx', 'ecx'), pop=4))
    e.stub(0x69938, log('69938', ('eax', 'edx', 'ebx')))
    area = e.u8(AREA)
    e.stub(0x5C6A2, log('5c6a2', ('eax',)))
    bound.count(e, 0xC01EB, STEPS)

    def op_call(uc, a, size, _):
        # C01F2 `call [eax*4+C0000]`: an op past 0Bh calls the table's
        # data (xnanim.rs stops there)
        op = e.reg('eax') & 0xFF
        if e.u32(0xC0000 + 4 * op) not in HANDLERS:
            e.bounded = 'c01f2'
            uc.emu_stop()
    e.uc.hook_add(UC_HOOK_CODE, op_call, begin=0xC01F2, end=0xC01F2)

    def pic():
        k = rng.randrange(10)
        if k < 5 and pics:
            return rng.choice(pics)
        if k == 5:
            return (0xD2 << 7) | rng.randrange(8)
        if k == 6:
            return (rng.choice((0xC7, 0xC9)) << 7) | rng.randrange(12)
        if k == 7:
            return rng.choice((0, 0xFFFF, 0xC8))
        return rng.randrange(0x10000) if k == 8 else (rng.choice(pics) if pics else 0) & 0xFF80 | rng.randrange(0x80)

    def model():
        if models and rng.randrange(12):
            return rng.choice(models)
        return rng.choice(((0, 0), (0x3E6, 0), (0x262, 0x20), (rng.randrange(0x10000), rng.randrange(0x100))))

    def place():
        if front[0] and rng.randrange(4):
            # the identity view: in front is +z; on and about the sides
            dz = rng.randint(0x10, 0x500)
            side = lambda: rng.choice((dz, -dz, rng.randint(-dz, dz), rng.randint(-dz, dz)))  # noqa: E731
            return ((cx + side()) & U, (cy + side() // 2) & U, (cz + dz) & U)
        k = rng.randrange(4)
        r = 0x80 if k == 0 else 0x400 if k < 3 else 0x4000
        return ((cx + rng.randint(-r, r)) & U, (cy + rng.randint(-r // 4, r // 4)) & U, (cz + rng.randint(-r, r)) & U)

    def script(b):
        """A creature's script at SCRIPT: base +2 op 5's target, +6.. the
        states' entries, then ops (and frames) at +10h.."""
        n = rng.randint(1, 24)
        code = bytearray()
        offs = []
        for _ in range(n):
            offs.append(0x10 + len(code))
            op = rng.choice((-1, 0, 0, 1, 2, 2, 3, 4, 5, 6, 7, 7, 8, 8, 9, 9, 10, 11, 11))
            tgt = lambda: 0x10 + rng.randrange(max(1, len(code) + 8))  # noqa: E731
            if op < 0:
                code += bytes([0x80 | rng.randrange(0x80) if rng.randrange(2) else 0xFF])
            elif op == 0:
                lo = rng.choice((0, rng.randrange(0x100)))
                hi = rng.choice((lo, rng.randrange(0x100), (lo - 1) & 0xFF))
                code += bytes([0, lo, hi, rng.randrange(0x100)])
            elif op in (1, 4):
                code += bytes([op]) + tgt().to_bytes(2, 'little')
            elif op == 2:
                code += bytes([2]) + rng.randrange(0x10000).to_bytes(2, 'little')
            elif op == 3:
                code += bytes([3, rng.randrange(0x100), rng.choice((0, 1, 2, rng.randrange(0x100)))])
            elif op in (5, 6):
                code += bytes([op])
            elif op == 7:
                code += bytes([7, rng.choice((rng.randrange(0x100), rng.randrange(0x66), 0, 0x64))]) + \
                    tgt().to_bytes(2, 'little')
            elif op == 8:
                code += bytes([8]) + rng.randrange(0x10000).to_bytes(2, 'little') + tgt().to_bytes(2, 'little')
            else:
                code += bytes([op, rng.randrange(0x100)])
        code += bytes([3, 1, 1])
        for i in range(5):
            w = rng.choice(offs) if rng.randrange(6) else 0x8000
            b[SCRIPT - BUF + 6 + 2 * i:SCRIPT - BUF + 8 + 2 * i] = w.to_bytes(2, 'little')
        b[SCRIPT - BUF + 2:SCRIPT - BUF + 4] = rng.choice((offs[0], rng.choice(offs))).to_bytes(2, 'little')
        b[SCRIPT - BUF + 0x10:SCRIPT - BUF + 0x10 + len(code)] = code
        return offs

    def put(b, at, n, v):
        b[at - BUF:at - BUF + n] = (v & ((1 << (8 * n)) - 1)).to_bytes(n, 'little')

    def block_flat(b, f, town):
        x, y, z = place()
        put(b, f, 4, x)
        put(b, f + 4, 4, y)
        put(b, f + 8, 4, z)
        put(b, f + 0xC, 2, (0xC9 << 7 | rng.randrange(12)) if town and rng.randrange(3) == 0 else pic())
        put(b, f + 0xE, 2, 0 if town and rng.randrange(3) else rng.randrange(0x10000))
        put(b, f + 0x10, 1, rng.randrange(0x100))

    def model_entry(b, at):
        a, n = model() if rng.randrange(10) == 0 or not models else rng.choice(models)
        put(b, at, 2, a)
        put(b, at + 2, 1, n)

    aims = aimed(rng)
    for n in range(count + len(aims)):
        s.restore()
        aim = aims[n - count] if n >= count else None
        doors = n % 8 == 7 and not aim
        plight = n % 8 == 3 and not aim
        anim = n % 8 == 5 and not aim
        kind = DOORS if doors else PLIGHT if plight else 0x12 if anim else KINDS[n % len(KINDS)] if rng.randrange(12) else rng.randrange(0x40)
        if aim:
            kind = aim[0]
        b = bytearray(BUF_LEN)
        front[0] = rng.randrange(2)
        o = O
        put(b, o, 1, kind)
        x, y, z = place()
        put(b, o + 7, 4, x)
        put(b, o + 0xB, 4, y)
        put(b, o + 0xF, 4, z)
        for f in (1, 3, 5):
            put(b, o + f, 2, rng.randrange(0x800) if rng.randrange(3) else rng.randrange(0x10000))
        flags = rng.randrange(0x10000) & rng.choice((0, 0x2000, 0x4000, 0x200, 0x6001, 0xFFFF))
        put(b, o + 0x15, 2, flags)
        put(b, o + 0x13, 2, rng.randrange(0x10000))
        put(b, o + 0x17, 2, rng.choice((0, 1, 2, 5, rng.randrange(0x40), rng.randrange(0x10000))))
        put(b, o + 0x1B, 2, pic())
        put(b, o + 0x2F, 4, rng.randrange(1 << 32))
        put(b, o + 0x43, 4, PARENT)
        put(b, PARENT, 1, rng.choice((4, 4, 1, 3, 0x2B)))
        put(b, o + 0x3F, 4, rng.choice((PARENT, PARENT, 0)))
        put(b, PARENT + 0x17, 2, rng.randrange(0x10000))
        if kind in (2, 6, 0x20):
            for i in range(3):
                put(b, o + 0x8E + 4 * i, 4, rng.choice((0, rng.randint(-0x100, 0x100), rng.randint(-0x10000, 0x10000),
                                                         rng.randrange(1 << 32))))
        if kind == 2:
            if rng.randrange(3):
                put(b, o + 0x1D, 2, 0x3E6)
                put(b, o + 0x1B, 2, rng.choice((0, 0, 1)))
            else:
                put(b, o + 0x1D, 2, rng.randrange(0x10000))
        elif kind in (6, 0x20):
            a, nn = model() if rng.randrange(8) else (0, 0)
            put(b, o + 0x1D, 2, a)
            put(b, o + 0x1B, 2, nn)
            put(b, o + 0x23, 1, rng.choice((0xFF, 0xFF, 0, rng.randrange(0x100))))
            put(b, o + 0x24, 2, rng.randrange(0x10000))
        elif kind == 9:
            put(b, o + 0x15, 2, flags | rng.choice((0x2000, 0x2000, 0)))
            put(b, o + 0x17, 2, pic())
            put(b, o + 0x1D, 2, rng.choice((0x8000, 0x8000, 0x8001, 0x8000 | rng.randrange(0x40), 0x8000 | rng.randrange(6),
                                             0x8FFF, rng.randrange(0x8000))))
        elif kind == 0x12:
            a = o + 0x2C1
            offs = script(b)
            put(b, a + 4, 4, SCRIPT)
            put(b, a + 8, 4, rng.choice((0, SCRIPT + rng.choice(offs), SCRIPT + rng.choice(offs))))
            put(b, a + 0xC, 2, rng.choice((1, 1, 2, 5, 0, rng.randrange(0x10000))))
            put(b, a + 0xE, 2, rng.randrange(0x10000))
            put(b, a + 0x10, 2, rng.randrange(0x10000) | rng.choice((0, 0x8000)))
            put(b, a + 0x12, 1, 0 if anim else rng.choice((0, 0, 1, 3, 0xFF, 0x80, rng.randrange(0x100))))
            put(b, a + 0x14, 1, rng.choice((0xFF, 0xFF, 0, 1, 2, 3, 4)))
            put(b, a + 0x15, 1, rng.randrange(8))
            put(b, a + 0x16, 1, rng.randrange(8))
            put(b, a + 0x17, 1, rng.randrange(0x100))
            put(b, o + 0x1B, 2, rng.choice((0x118 << 7, 0x119 << 7, pic() & 0xFF80)))
            rec = o + 0x47
            put(b, rec + 0x89, 1, rng.choice((0, 0, 4, rng.randrange(0x100))))
            put(b, rec + 0x43, 1, rng.choice((0x1D, rng.randrange(0x2B), rng.randrange(0x2B))))
            put(b, rec + 0x58, 4, (y - 0x5A + rng.choice((-1, 0, 1, -0x100, 0x100))) & U)
        elif kind == 0x2A:
            put(b, o + 0x17, 2, rng.choice((0, 1, 2, 3, 0x10, rng.randrange(0x10000))))
        elif kind == 0x2B:
            nm, nf = rng.randrange(5), rng.randrange(7)
            put(b, o + 0x47, 1, nm)
            put(b, o + 0x48, 1, nf)
            put(b, o + 0x4C, 4, LISTS)
            put(b, o + 0x50, 4, LISTS + 0x42 * nm)
            for i in range(nm):
                model_entry(b, LISTS + 0x42 * i)
            for i in range(nf):
                block_flat(b, LISTS + 0x42 * nm + 0x11 * i, False)
        elif kind == 0x38:
            nm, nf = rng.randrange(5), rng.randrange(7)
            put(b, o + 0x1B, 2, nm)
            put(b, o + 0x17, 2, nf)
            for i in range(nm):
                model_entry(b, o + 0x47 + 0x42 * i)
            for i in range(nf):
                block_flat(b, o + 0x47 + 0x42 * nm + 0x11 * i, True)
        slots = [0] * 16
        bios = rng.randrange(1 << 32)
        if doors:
            # up to four doors at +100h steps in the moving list's slots
            for i in rng.sample(range(16), rng.randint(0, 4)):
                d = BUF + 0x100 * len([v for v in slots if v])
                slots[i] = d
                put(b, d, 1, 0x2B)
                put(b, d + 0x2E, 1, rng.choice((0, 0x40, 0x80, 0xC0, rng.randrange(0x100))))
                # 768 ticks: a swing of 200h exactly (16h x 768 & 7FFh)
                k = rng.choice((0, 1, 23, 24, 768, rng.randrange(0x60), rng.randrange(1 << 32)))
                put(b, d + 0x2B, 4, ((bios - k) & 0x3FFFFFFF) | rng.choice((0, 0xC0000000, 0x40000000)))
                put(b, d + 0x24, 2, rng.randrange(0x10000))
        g = [rng.choice((0, 0, 0, 0, 0, 1)), rng.randrange(2), rng.choice((climate, climate, rng.randrange(4))),
             rng.randrange(2), rng.randrange(1 << 32), bios, rng.randrange(0x10000),
             rng.randrange(2), seed_for(rng), rng.choice((area, 2)),
             rng.choice((cam_head, rng.randrange(0x10000))), rng.choice((cam_turn, rng.randrange(1 << 32))),
             front[0], rng.choice((0, 0, 3, rng.randrange(1 << 32))),
             rng.choice((0, 0, 0, 0x1F, 0x20)), rng.choice((0, 0, 0, 0xC7, 0xC8)), rng.choice((0, 0, 0, 0x1FF, 0x200)),
             0, 0, 0]
        if aim:
            aim[1](b, g, put, (cx, cy, cz), pics)
        if plight and front[0]:
            # the light ahead of the camera on the identity view
            g[10], g[11] = 0, rng.randint(-0x100, 0x100) & U
        runs = []
        i = 0
        while i < BUF_LEN:
            if b[i]:
                j = i
                while j < BUF_LEN and any(b[j:j + 4]):
                    j += 1
                runs.append('%x:%s' % (i, b[i:j].hex()))
                i = j
            else:
                i += 1
        head = 'case %d | %x | %s | mem %s | slots %s' % (n, kind, ' '.join('%x' % v for v in g), ' '.join(runs),
                                                           ' '.join('%x' % v for v in slots))
        e.write(BUF, bytes(b))
        e.w8(REDRAW, g[0])
        e.w8(MARKERS, g[1])
        e.w8(CLIMATE, g[2])
        e.w32(TOWN_LIGHTS, g[3])
        e.w32(CLOCK, g[4])
        e.w32(BIOS, g[5])
        e.w16(FRAME_NO, g[6])
        e.w32(QUEUED, 0)
        r73[0] = g[7]
        e.w32(RAND_SEED, g[8])
        e.w8(AREA, g[9])
        e.w16(cam + 3, g[10])
        e.w32(TURN, g[11])
        e.write(VIEW, view)
        if g[12]:
            for i in range(9):
                e.w32(VIEW + 4 * i, 1 << 20 if i in (0, 4, 8) else 0)
        e.w32(HEADING_OR, g[13])
        e.w32(LIGHTS, g[14])
        e.w32(OBJECTS, g[15])
        e.w32(FLATS_ON, g[16])
        for i in range(16):
            e.w32(MOVING + 4 * i, slots[i])
        if kind == OBJS:
            e.w32(SUN, g[17])
            k = e.u8(CLIMATE_KINDS + e.u8(CLIMATE_NOW))
            e.w8(CLIMATE_TABLE + k, g[18] & 0xFF)
            e.w8(CLIMATE_TABLE + k + 1, g[18] >> 8)
            c = e.u32(e.u32(WORLD) + 0x3F)
            for i in range(16):
                if not c:
                    break
                if g[19] >> i & 1:
                    e.w16(c + 0x15, e.u16(c + 0x15) ^ 1)
                c = e.u32(c + 0x37)
        calls.clear()
        s.log.clear()
        surf0 = e.u32(SURFACES)
        eax = None
        try:
            if doors:
                e.call(0x99A37, budget=BUDGET)
                out = 'ok | eax -'
            elif plight:
                e.call(0x86149, budget=BUDGET)
                out = 'ok | eax -'
            elif kind == OBJS:
                e.call(0x82DF6, budget=20 * BUDGET)
                out = 'ok | eax -'
            else:
                eax = e.call(0x830C7, eax=O, ebx=0, budget=BUDGET)
                out = 'ok | eax %08x' % (eax & U)
        except emu.Bound:
            out = 'bound'
        except emu.Fault as x_:
            out = 'fault %s' % x_
        except emu.Hang as x_:
            out = 'hang %s' % x_
        except emu.GameExit as x_:
            out = 'exit %s %s' % (x_, '/'.join(s.log[-1:]))
        e.flush_logs()
        xn = bytearray(e.read(XN, XN_END - XN))
        xn[0xC0BA8 - XN:0xC0BAC - XN] = bytes(4)
        q = e.read(MOVING, 0x40) + e.read(QUEUED, 4) + e.read(QUEUE, 0x40)
        # the model cache's nodes and record 3E6h's own record (8523E's
        # ids carry the climate's variant; 830C7 fills 1A945E's +2Ch..)
        q += e.read(CACHE, CACHE_END - CACHE)
        # the surfaces queued (outside XnGine's state: in the arena)
        q += e.read(surf0, min((e.u32(SURFACES) - surf0) & U, 0x64 * 0x10))
        print('%s | %s xn %08x buf %08x q %08x | calls %s' % (
            head, out, fnv(bytes(xn)), fnv(e.read(BUF, BUF_LEN)), fnv(q), ';'.join(calls)), flush=True)


FLYING = (1, 3, 11, 13, 18, 23, 41, 42)


def aimed(rng):
    """The aimed cases after the random ones: (kind, fill(b, g, put, camera,
    pictures)), each on the identity view with the object ahead (+z), the
    queues' counts 0 and no redraw. Record 3E6h's own record and kind
    6/20h's own heading, models 262h/20h's heading or (and 611/20h, 262h/2
    beside it), kind 7's two levels, kind 9 in flight (its frames, the
    3F0100h scale, the parent's +17h halved), a town block's lit file 0D2h
    flats and its file 0C9h sounds (rand() 63h-65h, 85DE4's 300h tie), a
    flying creature on its floor's tie."""
    out = []

    def base(b, g, put, cam, dz, o=BUF):
        cx, cy, cz = cam
        put(b, o + 7, 4, cx)
        put(b, o + 0xB, 4, cy)
        put(b, o + 0xF, 4, (cz + dz) & U)
        put(b, o + 0x15, 2, 0)
        g[0], g[12], g[14], g[15], g[16] = 0, 1, 0, 0, 0

    def own(kind):
        def fill(b, g, put, cam, pics):
            base(b, g, put, cam, rng.randint(0x100, 0x800))
            put(b, BUF + 0x1D, 2, 0x3E6)
            put(b, BUF + 0x1B, 2, 0)
            for i in range(3):
                put(b, BUF + 0x8E + 4 * i, 4, rng.randint(-0x10000, 0x10000) & U)
            # what +2Ch.. held before (kind 6/20h's record is the object's)
            put(b, BUF + 0x47 + 0x2C, 4, rng.randrange(1 << 32))
            put(b, BUF + 0x47 + 0x34, 4, rng.randrange(1, 1 << 32))
            g[7] = 1
        return (kind, fill)
    for k in (2, 2, 2, 2, 6, 6, 0x20, 0x20):
        out.append(own(k))

    def ored(kind, model):
        def fill(b, g, put, cam, pics):
            base(b, g, put, cam, rng.randint(0x200, 0x1000))
            put(b, BUF + 0x1D, 2, model[0])
            put(b, BUF + 0x1B, 2, model[1])
            put(b, BUF + 0x23, 1, 0xFF)
            for f in (1, 3, 5, 0x24):
                put(b, BUF + f, 2, rng.randrange(0x800))
            g[13] = 0
        return (kind, fill)
    for model in ((0x262, 0x20), (0x262, 0x20), (0x262, 0x20), (611, 0x20), (0x262, 2), (0x262, 0x20)):
        out.append(ored(rng.choice((6, 0x20)), model))

    def lamp(parent):
        def fill(b, g, put, cam, pics):
            base(b, g, put, cam, rng.randint(0x80, 0x400))
            put(b, BUF + 0x1B, 2, rng.randint(1, 0x30))
            put(b, BUF + 0x17, 2, rng.randrange(0x200))
            put(b, BUF + 0x43, 4, PARENT)
            put(b, PARENT, 1, parent)
        return (7, fill)
    for parent in (4, 4, 4, 4, 1, 3, 0x2B, 1):
        out.append(lamp(parent))

    def flight(f):
        def fill(b, g, put, cam, pics):
            base(b, g, put, cam, rng.randint(0x100, 0x600))
            put(b, BUF + 0x15, 2, 0x2000)
            put(b, BUF + 0x17, 2, rng.choice(pics) if pics else 0x6388)
            put(b, BUF + 0x1D, 2, 0x8000 | f)
            put(b, BUF + 0x3F, 4, PARENT)
            put(b, PARENT + 0x17, 2, rng.randint(2, 0xFFFF))
        return (9, fill)
    for f in (1, 1, 1, 2, 2, 3, 0, 1, 1, 2, 4, 1, 0, 1, 2, 1):
        out.append(flight(f))

    def town(files, near=None, r=None):
        def fill(b, g, put, cam, pics):
            cx, cy, cz = cam
            base(b, g, put, cam, rng.randint(0x100, 0x400))
            put(b, BUF + 0x1B, 2, 0)
            put(b, BUF + 0x17, 2, len(files))
            for i, file in enumerate(files):
                f = BUF + 0x47 + 0x11 * i
                dz = near if near is not None else rng.randint(0x100, 0x600)
                dx = 0 if near is not None else rng.randint(-0x100, 0x100)
                put(b, f, 4, (cx + dx) & U)
                put(b, f + 4, 4, (cy + rng.randint(-0x40, 0x40)) & U)
                put(b, f + 8, 4, (cz + dz) & U)
                put(b, f + 0xC, 2, file << 7 | (rng.randrange(0xC) if file == 0xC9 else rng.randrange(8)))
                put(b, f + 0xE, 2, 0)
                put(b, f + 0x10, 1, rng.randrange(0x100))
            g[3] = 0
            if r is not None:
                g[8] = seed_exact(rng, r)
        return (0x38, fill)
    for files in ((0xD2,), (0xD2,), (0xD2, 0xD2), (0xD2,), (0xD2, 0xD2, 0xD2), (0xD2,)):
        out.append(town(files))
    for near in (0x2FF, 0x300, 0x301, 0x300, 0x100, 0x2FF, 0x300, 0x301):
        out.append(town((0xC9,), near, rng.choice((0x63, 0x64))))
    for r in (0x63, 0x64, 0x65, 0x64, 0x64, 0x64, 0x64, 0x64, 0x64, 0x64, 0x64, 0x64):
        out.append(town((0xC9,), 0x100, r))

    def flyer(tie, k, floor=None):
        def fill(b, g, put, cam, pics):
            cx, cy, cz = cam
            base(b, g, put, cam, rng.randint(0x100, 0x500))
            rec = BUF + 0x47
            put(b, rec + 0x89, 1, 0)
            put(b, rec + 0x43, 1, k)
            put(b, rec + 0x58, 4, (cy - 0x5A + tie) & U if floor is None else floor)
            # a script that shows a frame and waits (the random ones can
            # run on past the scratch, into memory the port's scene
            # doesn't share): every state at +10h, `3 f 1; 4 10h`
            a = BUF + 0x2C1
            put(b, SCRIPT + 2, 2, 0x10)
            for i in range(5):
                put(b, SCRIPT + 6 + 2 * i, 2, 0x10)
            b[SCRIPT - BUF + 0x10:SCRIPT - BUF + 0x16] = bytes([3, rng.randrange(8), 1, 4, 0x10, 0])
            put(b, a + 4, 4, SCRIPT)
            put(b, a + 8, 4, 0)
            put(b, a + 0xC, 2, 1)
            put(b, a + 0xE, 2, g[4] + 1)
            put(b, a + 0x12, 1, 0)
            put(b, a + 0x14, 1, rng.randrange(5))
        return (0x12, fill)
    for i in range(24):
        out.append(flyer((-1, 0, 1)[i % 3], FLYING[i % len(FLYING)] if i < 21 else 0x1D))
    # the floor across the sign (the test is signed)
    for i in range(8):
        out.append(flyer(0, FLYING[i], (0x7FFFFFFF, 0x80000000)[i % 2]))

    def objs(area):
        def fill(b, g, put, cam, pics):
            g[0], g[14], g[15], g[16] = 0, 0, 0, 0
            g[9] = area
            g[17] = rng.choice((0, rng.randint(1, 0x20)))
            g[18] = rng.randrange(0x10000)
            g[19] = rng.randrange(0x10000)
        return (OBJS, fill)
    for area in (1, 1, 2, 2, 3, 4, 1, 2):
        out.append(objs(area))

    # xnanim's op 9 (the flags' 8000h from b+1) with the flag already set
    # and b+1 0 - the clear no random script gave (engine3d-3): a walking
    # creature's script `9 b; 3 f 1; 4 10h`
    def op9(k, flags, b1):
        def fill(b, g, put, cam, pics):
            base(b, g, put, cam, rng.randint(0x100, 0x500))
            rec = BUF + 0x47
            put(b, rec + 0x89, 1, 0)
            put(b, rec + 0x43, 1, k)
            a = BUF + 0x2C1
            put(b, SCRIPT + 2, 2, 0x10)
            for i in range(5):
                put(b, SCRIPT + 6 + 2 * i, 2, 0x10)
            b[SCRIPT - BUF + 0x10:SCRIPT - BUF + 0x18] = bytes([9, b1, 3, rng.randrange(8), 1, 4, 0x10, 0])
            put(b, a + 4, 4, SCRIPT)
            put(b, a + 8, 4, 0)
            put(b, a + 0xC, 2, 1)
            put(b, a + 0xE, 2, g[4] + 1)
            put(b, a + 0x10, 2, flags | rng.randrange(0x8000))
            put(b, a + 0x12, 1, 0)
            put(b, a + 0x14, 1, rng.randrange(5))
        return (0x12, fill)
    for i, (flags, b1) in enumerate(((0x8000, 0), (0x8000, 0), (0x8000, 0), (0x8000, 0),
                                     (0, 1), (0, 0x80), (0x8000, 1), (0x8000, 0xFF))):
        out.append(op9((2, 4, 5, 6, 2, 4, 5, 6)[i], flags, b1))
    return out


def seed_exact(rng, want):
    """A seed whose next rand() is exactly `want`."""
    while True:
        v = rng.randrange(1 << 32)
        if ((v * 0x41C64E6D + 0x3039) & U) >> 16 & 0x7FFF == want:
            return v


def seed_for(rng):
    """rand()'s seed: half the time one whose next rand() is at most 64h
    (85DE4's chance)."""
    want = rng.randrange(4)
    while True:
        v = rng.randrange(1 << 32)
        r = ((v * 0x41C64E6D + 0x3039) & U) >> 16 & 0x7FFF
        if want == 0 or (want == 1 and r == 0x64) or (want > 1 and r <= 0x64):
            return v


def emu_s32(v):
    return v - (1 << 32) if v >> 31 else v


if __name__ == '__main__':
    main()
