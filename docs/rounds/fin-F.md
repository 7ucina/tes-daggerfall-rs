# fin-F: sound's old mutation survivors (audit 6, row F)

Audit 6's row F was two sets of survivors that older rounds had left as
"not reached":
- audio-4.md:91, src/sos.rs, the sequencer: 6 kinds;
- defaults-3.md:127, src/soundinit.rs: 5.

This round adds aimed cases for each set, bit-exact against the original,
and re-runs the mutants. Each mutant left is either equivalent or shown
unreachable below.

## The aimed cases

**harness/gen_songjump.py** (tests/songjump.rs) now has 100 cases. The 60
random ones are byte-identical to before; the 40 aimed ones (AIM) follow
them. Before the jump, an aimed case does three things:
- sets the tracks' +47h to one value, so A7593 meets equal priorities;
- sets the song's volume +106h;
- fills the tracks' controller caches (+7Dh) with values other than FFh.

After the jump, active tracks get hand-built event streams at
300200h + 80h × track, from `stream()`:
- controllers 67h/68h with mask values, 73h among them;
- 07h, 0Ah and 5Bh;
- 69h 0 then 69h 1 (the record let go and locked again, so ABC2C replays
  the filled cache);
- programs;
- running status, used only after a controller;
- an end: either a note off whose status byte is exactly 80h (A77EB
  answers 0 and the track stalls there), or a delta too long to run out.

In a quarter of the aimed cases the song is also paused (+20h bit 20h).
Its 500 interrupts then send nothing.

**harness/gen_soundinit.py** (tests/soundinit.rs) adds six cases where
11016 fails because a file is missing:

| Case | Missing file | 11016's result |
|---|---|---|
| 0xa009/nodrv | HMIMDRV.386 (9EC82 fails) | 2 |
| 0xa009/nomel | MELODIC.BNK | 3 |
| 0xa009/nodrum | DRUM.BNK | 4 |
| 0xa002/nodrum | DRUM.BNK | 4 |
| 0xa009/digdrv | HMIDRV.386, with digital device E016h (9F4DE fails) | 1 |
| -1/digdrv | the same, with no MIDI device | 1 |

68A1D gives 0 in all six. The words now also hold:
- 9E1A1's flags [18B418] and [18B41C], which sit inside the masked
  driver-system range;
- the bank pointers [18DD48] and [18DD44];
- an fnv of archive.c's tables, DIRS..NAMES (1962B4h..196354h).

The words are compared after 68A1D and after 68B1B, so archive::close
and the banks' 97979797h marks are now compared. The by-address log
records 9F9A7's two flags (EDX and EBX) as well as EAX.

The test models what the drivers' own loading does, which stays by
address in the port, from the original's writes (traced under unicorn):
- **A failed driver open:** 9EC82 sets device slot 0's ID, then its open
  fails and leaves errno ([1AD400] 2, [1AD404] 1). The test makes the
  same failed open through clib::open, with the file removed from the
  DOS model. 9F4DE's failed open is modelled the same way.
- **9F253, the MIDI driver's unload:** it frees the channel records
  through A117E, called from A602F. 68A1D's DGROUP digest shows this as
  the heap's largest-free word [18D764] when 11016 fails a bank after the
  driver loaded.

## Mutation check

### src/sos.rs

Tests: songjump, audioseq, sysex, audioopl, soundinit. 22 mutants, 19
caught. All six of audio-4's kinds are now caught:
- **A7593's `<` vs `<=`** (equal priorities): caught.
- **The tick's pause test** (+20h bit 20h): caught.
- **`has` at a status byte of exactly 80h**: caught.
- **67h/68h**, five mutants (the 73h test, FFh vs FEh, which of the two,
  the mask word `d2 >> 5`, the mask bit): all caught.
- **The slot's song byte, FFh vs FEh**: caught twice. 9E81D's test is
  caught by songjump. A2857's write is caught by soundinit, where 68B1B
  stops the song.
- **ABC2C's replay**: the FFh test, the 07h arm's volume, 68h, 69h, the
  default arm and the `k` step are all caught.

The three left:
- **Equivalent:** A8661's own pause test (`fade`). A8661 has one
  reference in the image, the call at A0918 inside A07FC. A07FC has
  already returned on the same bit, so the test is redundant
  (an E8/E9 and dword scan of the image, as tools/rawrefs.py does: `a8661 call@a0918`).
- **Unreachable on the game's data (2):** ABC2C's 6Ah and 6Bh arms. Every
  one of MIDI.BSA's 131 songs maps controllers 6Ah and 6Bh as FFh (song
  +90h and +91h), so ABC2C skips both. Bytes +8Eh and +8Fh (68h and 69h)
  are mapped in every song.

### src/soundinit.rs

Test: soundinit. 22 distinct mutants (23 runs, because one was listed
twice), 19 caught. Of defaults-3's five, all are caught:
- [18B418] and [18B41C];
- init's results 2, 3 and 4, and their shutdowns;
- archive::close;
- the 97979797h mark.

The newly logged flags and the error-path calls are caught too.

The three left:
- **Equivalent:** 9E1A1 writing the flag to [18B41D] instead of
  [18B41C]. The only call, at 1103C, passes EDX = 0 (`xor edx, edx`), so
  the value is 0, and both bytes are 0 in the image and stay 0.
- **Unreachable:** 112A1 freeing a bank already marked 97979797h. 112A1's
  callers are 11016's four bank failures, which see 0 or a fresh pointer,
  and 68B6C in 68B1B. 68A1D has one caller, so the banks are loaded only
  once. A second 112A1 would need a second 68B1B: 68B1B leaves sound on,
  and the break handler 6A606 can call it at 6A643. But under the
  original a second 68B1B faults in 697E3 (song stop: invalid access
  FFFFFFFCh at B7273) before it reaches 112A1. Traced with a probe that
  runs 68B1B twice: 68B1B, 69B53, 697E3, fault.
- **Not reachable under the emulator:** 112A1's unload of the digital
  driver, with flags (d, 1, 1). It runs only with the digital driver
  loaded. HMIDRV.386 probes a Sound Blaster at its port, so 9F4DE can't
  succeed without one. This is the same limit as the other stubbed
  digital-driver routines (A2504; 9F4DE's notes).

## Checks

Master merged (ee10118). `tools/quick.sh songjump soundinit audioseq
sysex audioopl`: exit 0, vectors reproduce, all five pass.
gen_songjump and gen_soundinit are byte-identical with LEAKCHECK=1.
`LEAKCHECK=1 tools/test_all.sh` on the five: 0 failed (exit 0).
`cargo clippy --release --all-targets`: exit 0, no warnings.
