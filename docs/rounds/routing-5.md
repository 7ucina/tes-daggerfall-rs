# Routing, round 5 (R65)

On top of routing-3.md and routing-4.md. All changes are in
harness/gen_frame.py (PART 1's modes block and one bound) and
tests/vectors/frame.txt; frame2.txt and mainloop.txt regenerate
byte-identical. The first 790 lines of frame.txt are unchanged.

## The conversation's budget overrun (14EA8 back in the modes block)

Not a port divergence. Two causes, both the case's set-up:
- The conversation draws the person's name, 8B48B's answer. The case
  queued none, so the answer was 0 and the name was low memory: 64K of
  bytes drawn as one line, about 250M instructions in the original
  (HANGPROBE: "budget", it faults within another 22M). The port's text
  is faster, so it finished inside the budget the original overran. The
  log's table (1965A8/1965B4/196588) and the heading's lines
  (196570/1965D8) were the pool's words too: 800h-byte lines of random
  memory.
- The rest of the overruns were glyphs of height 0 (fonts the case's
  state leaves unloaded): XnGine's glyph loop 12DCF8 draws rows until a
  write faults. The port already stops at the 20001st row of a call
  (screen.rs ROW_LIMIT, as gen_glyphs.py); gen_frame.py now stops the
  original there too (`bound.count(e, 0x12dcf8, 20_000,
  reset_at=0x12dc44)`).

The talk case now queues the name (MODE_TEXT) and sets the log and
heading tables over the case's text, its faction record (196590) a small
record whose first byte is 0 or 4 (4: the name is the record's own +3).
With the glyph bound, every one of the block's 17 `hang` lines (talk's
and the others') is a `bound` line now, state and calls compared:
frame.txt has no hang lines left (20 bound, 191 exit, 297 fault, 522
ok).

## Other aims in the modes block

- Level-up (3CFB9): routing-4's case wrote the level at the player
  object's +43h; the level is its block's (+47h) +43h. Fixed, and the
  per-frame mode/[19626F] draws lean to the level-up's own (0, 10h).
- Spellmaker: in 70% of its cases a spell record (178A0A) at MODE_TEXT +
  100h with up to three effects, the settings page shut (19962E) mostly,
  the menu slot none or one, and the mouse on a button's centre (17B23F)
  or a slot's row; now and then the record at the top of memory (a
  fault inside 37014).
- The court's picture now and then at the top of memory (a fault inside
  2118B).
- A spell's pending step 8B080: the Recall anchor's words (1A99F8..),
  the end of 18DE14's 30h bytes, [196269], the anchored word 0/1/2 and
  the mouse on the popup.
- The kind list leans to level-up and the spellmaker (two more entries).

## Mutants

src/frame.rs routing (tests/frame.rs), 38 mutants, three passes over
the vectors as they grew:

| pass | caught | missed | didn't build |
|---|---|---|---|
| routing-4's vectors | 23 | 13 | 2 |
| + talk in, name, spellmaker/level-up aims | +3 | 10 | |
| + level fix, weights | +2 | 8 | |

Caught now that routing-3 missed: the conversation 14EA8, the item
maker, the magic-item list, click.c's four, the panel, the ticker,
level_up, timers, training, pictures, pending, 37740 (the spellmaker's
key let go), its message F09F and sound 69938.
The two that didn't build swapped click.c's screen kinds between arms;
dropping each screen from the frame's list is caught instead.

Still missed (8):
- the three `guard`s (spellmaker, court, quest start): no case faults
  inside them while the routine still returns Some; the quest start
  4C242 runs in no mode case at all.
- the spellmaker adapter's notice EC2A (no spellbook when buying), list
  7D24F, pick 39C09, cursor 12B49E and menu 7D62B: the spellmaker cases
  with a record mostly end before its clicks (exit/fault in the frame's
  earlier stages); unreached, not equivalent.

src/framemisc.rs `pending` (8B080; tests frame, framemisc): 24 mutants.
15 caught, 9 missed (two mutants first written with truncated text
were rerun whole). The aims above caught the Recall anchor's `inside`
for areas other than 2, the anchor block's last bytes cleared and the
return's argument order. Missed:
- dropping 8B080's own `[12B508] = 92h`: the frame wrote 92h there at
  stage 6Bh and nothing between reaches a case's state - equivalent in
  these cases;
- the region read as a word (needs [196269] set where the anchor is
  taken), `inside` read as a dword, the anchored word tested `!= 1`:
  reached by too few cases (the anchor needs step 1, the menu answer 1,
  mode not 8 and no earlier fault in the same frame);
- the popup path (the flags' bit test, `> -1`, the routine's argument,
  the step cleared) and the guard: no case's popup answers a row.

## Left

- The spellmaker adapter's five hooks and the three guards above need a
  spellmaker set-up that survives the frame's earlier stages (a real
  library and spellbook) - a gen_spellmaker-style session in the frame.
- `pending`'s popup path (a pick answered and its routine run) needs the
  popup's rows laid out under the mouse as clickscreen.rs reads them.
