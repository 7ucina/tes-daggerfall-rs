# Screens, round 5 (R34)

Two more whole screens are drawn for real and compared pixel for pixel,
across the full 320 x 200 frame: the spellbook and the character sheet.

## The pick list: run, input, drawing, line (src/picklist.rs, src/screen.rs)

- **7D53F `picklist::run`.** If [1940D4] bit 0 is set and escape or the
  right button (bit 1 of [12AC00]) is down, it clears bit 2 of [1940D4],
  frees the list (8CF0E) and returns -2. Otherwise it takes 8CFE6's
  answer less one, as a word: if that answer is not negative it clears
  the bit, frees the list and returns the answer. Otherwise it draws the
  list (8D497) and returns -1.
- **8CFE6 `input`.** With no button held and no key it returns -1.
  Otherwise it checks, in this order:
  - *Enter, or the mouse on the list:* the row under the mouse (the
    font's height plus 1 per row, counted from the first entry shown) is
    selected. With enter, or a button let go, and bit 80h of the entry
    clear, it returns the entry's order word (+2) plus 1; otherwise -5.
    The order word's high half is the entries' address: only the low
    word counts.
  - *The arrows,* down then up, by key or mouse (the rectangles' right
    and bottom edges count). They step at most once every four BIOS
    ticks ([46C] against [1A9AB4]) and keep the selection in sight. Down
    returns -3, up -2. A blocked arrow falls through to the next test.
  - *The bar:* a drag sets both the first entry shown and the selection
    from the mouse's height, clamped to entries less rows, and returns
    -4 if that moved the list.
- **8D497 `draw_list`:**
  - A drawn list's two pictures are drawn (144ED8).
  - The thumb is filled in [+4], unless the bar's x is 0. It is bevelled
    in 7Bh on the left and bottom, 70h on the right and top. Its top is
    a word.
  - Each entry, while its row fits the list's height less the font's
    height:
    - copied to a 50h-byte buffer (A0AD9);
    - cut to the width (8D45A `fit`);
    - shadowed in 9Ch (in 0 for the selected entry while [1A9AF3] is
      set);
    - drawn in [+1], or [+2] for an entry with bit 0, or [+3] for the
      selected one.
- **CE4FA `screen::line`.** Unclipped, rows 140h apart. A vertical line
  is drawn from its upper end and a horizontal one with `rep stosb`.
  Others use Bresenham, with the ends swapped so the line runs left to
  right, and a 45-degree line takes the shallow loop. CE4FA keeps the
  ends, the two steps and the loop's address at CDE33..CDE4B, in its code
  segment; the port writes them too and the test digests them.
- **Not modelled:** a text of 50h bytes or more (one that runs on into
  the next entry) overruns 8D497's stack buffer onto its locals. The
  generator keeps every text ended inside its entry.

`screen::fill` now stops a row at its first fault. A row as wide as
memory used to take minutes to write nothing; the result is unchanged.

harness/gen_pickrun.py produces tests/vectors/pickrun.txt, checked by
tests/pickrun.rs: 1360 cases, all exact (1326 ok, 34 fault).
- **Random (1200):** 679 run, 251 draw, 164 input, 266 line.
- **Aimed (160, their own stream):**
  - the bar at x 0 or y 0;
  - the thumb's top past 7FFFh;
  - as many entries as rows, scrolled, with the mouse on the bar;
  - an arrow key with the selection at the edge of the rows shown;
  - 45-degree lines.
- **Compared:** the result, the screen, DGROUP, the colours, the heap,
  the list record and CE4FA's variables.

## The spellbook's whole frame (tests/spellframe.rs)

harness/gen_spellframe.py produces tests/vectors/spellframe.txt. The
frame 4193C runs with every drawing call real on both sides:
- the book's picture (SPBK00I0 or SPBK01I0.IMG, 144FB4);
- the points (7CA1F);
- font 4;
- the pick list 7D53F, with the book's geometry and colours as 42112 sets
  them up and the "cost name" entries in an A00AF block;
- the page 41E7D, using MASK04I0.IMG's element and target pictures and
  ICON00I0.IMG's icons.

Only 417C8 (open) is stubbed. The input browses (mouse, buttons held,
arrows, tick, editing flag). Choosing, leaving and the button presses
are tests/spellbook.rs's.

600 cases, all exact (571 ok, 29 fault). Compared: the screen, DGROUP,
the colours and the heap.

## The character sheet (src/charsheet.rs, tests/charsheet.rs)

- **CB552 `shade_copy`.** INFO00I0.IMG, headerless, goes over the whole
  screen with the rows end to end. A byte above 0Fh is drawn as it is;
  the others darken what is already there through row 14h of the table
  at [136915].
- **3B6CF `texts`** draws, in this order:
  - the name, the class name ([195BEC] + 1Ch), the level, the race (the
    table 17CBF3);
  - the gold and letters of credit (7F349);
  - health and fatigue, centred;
  - the eight attributes, centred on the attribute buttons, in F0h below
    their maximum and 60h above it. While points are being spent
    ([1940D9] bit 4), the values at +30h are both value and maximum;
    otherwise strength gets [195A08];
  - the doll's figure, from [195B64];
  - the encumbrance (4A3EC / 4, 801A4);
  - **3C81C `points`:** while points are being spent, CUST09I0.IMG and
    the points left.
- **3B59E `frame`** (SheetHooks: open, doll, close, sound, button). It
  draws the background, the doll at (0, 0), font 4 and the texts. A key
  closes the sheet. A click strictly inside one of the 23 buttons at
  17B506 sounds CBh and runs the button's handler; the first twelve are
  skipped while points are spent.
- **3BDB0 `skills`, a skill button's list:** three skills of the class
  record from +10h + first, or six. For each:
  - 3C010 `row`: "FAh name FBh value % FBh attribute FCh", in 60h if the
    skill was raised (3C3A8 `raised`), else 91h;
  - if hand-to-hand is among them, its damage;
  - the last byte is cut;
  - the sheet is drawn again under the list, then CDD81 (1), and the
    list goes to the message box 3EC2A (1) at width FAh (both hooks).

harness/gen_charsheet.py produces tests/vectors/charsheet.txt. 3B1F3 is
stubbed. The doll runs for real with its files loaded from ARENA2 (as in
gen_doll), the fonts are real, and the player, class, items and object
chain are random. The cases:
- **Random (400):** the frame.
- **Aimed (40):** faults from the background, the shading row, the class
  record or the points picture at the top of memory, and background
  bytes 0Eh..10h.
- **Skill lists (120):** first and six as words with high bits, and
  [199644] left set.

560 cases, all exact (frame 423 ok / 17 fault, skills 77 ok / 43 fault).
Compared: the calls, the screen, DGROUP, the colours, the heap, the
doll's buffer, the background buffer, the click mask and the list
buffer. Not compared: the doll's stack copy, which gen_doll digests.
Here the texts' calls after the doll reuse that stack.

## Mutants

| Code | Mutants | Missed | Missed mutants (all equivalent) |
| --- | --- | --- | --- |
| screen.rs, `line` | 18 | 2 | `n < 0` and `dy < 0` against `<= 0`: a zero length is handled first. The 45-degree mutant missed at first and was caught after its aim. |
| picklist.rs | 67 | 4 | The down step's `u27 < count - rows` (the selection can't reach first + rows there). The up step's `u27 != 0` (the selection would be below 0). The bar clamp's `>=` (t is the same either way). The scroll's `u25 > u2B` on the down arrow (with count = rows, nothing can follow). Five misses were caught after the aims. |
| charsheet.rs | 70 | 7 | The shift's `- 20h` (shl is mod 32 on both sides). The row's sign extension (its only caller passes bytes). The memory checker's site lines and values at 147h/149h/15Fh (overwritten by the doll's before anything reads them). The fault early-exit in `shade_copy`. `shade_copy`'s `?` in the frame (after a fault, the run's writes are undone and its calls dropped). The `>= 0Fh` mutant and two of the skill-list mutants were caught after their aims. |

Two mutants first written with `=>` inside a `match` were rerun with
`@@` and caught.

## Remaining

- **Per-mode frames still drawn only through hooks** (from gen_frame's
  table):

  | Address | Screen |
  | --- | --- |
  | 56004 | the item maker (itemmakr.c) |
  | 59C84 | the book reader (book.c) |
  | 6A75C | the logbook (logbook.c) |
  | 6B6BB | the bank (bank.c) |
  | 685EC | trade (trade.c) |
  | 9AC43 | the travel map (travel.c) |
  | 8B080 | spfx.c |
  | 75968 | click.c's Daedra summoning (DAED00I0) |
  | 75BF2, 76826 | click.c's other screens |
  | 75101 | click.c's book (BOK%05d.TXT) |
  | 5D876 | the icons (icons.c) |
  | 433DA | options (options.c) |
  | 2F992 | the damage video (damage.c, ANIM0012.VID) |
  | 14EA8 | talk (talk.c) |
  | 3CA57 | sheet.c |
  | 13C56 | rumours |
  | 30D02 | qmisc.c |
  | 76AF4 | — |
  | 3CFB9 | text.rsc |

- **The message box 3EC2A itself.** It is modal: it saves the screen,
  then waits on input around 3DCF4, which is ported.
- **From screens-4:** C0700's other callers, and 93BD9 (the third
  item-picture routine).
