# defaults-6: the rare stand-ins and "travel's remainder"

STATUS.md's round 2 (the Engine's rarely reached stand-ins) and round 6.

## Round 2: the rare stand-ins

All now run for real in the Engine: `src/enginerare.rs`, one hook line
after enginemove's in `Defaults::answer`, and CE70D in `call_out`.

| Address | What | Port |
|---|---|---|
| 4D195 (+4CFA7, 4CF37) | a creature's armour values by body part | new, `src/armour.rs` |
| 614FB (+614A9) | the 3% treasure extra (a picked 180B3A record's item and its kind-1Fh copy) | new, `creature::treasure_extra` |
| 2C406 | a person of a faction talked to: section-8 actions of kind 4Eh done | new, `quests::person_spoken` |
| 31843 | a faction's person's event to section-3 resources (2B26B) | new, `quests::faction_event` |
| 40C87 | the guards sent | routed: `guards::send` |
| 96F95 | an item breaks | routed: `inventory::break_item` through `damage::RealBreak` (BreakSide for `frame::ByCall`: 63495, 728D2, 4F3F6, 8A4E4 by address) |
| 68F5E | a sound from an object | routed: `sound::play_at` |
| CE70D | the point ahead along two headings | routed: `missile::ahead` (on 73980's cleared stack copy, SCRATCH_VA) |
| 82609, CE6D4, 99922 | climbable floor, the shake's sine, a door moving | master's ports and routes (`walk::climbable`, `xnvec::sine_times`, enginemove); this round's duplicates were dropped at the merge |

Notes on the originals:
- 4CFA7 reads an enchantment word before testing the count (the tenth
  is read); the first item with enchantment 0Ch (-25) or 18h (+25) ends
  the scan of all 27 slots.
- 614A9 counts records with no bound (a fault check ends the port's).
- 31843 takes its person from `a` when `a` is kind 8, else `b`; a 0 one
  reads byte 0. The faction lookup is 192EE (`faction::find`).

## Tests

- **gen_rare / tests/rare.rs (new): 2000 cases, all exact** - armour
  (with aimed enchantment lists: ten that don't count then one that
  would, an end word before one that would; only the last slot 1Ah
  filled), the treasure extra (real item maker, magic items recorded),
  82609, CE6D4 (angles landing past the top: faults) and CE70D
  (`missile::ahead`, points at the top). Digests: the creature, the
  player, the point, the message, the memory checker's note, the arena,
  the top dwords, the seed.
- **gen_quests: a second stream of 600 cases** (its own seed, argument
  5) after the first 3000, which are byte-identical: 2C406 and 31843 on a
  planted faction tree and section-3 resources, with aimed actions and
  resources at and past the counts. All 3600 exact.
- `tests/engine_routes.rs` `rare_routines_run`; `engine_passing`'s
  guards test now checks 40C87's effect (the countdown) rather than a
  default answer.

## Mutants

| File | Mutants | Missed | Why |
|---|---|---|---|
| armour.rs | 34 | 4 | equivalent on the game's data: shield row 4 would read `0c 0d 0f 12` (none a part); the rows list distinct parts (a missing `break` changes nothing); slot 0's item reads zeroed low memory; +22h's sign can't put it in 7..10 |
| creature.rs (614FB) | 15 + 2 re-run | 4 | equivalent: the records' words +6 and +8 are first 0 at the same record (20); a new object's +15h is 0 and +26h stays 0; every record's last byte is 0 (2 more didn't apply) |
| quests.rs (2C406, 31843) | 31 + 4 re-run | 2 | equivalent: an id from 8000h is never found by 192EE, so the id's and the record's sign-extension never meet |
| xnvec/walk (dropped for master's) | 13 + 4 | 0 | |
| enginerare.rs routes | 7 + 2 | 1 | 31843's argument order: no running quest in a new game, so not observable in engine_routes (quests.rs's own vectors check the routine) |

## Defaults inventory

ENGINE_DEFAULTS over turns.rs and every engine_* test (all passing):
54 addresses before (this round's base), 33 after on the merged tree
(master's rounds took others meanwhile). None of this round's addresses
is left; still listed: 12B47E 13A52 152B00 152C40 25BDD 28940 29958
2B5EF 2FA97 3A3CE 3C4DE 3EC2A 3EDF4 3F09F 42F0F 4F3F6 50E3F 51B3E 51DCF
687C5 6A319 7CA1F 8DA91 9046D 93A6A 93DCB A0040 C7F00 CDC99 CDD81
CE88D CE8B2 CE8C4.

## Round 6: not travel

STATUS.md's "travel's remainder" (9F4DE, 9E9C2, 9F9A7, 9E4AF, 9F253,
9DF2C) is mislabelled: modules.txt's travel.c+ range runs past travel.c
into the HMI SOS library and the C runtime. 9E9C2/9E8FF are SOS's driver
system (loading a .386 driver image), 9F4DE/9F9A7 the digital driver's
init/uninit, 9F253 the MIDI driver's uninit, 9E4AF part of SOS's timer
set-up, and 9DF2C the C runtime start-up up to main (modelled natively by
`boot.rs`). defaults-3 left the drivers' own loading by address on
purpose: the port runs its own OPL3 driver (`opl3drv.rs`) and the front
end mixes the digital voices, so there is no loaded driver code for these
to set up. Not ported. travel.c itself has only 9D986 ("Days left",
defaults-4's) and 9C27F hooked, and 9CD32/9D960 unreached.
