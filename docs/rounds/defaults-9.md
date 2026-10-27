# Defaults part 9: STATUS.md rounds 1 and 2

## Round 1: the six unowned Engine stand-ins

| Routine | What | Now |
|---|---|---|
| 4B796 | today's holiday told: 4A98C on the clock [195BF4] and region byte [196268]; if any, [12B508] = 92h and TEXT.RSC 209Dh + n shown (3F09F, EDX 1) | ported, `smallbits::holiday_notice` |
| 82487 | the riding sound let go: [1A5AD0] set to -1 *before* it is asked about, so 696F9(-1) and maybe 696A3(-1) - the channel it held is never the one let go (kept) | ported, `smallbits::ride_sound_release` |
| 60430 | a magic item made | routed to `magicitem::magic_item` (`RealItems`, the spell costs 3A0C0 for real) |
| 97101 | an item given | routed to `inventory::give_item_checked` |
| A0024 | the game's free | routed to `heap::release` |
| A2504 | SOS start sample (from the VID player) | left: the digital driver's call; with sound on engineaudio.rs takes it (defaults-3: the front end mixes the voices) |

## Round 2: the spellmaker, the sheet, the logbook

- **The cost formulas 3946E, 3978C, 39635, 395AA** were already ported: they
  are four of spell.rs's seven formulas (`cost_formula`, 3937B..3988A by
  17B202), reached through a jump table the coverage tool doesn't follow -
  a misclassification in STATUS.md, not work left.
- **39C09, the spell library's pick**: ported, `spellmaker::pick_library`
  (39D24's list, font 4, the popup 7D3CA run a frame at a time through
  425F2/12B136/7D5D9: -1 and every other negative word but -2 keep it
  choosing - the pointer 12B2D3 and the screen copied to the VGA page
  A1023; -2 gives 0; a row n the work buffer's n-th named record). New
  `PickHooks`; frame.rs's `ByCall` answers them by address. Routed in the
  Engine under a feed only (it loops until the popup answers), and the
  Engine now takes A1023 to the VGA page as the frame shown to the front
  end (`Defaults::present`).
- **3C0D3, the sheet's "other skills" list**: ported,
  `charsheet::other_skills` (every skill not among the class's twelve, two
  columns of alternating formats, the colour 60h only when the raised flag
  has a bit in its low word - 3C0D3 tests the word, so skills 16..31 never
  colour; kept), routed.
- **3C8B2, the attribute arrows**: ported, `charsheet::arrow` (paced by the
  BIOS ticks [46Ch] against [190BE4], at least 6; button 15h raises while
  points are left and the maximum is under 100, any other lowers while the
  maximum is above its floor at 190D8C), routed. The frame's sheet buttons
  now pass their number in EAX, as 3B59E does (frame.rs `SheetHooks::button`).
- **6AED1, a quest's logbook line**: ported, `logbook::add_entry` (6B2E2
  first, the walk's own forgetting, the found or first empty entry - none
  free leaves the index -1 and clears the 14h bytes before the first
  entry; the message to `slot` mod 10 above 9, the clock, the place
  name), routed.
- **6B130 (talk's "copy to the logbook" file append)** not done: it writes
  copyfile.dat through the DOS model (6CE7E/6CDAB/6CE0D/A006E/A0B42/9DEA7
  and the trim 6B24F); left for a round with file-write coverage.

## Tests (all cases exact; the master cases byte-identical prefixes)

| Generator | New stream | Cases |
|---|---|---|
| gen_smallbits | holiday (aimed at the holidays' days, either side) and ride; logadd (planted quests, a full logbook, negative and >9 slots, the memory checker on in a third) | 300 + 300 (1500 -> 2100) |
| gen_charsheet | others and arrow (the player block digested on these lines: the arrows' words) | 160 (560 -> 720) |
| gen_spellmaker | pickrun: the real 39C09 with its popup stubbed only while it runs; rows under 100h (past 7FFFh named records the walk's word index wraps below the work buffer into memory the two sides don't share) | 300 (3000 -> 3300) |

`engine_routes::defaults9_routines_run` checks each route by its effect.

## Mutation check

| Code | Mutants | Missed |
|---|---|---|
| smallbits.rs (4B796, 82487) | 11 | 1, equivalent: 209Dh + n never reaches 8000h, so the sign extension can't show |
| logbook.rs add_entry | 23 (+3 re-run) | 5, all equivalent: the walk's own forgetting (line 12Dh, both mutants) never runs - 6B2E2 just forgot the same entries; slot `> 9` vs `>= 9` and signed vs unsigned `% 10` agree on the slots that reach them; line 13Fh's memset value is overwritten by the strcpy's before anything reads it |
| charsheet.rs (3C0D3, 3C8B2) | 30 + 6 re-run | 2, equivalent: the mc_site lines 17Bh and 185h are overwritten by the strcat's own site before anything reads them. The first sweep's arrow misses were a real gap (the player block wasn't digested) and are caught now |
| spellmaker.rs pick_library | 14 + 3 re-run | 2, equivalent or outside the domain: `list == 1` (a pointer or 0); the index without sign extension (rows stay inside the work buffer by design) |
| enginelast.rs routes | 8 + 3 rewritten | 0 |

## Checks

After merging master (d7646ba): quick.sh passes on smallbits, charsheet,
spellmaker, engine_routes, frame, turns, engine, engine_modal, engine_cast
and engine_passing (vectors the same or cached). The three generators are
byte-identical under `LEAKCHECK=1`; the leak-checked run of smallbits,
charsheet, spellmaker and engine_routes has 0 failures; clippy is clean.
(The logbook mutant that first didn't apply - its text occurred twice -
was rewritten and is caught.)
