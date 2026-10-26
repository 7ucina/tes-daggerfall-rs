"""The frame's five small routines on a booted machine (src/framemisc.rs,
tests/framemisc.rs): gen_framemisc.py FALL.EXE GAME_DIR [seed] [count].

Every case: the game's fonts (font 4 current), the screen random, the
clip rectangle the whole screen, a player block at PB ([195BE0]: random
bytes, the level +43h, the skills' values +9Dh and uses +9Fh, the gold
+85h) and a player object at POBJ ([195AA0]) holding nothing; then one of
- timers (2F992): the two times and flags around the game's minutes;
- levelup (3CFB9): its five conditions;
- ambience (76AF4): the area, [1962A1], rand's seed;
- pictures (30D02): the mode, the ten slots at 195A16 (filled or not),
  their records real pictures from ARENA2 (the small uncompressed IMGs),
  drawn for real (144FB4) over the screen;
- training (3CA57), mode 17h mostly, by its state: 4D2h (the guild's own
  menu [196271] or not, the fee [195D30] against the gold, the offered
  skills at [190DE4] (FFh-terminated), the names' buffer [195C44]: the
  popup opened for real, 7D24F with PICK00I0.IMG); 4D3h; 4D4h (the
  popup opened first, 7D24F run on the offered names, its calls not
  logged; then the mouse, keys and ticks as gen_clickscreen's popup, or
  the popup down; a pick runs 392AD, 7F1E3, 3D01C, 7D6AE for real); or
  another state.

Stubbed and logged: 3B1F3, 3F09F (EAX, EDX), 4AB2F, 69938 (EAX, EDX, EBX),
6CB53 (EAX, EDX; the picture's address), 12B136 (the buttons let go).
Aimed cases at the end (their own stream): the reads that fault - the
player block, a slot's record, the offered list, the names' buffer - at
the top of memory.

Line: framemisc n op seed | writes (a:size:v; img:at:NAME a picture
placed; bytes:at:hex; popup the popup opened on the names first) | calls
| result | digests: the screen, DGROUP, the colours, the scan codes, the
heap, the font's state, the player's block and object, the texts.
"""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import emu  # noqa: E402
import leakcheck  # noqa: E402
from fill import fill, fnv  # noqa: E402

e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
SEED = int(sys.argv[3]) if len(sys.argv) > 3 else 1
r = random.Random(SEED)
count = int(sys.argv[4]) if len(sys.argv) > 4 else 600
ARENA2 = os.path.join(sys.argv[2], 'ARENA2')

SCREEN, PICS, FONTBASE, TEXTS, PB, POBJ = 0x1E00000, 0x1E10000, 0x1E50000, 0x1E60000, 0x1E70000, 0x1E71000
FONTS = [open(os.path.join(ARENA2, 'FONT%04d.FNT' % i), 'rb').read() for i in range(5)]
POPUP_PIC = open(os.path.join(ARENA2, 'PICK00I0.IMG'), 'rb').read()
KEYS = 0x142308


def small_imgs():
    out = []
    for n in sorted(os.listdir(ARENA2)):
        if not n.upper().endswith('.IMG'):
            continue
        b = open(os.path.join(ARENA2, n), 'rb').read()
        if len(b) < 12 or len(b) > 0x1000:
            continue
        w, h = struct.unpack('<HH', b[4:8])
        if w and h and 12 + w * h == len(b) and w <= 64 and h <= 64:
            out.append(n)
    return out


IMGS = small_imgs()[:12]
IMG = {n: open(os.path.join(ARENA2, n), 'rb').read() for n in IMGS}

calls = []
for a, regs in [(0x3b1f3, ('eax',)), (0x3f09f, ('eax', 'edx')), (0x4ab2f, ('eax',)),
                (0x69938, ('eax', 'edx', 'ebx'))]:
    e.record(a, '%x' % a, calls, regs=regs, set_eax=0)
e.record(0x6cb53, '6cb53', calls, regs=('eax', 'edx'), ret=lambda: PICS)
# the pending step's (8B080) callees, and the routine a pick hands on to
for a, regs in [(0x7e0fb, ('eax',)), (0x7e14e, ('eax',)), (0x876ad, ('eax', 'edx', 'ebx', 'ecx')),
                (0x5abe6, ('eax',))]:
    e.record(a, '%x' % a, calls, regs=regs, set_eax=0)


def mouse(m):
    calls.append('12b136')
    m.w8(0x12ac00, 0)


e.stub(0x12b136, mouse)

PENDING_N = 240
NAMES = [b'Fireball', b'Heal', b'Light', b'Levitate', b'Shock', b'Open', b'Recall', b'Invisibility']


def pending(w, raw, writes):
    """8B080's state: the step [195B2C] (1 the Recall anchor, else a
    routine's address run on the popup's pick), the mode, the area and
    the anchor's places; a spell's popup opened first on a few names."""
    k = r.random()
    step = 1 if k < 0.45 else 0 if k < 0.5 else 0x5abe6
    w(0x195b2c, 4, step)
    w(0x196274, 1, r.choice([0, 0, 0, 8, 0x17, 2]))
    w(0x196271, 1, r.choice([1, 1, 0, 0, 2, 0xff]))
    w(0x1789fa, 1, r.choice([2, 2, 1, 3, 0, 0xff]))
    w(0x196268, 1, r.getrandbits(8))
    world = POBJ + 0x40
    w(0x195ac4, 4, world)
    w(world + 0x1b, 2, r.getrandbits(16))
    cam = POBJ + 0x80
    inner = POBJ + 0xc0
    w(0x195aa4, 4, cam)
    w(cam + 0x43, 4, inner if r.random() < 0.9 else 0x2000000 - r.choice([1, 0x1b, 0x1c]))
    w(inner + 0x1b, 4, r.getrandbits(32))
    raw(0x18de14, bytes(r.getrandbits(8) for _ in range(0x30)))
    w(0x18de20, 4, r.choice([0, 0, 1, 0x100, 0x10000]))
    w(0x196269, 1, r.getrandbits(8))
    for a in (0x1a99f8, 0x1a99fc, 0x1a9a00, 0x1a9a04):
        w(a, 4, r.getrandbits(32))
    w(0x1940d4, 1, (r.getrandbits(8) | 4) if r.random() < 0.85 else (r.getrandbits(8) & 0xfb))
    if step == 0x5abe6 and r.random() < 0.9:
        names = TEXTS
        picked = r.sample(NAMES, r.randrange(1, 6))
        blob = b''.join(n_ + b'\0' for n_ in picked) + b'\0'
        raw(names, blob)
        w(0x195c44, 4, names)
        try:
            e.call(0x7d24f, eax=names)
        except emu.Fault:
            pass
        del calls[:]
        writes.append('popup')
        cnt = e.u16(0x195ff8 + 0x25)
        if cnt and r.random() < 0.5:
            w(0x195ff8 + 0x29, 2, r.choice([0, r.randrange(cnt), cnt - 1]))
        g = [e.u16(0x195ff8 + 5 + 2 * k_) for k_ in range(4)]
        g = [v - 0x10000 if v & 0x8000 else v for v in g]
        if r.random() < 0.8:
            x = r.randrange(g[0], g[0] + max(g[2], 1))
            y = r.randrange(g[1], g[1] + max(g[3], 1))
        else:
            x, y = r.randrange(320), r.randrange(200)
        w(0x12ac04, 2, x)
        w(0x12ac06, 2, y)
        w(0x12ac00, 1, r.choice([0, 1, 1, 1, 2]))
        w(0x196279, 1, r.choice([0, 0, 1]))
        w(0x142324, 1, 1 if r.random() < 0.6 else 0)
        w(0x142350, 1, 1 if r.random() < 0.1 else 0)
        w(0x142358, 1, 1 if r.random() < 0.1 else 0)
        w(KEYS + 1, 1, 1 if r.random() < 0.1 else 0)
        w(0x46c, 4, r.getrandbits(32))
        w(0x1a9ab4, 4, r.choice([e.u32(0x46c), e.u32(0x46c) - 4, r.getrandbits(32)]))
        w(0x195b7c, 4, 0)


OPS = {'pending': 0x8b080, 'timers': 0x2f992, 'levelup': 0x3cfb9, 'ambience': 0x76af4, 'pictures': 0x30d02, 'training': 0x3ca57}


def near_top():
    return 0x2000000 - r.choice([1, 2, 4, 6, 0x10, 0x40, 0x9f, 0x100])


def case(n, aim=False, force=None):
    del calls[:]
    leakcheck.fresh(e, d)
    seed = r.getrandbits(32)
    op = r.choice(['timers', 'levelup', 'ambience', 'pictures', 'pictures', 'training', 'training', 'training'])
    if force is not None:
        op = force
    e.write(SCREEN, bytes(fill(seed ^ 1, 64000)))
    e.write(PICS, POPUP_PIC + bytes(0x40000 - len(POPUP_PIC)))
    e.write(TEXTS, bytes(fill(seed ^ 3, 0x2000)))
    e.write(PB, bytes(fill(seed ^ 4, 0x1000)))
    e.write(POBJ, bytes(0x100))
    e.write(KEYS, bytes(0x100))
    e.write(0x190484, bytes(0x100))
    for i in range(200):
        e.w32(0x142950 + 4 * i, 320 * i)
    e.w32(0x142930, 320)
    for i, v in enumerate((0, 0, 319, 199)):
        e.w32(0x142940 + 4 * i, v)
    e.call(0x12DB00)
    for i in range(5):
        e.write(FONTBASE + i * 0x4000, FONTS[i])
        e.w32(0x12DA54 + 4 * i, FONTBASE + i * 0x4000)
    e.call(0x12DB50, eax=4)
    e.w32(0x143550, SCREEN)
    writes = []

    def w(a, size, v):
        writes.append('%x:%d:%x' % (a, size, v & ((1 << (8 * size)) - 1)))
        e.write(a, (v & ((1 << (8 * size)) - 1)).to_bytes(size, 'little'))

    def raw(a, b):
        writes.append('bytes:%x:%s' % (a, b.hex()))
        e.write(a, b)

    w(0x195be0, 4, PB if not (aim and r.random() < 0.25) else near_top())
    w(0x195aa0, 4, POBJ)
    w(PB + 0x43, 1, r.choice([0, 1, 5, 8, 9, 10, 0x80, 0xff]))
    minutes = r.choice([0, 1, 100, 0x7fffffff, 0x80000000, r.getrandbits(32)])
    w(0x195bf4, 4, minutes)
    w(0x188aad, 1, r.choice([0, 1]))
    pre = []
    if op == 'timers':
        for t, f in ((0x195a0c, 0x1959fc), (0x195a78, 0x195a08)):
            w(t, 4, r.choice([0, minutes, minutes - 1, minutes + 1, r.getrandbits(32)]))
            w(f, 4, r.choice([1, r.getrandbits(32)]))
    elif op == 'levelup':
        # (half the time all but one condition met, or all)
        near_ = r.random() < 0.5
        w(0x1940d9, 1, r.choice([4, 4, 0, r.getrandbits(8)]) | (4 if near_ else 0))
        w(0x195b14, 4, r.choice([0, 0, 0, 1]))
        w(0x196274, 1, r.choice([0, 0, 0, 0x17]))
        w(0x19626f, 1, r.choice([0x10, 0x10, 0, 4]))
        if near_:
            k_ = r.randrange(5)
            bads = [(0x195b14, 4, 0, r.choice([1, 0x10000, 0x80000000])),
                    (0x196274, 1, 0, r.choice([0x17, 5, 1, 0xff])),
                    (0x19626f, 1, 0x10, r.choice([4, 0x11, 0x17, 0x90])),
                    (PB + 0x43, 1, r.randrange(9), r.choice([9, 10, 0x80])),
                    (0x1940d9, 1, 4, r.choice([0, 2, 0xfb]))]
            for i_, (a_, s_, good, bad) in enumerate(bads):
                w(a_, s_, bad if i_ == k_ and r.random() < 0.5 else good)
    elif op == 'ambience':
        w(0x1789fa, 1, r.choice([3, 3, 3, 1, 2, 4, 0xff]))
        w(0x1962a1, 1, r.choice([0, 0, 0, 1]))
        seed_ = r.getrandbits(32)
        if r.random() < 0.6:
            # a seed whose next rand() is under 20h: the sound's frame
            nxt = (r.choice([r.randrange(0x18), 0x13, 0x14]) << 16) | r.getrandbits(16) | (r.getrandbits(1) << 31)
            seed_ = ((nxt - 0x3039) * pow(0x41c64e6d, -1, 1 << 32)) & 0xffffffff
        w(0x1889f0, 4, seed_)
        w(0x195aa4, 4, r.getrandbits(32))
    elif op == 'pictures':
        w(0x196274, 1, r.choice([0, 0, 0, 0, 7]))
        for i in range(10):
            s = 0x195a16 + 10 * i
            filled = r.random() < 0.5
            w(s, 4, r.choice([1, 0x12345, 0x10000, r.getrandbits(32) | 1]) if filled else 0)
            rec = PICS + 0x10000 + 0x1000 * i
            name = r.choice(IMGS)
            writes.append('img:%x:%s' % (rec, name))
            e.write(rec, IMG[name])
            if r.random() < 0.15:
                # placed elsewhere on the screen (its own x, y unused) or
                # clipped at an edge: the record's width and height kept
                pass
            w(s + 4, 4, rec)
            w(s + 8, 2, r.getrandbits(16))
        if aim and r.random() < 0.5:
            i = r.randrange(10)
            w(0x195a16 + 10 * i, 4, 1)
            w(0x195a16 + 10 * i + 4, 4, near_top())
        elif aim:
            # a width or height past 7FFFh (zero-extended: drawn huge)
            i = r.randrange(10)
            w(0x195a16 + 10 * i, 4, 1)
            rec = e.u32(0x195a16 + 10 * i + 4)
            w(rec + r.choice([4, 6]), 2, r.choice([0x8000, 0x8001, 0xfff0, 0xffff]))
    elif op == 'pending':
        pending(w, raw, writes)
    else:
        state = r.choice([0x4d2, 0x4d2, 0x4d3, 0x4d4, 0x4d4, 0x4d4, 0x4d4, 0x4d4, 0x4d1, 0x4d5, r.getrandbits(32)])
        w(0x196274, 1, 0x17 if r.random() < 0.9 else r.choice([0, 0x16]))
        w(0x196272, 1, r.getrandbits(8))
        w(0x190c34, 4, state)
        w(0x196271, 1, r.choice([0, 0, 0, 2, 1, 3, 0xff]))
        fee = r.choice([0, 1, 50, 100, 400, 1000, 0x7fffffff, 0x80000000])
        w(0x195d30, 4, fee)
        w(PB + 0x85, 4, r.choice([fee, fee - 1, fee + 1, 0, 10000, r.getrandbits(32)]))
        k = r.choice([0, 1, 2, 3, 5, 8, 12] if state != 0x4d4 else [0, 1, 2, 3, 3, 5, 5, 8])
        # (0x27, 0x2d: past the table at 17B4C0, a word over 7FFFh)
        skills = [r.choice([r.randrange(0x23), r.randrange(0x23), r.randrange(0x23), r.randrange(0xff), 0x27, 0x2d])
                  for _ in range(k)]
        offered = TEXTS + 0x1800
        raw(offered, bytes(skills) + b'\xff')
        w(0x190de4, 4, offered if not (aim and r.random() < 0.3) else near_top())
        names = TEXTS
        w(0x195c44, 4, names if not (aim and r.random() < 0.3) else near_top())
        for s_ in set(skills):
            w(PB + s_ * 6 + 0x9d, 2, r.choice([0, 10, 49, 50, 51, 100, r.getrandbits(16)]))
            w(PB + s_ * 6 + 0x9f, 2, r.choice([0, 100, 19990, 0x7fff, r.getrandbits(16)]))
        w(0x1940d8, 1, r.getrandbits(8))
        w(0x1940d4, 1, r.getrandbits(8) & 0xfb)
        w(0x195afc, 4, r.choice([0, 0, PICS]))
        w(0x1889f0, 4, r.getrandbits(32))
        if state == 0x4d4 and r.random() < 0.85 and e.u32(0x190de4) == offered and e.u32(0x195c44) == names:
            # the popup opened first on the offered skills' names
            p = names
            for s_ in skills:
                nm = e.u32(0x17cc27 + 4 * s_)
                txt = e.read(nm, 0x40).split(b'\0')[0] if nm < 0x2000000 else b''
                e.write(p, txt + b'\0')
                p += len(txt) + 1
            e.write(p, b'\0')
            raw(names, e.read(names, p + 1 - names))
            try:
                e.call(0x7d24f, eax=names)
            except emu.Fault:
                pass
            del calls[:]
            writes.append('popup')
            if r.random() < 0.1:
                w(0x1940d4, 1, e.u8(0x1940d4) & 0xfb)
            cnt = e.u16(0x195ff8 + 0x25)
            if cnt and r.random() < 0.5:
                w(0x195ff8 + 0x29, 2, r.choice([0, r.randrange(cnt), cnt - 1]))
            g = [e.u16(0x195ff8 + 5 + 2 * k_) for k_ in range(4)]
            g = [v - 0x10000 if v & 0x8000 else v for v in g]
            if r.random() < 0.8:
                x = r.randrange(g[0], g[0] + max(g[2], 1))
                y = r.randrange(g[1], g[1] + max(g[3], 1))
            else:
                x, y = r.randrange(320), r.randrange(200)
            w(0x12ac04, 2, x)
            w(0x12ac06, 2, y)
            w(0x12ac00, 1, r.choice([0, 1, 1, 2]))
            w(0x196279, 1, r.choice([0, 0, 1]))
            w(0x142324, 1, 1 if r.random() < 0.7 else 0)
            w(0x142350, 1, 1 if r.random() < 0.1 else 0)
            w(0x142358, 1, 1 if r.random() < 0.1 else 0)
            w(KEYS + 1, 1, 1 if r.random() < 0.1 else 0)
            w(0x46c, 4, r.getrandbits(32))
            w(0x1a9ab4, 4, r.choice([e.u32(0x46c), e.u32(0x46c) - 4, r.getrandbits(32)]))
            w(0x195b7c, 4, 0)
    try:
        e.call(OPS[op], budget=50_000_000)
        result = 'ok'
    except emu.Fault:
        result = 'fault'
    dig = [fnv(e.read(SCREEN, 64000)), fnv(e.read(0x170000, 0x40000)), fnv(e.read(0x12b500, 0x10)),
           fnv(e.read(KEYS, 0x100)), fnv(e.read(0x1000000, d.arena - 0x1000000)), fnv(e.read(0x12da00, 0x100)),
           fnv(e.read(PB, 0x1100)), fnv(e.read(TEXTS, 0x2000))]
    print('framemisc %d %s %x | %s | %s | %s | %s' % (
        n, op, seed, ' '.join(writes) or '-', ' ; '.join(calls) or '-', result,
        ' '.join('%08x' % v for v in dig)), flush=True)


for n in range(count):
    case(n)
r = random.Random(SEED * 1000 + 1)
for n in range(count, count + 120):
    case(n, True)
# the pending step 8B080 (framemisc::pending), its own stream: the Recall
# anchor taken, missing or returned to (step 1), and a spell's pick popup
# (another step: the routine's address) answered or not
r = random.Random(SEED * 1000 + 2)
for n in range(count + 120, count + 120 + PENDING_N):
    case(n, False, 'pending')
