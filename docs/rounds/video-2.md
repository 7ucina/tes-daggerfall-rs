# Round: video-2 (XnGine's VID player and the intro)

## What it is

video.md's map placed the player at C0C8C..C1907 with a "frame decoder
C0ED0"; that range is XnGine's file helpers (C0C8C open, C0CCC close,
C0D28 exists, C0DC4 read, C0DE7 seek, C0E24 load, C0E8C the loader's
error) and C0ED0 is the data-directory path join. The player itself is
**C1500..C1E06**, its variables in **C1000..C14EF** (the same code page):

| Routine | What |
|---|---|
| C1500 | play(name, x, y, skippable): locks, name copied to C146C, C0D28 there?, C1654, the clip rect set to the movie, then (show 14395C; mouse 12B136 / key 1427A8 when skippable; C17D6) until done; C1844 again; the last palette 12D851; 1 (0: no file, or the timer add gave -1 - the sound buffers freed then, the file left open) |
| C1654 | open: stream buffer [147954] (FA00h; refill mark end - 81h), two 4000h sound buffers malloc'd and locked, the sample structure C100F cleared, the 60 Hz timer added (69B0E C1CDC), int 21h open/read of the 0Fh header, frame place, first FA00h read (C1B9A), first frame |
| C17D6 | step: no sound driver or sound not playing: a frame when the wait [C1466] (signed) is spent; playing: when SOS asked for the next block (C1123), restarting the sample if a restart is pending |
| C18A3 | decode: 0 whole, 1 delta, 4 delta after skipped rows, 3 run-length rows, 2 palette (out 3C8h/3C9h), 7Ch sound header (C1BFD), 7Dh sound block (C1C4A); else close |
| C19C9 | a frame's end: refill, count, the last frame closes, a sound chunk next decoded at once (signed `>= 7Ch`), block-done noted when playing |
| C1B43 | refill (the tail moved down by dwords, the rest read), C1B9A first read, C1B1A file close |
| C1BBE | a frame's delay (+ the header's) on the wait; the sound header's lead-in or start |
| C1844 | close: sample stopped (C1D4D), buffers unlocked/freed, file closed unless the header's flag 1, done, timer removed (69B53) |
| C1CDC / C1D00 | the timer's tick; SOS's end-of-buffer callback (the other buffer handed over) |
| C1D4D / C1D6E | stop (A2687) / start (A2504) the sample |
| 3A325 | the intro: ANIM0001.VID (6D13E's bare name), the VGA and screen cleared, the mouse let go, 4FF2E |
| 3AF3F | the new game's ANIM0000, ANIM0011, DAG2 (x 20h) with the clears between |

Ported bit-exact in `src/vid.rs`. Kept quirks:

- A raw frame (kind 0) copies a row's bytes with EBX; a refill (C1B43)
  loads the handle into BX, so rows after a mid-frame refill copy
  `handle` bytes each (latent in the real files: the refill falls on the
  last row).
- int 21h takes the handle from BX only; the player leaves EBX's high
  half from whatever it held (the name's address in C1654). harness
  dos.py looked the whole EBX up: gen_vid masks it (the DOS behaviour);
  dos.py's model itself is unchanged (debt: a fix there would touch every
  generator's regen key).
- Version 2 on: a byte skipped after a delta frame that ends on its last
  row; not after a 0-byte end, nor after kind 3.
- C1500 closes twice when the movie ended by itself (C1844 from the
  decoder, then its own).
- The missing-file and no-timer paths free [C1112]/[C111A] whatever they
  hold (stale after an earlier movie) and the no-timer path leaves the
  file open.

## The CD's files

The VIDs exist only in `ESdagger/arena2` (the CD). Both DOS models map
C:\ to ESdagger, so `C:\ARENA2\ANIM0000.VID` resolves on both sides.
The intro's names come bare out of 6D13E (opened in the current
directory, \DAGGER): the generator and the test write copies of
ANIM0000/0001/0011 and DAG2 into the model's \DAGGER. gen_vid exits
without the CD directory; tests/vid.rs and tests/engine_vid.rs skip.

## Tests: harness/gen_vid.py, tests/vid.rs (200 cases, all exact)

- Six made-up movies (written as \VID\Sn.VID, printed as hex first):
  every chunk kind, versions 0..3, flags with and without 1, widths 1..200,
  heights 1..39, a 70K one past the stream buffer (refills mid-frame and
  mid-block), sound headers with lead-ins, unknown chunk kinds ending them.
- 120 step cases: C1654, then per step its ticks (C1CDC) and maybe SOS's
  callback (C1D00 on a fill), C17D6; each step's screen and variables
  chained; C1844 if not done. Real files and made-up, sound driver on/off,
  timer handles including -1.
- 60 play cases: C1500 whole; each show digests the screen and runs the
  timer ticks (and SOS's callback with sound); mouse / key by script;
  missing files.
- 20 intro cases: 3A325 / 3AF3F whole with the copies in \DAGGER.
- Compared: every call outside the player (count, digest, first 40),
  palettes sent (digest of the 300h bytes out on 3C9h), the screen (64K),
  C1000..C14F0, the stream buffer, DGROUP, the heap arena.
- Results: 200 ok; no faults or hangs (synthetic data is well formed).
- The generator takes ~9 min (200 cases); regen key: `vid:$G:1:200`.

## Engine and dagger-view

- `Defaults::answer`: C1500, 3A325 and 3AF3F play for real under a feed
  (`engine::Vid` hooks): int 21h through the DOS model, a name not found
  taken from the CD's `C:\ARENA2` (the original plays movies with that
  directory current); the palette to the Engine's DAC; each show feeds a
  frame (a BIOS tick, 18.2 Hz) and runs 600/182 timer ticks; mouse reads
  take the fed frame's input (a second read feeds another, so the
  "let go" waits end); the last key through XnGine's tables
  (`textfield::last_key`, now public); SOS's end-of-block call made once
  the block's length has played at its rate, the next block handed to
  the sound (A2504 through `Defaults::answer`, so with the audio feature
  the movie's sound plays).
- `Engine::intro()` plays 3A325 under the feed (no feed: nothing).
- `tests/engine_vid.rs`: the intro under a feed clicked at frame 120
  (the movie's frames reach the screen, its palette the DAC, closed);
  C1500 by address plays ANIM0011's 35 frames to the end.
- dagger-view `--intro` plays the intro first (a click or key skips it);
  with `--shot OUT --intro --turns N` the shot is the intro's frame N
  (frame 150: "Bethesda Softworks presents"). The view shows the game's
  screen while `vid::playing`.

## Mutants

`src/vid.rs`: 79 in the first sweep (17 missed, 1 not applied, 1 didn't
build; those rewritten and re-run on the improved vectors). The misses: the
buffer-edge paths (a block exactly the buffer's rest, the mark, a whole
frame crossing the end and BX's quirk after its refill, the palette at
end - 2FFh), the lead-ins, a width past the pitch, an unknown kind with
the high bit after a frame, and the clip rect (14395C's rectangle wasn't
compared). Seven aimed made-up movies and the rect in the show log and
digests catch all of them but:

- **Equivalent:** C1B43's `esi == start` early return (a refill at the
  start moves nothing and reads 0 bytes; the `start + 1` variant needs a
  refill one byte past the start, which no frame end reaches); the intro's
  clear `dst == VGA` (the screen pointer is never 0).
- **Unknown kinds 7Eh/7Fh** never come up in a chunk position; FEh does
  (caught).

`src/engine.rs` (the Vid hooks and routes): 6 mutants, all caught after
the Engine tests were strengthened (the DAC values, the key read, the
pace of frames to feeds).

## Checks

After merging master: quick.sh on vid (regenerated byte-identical
through re/game, 290 s), engine_vid, engine_movie, engine, engine_routes,
engine_modal, turns and flc - all ok. gen_vid byte-identical under
LEAKCHECK=1; `LEAKCHECK=1 test_all` on vid and engine_vid: 0 failed.
Clippy clean (crate and view).

## Left

- 3B0B4 (a picture with a TEXT.RSC record) and 3A3CE belong to the
  chargen-2 round; not ported here.
- The C0C8C..C0F05 file helpers are ported in xninit.rs already (C0C8C,
  C0DC4, C0DE7, C0E24); C0D28 is inlined in `vid::play`.
- dos.py's int 21h looks up the whole EBX as the handle (see above).
