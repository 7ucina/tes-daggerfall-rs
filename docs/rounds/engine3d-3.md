# Engine 3D round 3: 830C7 over synthetic objects, its callees, the doors

## New vectors

**gen_viewobj / tests/viewobj** (800 cases, all exact; ~5 s): on the scene
session (Privateer's Hold), one object of every kind built in the scratch
at 1F00000 (its parent at +800h, a creature's script at +900h, a block's
lists at +A00h) and the globals 830C7 reads set by the case, then 830C7
with EBX 0. Compared: EAX, XnGine's state C0000..160000, the scratch, and
the calls to what is still answered by address. The kinds: 2 (record 3E6h
and not), 6/20h (own-record headings, the 262h/20h or, +23h), 7 (parent
kind 4 or flickering), 8, 9 (in flight, frames, 5C6A2 at 8000h), 12h
(creatures with random scripts, flying ones, file 118h/119h lights), 21h,
22h (markers), 2Ah, 2Bh and 38h (model and flat lists, file 0D2h lights,
0C7h markers, town flats' C9h sounds with rand's seed set so half the
cases pass 85DE4's chance), 35h, and any other kind now and then. Models
are the scene's (kinds 6/20h) or, now and then, any number (the fatal box:
an `exit` line, the port must report the archive's error). Every eighth
case is the moving doors 99A37, every eighth from the fourth the player's
light 86149.

## New ports

- **src/xnanim.rs**: XnGine's flat animation VM - C013B (a state asked
  for taken), C019C (once per tick of the rate; the wait), C01EB (the ops
  0..0Bh from the table at C0000, frames as negative bytes), C02E9/C0307
  (the 8-bit random with its divide-by-zero case). An op past 0Bh calls
  the table's data: the port stops (`bound_stop`) and the generator
  stops the original at C01F2 the same way; a script looping without a
  frame is bounded at 10000 ops (`bound.count` at C01EB).
- **src/view.rs**: 7E1A7/7E246 (kind 2Ah's frames), 73ADF (record 3E6h's
  heading from its flight direction, through the checked memcpy and
  **xnvec::angles**, C2068/C2088/C20B8), 85DE4 (a town flat's sound),
  86149 (`player_light`), 99A37 (`doors`, with 99B86's sphere test
  through modeltest.rs). 7D6EA goes to money.rs, 5C6A2 to missile.rs.
  All are routed in `view::route` for the Engine.

## Port bugs found

- 135DE4 saves its EBX argument (the frame, [ARG_FRAME]) and the state
  digest sees it. 830C7 hands it the caller's stale EBX: for a creature
  the new picture word over the caller's high half, for 7E246 the view
  depth 154D00 leaves in EBX (negated when queued). `queue_flat_ebx`
  returns it; `object_ebx` takes the caller's EBX (`object` passes 0:
  the walkers' EBX is not modelled).

The first vectors queued nothing: the session's queue counts (lights,
objects, flats) are past their limits until a frame resets them, and the
surfaces 154D00 fills live in the arena, outside the state digest. Each
case now sets the counts, half the cases make the view matrix the
identity with objects in front of the camera, and the queued surfaces,
the doors' list 1AA604 and the deletion queue 1A51E8 are digested too.

## Mutants

**xnanim.rs: 38 mutants, 33 caught, 3 missed, 2 did not build.**
- Equivalent: C019C's "no carry" after a wait counted down or skipped
  (FFh) against a carry - C013B calls C019C again, which carries at once
  (the tick is the same); twice.
- Not reached: op 9's clear when +10h has bit 15 and b+1 is 0 (op 9 is
  reached, that combination not). **Caught now** (audit-8): gen_viewobj's
  last 8 aimed cases run a creature whose script is `9 b; 3 f 1; 4 10h`
  with the flags' 8000h set (b+1 0 four times, then 1, 80h, FFh); the
  original clears the bit as the port does, and 5 mutants of op 9 (the
  mask dropped or FFFFh, the clear dropped, the test inverted, always set)
  are all caught by viewobj.

**view.rs (this round's code and engine3d-2's survivors): 84 mutants,
66 caught, 18 missed.**
- Equivalent: 7E246's `now` signed or not (its top bits are shifted out
  of +13h's word and of the << 5); `0..=7D0h` against `0..7D0h` (t is a
  multiple of 20h, 7D0h is not); the player light's, the flicker's and
  kind 7's level signed shift (no noise value or level product here
  reaches 2^31); 99A37's mask of +2Bh's top two bits (x 16h moves them
  past bit 31: & 7FFh keeps none).
- Not reached by the data (as well as below): 85DE4's arguments' order
  and its 300h tie.
- Not reached by the data: record 3E6h's model (8523E gives 0 for it in
  this climate: own_model's +2Ch/+30h/+34h and 73ADF's & 7FFh); the
  262h/20h heading or (no such model); the climate's variant in
  model_of (the scene's models have none); a flying creature on its
  floor's tie and 85DE4's rand() exactly 64h (85DE4 is rarely reached:
  a queued town flat of file C9h within 300h); kind 9's in-flight scale
  (the scene's flats have no frames); a town block's file D2h light
  height.
- Later (fin-E): gen_viewobj's aimed cases catch all of these but
  85DE4's argument order, which is equivalent because C7FD9 is
  symmetric. See docs/rounds/fin-E.md.

**xnworld.rs**: the two mutants engine3d-2 left unchecked (the far-x
edge test, `LOADED |= bit`) are caught by the tightened vectors.

## Not done

- **Water** 12F79C: XnGine's hand-written span pass with patched code and
  calls through [12DE04]; not started.
- **73B3E** (record 3E6h's flight: the player's arrows) still goes by
  address: it pulls in the attack code's damage and hits (219B8, 69938,
  2D62F, 972C7, 73F5D, 64589).
- 99B86's model test only runs with no model at +47h in the vectors.

## Checks

After merging master (bd9e754): quick.sh passes viewobj, view, viewparts,
xnworld and every engine_* test but engine_talk; gen_viewobj is
byte-identical under LEAKCHECK=1 and the four tests pass under it;
clippy is clean. **engine_talk** (`talking_to_a_creature_opens_the_
conversation`: mode 0, not 0Ch) fails here with master's own src/view.rs
swapped in too, so it isn't this round's code: it fails on master as
merged.
