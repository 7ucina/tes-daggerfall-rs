# Audit: coverage, the Engine's stand-ins, leak and fault checks (2026-10-26)

Measured on master aa3f716 (after defaults part 3). No porting in this
round; the numbers are for planning (docs/STATUS.md).

## Coverage by class (`tools/coverage.py --classes`)

`DAGGER_EXE=... python3 tools/coverage.py --classes [-v]` puts every
routine of re/decomp/functions.tsv (Ghidra's 3414 functions) in one class
(`-v` lists them one per line: address, size, class, module):

| class | meaning |
|---|---|
| tested | ported, and reached from a routine a generator names (a hex literal or a docstring mention in harness/*.py) through calls between ported routines - the generator runs the original there and the port is compared |
| ported | ported (a `/// ADDR:` doc comment in src/, or listed in src/*_ported.txt) but not reached that way |
| hooked | not ported, but src/ or a generator names it: an answer arm, a hook, a stub |
| none-reached | named nowhere, and the original reaches it from main 10010 through direct calls or address-taken immediates |
| none-unreached | named nowhere and not reached that way (dead code, or reached only through tables the scan doesn't follow) |

The call graph is static: direct `call`/`jmp` targets plus any immediate
operand that is a function start (callbacks, handlers put in tables),
plus the dispatch tables in src/*_ported.txt (each entry linked to the
others). Indirect calls through registers or patched code (XnGine's span
drawers, `call [esi+3Ch]`) aren't followed, so "tested" is a lower
bound, particularly for XnGine.

| part | routines | tested | ported, untested | hooked | none, reached | none, unreached |
|---|---|---|---|---|---|---|
| game (below C0000h): 3056 routines, 673,012 bytes | routines | 1697 (55.5%) | 120 (3.9%) | 250 (8.2%) | 364 (11.9%) | 625 (20.5%) |
| | bytes | 467,565 (69.5%) | 15,647 (2.3%) | 51,905 (7.7%) | 58,077 (8.6%) | 79,818 (11.9%) |
| XnGine (C0000h on): 358 routines, 81,132 bytes | routines | 175 (48.9%) | 78 (21.8%) | 58 (16.2%) | 17 (4.7%) | 30 (8.4%) |
| | bytes | 29,593 (36.5%) | 11,819 (14.6%) | 35,689 (44.0%) | 892 (1.1%) | 3,139 (3.9%) |

Known misreads:
- XnGine's "hooked" bytes are mostly three unrolled runs Ghidra counts as
  functions: 12F9E0 (13,462 bytes, the water's run), 14501C (10,241) and
  140A28 (6,145, poly.rs's per-vertex clear). They are ported inline
  (water.rs, poly.rs name them as constants), not stood in for. Without
  them XnGine's hooked share is about 6K bytes.
- Routines ported under an address other than Ghidra's start (136AD8 vs
  136AF0, cited inside a routine) don't count as ported.
- Some routines ported since a doc comment convention changed (e.g.
  CD53C, `damage::hurt_overlay`) read as hooked.

By module, the largest unported shares (bytes hooked + none-reached):
xxdef.c (the C runtime and HMI SOS library, 20.1K), xerftrc.c (7.8K),
automap.c (6.9K), travel.c (6.7K), generate.c (4.4K), pflc.c (FLC
player, 4.3K), intro.c (3.8K), click.c (3.4K), custom.c (3.4K),
support.c (3.3K), question.c (3.3K, all unported), potions.c (3.0K).
`-v` lists every routine.

## The Engine's stand-ins (ENGINE_DEFAULTS)

turns.rs plus all 18 engine_* test binaries with
`ENGINE_DEFAULTS=FILE cargo test --release --no-fail-fast`: all passed;
**54 addresses** logged (was 76 at wholeframe-5, 59-74 in the later
rounds' counts). The log is written before `Defaults::answer`'s second
match, so a few logged addresses are in fact answered there:
25BDD (encounter.rs, routed), 234EB (collide::walk_move with the
flat-floor fallback), C2D81 (location lookup), and the message routines
3F09F/3EC2A/7CA1F kept as text without a front-end feed. Real stand-ins:
about 48.

| group | addresses |
|---|---|
| every turn (51-55 tests) | 26476, 3FC4B, 3FCBD, 4259C, 44E89, 4BAE2, 4F3F6, 5DA1D, 685EC, 6A54B, 7EED8, 8F31F, 92903, 152D00, 3A3CE, 6A319 |
| hardware/driver, stubbed on both sides (defaults-3) | 13A52, 2B5EF, C7F00, CDC99, CDD81, CE88D, CE8B2, CE8C4, 12B47E, 152B00, 152C40 |
| rarely reached | 28940, 2C406, 31843, 3C6F1, 40C87, 4BC43, 4D195, 5A91A, 614FB, 68F5E, 6ABA8, 78C79, 7EE38, 82609, 95D2C, 96F95, 99922, 9D986, A0040, CE6D4, CE70D, 12B3ED |

defaults-4 (running) has 4BC43, 4F3F6, 95D2C, 5A91A, 6ABA8, 3A3CE,
7CA1F, 152D00, 12B3ED, 7EE38, 9D986, 78C79, 3C6F1 and 28940 in scope.

## Leak and fault checks

- `LEAKCHECK=1 tools/test_all.sh`: 205 binaries, 0 failed (1116 s).
- `tools/faultcheck.py` (all): 120 vector files with fault lines; 114
  fail with perturbed digests (compared), none pass. No digest tokens on
  the fault lines of ambient, fog, sosdigi, typing, weapon and xninit -
  unchecked by this tool.
- Nothing fixed; the tree was clean after the runs (faultcheck put every
  vector back).
