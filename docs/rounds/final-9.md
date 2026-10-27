# Round: final 9 (the last gaps)

The leftovers of the helpers round (docs/rounds/helpers.md): qhelp.rs's
surviving mutants, qcom.rs's unchecked routes and the routines that
round listed as left.

## qcom.rs's routes for types 9, 11h and 57h

The helpers round's route mutants didn't build (`?` on `()`). Rewritten
as arms that do nothing (`0x9 => {}`, with the `@@` separator for the
`=>` in the code): 3 mutants, 3 caught (tests/qcom.rs).

## qhelp.rs's survivors

gen_qcom's aimed2 ties were the seed's first roll, but the interpreter
draws before the helpers do, so the compared roll was seldom the chance.
Now a tie case is run twice: a probe run reads the roll at the compare
(EAX at 2961E in 295BE, EDX at 29711 in 29670, logged by code hooks that
let the routine go on) and the case is run again with the chance (+38h
word, +3Ah dword) set to it. 46h's no-carrier share went from 15% to
30%. The first 1800 lines of qcom.txt are unchanged; 8 of aimed2's 300
changed.

Mutation check (src/qhelp.rs against tests/qcom.rs, target/f9/qhelp.txt):
8 mutants, 6 caught:

- caught: 295BE's and 29670's `roll >` as `>=` (the ties), 297BA's
  twin-equals-fill test dropped, its final compare `p != carried` as
  `p != carried && p != 0` and as `p == 0`, its slot test `== -1` as
  `== 0`.
- equivalent: `p != carried` as `p != [195AA0] && carried != 0`: with no
  carrier (0) the walk up the parents stops only at 0, so `p` is 0 and
  equal to it either way.
- equivalent: the first check without its `p == FILL` term: the item's
  +33h is read before that term (2980A, a kept quirk), and at the fill
  (96969696h) that read faults on both sides, so the term is never
  reached with a value read (the helpers round reached the same verdict).

## The routines helpers.md listed as left

`coverage.py --classes` on master (06839e8) showed most of that list
already tested or noted by the later rounds (8C2D7 is
`textfield::editor`, routed in enginelast.rs; 7F671, 7F87E, 7ED48 inline
in setups.rs, effect.rs, hud.rs; 75B3F `screenbits::click_75b3f`; 80446
in shutdown.rs; the XnGine names cited). What was open:

| Routine | Class before | Now |
|---|---|---|
| 4FF11 (init.c, 29 B) | hooked | tested: `enginedraw::palette_step` |
| C2D62, 136A98, 149F98 (XnGine) | none-reached | stubbed (12A230) |
| A2D9E, A2B64 (xxdef.c, 840 B) | none-reached | unreachable |

- **4FF11**, main's palette step, only calls 4FF2E (the game's palette to
  the DAC, [1940D7] bit 0). Both are now functions, `palette_step` and
  `palette_back` in enginedraw.rs (the Engine's 4FF2E answer runs
  `palette_back`; enginestart.rs answers 4FF11 as 4FF2E). New
  generator `harness/gen_palstep.py` (300 cases, 12D851 logged) and
  `tests/palstep.rs`.
- **C2D62, 136A98, 149F98**: XnGine's world table freed, the renderer's
  two buffers freed, the exception vector it took given back. A byte
  scan for E8/E9 calls (target/f9/calls.py) finds one call each, all
  inside XnGine's shut-down 12A230 (12A23B, 12A231, 12A240), which is
  stubbed (tests/shutdown.rs), as its note says; fixrefs.py finds no
  fixup for any of them. Noted stubbed with 12A230, like C32E6.
- **A2D9E, A2B64**: the memory checker's crash report (xxdef.c) and the
  counts it prints. A2D9E's calls: 6A648 in the break handler 6A606, and
  through [18929C], whose initial value it is (its one fixup, at
  18929Ch); main replaces it with 6A606 at 1005C. A2B64's one call is in
  A2D9E (A2E54). lib_guards.tsv already cuts 18929C and 6A648 (abnormal
  termination), so they are noted unreachable with that evidence.

## Checks

- `coverage.py --classes` after the round: no routine hooked, ported,
  exercised or none-* in the game, the libraries or XnGine. Game and
  libraries 2399 tested, 26 modelled, 103 stubbed, 214 dead, 314
  unreachable; XnGine 331 tested, 25 stubbed, 2 dead.
- Mutation: the routes 3 of 3; `palette_back`/`palette_step` 5 of 5
  (tests/palstep.rs); qhelp.rs 6 of 8, 2 equivalent (above).
- Master merged (already up to date, 06839e8). quick.sh passed on qcom,
  palstep, turns, creation, intro and all 24 engine_* tests;
  `TESTS="qcom palstep" LEAKCHECK=1 tools/test_all.sh` 2 binaries, 0
  failed; gen_qcom and gen_palstep byte-identical with LEAKCHECK=1;
  `cargo clippy --release --all-targets` exit 0, no warnings.
