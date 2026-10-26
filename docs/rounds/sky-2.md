# Sky round 2: the sky, the fog, typing

## The sky 3478D (src/sky.rs)

sky.c's sky is ported whole and routed in the Engine (`sky::route` from
`Defaults::answer`):

- **3478D** by the area kind [1789FA]:
  - 3, a dungeon: the light [136911] eased toward the block's own (the
    block under the camera 9A915 = `objcode::grid_at`, the camera moved
    into it 8DD46 = `object::move_to`), the block's fog height [12DE00]
    and byte [1962A1].
  - 2, inside: the light from the time of day (at least A00h).
  - otherwise outdoors: the time of day's palette entry FFh (359B4, kind 1
    only), day [199808], the horizon row (a point 3000 ahead through the
    yaw-only view, 1376C8), the sun's direction (35129 into 1985C8), the
    light (doubled in rain, at least 800h), then
    - by day with the horizon above row -4Bh: 35476 loads SKYnn.DAT's
      picture (palette entries 1..1Fh, the ground picture [195CF4], both
      sky halves) when the climate's, weather's or hour's picture isn't
      the one loaded [195D48], and 356EF copies it behind the view (77h
      flat in fog or overcast);
    - by night 35B3A (NIGHTSKY.COL and the climate's night picture with
      300 tries at stars, 35A7F/35CE5, once until a day sky is drawn);
    - then, unless a cloudy night (DFh over the whole screen), the sun's
      and the moon's pictures [198500]/[198504] are placed where their
      directions land, and the view is turned by the season and hour.
- **3533F**: outdoors in rain (weather kind 5) or snow (4), XnGine's C9A89
  or C9CB9 with the bottom row [14294C] (still by address; the Engine
  answers them with nothing, so no rain or snow is drawn yet).
- **C9C70** (XnGine): the rain's speeds from the frame's easing.
- **CD33A** (palette entries to the DAC) now reaches the Engine's DAC
  (enginedraw.rs).

## The fog 50C23 (src/fog.rs)

Each frame before the sky: day [199808], XnGine's far plane [CEA24] from
the detail setting, the fog's colour table [14CC0C] (the night table,
the grey one, or the sky file's ground picture + 3F00h), the clear
colour [196283], and 14D23C's patches into XnGine's span code (the fog's
start, step, 1/start, 1/far at 150056..15011C and [CEA58] = 150040, or
the bare `ret` 14D300 with no fog distance). Routed in the Engine.

## Tests

`harness/gen_sky.py` / `tests/sky.rs`: on the scene session outdoors at
(17, 179), in a town (23, 0) and in Privateer's Hold, with the real sky
files through the DOS model; each case sets the time (often at the
day's edges), the turns, the settings (whole screen, detail), the
climate, the weathers and the forced weather, the sky loaded, the night
sky loaded, the seed, the light, the frame's easing, the block's fog
height, the sun's and the moon's directions, moves the camera, fills
every buffer the sky reads or writes on both sides, then runs C9C70,
50C23, 3478D (twice now and then, a picture already loaded) and 3533F.
Compared: the screen, the work buffer, both sky pictures, the ground
picture, the sky palette, the palette last sent, the DAC, 3533F's call,
and the globals and XnGine patches. The last block is aimed at the
picture's seam (a column exactly 140h wide), the halves' switch at 2D0h
and every half of the turn. **525 cases, all exact.**

## Typing: the text field's frame 8C5C9 (src/textfield.rs)

The field's frame is ported and routed: the cursor's place (8C9D2), the
blinking cursor ([46C] bit 2) as a line (1531F0, new `xnline::line`), the
text (5A54A), the key (8C462: XnGine's last key 1427A8 through its key
tables, shifted with either shift, else the arrows' scan entries) and
the edit (8C6E9: backspace, delete, the arrows, home, end, enter's
atoi answered 1 with the number in [195B8C], escape's text put back
answered 2, a character in while the text is shorter than its room, a
digit when digits only, and it fits left of the clip).

The Engine's input now does what XnGine's keyboard handler (142840) does
with each key's change - the last key's scan code [142307] (0 at a key
let go) and the shift/control/alt bits [142388] - so the find prompt
types. gen_turns.py's input does the same.

`memmove` (B2C24) no longer panics on a count gone negative: like the
original's it copies forwards and smears up to the top of memory, where
it faults (a backspace or an insert with the cursor past the text's
end).

`harness/gen_typing.py` / `tests/typing.rs`: 400 cases on the scene
session (texts, rooms, lengths inside and past the text, digits only,
the clip, 1 to 3 frames of keys), **all exact**, 17 of them faults at
the top of memory. `tests/engine_typing.rs` types into the Engine's
field through its own key tables (letters, backspace, shift, home,
escape, digits and enter).

## Whole turns (tests/turns.rs)

With the sky and the fog routed, Privateer's Hold's turns match the
original's screens for all 8 turns (was 1): the dungeon light now comes
from the sky's block easing. DGROUP still differs there (the set-up
differences in wholeframe.md).

Outdoors (17, 179) the screens now differ by about 130 pixels a turn
(were 11000+): rows 81-82 at the far edge of the ground. The cause is
XnGine's fog routine 150040 (with 14D320), which the span loop calls
through [CEA58] for each surface once 50C23 turns the fog on. It works
on the span loop's registers (ESI the span, EBX the surface, EDI and
EBP), patches a `ret` into 14D320's unrolled loop and is still called by
address (render.rs's `h.call(post, [surf])`, answered with nothing). It
needs porting together with the span loop's register state - a renderer
round's job. So the outdoor block's matching count stays 0.

## Mutants

(see below)

## Left

- XnGine's fog routine 150040/14D320 (above).
- The rain C9A89 and the snow C9CB9 (XnGine, by address).
