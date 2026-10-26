"""XnGine's span renderer, the back end of every 3D view (src/render.rs,
tests/render.rs): the span-list reset 12A4F0, the background fill
12A98B, the span loop 12A870 and the span drawers it can reach here -
the solid colour 155820 (its first call) / 155800, the span ends
12A860 and the row's end 12A949 - with the per-span hook 14D300.

The view is an S-buffer: each screen row has a list of spans (row head
F39F0 + row x 10h; span +0 next, +4 end x, +6 start x, +0Ch surface;
the list ends at the sentinel F39E0, whose next is itself), and each
surface (64h bytes) names its drawer at +3Ch. 12A870 draws rows
[142944] to 2 x [CEA34] - [142944] from the screen base [143550] and the
row table 142950, patching its own loop bounds and six drawer
immediates (155944.., from the per-row table 1218C0) as it goes.

Each case restores one booted session, fills the colour-dword table
149980 and the per-row table 1218C0 (zero after boot: XnGine's view
setup never ran), sets the view's globals, runs the real reset, builds
row lists the way the polygon pass would (spans from the pool at
[CEA70], surfaces from [CEA64], sorted and disjoint per row), and calls
12A870 with the case's mode. 6A319 (the profiling marker) is stubbed
and recorded. Unicorn's translations are flushed each case: the
renderer rewrites its own code.

Line: case seed [a] | top centre bottom heads width pitch base fill outline
sub refuse mode [and in the aim block: CEA54 147954 136911 136915] | spans | out eax | calls | patched dwords | digests:
the screen, the top 128 KB of memory, the renderer's code and data
C0000..170000, the scratch"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402

SCRATCH = (0x3A0000, 0x10000)
SCREEN = (0x3B0000, 0x11000)
TOP = (0x1FE0000, 0x20000)    # a screen placed against the top of memory
XN = (0xC0000, 0x170000 - 0xC0000)
SHADES = 0x3A0000          # 256-aligned shade tables, 16 of them
# where 12A870 writes into its own code and the drawers'
PATCHED = [0x12A931, 0x12A950, 0x12A963, 0x155944, 0x15599B, 0x155A4B, 0x156AC9, 0x156BAE, 0x156C59]
SOLID, SOLID_SET, ENDS = 0x155800, 0x155820, 0x12A860


# block 2: textured surfaces, their drawers (src/rendertex.rs) reached
# through the real span loop on gen_rendertex's set-up (the reciprocal
# table and the drawer sites XnGine's init patches)
TEXD = [0x155D20, 0x155F60, 0x155F70, 0x156460, 0x1566B4, 0x1566C4, 0x156E60, 0x157240]
TEX = 0x1D00000
TFIELDS = [0x18, 0x24, 0x28, 0x2C, 0x30, 0x34, 0x38, 0x4C, 0x50, 0x54, 0x58, 0x5C]


def sgn(r, bits):
    v = r.getrandbits(bits)
    return (v - (1 << bits) if r.random() < 0.5 else v) & 0xFFFFFFFF


def tex_case(r):
    """Block 2's case: a view whose surfaces are textured (one in eight
    solid), each with its texture fields and a depth base; a span's depth
    is its surface's base + start x 40h + row 100h."""
    view, (rows, surfaces) = case(r, False)
    surfaces = []
    fields = []
    for _ in range(r.randrange(1, 6)):
        drawer = r.choice(TEXD + [SOLID_SET])
        shade = SHADES + 0x100 * r.randrange(16)
        surfaces.append((drawer, shade, TEX if drawer != SOLID_SET else r.randrange(256)))
        fields.append([r.choice([0, r.getrandbits(32)]), sgn(r, 12), sgn(r, 12), r.getrandbits(32), sgn(r, 12),
                       sgn(r, 12), r.getrandbits(32), r.choice([0xFFFFFFFF, 0x3FFF3FFF, 0x7FFF7FFF, 0x0FFF0FFF]),
                       sgn(r, 16), sgn(r, 16), sgn(r, 12), sgn(r, 8), r.getrandbits(29)])
    rows = [(row, [(a, b, r.randrange(len(surfaces))) for a, b, _ in ss]) for row, ss in rows]
    return view, (rows, surfaces), fields


def fields_text(fields):
    return ','.join('/'.join('%x' % v for v in f) for f in fields)


def main():
    r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 1500
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    snap = dos.Snapshot(e, d)
    calls = []

    def marker(m):
        calls.append('6a319 %x' % m.reg('eax'))

    e.stub(0x6a319, marker)
    for n in range(count + 300 + 200):
        aim = n >= count
        if n == count:
            # the aim block (its own stream, after the random cases): the
            # globals the reset reads and clears planted (zero after boot),
            # and shade tables off a 256-byte boundary
            r = random.Random(int(sys.argv[3]) * 1000 + 1 if len(sys.argv) > 3 else 1001)
        if n == count + 300:
            # block 2, textured surfaces: its own stream
            r = random.Random(int(sys.argv[3]) * 1000 + 2 if len(sys.argv) > 3 else 1002)
        snap.restore()
        e.uc.ctl_flush_tb()
        seed = r.getrandbits(32)
        fields = None
        if n >= count + 300:
            aim = False
            view, spans, fields = tex_case(r)
            import gen_rendertex
            gen_rendertex.setup(e)
            e.write(TEX, bytes(fill(seed ^ 0x77777777, 0x20000)))
        else:
            view, spans = case(r, aim)
        build(e, seed, view, spans, fields)
        calls.clear()
        try:
            eax = e.call(0x12a870, eax=view[11], budget=50_000_000)
            out = 'ok %x' % (eax & 0xffffffff)
        except emu.Fault:
            out = 'fault'
        except emu.Hang:
            out = 'hang'
        if os.environ.get('RENDER_DUMP') == str(n):
            # a debugging aid: the original's top 128 KB for this case
            open(os.environ['RENDER_DUMP_TO'], 'wb').write(e.read(*TOP))
        patched = ' '.join('%x' % e.u32(a) for a in PATCHED)
        digs = '%08x %08x %08x %08x' % (fnv(e.read(*SCREEN)), fnv(e.read(*TOP)), fnv(e.read(*XN)),
                                        fnv(e.read(*SCRATCH)))
        print('%d %x%s | %s | %s | %s | %s | %s | %s%s' % (
            n, seed, ' a' if aim else '', ' '.join('%x' % v for v in view), spans_text(spans), out, ' ; '.join(calls) or '-', patched, digs,
            ' | ' + fields_text(fields) if fields else ''))


def case(r, aim=False):
    """A view and its row lists: [(row, [(start, end, surface index)])],
    surfaces [(drawer, shade table, colour)]."""
    top = r.choice([0, 0, 1, r.randrange(20)])
    centre = top + r.choice([1, 2, r.randrange(1, 60), r.randrange(1, 100 - top // 2)])
    drawn = 2 * centre - top
    bottom = r.choice([drawn, drawn, top + 1, min(200, top + r.randrange(1, 200))])
    heads = max(drawn, bottom, r.choice([0, 0, r.randrange(201)]))
    heads = min(heads, 200)
    width = r.choice([0x140, 0x140, 0x140, r.randrange(1, 0x141), r.randrange(8, 64)])
    pitch = r.choice([0x140, 0x140, width, width + r.randrange(16)])
    base = SCREEN[0]
    if r.random() < 0.04:
        # the screen running past the top of memory: the original faults
        # in a fill or a drawer's store
        base = 0x2000000 - r.randrange(pitch, min(0x20000, pitch * (drawn - top) + 1) + 1)
    view = [top, centre, bottom, heads, width, pitch, base, r.randrange(256), r.randrange(256),
            r.getrandbits(32), r.choice([0, 0, 0, 0, 0, 0, 0, 0, 0, 1]),
            r.choice([0, 0, 0, 2, 1, 3, r.getrandbits(32)])]
    if aim:
        # [CEA54], [147954], [136911] (its low byte, under 0, inside and
        # over 0..3F00h), [136915]
        view += [r.getrandbits(32), r.getrandbits(32),
                 r.choice([r.getrandbits(32), r.randrange(0x4000), 0x3f00, 0x3eff, 0x3fff, 0x4000, 0xff,
                           0xffffff00, 0x80000000]),
                 r.getrandbits(32)]
    surfaces = []
    for _ in range(r.randrange(1, 9)):
        drawer = r.choice([SOLID_SET, SOLID_SET, SOLID, ENDS])
        colour = r.getrandbits(32) if drawer == SOLID else r.randrange(256)
        shade = SHADES + 0x100 * r.randrange(16)
        if aim:
            shade += r.randrange(1, 0x100)
        surfaces.append((drawer, shade, colour))
    rows = []
    for row in range(top, max(drawn, bottom)):
        xs = sorted(r.sample(range(width + 1), min(width + 1, 2 * r.choice([0, 1, 1, 2, 3, r.randrange(12)]))))
        if r.random() < 0.1 and xs:
            xs = [0, width] if r.random() < 0.5 else xs   # a span the row's width
        ss = []
        for i in range(0, len(xs) - 1, 2):
            ss.append((xs[i], xs[i + 1], r.randrange(len(surfaces))))
        if r.random() < 0.15 and ss:
            # touching spans (one's end the next's start) and empty spans
            a, b, s = ss[-1]
            ss.append((b, b + (1 if b < width else 0), r.randrange(len(surfaces))))
        rows.append((row, ss))
    return view, (rows, surfaces)


def spans_text(spans):
    rows, surfaces = spans
    sf = ','.join('%x/%x/%x' % s for s in surfaces)
    rs = ','.join('%x:%s' % (row, '.'.join('%x-%x-%x' % s for s in ss)) for row, ss in rows if ss)
    return '%s ; %s' % (sf, rs or '-')


def build(e, seed, view, spans, fields=None):
    """The case's view and row lists (tests/render.rs builds the same)."""
    top, centre, bottom, heads, width, pitch, base, fillc, outline, sub, refuse, mode = view[:12]
    rows, surfaces = spans
    e.write(SCRATCH[0], bytes(fill(seed, SCRATCH[1])))
    e.write(SCREEN[0], bytes(fill(seed ^ 0x5A5A5A5A, SCREEN[1])))
    e.write(TOP[0], bytes(fill(seed ^ 0x3C3C3C3C, TOP[1])))
    t = fill(seed ^ 0x1234567, 0x400 + 0x1000)
    e.write(0x149980, bytes(t[:0x400]))
    e.write(0x1218C0 - 0x800, bytes(t[0x400:]))
    for i in range(200):
        e.w32(0x142950 + 4 * i, pitch * i)
    e.w32(0x143550, base)
    e.w32(0x142930, pitch)
    e.w32(0x142934, heads)
    e.w32(0x142944, top)
    e.w32(0x142948, width)
    e.w32(0x14294C, bottom)
    e.w32(0xCEA34, centre)
    e.w8(0x12B504, fillc)
    e.w8(0x12B508, outline)
    e.w32(0x12A931, sub)
    e.w8(0x132F58, refuse)
    e.w32(0xCEA58, 0x14D300)
    if len(view) > 12:
        e.w32(0xCEA54, view[12])
        e.w32(0x147954, view[13])
        e.w32(0x136911, view[14])
        e.w32(0x136915, view[15])
    e.call(0x12a4f0, budget=1_000_000)
    srec = []
    for i, (drawer, shade, colour) in enumerate(surfaces):
        s = e.u32(0xCEA64)
        e.w32(0xCEA64, s + 0x64)
        e.w32(s + 0x3C, drawer)
        e.w32(s + 0x14, shade)
        e.w32(s + 0x40, colour)
        if fields:
            for o, v in zip(TFIELDS, fields[i]):
                e.w32(s + o, v)
        srec.append(s)
    for row, ss in rows:
        prev = 0xF39F0 + 16 * row
        for start, end, k in ss:
            sp = e.u32(0xCEA70)
            e.w32(0xCEA70, sp + 16)
            e.w32(prev, sp)
            e.w16(sp + 4, end)
            e.w16(sp + 6, start)
            e.w32(sp + 0xC, srec[k])
            if fields:
                e.w32(sp + 8, (fields[k][12] + start * 0x40 + row * 0x100) & 0xFFFFFFFF)
            prev = sp
        e.w32(prev, 0xF39E0)


if __name__ == '__main__':
    main()
