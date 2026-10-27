# Final round 1: citations

STATUS final round 1 (no new ports): credit what the original already runs
under a comparing test but no citation counted. The evidence for each is
audit-4's stub-aware traces (`target/audit4/traces`, copied to
`target/f1/traces`; not committed). Generators changed in this round were
traced again with `tools/trace_reach.py`.

## Numbers

`coverage.py --classes -v --why --traces target/f1/traces` (KB = 1000
bytes; game code = below C0000h without the libraries)

| | audit-4 | final-1 |
|---|---|---|
| game code: tested | 93.9% (2101) | **94.3%** (2124) |
| game code: exercised / ported-untested | 0.1% (7) / 0.2% (7) | **0 / 0** |
| game code: hooked | 0.5% (27) | 0.4% (18) |
| game + libraries: tested | 85.0% | 85.2% |
| XnGine: tested | 57.0% (277) | **98.0%** (326) |
| XnGine: exercised / ported-untested | 40.3% (45) / 0.8% (7) | 0.1% (3) / 0 |

## Notes in tools/coverage_notes.tsv (57, section "final round 1")

Each is an `inline` note: the port function that does the routine's
work and a test whose generator runs the routine for real
(`target/f1/checknotes.py` checked every pair against the TEST's trace).

- XnGine's three unrolled runs (29.8 KB): 12F9E0 in `water::run` (water),
  140A28 in `poly::polygons` (poly), 14501C in `screen::transparent`
  (screen). Each is cut short by a `ret` patched in at the count's
  offset; the ports loop over the count (water and poly patch the same
  byte and put it back; screen refuses a width past the run instead).
- the rest of XnGine's exercised routines: the terrain's four triangle
  drawers 13ED23/13EDCD/13EE77/13EF27 (`terrain::polygon`), the plane
  crossings 158978/158A04/158A90 (`poly::intersect`), the creature box
  14B1E0 and the product's shift 15D1B7 (modeltest), the pointer
  wrappers 137486/1374FC (`automap::draw`) and 1376C8 (`sky::project`),
  the empty 14D300 (`render::draw` skips it), the DAC entry 12D94E
  (`enginedraw::fade`: only the last palette sent stays), the line
  153204 (`xnline::line_to`, travelmap), the movie's helpers C0D28,
  C1B9A, 153718 (vid), XnGine's DOS close C0CCC, tick seed C0100 and
  world table C31AE (xninit), and one-liners inside their callers'
  ports (C010F, C2068, C2D81, C3DA8, C3E69, C7F07, CAE07, CAE0E, CD20E,
  CDD49, CE3FD, CE4C4, CE4E0, CE77F, CE87B, 15830C). CD308/CD31A are the
  retrace waits (IN 3DAh): nothing in memory changes, so the turns test
  checks all of their effect.
- ported but untested (named by no generator, reached by a tested port):
  984E0 (invwin), 7A23E (saveload), 2C4FA/2C9C2/2CAB0 (qcom), 13EC22
  (terrain), 14BD94/14CAEA (modeltest), 1553D8 (flatpoly), C02E9/C0307/
  C2088 (viewobj).
- game code: 2FE02 (30F39's visitor, turns) and 76A15 (click.c's wrapper
  of 75B3F, turns).

## Made to run under their generators

- talk.c's handlers 15CF9/15BCA/15E1E/15E58/15E88/15EB8/15EE8/16192/
  161C1/161FA/16228: `talkscreen::button`'s doc now opens with them.
  gen_talkscreen ran them all for real already, but in 700 random cases
  15E1E and 15EB8 never got clicked; 30 cases at the end (their own
  stream) now click each of talk.c's own buttons for sure. Traced: all
  13 run.
- guilds.c's help buttons 6FD5B/6FD7A/6FD9C: gen_spellshop no longer
  stubs them (they run 6FD03, its 3F09F logged); the port's frame runs
  them through the new `spellshop::help_button` (engineservices's arm
  too) instead of the test's `H` hook. Traced: all three run.
- monster.c 62CB6, a twin of 62C15 (the same code but for its jumps;
  neither has a caller): gen_ai's `any` op alternates the two. The
  vector is byte-identical (the line names the op, not the address), so
  `ai::any_spell` matches both. Traced: 62CB6 runs.
- support.c 7CD64 (nothing calls it): every fifth gen_panel case shows
  its text through it (`show:TEXT`), the test through `panel::show`.
  Traced: 7CD64 runs.

## Not done

- init.c 4FF11 (main's palette step, 29 bytes): only scene's harness
  could run it, and it stubs it (4FF2E waits on the retrace there);
  changing the whole-main scene run is left to the whole-turn round.
- C2D62, 136A98, 149F98 (104 bytes): run only on click's exit path
  through the shut-down 12A230, which is round 6's (extender and abort
  paths).
- the libraries' exercised routines are round 7's.

## Checks

quick.sh ai panel talkscreen spellshop: ok (ai's vector unchanged; the
other three regenerated). With LEAKCHECK=1 (FULL=1, uncached) all four
generators are byte-identical to their vectors, and `TESTS="ai panel
talkscreen spellshop" LEAKCHECK=1 tools/test_all.sh` passes. `cargo
clippy --release --all-targets`: no warnings. The spellshop trace
(900 cases) hit its 1800 s cap after 6FD5B, 6FD7A and 6FD9C had all run.
