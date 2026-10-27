# UI support part 3

## The potion maker in the frame

`frame.rs` now runs the potion maker's frame 8F31F as its port (the
`screen` dispatch, `FrameHooks::screen` for a front end; the Engine
answers it as before). `ByCall` gives `PotionHooks`.

`gen_frame.py`:

- 8F31F no longer stubbed; while it runs (`INSIDE`) what the port calls
  by address is stubbed with the port's arguments: 6CB53, 135D00, 3F09F,
  3EC2A, 392AD, 69938, 9046D, 90572, the four button handlers, 8FC79
  (its own calls from 8F55F / 8F59B run for real), the namers 60430 /
  6077F / 5F75B (their first argument the chooser's stack buffer, logged
  as the port's potion.rs SCRATCH) and the fatal box 50069.
- 8F246..9046D added to `SCREEN_CODE` (XnGine's primitives for real); the
  spin on escape in 8FC79 (8FC87) joins the key-release spins.
- A new block after the modes block: 60 potion cases (mode 1, its own
  stream per case), the background, the name, chosen slots, gold, the
  shade table [136915] and the mouse on a button, a slot or anywhere.
  `FRAME_POTION_ONLY=1` runs that block alone.
- Frame sessions load no fonts, so the potion cases mostly fault at the
  font select (12DB50) after the frame opens and shades the background;
  13 exit earlier in the frame (the water's fatal box). The potion
  maker's own drawing is covered by `gen_potionmaker` (900 cases); these
  cases check the frame's routing.
- frame, frame2 and mainloop regenerated: the earlier lines differ only
  in the call log no longer holding `8f31f` (its count and digest).

## Placers, the message box, the inventory's tabs

New ports in `src/uisupport.rs`:

| Routine | Port |
|---|---|
| 76FF2 ahead of the camera | `place_ahead` (its second, 50-try path is dead: the guard compares a counter just set to 0) |
| 7716B near the camera, or at the ring 1A4CA0 | `place_near` |
| 77412 at a kind-6 marker of the camera's block | `place_at_marker` |
| 76E98 in front of the camera | `in_front` |
| 7DE82 a message printed into the box | `message_box` |
| 97D5A / 97D7C / 97D9E / 97DC0 the inventory's tabs | `inventory_tab` |
| 93ECD an empty button | (nothing) |

rand, 7D6AE, CE6E2, C7FD9, C808D, 62EF7, 9DEAC, 9A663 / 9A0A0 and the
sprintf are the existing ports; 14B45B, 4083A, 23C72, 8C4E4, 3EC2A by
address.

`harness/gen_place.py` / `tests/place.rs`: 1600 cases (1500 placers and
the box, then 100 tabs), all exact.

Engine (`src/engineui.rs`): the placers, 76E98, 7DE82, the tabs and
93ECD; 77960 for kinds 1 and 2 only. 777B8 (kind 3) is not ported: it
places through 77639, which builds a fake object on its stack (its +3
word left stale) and hands it to 76E98 and 23C72, and through 773BE's
walk (8E3F7 with 77340) and 76F3D's collision (2257C with a stack
record). Its default 0 would zero the position, so kind 3 stays by
address. `engine_routes::uisupport3_routines_run` covers the routes.

7EF86 stays a stub on both sides: it is a DPMI simulate-real-mode
interrupt (A2EAC, INT 31h 0300h via A2EC5) - hardware, no real mode in
the emulator.

## Mutation check

| Code | Mutants | Caught | Survivors |
|---|---|---|---|
| `uisupport.rs` (placers, 76E98, 7DE82, tabs) | 39 | 37 | 2, equivalent |
| `frame.rs` (8F31F through the screen dispatch) | 2 | 2 | - |
| `engineui.rs` routes | 6 | 6 | - |

- The first sweep missed 8; 6 were real gaps, closed with aimed cases in
  `gen_place`: negative ring counts (signed compare), every ring point
  exactly `lo` / `hi` across (with no spot found in the 50 tries, every
  answer 0), the markers level with the camera 50h across, the heading
  exactly 190h off the camera's bearing (C808D run by the generator), and
  12B500.. (where 7DE82 writes 92h) compared and put back.
- Equivalent: 76FF2's heading word sign-extended or not (the sum is
  masked to 11 bits, and the extension differs by a multiple of 800h);
  62EF7's arguments swapped (its distance is symmetric; the side it
  returns is unused here).
- 76E98's route needed a case in front of the camera
  (`uisupport3_routines_run`).

## Not done

- 777B8 and its helpers (above).
- The items and character screens group: equip.c's 5F1BD, 5F401,
  5F50B, 5F5E7, 60100, 61398 and inven.c's 92349, 92476, 98651, 98941
  (they make objects through 8DCE3 / 8EB88 / 5E540 - a round of their
  own).
