"""Whole turns of main's loop (101BE back to 101BE: the frame 1025B with
the HUD and the 3D view, the compass, CE7BB, the input 425F2, the palette)
on the scene session (harness/scene.py), as the Engine plays them
(Engine::scene_at then Engine::turn, tests/turns.rs).

Each block starts from a scene (Privateer's Hold for `count` turns,
then outdoors near Privateer's Hold and in a town (region 23), each for
`count`; then 32 turns each of rain outdoors, snow in the town and the
dungeon with the view the whole screen) and runs its turns in a row on it, each turn's input written first exactly as
the Engine's apply_input writes it (the scan table, the mouse buttons and
motion, a BIOS tick, eight of XnGine's timer counts). Only what stands for
hardware is stubbed on both sides - Engine::turn answers the same
addresses by default: 12B47E and 12B136 (the mouse driver's motion and
its buttons and place: the Engine's input writes those itself, as the
turn's input here does), CDD81 (the palette to the
DAC, waits on the retrace), 13A52 (a screenshot), C7F00 (a DOS time
slice), 2B5EF (qcom's debug window). A screen's spin on a key of the
scan table (`cmp byte [key], 0; jne` to itself, 31 of them) has the key
let go at once, the keyboard interrupt's part, as the Engine's defaults
do without a front end's feed.

    gen_turns.py FALL.EXE GAME_DIR [seed [count]]   (the seed is unused:
                                                     the script is fixed)

Lines:
  start REGION LOCATION d|t   (or `start z` for Z.CFG's own)
  setup | dg <digest>         (DGROUP as the scene left it)
  poke ADDR SIZE VALUE        (hex: written after the set-up, both sides:
                               a forced weather, the view's size)
  turn N | keys.. buttons dx dy | ok | screen <digest> dg <digest>
`dg`: DGROUP 170000..1B6000, the C runtime's start-up stack 1B53D8..1B5520
(residue) zeroed. A fault, exit or hang ends the block:
  turn N | ... | fault ...  /  exit ...  /  hang"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402
from unicorn import UC_HOOK_CODE, UcError  # noqa: E402
from unicorn.x86_const import UC_X86_REG_EFLAGS  # noqa: E402

BUDGET = 400_000_000
KEYS, BUTTONS, MOTION = 0x142308, 0x152A30, 0x152A20
MOUSE = 0x12AC00
TICKS, XN_TICKS = 0x46C, 0x1A3F40
DG, DG_END = 0x170000, 0x1B6000
STUBS = (0x12b47e, 0x12b136, 0xcdd81, 0x13a52, 0xc7f00, 0x2b5ef)

# the scripted input, turn by turn (repeating): (scan codes, buttons, dx, dy)
SCRIPT = [((), 0, 0, 0), ((), 0, 0, 0), ((0x48,), 0, 0, 0), ((0x48,), 0, 0, 0),
          ((0x4b,), 0, 0, 0), ((), 0, 12, 0), ((0x4d, 0x48), 0, -8, 3), ((), 0, 0, 0),
          # walking on, a turn, the character sheet (F5) up and Escape, the
          # logbook (L) up and Escape
          ((0x48,), 0, 0, 0), ((0x48,), 0, 0, 0), ((0x4d,), 0, 0, 0), ((0x48,), 0, 0, 0),
          ((), 0, 0, 0), ((0x3f,), 0, 0, 0), ((), 0, 0, 0), ((0x01,), 0, 0, 0),
          ((), 0, 0, 0), ((0x26,), 0, 0, 0), ((), 0, 0, 0), ((0x01,), 0, 0, 0),
          # swings: the right button held, the mouse across and down
          ((), 0, 0, 0), ((), 2, 0, 0), ((), 2, 24, 0), ((), 2, -24, 0),
          ((), 2, 0, 18), ((), 0, 0, 0), ((), 2, 30, 4), ((), 0, 0, 0),
          # the spellbook (Backspace), Enter on its spell, Escape
          ((0x0e,), 0, 0, 0), ((), 0, 0, 0), ((0x1c,), 0, 0, 0), ((), 0, 0, 0),
          ((0x01,), 0, 0, 0), ((), 0, 0, 0), ((), 0, 0, 0), ((), 0, 0, 0),
          # walking back, running (Shift), turning with the mouse, a jump
          ((0x50,), 0, 0, 0), ((0x50,), 0, 0, 0), ((0x2a, 0x48), 0, 0, 0), ((0x2a, 0x48), 0, 0, 0),
          ((), 0, -16, 0), ((), 0, -16, 0), ((0x48,), 0, 0, 0), ((0x39,), 0, 0, 0),
          ((), 0, 0, 0), ((0x48, 0x4b), 0, 0, 0), ((0x48, 0x4b), 0, 0, 0), ((0x48,), 0, 0, 0),
          ((0x48,), 0, 0, 0), ((), 0, 0, -6), ((), 0, 0, 6), ((), 0, 0, 0),
          ((0x50, 0x4d), 0, 0, 0), ((0x48,), 0, 0, 0), ((0x48,), 0, 0, 0), ((), 2, 10, 10),
          ((), 0, 0, 0), ((0x48,), 0, 0, 0), ((0x48,), 0, 0, 0), ((), 0, 0, 0),
          ((0x4b,), 0, 0, 0), ((0x4b,), 0, 0, 0), ((0x48,), 0, 0, 0), ((), 0, 0, 0)]
# the starts, their turns (None: the count given) and what's poked after
# the set-up (a function of the emulator giving (address, size, value)s)
FORCED = 0x18F08C           # a region's forced weather: the kind + 1


def rain(e):
    return [(FORCED + 17 * 0x50, 1, 6)]


def snow(e):
    return [(FORCED + 23 * 0x50, 1, 5)]


def whole(e):
    # the view the whole screen (bit 0 of the settings word [195BF8]): the
    # compass drawn each turn, the weapon lower
    at = e.u32(0x195BF8)
    return [(at, 2, e.u16(at) | 1)]


STARTS = [(None, None, None), ((17, 179, 't'), None, None), ((23, 0, 't'), None, None),
          ((17, 179, 't'), 32, rain), ((23, 0, 't'), 32, snow), (None, 32, whole)]
# DGROUP's C runtime start-up stack: residue of the DOS start-up the
# Engine doesn't run (nothing reads it), zeroed in the digest
RESIDUE = (0x1B53D8, 0x1B5520)


# XnGine's keyboard handler (142840) as each key's change reaches it:
# the last key's scan code [142307] (0 at a key let go) and the shift,
# control and alt bits [142388]
LAST_KEY, SHIFTS = 0x142307, 0x142388
MODIFIERS = {0x1D: 8, 0x2A: 1, 0x36: 2, 0x38: 4}


def apply(e, keys, buttons, dx, dy):
    # what the handler does for the keys let go, then for those pressed
    # (as Engine::turn's apply_input)
    was = [e.read(KEYS + c, 1)[0] != 0 for c in range(0xC8)]
    for down in (False, True):
        for c in range(0xC8):
            if (c in keys) == down and was[c] != down:
                bit = MODIFIERS.get(c, 0)
                sh = e.u32(SHIFTS)
                e.w32(SHIFTS, sh | bit if down else sh & ~bit & 0xFFFFFFFF)
                e.w8(LAST_KEY, c if down else 0)
    for c in range(0xC8):
        e.w8(KEYS + c, int(c in keys))
    e.w8(BUTTONS, buttons & 1)
    e.w8(BUTTONS + 1, buttons >> 1 & 1)
    e.w8(MOUSE, buttons)
    e.w32(MOTION, dx & 0xFFFFFFFF)
    e.w32(MOTION + 4, dy & 0xFFFFFFFF)
    e.w32(TICKS, (e.u32(TICKS) + 1) & 0xFFFFFFFF)
    e.w32(XN_TICKS, (e.u32(XN_TICKS) + 8) & 0xFFFFFFFF)


def main():
    exe, game = sys.argv[1], sys.argv[2]
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 64
    first = 0
    for start, n, pokes in STARTS:
        n = count if n is None else n
        print('start z' if start is None else 'start %d %d %s' % start, flush=True)
        s = Scene(exe, game, start=start)
        block(s, n, first, pokes)
        s.e.close()   # each session's ~1 GB freed before the next (MEMCAP)
        first += n


def dgroup(e):
    """DGROUP with the residue zeroed."""
    dg = bytearray(e.read(DG, DG_END - DG))
    dg[RESIDUE[0] - DG:RESIDUE[1] - DG] = bytes(RESIDUE[1] - RESIDUE[0])
    return bytes(dg)


def spins(e):
    """(address, key byte) of each spin on a key of the scan table:
    `cmp byte [KEYS + code], 0` (80 3D addr 00) then a `jne` back to it."""
    code = e.read(0x10000, 0x150000 - 0x10000)
    out = []
    i = code.find(b'\x80\x3d')
    while i >= 0:
        key = int.from_bytes(code[i + 2:i + 6], 'little')
        if code[i + 6:i + 9] == b'\x00\x75\xf7' and KEYS <= key < KEYS + 0xC8:
            out.append((0x10000 + i, key))
        i = code.find(b'\x80\x3d', i + 1)
    return out


def block(s, count, first, pokes=None):
    """`count` turns in a row on `s`, after `pokes` (written after the
    set-up's digest, as `poke` lines); files (TURN_PNG) numbered from
    `first`, as tests/turns.rs numbers them."""
    e = s.e
    for a in STUBS:
        e.stub(a, lambda m: m.set_reg('eax', 0))
    state = {'head': 0}

    def at_head(uc, addr, size, _):
        state['head'] += 1
        if state['head'] >= 2:
            uc.emu_stop()

    e.uc.hook_add(UC_HOOK_CODE, at_head, begin=0x101be, end=0x101be)

    # the keyboard interrupt letting go of a key a screen spins on (`cmp
    # byte [key], 0; jne` to itself): at once, as the Engine's defaults
    # do without a front end's feed
    def let_go(uc, addr, size, key):
        if e.u8(key):
            e.w8(key, 0)

    for at, key in spins(e):
        e.uc.hook_add(UC_HOOK_CODE, let_go, key, begin=at, end=at)
    e.uc.ctl_flush_tb()
    dg = dgroup(e)
    print('setup | dg %08x' % fnv(dg), flush=True)
    if os.environ.get('TURN_PNG'):
        with open('%s.s%d.dg' % (os.environ['TURN_PNG'], first), 'wb') as f:
            f.write(dg)
        with open('%s.pal' % os.environ['TURN_PNG'], 'wb') as f:
            f.write(bytes(s.dac))
    for a, size, v in (pokes(e) if pokes else []):
        e.write(a, v.to_bytes(size, 'little'))
        print('poke %x %x %x' % (a, size, v), flush=True)
    for n in range(count):
        keys, buttons, dx, dy = SCRIPT[n % len(SCRIPT)]
        apply(e, keys, buttons, dx, dy)
        head = 'turn %d | %s %d %d %d' % (n, ','.join('%x' % k for k in keys) or '-', buttons, dx, dy)
        esp = emu.STACK_TOP - 0x400
        for x, v in dict(eax=0, edx=0, ebx=0, ecx=0, esi=0, edi=0, ebp=esp + 0x58, esp=esp).items():
            e.set_reg(x, v)
        e.uc.reg_write(UC_X86_REG_EFLAGS, 0x202)
        e.fault = None
        e.exited = None
        state['head'] = 0
        e.begin_bound()
        try:
            e.uc.emu_start(0x101be, emu.RET_MAGIC, count=BUDGET)
        except UcError as x:
            print('%s | fault %s' % (head, e.fault or x), flush=True)
            return
        if e.exited is not None:
            print('%s | exit %s' % (head, ' '.join(s.log)), flush=True)
            return
        if state['head'] < 2:
            print('%s | hang' % head, flush=True)
            return
        print('%s | ok | screen %08x dg %08x' % (head, fnv(s.screen()), fnv(dgroup(e))), flush=True)
        if os.environ.get('TURN_PNG'):   # a debugging aid: the screen and DGROUP
            p = '%s.%d' % (os.environ['TURN_PNG'], first + n)
            s.png(p + '.png')
            with open(p + '.raw', 'wb') as f:
                f.write(s.screen())
            with open(p + '.dg', 'wb') as f:
                f.write(e.read(DG, DG_END - DG))
            with open(p + '.xn', 'wb') as f:   # XnGine's state
                f.write(e.read(0xC0000, 0xA0000))


if __name__ == '__main__':
    main()
