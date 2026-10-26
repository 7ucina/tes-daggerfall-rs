"""click.c's screens (the repair screen 75968, the daedra's 75BF2, the
generic menu 76826), the pick popup (7D24F set up, 75101 its frame with
392AD) and the rumour ticker 13C56 on a booted machine
(src/clickscreen.rs, src/ticker.rs, tests/clickscreen.rs):
gen_clickscreen.py FALL.EXE GAME_DIR [seed] [count].

Every case: the game's fonts (one current), the screen random, the clip
rectangle the whole screen, the mouse ([12AC00], x, y), the buttons held
from before ([196279]) and escape.
- repair / daedra / menu: the screen up or not ([196274]); up, its opener
  (758F0, 75B7A, 767A6 with a nonzero argument; the menu's a title of
  printable bytes) runs first (its calls not logged). The real pictures
  REPR01I0.IMG, DAED00I0.IMG, GNRC01I0.IMG answer 6CB53. The mouse often
  on a button's rectangle or its edges. The buttons' handlers are stubbed
  and logged, except each screen's close (75A75, 75CFF, 76952), which
  runs for real.
- popup: 7D24F with a list of strings (printable, under 28h bytes;
  PICK00I0.IMG answering 6CB53, or the picture already loaded), [1940D8]
  bit 0 (sorted) random; then perhaps the popup taken down (bit 2 of
  [1940D4]), the list scrolled or an entry selected; the handler [195AE4]
  0 or 74ABA (stubbed, logged with its EAX); [1A4C9C]; the spell maker's
  popup ([195B7C] 3817F, the slot [195F30]). The mouse on the list, its
  arrows or bar, or anywhere; the arrows and enter keys, the ticks. 74C10
  runs for real on an empty shelf.
- ticker: a text of printable bytes (now and then control bytes) at
  TEXT; [196474] in it or 0, [196470] anything from far right to far
  left, [178E54] a block from the allocator or 0 or 97979797h, [1940DA].

Stubbed and logged: 12B136 (the buttons let go: [12AC00] cleared), 6CB53,
the handlers. The spins on escape (75A83, 75D0D, 76970) are code hooks
that let it go and log "spin addr".

Line: clickscreen n op seed font | writes (open:arg where the opener ran,
popup:texts where 7D24F ran first) | calls | result | digests: the screen,
DGROUP, the colours, the scan codes, the heap, the mouse, the font's state.
"""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
r = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 900
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, PICS, FONTBASE, TEXTS = 0x1E00000, 0x1E10000, 0x1E50000, 0x1E60000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
NAMES = {0x1762dd: 'REPR01I0.IMG', 0x1762ea: 'DAED00I0.IMG', 0x176322: 'GNRC01I0.IMG', 0x176a1a: 'PICK00I0.IMG'}
IMGS = {a: open(os.path.join(ARENA2, n), 'rb').read() for a, n in NAMES.items()}
# each picture in its own 64K (the rest cleared)
AT = {a: PICS + 0x10000 * i for i, a in enumerate(sorted(NAMES))}
KEYS = 0x142308
SCREENS = {
    'repair': (0x758f0, 0x1a, 0x1875c0, 4, 0x75968),
    'daedra': (0x75b7a, 0x1b, 0x1875f0, 4, 0x75bf2),
    'menu': (0x767a6, 0x1c, 0x187620, 3, 0x76826),
}
BUTTONS = {k: [e.read(t + 0xc * i, 0xc) for i in range(n)] for k, (_, _, t, n, _) in SCREENS.items()}
CLOSES = (0x75a75, 0x75cff, 0x76952)
HANDLERS = sorted({int.from_bytes(b[8:12], 'little') for bs in BUTTONS.values() for b in bs} - set(CLOSES))
PICKED = 0x74aba
RUMOR_C = 0x1702cc

calls = []
for a in HANDLERS:
    e.record(a, '%x' % a, calls, regs=())
e.record(PICKED, '%x' % PICKED, calls, regs=('eax',))
e.record(0x6cb53, '6cb53', calls, regs=('eax', 'edx'), ret=lambda: AT.get(e.reg('eax'), 0))


def mouse(m):
    calls.append('12b136')
    m.w8(0x12ac00, 0)


e.stub(0x12b136, mouse)


def spin(uc, a, size, _):
    if e.u8(KEYS + 1) != 0:
        calls.append('spin %x' % a)
        e.w8(KEYS + 1, 0)


for a in (0x75a83, 0x75d0d, 0x76970):
    e.uc.hook_add(emu.UC_HOOK_CODE, spin, begin=a, end=a)


def near(lo, hi):
    """A coordinate on an edge of [lo, hi], one inside it, or within."""
    inner = r.randrange(min(lo, hi), max(lo, hi) + 1)
    return r.choice([lo, lo + 1, hi - 1, hi, inner, inner, inner]) & 0xffff


def printable(n, ctrl=False):
    if ctrl:
        return bytes(r.choice([r.randrange(1, 0x20), r.randrange(0x20, 0x100)]) for _ in range(n))
    return bytes(r.randrange(0x20, 0x7f) for _ in range(n))


def case(n, aim=False):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    op = r.choice(['repair', 'daedra', 'menu', 'popup', 'popup', 'ticker', 'ticker'])
    font = r.choice([4, 4, r.randrange(5)])
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    for a, img in IMGS.items():
        e.write(AT[a], img + bytes(0x10000 - len(img)))
    e.write(TEXTS, bytes(fill(seed ^ 3, 0x2000)))
    e.write(KEYS, bytes(0x100))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=font)
    e.w32(0x143550, SCREEN)
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    w(0x196279, 1, r.choice([0, 0, 0, 1]))
    w(0x12ac00, 1, r.choice([0, 1, 1, 1, 2, r.getrandbits(8)]))
    w(KEYS + 1, 1, 1 if r.random() < 0.2 else 0)
    run = None
    if op in SCREENS:
        opener, mode, _, _, run = SCREENS[op]
        w(0x195be8, 4, r.choice([0, 0x97979797]))
        # (aimed: now and then up with no picture loaded, 0 or freed)
        bare = aim and r.random() < 0.3
        w(0x196274, 1, mode if bare else r.choice([0, 0, mode ^ 1, r.getrandbits(8)]))
        w(0x196272, 1, r.getrandbits(8))
        if op == 'menu':
            title = TEXTS + 0x1000
            k = r.choice([0, 5, 12, 20, 30, r.randrange(60)])
            e.write(title, printable(k) + b'\0')
            writes.append('text:%x:%s' % (title, e.read(title, k + 1).hex()))
        if not bare and r.random() < 0.75:
            arg = r.choice([1, 0x10000, TEXTS + 0x1000]) if op != 'menu' else TEXTS + 0x1000
            mouse_was = e.u8(0x12ac00)
            try:
                e.call(opener, eax=arg)
            except emu.Fault:
                pass
            del calls[:]
            writes.append('open:%x' % arg)
            # (the opener waited the buttons out: pressed again)
            w(0x12ac00, 1, r.choice([mouse_was, 1, 1, 2, 0]))
            if aim and r.random() < 0.5:
                # the picture's header words past 7FFFh (not the width:
                # its rows would read far past the picture)
                pic = e.u32(0x195be8)
                if PICS <= pic < PICS + 0x40000:
                    for k in (0, 1, 3):
                        w(pic + 2 * k, 2, r.choice([e.u16(pic + 2 * k), r.getrandbits(16) | 0x8000, r.randrange(0xff80, 0x10000)]))
        b = r.choice(BUTTONS[op])
        x0, y0, x1, y1 = (int.from_bytes(b[i:i + 2], 'little', signed=True) for i in (0, 2, 4, 6))
        if r.random() < 0.75:
            x, y = near(x0, x1), near(y0, y1)
        else:
            x, y = r.randrange(320), r.randrange(200)
        w(0x12ac04, 2, x)
        w(0x12ac06, 2, y)
    elif op == 'popup':
        run = 0x75101
        w(0x195afc, 4, r.choice([0, 0, AT[0x176a1a]]))
        if aim and r.random() < 0.4:
            # wider than the screen: the popup's x below 0 (a signed word)
            w(0x195afc, 4, AT[0x176a1a])
            w(AT[0x176a1a] + 4, 2, r.randrange(0x142, 0x200))
        w(0x1940d8, 1, r.getrandbits(8))
        w(0x1940d4, 1, r.getrandbits(8) & 0xfb)
        cnt = r.choice([0, 1, 3, 5, 8, 9, 12, 20, r.randrange(40)])
        texts = TEXTS
        # (an empty string ends the list)
        s = b''.join(printable(r.choice([1, 1, 8, 15, 30, 39, r.randrange(1, 40)])) + b'\0' for _ in range(cnt)) + b'\0'
        e.write(texts, s)
        writes.append('popup:%s' % s.hex())
        try:
            e.call(0x7d24f, eax=texts)
        except emu.Fault:
            pass
        if r.random() < 0.1:
            w(0x1940d4, 1, e.u8(0x1940d4) & 0xfb)
        cnt = e.u16(0x195ff8 + 0x25)
        if cnt and r.random() < 0.5:
            rows = e.u16(0x195ff8 + 0x2b)
            first = r.choice([0, r.randrange(cnt), max(cnt - rows, 0)])
            w(0x195ff8 + 0x27, 2, first)
            w(0x195ff8 + 0x29, 2, r.choice([first, r.randrange(cnt), cnt - 1, cnt]))
        w(0x195ae4, 4, r.choice([0, PICKED, PICKED, PICKED]))
        w(0x1a4c9c, 1, r.choice([0, 1]))
        w(0x196118, 4, 0)
        w(0x195adc, 4, r.choice([0, 0x74c10, r.getrandbits(32)]))
        if aim and r.random() < 0.5:
            w(KEYS + 1, 1, 1)
        if r.random() < (0.5 if aim else 0.2):
            w(0x195b7c, 4, 0x3817f)
            w(0x195f30, 2, r.choice([0, 1, 5, r.getrandbits(16), r.randrange(0xfff0, 0x10000)]) if aim else r.randrange(10))
        else:
            w(0x195b7c, 4, r.choice([0, 0x56811]))
        g = [e.u16(0x195ff8 + 5 + 2 * k) for k in range(16)]
        g = [v - 0x10000 if v & 0x8000 else v for v in g]
        rects = [(g[0], g[1], g[0] + g[2] - 1, g[1] + g[3] - 1), (g[4], g[5], g[4] + g[6], g[5] + g[7]),
                 (g[8], g[9], g[8] + g[10], g[9] + g[11]), (g[12], g[13], g[12] + g[14], g[13] + g[15] - 1)]
        x0, y0, x1, y1 = r.choice(rects)
        if r.random() < 0.8:
            x, y = near(x0, x1), near(y0, y1)
        else:
            x, y = r.randrange(320), r.randrange(200)
        w(0x12ac04, 2, x)
        w(0x12ac06, 2, y)
        w(0x12ac02, 1, r.choice([0, 0, 1]))
        w(0x142350, 1, 1 if r.random() < 0.1 else 0)
        w(0x142358, 1, 1 if r.random() < 0.1 else 0)
        w(0x142324, 1, 1 if r.random() < 0.15 else 0)
        w(0x46c, 4, r.getrandbits(32))
        w(0x1a9ab4, 4, r.choice([e.u32(0x46c), e.u32(0x46c) - 4, r.getrandbits(32)]))
    else:
        run = 0x13c56
        ctrl = r.random() < 0.15
        k = r.choice([0, 1, 3, 10, 40, 80, 100, r.randrange(200)])
        e.write(TEXTS, printable(k, ctrl) + b'\0')
        writes.append('text:%x:%s' % (TEXTS, e.read(TEXTS, k + 1).hex()))
        w(0x196474, 4, r.choice([0, TEXTS, TEXTS + r.randrange(k + 1), TEXTS + k]))
        x = r.choice([0x140, 0x13f, r.randrange(0x141), r.randrange(-12, 4), r.randrange(-0x300, 0x500),
                      0, -1, -2, 0x140 - 4 * 0x50, 0x140 - 4 * 0x51, 0x140 - 4 * 0x50 - 1])
        if aim:
            x = r.choice([0x7fffffff, -0x80000000, r.randrange(-0x10000, 0x10000), 0x141, 0x142, 0x143, 0x144, 0x14c])
        w(0x196470, 4, x)
        owned = r.choice([0, 0, 0x97979797, 'block'])
        if owned == 'block':
            size = r.choice([0x10, 0x100])
            owned = e.call(0xa00af, eax=size, edx=RUMOR_C, ebx=0x30)
            writes.append('block:%x' % size)
        w(0x178e54, 4, owned)
        w(0x1940da, 1, r.getrandbits(8))
        # the checker's note of the copy's value (kept only while
        # [188AAD] is 1); the line buffer's old bytes
        w(0x188aad, 1, r.choice([0, 1]))
        e.write(0x1903a4, bytes(fill(seed ^ 5, 0x60)))
        writes.append('text:1903a4:%s' % e.read(0x1903a4, 0x60).hex())
        if r.random() < 0.3:
            # started first (13D2D, run for real)
            start = r.choice([TEXTS, TEXTS + r.randrange(k + 1)])
            e.call(0x13d2d, eax=start)
            writes.append('start:%x' % start)
    try:
        e.call(run, budget=200_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    except emu.Hang:
        result = 'hang'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(0x12ac00, 0x10)),
           fnv(e.read(0x12da00, 0x100))]
    print('clickscreen %d %s %x %d | %s | %s | %s | %s' % (
        n, op, seed, font, ' '.join(writes), ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random((int(sys.argv[3]) if len(sys.argv) > 3 else 1) * 1000 + 1)
for n in range(count, count + 150):
    case(n, True)
