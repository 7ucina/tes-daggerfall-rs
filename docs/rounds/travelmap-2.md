# Round: the travel map, part 2 (fast travel end to end)

## What's exact

`src/travelbuttons.rs` ports the travel map's opening, closing and
buttons (travel.c), tested against the original by
`harness/gen_travelbuttons.py` / `tests/travelbuttons.rs`: 780 cases (600
random, 60 aimed at the top of memory, 120 aimed at edges: the plotted
place on the clip's right and top edges and just above the map, the fare
refused, the zoom's and the quarters' edges, the inn's hour and the 168h
check, the compass eighth's boundary found with C808D), all exact. Each case compares the
calls (with their arguments), the result and digests of DGROUP, the heap,
the loads' slots, the screen, XnGine's 142900..143600 (the clip, the pen,
the row table) and the player's and the locations' buffers.

- 9A993, the opening: the box up over the map (1 at once), travel not
  allowed ([1789FA]), the dungeon or building with [196280] (a box),
  enemies near (a box), the inn and ship options dropped where the fare
  (9D61E, run for real) can't be paid (7F2A8), the art loaded (TELE00I0
  for kind 100), FMAP_PAL.COL and CD367, the state cleared, mode 13h.
- 9B2E2, exit (and the journey's own close, 100): on a region's map back
  to the whole map (9BE38); on the whole map closed (the screen cleared,
  CDD81, 4FF2E, the home region's locations 1DD39, 1DFA2, the twelve art
  blocks freed for real at their lines 17Ch..188h, mode 0).
- 9BD31, the map clicked: the right button zooms (9D515); the left on the
  whole map picks the region of the pixel's colour and shows it (9B81A:
  its FMAP file printed and loaded, its locations and names, the known
  places plotted onto the map by 9B647 with XnGine's pixel A134C, the
  player marked by 9B97D), on a region's map plans the journey (9CC3F).
- 9D487 / 9D3D2 the sub-maps, 9D6F8 "I'm at", 9D8BD the known-regions
  quarters, 9BEA6 the dialog's options (the fare refused: message 1C6h;
  the minutes again, halved when reckless), 9C229 / 9C27F cancel.
- 9C29C teleport and 9C3E7 the journey: the compass eighth of the place
  (C808D for real), the question 3F2h when 3C6F1 or [1962A2] asks, the
  fare paid (7F1E3) or +85h cleared, 9CEC4 travelling, the map closed,
  876AD entering the place, the inn's hours (4AB2F to 172h / 712h, or
  442h at night inside), the heading word, 874C0 putting the player at
  the entrance on the side approached (its writes in the original's
  order: a fault reading z leaves x placed), 3CCA3 after 168h minutes,
  the screens cleared.

The VGA page's clear (A0040 of A0000h in 9C3E7) is a call on both sides:
in the flat layout A0000h lies inside the code object, and clearing it
for real wipes the C runtime (the original then faults in its next
memset). damage.rs and crime.rs do the same.

## Routing

- `src/frame.rs` runs 9AC43 as `travelmap::frame` through the adapter
  (its callees by address); `gen_frame.py` lets the original run it and
  stubs 9A993 (answering "not open"). frame, frame2 and mainloop were
  regenerated; all three pass.
- The Engine (`src/engine.rs`): 9A993 and the ten button handlers answer
  with the ports; `FrameHooks::screen` draws 9AC43 with `Screens`, whose
  `MapHooks` / `ButtonHooks` load the files for real (`disk::load_file`,
  with the palette's destination), use money.rs (7F2A8, 7F1E3), travel.rs
  (9CC3F plan_journey, 9CEC4 travel_time with the real terrain and
  time.rs), enter.rs's `relocate` for 876AD, and map.rs for 1DD39, 1DF08
  and 1DFA2. 7DDC9 answers yes. 4AB2F, 14B45B, 3CCA3, 3C6F1, CD367 and
  the find prompt's 142790 / 8C566 / 3EC2A stay with `Defaults::answer`.
- `tests/engine_travel.rs`: outdoors in region 11h (scene_at), the map's
  binding opens it (mode 13h), a click on region 11h's colour shows its
  map, a click on a place picks it and raises the dialog, the begin
  button's click travels: the map closes, 17908 minutes pass and the
  player is at the place. 9A993, 9AC43, 9C3E7, 9CEC4 and 876AD are never
  defaulted.
- `dagger-view --shot ... --start 11,b3,t --press 0,11,0` (the new
  `--start`) shows the travel map drawn by the port.

## Mutants

`src/travelbuttons.rs`: 79 mutants, 74 caught, 5 missed, all equivalent:

- 9D515's clamps `+ 50h > 13Fh`, `+ 28h > 94h` as `>=` and `< 0` as `< 1`:
  at the edge the corner is set to the value it already has (EFh, 6Ch, 0);
- 9BEA6's `n < 2` signed as unsigned: n is a button's index, 0..9;
- 9C3E7's last `[195D48] = 2710h` dropped: 9B2E2(100), run just before,
  stores the same.

The first sweep missed 14 more, all real gaps closed by the 'edge'
stream and wider values: [195B14] 100h (read as a dword), the own ship 1
and 7, the plot's sub-map origin with two sub-maps, the clip's edges, a
place just above the map (its row FFFFh + 1 a word 0), 12B508 (now
digested), the eighth's +20h, the inn's 438h, the heading word put back
(876AD's stub turns the player), the 168h boundary, the quarters' BAh
row, the block's +22h of 2.

## Remaining

- 8C566, the find prompt's input field (XnGine 142790 and the message
  box's text entry), is still by address in the Engine; the find button
  opens the box without a field.
- 4AB2F (time passing at the inn) and 14B45B (the ground's height) are
  Engine defaults here; screens-11 owns 4AB2F.
- The palette FMAP_PAL.COL isn't applied in the Engine (CD367 answers 0),
  so the view shows the map in the world's palette.
- 9CEC4 in the Engine passes the journey's time inside travel_time; the
  arrival's town isn't drawn until the 3D outdoor view lands (engine3d-2).
