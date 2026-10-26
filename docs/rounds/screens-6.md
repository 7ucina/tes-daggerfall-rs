# Screens, round 6 (R36)

Three more whole screens are drawn for real and compared pixel for pixel
across the full 320 x 200 frame: the logbook, the bank and the book
reader. The generators run on plain unicorn, without harness/smc.py:
the SMC audit found smc.py was wrong (it dropped the running block
mid-execution) and that unicorn handles guest self-modification itself.

## book.c's line (src/book.rs)

The logbook and the book reader both draw text through book.c's line.
A line is gathered at 1903A4, and its length is the word at 190D64.
5A13D draws the line in [12B508] with a 9Ch shadow:
- at the pen ([142928], [14292C]), through 7CA1F;
- or centred on A0h when [190D66] is set, through 7CA85.

5A13D then empties the line and clears the centring. The length word
lies right after the 9C0h-byte buffer. A longer line therefore writes
into its own length, as it does in the original. The port does the same
reads and writes in the same order, and the generators aim at lengths
near 9C0h and past 7FFFh.

## The logbook (src/logbook.rs, tests/logbook.rs)

- **6A75C `frame`.** Opening is 6A683, a hook. The frame copies the
  background to the screen (A1023) and draws the entries. A key goes to
  6A852, a hook. A held button, with [196279] clear, runs the handler of
  each of the four buttons at 186DF0 that the mouse is strictly inside.
- **6ADDB `draw`.**
  - The pen starts at (1Eh, 19h), not centred, in font 4.
  - Drawing starts at the entry [1A3FA0] (6AE87 `entry`). Entries sit
    20000 bytes into [195C44]; an empty string after an entry ends a
    paragraph, adding 8 rows.
  - It draws while the entry index is below [1A3FA8] (signed) and the
    pen is no lower than A0h.
- **6A907 `line`.** An entry's codes:
  - 01h draws the line;
  - F7h names a picture (5A1C8, a hook);
  - F9h draws the line, then selects a font;
  - FAh sets the colour;
  - FBh sets the pen's x;
  - FCh draws the line and starts a new one; FDh does the same,
    centred. Past the page's foot it stops.
  - 0 ends the entry. After that, as at a stop, the pen moves down one
    line.

harness/gen_logbook.py produces tests/vectors/logbook.txt: 675 cases,
all exact (636 ok, 39 fault).
- **Random (600).**
- **Aimed (75):**
  - the background or the entries at the top of memory;
  - the line's length near 9C0h and past 7FFFh.
- **Compared:** the calls, the screen, DGROUP, the colours and the heap.
- **Not modelled:**
  - **A negative first entry.** 6AE87 counts it down through 4 billion
    entries, so the generator keeps it between 0 and two past the count.
  - **An unloaded font after F9h.** 12DB50 then ends the game. The
    entries use fonts 0..4.

## The bank (src/bankscreen.rs, tests/bankscreen.rs)

- **6BA50 `draw`.** It copies the screen saved when the bank opened
  ([1A4144]), then draws the BANK00I0 record. What follows depends on
  the page:
  - **The account:**
    - the balance (C5h, 13h);
    - the wealth from 7F349, run for real (CBh, 1Dh);
    - with a loan, what is owed (8Fh, 27h) and its due date. The date
      text comes from 4633F with [195BF4] swapped in for the expansion
      and is drawn at (77h, 31h).
  - **The houses:** the page's picture, then 6C55B. It draws eleven
    price rows from [1A413C], formatted with sprintf 175CEF, in F6h when
    selected and 92h otherwise, then the arrows lit or not.
  - **The ships:** the page's picture, then 6C692, one price row per
    ship.

  Both offer pages end with the selected offer's 3D view 6C29B, a hook
  (XnGine's model renderer).
- **6B6BB `frame`.**
  - Hooks: open (6B376) and close (6B510).
  - Buttons: the page's range of buttons at 186E24. The account's are
    0..Bh, the houses' Bh..10h and the ships' 10h..13h. Each sounds CBh
    (69938, a hook) before its handler runs.
  - **Not modelled:** any other page reads its button range from stale
    locals. The bank itself only ever sets pages 0..2.

harness/gen_bankscreen.py produces tests/vectors/bankscreen.txt: 675
cases, all exact (648 ok, 27 fault), plus a stream of 37 cases with the
houses' first row past 7FFFFFFFh (712 in all).
- **Inputs:** a chain of objects with letters of credit, loans, and the
  house and ship offers.
- **Aimed (75):** the saved screen, the background, the page's picture,
  the arrows or the account at the top of memory.

## The book reader (src/book.rs, tests/bookread.rs)

- **59F24 `page`.**
  - It seeks the open book ([199D5A], a word) to the page's offset in
    [199C6C] and reads 16000 bytes into the work buffer. Both calls run
    for real through the DOS model.
  - It draws in font 4 from (0Ah, 14h) in 91h. F6h ends the page.
  - 00h draws the line and moves down by the tallest font the line used.
  - F9h draws the line without ending it, so bytes past the line's
    length are drawn too, as in the original.
  - FDh centres the line; F7h, FAh and FBh act as in the logbook.
- **5A337 `back` and 5A375 `on`** turn the page with sound CDh.
- **59C84 `frame`.** While a book is open it:
  - sets [1940D8] bit 4;
  - draws the background and the page;
  - handles a pending jump past the book's end;
  - closes the book on a key (59E2B, a hook);
  - turns the page on Page Up / Page Down (7D068 edges);
  - runs the four buttons at 185BE4, each sounding CBh before its
    handler.

harness/gen_bookread.py opens BOK00000..5 once. It uses their real page
tables plus offsets past the end. The aimed cases put the work buffer or
the background at the top of memory, or read a short last page near the
top with no F6h, so the parse runs into the top. Compared: the calls,
the screen, DGROUP, the colours, the heap and the work buffer.

712 cases, all exact. Of the 675 random and aimed cases, 646 are ok and
29 fault. The aimed stream that reads past a book's end into the top
of memory faults 17 times out of 19.

A further stream of 37 cases sets the centring word's high byte and
uses pages below 0. Before a page below 0 it seeds the two offsets
that precede the table.

**Not modelled:**
- **An unloaded font after F9h.** 12DB50 ends the game, and under the
  emulator the original runs on until the budget is spent. The memory
  at the top is filled without F6h or F9h.

## Mutants

| Code | Mutants | Missed | Missed mutants (all equivalent) |
| --- | --- | --- | --- |
| logbook.rs | 42 | 1 | Clearing the line's length after an FCh line's flush: 5A13D has already cleared it. Three mutants first written with `=>` in a `match` arm were rerun with `@@` and caught. |
| bankscreen.rs | 51 | 2 | The house row's y taken as an i16: (row - first) x 7 + 26h stays below 7FFFh. The due date's expansion failing (`?`): 4633F fails only at a fault, and after one the original has stopped. The signed row compare and the down arrow's compare were caught once the first-row-past-7FFFFFFFh stream was added. |
| book.rs | 49 | 1 | The tallest font compared unsigned: real fonts are under 8000h rows. The centring word read as a byte, and a page below 0 read unsigned, were caught once the words stream was added. |

## Remaining

- **Frames not ported in this round:**
  - **Trade (685EC).** Its frame is the haggle's state machine. It uses
    the FPU, the message box and the amount entry; it draws nothing of
    its own.
  - **The travel map (9AC43).** It reaches nine unported routines:
    - 9D764, the region labels;
    - 9D5AC, the zoomed map;
    - 9C00A, the travel dialog;
    - 9BAC1, the hover;
    - CDD6C, XnGine's palette blink;
    - 1532B4, XnGine's lines;
    - 9CACB and 9C73D, the find-a-place prompt;
    - 9CC3F.
  - Still listed from screens-5: 56004, 8B080, 75968, 75BF2, 76826,
    75101, 5D876, 433DA, 2F992, 14EA8, 3CA57, 13C56, 30D02, 76AF4 and
    3CFB9.
- **Engine wiring.** The ported frames are not yet routed from the
  Engine's frame hooks: frame.rs still calls 6A75C, 6B6BB and 59C84 by
  address. The same is true of the charsheet and spellbook frames.
- **Hooks still open:**
  - 6A683, 6B376 (open);
  - 6A852, 6B510, 59E2B (close);
  - 5A1C8, the picture loader;
  - 6C29B, the 3D view;
  - the buttons' handlers.
