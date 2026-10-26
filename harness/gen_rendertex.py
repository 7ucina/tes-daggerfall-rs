"""XnGine's textured span drawers (src/rendertex.rs, tests/rendertex.rs),
each called directly as the span loop 12A870 calls it: EAX the surface,
ESI the span, EDI the destination less one, EBP the count, EBX the
span's start x less [12A931].

The session is a booted one with what XnGine's init would leave for the
drawers: the reciprocal table (1000000h / i; entry 0 as init leaves it)
at RECIP, and every drawer instruction init patches to point at it
(PATCH_SITES), plus the 16-pixel x step init patches into 155996/156B74.
Each case fills the surface page, the screen area, the top 128 KB and a
texture from the case's seed, plants the surface's fields, the span's
depth and the row counter [CEA6C], and calls the drawer. Unicorn's
translations are flushed each case: the drawers patch their own code.

Line: case seed [a] | drawer | surface fields (+18 +24 +28 +2C +30 +34 +38
+40 +4C +50 +54 +58 +5C +14 +44 +10) | depth row | dst count x | out |
digests: the screen area, the top 128 KB, the drawers' code 155800..157400,
the surface page"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

PAGE = (0x3A0000, 0x1000)       # the surface (+0) and span (+800h)
SCREEN = (0x3B0000, 0x11000)
TOP = (0x1FE0000, 0x20000)
CODE = (0x155800, 0x157400 - 0x155800)
TEX = 0x1D00000                 # a 256 x 256 texture (and 64 KB beyond)
RECIP = 0x1C00000               # 10000h dwords
TRAMP = 0x3A2000                # the call's trampoline
RECIP0 = 0x1054028              # entry 0 as XnGine's init leaves it
XSTEP = 0x51EB                  # init's 16-pixel x step (155996, 156B74)
# the drawer instructions XnGine's init points at its reciprocal table
PATCH_SITES = [0x155D34, 0x155DEC, 0x155EDD, 0x155F84, 0x15603C, 0x1561AD, 0x15647D, 0x156535, 0x156645,
               0x1566E1, 0x156799, 0x156941, 0x156AB7, 0x156B9F, 0x156C40, 0x156E74, 0x156F07, 0x157090,
               0x157254, 0x1572F4]
XSTEP_SITES = [0x155996, 0x156B74]
FIELDS = [0x18, 0x24, 0x28, 0x2C, 0x30, 0x34, 0x38, 0x40, 0x4C, 0x50, 0x54, 0x58, 0x5C, 0x14, 0x44, 0x10]
DRAWERS = [0x155D20, 0x155F60, 0x155F70, 0x156460, 0x1566B4, 0x1566C4]
SHADES = 0x1E00000               # shade tables (64 KB)
# the lit untextured drawer 155920 and the light routines generated for it
LIT = 0x155920
LIGHTS = 0x1A00000              # shade tables the light routines point into (64 KB)
SQRT = 0x1A80000                # the light falloff words init leaves (64 KB)
MAXLIGHT = LIGHTS + 0x3F00      # the last shade table: init patches it as the light's cap
GEN = 0x1B00000                 # the buffer the light routines are generated into ([136909])
SQRT_SITES = [0x136C67, 0x136CD2, 0x136CF3, 0x136D85, 0x136DA0, 0x136DBB]
MAX_SITES = [0x136C78, 0x136C7F, 0x136D04, 0x136D0B, 0x136DCC, 0x136DD3]
MAKERS = {1: 0x15BCF6, 2: 0x15BD78, 3: 0x15BE4D}   # 158C18's routines for 1..3 lights
GLOBALS = [0x158C28 + 4 * i for i in range(16)]    # 158C28..158C64: the makers' inputs
LIT_DIVS = [0x155938, 0x155990, 0x155A46]          # 0x40000000000 / depth (not in functions.tsv)
TEMPLATES = (0x136900, 0x500)                      # [136909] and the templates 136C30..136DD8
MASKS = [0xFFFFFFFF, 0x3FFF3FFF, 0x7FFF7FFF, 0x1FFF1FFF, 0xFFFF3FFF, 0x3FFFFFFF, 0x0FFF0FFF]


def setup(e):
    """What XnGine's init leaves for the drawers (tests/rendertex.rs
    builds the same)."""
    t = bytearray(0x40000)
    for i in range(1, 0x10000):
        t[4 * i:4 * i + 4] = (0x1000000 // i).to_bytes(4, 'little')
    t[0:4] = RECIP0.to_bytes(4, 'little')
    e.write(RECIP, bytes(t))
    for a in PATCH_SITES:
        e.w32(a, RECIP)
    for a in XSTEP_SITES:
        e.w32(a, XSTEP)
    # the lit drawer's tables: 0FFFFh / i (147980), the 16-pixel x terms
    # (120AC0: i x 20000h / 100), squares x 100h (125EC0), the falloff
    for i in range(0x100):
        e.w32(0x147980 + 4 * i, 0xFFFF // max(i, 1))
        # 0FFFFFFFFh / i (148980): the 64 x 64 drawers' remainder
        e.w32(0x148980 + 4 * i, 0xFFFFFFFF // max(i, 1))
    for i in range(0x400):
        e.w32(0x120AC0 + 4 * i, i * 0x20000 // 100)
    for i in range(0x1000):
        e.w32(0x125EC0 + 4 * i, (i * i * 0x100) & 0xFFFFFFFF)
    e.write(SQRT, bytes(fill(0x5157, 0x20000)))   # and the 64 KB after the table
    for a in SQRT_SITES:
        e.w32(a, SQRT)
    for a in MAX_SITES:
        e.w32(a, MAXLIGHT)


def divisions(e):
    """The game's divide-error handler on the lit drawer's divisions,
    which functions.tsv (the harness's list of division sites) misses."""
    import capstone
    from unicorn import UC_HOOK_CODE
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_32)
    md.detail = True
    for a in LIT_DIVS + SETUP_DIVS:
        if a in emu._SITES:
            continue
        ins = next(md.disasm(e.read(a, 8), a))
        assert ins.mnemonic in ('div', 'idiv'), hex(a)
        emu._SITES[a] = emu.Division(ins)
        e.uc.hook_add(UC_HOOK_CODE, e._division, begin=a, end=a)


def sgn(r, bits):
    v = r.getrandbits(bits)
    return (v - (1 << bits) if r.random() < 0.5 else v) & 0xFFFFFFFF


def case(r, aim):
    drawer = r.choice(DRAWERS)
    tex = TEX
    if r.random() < 0.04:
        # a texture against the top of memory: a texel past it faults
        tex = 0x2000000 - r.randrange(0x100, 0x10000)
    f = {
        0x18: r.choice([0, r.getrandbits(32), sgn(r, 16)]),
        0x24: sgn(r, r.choice([8, 12, 16, 20])), 0x28: sgn(r, r.choice([8, 12, 16, 20])),
        0x2C: r.getrandbits(32),
        0x30: sgn(r, r.choice([8, 12, 16, 20])), 0x34: sgn(r, r.choice([8, 12, 16, 20])),
        0x38: r.getrandbits(32),
        0x40: tex, 0x4C: r.choice(MASKS + [r.getrandbits(32)]),
        0x50: sgn(r, r.choice([12, 16, 20, 24])), 0x54: sgn(r, r.choice([12, 16, 20, 24])),
        0x58: sgn(r, r.choice([4, 8, 12, 16, 20])),
        0x5C: sgn(r, 20), 0x14: r.getrandbits(32), 0x44: r.getrandbits(32), 0x10: r.getrandbits(32),
    }
    if drawer in (0x156460, 0x1566B4, 0x1566C4):
        # a shade table (its low byte replaced by the texel)
        f[0x14] = SHADES + r.randrange(0xFF00)
        if r.random() < 0.04:
            f[0x14] = 0x2000000 - r.randrange(1, 0x100)
    depth = r.choice([r.getrandbits(29), r.getrandbits(32), r.randrange(0x2000), 0x1FFFE000 + r.randrange(0x2000),
                      r.randrange(0x40000)])
    row = sgn(r, r.choice([4, 7]))
    count = r.choice([r.randrange(321), r.randrange(17), 0, 1, 7, 8, 9, 15, 16, 17, 8 * r.randrange(1, 40)])
    start = r.randrange(0x140)
    dst = SCREEN[0] + 0x200 + start - 1
    if r.random() < 0.04:
        # the span running past the top of memory: a store straddles it
        dst = 0x2000000 - r.randrange(1, 340)
    x = (start - r.choice([0, 0xA0, r.randrange(0x140)])) & 0xFFFFFFFF
    return drawer, f, depth, row, dst, count, x


RUNS = {0x155D20: 8, 0x155F60: 16, 0x155F70: 16, 0x156460: 8, 0x1566B4: 16, 0x1566C4: 16}


def aimed(r):
    """The aim block's case: counts at the run's edges, depths at the
    reciprocal table's ends and wrapping, stores straddling the top of
    memory exactly, extreme gradients, masks and offsets."""
    drawer, f, depth, row, dst, count, x = case(r, True)
    run = RUNS[drawer]
    count = r.choice([run - 1, run, run + 1, 2 * run - 1, 2 * run, 2 * run + 1, run * r.randrange(1, 20) + r.randrange(run),
                      0, 1, run * r.randrange(1, 21)])
    k = r.random()
    if k < 0.15:
        depth = r.randrange(0x2000)                     # index 0: entry 0
    elif k < 0.3:
        depth = 0x1FFFE000 + r.randrange(0x2000)        # index FFFFh
    elif k < 0.45:
        depth = (0x100000000 - r.randrange(1, 0x40000)) & 0xFFFFFFFF   # wraps past 0 as it steps
        f[0x58] = r.randrange(0x1000, 0x40000)
    elif k < 0.55:
        depth = (r.randrange(0x10000) << 13) - r.randrange(1, 4) & 0xFFFFFFFF   # just under an index step
    if r.random() < 0.25:
        for o in (0x24, 0x28, 0x30, 0x34, 0x50, 0x54):
            f[o] = r.choice([sgn(r, 30), 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 1, 0, sgn(r, 31)])
    if r.random() < 0.2:
        f[0x4C] = r.choice([0, 0xFFFFFFFF, 0x00FF00FF, 0xFF00FF00, 0xFFFF0000, 0x0000FFFF, r.getrandbits(32)])
    if r.random() < 0.2:
        f[0x18] = r.choice([0xFFFFFFFF, 0x80000000, 0x7FFFFFFF, 0x00010000, 0xFFFF0000, r.getrandbits(32)])
    if r.random() < 0.15:
        row = r.choice([0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, sgn(r, 20)])
    if r.random() < 0.15:
        x = r.choice([0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, sgn(r, 20)])
    w = r.random()
    if w < 0.1:
        # a store straddling the top of memory exactly (a word store for
        # the unshaded drawers: its low byte lands, then the fault)
        dst = 0x2000000 - 2 - r.randrange(0, min(count, 40) + 1)
    elif w < 0.18:
        f[0x40] = 0x2000000 - r.randrange(1, 0x10000)  # a texel just past the top
    elif w < 0.24 and drawer in (0x156460, 0x1566B4, 0x1566C4):
        f[0x14] = 0x2000000 - r.randrange(1, 0x100)
    return drawer, f, depth, row, dst, count, x


def lit_case(r):
    """Block 2's case: the lit drawer on a surface whose light routine the
    original's maker (1..3 lights) has just generated."""
    drawer, f, depth, row, dst, count, x = case(r, True)
    drawer = LIT
    lights = r.choice([1, 2, 3])
    g = {}
    for i, a in enumerate(GLOBALS):
        if a < 0x158C34:          # the lights' strengths (imul, then >> 12)
            g[a] = r.choice([r.randrange(0x400), r.randrange(0x4000), r.getrandbits(32), 0, 0x1000])
        elif a < 0x158C40:        # their falloffs (mul by the summed squares)
            g[a] = r.choice([r.getrandbits(32), r.randrange(0x10000), r.getrandbits(24), 1])
        elif a < 0x158C64:        # the lights' positions: offsets into the squares
            g[a] = r.choice([r.randrange(0x800), r.randrange(0x1000), r.randrange(0x100) + 0x800])
        elif a == 0x158C64:       # the base light: a shade table's address
            g[a] = LIGHTS + 0x100 * r.randrange(0x40) + r.randrange(0x100)
        else:
            g[a] = r.getrandbits(32)
    gen = GEN + r.randrange(0x100)
    f[0x40] = r.getrandbits(32)                      # the colour (its low byte)
    f[0x58] = sgn(r, r.choice([8, 12, 16, 20]))
    f[0x5C] = sgn(r, r.choice([4, 8, 12, 16]))
    depth = r.choice([r.randrange(0x4001, 0x1000000), r.randrange(0x4001, 0x100000), r.randrange(0x5000),
                      r.getrandbits(32), 0x4000, 0x4001, 0])
    rows = [sgn(r, r.choice([12, 16, 20])) for _ in range(3)]
    x = r.choice([r.randrange(0x140), r.randrange(0x140), (r.randrange(0x140) - 0xA0) & 0xFFFFFFFF])
    count = r.choice([r.randrange(321), r.randrange(17), 15, 16, 17, 31, 32, 33, 16 * r.randrange(1, 20)])
    return drawer, f, depth, row, dst, count, x, lights, g, gen, rows


def falloff_case(r):
    """Block 3: the light routines' falloff test at its edge. With the
    depth at most 4000h the reciprocal is 0 (the divisions overflow), so
    each light's sum is exactly its offsets' squares x 100h; its falloff
    dword is picked to put the scaled sum just under or over 8000h, or in
    8000h..FFFFh (rejected), and the remainder's depth stays put."""
    out = list(lit_case(r))
    f, g = out[1], out[8]
    out[2] = r.choice([0, 1, 0x4000, r.randrange(0x4001)])
    f[0x5C] = 0
    out[5] = r.randrange(16)
    for k in range(3):
        ox, oy, oz = (g[0x158C40 + 4 * k], g[0x158C4C + 4 * k], g[0x158C58 + 4 * k])
        s = sum((i * i * 0x100) & 0xFFFFFFFF for i in (ox, oy, oz)) & 0xFFFFFFFF
        h = r.choice([0x7FFF, 0x8000, 0x8001, 0xFFFF, 0x10000, r.randrange(0x8000, 0x10000), r.randrange(0x8000)])
        # the ceiling: s x falloff then lands in [h << 32, (h << 32) + s), so its
        # high dword is exactly h
        g[0x158C34 + 4 * k] = min(0xFFFFFFFF, -(-(h << 32) // max(s, 1)))
    return out


# block 4: the lit textured drawer 156A80 / 156A94, its pixel routine made
# by the original's compiler 15C274 (pixcomp.rs) and its light by a maker
TEXLIT = [0x156A80, 0x156A94]
COMPILE = 0x15C274
POOLDST = (0x1B10000, 0x800)    # where each case's routine lands (digested)
PIXTMPL = (0x15C300, 0x1A2)     # the template the compiler patches
REC = 0x1B20000                 # the texture record (+0Eh: its bytes' offset)
SLOT = PAGE[0] + 0xC00          # the texture's slot (+2: the record)
TEX_ROWS = [0x156AC9, 0x156BAE, 0x156C59]
PIXMASKS = [0xFFFF, 0x7FFF, 0x3FFF, 0x1FFFF, 0xFF00FF, 0xFFFFFFFF, 0x00FF00FF, 0x7F7F]


def texlit_case(r):
    """Block 4's case: the lit textured drawer. The compiler makes the
    pixel routine (its count sometimes at the pool's end: refused, and
    the drawer isn't called), a maker the light routine; the routine's
    mask sometimes reaches past the 128 KB texture (and past the top of
    memory: a fault inside the routine)."""
    drawer, f, depth, row, dst, count, x, lights, g, gen, rows = lit_case(r)
    drawer = r.choice(TEXLIT)
    f[0x40] = TEX
    for o in (0x50, 0x54):
        f[o] = sgn(r, r.choice([12, 16, 20, 24]))
    for o in (0x24, 0x28, 0x30, 0x34):
        f[o] = sgn(r, r.choice([8, 12, 16, 20]))
    f[0x2C], f[0x38] = r.getrandbits(32), r.getrandbits(32)
    f[0x18] = r.choice([0, r.getrandbits(32), sgn(r, 16)])
    depth = r.choice([r.getrandbits(29), r.randrange(0x2000), 0x1FFFE000 + r.randrange(0x2000), r.randrange(0x40000),
                      r.getrandbits(32)])
    f[0x58] = sgn(r, r.choice([4, 8, 12, 16, 20]))
    f[0x5C] = sgn(r, r.choice([4, 8, 12, 16]))
    n = r.choice([r.randrange(8), r.randrange(0x2FF), r.randrange(0x2FF), r.randrange(0x2FF), 0x2FD, 0x2FE, 0x2FF,
                  0x300, r.randrange(8), r.randrange(0x2FF)])
    off = r.randrange(0x600)
    pool = (POOLDST[0] + off - n * 0x1A2) & 0xFFFFFFFF
    rec = REC + r.randrange(0x100)
    texoff = (TEX - rec + r.choice([0, 0, 0, r.randrange(0x100)])) & 0xFFFFFFFF
    mask = r.choice([0xFFFF, 0x7FFF, 0x3FFF, 0x1FFFF, 0x7F7F, 0xFF7F, r.getrandbits(17)]) if r.random() < 0.8 \
        else r.choice(PIXMASKS + [r.getrandbits(32)])
    count = r.choice([r.randrange(321), r.randrange(17), 0, 1, 15, 16, 17, 31, 32, 33, 16 * r.randrange(1, 20)])
    start = r.randrange(0x140)
    dst = SCREEN[0] + 0x200 + start - 1
    if r.random() < 0.05:
        dst = 0x2000000 - r.randrange(1, 340)
    x = r.choice([r.randrange(0x140), r.randrange(0x140), (r.randrange(0x140) - 0xA0) & 0xFFFFFFFF])
    return drawer, f, depth, row, dst, count, x, lights, g, gen, rows, (n, pool, rec, texoff, mask)


# block 5: 12A740's 64 x 64 drawers (156E60 unlit, 157240 shaded)
TILES = [0x156E60, 0x157240]
CODE2 = (0x157400, 0x220)       # 157240's code past CODE (its end immediate, remainder)


def tile_case(r):
    """Block 5's case: a 64 x 64 drawer. Counts at the run's edges,
    depths at the reciprocal table's ends, spans straddling the top of
    memory, textures and shade tables against it."""
    drawer, f, depth, row, dst, count, x = case(r, True)
    drawer = r.choice(TILES)
    f[0x14] = SHADES + r.randrange(0xFF00)
    if r.random() < 0.05:
        f[0x14] = 0x2000000 - r.randrange(1, 0x100)
    if r.random() < 0.05:
        f[0x40] = 0x2000000 - r.randrange(1, 0x4000)
    count = r.choice([r.randrange(321), r.randrange(17), 0, 1, 15, 16, 17, 31, 32, 33, 16 * r.randrange(1, 20),
                      16 * r.randrange(1, 20) + r.randrange(16)])
    k = r.random()
    if k < 0.1:
        depth = r.randrange(0x2000)
    elif k < 0.2:
        depth = 0x1FFFE000 + r.randrange(0x2000)
    if r.random() < 0.2:
        for o in (0x24, 0x28, 0x30, 0x34, 0x50, 0x54, 0x5C):
            f[o] = r.choice([sgn(r, 30), 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 1, 0, sgn(r, 31)])
    if r.random() < 0.1:
        dst = 0x2000000 - 2 - r.randrange(0, min(count, 40) + 1)
    return drawer, f, depth, row, dst, count, x


# block 6: the set-up drawers (12A009's 12A700, 15BB8C, 12A740, and 12A7A0):
# the surface's lights gathered (15BC42 / 15BC9C and their callbacks), the
# real drawer picked into +3Ch and jumped to with the span loop's registers
SETUPS = [0x12A700, 0x15BB8C, 0x12A740, 0x12A7A0]
AREA = (0x3A4000, 0x2000)       # the face, object, lights, normal, matrices, records
FACE, VECS, OBJ, MAT, LIST, NRM, OWN, LOBJ, PREC, REC6 = (0x3A4000, 0x3A4100, 0x3A4200, 0x3A4300, 0x3A4400,
                                                          0x3A4500, 0x3A4600, 0x3A4C00, 0x3A4900, 0x3A4A00)
PMAT = MAT + 0x1C20             # the point lights' matrix (the object's +8 plus 1C20h)
SETCODE = (0x15BA00, 0x200)     # 15BAC0's patched immediates
GLOB = (0x158C28, 0x40)         # the makers' inputs the callbacks write
SETUP_DIVS = [0x15BC53, 0x15BCA6, 0x15BFAE, 0x15BFCC]   # (not in functions.tsv)


def setup_case(r):
    """Block 6's case: a set-up drawer called as the span loop calls it,
    on a surface wired to a face, an object (matrix, position, light
    list), a normal and a texture record. Lights of the game's kinds
    (+18h: 0, 4, 8; 0Ch through 158C00 only), point lights placed past the
    face's plane at distances their reach and strength accept or not, up
    to four of them (the third makes the 3-light routine at once); the
    shade limits on both sides of the shade; +5Ch around 2^18 (the
    16-pixel pick) and at the divisions' edges (0, +-1, +-2)."""
    drawer, f, depth, row, dst, count, x, lights, g, gen, rows = lit_case(r)
    drawer = r.choice(SETUPS)
    # the texels filled each case (build fills TEX for +40h = TEX; the
    # record planted below then takes +40h): left over from an earlier
    # case they would leak into this one
    f[0x40] = TEX
    P = []

    def w(a, v):
        P.append((a & 0xFFFFFFFF, v & 0xFFFFFFFF))
    s = lambda bits: sgn(r, bits)
    w(PAGE[0] + 0x0, FACE)
    w(PAGE[0] + 0x4, OBJ)
    w(PAGE[0] + 0x48, NRM)
    w(PAGE[0] + 0x40, PREC)
    w(PAGE[0] + 0x14, OWN)
    w(PAGE[0] + 0x20, s(r.choice([8, 16, 24])))
    w(PAGE[0] + 0x18, s(r.choice([8, 16, 24])))
    w(PAGE[0] + 0x1C, s(r.choice([8, 16, 24])))
    f[0x5C] = r.choice([0, 1, 0xFFFFFFFF, 2, 0xFFFFFFFE, 0x3FFFF, 0x40000, (-0x40000) & 0xFFFFFFFF,
                        (-0x3FFFF) & 0xFFFFFFFF, s(16), s(20), s(24), s(31), 0x80000000])
    nrm = [s(r.choice([6, 8, 10])) for _ in range(3)]
    for i, v in enumerate(nrm):
        w(NRM + 4 * i, v)
    w(FACE, r.getrandbits(32) & 0xFFFF00FF | (r.choice([0, 1, 0x10, 0x7F, 0xFF, r.randrange(0x100)]) << 8))
    w(FACE + 0xC, r.getrandbits(32))
    w(FACE + 0x1C, VECS)
    for i in range(6):
        w(VECS + 4 * i, s(r.choice([12, 16, 20, 24, 31])))
    w(OBJ + 4, LIST)
    w(OBJ + 8, MAT)
    for o in (0x14, 0x18, 0x1C):
        w(OBJ + o, s(r.choice([12, 16, 20])))
    w(OBJ + 0x38, r.getrandbits(32))
    for i in range(9):
        w(MAT + 4 * i, r.choice([s(31), 0x40000000, 0, s(24), 0xC0000000]))
        w(PMAT + 4 * i, r.choice([s(31), 0x40000000, 0, s(24)]))
    # the lights: the face's list (158C0C's kinds) and the surface's own (158C00's)
    plane = None
    for lst, kinds in ((LIST, [0, 0, 0, 4, 8, 8]), (OWN, [0, 4, 8, 8, 8, 0xC])):
        n = r.choice([0, 1, 2, 3, 3, 4])
        for k in range(n):
            e = lst + 0x18 * k
            lo = LOBJ + 0x20 * (k + (8 if lst == OWN else 0))
            w(e, lo)
            w(lo + 0x14, r.getrandbits(32))
            w(lo + 0x18, r.choice(kinds))             # the kind (+18h: read as [inc'd pointer + 17h])
            pos = [s(r.choice([8, 12, 16])) for _ in range(3)]
            for i, v in enumerate(pos):
                w(e + 4 + 4 * i, v)
            w(e + 0x10, r.choice([r.randrange(0x400), r.getrandbits(32), r.randrange(0x10000), 1]))
            dot = sum((a * b) & 0xFFFFFFFF for a, b in zip(nrm, (pos[0], pos[1], pos[2]))) & 0xFFFFFFFF
            dot = dot - (1 << 32) if dot & 0x80000000 else dot
            if lst == LIST and plane is None:
                # past the plane by d: its square's high dword hi, the reach just over it
                d = r.choice([r.randrange(1 << 16, 1 << 24), r.randrange(1 << 16), r.randrange(1 << 28)])
                plane = (dot - d) & 0xFFFFFFFF
            hi = 0
            if plane is not None:
                pl = plane - (1 << 32) if plane & 0x80000000 else plane
                dd = dot - pl
                hi = ((dd * dd) >> 32) & 0xFFFFFFFF
            w(e + 0x14, r.choice([hi + 1 + r.randrange(0x1000), hi * r.randrange(2, 0x100) + 1, hi,
                                  r.getrandbits(31), 0x7FFFFFFF]))
        w(lst + 0x18 * n, 0xFFFFFFFF)
    w(FACE + 0x14, plane if plane is not None else s(24))
    # the texture records: +40h's +0Ch, its +0Eh to the texels
    w(PREC, r.getrandbits(32))
    w(PREC + 0xC, REC6)
    w(REC6, r.getrandbits(32))
    w(REC6 + 0xA, r.getrandbits(32))                   # +0Ah: the pixel routine (the compile's, for 15BB8C)
    w(REC6 + 0xE, (TEX - REC6) & 0xFFFFFFFF)
    # the shades: [13691D] the limit, [136911] + [136915] the surface list's base
    w(0x13691D, 0x186A0 + r.choice([0, 0x100, 0x8000, 0x10000, 0x20000, r.randrange(0x10000)]))
    w(0x136911, r.choice([0, 0x3EFF, 0x3F00, r.randrange(0x3F00), r.randrange(0x10000)]))
    w(0x136915, r.choice([LIGHTS + 0x100 * r.randrange(0x40), 0x186A0, LIGHTS]))
    comp = None
    if drawer == 0x15BB8C:
        n = r.randrange(0x2FD)
        off = r.randrange(0x600)
        comp = (n, (POOLDST[0] + off - n * 0x1A2) & 0xFFFFFFFF, REC6, (TEX - REC6) & 0xFFFFFFFF,
                r.choice([0xFFFF, 0x7FFF, 0x3FFF, 0x7F7F]))
    return drawer, f, depth, row, dst, count, x, g, gen, rows, P, comp


def s32(v):
    v &= 0xFFFFFFFF
    return v - (1 << 32) if v & 0x80000000 else v


def setup_aim(r):
    """Block 7's case: block 6's, then aimed. The colour table 149980
    planted (XnGine's init fills it; booted it is all zeros, so the
    colour index didn't matter), and the lights set up for one edge: 3 or
    4 accepted point lights (the third makes the 3-light routine at once),
    a falloff v of exactly 100h (reach = d^2 x 2^j, strength 100h >> j),
    40000000h / d^2 of exactly 80h (d^2 = 800000h), or a directional
    light (the face's or the surface's own) putting the shade exactly on
    the limit [13691D] (or one either side)."""
    drawer, f, depth, row, dst, count, x, g, gen, rows, P, comp = setup_case(r)

    def w(a, v):
        P.append((a & 0xFFFFFFFF, v & 0xFFFFFFFF))
    for i in range(0x100):
        w(0x149980 + 4 * i, r.getrandbits(32))
    mode = r.choice(['three', 'four', 'vedge', 'fedge', 'dirface', 'dirown'])
    nrm = [sgn(r, 6) for _ in range(3)]
    for i, v in enumerate(nrm):
        w(NRM + 4 * i, v)
    byte = r.randrange(0x40)
    w(FACE, (r.getrandbits(32) & 0xFFFF00FF) | (byte << 8))

    def dot(v, p):
        return s32(sum((a * b) & 0xFFFFFFFF for a, b in zip(v, p)))

    def hi(dd):
        return ((dd * dd) >> 32) & 0xFFFFFFFF

    if mode in ('three', 'four', 'vedge', 'fedge'):
        drawer = r.choice([0x12A700, 0x15BB8C])
        n = {'three': 3, 'four': 4, 'vedge': r.choice([1, 2]), 'fedge': 1}[mode]
        pos = [[sgn(r, 8) for _ in range(3)] for _ in range(n)]
        dots = [dot(nrm, p) for p in pos]
        if mode == 'fedge':
            sq = r.choice([0x800000, 0x800001, 0x7FFFFF, 8323568, 8323567])
            dd = int((sq << 32) ** 0.5)
            while hi(dd) < sq:
                dd += 1
            plane = dots[0] - dd
        else:
            plane = min(dots) - r.randrange(1 << 16, 1 << 20)
        for k in range(n):
            e = LIST + 0x18 * k
            lo = LOBJ + 0x20 * k
            w(e, lo)
            w(lo + 0x18, 0)                            # a point light
            for i, v in enumerate(pos[k]):
                w(e + 4 + 4 * i, v)
            sq = hi(dots[k] - plane)
            reach, strength = sq * r.randrange(2, 0x100) + r.randrange(sq + 1), 0x1000
            if mode == 'vedge' and k == n - 1:
                j = r.randrange(1, 9)
                reach, strength = sq << j, (0x100 >> j) + r.choice([0, 0, 1])
            if mode == 'fedge':
                reach = 0x7FFFFFFF
            w(e + 0x10, strength)
            w(e + 0x14, reach)
        w(LIST + 0x18 * n, 0xFFFFFFFF)
        w(FACE + 0x14, plane)
    else:
        # one directional light; its add worked out as the callback does
        p = [sgn(r, 10) for _ in range(3)]
        strength = r.randrange(1, 0x10000)
        if mode == 'dirface':
            drawer = r.choice([0x12A700, 0x15BB8C])
            lst, lo, kind = LIST, LOBJ, 8
            a, b, c = [(p[i] * nrm[i]) & 0xFFFFFFFF for i in range(3)]
            t = (a + b) & 0xFFFFFFFF
            if s32(t) + s32(c) >= 0:
                p = [(-v) & 0xFFFFFFFF for v in p]
                a, b, c = [(p[i] * nrm[i]) & 0xFFFFFFFF for i in range(3)]
                t = (a + b) & 0xFFFFFFFF
            sm = (t + c) & 0xFFFFFFFF
            add = ((((-sm) & 0xFFFFFFFF) * strength & 0xFFFFFFFF) >> 15) & 0xFFFFFF00
            shade = (byte << 8) + 0x186A0
        else:
            drawer = r.choice([0x12A740, 0x12A7A0])
            lst, lo, kind = OWN, LOBJ + 0x100, 8
            own = [f[0x50], f[0x54], f[0x58]]
            a, b, c = [(p[i] * own[i]) & 0xFFFFFFFF for i in range(3)]
            t = (a + b) & 0xFFFFFFFF
            if s32(t) + s32(c) >= 0:
                p = [(-v) & 0xFFFFFFFF for v in p]
                a, b, c = [(p[i] * own[i]) & 0xFFFFFFFF for i in range(3)]
                t = (a + b) & 0xFFFFFFFF
            sm = (t + c) & 0xFFFFFFFF
            add = (s32(sm * strength) >> 15) & 0xFFFFFF00
            base = r.randrange(0x3F00)
            w(0x136911, base)
            w(0x136915, 0x186A0)
            shade = base + 0x186A0
        w(lst, lo)
        w(lo + 0x18, kind)
        for i, v in enumerate(p):
            w(lst + 4 + 4 * i, v)
        w(lst + 0x10, strength)
        w(lst + 0x18, 0xFFFFFFFF)
        w(0x13691D, (shade + add + r.choice([0, 0, 1, -1])) & 0xFFFFFFFF)
    if drawer == 0x15BB8C and comp is None:
        n = r.randrange(0x2FD)
        comp = (n, (POOLDST[0] + r.randrange(0x600) - n * 0x1A2) & 0xFFFFFFFF, REC6, (TEX - REC6) & 0xFFFFFFFF,
                0xFFFF)
    if drawer != 0x15BB8C:
        comp = None
    return drawer, f, depth, row, dst, count, x, g, gen, rows, P, comp


def call(e, entry, eax=0, ebx=0, esi=0, edi=0, ebp=0, edx=0):
    """emu.call sets EAX..ECX; a trampoline (outside every digested area)
    sets ESI, EDI, EBP and jumps to `entry`."""
    tramp = bytes([0xBE]) + esi.to_bytes(4, 'little') + bytes([0xBF]) + edi.to_bytes(4, 'little') \
        + bytes([0xBD]) + ebp.to_bytes(4, 'little') + bytes([0xE9]) \
        + ((entry - (TRAMP + 20)) & 0xFFFFFFFF).to_bytes(4, 'little')
    e.write(TRAMP, tramp)
    # a host write doesn't drop unicorn's translation of the old
    # trampoline: without the flush a second call in a case reran the first
    e.uc.ctl_flush_tb()
    return e.call(TRAMP, eax=eax, ebx=ebx, edx=edx, budget=5_000_000)


def build(e, seed, f, depth, row):
    e.write(PAGE[0], bytes(fill(seed, PAGE[1])))
    e.write(SCREEN[0], bytes(fill(seed ^ 0x5A5A5A5A, SCREEN[1])))
    e.write(TOP[0], bytes(fill(seed ^ 0x3C3C3C3C, TOP[1])))
    if f[0x40] == TEX:
        e.write(TEX, bytes(fill(seed ^ 0x77777777, 0x20000)))
    e.write(SHADES, bytes(fill(seed ^ 0x13131313, 0x10000)))
    for k, v in f.items():
        e.w32(PAGE[0] + k, v)
    e.w32(PAGE[0] + 0x800 + 8, depth)
    e.w32(0xCEA6C, row)


def main():
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 2000
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    setup(e)
    divisions(e)
    snap = dos.Snapshot(e, d)
    for n in range(count + 400 + 400 + 200 + 300 + 300 + 300 + 200):
        aim = n >= count
        lit = n >= count + 400
        if n == count:
            # the aim block: its own stream, after the random cases
            r = random.Random(int(sys.argv[3]) * 1000 + 1 if len(sys.argv) > 3 else 1001)
        if n == count + 400:
            # block 2, the lit drawer: its own stream
            r = random.Random(int(sys.argv[3]) * 1000 + 2 if len(sys.argv) > 3 else 1002)
        if n == count + 800:
            # block 3, the falloff test's edge: its own stream
            r = random.Random(int(sys.argv[3]) * 1000 + 3 if len(sys.argv) > 3 else 1003)
        if n == count + 1000:
            # block 4, the lit textured drawer: its own stream
            r = random.Random(int(sys.argv[3]) * 1000 + 4 if len(sys.argv) > 3 else 1004)
        if n == count + 1300:
            # block 5, the 64 x 64 drawers: its own stream
            r = random.Random(int(sys.argv[3]) * 1000 + 5 if len(sys.argv) > 3 else 1005)
        if n == count + 1600:
            # block 6, the set-up drawers: its own stream
            r = random.Random(int(sys.argv[3]) * 1000 + 6 if len(sys.argv) > 3 else 1006)
        if n == count + 1900:
            # block 7, the set-up drawers aimed: its own stream
            r = random.Random(int(sys.argv[3]) * 1000 + 7 if len(sys.argv) > 3 else 1007)
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        tex = None
        six = n >= count + 1600
        tile = n >= count + 1300 and not six
        if six:
            lit = False
            drawer, f, depth, row, dst, cnt, x, g, gen, rows, P, comp = \
                setup_aim(r) if n >= count + 1900 else setup_case(r)
        elif tile:
            lit = False
            drawer, f, depth, row, dst, cnt, x = tile_case(r)
        elif n >= count + 1000:
            drawer, f, depth, row, dst, cnt, x, lights, g, gen, rows, tex = texlit_case(r)
        elif lit:
            drawer, f, depth, row, dst, cnt, x, lights, g, gen, rows = \
                falloff_case(r) if n >= count + 800 else lit_case(r)
        else:
            drawer, f, depth, row, dst, cnt, x = aimed(r) if aim else case(r, False)
        build(e, seed, f, depth, row)
        extra = ''
        try:
            if six:
                e.write(LIGHTS, bytes(fill(seed ^ 0x2B2B2B2B, 0x10000)))
                e.write(GEN, bytes(fill(seed ^ 0x4D4D4D4D, 0x400)))
                e.write(AREA[0], bytes(fill(seed ^ 0x19191919, AREA[1])))
                for a in GLOBALS:
                    e.w32(a, g[a])
                e.w32(0x136909, gen)
                for a, v in zip((0x155944, 0x15599B, 0x155A4B) + tuple(TEX_ROWS), rows + rows):
                    e.w32(a, v)
                for a, v in P:
                    e.w32(a, v)
                extra = ' | %s %x %s | %s' % (' '.join('%x' % g[a] for a in GLOBALS), gen,
                                              ' '.join('%x' % v for v in rows),
                                              ' '.join('%x:%x' % av for av in P))
                # every case: digested, and not restored between cases
                e.write(POOLDST[0], bytes(fill(seed ^ 0x6E6E6E6E, POOLDST[1])))
                if comp:
                    pn, pool, rec, texoff, mask = comp
                    extra += ' | %x %x %x %x %x' % comp
                    e.w32(0x15C150, pool)
                    e.w32(0x15C158, pn)
                    e.w32(SLOT + 2, rec)
                    e.w32(rec + 0xE, texoff)
                    e.w32(REC6 + 0xA, call(e, COMPILE, eax=SLOT, edx=mask))
                else:
                    extra += ' | -'
            elif lit:
                e.write(LIGHTS, bytes(fill(seed ^ 0x2B2B2B2B, 0x10000)))
                e.write(GEN, bytes(fill(seed ^ 0x4D4D4D4D, 0x400)))
                for a in GLOBALS:
                    e.w32(a, g[a])
                e.w32(0x136909, gen)
                for a, v in zip(TEX_ROWS if tex else (0x155944, 0x15599B, 0x155A4B), rows):
                    e.w32(a, v)
                extra = ' | %d %s %x %s' % (lights, ' '.join('%x' % g[a] for a in GLOBALS), gen,
                                            ' '.join('%x' % v for v in rows))
                if tex:
                    pn, pool, rec, texoff, mask = tex
                    extra += ' | %x %x %x %x %x' % tex
                    e.write(POOLDST[0], bytes(fill(seed ^ 0x6E6E6E6E, POOLDST[1])))
                    e.w32(0x15C150, pool)
                    e.w32(0x15C158, pn)
                    e.w32(SLOT + 2, rec)
                    e.w32(rec + 0xE, texoff)
                    e.w32(PAGE[0] + 0x44, call(e, COMPILE, eax=SLOT, edx=mask))
                call(e, MAKERS[lights], edi=PAGE[0])
            if not tex or e.u32(PAGE[0] + 0x44):
                call(e, drawer, eax=PAGE[0], ebx=x, esi=PAGE[0] + 0x800, edi=dst, ebp=cnt)
            out = 'ok'
        except emu.Fault as x_:
            out = 'fault'
            if os.environ.get('RENDERTEX_WHY'):
                sys.stderr.write('%d %x %s eip=%x\n' % (n, drawer, x_, e.uc.reg_read(emu.UC_X86_REG_EIP)
                                                        if hasattr(emu, 'UC_X86_REG_EIP') else 0))
        except emu.Hang:
            out = 'hang'
        if lit:
            extra += ' | %08x %08x' % (fnv(e.read(GEN, 0x400)), fnv(e.read(*TEMPLATES)))
            if tex:
                extra += ' | %08x %08x %x %x %x' % (fnv(e.read(*POOLDST)), fnv(e.read(*PIXTMPL)), e.u32(0x15C158),
                                                  e.u8(0x132F58), e.u32(PAGE[0] + 0x44))
        if os.environ.get('RENDERTEX_DUMP') == str(n):
            # a debugging aid: the original's screen area for this case
            open(os.environ['RENDERTEX_DUMP_TO'], 'wb').write(e.read(*SCREEN))
        digs = '%08x %08x %08x %08x' % (fnv(e.read(*SCREEN)), fnv(e.read(*TOP)), fnv(e.read(*CODE)),
                                        fnv(e.read(*PAGE)))
        if tile:
            extra += ' | %08x' % fnv(e.read(*CODE2))
        if six:
            extra += ' | %08x %08x %08x %08x %08x %08x %08x' % (
                fnv(e.read(*AREA)), fnv(e.read(GEN, 0x400)), fnv(e.read(*TEMPLATES)), fnv(e.read(*SETCODE)),
                fnv(e.read(*GLOB)), fnv(e.read(*POOLDST)), fnv(e.read(*CODE2)))
        print('%d %x%s | %x | %s | %x %x | %x %x %x | %s | %s%s' % (
            n, seed, ' s' if six else ' a' if aim else '', drawer, ' '.join('%x' % f[k] for k in FIELDS), depth, row, dst, cnt, x,
            out, digs, extra))


if __name__ == '__main__':
    main()
