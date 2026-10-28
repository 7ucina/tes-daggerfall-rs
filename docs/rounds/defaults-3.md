# Defaults round 3: sound start-up and the hardware group

Goal: the Engine's sound set up as the original does (HMISET.CFG, sosez's
init and the drivers, the timer slots), 68B1B and 85CFC, the digital
driver if feasible, and a decision for each routine of the hardware
group (stubbed on both sides, or to port).

## Ported bit-exact

- **src/hmiset.rs**: sosez.c's HMISET.CFG reader 1149A over HMI's
  profile.c: 11A6B (the file into a buffer of its size + 400h), 11D1B (a
  section, found wherever a '[' stands), 126B4 = 11E36 (a key) + 11F93
  (its value; "?x" in hex by 12D3B's weight table, else atoi), 11C24 (the
  buffer freed; written back first with +1's bit 80h). Kept: the value's
  copy into a 32-byte local with no bound and 12D3B with no digits (a 4G
  loop) - the port stops before both (`bound_stop`) and the generator
  stops the original at the same instruction (1204E/12057, 12D3B).
  - **gen_hmiset / tests/hmiset.rs: 900 cases, all exact** (DGROUP, the
    profile's fields and path, the buffer's bytes): 600 files drawn from
    the real HMISET.CFG and its near misses (case, prefixes, missing '=',
    CR-less and LF-only lines, ',' lists, odd hex, long tokens, values
    running into the buffer's slack, missing files), then 300 aimed: files
    cut a byte or two from a '[', ']', '=' or key, LF-only lines with
    empty values, hex digits past 7Fh. The profile and both structs start
    as a pattern of the case number, not zeros.
- **src/soundinit.rs**: sound.c's start-up 68A1D (1149A, 11016, the
  master volume, MIDI.BSA, the channels, sound on, the locks, 69B0E's
  140 Hz slot) and shut-down 68B1B (69B53, 697E3, MIDI.BSA closed, the
  channels, 112A1, the unlocks); sosez's 11016 (SOS's timer and driver
  system up, the MIDI and digital drivers, the 90 Hz digital slot, the
  banks for A002h/A009h, the locks) and 112A1; 1198A (a bank file);
  SOS's timer set-up 9E1A1 and 9E281 (9E7E2); CDDA8 (the game's 140 Hz
  callback: [1A3F40] counted). `sos::timer_add` (9E2BB) is now public.
  Kept: 112A1 removes timer slot [18DD50] even with no digital driver (its
  value from the data: 0, the 140 Hz slot); 68B1B leaves [1A3F5D] set.
  By address: the drivers' and the systems' own loading and unloading
  (9E8FF, 9E9C2, 9EC82, 9F4DE, 9FEE5, 9F9A7, 9F253, 9EC0A, 9E95B), the
  hardware (A3C53, A3C99, A3DAC, A3D54, A3D80) and DPMI's lock/unlock.
  - **gen_soundinit / tests/soundinit.rs: 13 cases, all exact.** 68A1D
    runs for real (HMIMDRV.386 and the banks through audiodpmi); the words
    it leaves and SOS's timer arrays after it; a song played through SOS
    at the PIT's real rate - the 140 Hz slot is the fastest, so a 120 Hz
    song no longer ticks once per interrupt - its OPL writes per 500
    interrupts and the 140 Hz count; then 68B1B's words and timer arrays.
    MIDI A009h with 8 songs, A002h (OPL2) twice, -1, a missing [MIDI]
    section and no file. The test answers the by-address calls as the
    Engine does (9EC82 the OPL3 driver into device slot 0, 9FEE5 the
    banks, 9F253 the slot let go). **OPL2's stream isn't compared**: A002h
    is HMIMDRV.386's OPL2 driver, which isn't ported.
- (soundinit's test also compares the by-address calls - outermost, from
  ported code - and DGROUP after 68A1D, with the drivers' loading's own
  state masked: the checker's notes, the driver file's mode, SOS's driver
  tables and device records, the selectors DPMI hands the driver; after
  68B1B only the words, as the drivers' unload frees memory by address.
  9EC82's model now takes the driver image's DPMI block, 38B0h, first.)
- **SOS's digital queries** A2460 (a sample done?) and A2687 (stop it):
  `sos::sample_done` / `sample_stop`. **gen_sosdigi / tests/sosdigi.rs:
  1500 cases, all exact** (faults at the top of memory included).

## The Engine

engineaudio::start (68A1D with sound) is now `soundinit::start`; the
Defaults' SOS hooks answer the drivers' loading: 9EC82 puts the ported
OPL3 driver in device slot 0 with its channel records, 9FEE5 hands it
MELODIC.BNK then DRUM.BNK, 9F4DE stands the front end's mixer in for the
digital driver (handle 0, its 90 Hz callback the Engine's
`DIGITAL_TICK`, which plays a 90th of a second of the voices), 9F253 lets
the MIDI slot go. The game's real HMISET.CFG names the SB16 (E016h), so
the Engine's timer has the BIOS chain, the 90 Hz digital slot, the 140 Hz
game slot and the song's: the PIT at 140 Hz. `Engine::audio_ticks`
raises those interrupts; CDDA8 counts [1A3F40], so the turn adds its 8
only while the 140 Hz slot isn't live (sound off: as before).

- **tests/engine_audio.rs**: the new game's song through the Engine's own
  start-up matches gen_soundinit's 140 Hz OPL stream for it (before: the
  one-tick-per-interrupt stream of gen_audioopl); a sound by id is done
  once played through by the 90 Hz slot.
- With sound off, A2460/A2687 now run their ports (they answered 0).

## The digital driver

Not ported: HMIDRV.386 is the Sound Blaster's driver - it programs the
DSP and the DMA controller and its interrupt mixes into a DMA buffer the
card plays. Run under the harness it probes port 220h and finds no card
(no hardware to emulate), so there is no original output to check a port
against short of emulating an SB16 (DSP reset/version, DMA, IRQ). The
front end mixes the voices instead (view/src/audio.rs), driven by the 90
Hz slot as the driver's interrupt would be.

## The hardware group (wholeframe-5's inventory)

| addr | what | decision |
|---|---|---|
| C7F00 | int 2Fh: a DOS time slice | stub both sides (OS) |
| CE88D | int 33h: the mouse driver's reset | stub (hardware) |
| CE8B2 | the PIT's count read (ports 43h/40h) | stub (hardware) |
| CE8C4 | the real-mode interrupt table (0..400h) saved to CDE4Fh | stub (OS: the Engine has none) |
| 12B47E, 12B136 | the mouse driver (int 33h; 12B196) | stub: the front end's input writes what they'd read |
| 152B00, 152C40 | XnGine's timer and keyboard interrupts installed (ports, cli/sti, vectors) | stub (hardware) |
| CDD81 | the frame to the screen / palette to the DAC | front end (`Defaults::dac` and the screen) |
| 13A52 | the screenshot key (a PCX written) | a feature, not hardware: stubbed on both sides in gen_turns; port if wanted |
| 2B5EF | qcom's debug window | a debug feature: stub |
| **152D00** | XnGine's input state reset (motion, buttons; no I/O) | **not hardware: portable** (walk::frame reaches it; gen_turns runs it for real and the turns still match) |
| **12B3ED** | XnGine's mouse cursor drawn (the background saved, 144E9C/144FC8) | **not hardware: portable** (textfield::frame) |
| **7EE38** | an 80x50 thumbnail of the screen (every 4th pixel) into [147954] | **not hardware: portable** (options::open) |

## Mutation check

- **hmiset.rs (900 cases): 42 mutants, 10 missed** (13 on the first,
  random-only vectors). Left:
  - unreachable: 11A6B's null buffer (no allocation fails) and short read
    (the DOS model never reads short), 11C24's 97979797h test (only a
    fresh buffer reaches it), 11F93 starting at +A4h (1149A reads each key
    once, so +A4h is 0 there);
  - equivalent: toupper of a sign-extended byte (bytes past 7Fh are no
    letter either way, so no digit matches); +1's 7Fh mask dropped (11C24
    then writes the buffer back unchanged: DGROUP, the profile and the
    buffer are the same - the file's bytes aren't compared);
  - not reached: the section and key compares' `off` bounds and the key's
    first `off += 1` (4): the aimed cuts don't land on the exact byte
    where the compare meets the file's end mid-name.
- **soundinit.rs (13 cases): 34 mutants, 8 missed** (15 when only the
  words and timer arrays were compared). Left (the flags, the error
  results, archive::close and the marks now caught by fin-F's cases; the
  short read and the rest as docs/rounds/fin-F.md says):
  - in the masked driver-system range: 9E1A1's [18B418]/[18B41C] flags (2);
  - equivalent: 9E1A1's `flags & 1` test and slot 15's step (timer_add
    recomputes the step and nothing passes flag 1);
  - not reached: init's error results (no case fails a driver), 1198A's
    short read;
  - after 68B1B (DGROUP not compared there): archive::close and the banks'
    97979797h marks.
- sos.rs's sample_done/sample_stop and the engineaudio routes: not swept.

## Checks

master merged (the generator list via merge_gens.py); quick.sh on hmiset,
soundinit, sosdigi, turns and all 17 engine_* tests: vectors reproduce,
all pass. gen_hmiset, gen_soundinit and gen_sosdigi byte-identical with
LEAKCHECK=1; `LEAKCHECK=1 test_all.sh` on hmiset, soundinit, sosdigi and
engine_audio: 0 failed. clippy clean.

## Inventory

Not re-run. Removed from wholeframe-5's list by this
round: A2460, A2687 (now ported and routed with sound off); with sound on,
the start-up's routines run as ports instead of engineaudio's model.

## Not done

- 85CFC (the sample cache's release) and the OPL2 driver.
- The three portable routines above (152D00, 12B3ED, 7EE38).
