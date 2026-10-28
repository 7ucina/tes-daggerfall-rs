# Screens, round 9 (R46)

The conversation screen and the message box's other openers now run in
the port, compared with the original frame by frame over the whole
320 x 200 screen; the item maker runs its pick list for real.

No generator uses harness/smc.py (removed by the SMC audit).

## The conversation screen (src/talkscreen.rs)

14EA8 `frame`, 15176 `draw`, 16E61 `log`, 16F74 `head`, 160D0
`scroll_up`, 1612F `scroll_down` (16B5A, the face, is inlined).

- **The frame:** while talking (14AE8 with 0), the screen comes back
  from the kept copy [19658C], or from the background [195BE8] to be
  drawn afresh ([1966B3]). The arrows scroll the list one row
  ([142350] up, [142358] down) or ten ([142351], [142359]). Escape with a
  category or the answers up spins (15F5C) and ends the conversation
  (15F4E, converse.rs `end`); escape still held asks a redraw, spins
  (14FCE) and puts the answers up. Then, with no pick list ([1940D4]
  bit 2) and a click (none held before), enter or escape, every button
  whose rectangle strictly holds the mouse (signed words, read afresh for
  each) sounds CBh and runs its handler with its number: 10..16 only for
  one who refuses to talk, and button 0Fh (the list) only without a
  click.
- **The drawing** (rand() kept, the dice seeded with [1965C8] meanwhile):
  - the name centred at (D5h, 35h) - a kind-4 faction's own (+3), else
    the person's (8B48B, a hook);
  - the face (40h x 40h at 77h, 41h) and the log's lines from [1965B4]
    (bit 7 of a line's first byte draws it in 60h, else 91h; leading
    spaces skipped; 7 rows apart from 42h until a row at or past B8h);
  - a fresh heading (1710E), [196578] cleared, the chosen tone's button
    filled in F4h, the tone picture TALK02I0.IMG at (4, 1Ah);
  - on a page other than 0 the chosen category's tab copied back from the
    background, then the page's rows of TALK03I0.IMG (6Bh wide, 42Eh
    bytes a page) over the page's rectangle;
  - category 3: the work record 1C2Bh (kept at 196620) and the tone's
    1C2Ch question; page 0: the news (1889E) and 1C3Fh, or 1C2Ch with a
    news entry chosen; page 1: the "where is" answers (18172) or the
    topics (17179, then 1C39h when any were listed); each question laid
    out as the heading (86h..F5h) and drawn (16F74 at 7Dh, 0Ah);
  - the screen kept, the redraw flag cleared, the dice put back.
- **The tone** is read as each question is asked: a chosen row's text is
  copied to 196620 + 41h x row (converse.rs `list_row`), and a long one
  runs over [1966B2]. (The first port read it once up front; the original
  then asks for record 1C4Ch, "Bad DAGTEXT number".)

### The vectors (harness/gen_talkscreen.py, tests/talkscreen.rs)

700 cases (560 random, 140 aimed); all exact: 684 ok, 16 faults.

- **Each case:** TEXT.RSC opened once before the cases; the game's
  fonts; the pictures on the heap (TALK01I0/02I0/03I0.IMG, a face from
  TFAC00I0.RCI, the kept screen random); the log laid out from random
  texts (17055, 16B91 for real); a faction tree with some of the news's
  factions; a world block and a topic list; the mode, redraw flag, page,
  category, tone, the list's window and choice, the keys and the mouse.
- **Aimed:** pictures freed or missing while drawing; enter with no
  click on buttons 0Eh / 0Fh; the list's window and the log's first line
  past 7FFFFFFFh; news choices past the list (the scratch block random).
- **Stubbed and logged:** 8B48B, 69938, 12B136, 2CE9E, and the buttons'
  handlers when called from the button loop (`unless` on the loop's
  return addresses: the frame's own calls of 160D0, 1612F and 15F4E run
  for real). The escape spins are code hooks.
- **Compared:** the screen, DGROUP, the colours, the scan codes, the
  heap, the mouse, the font's state, the scratch block, the case area.

### Mutants (src/talkscreen.rs)

102 mutants; 93 caught on the final vectors (the aimed streams caught 6 of
the first run's misses: pictures missing while drawing, enter without a
click, the signed list window and log line, a chosen news entry past the
list). The 9 missed are equivalent:
- escape in the button loop's condition: the spin before it has always
  let escape go;
- the heading's checked strcpy line: 16B91's own checked calls overwrite
  the site before anything reads it;
- the log's end (B8h, `>=`): its rows are 42h + 7k, never B7h or B8h;
- 16F74's five (its `n == 0` return, the `/ 7`, the `<`, the first line
  0, the end 2Dh): the heading is made afresh each draw (1710E), a
  question of a few lines, far under the 2Ch that fit.

## The message box's openers (src/msgbox.rs)

3F09F `open_record`, 3EDF4 `open_quest`, 3EEE0 `open_named`, with 3E8A8
`record_box`, 3EAB4 `file_box` and 3E942 `pages`.

- **3F09F:** unless a box is up: 80637 (a hook), the screen saved into a
  new block, font 4, kind 5's flags 4 (the answer cleared), then 3E8A8:
  the record from [195D6C] (3D412, flags | 8002h, the width [178A08]) laid
  out into [199654] (3DCF4, even with no record). A box too long for one
  page ([199650]) is shown a page at a time and not left up; one that
  fitted is shown and run (3F25E).
- **3EDF4 / 3EEE0:** the same through 3EAB4: [199764] notes the quest; the
  file is "%08d" of its number (+4) or its 8 characters at +6, ".qrc",
  opened (6CD6E) into [195D6C]. No record (3D412's quiet 0) returns 0 at
  once, the file left open and [195D6C] not put back. Else the file is
  closed, the record freed and [195D6C] put back as a signed word. 3EEE0
  makes a blank quest record (3Ch bytes) on its stack with the name at
  +6; the port keeps it at 3EFFA0h, where it lands when 3EEE0 is called
  from the top of the harness's stack, since its address goes to
  [199764].
- **3E942:** each page: the screen kept at [147954], the box up as kind 1
  (the mode pushed, 8, shown 1; the mouse read until let go), the kept
  screen put back, 425F2, the box's frame (3F358), 81425 and CDD81 (0)
  while the mode is 8; then the next page (3DCF4 from [199650], colour
  92h). The last page the same, the screen not kept again.
- **Not compared:** a missing QRC record with 3D412's quiet flag set
  (the file left open would make the DOS model's next handle depend on
  the cases before), and a quest file that doesn't open.
- **Not modelled:** a quest file that doesn't open. 3EAB4 then frees and
  returns stale stack words; the port stops there (a bound). The numbered
  form ("%08d") names no file the game ships, so it is never compared.

### The vectors (harness/gen_boxopen.py, tests/boxopen.rs)

600 cases: 3F09F, 3EDF4 and 3EEE0 over real records without expander
codes (TEXT.RSC; the QRC files of ARENA2), long ones often (38 cases page
through 3E942), and ids the file lacks. Results: 589 ok, 10 faults (all 3F09F
with an id TEXT.RSC lacks: both sides fault before the first frame), 1
bound (a TEXT.RSC record whose variant scan the port gives up, text.rs).
Aimed: kinds with high bits (10005h, FFFF0005h: kind 5), a [195D6C]
handle word past 7FFFh put back signed, [196279] held.
Kinds, styles, the events between frames and the stubs as gen_boxrun.
Every frame's whole screen is compared (CDD81's digest), then the screen,
DGROUP, the colours, the mouse, the scan codes, the heap and the scratch
block.

### The glyph bound (src/screen.rs)

The glyph's row bound (ROW_LIMIT, 20000 rows; only a height of 0 gets
there) counted rows over the whole run. A long book paged through a box
draws more than that in one run, so the port stopped where the original
went on. It now counts a call, as its comment said; gen_glyphs restarts
its count at each call of 12DC44 (its vectors are unchanged).

### Mutants (src/msgbox.rs)

53 mutants, 6 not applied (lines `shown` shares with 3EC2A's `open`,
already covered by boxrun); of the 47, 33 caught. The 14 missed:
- ten checked calls' and allocations' file lines (25Fh, 26Ah, 281h,
  293h, 296h, 2DFh, 2FDh, 300h, 301h, the alloc's): each is overwritten by
  a later checked call before anything reads it;
- the pages' extra clears of [196279] / [12AC00] (page() clears both
  first, after the mouse was read until let go) and 3EDF4's early
  [199764] (3EAB4 notes it again);
- 3EEE0's memset: the stack's record is all zero at each case's start
  (fresh), so only its +4 word matters and it is 0 either way. **Caught
  now** (fin2-d): that held only for the test. In the game 3EEE0's one
  caller (94FA8, a quest item's message, fall.c 73498) runs deep in a
  frame's calls, so the record lands on stack earlier frames wrote; the
  memset is what makes +4 (the quest number) 0 and the file the bare
  name's. gen_boxopen's aim 1 (40 cases, its own stream, after the 750)
  calls 3EEE0 with its record's 3Ch bytes left nonzero (+4 always), and
  catches all three mutants: the memset dropped, cut to 4 bytes, and
  started past +4.

### Mutants (other)

- itemmaker.rs, the switch to `clickscreen::run`: 2, 1 missed (carrying
  on with 0 after the pick list faulted: nothing after a fault is
  compared).
- screen.rs, the per-call row count: 2, both missed: no vector reaches
  the bound (no case draws a glyph of height 0). **Unreachable in the
  game** (fin2-d): the rows come from [12DA44], the current font's
  height, and the bound needs more than 20000 of them. Its only writer is
  12DB50 (`mov [12DA44], eax` at 12DB7A, the font's word at +2; the other
  54 occurrences of 0012DA44h in the image, each decoded as the
  instruction holding it, are reads: movsx/mov/sub/cmp/add/imul into a
  register), and
  the only fonts loaded are FONT0000..0003.FNT (12DB28 from 4ED36's four
  calls, fall.c 35450-35453; gameinit.rs `init`), whose heights are 11,
  14, 5 and 7 (FONT0004.FNT, never loaded, 6). A y clip returns before
  it would leave 0 rows. So no call reaches the bound.

## The item maker's pick list

itemmaker.rs runs 392AD for real (clickscreen.rs `run`). gen_itemmaker
opens the list in a quarter of the cases (7D24F with random strings,
PICK00I0.IMG loaded already) with the arrows and enter now and then
down. Its escape spins now call `flush_logs` first: a raw code hook's
line otherwise lands ahead of calls the native logging stubs buffered
(gen_clickscreen's spins have the same pattern; its vectors happen not to
show it).

## Remaining screens

- spell effects 8B080 (spfx.c), the icons 5D876, the damage video 2F992,
  3CA57 (sheet.c), 30D02 (qmisc.c), 76AF4, 3CFB9 (text.rsc)
- the travel map 9AC43 (its own round)
- the talk screen's button handlers (15CF9, 15BCA, 15E1E..15EB8, 15EE8,
  15F1E, 16192, 161C1, 161FA, 16228, 1625D; 17348 is converse.rs's) and
  the person's name 8B48B are still hooks.
