# Audit 5: master after the final rounds, against the definition of done

Master at 4e59860 (final rounds 1 to 9 merged). Measurement only: no
port code changed. Everything below was rerun on this tree.

## Every generator traced, at full case count

`target/audit5/trace_all.sh` (not committed): regen_check's list
through `tools/trace_reach.py` at each generator's full case count (no
100-case cap, unlike audit-4), 5 at a time, 2400 s each. **254
generators, all finished** (none cut off; palstep and qcom traced again
after final round 9). Union: **2773 routines run** under some
differential test (2674 at audit-4).

## Numbers

`DAGGER_EXE=... python3 tools/coverage.py --classes -v --why --traces DIR`

| | routines | KB | tested | modelled | stubbed | dead | unreachable | left |
|---|---|---|---|---|---|---|---|---|
| game code | 2298 | 574.5 | **94.7%** (2144) | 0.1% | 0.5% | 4.6% | 0.1% (A2B64, A2D9E) | **0** |
| libraries | 758 | 98.5 | 39.7% (255) | 3.0% | 15.1% | 9.8% | 32.4% (312) | **0** |
| XnGine | 358 | 81.1 | **98.2%** (331) | - | 1.7% | 0.1% | - | **0** |

coverage.py's `ported`, `exercised`, `hooked` and every `none-*` class
are empty everywhere (audit-4: 57 game routines, 5.4 KB, and 31 XnGine
routines left; 53.5% of the libraries unaccounted).

## The notes, checked

- **Dead (216):** `tools/rawrefs.py` over every dead note (game and
  `--lib`): every one has no reference, or references only from dead
  routines, except 16 checked by hand: profile.c 12640/12768 (the raw
  hits are instruction bytes; `tools/fixrefs.py`: no fixup targets
  either) and note.c's 14 handlers in the table 185148, whose only
  references (4D496, 4D88C..4D8E6) lie inside the dead 4D402. No dead
  routine runs in any trace.
- **Unreachable (314):** `tools/libguards.py` over the fresh traces finds
  all 312 library notes still unreachable; A2B64/A2D9E (xxdef.c, outside
  libguards' library filter) are referenced only from [18929C]'s default
  and 6A648 inside the stubbed break handler 6A606, and run in no trace.
  No unreachable routine runs in any trace.
- **Guards resting on more than the code** (tools/lib_guards.tsv):
  - A80F1, the sysex arm (A6CB3): `harness/probe_sysex.py` played only
    gen_audioseq's 24 FM songs. MIDI.BSA holds 131 songs, about 60 of
    them FM variants (02FM..29FM, D2FM..D10FM, FM_DNGN2/4/5, FMOVER_C,
    FMSNEAK2, FDNGN10/11, FEERIE, FRUINS...) and the General MIDI set a
    GM device would play. The song-jump guard failed exactly this way
    (final-7b). **Open.**
  - the x87 emulator (no FPU), DPMI 0202h/0203h failing, SOS device
    A005h (another HMISET.CFG): environment assumptions (an FPU, DOS/4GW,
    the shipped OPL set-up), recorded as such.
- **Random sample of 30 dead/unreachable/stubbed notes**
  (target/audit5/sample30.txt): the dead and unreachable ones pass the
  checks above; MEMCHECK's guard read in the code (B7455: getenv at
  B7464, `or byte [ebx], 1` at B746F, the string at 17828C "MEMCHECK");
  the stubbed ones' parents are stubbed in their generators
  (gen_soundinit's BYADDR list, gen_turns' STUBS).
- **Stubbed notes whose test field doesn't stub them:** 14 of 127 name a
  test whose generator mentions neither the routine nor a routine their
  evidence cites: main's extender prefix (C0520, 99490, 9960A, 69E3C,
  6A606 - scene.py starts after it, evidence holds), the heap's
  non-DOS/4G arms (B3355, B836B, gen_text), and soundinit's A3440,
  B7273, A3327, A2EAC, AC418, AC450 (their parent A277F is stubbed in
  gen_audiosfx/gen_crime, not gen_soundinit: the citation names the
  wrong test).
- **Stubbed routines the original runs:** 40 stubbed notes appear in
  some trace: SOS's driver systems, DPMI locks, the PIT/PIC set-up and
  the driver loading under the audio generators, the joystick's centre,
  the heap's non-DOS/4G arms under gen_text. All run as the
  generators' set-up, never compared; the port stands in for them by
  address (the HMIDRV debt). Consistent with their notes.
- **"Tested" that no trace shows running:** 23 routines (4.0 KB) are
  tested by coverage.py's static rule (ported, reached from a
  generator-named routine through ported calls) but appear in no trace.
  6 are run by their generators only conditionally (`record ... unless`,
  which trace_reach counts as a stub): 39C09, 411BF, 561D8, 567CA,
  5A9F8, 8FC79. The other 17 **run under no differential test**:
  - stubbed in every generator that names them: 24AB1, 50069, 6B0ED,
    824C1, 8C4E4, A2504 (the known stand-in), CDD81 (noted stubbed),
    12B136 (the mouse), 15C260;
  - named by no generator: 48D21, 4BA70, 5A337, 5A375, A7416, 15FCA7,
    15FDAA, 15FE6F (VESA).

## Engine defaults inventory

`ENGINE_DEFAULTS=FILE` over tests/turns.rs and all 24 engine_* tests:
**25 binaries pass; 31 addresses** (audit-4: 45).

| Kind | Addresses |
|---|---|
| hardware / extender, noted stubbed | 12B47E, 13A52, 152B00, 152C40, 2B5EF, 7EF20, C7F00, CE8B2, CE8C4 |
| hardware, ported and stubbed by gen_turns too | A0040, CDD81, CE88D |
| the shut-down's by-address calls, noted stubbed | 12A230, 142764, 143700, 149EF8, 152BA8, C0580, 9DB11 |
| shown only when input is fed | 26904, 3EC2A, 3EDF4, 3F09F, 51B3E, 51DCF, 7CA1F |
| creation's front-end steps (fed in block 20) | 3A3CE, 3F358, 425F2 |
| by design: the four-argument form | 7EC8F |
| **ported, not routed (unowned)** | **CE8D5** (xninit::vectors_check, final 5; jmem::check still answers it by address, from passing::checked in save_and_load and the_wrappers_pass_on) |

## The playable path, whole turns

tests/turns.rs: **1053 turns in 21 blocks** all match (MATCHING
`[64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32, 48, 24, 56, 83, 116,
16, 17, 60, 50]`).

| Part | Block |
|---|---|
| intro (main menu 3A3CE; the films' player stubbed on both sides) | 19, 20 |
| character creation, a new game | 20 |
| walking | 0-5, 11, 12, 14 |
| fighting | 8, 10 (and the fall to the death, 9) |
| trading | 16 |
| resting | 6 |
| save / load | 13, 19 |
| talking | 15 only clicks the quest-giver; **no block opens the conversation screen** (talk.c's topics) |
| travel | **no block uses the travel map** (fast travel) |

Both paths run on ports in the Engine tests (engine_talk, engine_travel:
no default beyond the set-up's 3A3CE), but without whole-turn parity.

## Checks

- **LEAKCHECK=1 tools/test_all.sh:** 263 binaries, 0 failed (1579 s, on 06839e8); after final 9's merge, palstep, qcom, engine_routes and turns again: 0 failed. faultcheck on palstep (no fault lines) and qcom: compared.
- **faultcheck:** 156 files with fault lines; 154 fail when a digest is
  perturbed (compared); sosdigi and xninit carry no digests, as before.
- **cargo clippy --release --all-targets:** exit 0, no warnings (the
  crate and view/).

## Mutation survivors

The final rounds' survivors are all caught or equivalent (final-2,
final-4, final-5-6, final-7b, final-8, final-8d, final-9). Older rounds
left survivors documented as **not reached by the data**, which is
neither equivalent nor unreachable, and some files never swept:

- not reached: audio-5.md:101 (samples.rs: past 255 slots, exactly
  60000h held, 40000h left); defaults-3.md:119 (hmiset.rs compare
  bounds, 4) and :127 (soundinit.rs: init's error results, 1198A's short
  read, the masked flags, archive::close and the banks' marks);
  defaults-7.md:46, :54 (wrap widths); engine3d-3.md:60, :71, :73 and
  engine3d-4.md:79 / scenes.md:54 (view.rs: record 3E6h's model,
  262h/20h, climate variants, op 9's clear); automap-2.md:69, :81;
  collision-2.md:77, :132; movement.md:41 (climbing's slip rolls);
  screens-2.md:70 (an idiv quotient of 7FFFh); routing-5.md:69 (8);
  wholeframe-12.md:63; video.md:81; libs.md:188; audio-4.md:91;
  engine3d-2.md:107; pictures.md:99; renderer-5.md:86;
  services.md:47/65 (engineservices 6FDBE's route);
- not swept: sos.rs's sample_done/sample_stop and engineaudio.rs
  (defaults-3.md:131), enginequest.rs's routes (quests-2.md:75), the
  routing in frame.rs and engine.rs (screens-11.md:102), enginedraw.rs's
  picture copies and font (wholeframe.md:154), the startup routes
  (startup.md:92), defaults-1/-7's routes, wholeframe-12.md:70.

pflc.rs's >100h-frame trim (screens-13.md:67) is unreachable by the
data (no movie has over 100h frames) and stays documented.

## Remaining

1. Route CE8D5 from jmem::check (the last unowned default).
2. Two turns blocks: a conversation through the talk screen, and a
   journey on the travel map.
3. The 17 statically-tested routines no generator runs (list above): a
   generator case that runs the original there, or a stubbed note.
4. A80F1's guard: probe every song the game can play (all FM songs, and
   the GM set or a guard on the device), or port A6CB3.
5. The survivors above: re-sweep each file, aim cases or prove each
   equivalent/unreachable; sweep the unswept routing files.
6. Small: fix the test field of soundinit's six A277F-chain notes.
