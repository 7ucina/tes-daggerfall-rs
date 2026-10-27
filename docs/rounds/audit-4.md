# Audit 4: coverage after the 30 rounds since audit-3, the finish line

Master at f6a83a6 (quests-5 merged). Measurement only: no port code
changed. The helpers round (UI/automap/XnGine helpers) was still in
flight and isn't in these numbers.

## Every generator traced again

`target/audit4/trace_all.sh` (not committed; regen_check's list through
`tools/trace_reach.py`, cases capped at 100, 5 at a time, 900 s each and
3600 s for automap, gameinit, turns, view and xnworld): **248
generators, all 248 finished** (audit-3: 241, five cut off at 900 s).
Union: **2674 routines ran under some differential test** (2573 at
audit-3).

## Numbers

`DAGGER_EXE=... python3 tools/coverage.py --classes [-v --why] --traces DIR`
(KB = 1000 bytes, as in audit-3)

| | audit-3 | audit-4 |
|---|---|---|
| game + libraries: tested | 2116 / 82.8% | 2291 / **85.0%** |
| game code (no libraries): tested | 91.6% | **93.9%** (2101 routines) |
| game code: exercised, not cited | 1.1% (93) | 0.1% (7) |
| game code: dead | 4.5% (139) | 4.5% (139) |
| game code: **left** (hooked, unported, ported-untested) | 2.5%, 122 routines, 14.4 KB | **0.9%, 57 routines, 5.4 KB** |
| libraries: tested | 31.5% | 32.6% (190) |
| XnGine: tested | 56.9% (275) | 57.0% (277) |
| XnGine: exercised | 40.9% (52) | 40.3% (45) |
| XnGine: left | 2.2% | 1.9% (31 routines, 1.5 KB) |

Split (with traces):

| | routines | KB | tested | exercised | modelled/stubbed | dead | left |
|---|---|---|---|---|---|---|---|
| game code | 2298 | 574 | 93.9% | 0.1% | 0.5% | 4.5% | 0.9% |
| libraries (C runtime, SOS) | 758 | 98.5 | 32.6% | 7.1% | 6.8% | - | 53.5% (40% never reached) |
| XnGine | 358 | 81 | 57.0% | 40.3% | 0.9% | - | 1.9% |

## What's left, routine by routine

Full list: `target/audit4/left.tsv` (game + XnGine, not libraries),
regenerable with the command above.

**Game code, 57 routines, 5.4 KB:**

- *exercised, need a citation* (7, 375 B): click.c+ 76A15, damage.c+
  2FE02, talk.c 15CF9/15E88/15EE8/16192/161FA (talkscreen::button,
  quests-3/4: the doc comments don't open with the addresses).
- *ported, no test names them* (7, 1.0 KB): inven.c 984E0, loadsave.c
  7A23E, monster.c 62CB6, qcom.c+ 2C4FA/2C9C2/2CAB0, support.c 7CD64.
- *hooked: reached by address in every test* (27, 2.7 KB): automap.c+
  290DD/292C5/295BE/29670/297BA (1.3 KB, the helpers round's); talk.c
  15BCA/15E1E/15E58/15EB8/161C1/16228 (ported in talkscreen.rs, cite)
  and 164CD; custom.c 53F1D/53F61/53FE9/54371/54393/543B5 (6×34);
  guilds.c 6FD5B/6FD7A/6FD9C (spellshop.rs, cite); init.c 4FF11
  (enginestart.rs, cite); loadsave.c+ 7CAEB; potions.c+ 90572;
  runspell.c 5B6AE; support.c 7D62B; archive.c+ 13438.
- *unported, no test reaches them* (11, 1.7 KB): int.c 99490, int.c+
  9960A, jmem.c 6A606 (abort), qcom.c+ 2BBBC (the debug window's kin),
  sound.c+ 69E3C (all extender/abort paths, startup.md); click.c+ 769C6
  (the menu's Talk button, wholeframe-18); spells.c 390AD; profile.c
  12640/12768 (unreached: confirm dead).

**XnGine, 31 routines left (1.5 KB)** besides the 45 exercised (32.7 KB,
of which the three unrolled runs 12F9E0/14501C/140A28 are 29.8 KB, ported
inline): hooked 12B2D3, 12B2EB, 12B49E, 12D887, 14395C, C9F08, CD367,
CE8D5, CE918, CE92C; ported-untested 13EC22, 14BD94, 14CAEA, 1553D8,
C02E9, C0307, C2088; none-reached 12B196, 15FC93, C0520, C32E6, CE758;
CDCB8 (linked), CE790 (unreached).

**Libraries, 758 routines:** 190 tested, 65 exercised, 25 modelled, 17
stubbed; 27 ported but uncited (4.8 KB, mostly printf/archive helpers),
11 hooked (2.5 KB), 158 reachable but never run (16.3 KB), 44 table-only,
5 pointed-at, 214 never reached (23 KB). hwlibs.md documented the
unreachable groups (scanf's float conversions, an SOS device the game
never configures, a song marker no song uses, checker-on paths).

## Engine defaults inventory

`ENGINE_DEFAULTS=FILE` over tests/turns.rs and all 24 engine_* tests
(`cargo test --release --no-fail-fast`): **25 binaries, all pass; 45
addresses** answered by default (46 at audit-3).

| Kind | Addresses |
|---|---|
| hardware / extender, by design on both sides | 12B47E, 13A52 (screenshot), 152B00, 152C40, 2B5EF (debug window), C7F00, CDD81, CE88D, CE8B2, CE8C4, A0040 (VGA clear), 7EF20 (DPMI) |
| the shut-down's remaining by-address calls | 12A230, 142764, 143700, 149EF8, 152BA8, C0580, 9DB11 (exit) |
| boxes and players shown only when input is fed | 3EC2A, 3F09F, 3EDF4, 7CA1F, 51DCF, 51B3E (the questionnaire's film) |
| creation's front-end steps | 3A3CE (the restart after a death), 3AF3F, 3F358, 425F2 |
| by design: sound off / four-argument calls | A2504 (VID's start sample), 7EC8F (uisupport2's test calls the four-argument form) |
| jmem's check | CE8D5 (XnGine's mark) |
| automap (the helpers round) | 12B2D3, 12B2EB, 26904, 290DD |
| **ported but not routed on this path (unowned)** | 3F181 (msgbox::put_up_record, from generate::frame), 4A748 (text::quest_message, from rumour::quest_rumour via qinit::load), 4BDB7 (qinit::load, from building::talk_body), 75A75 and 8DA1C (clickscreen::close / object::delete_children, from clickscreen::menu_action's route), 78566 (creature::create, from qinit::init_), A0ED9 (heap::mc_site, from turnmisc::heap_check) |
| **unported (unowned)** | CD308, CD31A (XnGine 18-byte helpers, from invwin's frame / textfield's end) |

Gone since audit-3: 6BA50, 7DDC9, 922F6 (audit3-followup), 86314,
68B1B, 9DA1C, 9DAEE, A29BA (hwlibs), 3B1D6 (kludge), 4F3F6 (sceneband).
New, from paths the new rounds' blocks reach: the seven ported-not-routed
above, CD308/CD31A, 290DD.

## Checks

- **LEAKCHECK=1 tools/test_all.sh:** 258 binaries, 0 failed (1124 s)
  (audit-3: 251, 1230 s).
- **faultcheck on all vectors:** 154 files with fault lines; 152 fail
  when a digest is perturbed (compared); sosdigi and xninit carry no
  digests, as at audit-3 (148/146).
- **Engine defaults run:** turns + 24 engine_* tests, 25 binaries pass.
