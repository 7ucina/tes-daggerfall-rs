# defaults-6: the rare stand-ins and "travel's remainder"

STATUS.md's round 2 (the Engine's rarely reached stand-ins) and round 6.

## Round 2: the rare stand-ins

All now run for real in the Engine (`src/enginerare.rs`, one hook line
after enginemove's in `Defaults::answer`, and CE70D in `call_out`):

| Address | What | Port |
|---|---|---|
| 4D195 (+4CFA7, 4CF37) | a creature's armour values by body part | new, `src/armour.rs` |
| 614FB (+614A9) | the 3% treasure extra (a picked 180B3A record's item and its kind-1Fh copy) | new, `creature::treasure_extra` |
| 82609 | a floor kind the player climbs onto | new, `walk::climbable` |
| CE6D4 | v by the sine at an unmasked angle (the screen shake) | new, `xnvec::by_sine` |
| CE70D | the point `len` ahead along two headings | new, `xnvec::ahead` / `ahead_by` |
| 2C406 | a person of a faction talked to: section-8 actions of kind 4Eh done | new, `quests::person_spoken` |
| 31843 | a faction's person's event to section-3 resources (2B26B) | new, `quests::faction_event` |
| 99922 | a door set moving | routed: `attack::set_moving` |
| 40C87 | the guards sent | routed: `guards::send` |
| 96F95 | an item breaks | routed: `inventory::break_item` through `damage::RealBreak` (BreakSide for `frame::ByCall` added: 63495, 728D2, 4F3F6, 8A4E4 by address) |
| 68F5E | a sound from an object | routed: `sound::play_at` |

Notes on the originals:
- 4CFA7 reads an enchantment word before testing the count, so the
  tenth (+43h + 4*10) is read; the first item with enchantment 0Ch
  (-25) or 18h (+25) ends the scan of all 27 slots.
- 614A9 counts records with no bound (a fault check ends the port's).
- CE6D4 does not mask the angle: any index reads where it lands (faults
  past the top compared).
- 31843 reads its person from `a` when `a` is kind 8, else `b`; a 0 one
  reads byte 0. The faction tree lookup is 192EE (`faction::find`).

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
to set up. They are not ported here. travel.c itself has only 9D986
("Days left", defaults-4's) and 9C27F hooked, and 9CD32/9D960 unreached.

## Tests

(see below)
