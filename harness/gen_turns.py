"""Whole turns of main's loop (101BE back to 101BE: the frame 1025B with
the HUD and the 3D view, the compass, CE7BB, the input 425F2, the palette)
on the scene session (harness/scene.py), as the Engine plays them
(Engine::scene_at then Engine::turn, tests/turns.rs).

Each block starts from a scene (Privateer's Hold for `count` turns,
then outdoors near Privateer's Hold and in a town (region 23), each for
`count`; then 32 turns each of rain outdoors, snow in the town and the
dungeon with the view the whole screen; then, with a character given
attributes (the booted one's are all 0), `count` turns outdoors resting
(the rest key, "until healed" clicked) and 32 in Privateer's Hold tired
out the first minute - passing out, its box shown and closed through the
frames fed inside the turn, `feed`; then `count` turns of a fight in
Privateer's Hold: stood by a random-monster marker, the weapon readied,
swinging; then a fall to the death, fed, through the dying's end 2FA97
and the death/load screen 50E3F to the intro's 3A3CE, where it stops;
the fight by the seventh marker; a house's door in the town clicked;
then 48 turns entering a house in the town by its front door under the
open spell, turning to the door inside and leaving by it, walking;
then 24 in the town, fed: a quick save (control and B) to slot 0 through
the save screen 7B222 and its name box, then escape, the options
screen's load button and slot 0 loaded back - the save screen's own
frames fed too, `SAVE_CODE`; then 56 in the town, fed with the view's
clicks kept (`feed view`): a general store's front door clicked (its
welcome box fed), turning to the door inside and leaving by it, walking;
then 83 there, fed so too: the store entered, through its vestibule's
inner door into the hall, and the person behind the shelf - the first
quest's giver, faction 1FEh - clicked on the head; then 16 in Privateer's
Hold with the automap opened twice by its key, its frames fed by `feed
seq` - the arrows, then escape - walking between; then 17 in the house
of the 48 entered and its own automap (26904 in a building) opened twice
so; then 60 in Privateer's Hold, fed: a quick save to slot 0, the fall
to the death, the death/load screen and main's restart into intro.c's
3A3CE - its main menu's L, the load screen loading slot 0 - and the
saved game played on; then 50 of a whole new game from main's restart:
the intro's main menu, a character's creation fed through generate.c,
the start quests and the tutorial's boxes; then 84 in Daggerfall (17,
1231) at the shop of the 116 (`buy`), fed with the view's clicks kept:
its clerk clicked and the menu's Talk button (769C6), in the
conversation the polite tone, "where is" a bank asked (OKAY twice: the
list, then the question), the second heading's first row asked so, then
GOODBYE and walking off; then 40 outdoors near Privateer's Hold: the
travel map's key, the whole map clicked in the region, a place on its
map (the journey's dialog), cautious and camping out, its begin button
(paid, the journey, the place entered), walking there)
and runs its turns in a row on it, each turn's input written first exactly as
the Engine's apply_input writes it (the scan table, the mouse buttons and
motion, a BIOS tick, eight of XnGine's timer counts). Only what stands for
hardware is stubbed on both sides - Engine::turn answers the same
addresses by default: 12B47E (the mouse driver's motion: the Engine's
input writes it itself, as the turn's input here does), CDD81 (the
palette to the DAC, waits on the retrace; in a fed block, inside the
message box's, the save screen's or automap.c's code, the next frame's
input taken), 13A52 (a screenshot),
C7F00 (a DOS time slice), 2B5EF (qcom's debug window), C1500 (the video
player: the death movie), A0040 where it clears the VGA page (game code in
this flat layout); IN 3DAh's retrace bit alternates read by read (the
palette fade's waits); and 12B136 (the
mouse driver's read) as the Engine's `mouse_read`: the turn's first read
finds the buttons as held, a later one let go (a fed block: the next
frame). A screen's spin on a key of the
scan table (`cmp byte [key], 0; jne` to itself, 31 of them) has the key
let go at once, the keyboard interrupt's part, as the Engine's defaults
do without a front end's feed.

    gen_turns.py FALL.EXE GAME_DIR [seed [count]]   (the seed is unused:
                                                     the script is fixed)

Lines:
  start REGION LOCATION d|t   (or `start z` for Z.CFG's own)
  setup | dg <digest>         (DGROUP as the scene left it)
  poke ADDR SIZE VALUE        (hex: written after the set-up, both sides:
                               a forced weather, the view's size, the
                               character)
  stop ADDR                   (the block ends at ADDR's entry: the turn
                               reaching it `bound ADDR | screen .. dg ..`,
                               compared there; the Engine's `stop_at`)
  feed                        (the frames shown inside the block's turns
                               - a modal loop's, a spin's, a held button's
                               wait - take Enter on the even ones and
                               nothing on the odd: the Engine's feed)
  feed view                   (as `feed`, but each turn's first mouse read
                               finds the turn's buttons - a click in the
                               view - not the next frame: `feed_view`)
  mouse at read               (after a `feed` line: each turn's mouse - the
                               buttons [12AC00], the cursor +4/+6 - written
                               at the turn's first mouse read 12B136, not
                               with its keys, as the int 33h driver gives
                               it: 812A0 keeps the last frame's buttons in
                               [196279] first; the Engine's `mouse_at_read`)
  feed seq A;B;..             (as `feed view`, but the k-th frame takes the
                               k-th entry's input, the list repeating:
                               hex scan codes joined by ',' or '-', then
                               '/B@X,Y' for buttons B held at X,Y and
                               '*N' for N frames, where given)
  turn N | keys.. buttons dx dy [x,y] | ok | screen <digest> dg <digest>
                              (x,y: the cursor put there, where given)
`dg`: DGROUP 170000..1B6000, the C runtime's start-up stack 1B53D8..1B5520
(residue) zeroed. A fault, exit or hang ends the block:
  turn N | ... | fault ...  /  exit ...  /  hang"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import emu  # noqa: E402
from fill import fnv  # noqa: E402
from scene import Scene  # noqa: E402
from unicorn import UC_HOOK_CODE, UC_HOOK_INSN, UcError  # noqa: E402
from unicorn.x86_const import UC_X86_INS_IN, UC_X86_REG_EFLAGS  # noqa: E402

BUDGET = int(os.environ.get('TURN_BUDGET', 400_000_000))   # (TURN_BUDGET: a debugging aid)
KEYS, BUTTONS, MOTION = 0x142308, 0x152A30, 0x152A20
MOUSE = 0x12AC00
TICKS, XN_TICKS = 0x46C, 0x1A3F40
DG, DG_END = 0x170000, 0x1B6000
STUBS = (0x12b47e, 0x13a52, 0xc7f00, 0x2b5ef)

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


PLAYER = 0x195BE0
BINDINGS = 0x195EB0


def character(e):
    # the scene's character is the booted data's (attributes 0, so a full
    # fatigue of 0 and passing out without end): attributes and their
    # maxima 50, fatigue full, health 40 of 100
    p = e.u32(PLAYER)
    out = [(p + 0x20 + 2 * i, 2, 50) for i in range(8)] + [(p + 0x30 + 2 * i, 2, 50) for i in range(8)]
    return out + [(p + 0x9B, 2, 100 << 6), (p + 0x7E, 2, 100), (p + 0x7C, 2, 40)]


def rest_script(e):
    # the rest key (action 0Ch's binding), then "until healed" (the rest
    # screen's middle button, 88h..B7h x 3Fh..56h) clicked, then resting
    k = e.u8(BINDINGS + 0xC)
    at = (0x9F, 0x4A)
    return ([((), 0, 0, 0), ((k,), 0, 0, 0), ((), 0, 0, 0), ((), 0, 0, 0, at), ((), 1, 0, 0, at),
             ((), 0, 0, 0, at)] + [((), 0, 0, 0)] * 58)


def exhausted(e):
    # a character (as `character`) at 5/64ths of fatigue, a minute's worth
    # of BIOS ticks (90) since game time was last brought up ([195C40]):
    # the first turn's minute tires it out, which in a dungeon is death
    out = character(e)
    p = e.u32(PLAYER)
    out = [x for x in out if x[0] != p + 0x9B] + [(p + 0x9B, 2, 5)]
    return out + [(0x195C40, 4, (e.u32(TICKS) - 90) & 0xFFFFFFFF)]


WORLD = 0x195AC4
CAMERA, PLAYER_OBJECT = 0x195AA4, 0x195AA0


def objects(e, keep):
    """The world's objects `keep(o)` holds for, in the world's own order."""
    out = []

    def walk(o):
        c = e.u32(o + 0x3F)
        while c and len(out) < 100000:
            if keep(c):
                out.append(c)
            walk(c)
            c = e.u32(c + 0x37)
    walk(e.u32(WORLD))
    return out


def random_monsters(e):
    """The world's random-monster markers (kind 22h, file 638Fh: +1Bh's
    low five bits 0Fh)."""
    return objects(e, lambda c: e.u8(c) == 0x22 and e.u16(c + 0x1B) & 0x1F == 0xF)


def fight(e, which=3):
    # a character (as `character`) at 10 health of 100, the camera and the
    # player's object stood 60h before a random-monster marker (the fourth,
    # `which`; TURN_MARKER overrides it; its +17h cleared), so the sweep
    # makes its creature at once and in front; the weapon readied
    p = e.u32(PLAYER)
    out = [x for x in character(e) if x[0] != p + 0x7C] + [(p + 0x7C, 2, 10)]
    marker = random_monsters(e)[int(os.environ.get('TURN_MARKER', which))]
    x, y, z = e.u32(marker + 7), e.u32(marker + 0xB), e.u32(marker + 0xF)
    out.append((marker + 0x17, 2, 0))
    for o in (e.u32(CAMERA), e.u32(PLAYER_OBJECT)):
        out += [(o + 7, 4, x), (o + 0xB, 4, (y - 0x28) & 0xFFFFFFFF), (o + 0xF, 4, (z + int(os.environ.get('TURN_DZ', '-60'), 16)) & 0xFFFFFFFF)]
    # the weapon readied ([1940D6] bit 40h: the right button swings)
    return out + [(0x1940D6, 1, e.u8(0x1940D6) | 0x40)]


def fight7(e):
    # the fight by the seventh marker: its creature opens a door and walks
    # off, the player stood in the open falls (234EB refuses each move:
    # nothing in reach) - the Engine's old stand-in grounded the player
    # there at turn 27
    return fight(e, 6)


def fall(e):
    # a character (as `character`) at 2 health, the camera and the
    # player's object lifted TURN_DY (hex) above where they stand: the
    # landing's damage kills
    p = e.u32(PLAYER)
    out = [x for x in character(e) if x[0] != p + 0x7C] + [(p + 0x7C, 2, 2)]
    dy = int(os.environ.get('TURN_DY', '100'), 16)
    for o in (e.u32(CAMERA), e.u32(PLAYER_OBJECT)):
        out.append((o + 0xB, 4, (e.u32(o + 0xB) - dy) & 0xFFFFFFFF))
    return out


VEHICLE = 0x195A98
DOOR_HEADING = 0x150


def door(e):
    # a character (as `character`) in the town (23, 0), turned (the
    # camera, the player's object, the view's +3) toward a house's door
    # (its face's texture archive 4Ah: building::door 7461D; this house
    # has no building record, so it says it has nothing of value)
    out = character(e)
    for o in (e.u32(CAMERA), e.u32(PLAYER_OBJECT), e.u32(VEHICLE)):
        out.append((o + 3, 2, DOOR_HEADING))
    # and moved 3D0h along that heading (x by XnGine's sine, z by its
    # cosine: 1.0 = 1 << 28, at 150200h/150A00h; DOOR_D, hex, overrides),
    # the door's face filling the view's left middle, within reach
    d = int(os.environ.get('DOOR_D', '3D0'), 16)
    sn = int.from_bytes(e.read(0x150200 + 4 * DOOR_HEADING, 4), 'little', signed=True)
    cs = int.from_bytes(e.read(0x150A00 + 4 * DOOR_HEADING, 4), 'little', signed=True)
    if d:
        for o in (e.u32(CAMERA), e.u32(PLAYER_OBJECT)):
            out.append((o + 7, 4, (e.u32(o + 7) + (d * sn >> 28)) & 0xFFFFFFFF))
            out.append((o + 0xF, 4, (e.u32(o + 0xF) + (d * cs >> 28)) & 0xFFFFFFFF))
    return out


def door_script(e):
    # the door clicked (the right button: a click in the view, the weapon
    # sheathed; the pick 6 right and down of the cursor), then waiting
    at = (96, 94)
    return ([((), 0, 0, 0, at), ((), 2, 0, 0, at), ((), 0, 0, 0, at)]
            + [((), 0, 0, 0)] * 13 + [((0x50,), 0, 0, 0)] * 16)


def house(e):
    # a character (as `character`) in the town (23, 0) before a house's
    # front door (building 16E0934, record 1099C52: the camera and the
    # player's object 300h east and 280h north of the start, all three
    # turned to heading 200h), the open spell on it (the player's +89h
    # bit 40h: the locked door lets it in, 86F50)
    out = character(e)
    for o in (e.u32(CAMERA), e.u32(PLAYER_OBJECT), e.u32(VEHICLE)):
        out.append((o + 3, 2, 0x200))
    for o in (e.u32(CAMERA), e.u32(PLAYER_OBJECT)):
        out.append((o + 7, 4, (e.u32(o + 7) + 0x300) & 0xFFFFFFFF))
        out.append((o + 0xF, 4, (e.u32(o + 0xF) + 0x280) & 0xFFFFFFFF))
    p = e.u32(PLAYER)
    return out + [(p + 0x89, 1, e.u8(p + 0x89) | 0x40)]


def house_script(e):
    # the door clicked (the right button; the pick 6 right and down of the
    # cursor), waiting, turned left (20 turns) to the inside of the front
    # door, it clicked (its face at (8, 28)), waiting outside, walking
    at, out = (224, 68), (2, 22)
    return ([((), 0, 0, 0, at), ((), 2, 0, 0, at), ((), 0, 0, 0, at)]
            + [((), 0, 0, 0)] * 3 + [((0x4b,), 0, 0, 0)] * 20 + [((), 0, 0, 0)]
            + [((), 0, 0, 0, out), ((), 2, 0, 0, out), ((), 0, 0, 0, out)]
            + [((), 0, 0, 0)] * 6 + [((0x48,), 0, 0, 0)] * 12)


def shop(e):
    # a character (as `character`) in the town (23, 0) before a general
    # store's front door (building record 1099EC2, kind 9: the camera and
    # the player's object 310h east and 1210h north of the start, all
    # three turned to heading 740h; SHOP_DX/SHOP_DZ/SHOP_HD, hex, override),
    # the open spell on it as `house` (a shop shut by the hours stays shut)
    out = character(e)
    hd = int(os.environ.get('SHOP_HD', '740'), 16)
    dx = int(os.environ.get('SHOP_DX', '310'), 16)
    dz = int(os.environ.get('SHOP_DZ', '1210'), 16)
    for o in (e.u32(CAMERA), e.u32(PLAYER_OBJECT), e.u32(VEHICLE)):
        out.append((o + 3, 2, hd))
    for o in (e.u32(CAMERA), e.u32(PLAYER_OBJECT)):
        out.append((o + 7, 4, (e.u32(o + 7) + dx) & 0xFFFFFFFF))
        out.append((o + 0xF, 4, (e.u32(o + 0xF) + dz) & 0xFFFFFFFF))
    p = e.u32(PLAYER)
    return out + [(p + 0x89, 1, e.u8(p + 0x89) | 0x40)]


def shop_script(e):
    # the door clicked (the right button; the pick 6 right and down of the
    # cursor; the welcome box's frames fed), waiting inside, turned left
    # (40 turns) to the inside of the front door, it clicked (its face at
    # (205, 40)), waiting outside, walking
    at, out = (90, 26), (205, 40)
    return ([((), 0, 0, 0, at), ((), 2, 0, 0, at), ((), 0, 0, 0, at), ((), 0, 0, 0)]
            + [((0x4b,), 0, 0, 0)] * 40
            + [((), 0, 0, 0, out), ((), 2, 0, 0, out), ((), 0, 0, 0, out)]
            + [((), 0, 0, 0)] * 3 + [((0x48,), 0, 0, 0)] * 6)


def store_script(e):
    # as `shop`'s entry; then turned left (17 turns) to the vestibule's
    # inner door, walked to it, it clicked (125, 90), through it into the
    # shop's hall (16 steps), turned right (15 turns) to the counter, and
    # the person standing behind its shelf (16F2E32, faction 1FEh: the
    # first quest's giver, 751DB's 4CD80) clicked on the head (the pick 6
    # right and down of (187, 72)), waiting
    at, door, head = (90, 26), (125, 90), (187, 72)
    return ([((), 0, 0, 0, at), ((), 2, 0, 0, at), ((), 0, 0, 0, at), ((), 0, 0, 0)]
            + [((0x4b,), 0, 0, 0)] * 17 + [((0x48,), 0, 0, 0)] * 11
            + [((), 0, 0, 0, door), ((), 2, 0, 0, door), ((), 0, 0, 0, door)] + [((), 0, 0, 0)] * 4
            + [((0x48,), 0, 0, 0)] * 16 + [((0x4d,), 0, 0, 0)] * 15 + [((), 0, 0, 0)] * 2
            + [((), 0, 0, 0, head), ((), 2, 0, 0, head), ((), 0, 0, 0, head)] + [((), 0, 0, 0)] * 8)


def buy(e):
    # a character (as `character`) in Daggerfall (17, 1231) before the
    # door of a shop that sells (building record 116CB44, kind 5): the
    # camera and the player's object at x 679EBCh, z 8F133Dh, all three
    # turned to heading 480h; the open spell on it (as `shop`), and the
    # first quest given ([1997AE]: the shop's clerk is of faction 1FEh,
    # whom 751DB's 4CD80 would otherwise send off on it); 5000 gold
    # (+85h) to pay with
    out = character(e)
    for o in (e.u32(CAMERA), e.u32(PLAYER_OBJECT), e.u32(VEHICLE)):
        out.append((o + 3, 2, 0x480))
    c = e.u32(CAMERA)
    dx, dz = 0x679EBC - e.u32(c + 7), 0x8F133D - e.u32(c + 0xF)
    for o in (c, e.u32(PLAYER_OBJECT)):
        out.append((o + 7, 4, (e.u32(o + 7) + dx) & 0xFFFFFFFF))
        out.append((o + 0xF, 4, (e.u32(o + 0xF) + dz) & 0xFFFFFFFF))
    p = e.u32(PLAYER)
    return out + [(p + 0x89, 1, e.u8(p + 0x89) | 0x40), (p + 0x85, 4, 5000), (0x1997AE, 1, 1)]


def buy_script(e):
    # the door clicked (as `shop`'s), inside turned right (11 turns) and
    # walked to the counter (8 steps); the clerk (16E0536, serving)
    # clicked (751DB: the selling menu), its second button (769ED: 76A15,
    # the trade window), an empty slot of the player's list and the sell
    # button clicked, the window left (its exit); the shelf behind the
    # counter clicked (the trade window, buying: kind 1), its first item
    # picked, the buy button (the haggle's remark, a yes/no box answered
    # Y by the feed: the price paid), the window left; turned right (30
    # turns) to the front door, it clicked (outside), walking
    def click(at, b=1):
        return [((), 0, 0, 0, at), ((), b, 0, 0, at), ((), 0, 0, 0, at)]
    wait = [((), 0, 0, 0)]
    return (click((2, 2), 2) + wait + [((0x4d,), 0, 0, 0)] * 11 + [((0x48,), 0, 0, 0)] * 8 + wait
            + click((160, 72), 2) + wait * 2 + click((160, 73)) + wait * 2 + click((175, 60)) + wait * 2
            + click((242, 140)) + wait * 4 + click((242, 188)) + wait * 2
            + click((272, 80), 2) + wait * 2 + click((293, 65)) + wait * 2 + click((242, 140)) + wait * 4
            + click((242, 188)) + wait * 2 + [((0x4d,), 0, 0, 0)] * 30 + wait * 2
            + click((42, 44), 2) + wait * 4 + [((0x48,), 0, 0, 0)] * 4)


def talk_script(e):
    # the shop of `buy` entered and the clerk clicked (as `buy_script`:
    # the selling menu), its first button (769C6: the menu closed, 756C6
    # the conversation, mode 0Ch); in the conversation (talk.c's buttons,
    # 179B78) the polite tone, "where is" banks picked from the list,
    # OKAY (the list of banks), OKAY (the question asked, the answer
    # logged); the second heading, its list's first row, OKAY twice; then
    # GOODBYE (15F4E) and walking back from the counter
    def click(at, b=1):
        return [((), 0, 0, 0, at), ((), b, 0, 0, at), ((), 0, 0, 0, at)]
    wait = [((), 0, 0, 0)]
    out = (click((2, 2), 2) + wait + [((0x4d,), 0, 0, 0)] * 11 + [((0x48,), 0, 0, 0)] * 8 + wait
           + click((160, 72), 2) + wait * 2)
    for at in ((160, 64), (260, 20), (30, 86), (55, 190), (55, 190), (55, 40), (30, 78), (55, 190),
               (55, 190), (150, 187)):
        out += click(at) + wait * 2
    return out + wait + [((0x50,), 0, 0, 0)] * 4


def travel_script(e):
    # the travel map's key (action 1Bh's binding: 9A993, mode 13h); the
    # whole map clicked in region 11h (its map shown), a place on it
    # clicked (location 1, the Ashwyns Farmstead: the journey's dialog),
    # its speed cautious and its nights camping out, then its begin button
    # (9C3E7: paid, the journey 9CEC4, the map closed and the place
    # entered 876AD); walking there
    def click(at, b=1):
        return [((), 0, 0, 0, at), ((), b, 0, 0, at), ((), 0, 0, 0, at)]
    wait = [((), 0, 0, 0)]
    out = wait + [((e.u8(BINDINGS + 0x1B),), 0, 0, 0)] + wait * 2
    for at in ((60, 70), (218, 36), (100, 55), (215, 87), (245, 102)):
        out += click(at) + wait * 2
    return out + wait * 2 + [((0x48,), 0, 0, 0)] * 9


def save_script(e):
    # control and B (input.c's quick save: 7B222 saving) in the first
    # turn; its frames fed (Enter acts on slot 0, its name box taken by
    # Enter); escape (the options screen), its load button clicked (43783:
    # 7B222 loading, Enter loads slot 0), then waiting
    at = (160, 52)
    return ([((0x1D, 0x30), 0, 0, 0)] + [((), 0, 0, 0)] * 3 + [((1,), 0, 0, 0), ((), 0, 0, 0)]
            + [((), 0, 0, 0, at), ((), 1, 0, 0, at), ((), 0, 0, 0, at)] + [((), 0, 0, 0)] * 15)


def automap_script(e):
    # the automap key (action 1Ah's binding) in the second turn: the map
    # up, its frames fed (`feed seq`: nothing, the left arrow twice, the
    # up arrow, nothing, escape - the list repeating), escape let go;
    # then walking on and the map up again, closed the same way
    k = e.u8(BINDINGS + 0x1A)
    return ([((), 0, 0, 0), ((k,), 0, 0, 0)] + [((), 0, 0, 0)] * 2 + [((0x48,), 0, 0, 0)] * 6
            + [((k,), 0, 0, 0)] + [((), 0, 0, 0)] * 2 + [((0x50,), 0, 0, 0)] * 4)


AUTOMAP_FEED = 'seq -;4b;4b;48;-;1'


def house_map_script(e):
    # `house`'s door clicked and the house entered (as `house_script`),
    # waiting; the automap key: the building's map (26904's area-2 path:
    # the arrow a child of the camera's parent), its frames fed as
    # `automap_script`'s; then walking in the house and the map up again
    at = (224, 68)
    k = e.u8(BINDINGS + 0x1A)
    return ([((), 0, 0, 0, at), ((), 2, 0, 0, at), ((), 0, 0, 0, at)] + [((), 0, 0, 0)] * 3
            + [((k,), 0, 0, 0)] + [((), 0, 0, 0)] * 2 + [((0x48,), 0, 0, 0)] * 4
            + [((k,), 0, 0, 0)] + [((), 0, 0, 0)] * 3)


def restart_script(e):
    # control and B (the quick save to slot 0, as `save_script`'s), then
    # walking on: the landing kills (as `fall`'s), the dying's end, the
    # death/load screen 50E3F and main's restart: intro.c's 3A3CE, its
    # main menu taking L (load: 7B222 loading, slot 0), the game loaded
    # and played on, walking
    return [((0x1D, 0x30), 0, 0, 0)] + [((), 0, 0, 0)] * 3 + [((0x48,), 0, 0, 0)] * 56


def leave(e):
    # a character (as `character`), main's loop left at the first turn's
    # end ([195D7C] negative: the death/load screen 50E3F, then main's
    # restart into intro.c's 3A3CE)
    return character(e) + [(0x195D7C, 4, 0xFFFFFFFF)]


def click(x, y, n=1):
    """`feed seq` entries: the left button pressed at (x, y) and let go,
    n times."""
    return ['-/1@%d,%d;-/0@%d,%d' % (x, y, x, y)] * n


def hold(x, y, n):
    """`feed seq` entries: the left button held at (x, y) n frames, let go
    (a step every six ticks: 9190C, 91817)."""
    return ['-/1@%d,%d*%d;-/0@%d,%d' % (x, y, n, x, y)]


# the creation the restart reaches, a frame an entry: the main menu's S;
# the province clicked (2: its box's Y); the sex box's M; the class from
# the list (its button), the first one (Enter) and its box's Y; the
# background's questions not shown (butn02's first button), its box
# closed (Enter); generate.c: the name "ann" typed, Enter; the face kept
# (OK); the first attribute given the bonus points (its + held 120
# frames), OK; each skill group's points (+ held 60), OK; the reflexes as
# they are, OK; the summary, OK; the new game's first box closed (Enter);
# then nothing
OK = (280, 180)
CREATION_FEED = 'seq ' + ';'.join(
    ['1f'] + click(109, 54) + ['-', '15', '-', '32', '-'] + click(160, 80) + ['-', '1c', '-', '15', '-']
    + click(160, 80) + ['-', '1c', '-'] + ['1e', '-', '31', '-', '31', '-', '1c', '-'] + click(*OK)
    + click(20, 30) + hold(50, 24, 120) + click(*OK)
    + hold(234, 35, 60) + hold(234, 84, 60) + hold(234, 133, 60) + click(*OK)
    + click(*OK) + click(*OK) + ['1c', '-'] * 6 + ['-*400'])


def icons_script(e):
    # the icon bar clicked with the mouse given at its read (`mouse at
    # read`): walking; OPTIONS (47h..52h x 9Ah..C7h, 5D583) pressed two
    # turns and let go two (5D2DE's press, then its release running the
    # handler), the options screen closed by its CONTINUE button; the
    # portrait (5D3DB: the character sheet) the same, closed by its EXIT
    # button; OPTIONS again, closed by Escape; walking on
    opts, cont, face, exit_ = (76, 175), (195, 108), (22, 178), (68, 188)

    def click(at):
        return ([((), 0, 0, 0, at)] + [((), 1, 0, 0, at)] * 2 + [((), 0, 0, 0, at)] * 2
                + [((), 0, 0, 0)] * 2)
    return ([((0x48,), 0, 0, 0)] * 4 + [((), 0, 0, 0)] + click(opts) + click(cont)
            + [((0x48,), 0, 0, 0)] * 2 + click(face) + click(exit_) + click(opts)
            + [((0x01,), 0, 0, 0), ((), 0, 0, 0), ((), 0, 0, 0)] + [((0x4b,), 0, 0, 0)] * 3
            + [((0x48,), 0, 0, 0)] * 6)


def walk_script(e):
    return [((0x48,), 0, 0, 0)]


def fight_script(e):
    # swings: the right button held, the mouse across and back
    return [((), 2, 24, 0), ((), 2, -24, 0), ((), 0, 0, 0), ((), 2, 0, 18), ((), 0, 0, 0)]


def idle_script(e):
    return [((), 0, 0, 0)]


STARTS = [(None, None, None), ((17, 179, 't'), None, None), ((23, 0, 't'), None, None),
          ((17, 179, 't'), 32, rain), ((23, 0, 't'), 32, snow), (None, 32, whole),
          ((17, 179, 't'), None, character, rest_script), (None, 32, exhausted, idle_script, True),
          (None, None, fight, fight_script), (None, 39, fall, walk_script, True, 0x3a3ce),
          (None, None, fight7, fight_script), ((23, 0, 't'), 32, door, door_script),
          ((23, 0, 't'), 48, house, house_script),
          ((23, 0, 't'), 24, character, save_script, True),
          ((23, 0, 't'), 56, shop, shop_script, 'view'),
          ((23, 0, 't'), 83, shop, store_script, 'view'),
          ((17, 1231, 't'), 116, buy, buy_script, 'view yes'),
          (None, 16, character, automap_script, AUTOMAP_FEED),
          ((23, 0, 't'), 17, house, house_map_script, AUTOMAP_FEED),
          (None, 60, fall, restart_script, 'seq 1c;-;1c;-;26;-'),
          (None, 50, leave, walk_script, os.environ.get('TURN_SEQ', CREATION_FEED)),
          ((17, 1231, 't'), 84, buy, talk_script, 'view'),
          ((17, 179, 't'), 40, character, travel_script, 'view'),
          (None, 60, None, icons_script, 'view at read')]
# DGROUP's C runtime start-up stack: residue of the DOS start-up the
# Engine doesn't run (nothing reads it), zeroed in the digest
RESIDUE = (0x1B53D8, 0x1B5520)


# XnGine's keyboard handler (142840) as each key's change reaches it:
# the last key's scan code [142307] (0 at a key let go) and the shift,
# control and alt bits [142388]
LAST_KEY, SHIFTS = 0x142307, 0x142388
MODIFIERS = {0x1D: 8, 0x2A: 1, 0x36: 2, 0x38: 4}


def put_mouse(e, buttons, at):
    # what the mouse driver's read 12B136 leaves (the Engine's write_mouse)
    e.w8(MOUSE, buttons)
    if at is not None:
        e.w16(MOUSE + 4, at[0] & 0xFFFF)
        e.w16(MOUSE + 6, at[1] & 0xFFFF)


def apply(e, keys, buttons, dx, dy, at=None, mouse=True):
    # what the handler does for the keys let go, then for those pressed
    # (as Engine::turn's apply_input). Its scan table is 80h bytes (a
    # code's bit 7 is the release): the shift bits [142388], the key
    # tables' pointer [142393] and the tables follow it
    was = [e.read(KEYS + c, 1)[0] != 0 for c in range(0x80)]
    for down in (False, True):
        for c in range(0x80):
            if (c in keys) == down and was[c] != down:
                bit = MODIFIERS.get(c, 0)
                sh = e.u32(SHIFTS)
                e.w32(SHIFTS, sh | bit if down else sh & ~bit & 0xFFFFFFFF)
                e.w8(LAST_KEY, c if down else 0)
    for c in range(0x80):
        e.w8(KEYS + c, int(c in keys))
    e.w8(BUTTONS, buttons & 1)
    e.w8(BUTTONS + 1, buttons >> 1 & 1)
    if mouse:
        put_mouse(e, buttons, at)
    e.w32(MOTION, dx & 0xFFFFFFFF)
    e.w32(MOTION + 4, dy & 0xFFFFFFFF)
    e.w32(TICKS, (e.u32(TICKS) + 1) & 0xFFFFFFFF)
    e.w32(XN_TICKS, (e.u32(XN_TICKS) + 8) & 0xFFFFFFFF)


def main():
    exe, game = sys.argv[1], sys.argv[2]
    count = int(sys.argv[4]) if len(sys.argv) > 4 else 64
    first = 0
    # TURN_BLOCKS=i,j..: only those blocks (a debugging aid; vectors are
    # made with all)
    only = os.environ.get('TURN_BLOCKS')
    only = None if only is None else {int(x) for x in only.split(',')}
    for i, (start, n, pokes, *script) in enumerate(STARTS):
        n = count if n is None else n
        if os.environ.get('TURN_N'):   # a debugging aid: every block's length
            n = int(os.environ['TURN_N'])
        if only is not None and i not in only:
            first += n
            continue
        print('start z' if start is None else 'start %d %d %s' % start, flush=True)
        s = Scene(exe, game, start=start)
        block(s, n, first, pokes, script[0] if script else None, len(script) > 1 and script[1],
              script[2] if len(script) > 2 else None)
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


# a fed block's frames inside a turn (the Engine's `Defaults::feed`, as
# tests/turns.rs gives it): the k-th frame shown in a modal loop takes
# Enter held when k is even, nothing when odd
BOX_CODE = (0x3E800, 0x3FA00)
# loadsave.c's save and load screen 7B222 (its own loop shows its frames:
# the Engine's route of it takes the feed there too)
SAVE_CODE = (0x7B222, 0x7B9A0)
# automap.c and the town map (26904..297BA: their loops show their frames,
# the Engine's routes of them take the feed there too)
AUTOMAP_CODE = (0x26904, 0x297BA)
# intro.c (3A325..3B1D6: the new game 3A3CE, its yes/no box 3B0B4),
# support.c's key menu 7CF6D and generate.c (9063D..92349): each mouse
# read there is a frame
INTRO_CODE = ((0x3A325, 0x3B1D6), (0x7CF6D, 0x7D068), (0x9063D, 0x92349))


def seq_frames(text):
    """`feed seq`'s frames: (scan codes, buttons, (x, y) or None) each.
    An entry is the keys (hex, joined by ',', '-' for none), then
    optionally '/B@X,Y' (the buttons held, the cursor put at X, Y: decimal)
    and '*N' (the entry N times)."""
    out = []
    for t in text.split(';'):
        t, _, n = t.partition('*')
        k, _, mouse = t.partition('/')
        keys = () if k == '-' else tuple(int(c, 16) for c in k.split(','))
        buttons, at = 0, None
        if mouse:
            b, _, xy = mouse.partition('@')
            x, y = xy.split(',')
            buttons, at = int(b), (int(x), int(y))
        out += [(keys, buttons, at)] * int(n or 1)
    return out


def block(s, count, first, pokes=None, script=None, feed=False, stop=None):
    """`count` turns in a row on `s`, after `pokes` (written after the
    set-up's digest, as `poke` lines); files (TURN_PNG) numbered from
    `first`, as tests/turns.rs numbers them. `stop`: a routine whose entry
    ends the block (a `stop` line; the turn reaching it `bound ADDR`,
    compared there). `feed`: True feeds the frames inside the turns (a
    `feed` line); 'view' as well, but each turn's first mouse read finds
    the turn's buttons (a click in the view, not a frame's: `feed view`);
    'view yes' as 'view', the frames between the Enters taking Y in turn
    (a yes/no box's answer: `feed view yes`)."""
    e = s.e
    # '... at read': the turn's mouse written at its first mouse read
    # (`mouse at read`), the rest of `feed` as given
    at_read = isinstance(feed, str) and feed.endswith(' at read')
    if at_read:
        feed = feed[:-len(' at read')]
    fed = {'on': bool(feed), 'view': feed in ('view', 'view yes'), 'yes': feed == 'view yes'}
    # 'seq A;B;..': the k-th frame takes the k-th entry's keys (hex scan
    # codes joined by ',', '-' for none), the list repeating; each turn's
    # first mouse read finds the turn's buttons, as 'view' (`feed seq`)
    seq = None
    if isinstance(feed, str) and feed.startswith('seq '):
        seq = seq_frames(feed[4:])
        fed['view'] = True
    if os.environ.get('TURN_TRACE'):   # a debugging aid: registers and stack at each entry to ADDR (hex)
        from unicorn import UC_HOOK_CODE as HOOK_CODE
        from unicorn.x86_const import UC_X86_REG_EAX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ECX, UC_X86_REG_ESP
        ta = int(os.environ['TURN_TRACE'], 16)

        def trace(uc, address, size, data):
            esp = uc.reg_read(UC_X86_REG_ESP)
            st = ' '.join('%x' % int.from_bytes(uc.mem_read(esp + 4 * i, 4), 'little') for i in range(12))
            print('  at %x eax %x edx %x ebx %x ecx %x stack %s' % (address, *(uc.reg_read(r) for r in (UC_X86_REG_EAX, UC_X86_REG_EDX, UC_X86_REG_EBX, UC_X86_REG_ECX)), st), file=sys.stderr)
        e.uc.hook_add(HOOK_CODE, trace, begin=ta, end=ta)
    if os.environ.get('TURN_CALLS'):   # a debugging aid: ADDR,..(hex): each call's EAX, EDX and its EAX back, by TICKS
        from unicorn import UC_HOOK_CODE as HOOK_CODE2
        from unicorn.x86_const import UC_X86_REG_EAX as RA, UC_X86_REG_EDX as RD, UC_X86_REG_ESP as RS
        pending = {}

        def entry(uc, address, size, data):
            esp = uc.reg_read(RS)
            ret = int.from_bytes(uc.mem_read(esp, 4), 'little')
            pending.setdefault(ret, []).append((address, uc.reg_read(RA), uc.reg_read(RD), esp))
            if len(pending[ret]) == 1:
                uc.hook_add(HOOK_CODE2, back, begin=ret, end=ret)

        def back(uc, address, size, data):
            esp = uc.reg_read(RS)
            calls = pending.get(address, [])
            for k, (a, ax, dx, sp) in enumerate(calls):
                if sp < esp:
                    print('  call %x(%x, %x) = %x tick %x' % (a, ax, dx, uc.reg_read(RA), e.u32(TICKS)), file=sys.stderr)
                    del calls[k]
                    break
        for ca in os.environ['TURN_CALLS'].split(','):
            e.uc.hook_add(HOOK_CODE2, entry, begin=int(ca, 16), end=int(ca, 16))
    if os.environ.get('TURN_BLOCKWATCH'):   # a debugging aid: ADDR (hex): each change of its byte, by basic block
        from unicorn import UC_HOOK_BLOCK
        bw = int(os.environ['TURN_BLOCKWATCH'], 16)
        last = {'v': None, 'b': 0}

        def bwatch(uc, address, size, data):
            v = uc.mem_read(bw, 1)[0]
            if v != last['v']:
                print('  byte %x %s -> %x before block %x (previous block %x)' % (bw, last['v'], v, address, last['b']), file=sys.stderr)
                last['v'] = v
            last['b'] = address
        e.uc.hook_add(UC_HOOK_BLOCK, bwatch)
        e.uc.ctl_flush_tb()
    if os.environ.get('TURN_WATCH'):   # a debugging aid: writes to ADDR,LEN (hex), with EIP and the stack
        from unicorn import UC_HOOK_MEM_WRITE
        from unicorn.x86_const import UC_X86_REG_EIP, UC_X86_REG_ESP
        wa, wn = (int(x, 16) for x in os.environ['TURN_WATCH'].split(','))

        def watch(uc, access, addr, size, value, data):
            esp = uc.reg_read(UC_X86_REG_ESP)
            st = ' '.join('%x' % int.from_bytes(uc.mem_read(esp + 4 * i, 4), 'little') for i in range(int(os.environ.get('TURN_WATCH_DEPTH', 16))))
            print('  write %x=%x size %d eip %x stack %s' % (addr, value, size, uc.reg_read(UC_X86_REG_EIP), st), file=sys.stderr)
        e.uc.hook_add(UC_HOOK_MEM_WRITE, watch, begin=wa, end=wa + wn - 1)
        e.uc.ctl_flush_tb()   # translations made before the hook don't call it
    for a in STUBS:
        e.stub(a, lambda m: m.set_reg('eax', 0))

    frames = {'k': 0}

    def present(m):
        keys = (0x1C,) if frames['k'] % 2 == 0 else ()
        buttons, at = 0, None
        if seq is not None:
            keys, buttons, at = seq[frames['k'] % len(seq)]
        if fed['yes'] and frames['k'] % 4 == 1:
            keys = (0x15,)
        if os.environ.get('TURN_FRAMES'):   # a debugging aid: each frame fed, its caller and input
            print('  frame %d from %x: %s %d %s ticks %x' % (frames['k'], m.u32(m.reg('esp')), keys, buttons, at, m.u32(0x46C)), file=sys.stderr)
        if os.environ.get('TURN_DGEVERY') and frames['k'] % int(os.environ['TURN_DGEVERY']) == 0:
            # a debugging aid: DGROUP before every N-th frame's input, to
            # TURN_PNG.fK.dg
            with open('%s.f%d.dg' % (os.environ['TURN_PNG'], frames['k']), 'wb') as f:
                f.write(m.read(DG, DG_END - DG))
        frames['k'] += 1
        apply(m, keys, buttons, 0, 0, at)

    # 12B136, the mouse driver's read: the turn's first read finds the
    # buttons as the turn holds them; a later one in the same turn (a wait
    # for the click's release) finds them let go - or, in a fed block, a
    # held button takes the next frame (the Engine's `mouse_read`)
    reads = {'n': 0}
    # `mouse at read`: the turn's mouse, until its first read
    pending = {'mouse': None}

    def mouse_read(m):
        if pending['mouse'] is not None:
            buttons, at = pending['mouse']
            pending['mouse'] = None
            put_mouse(m, buttons, at)
        ret = m.u32(m.reg('esp'))
        if fed['on'] and any(a <= ret < b for a, b in INTRO_CODE):
            # intro.c's screens and support.c's key menu: each read a
            # frame (the Engine's intro adapter, `Restart`)
            present(m)
        elif fed["on"] and m.u8(MOUSE) and not (fed['view'] and reads['n'] == 0):
            present(m)
        elif reads['n']:
            m.w8(MOUSE, 0)
        reads['n'] += 1
        m.set_reg('eax', 0)

    e.stub(0x12b136, mouse_read)

    # CDD81, the frame shown: in a fed block, inside the message box's code
    # the next frame's input taken (the Engine's ModalHooks)
    def shown(m):
        ret = m.u32(m.reg('esp'))
        if fed["on"] and any(a <= ret < b for a, b in (BOX_CODE, SAVE_CODE, AUTOMAP_CODE)):
            present(m)
        m.set_reg('eax', 0)

    e.stub(0xcdd81, shown)

    # IN 3DAh, the VGA status: its retrace bit 3 alternates read by read
    # (XnGine's palette fade 12D8BD waits for it to go and then come, each
    # step; without this it spins for ever), as the Engine's port of the
    # fade, which doesn't wait, takes it
    retrace = {'v': 0}

    def vga_in(uc, port, size, _):
        if port != 0x3DA:
            return 0
        retrace['v'] ^= 8
        return retrace['v']

    e.uc.hook_add(UC_HOOK_INSN, vga_in, None, 1, 0, UC_X86_INS_IN)

    # A0040, the checked memset, where it clears the VGA page A0000h (the
    # death's ending 2FA97): in this flat layout that's game code, so it's
    # a call on both sides (as gen_frame's `vga`); C1500, the video player
    # (the death's movie): stubbed on both sides
    def vga(m):
        if m.reg('eax') != 0xA0000:
            return emu.PASS
        m.pop_args = 8
        m.set_reg('eax', 0xA0000)

    e.stub(0xa0040, vga)
    e.stub(0xa1023, vga)   # the intro's flips of the screen to the VGA page
    e.stub(0xc1500, lambda m: m.set_reg('eax', 0))
    # `stop`: its entry ends the turn there (the Engine's `stop_at`): the
    # fall block's 3A3CE, the intro's new-game/load screens main's restart
    # runs after the death/load screen 50E3F (the restart block runs it)
    stopped = {'at': None}
    if stop is not None:
        def at_stop(m):
            stopped['at'] = stop
            m.uc.emu_stop()
        e.stub(stop, at_stop)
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
            if fed["on"]:
                present(e)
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
    if seq is not None:
        print('feed %s' % feed, flush=True)
    elif feed:
        print('feed view yes' if fed['yes'] else 'feed view' if fed['view'] else 'feed', flush=True)
    if at_read:
        print('mouse at read', flush=True)
    if stop is not None:
        print('stop %x' % stop, flush=True)
    script = script(e) if script else SCRIPT
    for n in range(count):
        keys, buttons, dx, dy, *at = script[n % len(script)]
        at = at[0] if at else None
        apply(e, keys, buttons, dx, dy, at, mouse=not at_read)
        if at_read:
            pending['mouse'] = (buttons, at)
        reads['n'] = 0
        head = 'turn %d | %s %d %d %d' % (n, ','.join('%x' % k for k in keys) or '-', buttons, dx, dy)
        if at is not None:
            head += ' %d,%d' % at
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
        if stopped['at'] is not None:
            print('%s | bound %x | screen %08x dg %08x' % (head, stopped['at'], fnv(s.screen()), fnv(dgroup(e))),
                  flush=True)
            if os.environ.get('TURN_PNG'):   # a debugging aid: DGROUP at the stop
                with open('%s.%d.dg' % (os.environ['TURN_PNG'], first + n), 'wb') as f:
                    f.write(e.read(DG, DG_END - DG))
            return
        if e.exited is not None:
            print('%s | exit %s' % (head, ' '.join(s.log)), flush=True)
            return
        if state['head'] < 2:
            if os.environ.get('TURN_BUDGET'):
                eip = e.uc.reg_read(emu.UC_X86_REG_EIP) if hasattr(emu, 'UC_X86_REG_EIP') else None
                from unicorn.x86_const import UC_X86_REG_EIP, UC_X86_REG_ESP
                esp = e.uc.reg_read(UC_X86_REG_ESP)
                print('hang at %x stack %s' % (e.uc.reg_read(UC_X86_REG_EIP), ' '.join('%x' % e.u32(esp + 4 * i) for i in range(24))), file=sys.stderr)
            print('%s | hang' % head, flush=True)
            return
        print('%s | ok | screen %08x dg %08x' % (head, fnv(s.screen()), fnv(dgroup(e))), flush=True)
        if os.environ.get('TURN_PEEK'):   # a debugging aid: bytes at ADDR,LEN (hex) after each turn
            a, k = (int(x, 16) for x in os.environ['TURN_PEEK'].split(','))
            print('  peek %d %s' % (n, e.read(a, k).hex()), file=sys.stderr)
        if os.environ.get('TURN_DEBUG'):   # a debugging aid: an expression of the emulator
            print('  debug %s' % eval(os.environ['TURN_DEBUG'], dict(globals(), e=e)), file=sys.stderr)
        if os.environ.get('TURN_PNG'):   # a debugging aid: the screen and DGROUP
            p = '%s.%d' % (os.environ['TURN_PNG'], first + n)
            s.png(p + '.png')
            with open(p + '.raw', 'wb') as f:
                f.write(s.screen())
            with open(p + '.dg', 'wb') as f:
                f.write(e.read(DG, DG_END - DG))
            with open(p + '.xn', 'wb') as f:   # XnGine's state
                f.write(e.read(0xC0000, 0xA0000))
            if os.environ.get('TURN_FULL') == str(first + n):   # all of memory at one turn
                with open(p + '.mem', 'wb') as f:
                    f.write(e.read(0, 0x2000000))


if __name__ == '__main__':
    main()
