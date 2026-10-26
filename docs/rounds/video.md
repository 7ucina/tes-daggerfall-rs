# Round: video (the FLC player pflc.c; the VID player mapped)

## What the game plays

- **FLC (pflc.c, 51CF9..52D3C):** the daedra's summoning movies,
  `ARENA2\*.FLC` (16 files, 320x200, 14 frames + ring frame). Called by
  51DCF from quests.rs (the letter's picture screen) and guildsvc.rs (a
  daedra summoned). Ported: `src/pflc.rs`.
- **VID (XnGine C0C8C..C1907, called by intro.c 3A325 / 3AF3F):** the intro
  and the endings, `arena2\ANIM00nn.VID` on the CD (here under
  `ESdagger/arena2`). Hand-written XnGine code with its own DOS calls
  (int 21h on handle [C142B]), a 4000h-byte pair of stream buffers, the
  frame decoder C0ED0 (1584 bytes) and digital audio blocks through the
  sound wrappers (69B0E ...). **Not ported** (see "Left").

## The FLC player (src/pflc.rs)

All bit-exact, from the disassembly (the decompile hides the 16-bit
locals: counts compared as signed words, column offsets as unsigned
words, the chunk size's low word used for reads but the whole dword for
skips):

| Routine | What |
|---|---|
| 5209D | open: header (frames, speed/55+1 ticks, size, ring offset), buffers allocated where none are given (flags 1/2/40h), palette cleared, a position chunk F100h kind 3 centring it, the file at the first frame |
| 5247B | a frame: past chunks to F1FAh, its sub-chunks decoded, the frame buffer to the screen (144F68) |
| 527D6 | colour chunk (4 / 0Bh), raw or shifted to 6 bits |
| 528FB | byte run (0Fh) |
| 529FA | line delta (0Ch) - one column skip per line, not per packet (the game's variant) |
| 52B50 | word delta (7) - 8000h words a line of their own; at most 200 lines |
| 0Dh / 10h | black (memset; reads nothing of the chunk), copy (into the screen, or the frame buffer under flag 80h) |
| 523C1 | a step: frame, then the palette sent (CD33A) if a colour chunk came |
| 522B7 | close: the record's own buffers freed (97979797h), the file closed |
| 52D3C | the text: up to four lines centred (7CA85) |
| 51CF9 | show: a smaller picture put on the screen (144FB4), the screen to the VGA |
| 51DCF | play: open (fatal box if missing), text (TEXT.RSC 4A6B5 or the quest's message 4A748, high-bit bytes cleared), each frame held its ticks while the mouse is read; a click moves the text on or (past its end, not skippable) ends it; escape / space give 1 / 2 when skippable; passes FFh = for ever |

The record's stack locals (chunk header, count, the open's 80h header)
are at `disk::SCRATCH + C000h`.

## Tests: harness/gen_flc.py, tests/flc.rs (975 cases, all exact)

- **Files:** four of the real movies and eleven made-up ones (built by the
  generator, put in the DOS model as written files, printed as hex for
  the test): the real movies hold only chunk kinds 4, 0Fh, 7 and 12h; the
  made-up ones every kind 5247B knows plus skipped kinds, a position chunk
  or not, small sizes. **Only 15 files:** the C runtime keeps 20 handles
  (opening all 40 overflowed its table and every read failed).
- **300 frame cases:** 5209D then 523C1 up to frames + 1, each step's
  result and the screen, frame buffer, palette (802h) and record digests,
  then 522B7; flags 10h / 80h, the passes, buffers given or allocated.
  The calls 6CD6E (the case's handle), 12D887, CD33A, 9DEA7 recorded.
- **600 decoder cases:** each decoder alone on random chunks (counts and
  words written over a fill, masks drawn from a second fill so the test
  rebuilds them), random sizes (negative, 8001h, 7FF0h), the frame buffer
  or the chunk near the top of memory; and 522B7 on records whose buffers
  are none or already freed (97979797h). 177 fault.
- **75 play cases:** 51DCF whole, with the text drawn in the game's fonts,
  the mouse read (12B136) advancing the BIOS ticks and pressing by a
  script, then up/down with escape held (a movie loops until clicked
  away); the copies to A0000h recorded.
- **Two aimed made-up files:** a frame with a skipped chunk past 64K
  (5247B skips by the whole dword), and no position chunk with a 3 in the
  first frame's reserved words (where 5209D's re-read would find a
  position chunk's kind).
- Results: frames 250 ok / 50 fault; plays 62 ok (27 / 22 / 13 for 0 /
  1 / 2), 13 fault.
- **LEAKCHECK:** the generator is byte-identical with it on, after the
  decoder cases clear the memory past their buffers (a runaway decoder
  read earlier cases' bytes there).

## Mutants (src/pflc.rs)

63 run: 58 in the first sweep (12 missed, 1 didn't build), then the
missed re-run on the improved vectors. All caught but these:

- **Equivalent:** the colour count read as u16 then i16 (same bits); the
  byte run's fill count as u8 (only for counts above 0); CE483's count
  masked to 16 bits (at most 256 here); 5209D's handle test `== 0` for
  `< 1` of the low word (handles fit 16 bits).
- **Not reached by any data:** the position's centring `>> 1` as `/ 2`
  (differs only for a negative odd width, which no file has); the three
  passes tests in 51DCF ([2Bh] == 0 / == 1 before a pass, > 0 for the
  last copy): 51DCF clears the record and sets FFh, and only flag 4 -
  which nothing sets - changes it.
- **Didn't build:** dropping 0Bh from the colour chunk's arm (as `4 |
  1Bh`); not rewritten.
- **Made-up black chunks have no body:** 5247B reads nothing of a 0Dh
  chunk, so a body puts the reads out of step (the search then runs past
  the file's end for ever).

## Engine

`Defaults::answer` runs 51DCF for real when the front end feeds frames
(`Movie` hooks: the file opened where 6D13E says, the DAC read back and
set, each mouse read a fed frame); without a feed it stays a default.
`tests/engine_movie.rs`: AZURA.FLC plays under a feed, its frames reach
the screen, its palette the DAC, and a click past its text ends it.

## Left

- **The VID player and the intro (3A325, 3AF3F, 3B0B4; XnGine C0C8C..C1907):**
  not ported. Its data lives inside its own code segment (C1000..C14EF,
  locked with 994F0), it reads the file with int 21h itself, streams
  through two 4000h buffers, and plays audio blocks. A round needs the
  VID files from the CD directory (`ESdagger/arena2`, not the DAGGER
  dir's ARENA2) in both DOS models.
- 3A3CE (the new-game screens) belongs to the defaults-4 round.
- dagger-view: the movie shows through the Engine's feed like the
  message box; there is no intro to play until VID is ported.
