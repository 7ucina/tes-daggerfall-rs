# Whole turns part 11: the door block's town people; master's fall block

Goal (in order): (1) the door block's turn-0 difference; (2) a house
with a building record entered, walked in and left; (3) save then load.

## Result

- **Master's fall block (priority fix, 78c7ed0).** After wholeframe-10
  merged, master's fall block matched 38 of 39 turns: gen_turns stubs the
  video player C1500 (2FA97's death movie) on the original's side, and
  since the VID round the Engine plays C1500 for real under a feed (the
  fall block is fed). `Defaults` gains a `stubbed` list (answered 0
  before any route); tests/turns.rs puts C1500 in it for every block.
- **(1) done: the door block matches on all 32 turns** (ratchet 0 -> 32).
- **(2), (3): not done** (below).

## The door block

The earlier round read the trace's TICKS as decimal: the original's
click (13F4B, 7461D) is in turn 1, not turn 0. Turn 0 differed only in
the rand seed and [190504] (the creature list's first slot, holding the
camera): moving the camera 3D0h puts the town's people past their range,
and 3FCBD (the people kept about) has them step aside (401F1): a random
look (410D7), a spot about the camera (CE6E2, 4083A - whose creature
check 23DE0 writes the camera into the list's slot past the last). The
Engine answered all four by default; they now run their ports
(`guards::step_aside`, `dress`, `free_spot`, `ai::polar`), routed in
enginerare.rs. CE6E2 writes [ECX] (z, the cosine's product) then [EBX]
(x) and leaves EAX the sine's product's low dword.

Turn 1 then differed in the rand seed only: the people walk about
(3FDD2), still a default. Ported as `guards::wander` (with 40794
`walkable`), from the disassembly:

- Near the camera (distance under C0h, signed), no creatures about, the
  weapon sheathed, [19628E] clear, fewer than 3 walking ([1996EC],
  signed), the person not held (+19h bit 15) and the player's block +43h
  under 9: it stands facing the player (look 5, picture 18Fh moved by
  10), counted; 1.
- Else its look's low byte is kept to bit 7 and it walks: the step
  ((4Bh + 100 a retry) << 8) x [195AB0] / 1000 along its heading
  (CE6E2, into its locals at EBP-44h/-40h). Near a cell's middle (both
  |c & 3Fh - 20h| < 8) a roll (low byte not 0) asks whether the next cell
  along the heading is walkable (40794: 2021B, on the map, 404D9), else
  it is; a stuck person picks one of four headings ([17B64F]) and turns
  a quarter at a time (step 4B00h x ticks / 1000) - more than 9 turns
  put the heading back and give 0.
- The fractions in +2Bh (x's low byte, z's next) added, it moves by the
  step / 256 (signed, as the `sbb`/`sar` pair truncates), set to its
  cell's middle across its way (heading 0 or 400h: x, else z).
- Its look turns by ((heading + 80h) - C808D bearing) & 7FFh >> 8 (past
  4: +16h bit 6 and the side table [17B62F]), it stands on 14B45B's
  ground; nobody within 40h (406DC) ends it (1), else a quarter turn and
  another try (eight tries, the reach +100, the look turn undone).

## Tests

- **gen_guards: a fourth stream, 3FDD2 (`walk P D STEP`), 1600 cases,
  all exact** (1456 walk, 144 stuck). Its own seed after the existing three
  (their 2200 lines byte-identical). 40794 and 406DC run for real on
  the aimed town maps; people near a cell's middle (the roll and the look
  ahead) or anywhere; the stand-still terms at their edges. STEP is the
  original's locals' address (3EFFB4: EBP is STACK_TOP - 8 for a call
  with no stack arguments), passed to `wander` by the test.
- **turns: all 12 blocks, `[64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32]`.**

## Mutants

- `guards::wander` / `walkable` against guards: 46 mutants. The first
  sweep missed 7; five were gaps the stream then aimed at ([19628E] past
  0/1; a neighbour planted at 10h..ACh for 406DC's edge and the retry
  turn with a negative heading - `% 800h` vs `& 7FFh`; seeds whose first
  roll has the low byte 80h; four times the cases for the look turn's
  eighth boundary): all caught on re-run. **Not reachable (2):** 40794's
  map bounds `<` -> `<=` on x and on z. The look ahead runs only for a
  person within 8 of a cell's middle, and the steps ([17B657]: 0 or
  +-8Ch) never land a middle +-8 on a multiple of 40h (the map's edge is
  a multiple of 1000h); a negative heading's quarter reads before the
  table, not reached.
- Engine routes against turns (the door block): 401F1, 4083A, 3FDD2
  dropped (Some(0)/Some(1)), 410D7 dropped, CE6E2's x/z swapped: all
  caught. Missed: 3FDD2's distance argument pinned at 400h - no person
  in the turn blocks meets the stand-still terms (tests/guards.rs catches
  the distance terms). **Caught now** (audit-8):
  `engine_routes::audit8_a_near_person_stands_still` calls 3FDD2 with
  distance BFh under the stand-still terms; pinned at 400h or at C0h,
  the person walks instead and the test fails.
- The C1500 stub against turns: dropped, caught.

## Checks

- After merging master (638620a): quick.sh on guards (regenerated the
  same), turns and all 24 engine_* tests: ok.
- gen_guards byte-identical with LEAKCHECK=1; LEAKCHECK=1 test_all.sh on
  guards, turns, engine_routes: 0 failed.
- cargo clippy --release --all-targets: clean.

## Left

- (2) entering a building: the door the earlier round clicked belongs to
  a model outside any building (`building_record` 0, "nothing of
  value"); every kind-2Bh building of the town (23, 0) with +15 bit 0
  has a record (rec 1..Fh; e.g. rec 3 at 1BC3140/9EB341, the camera at
  1BC3000/9EB001). Next: an Engine-side scan (Engine::scene_at, a turn,
  13F4B over a grid) for a face of archive 4Ah whose `building_record`
  isn't 0, within reach; then the click, keep::mark_place/front_door
  and the interior's load (87281) on both sides.
- (3) save then load: not attempted.
