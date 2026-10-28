# mouse-at-read: the icon bar's clicks against the original

## The item

dagger-view (branch `playable`) sets `Defaults::mouse_at_read`.
`Engine::turn` then writes the turn's keys first and holds its mouse
(the buttons at [12AC00], the cursor at +4/+6) back until the turn's
first 12B136 read (`Defaults::mouse_read`), which is when the int 33h
driver delivers it. The frame's input 812A0 runs
`[196279] = [12AC00]` before that read, so [196279] keeps the last
frame's buttons, and the icon bar's 5D2DE sees both the press and the
release. With the mouse written up front, which is what the harness's
whole turns and the Engine's default do, [196279] already held the new
buttons, so no icon click was ever seen. Nothing had checked this timing
against the original.

## The line (harness/gen_turns.py, tests/turns.rs)

`mouse at read` is printed after a block's `feed` line. On the
original's side, `apply` then leaves the mouse bytes alone (a new
`put_mouse`), and the first `mouse_read` of the turn writes them. This
mirrors `write_mouse` in `mouse_read`. tests/turns.rs sets
`mouse_at_read` on the line. A STARTS entry asks for it with a feed
string ending in " at read".

## The block (24th, `icons_script`)

The block is `start z`, `feed view`, `mouse at read`, 60 turns:

1. Walking.
2. OPTIONS (76,175) pressed for two turns and let go for two; the
   options screen opens.
3. Its CONTINUE button clicked.
4. The portrait (22,178) clicked; the character sheet opens.
5. The sheet's EXIT clicked.
6. OPTIONS again, closed with Escape.
7. Turning and walking.

TURN_PNG shots of the original confirm that the screens open.

**Result: 60 of 60 turns match (MATCHING = 60).**

## Bug found and fixed: the pick's buffer from the middle region

The first run matched 14 turns, then DGROUP alone differed in
[195AE0] and [196484] (the pick buffer's address): 3EFB0C in the
original, 3EFB50 in the port.

The left button still held on CONTINUE, after the options screen had
closed, made a click in the view's middle region. The original reaches
80A72 there through the region's handler 808DD, one frame deeper than
the walk's frame 81425's direct calls, so 80A72's local lies 44h lower.
The port inlined region 4 and always used `walk::CLICK_BUF`.

The fix:

- `walk::REGION_CLICK_BUF` (3EFB0C) is added.
- `WalkHooks::click` and `walk::click` take the buffer, and pass it to
  13F4B as its third argument and to 74024 as its second.
- The Engine's 74024 route uses that buffer for `building::activate`.

This was a pre-existing bug, not caused by the timing change: any
left-button hold in the middle region would have shown it. No earlier
block held the left button there.

tests/walk.rs now logs only the registers gen_walk's stubs log (13F4B:
EAX, EDX; 74024: EDX), and writes the planted pick into the buffer it
was handed. walk.txt is unchanged.

## Checks

- `tools/quick.sh turns walk engine_move engine_pick engine_routes
  engine_routes2`: turns.txt regenerated in full and identical ("same
  turns", 1000 s); all six tests ok.
- clippy for the crate (`--all-targets`) and for view/ (`--features audio`): no warnings.
