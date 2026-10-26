# Round: the travel map (9AC43)

## What's exact

`src/travelmap.rs` ports the travel map's frame 9AC43 and the routines
it draws with; `src/xnline.rs` ports XnGine's line 1532B4. Both are
tested against the original by `harness/gen_travelmap.py` /
`tests/travelmap.rs`, which compares the full 320x200 screen, DGROUP,
the colours, the heap, the line's deltas (153000, in XnGine's code
segment), the work buffer, the pen and the mouse bytes:
900 frames (600 random, 300 aimed) and 600 single lines, all exact.

Ported for real:

- 9AC43, the frame: the background copy, the region's map, the
  sub-map buttons, the dialog or the hover and the blinking, the place
  found by name (9CACB, travel.rs) with its cross hairs and the
  journey question's timer, the find key and the buttons;
- 9D764, the region labels (lit or dim by the known-regions byte);
- 9D5AC with CDD49, the zoomed map (4x4 pixels);
- CDD6C, XnGine's palette blink (one colour of the whole map set to
  F4h);
- 9C00A, the travel dialog: the option markers, gold, fare (9D61E,
  travel.rs), days, destination; teleport's single name;
- 9BAC1, the hover, and 9C860, the nearest-location pick (C7FD9,
  attack::across);
- 9C73D, the find prompt (also the find button's handler: a button
  whose handler is 9C73D runs the port);
- 1532B4 / 1532D4 / 153210 / 153188 / 15310C, XnGine's line: the
  clipper (its divisions under the divide-error handler), the column,
  the row and the slanted drawers (16.16 by the reciprocal table
  147980).

The art is real (TRAV0I00/01/03/04, TRAV01I0/I1, TRAVA..DI05, TELE00I0,
MBRD00I0, every 51212-byte FMAP*.IMG), loaded at fixed places on both
sides. The two spins on [142324] (the keyboard interrupt clears it)
stop as a bound: the port's `key_wait`, the generator's
`bound.count` on 9AF85 and 9B0F6.

Hooks (logged): 9A993 open, 3F09F message, 7DDC9 question, 9CC3F
plan (ported in travel.rs; called through the hook here), the other
buttons' handlers (9B2E2, 9BD31, 9D487, 9D6F8, 9D8BD, 9BEA6, 9C3E7,
9C229, 9C29C, 9C27F), and the prompt's 69938 sound, 142790 and 8C566
input field (the generator's stub types the line's answer) and 3EC2A
message box.

## Mutants

- `src/xnline.rs`: 45 mutants, 16 missed (to be confirmed by the final
  sweep), all equivalent or out of reach:
  - the clipper's `x0 > x1` / `y0 > y1` swaps as `>=`: with equal ends
    the swap only reorders the other coordinate, which the y sort and
    the row drawer's own sort undo;
  - `x0 < left` / `y0 < top` / `y1 > bottom` as `<=` / `>=`: at the
    edge the quotient is 0 and the end is set to the value it has;
  - `dy != 0` as `dy != 0 && dx != 0`: with dx 0 the quotient is 0;
  - `y0 >= bottom` as `>`: a line left with both ends on the bottom row
    goes to the row drawer, which refuses that row;
  - the column's and the row's edge checks (`x >= right`, `y0 >
    bottom`, `y1 < top`, `y >= bottom`, `x1 <= left`, `x0 >= right`)
    with the other comparison: the clipper never lets those values
    through (a y cut moves x only towards the other end);
  - the slanted drawers' swaps as `>=`: their ends never meet there;
  - `|dx| - |dy| >= 0` as `|dx| >= |dy|`: differs only when the
    subtraction overflows (deltas past 2^30), out of reach of the map
    and of a drawn line.
- `src/travelmap.rs`: 131 mutants (final count in the last sweep below).
  Equivalent:
  - the pick's `sw(AC06) > ABh`: the hover returns above that row
    before calling the pick;
  - `d < best` as `<=`, `best < 2` as `d < 2`: only `best < 2` is
    used, and it first holds at the location that made it so;
  - the whole map's colour range to C0h: TRAV0I01 has no C0h pixel
    above row ACh (nor BFh);
  - `TEXT != 0 || region != 0`: an empty text draws nothing;
  - the second `key_wait` dropped: the first one already stopped on
    the same byte, which nothing in between clears.

## Remaining

- The other buttons' handlers (the region/sub-map selection 9BD31 and
  9D487, the dialog's options and buttons 9BEA6, 9C3E7, 9C229, 9C29C,
  9C27F, exit 9B2E2, 9D6F8, 9D8BD) - their logic and the draws they do
  in the same frame.
- 9A993, the open (it loads the art through 6CB53 and checks day/enemy
  rules); 9CC3F runs through a hook here (it's ported in travel.rs).
- 3EC2A, the message box itself (screens-7's round), and 8C566's input.
- Engine routing: frame.rs still calls 9AC43 by address.
- Still unported screens (from screens-6): 56004, 8B080, 75968, 75BF2,
  76826, 75101, 5D876, 433DA, 2F992, 14EA8, 3CA57, 13C56, 30D02, 76AF4,
  3CFB9; trade 685EC is the haggle's state machine, not a screen.
