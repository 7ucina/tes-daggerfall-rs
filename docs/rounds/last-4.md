# Last round 4: the old mutation survivors and the unswept routing

Audit-5's item 5 (docs/rounds/audit-5.md, "Mutation survivors"): the
older rounds' survivors documented only as "not reached by the data",
and the routing files never swept. Each survivor is now one of:
**caught** (aimed cases added), **equivalent** or **unreachable** (with
the evidence), or **open** (still reachable and not aimed: listed at the
end with what it would take).

## Caught by new cases

- **audio-5.md:101 (samples.rs), 3 survivors:** gen_sfxcache ends each
  run with aimed ops: `trim HELD` from exactly 40000h plus the oldest
  samples' sizes (the trim stops at exactly 40000h), from 5FFFFh and from
  60000h; `slot255 K ID` (slot K's entry moved to slot 255, then 85A51).
  6 mutants (the three and their neighbours): all caught.
- **defaults-3.md:119 (hmiset.rs), 4 survivors:** gen_hmiset's last 42
  cases are files cut one letter at a time short of a section's or key's
  name, the rest planted in the buffer's slack past the file's end (the
  read leaves it alone; the line carries `ADDR HEX`). Caught: both
  name compares' `off <` bounds and the key's first `off += 1`.
  **Equivalent:** the section's and the key's outer `off >= size` as
  `>`: the one extra pass starts with `off` at the size, so its name
  compare stops at once (`off < size` fails) with the name not ended
  (no name is empty) and nothing is written; the pass after returns.
- **services.md:65, 6FDBE's route answered 0:** the spell shop's route
  test gives the player a spellbook (an item 1Bh/0 made its first
  child); 6FDBE then answers 1. Caught.
- **video.md:81, dropping 0Bh from the colour chunk's arm** (it didn't
  build as written): rewritten with `@@`, both halves caught by `flc`.
- **sos.rs's sample_done/sample_stop (defaults-3.md:131), never swept:**
  12 mutants against `sosdigi`: 11 caught (three rewritten with `@@`);
  the twelfth (sample_done's `0xA` as `0xB`) was never applied, its
  context not unique. Open.

## Static evidence (no new cases)

- **libs.md:188, printf's far pointer step (`F` size):** the only format
  string in the image with an `F` size is `"<< Stack Relative Base=%Fp >>"`
  (177554h). Its one fixup is at A18B6, inside A18A0, which is noted
  unreachable (final-7-unreachable.txt: the memory checker's dump).
  Formats otherwise come from the image (the game passes no format read
  from a data file). **Unreachable.**
- **video.md:81, the FLC position's centring `>> 1` as `/ 2`:** it
  differs only for a negative odd width or height (header +8/+0Ah taken
  signed). All 19 .FLC/.FLI files under the game's directory have width
  and height below 8000h. **Unreachable** on the game's files.
- **video.md:81, 51DCF's three passes tests:** 51DCF clears the record
  and sets FFh; only flag 4 changes the passes, and no code sets it (the
  round's search). **Unreachable.**
- **wholeframe-12.md:63, an open answering handle 0:** DOS hands out
  handles from 5 up (0..4 are the process's standard handles, open from
  the start) and the game closes only handles it opened, so an open never
  returns 0. **Unreachable.**
- **defaults-3.md:127, 1198A's short read:** the bank file is opened in
  binary mode (open flag 200h, Watcom's O_BINARY: no CR/LF translation)
  and read for exactly the length lseek gave, from offset 0; a regular
  file always returns that many bytes, so the short-read arm needs a
  disk error. **Unreachable.**
- **pictures.md:99, LOOP_LIMIT +-1 (two sites):** the limit is the
  port's stop where the original loops on without end (harness/bound.py
  stops the original at the same count); the original has no such limit,
  so the exact count is the harness's convention, not the original's
  behaviour. **Equivalent** to the original (which never stops there).
- **pictures.md:99, the frame count `as i16 > 1` taken unsigned:** it
  differs only for a count of 8000h or more; the most any shipped record
  has is 21 (the round's scan of every record). **Unreachable** on the
  game's files.

## The routing never swept

Every match arm naming an address in the unswept routing files was
renamed away (`0xADDR` -> `0xADDR_0`, so the call falls to whatever
answers it otherwise) and run against every Engine test (and frame.rs's
against `frame` and `framemisc` too). New tests for what the first sweep
missed: engine_audio's `sound_routes_run` (each sound route answered for
real, the front end's voice through start/pan/volume/stop, the
shut-down's driver calls, SOS's sample queries with sound off),
engine_routes' `last4_routes_run` (passing's walk with its two callbacks,
the quest helpers, the palette and font routines, main's palette step,
the shut-down), engine_controls' `shift_bits_and_button_bindings` (the
keyboard model's shift bits, actions bound to mouse buttons).

| file | arms | missed first | missed now |
|---|---|---|---|
| engineaudio.rs | 44 | 33 | 7, equivalent |
| enginequest.rs | 4 | 4 | 0 |
| enginestart.rs | 13 | 3 | 0 |
| enginedraw.rs | 17 | 4 | 0 |
| enginetime.rs | 16 | 2 | 0 |
| enginelast.rs (wholeframe-12's 3D01C, 824C1, 873DE) | 6 | 0 | 0 |
| frame.rs | 19 | 18 | 2 open |
| engine.rs | 210 | 76 | 72: 7 equivalent, 65 open |
| engineservices.rs 6FDBE (answered 0) | 1 | 1 | 0 |

engineaudio.rs's 7 and engine.rs's 7 are the same routes twice: sound.c's
68C06, 6974E, 696A3, 6987B, 698AF, 698EC and 69A62 are answered by
engineaudio::route before engine.rs's own arms (never reached), and with
engineaudio's arm gone engine.rs's runs the same port; SOS's hooks'
994F0/9957D fall to route()'s own `=> 0`. **Equivalent.**

The 65 open engine.rs arms and frame.rs's two (40C87, 2F490) are listed
in docs/rounds/last-4-routes.txt: hook impls whose calls no Engine test
makes (the screens' close paths, the click screens, the item maker, the
town map, disk.c's loader in the nested hooks, the clib wrappers), each
needing a route test like `last4_routes_run`'s.

## Still open (reachable, not aimed)

Each needs a generator case the shipped data doesn't give; what it
would take is noted.

- **audio-4.md:91 (sos.rs, the sequencer):** equal track priorities
  (A7593 `<` vs `<=`), a paused song (+20h bit 20h), a status byte of
  exactly 80h, the 67h/68h masks, a slot's song byte FEh vs FFh, ABC2C
  replaying a cache that holds values. gen_songjump's synthetic songs
  (final-7b) are the way: hand-built event streams for each.
- **defaults-3.md:127 (soundinit.rs):** init's error results (a case
  whose MIDI driver fails to load: HMIMDRV.386 missing or short), the
  driver-system range's two flags, archive::close and the banks' marks
  after 68B1B (DGROUP isn't compared there: comparing it would).
- **defaults-7.md:46/54 (notice and gather wraps):** a record that wraps
  differently at 135h than at 136h, a QRC message at width 0 vs 1.
- **engine3d-2.md:107, engine3d-3.md:60/71/73, engine3d-4.md:79,
  scenes.md:54 (view.rs):** object kinds the scenes don't hold (2's
  0C8h picture, 6/20h's headings, 35h's flags, the town flats' +0Eh,
  creatures, flags bit 1), record 3E6h's model, model 262h's sub-record
  20h, the climate variants, 85DE4's tie and argument order, kind 9's
  in-flight scale, op 9's clear with +10h bit 15. They need the 830C7
  generator over synthetic objects the round described.
- **automap-2.md:69/81:** the stale mouse at the start, 2839E's word
  test (a note with a 0 low byte not last), the slice up at exactly
  -C00h.
- **collision-2.md:77/132:** 21B04's two entry loops (a missile reaching
  a 2Bh/38h object's past-count entry with its move open), 14C2AD's
  quotient at exactly 7FFFFFFFh.
- **movement.md:41 (walk.rs):** the climbing slip rolls, the boots' jump
  force, the swim-up and swimming-weight edges, the jump's floor edge,
  the splash's roll: final-9's probe (read the roll in the original,
  rerun with the threshold set to it) would aim each.
- **screens-2.md:70:** an idiv quotient of exactly 7FFFh, CDB7A's end at
  x + n = 320 with dy = -1, a height-0 frame's ECX, negative sizes in the
  fit; invwin's garbage picture.
- **routing-5.md:69 (frame.rs, 8):** the three guards faulting inside
  while returning Some; the spellmaker adapter's EC2A, 7D24F, 39C09,
  12B49E, 7D62B (the spellmaker cases end before its clicks).
- **wholeframe-12.md:63:** the save picture freed when 0.
- **pictures.md:99:** the atlas filled to the byte; a drawer code of 0
  reaching the patch; the path buffer holding something past the name;
  135FCF's `skip & 0xFFFF` on a wide picture with no zero in a row.
- **renderer-5.md:86:** the depth ties (a span at exactly the flat's
  interpolated depth: a dry run to read ECX at 155200 first).

## Checks

The sweeps ran on f2d57b0..4384647 (before master's last-1..6 merged).
mutate.py's log cuts a mutant at 160 characters: re-runs rebuilt from
those lines first came back BUILD (a cut line) and were rerun from the
full lists. After merging master (86564c6, one conflict in
tests/engine_routes.rs: both sides' appended tests kept): quick.sh on
sfxcache, hmiset, sosdigi, flc, turns, engine_routes, engine_audio and
engine_controls passes; `LEAKCHECK=1 test_all.sh` on sfxcache, hmiset,
engine_routes, engine_audio and engine_controls: 5 binaries, 0 failed;
gen_sfxcache and gen_hmiset byte-identical with LEAKCHECK=1; `cargo
clippy --release --all-targets` exit 0, no warnings.
