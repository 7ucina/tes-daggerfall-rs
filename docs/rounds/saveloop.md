# Save loop and weapon casting

## Does a save grow after a load? (docs/rounds/engine.md's open question)

**The save/load code is faithful; the growth was the Engine's turns.**

Checked against the original under the emulator on harness/scene.py's
real session (main's init into Privateer's Hold): 7A638 save, 7A983
load, save, load, save (stubbed: the input poll 12B136 and presentation
12A2D0/12A274/698AF/69D36/4F3F6/C010F/72AA0/78C79; everything else real).

| | SAVETREE.DAT, save 1 / 2 / 3 | AT65535.AMF after the first load |
|---|---|---|
| original, no frames | 56444 / 56444 / 56444 | written (as the port) |
| original after 8 frames (1025B) | 57052 / 57052 / 57052 | written |
| port, loading the original's save 1 | 56444 / 56444 / 56444 | written |
| port Engine, new game, no turns | 56444 / 56444 / 56444 | written |
| port Engine, new game, 8 turns | 54116 / 57052 / 57052 | written |

- The first load writing ARENA2\AT65535.AMF is the original's own
  behaviour (the area left while the world's id is FFFFh).
- From the original's own save the port's save/load is size-stable, and
  its record tally by kind equals the original's. The bytes differ only
  in object ids (238 of 56444 bytes, all id words: the ids come from the
  seed and tick count, which differ between the runs).
- The growth comes from the Engine's 8 turns: the original's 8 frames add
  eight kind-21h flats and keep all 42 kind-22h markers; the Engine's 8
  turns add the same eight flats but lose four kind-22h markers (734
  bytes each = 2936). The load then rebuilds them
  from the block data, hence 54116 -> 57052.
- Why the Engine's turns lose them: its start position differs from the
  original's. After 4F4B7 the original's camera [195AA4] is at
  (3590654, -5, 11189641); the Engine's at (3591279, -1559, 11188465).
  From there four creature markers are in the sweep's reach (7D819:
  2599F places them, the creatures then go), from the original's none
  are. Suspects, both in the Engine's defaults, not in ported routines:
  9A6D0 (the start marker; front-end round, composed from the decompile,
  not differentially checked - the movement round is checking it) and
  the floor height (2455D answered by default: y -1559 vs -5).
- Not committed as a vector: the comparison needs the original's real
  session (harness/scene.py), which the port can't build yet (the inits
  round), and real save files can't go in the repo. The probe is
  reproducible from scene.py: save/load/save with the stubs above.

## Weapon casting 5A9F8 from the damage callers

`DamageHooks::strike_cast` now defaults to `damage::strike_cast_real`:
effect::strike_cast with the spell runtime's hooks answered over the
caller's DamageHooks (`Eff`: DamageHooks forwarded; SpellHooks, ItemHooks,
MissileHooks and EffectHooks by address through a new
`DamageHooks::effect_call`, `quest_call` by default; nothing once the
original has stopped). The stale word comes from a new
`DamageHooks::strike_stale` (0 by default). Every existing implementor
already overrides strike_cast, so nothing else changes; RealBreak
forwards the two new methods.

gen_death aim block 2 (own stream seed*1000+2, 200 lines after the 2300
earlier ones, which are byte-identical): the player's weapon (2E2CF,
attacker the player) carries 1-3 type-2 enchantments naming spells of a
planted spellbook ([195B04] = 3A0000h, four entries, 70% in use, some
unused entries ahead with a used id), the listener [195AA4] is the
player or the weapon, and 5A9F8 runs for real in the original
(REAL['cast']). The test's recorder runs `strike_cast_real` on those
lines (the answers' fourth field 1). 187 of the 200 are weapon strikes
(the rest have no item and take another op).

The block's spells are of target kind 4 (the start does nothing more):
the whole of 5A9F8 runs - the spell object under the listener's parent,
the book search, the new id, the entry copied, the price (3A0C0), the
start's dispatch, the deletion. A cast proper (target kinds 0-3) runs the
whole spell runtime (5ABE6, the appliers, missiles, the flash): that
needs gen_effect's missile/runtime stubs in gen_death, whose hooks are
permanent and would risk the earlier lines; gen_effect's 900 strike cases
check that path against the original already. Tried as a block 3 and
backed out.

Mutations (tools/mutate.py):
- effect.rs strike_cast_ against tests/death: 5 of 10 caught (the
  listener's parent offset, the book search's used and id tests and its
  stride, the start's answer). The 5 misses all change only the new spell
  object, which a kind-4 start leaves to be deleted unread: its block
  size, kind, id, copied entry and caster byte. Against tests/effect
  (real casts read the object) 4 of those 5 are caught; the last, the
  object's id + 1, is equivalent: the start always answers 1, so the
  object is always deleted and its id never read.
- damage.rs wiring against tests/death: spell and target swapped caught;
  the stale word (`strike_stale` -> 1) missed - equivalent here, a
  kind-4 start never reads it (it is read only when a cast lands on its
  own record).

Pitfall found: 380000h, where gen_effect keeps its book, is
harness/factree.py's faction tree in gen_death (the book overwrote the
tree in the generator; the tree overwrote the book in the test).
