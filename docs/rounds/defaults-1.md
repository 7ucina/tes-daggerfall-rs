# Defaults round 1: time passing, saves and travel

Scope: the "time passing" and "saves, travel" groups of the Engine's
defaults inventory (wholeframe-5.md), less fatigue 72360 and the
journey's time handling (wholeframe-6's).

## Inventory

Measured with `ENGINE_DEFAULTS` over turns.rs and every engine_* test
(`target/inv/run.sh NAME`, distinct addresses answered by default):

- **before (master cd10434): 75**
- **after (this round alone, on cd10434): 63** - gone: 1DF7F 20057
  278E4 3CCA3 4B9A1 4BA0F 5A72F 676A4 6A654 72AA0 86D37 8A9A3 8B3EA;
  new: 40C87 (only engine_passing's own guards test reaches it).
- **after merging master (wholeframe-6/-7: 72360, 34F3F, 26565): 59.**
  Of this round's groups only 28940, 3C6F1, 78C79, 9D986 and A0040
  remain (below).

## turns.rs

8B3EA's reset of the walks' tally [195B84] was the last difference in
the pass-out block and (with wholeframe-7's 26565) the rest block: on
the merged tree all 384 turns match, and MATCHING is now
`[64, 64, 64, 32, 32, 32, 64, 32]` (raised here, at the coordinator's
request).

## Mutants

src/passing.rs: 46 mutants, 43 caught, 3 missed, all equivalent:
- the spell points' clamp `< 0` as `< 1`, and an attribute's `< 1` as
  `< 2`: each only differs where the value is already what the clamp
  writes (0, 1);
- dropping the drained word's `-= 1 - attribute` after the clamp: the
  attribute was just set to 1, so it subtracts 0.

The first sweep's other gaps (the tally and the deletion queue never
seeded, the entity always the player object, no poison landing on an
edge) were closed in the generator. The Engine route arms in
enginetime.rs are checked by tests/engine_passing.rs (each address run
for real, not counted, and its effect), not swept.

## Ported (src/passing.rs), routed in src/enginetime.rs

All bit-exact against the original in harness/gen_passing.py /
tests/passing.rs (2000 cases on a booted object session, the player and
its children made with the original's 8DCE3 on both sides; DGROUP, the
arena, its top and the rand seed compared, and every stubbed call):

- **8A9A3** the walk over kind-0Bh records (+15h bit 8000h), each
  record's block to the callback, one answering 0 deleted (8DA4D). The
  poison's day **8AA11** runs as part of it; other callbacks by address
  (the Engine runs 8AC9B effect::drain_drift and 65C38
  disease::daily_tick).
- **8AA11** a poison's day: the strength rolled first (always), FEh days
  over, FFh for ever, else a day counted off and the last ends it; the
  attributes, health (+7Ch), fatigue (7242F) and spell points (+8Dh)
  drained, death (2ECBE) at 0 or less, the message line.
- **278E4** carried letters (kind 33h) older than A8C0h minutes deleted.
- **4B9A1** above level 8, in a town, inside the location (86560): the
  guards (40C87(0)) on every 30th minute.
- **4BA0F** the ruler's event due: 5 standing off each of the 62 regions
  (the same block tested each time round, kept).
- **8B3EA / 8B341** expired timed items (kind 2, +15h bit 1000h, +2Bh
  below the clock) unequipped (counted in [195B84]), queued (7D6EA) and
  deleted (7D723); the hands redrawn (728D2) if any was equipped.
- **6A654** the checker 6A319 with its dword nesting count raised and
  back; **72AA0** 728D2 then 6A54B(2C0h).

## Routed to existing ports (src/enginetime.rs)

- 5A72F: wholeframe-6 routes it already (engine.rs, enginecast::tick).
  enginecast's `Casting` is now `pub(crate)` and a `TickHooks` too, for
  the walk's 65C38.
- 86314 (a region's area left): Defaults' `leave_area` only counted
  86D37; it now runs enter::leave_region.
- 676A4 disease::curse_takes_hold, 66B7A/66C5B skill_bonuses_off/on
  (a `CurseHooks` adapter: the picture, the message and the equipment's
  calls by address)
- 3CCA3 character::skill_tally (its calls by address)
- 86D37 enter::leave (save.rs's load), 1DF7F map::load_region (moved
  out of the counted defaults), 20057 map::terrain_at

tests/engine_passing.rs checks each route in the Engine.

## Left (not ported here)

- **26565** and **34F3F**: ported by wholeframe-7 and -6.
- **9D986** the journey's "Days left" screen (drawing, 7CA1F, CDD81).
- **28940** the automap files pruned from disk (DOS find/delete).
- **78C79** the monster pictures reloaded on a load (12FCE/13260, 78B8A).
- **3C6F1** what a journey would leave behind (3C610, 3D412).
- **A0040** stays a stub on both sides (the journey's clear of the VGA
  page, which is game code in the flat layout).
- 72360 and the journey's time handling: wholeframe-6.
