# defaults-7: defaults-4's leftovers

Scope: the routines defaults-4 left unstarted (4BC43/2B26B, 6ABA8, 5A91A,
95D2C, 3A3CE, 3C6F1/3C610/3D412, 28940) and the frame.rs
spellmaker/court/quest-start mutant survivors.

## Done

- **Routed (already ported and tested, the Engine still defaulted them):**
  4BC43 (quests::broadcast; 2B26B is its `deliver`), 5A91A
  (spellbook::cast_listed), 95D2C (invwin::left_list, now pub) and 934F6
  (invwin::cell). `engine_routes::defaults7_routines_run` checks each.
- **6ABA8 + 6AD60, the logbook's entries gathered** (`logbook::gather`,
  new): the player's 32 quest slots ([1959B0] + 47h), an ended quest's
  slot and ten message words cleared (memset A0040), a running one's
  messages expanded from its QRC (4A748 = text::quest_message, width 0,
  [195D94]/[190BE4] noted) and copied as entries; the copy page
  ([1A3FA4] and copyfile.dat on the hard disk, 6CE7E) loads the file's
  strings instead. `harness/gen_gather.py` / `tests/gather.rs`: 600 cases
  (298 ok, 150 exit, 140 fault, 12 bound), all exact. The quest symbols
  2CE9E and the keeper 342E3 are recorded stubs on both sides.
  Note for generators running quest messages: TEXT.RSC must be open in
  [195D78] - a message's `%oth` reads it through 4A6B5; with it unopened
  the original read the wrong file and the sides parted (a case that
  looked like a heap divergence in 3D412).
- **3C6F1 + 3C610, what a journey would leave behind** (`src/leftbehind.rs`,
  new): 8E3F7 over the world's objects with 3C610 noting codes (75h once
  for a block byte >= 80h with a word at +1Dh; byte + 64h for one under
  64h with flag 8000h at +15h), then each code's TEXT.RSC record (3D412,
  width 136h) appended with a line break. `gen_leftbehind.py` /
  `tests/leftbehind.rs`: 600 cases, all exact, some with the work buffer
  at the top of memory (faults).
- Both new routes run in the Engine (6ABA8 through `GatherHooks` with
  disk::load_file, 3C6F1); `engine_routes::defaults7_gather_and_left_behind`.
- DGROUP digests in both generators leave out the C runtime's start-up
  stack 1B53D8..1B5520 (residue the sides leave differently, as turns.rs).

## Mutants

- `leftbehind.rs`: 23 mutants, 20 caught, 3 missed:
  - `rec != 0x9797_9797` dropped: equivalent (3D412 never returns the
    freed pattern).
  - the first strcat's line 20Dh -> 20Eh: equivalent (the malloc
    checker's line is overwritten by the line-break strcat's 20Fh before
    anything reads it).
  - width 136h -> 135h: not reached (no notice record wraps at 135h vs
    136h with the test's font).
- `logbook.rs` gather: 27 mutants, 24 caught, 3 missed:
  - the message word read unsigned: equivalent (file_record takes the id
    as a sign-extended word either way).
  - the second NUL after the copy page's strings: equivalent here (the
    88B8h memset already zeroed it; it differs only when the file fills
    the buffer).
  - width 0 -> 1: not reached (no gathered QRC message wraps differently
    at width 1).
- Engine routes: covered by `engine_routes` (defaults7_*); not swept.

## Checks

quick.sh (after merging master): gather, leftbehind, turns and all 17
engine_* tests ok, vectors byte-identical. Both generators byte-identical
under LEAKCHECK=1; `TESTS="gather leftbehind engine_routes" LEAKCHECK=1
tools/test_all.sh`: 0 failed. Clippy clean.

## Inventory

Before (this branch's start, turns.rs + every engine_* test): 47
addresses. Gone through this round: 4BC43, 5A91A, 95D2C, 6ABA8, 3C6F1
(934F6 routed too; not in the list).

## Not done

- **3A3CE** (the intro / new-game screens) belongs to the video/intro
  round; **28940** (automap files pruned) to the automap round; left to
  them.
- **frame.rs spellmaker/court/quest-start survivors:** not closed. Found:
  the modes block's early faults are the player's and the creatures'
  equipment slots (block + 16Fh, 27 dwords) left as the pool's words -
  67C04 (67C62), 2F9EE (2FA1D) and the hit 2D62F (2D7ED, the struck
  creature's slots) follow them as objects. Zeroing them in
  `modes_writes` (player) and at its call site (each creature) removed
  every one of those faults in a FRAME_MODES_ONLY run, and 37014's own
  hooks (3F181, 3F358, 3F09F, 37740) are then reached - but still no
  click lands on 7D24F/39C09/12B49E/7D62B. The change is not committed:
  it changes frame.txt's modes block and needs the frame/frame2/mainloop
  regeneration and a re-sweep. Remaining modes faults are 12DB6D (font
  select with an unloaded font: maker, pending, popup, ticker cases).
