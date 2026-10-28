# Whole turns part 13: save then load

## Done

- **Why the save block hung (wholeframe-12's turn 3).** Two things:
  - gen_turns fed only the message box's frames (`BOX_CODE`); the save
    screen 7B222 shows its own frames (CDD81 from its loop), so its loop
    never got input. `SAVE_CODE` (7B222..7B9A0) is fed now too, as the
    Engine's route of 7B222 does (`Screens`' CDD81 `present`).
  - The name box's typing (8C5C9 -> 8C462 -> 1427A8) read no key, so
    the box never closed: XnGine's scan table is 80h bytes (its handler
    142840 keeps a code's bit 7 for the release), but gen_turns's
    `apply` and the Engine's `apply_input` wrote C8h bytes, zeroing
    every turn the shift bits [142388], the key tables' pointer
    [142393] and the first 4Ah bytes of the unshifted table at 142397
    behind it. 1427A8 then looked the key up from address 0. Both now
    write 80h bytes; the first 13 blocks' vectors regenerate
    byte-identical.
- **7B222 routed in the Engine** (under a feed: its loop waits for a
  key or a click): `savescreen::run` with `Screens` as its hooks - the
  frames fed, the mouse read, its pictures loaded, its files opened,
  read and closed on the DOS model (`clib`), 7A638 / 7A983 as
  `save::save_game` / `save::load_game`. It is reached from the quick
  save (input.c, control+B: 7B222(1)) and the options screen's save and
  load buttons (43783: 7B222(0)).
- **The debug checker 6A319** (`src/checker.rs`). With the debug switch
  [187CAD] set (the town's scene has it set) the saves' progress marks
  (6A654) run it, and its id check (6A1FD over the world: each id put
  aside and searched for again, 8E925) leaves [1A9B18] behind. The
  Engine had answered 6A319 by its marker alone. Ported whole: the
  marker [18DBFC], the heap check A29BA (by address), XnGine's check
  CE8D5 (by address, with [18DC24] set), the world's ids (6A1FD), the
  quest maps' kind-0Eh records' maps (6A28A, with 309E8 as
  `checker::section`) and the memory blocks' list [195E1C] (signature,
  links, sizes, bounds; each failure printf A148C of a tag and the
  fatal box 50069). Routed in `Defaults::answer`.
- **turns block 14** (24 turns, town 23, 0, fed, the `character`
  pokes): control+B in turn 0 (the save screen, Enter acting on slot 0,
  the name box taken by Enter, 7A638), escape in turn 4 (the options
  screen), its load button (160, 52) clicked in turn 7 (43783, Enter
  loading slot 0, 7A983), then waiting. All 24 match on screen and
  DGROUP.
- **gen_checker / tests/checker**: 1500 cases of 6A319 (random object
  forests with repeated ids and partners, kind-0Eh records below and
  above their objects and one past their count, memory block lists with
  broken signatures, links, sizes and bounds; the switch and XnGine's
  flag on or off; A29BA answering 0 or 1); all exact.

## Ratchet

`MATCHING = [64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32, 48, 24]`.

  The first sweep's gaps were real: the box ending the game (50069
  exits) didn't stop the port's checks - `checker.rs` read only
  `stopped()`, not the exit code; it reads both now - and no case had a
  record one past its count, a negative section offset or a region
  ending exactly at a block. The generator now aims at each.

## Mutants

- `src/checker.rs`: 37 mutants, then the 5 missed re-run on the aimed
  vectors (plus one on `ended`): all caught but one, equivalent - 309E8's
  index read as a signed word (it is always 4).
- Engine routes (`src/engine.rs`, test `turns`): 7B222's route, its
  hooks' open, read, close, save, load and picture load, the checker's
  route, and the scan table's write: all caught. The first sweep's
  `=>` mutants didn't build (mutate.py splits on `=>`; re-run with `@@`).
  Missed: the key-change loop of `apply_input` widened back to C8h
  bytes - only a turn with no key pressed after one held keeps
  [142307]; no vector shows it. fin2-c: caught by
  `engine_routes::fin2c_a_held_key_stays_the_last_key` (F12 held over
  two turns stays [142307]).
- The house block's routes (`src/enginelast.rs`): 873DE caught by the
  turns; 824C1 and 3D01C weren't (the house block never climbs or counts
  a skill visibly). `engine_routes::house_routes_run` now checks both by
  their effects: all 4 caught.

## Left

- **The shop block:** not attempted.
- Other generators that write the scan table C8h bytes wide
  (gen_xnpick, gen_equipmisc, gen_viewparts) weren't changed.
