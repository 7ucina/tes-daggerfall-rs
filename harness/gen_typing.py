"""The text field's frame 8C5C9 (src/textfield.rs, tests/typing.rs): the
field's text drawn at [195F36]/[195F38] with its cursor (a line, 1531F0,
while the BIOS clock's bit 2 is set), then a key read (8C462: XnGine's
last key 1427A8 through its key tables, else the arrows' scan entries)
and the edit (8C6E9: backspace, delete, the arrows, home, end, enter's
atoi, escape's text put back, a character inserted while it fits), on
the scene session (harness/scene.py: Privateer's Hold, its fonts loaded).

Each case restores the session, fills the screen (fill.py), sets the
field up with 8C566 on a text in CASE_TEXT and sets the frame's inputs:
the field's x and y, its length (within the text or past it) and room,
digits only, the colour, the cursor's blink, the shift bits, and per
frame XnGine's last key and the arrows' scan entries; then runs 1 to 3
frames (12B3ED, the mouse shown, noted rather than run).

    gen_typing.py FALL.EXE GAME_DIR [seed [count]]

Line: case N | TEXT(hex) N X Y LEN ROOM DIGITS COLOUR BLINK SHIFT FILL
      frames K:L:R:H:E,... | ok | answers A,... mouse M | <digests>
(K the last key's scan code, L R H E the left, right, home and end scan
entries; `| fault | ...` with the same fields, the state as the fault
left it, where the original faults; `| hang ...` where it runs out of
budget). Digests: the screen,
CASE_TEXT's 100h bytes, the kept text 190B44 (A0h), and the field's and
XnGine's state (STATE)."""
import os
import random
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fill, fnv  # noqa: E402
from scene import Scene  # noqa: E402

BUDGET = 200_000_000
CASE_TEXT = 0x300000
STATE = [(0x1A9AAC, 6), (0x195B94, 4), (0x195B8C, 4), (0x142307, 1), (0x12B508, 1), (0x142928, 2),
         (0x14292C, 2), (0x188A9B, 8), (0x188AA3, 1), (0x188ACC, 1)]
LETTERS = b'abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,-'
# scan codes: letters and digits, space, backspace, enter, escape, delete,
# the arrows, home, end, and none
KEYS = [0x1E, 0x30, 0x2E, 0x20, 0x12, 0x02, 0x03, 0x0B, 0x39, 0x0E, 0x1C, 0x01, 0x53, 0x4B, 0x4D,
        0x47, 0x4F, 0x0C, 0x34, 0x00, 0x00, 0x3B, 0x2A]
# the editor's third stream: characters, backspace and delete
EDIT_KEYS = [0x1E, 0x30, 0x2E, 0x20, 0x12, 0x02, 0x03, 0x0B, 0x39, 0x0C, 0x34, 0x0E, 0x0E, 0x0E, 0x53,
             0x53]


def case(rng):
    k = rng.choice([0, 1, 3, 8, 20, 40])
    text = bytes(rng.choice(LETTERS) for _ in range(k)) + b'\0'
    n = rng.choice([0x10, 0x20, 0x40, 0xA0, rng.randrange(1, 0x30)])
    x = rng.choice([4, 20, 100, 200, 280, rng.randrange(0, 320)])
    y = rng.choice([10, 50, 100, 150, rng.randrange(0, 192)])
    length = rng.choice([None, None, 0, k, rng.randrange(0, k + 1), k + 3])
    room = rng.choice([None, None, 0, k, k + 1, rng.randrange(0, 0x40)])
    digits = int(rng.random() < 0.2)
    colour = rng.randrange(0x100)
    blink = int(rng.random() < 0.5)
    shift = rng.choice([0, 0, 1, 2, 3, 8])
    frames = []
    for _ in range(rng.choice([1, 1, 2, 3])):
        arrows = [int(rng.random() < 0.1) for _ in range(4)]
        frames.append([rng.choice(KEYS)] + arrows)
    return text, n, x, y, length, room, digits, colour, blink, shift, rng.randrange(1 << 32), frames


def main():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 400
    rng = random.Random(seed)
    s = Scene(exe, game)
    e = s.e
    mouse = []
    e.stub(0x12B3ED, lambda m: mouse.append(1))
    for n in range(count):
        c = case(rng)
        text, size, x, y, length, room, digits, colour, blink, shift, fseed, frames = c
        s.restore()
        mouse.clear()
        e.write(e.u32(0x143550), fill(fseed, 64000))
        e.write(CASE_TEXT, bytes(0x100))
        e.write(CASE_TEXT, text)
        e.call(0x8C566, eax=CASE_TEXT, edx=size)
        e.w16(0x195F36, x)
        e.w16(0x195F38, y)
        if length is not None:
            e.w16(0x1A9AAE, length)
        if room is not None:
            e.w16(0x1A9AAC, room)
        e.w8(0x1A9AB0, digits)
        e.w8(0x12B508, colour)
        e.w8(0x46C, (e.read(0x46C, 1)[0] & ~4) | blink << 2)
        e.w32(0x142388, shift)
        head = 'case %d | %s %x %x %x %s %s %x %x %x %x %x frames %s' % (
            n, text.hex(), size, x, y, '-' if length is None else '%x' % length,
            '-' if room is None else '%x' % room, digits, colour, blink, shift, fseed,
            ','.join(':'.join('%x' % v for v in f) for f in frames))
        answers = []
        outcome = 'ok'
        try:
            for f in frames:
                e.w8(0x142307, f[0])
                for a, v in zip((0x142353, 0x142355, 0x14234F, 0x142357), f[1:]):
                    e.w8(a, v)
                answers.append('%x' % (e.call(0x8C5C9, budget=BUDGET) & 0xFFFFFFFF))
        except emu.Hang as x:
            print('%s | hang %s' % (head, x), flush=True)
            continue
        except emu.Fault:
            # the state as the fault left it, compared like an ok case's
            outcome = 'fault'
        st = b''.join(e.read(a, k) for a, k in STATE)
        print('%s | %s | answers %s mouse %d | scr %08x text %08x kept %08x st %08x' % (
            head, outcome, ','.join(answers), len(mouse), fnv(s.screen()), fnv(e.read(CASE_TEXT, 0x100)),
            fnv(e.read(0x190B44, 0xA0)), fnv(st)), flush=True)


# The editor's own loop 8C2D7 (inpstr.c; src/textfield.rs `editor`, the
# town map's and the automap's find): a stream of its own (seed + 1000).
# Its calls are logged and do nothing (12B2EB the mouse hidden, 12B3ED
# shown, 144D00 the box cleared, CDD81 / CD308 / CD31A the frame's end);
# CD31A plants the next frame's last key (none left: escape's), so each
# case ends; the third stream's keys mostly end on enter instead. The cursor (1531F0, blinking on the BIOS clock's bit 5) and
# the text (5A54A) are drawn for real.
#
# Line: editor N | TEXT(hex) X Y W H ROOM DIGITS COLOUR BLINK SHIFT FILL
#       keys K,... [mc M] | ok R | calls | <digests as above> [mc D]
# (the third stream's: the checker's noting byte 188AAD and a digest of
# 188AB0..188AC0)
# (a fault: `| fault - | calls | ...`; a hang: `| hang ...`)
def editor(s, rng, n, esc, edit=False):
    e = s.e
    k = rng.choice([0, 1, 3, 8, 20, 40])
    text = bytes(rng.choice(LETTERS) for _ in range(k)) + b'\0'
    x = rng.choice([4, 20, 100, 200, 280, rng.randrange(0, 320), 0xFFF0])
    y = rng.choice([10, 50, 100, 150, rng.randrange(0, 192)])
    wd = rng.choice([0x12C, 0x40, rng.randrange(0, 320)])
    ht = rng.choice([9, 0x10, rng.randrange(0, 40)])
    room = rng.choice([0x32, 0x10, k, k + 1, 0, rng.randrange(0, 0x40), 0x10000 + rng.randrange(0x40)])
    digits = int(rng.random() < 0.15)
    colour = rng.randrange(0x100)
    blink = int(rng.random() < 0.5)
    shift = rng.choice([0, 0, 1, 2, 3])
    fseed = rng.randrange(1 << 32)
    if edit:
        # typing and erasing, then (mostly) enter
        nk = rng.choice([3, 6, 10, 16, 24])
        keys = [rng.choice(EDIT_KEYS) for _ in range(nk)] + ([0x1C] if rng.random() < 0.8 else [])
        # the memory checker's value noting on (188AADh = 1): A0AD9's
        # size lands in 188ABAh, which only escape's put-back overwrites
        mc = int(rng.random() < 0.5)
    else:
        nk = rng.choice([0, 1, 2, 4, 8, 15])
        keys = [rng.choice([kk for kk in KEYS if kk not in (0x4B, 0x4D, 0x47, 0x4F)]) for _ in range(nk)]
    s.restore()
    calls = []
    feed = list(keys)

    def log(name):
        def fn(m):
            if name == '144d00':
                calls.append('144d00 %x %x %x %x' % (m.reg('eax'), m.reg('edx'), m.reg('ebx'), m.reg('ecx')))
            elif name == 'cdd81':
                calls.append('cdd81 %x' % m.reg('eax'))
            else:
                calls.append(name)
            if name == 'cd31a':
                m.w8(0x142307, feed.pop(0) if feed else esc)
        return fn

    for a, name in ((0x12B2EB, '12b2eb'), (0x12B3ED, '12b3ed'), (0x144D00, '144d00'), (0xCDD81, 'cdd81'),
                    (0xCD308, 'cd308'), (0xCD31A, 'cd31a')):
        e.stub(a, log(name))
    e.write(e.u32(0x143550), fill(fseed, 64000))
    e.write(CASE_TEXT, bytes(0x100))
    e.write(CASE_TEXT, text)
    e.w8(0x1A9AB0, digits)
    e.w8(0x12B508, colour)
    e.w8(0x46C, (e.read(0x46C, 1)[0] & ~0x20) | blink << 5)
    e.w32(0x142388, shift)
    e.w8(0x142307, feed.pop(0) if feed else 0)
    head = 'editor %d | %s %x %x %x %x %x %x %x %x %x %x keys %s' % (
        n, text.hex(), x, y, wd, ht, room, digits, colour, blink, shift, fseed, ','.join('%x' % v for v in keys) or '-')
    if edit:
        e.w8(0x188AAD, mc)
        head += ' mc %x' % mc
    try:
        r = e.call(0x8C2D7, eax=CASE_TEXT, edx=x, ebx=y, ecx=wd, stack=[ht, room], budget=BUDGET)
        outcome = 'ok %x' % (r & 0xFFFFFFFF)
    except emu.Hang as h:
        print('%s | hang %s' % (head, h), flush=True)
        return
    except emu.Fault:
        outcome = 'fault -'
    st = b''.join(e.read(a, kk) for a, kk in STATE)
    print('%s | %s | %s | scr %08x text %08x kept %08x st %08x' % (
        head, outcome, ','.join(calls) or '-', fnv(s.screen()), fnv(e.read(CASE_TEXT, 0x100)),
        fnv(e.read(0x190B44, 0xA0)), fnv(st)) + (' mc %08x' % fnv(e.read(0x188AB0, 0x10)) if edit else ''),
          flush=True)


def editors():
    exe, game = sys.argv[1], sys.argv[2]
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 400
    rng = random.Random(seed + 1000)
    s = Scene(exe, game)
    # escape's scan code: the one the unshifted key table gives 1Bh for
    tables = s.e.u32(0x142393)
    esc = next(k + 1 for k in range(0x80) if s.e.read(tables + k, 1)[0] == 0x1B)
    for n in range(count // 4):
        editor(s, rng, n, esc)
    # a third stream (seed + 2000): edit-heavy key runs, most ending on
    # enter rather than the planted escape
    rng = random.Random(seed + 2000)
    for n in range(count // 4, count // 2):
        editor(s, rng, n, esc, True)


if __name__ == '__main__':
    main()
    editors()
