# Final round 7b: the libraries' last routines

Final round 7 left 72 library routines: 67 exercised (the original runs
them under a generator, but no note names their port) and five no trace
runs (A6CB3, A367D, A3A36, B131D, B0A5B). Each now has a note in
tools/coverage_notes.tsv (the section headed "final-7b") or a guard in
tools/lib_guards.tsv.

On the way: final 7's guard on SOS's song-level jump (A8598/A8634, "no
song uses it") was wrong. Every song loops through one, the first at
tick 3508 (TAVERN) to 26128 (D1FM), past the end of every trace (they
cap gen_audioseq at 100 ticks; gen_audioseq itself ran 2000). B1437 and
B1521 are now ported (src/sos.rs's song_jump and track_jump; the Engine
had answered B1437 by address with its default), and the guard and
their two unreachable notes are gone.

## Result

`tools/coverage.py --classes --traces DIR`, library row (758 routines,
98,524 bytes):

| | tested | modelled | stubbed | exercised | none-* | dead | unreachable |
|---|---|---|---|---|---|---|---|
| final-7 | 217 / 36,950 B | 25 / 2,935 | 62 / 9,468 | 67 / 7,070 | 5 / 176 | 73 / 9,695 | 309 / 32,230 |
| final-7b | 255 / 39,119 B | 25 / 2,935 | 93 / 14,878 | 0 | 0 | 73 / 9,695 | 312 / 31,897 |

Accounted: 758 of 758 (final 7: 686, 91.3 KB).

## Traces

Final 7's traces lived in its worktree's target/ and went with it. This
round retraced what runs library code (tools/trace_reach.py, cases
capped at 100 as final 7 and audit 4 did): audiodrv, audioseq, audioopl,
audiomusic, audiosfx, soundinit, sosdigi, sosez, sfxcache, hmiset, crt,
printf, heap, heapwalk, checker, jmem, mcsite, boot, xninit, qinit,
progress, fileio, cstring, sscanf, time, turnmisc, shutdown, fade, flc,
vid, itemgen, config, text, travelbuttons, mainloop, savescreen,
newgame, picture, gameinit; gen_text and gen_itemgen also whole (3300
and 6600 cases). Every note below was checked against these: an inline
or stubbed note's routine runs under its test's generator, and none of
the routines noted dead or unreachable runs in any of them.

Seven of final 7's exercised routines (exit's tail and finalisers) run
in none of these: they run only when the original exits (9DB11, then
9DB29's jump through 9E143), which no run here reaches. They are noted
stubbed with exit 9DB11.

## Cited (67)

**inline**, each naming the port function and a test whose generator
runs the routine:

- the memory checker's report under gen_crt: crt::site (9DA3A, 9DA64,
  A363C, A3655, A8E21, A9110, A9134), crt::handle (9DBF9 the game's
  empty handler, ADE60 the runtime's, AC3EC/AC3F3 its tests, B8EB5 its
  printf), crt::log_header (AAE83, B700B, and A4590, the runtime's
  strcpy, at AB1A9), crt::log_line (B702B), crt::ctime (B8C7F),
  crt::is_dst (BA350);
- printf under gen_printf: printf::strnlen (AD899, the wide length),
  printf::convert (AD9F8 the float call through [18D8C0], ADE48 strupr),
  fcvt::format (B39F0), fcvt::cvt (B85BA, B9D36, B9DBA), fcvt::digits
  (BAAB8 modf, BAB77, BAC98 frexp), fcvt::power (BABE1/BAC96, the table
  at BABE6 found by popping the return address);
- pow's general path, A19A8/A19D8 (exp), under gen_progress: A1516's
  range test (A15AA) sends an exponent of 0 there, so 3D2B6's 1.04^level
  takes it at level 0 and gets exp(0) = 1.0 exactly, as
  character::powi's n = 0 does;
- 9E180 (the data selector, loaded by the timer IRQ's entry A3BE1 before
  9E81D) with sos::irq under gen_audioseq; 9DEA7 (close, a jump to
  A3917) with clib::close under gen_soundinit (sosez's loader 1198A);
- A1352 (the clipped pixel XnGine's A134C calls) with
  travelbuttons::pixel under gen_travelbuttons;
- A18C3 under gen_itemgen's whole run: the message before 5DE74's fatal
  box; with the checker off it only enters and leaves its operation and
  returns 0, so itemgen::make_item's Machine::fatal_box leaves nothing
  different.

**stubbed**, with the routine around them whose note already says the
port answers it by address:

- SOS's driver systems (9E8FF, 9E9C2: started; 9E95B, 9EC0A: shut
  down), the MIDI driver load 9EC82 (tests/soundinit.rs and
  engineaudio.rs stand in: a DPMI block, the channel records, the OPL3
  driver's init) and unload 9F253: A3E97, A45C4, A64D9 (DPMI 0600h
  locks), A4209, A4873, A6516 (0601h unlocks), A5BD8 (the driver file
  read into a DPMI block), A5F02 (the driver's entry, its 1Bh far
  pointers), A6553 (0501h), A6635 (descriptors), B2B52 (int 21h 3Fh),
  A5E0E, A65FF (0502h);
- DPMI's lock 994F0 and unlock 9957D: the int386x machinery A330C,
  A3327, A2EAC, AC418, AC450;
- A277F (a buffer's size for the lock, answered 0): _msize AB753 with
  A3440 and B7273;
- slot 15's BIOS chain 9E8C0 (entered at its pushes 9E8BB) and A3E28,
  its far return into the old timer vector: sos::irq hands the slot to
  SosHooks::call, which the tests and the Engine answer with nothing;
- exit 9DB11: its tail 9DB29 (two hooks, then 9E143's jump into the
  termination 9E168), the hooks' default 9DB10 (a lone `ret`; nothing
  writes [1889E0]-[1889E8]), the finalisers' runner A39E7 (__FiniRtns
  over 18DACA-18DADC) and two finalisers, A169F (a jump to the x87
  teardown AA1AD) and B8E88 (the program marked ending; the checker's
  report AD25B only with MEMCHECK);
- the heap's growth for extenders other than DOS/4G, B3355 (B3669's
  free-tail size through the data segment's limit) and B836B (DOS's
  resize, int 21h 4Ah): only gen_text's unbooted image (extender 0)
  reaches them, heap::grow stops there (bound_stop), and tests/text.rs
  takes a stopped port only where the original's line is a fault or
  names an unported code. A booted session is DOS/4G and grows through
  DPMI (B3476).

## The five no trace runs

- **A367D**, a lone `ret`: the default of the hook [189084], which only
  AD25B calls (AD2D9), inside its memory-checker branch (AD272). The one
  other code naming it is the setter 9DAB1, outside any listed routine;
  nothing calls, jumps to or points at 9DAB1. Guards 189084 and 9DAC0
  (the setter's immediate, which libguards took for a table).
- **A3A36**, a lone `ret`: the default of [1893E1], never written,
  called only by the x87 emulator's B4074 (B409B) and by A3834, outside
  any listed routine, which nothing references. Guard 1893E1.
- **B131D** and **B0A5B**: two of SOS's digital mixers, entered only
  through the tables A6D15 indexes by sample-format flags (B0AB9, 32
  mixers, A713E; AEB75, 128, A6FB5) into [18D19C]. A6D15, the mixer's
  set-up, is noted unreachable by final 7. B131D is entry 1Dh of B0AB9,
  B0A5B entry 7Fh of AEB75; the other entries are not listed routines.
  Guards B0B2D (the lock routines A3E97... name the area only as region
  bounds) and =B0A5B.
- **A6CB3** (`mov ax, ds; ret`): called only from SOS's event handler
  A77EB's sysex arm (status F0h: A80D1, the call at A80F1).
  harness/probe_sysex.py plays each of gen_audioseq's 24 songs on the
  OPL3 device until it repeats (no track reaching an event it hadn't for
  30000 ticks, which every song does right after its first song-level
  jump): no F0h event in any. Guard A80F1. It rests on a run, not on the
  code, but a run over all the songs' data to its fixpoint rather than a
  sample.

## The song-level jump: B1437, B1521

Ported bit-exact in src/sos.rs (song_jump, track_jump), called from the
FEh 15h/16h marker in place of the by-address hook. Tests:

- tests/audioseq.rs: gen_audioseq now runs each song past its first
  jump (JUMPS: on to the 500 after it and a block more; the test runs as
  many blocks as the line has). The other fields are unchanged.
- tests/songjump.rs with harness/gen_songjump.py (60 cases, in
  tools/regen_check.sh): what the game's songs never give B1437 (there
  every track is still playing at the jump, has a channel record and a
  one-entry label table, and the label is the songs' own). A song is set
  up as in gen_audioseq and run `k` ticks; then some playing tracks are
  ended (A77EB's FFh 2Fh; never all, as the last one's end stops the
  song through A2857), some lose their record's bit (+21h bit 10h) or
  their table (+63h 0, with the byte at 0 made non-zero), and one table
  may get two or three entries (copies of the first) with labels
  rewritten so that `to` is found past the first or has bit 15 set;
  then B1437 to `to`, then 500 ticks. The result, the messages, the
  state (with [18BA98]) after the jump and after the ticks are compared.

Mutation check (src/sos.rs, tests songjump and audioseq): 21 mutants,
20 caught. The survivor drops B1437's second test of +21h bit 10h
(after B1521): equivalent, as nothing B1521 runs clears that bit (only
A724F sets it on a track, and no write in src/sos.rs clears it on one).
Without the synthetic cases 10 of the 21 survived. B1521's null-table
check (`q == 0: 1`) survived until the no-table cases also set the
byte at linear 0 to 2 on both sides: without the check B1521 reads a
count there (2 entries, labels from the bytes after it), and the
mutant is caught (rerun on its own, 1 of 1).

## The guards, re-examined

Each guard in tools/lib_guards.tsv was checked for the song jump's
failure: kept only on "no trace took it". With that guard gone,
libguards.py over the new traces still finds all 312 unreachable notes
unreachable (run with those notes taken as open). By evidence:

- **Static** (a variable or setting the game never sets, a constant
  argument, no caller passing the value, nothing referencing the code):
  the memory checker (MEMCHECK: the 34 sites, the five hooks, 18D754,
  AC3EC/A3477's tests), the break and exception paths (9DB3F(0), the
  abort 6A606's handlers, the dispatcher BAF00), the temporary-file bit,
  append mode's "at", fflush(NULL), device-stream reads, scanf's
  conversions (the game's two format strings), pow's arms (1.04^level, a
  byte level), 18D8C0's overwritten default, A9A77's table, the SOS lock
  routines' bounds (>A3E97...), 9E9C2's callbacks (the stubbed sample
  driver's), 9DAC0, A526A, 189084, 1893E1, B0B2D, =B0A5B.
- **The machine or the extender**, not the game: the x87 emulator (an
  FPU present: the game and both harness sides run on one), DPMI
  0202h/0203h failing (DOS/4GW doesn't for those vectors), the stack
  overflow abort (A0BFB; a fault path).
- **The sound setup:** SOS device type A005h, which the OPL setup never
  configures; another HMISET.CFG could. The port models only device
  A009h.
- **On a run:** A80F1 (sysex), above.

Dropped: A8598 and A8634, the song jump.
