# Screens 13: the book's text-page routines, the questionnaire's film, the name entries

STATUS: done. Each routine below has a port, a generator against the
original and a bit-exact test (faults included), and the Engine routes
it.

## book.c (src/book.rs; gen_bookbits, tests/bookbits.rs; gen_bookread)

- 5A1C8, a page's picture (after F7h): book.c's sprintf (line DAh) of
  "books\name" into 1903A4 (the line being gathered), loaded by
  6CB53(that, 0) into the next slot of 199C2C. The count [199D5E] is
  stepped and its old value sign-extended: there is no bound (kept).
- 5A3BC, the second button (the jump to a page): [12B508] 92h, the
  prompt [17D1E6] ("%s : " and the field's codes) sprintf'd (line 10Ch)
  into [195C44] + D6D8h with a 0 one past its end, the box 3EC2A(text,
  2), the number field 8C4E4 at the page shown + 1, [190D68] 4.
- Engine: both answer by address on Screens (engine.rs, beside 59B7B /
  59E2B): the picture is loaded for real through 6CB53's load_file.
- "Pixel-exact with real books": gen_bookread now runs 5A1C8 and the
  5A3BC button for real inside the frame 59C84 on the six real books
  (6CB53, 3EC2A and 8C4E4 recorded), and tests/bookread.rs runs the
  ports there. The vectors were regenerated (712 cases; 7 picture loads,
  25 jump prompts). None of the 91 real books has an F7h picture, so the
  pictures come from the random work buffers.

## pflc.c's film 51B3E (src/pflc.rs film; gen_flc, tests/flc.rs)

- The questionnaire's film, unlike 51DCF's movie, has no text. It
  returns 1 when the file doesn't open. Otherwise: +2Ah is set to FFh,
  the button's release is waited for (12B136 while [12AC00]), then
  XnGine's key release CE92C (the new FlcHooks::keys_up, nothing by
  default). A movie of over 100h frames plays 10h fewer (kept). Each
  frame is stepped (523C1) and shown (51CF9), then held its ticks. A key
  ([142307]) or either button ends it with 1 (522B7, CE92C). Passes of
  0 play one frame fewer and end with 1. Counted passes that run out
  end with 0 (+2Ah FFh again). FFh loops back to the second frame.
- gen_flc has a fourth stream (75 film cases: ok 0, ok 1, faults; a
  record cleared with flags 10h or random flags and passes, long button
  scripts so passes can run out). The test's case count is 1050.
- Engine: enginequiz.rs's film plays it for real when the front end
  feeds the frames. It uses engine.rs's Movie hooks (now pub(crate)) on
  a cleared MOVIE_REC with the flags 10h. Without a feed it still goes
  by address, as before (no ticks would pass).

## spells.c's name entry 37856 (src/spellmaker.rs name_entry)

- The prompt [17D1F6] is sprintf'd (spells.c line 2E8h) into [195C44] +
  D6D8h with a 0 one past its end. Then the text field 8C566 is set up
  on [178A0A] + 2Fh (the work spell's name), 18h long, and the prompt
  goes in the box 3EC2A(text, 2).
- Engine: enginelast.rs routes 3_7856 (via `Small`). The spellmaker's
  dispatch already sends it there by address through `button`.
- %sp in text.rs is still unported: as a text handler, 37856 returns
  3EC2A's EAX.

## parse.c's 1hn 49DD4

- Ported by quests-3 (text.rs, in text_ported.txt), which landed on
  master during this round; this round's own port of it was dropped
  before the merge.

## Checks

- quick-loop tests: flc, bookbits, bookread, and the text and quiz tests
  above (spellmaker, question, creation, intro).
- Mutation (tools/mutate.py): pflc.rs 13 mutants, 1 missed: the 10h
  taken off a movie of over 100h frames. No movie reaches it: the real
  ones have 14 frames and the made-up ones fewer than 6. book.rs 11/11
  (bookbits, bookread), spellmaker.rs 5/5 (bookbits).
