# Engine 3D round 4: the water surface, the arrows' flight

## Ported

- **src/water.rs**: XnGine's water surface 12F79C with its horizon
  12F59C (the pair at 12F49A by heading, through the view matrix 13749E
  and the clipper's near and y planes 158A90/158A04/158978 -
  `poly::intersect`, now public), the rows' 1/z stepped through the
  patched immediate at 12F976, each row's ripple (12E938/12E618/12EC58
  into [12DE14]), the S-buffer rows' span lists, and the unrolled run
  12F9E0 (15h bytes a pixel, a `ret` patched in at 12EF78's offset and
  8Bh put back). Routed in `view::route` (frame.rs's camera calls it
  away from the water's level), so the Engine draws a flooded dungeon's
  water. Bounds: a span list walking round a cycle (12F900 revisited in
  a row), a count whose run offset isn't one of the run's 641 pixels
  (12F9C6).
- **attack::arrow_flight** (73B3E): an arrow a frame in flight - dropped
  past 800h from the camera; stepped 28h (C2043) and moved with
  collisions (219B8); a creature's arrow near the camera (< 7Dh) strikes
  the player, the player's strikes the thing (64589) or creature (flags 8)
  it met or the nearest listed creature within 8Ch (73F5D); the strike is
  the sound 69938, the blow 2D62F (slot 13h, the player as attacker) and
  the arrow given to the target (972C7), then the arrow deleted (7D6EA).
  Routed in the Engine (enginemove: 830C7's record 3E6h).

## Vectors

- **gen_water / tests/water** (600 cases, all exact, ~5 s): on the scene
  session; the case's level, camera y and heading, a view matrix (a yaw
  from the heading and a pitch, or any dwords), the rows' clip, the
  view's x/centre/focal, the shade table pointer and the pitch; the
  screen and round it (screen - 1000h .. +21000h, the shade table
  inside) fill(seed); the rows' heads at the case's span lists in the
  scratch. A dry run (lists empty) reads the water's 1/z, step and
  ordered rows, so the lists' 1/z lie at, about and away from the
  water's, and a third of the cases set the clip at the water's own
  rows (ties, 2-3 rows, inverted, negative). Compared: XnGine's state,
  the region, the scratch, the clipper's new vertex. Outcomes: 225+ ok
  drawn, 270 ok with nothing to draw (the horizon off screen), ~60
  bounds, ~45 faults (rows off the wave tables).
- **gen_arrowfly / tests/arrowfly** (600 cases, all exact, ~18 s): on the
  scene session, the arrow, a creature (now and then holding an arrows
  stack), a thing and the camera placed by the case (distance edges
  aimed: 7Ch..7Eh, 7FFh..801h, 2^31 in height; the creature at
  8Bh..8Dh); 219B8 answered with the case's flags and [195C48]; the
  blow's unported callees logged (frame.rs ByCall's addresses) and
  answered 0; 2D62F's uninitialised word (ebp-2Ch) made 0 at its entry
  (the tests' `stale`). Compared: EAX, the calls with their arguments,
  and every byte of memory the call changed (address/value pairs; the
  stack and the port's stand-ins 3D0000..400000 left out).
- **tests/engine_arrow**: a quiver of ten under the player in the new
  game, an arrow loosed (73980) at a creature met there: it flies through
  the Engine's turns (73B3E, 219B8, C2043 run for real) and the creature
  keeps it.

## Mutants

**water.rs: 77 + 19 mutants; every miss is equivalent or unreached.**
- Equivalent: re-reading [147954] after the clip (EDI); the 1/z as
  unsigned in the row product (it is below 2^31); `>= 641` (the table's
  641st entry is 0); `<` for the rows' order (equal rows have returned);
  the top/bottom clip ties (`top >= BOTTOM`, `bottom <= TOP`: the clamp
  then leaves 0 rows) and the clamps' ties (clamped to the same value);
  `x <= end` (x is the end either way).
- Unreached: the clip's `& !plane` and the carry's 4 bit (a clipped
  vertex lies on its plane; only a rounding past it would set the bit
  again); a drawer [12DE04] other than 12F9A0 (no game sets it).

**attack.rs arrow_flight: 26 mutants, 25 caught; 1 equivalent** (the
height's sign: C7FF4 takes its absolute value). The first sweep missed
the distance edges, the high byte of +19h, the sounds' other arguments
and an estimate past 2^31; the aimed cases above catch them.

## Not done

- No `gen_view` case with water: the scene sessions have no water level;
  water.rs is checked on its own and routed (frame.rs calls it for a
  level other than 10000).
- view.rs's "not reached by the data" survivors (record 3E6h's model,
  262h/20h, the climate variants): not re-aimed here. fin-E's aimed
  gen_viewobj cases catch them (docs/rounds/fin-E.md).

## Checks

After merging master (261c8d8; the generator list resolved with
merge_gens.py): quick.sh passes water, arrowfly, engine_arrow, view,
viewobj, engine_move, engine_cast and engine; gen_water and gen_arrowfly
are byte-identical under LEAKCHECK=1 and the four tests pass under it;
clippy is clean for the crate and the view.
