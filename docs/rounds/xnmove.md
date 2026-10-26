# Movement round: the Engine's movement, sight and collisions for real

## Inventory (Engine defaults that were movement, sight or collision)

| Address | What | Before | Now |
|---|---|---|---|
| 23C72 | line of sight | 0 (never seen) | `collide::sight` |
| 2455D | floor under an object (whole world) | 0 | `collide::floor_under` |
| 234AE | what stands under | 0 | `collide::under` |
| 23D16 | creature nearest the camera | 0 | `collide::nearest` |
| 23EC2 | a creature at a point (reach 41h in the missile code) | 0 | `collide::creature_at` |
| 2257C | a creature's move with collisions | 0 | `collide::creature_move` |
| 219B8 | a missile's move | 0 | `collide::missile` |
| 9A915 | the dungeon block under a point | 0 | `objcode::grid_at` |
| 5C448 | a frame of a missile's flight | 0 | `missile::fly` |
| 5BCDE | the player's held missile let go | 0 | `missile::let_go` |
| 74024 | activate what was picked | 0 | `building::activate` |
| 75F48 | a creature clicked (touch spell laid on it) | 0 | `click::click_creature` |
| C2000 | XnGine: the direction between points | 0 | **new port** `xnvec::direction` |
| C2043 | XnGine: a step along a direction (C2143) | 0 | **new port** `xnvec::step` |
| 234EB | the player's move | already `collide::walk_move` (stand-in kept) | unchanged |

All but C2000/C2043 were already bit-exact ports (collide.rs, missile.rs,
objcode.rs, building.rs, click.rs with their own vectors); they only
needed routing. `src/enginemove.rs` does it: one call at the top of
`Defaults::answer` (engine.rs, 4 lines). The callers hand buffers by value
(the hooks' convention); they are put back at 3EDE00h. 2257C's record
+1Ch (read from the caller's stack in the original) is 0. 23EC2's reach
is the missile code's EBX (41h, 5BCDE and 5C1CA).

C2000/C2043/C2143 are ported in `src/xnvec.rs` with `harness/gen_xnvec.py`
/ `tests/xnvec.rs`: 3000 cases (dir and step; zero vectors, lengths at
and past 10000h, overlapping buffers, buffers straddling MEM_TOP: 111
faults), all exact.

## Found on the way

- **9A915 was the creatures' killer.** 615E0 moves a dungeon creature
  under the block it stands in (8DD46 to 9A915's answer); the default 0
  unlinked every creature the frame after it was made (parent 0, out of
  every walk), so no creature in a dungeon ever stayed listed.
- **638Fh markers carry kind 40h** in the Engine's dungeon (all 14 in the
  new game's dungeon). Making one ends the game: "File ascr0149.anc not
  found in monster.bsa" (78566 formats ASCR(40h+55h)). Not chased here:
  either the dungeon builder leaves +13h unset where the original sets the
  dungeon's monster, or the original takes the kind elsewhere (78566's
  stale class word). The tests use 6390h markers.
- **No dungeon models.** All 133 kind-6 objects of the new game's
  dungeon have +47h 0 (the builders never ask 85163), so the collision
  walks meet nothing: sight is always clear, 2257C indoors doesn't move a
  creature (nothing near), missiles meet only creatures, 2455D finds no
  floor (flats keep their marker's height). The engine3d round owns model
  loading; with models present these paths need nothing more.
- A missile let go point-blank (a creature within reach of its first
  step) is hit and queued during the click, before the frame's sweep,
  whose start clears the hit queue: the hit is lost. That is the frame
  order as ported (walk before the sweep); not checked against the
  original's order here.

## Tests (`tests/engine_move.rs`)

- An aimed damage spell from the book, let go by a left click in the
  view (80A72 → 5BCDE), flies a frame at a time (5C448 under the sweep,
  219B8, C2000/C2043) and hurts a creature made from its marker (2599F
  with 2455D, 2257C; listed and kept under its block by 9A915).
- A held touch damage spell laid on the creature by activating it
  (74024 → 75F48 → 5ABE6): the pick's result (13F4B) is planted, since the
  pick needs XnGine's 12A608 (the renderer).
- The last spell cast again (5B24C on its key once the recovery is over).

- 23EC2 and 2455D as the routes answer them (`a_creature_at_a_point`):
  reach 41h, and no floor in the model-less dungeon.

## Mutants

- `src/xnvec.rs`: 24 mutants, all caught (read order and offsets, the
  zero vector, the rounding and shifts, signed vs unsigned, the 10000h
  limit's edge, the return values).
- `src/enginemove.rs` routes: 11 mutants, 9 caught. Missed, equivalent
  while the dungeon has no models (+47h 0): 23C72 answered 1 (every sight
  is clear without models) and 2257C answered 0 (indoors with nothing
  near, 2257C returns 0 without moving). Both bite once the engine3d
  round loads the dungeon's models. The first sweep's 23EC2 misses were a
  gap (no point-blank case): `a_creature_at_a_point` catches them.

## Remaining Engine defaults (by category)

- **3D / renderer:** 13F4B's 12A608 (what is drawn at a screen point; so
  clicks never hit anything), 14B45B (terrain height; needs XnGine's
  height map set up — terrain.rs, the engine3d round), the model loading
  for dungeon blocks (+47h), 135D00/135DE4 stand-ins, CE808, 25BDD, the
  drawing calls (12A4F0, 12A870, 137000, 137725, 12DB50, 144xxx).
- **Creature presentation:** 62700 (animation state; ai::act is ported,
  not routed from arrive/click/qcom's by-address calls), 6310D noises,
  69938/64589 sounds.
- **Click handlers other than creatures:** 75E08 items, 75EA2 people,
  75FFF switches, 76460 chests, 76088 doors, 762B6 corpses, 763C6 flats
  (ported in click.rs; route like 75F48 once picks hit).
- **Screens and the rest:** as listed in routing-2.md / screens-10.
