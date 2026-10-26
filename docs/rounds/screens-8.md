# Screens, round 8 (R42)

Five more frames are drawn for real and compared pixel for pixel across
the full 320 x 200 frame:
- click.c's three screens: repair, the daedra's and the generic menu;
- the pick popup a shelf of books is chosen from;
- the rumour ticker.

Nothing here uses harness/smc.py; the SMC audit found it was wrong and
removed it.

## click.c's screens (src/clickscreen.rs `frame`, `close`)

| Screen | Frame | Picture | Mode | Buttons | Close |
| --- | --- | --- | --- | --- | --- |
| Repair | 75968 | REPR01I0.IMG | 1Ah | 4 at 1875C0 | 75A75 |
| Daedra | 75BF2 | DAED00I0.IMG | 1Bh | 4 at 1875F0 | 75CFF |
| Generic menu | 76826 | GNRC01I0.IMG | 1Ch | 3 at 187620 | 76952 |

- **The frame:** the opener (building.rs; asked with 0) says whether the
  screen is up. Up, its picture [195BE8] is copied at its own x and y
  (144F68; the header's words zero-extended). The menu then centres its
  title [1A4C80] at (9Fh, 46h) in 91h with a 9Ch shadow (7CA85).
- **Escape** (the scan code [142309] itself, not 7D068's latch) closes it.
- **The buttons:** with a button down ([12AC00]) and none held from
  before ([196279]), every button whose rectangle holds the mouse runs
  its handler. The edges are out (strict compares, signed words), and
  the loop does not stop at a match: the mouse is read again for each.
- **The close** is each screen's own last button too. It runs for real
  from either place:
  - repair and daedra spin on escape (75A83, 75D0D), then wait out the
    buttons (12B136);
  - the menu waits out the buttons first, then spins on escape (76970);
  - the picture is freed (lines 37Bh, 3BDh, 55Ch of click.c; 97979797h
    written) and [196274], [196272] cleared.

## The pick popup (src/clickscreen.rs `open`, `run`, `popup_frame`)

- **7D24F `open`:**
  - PICK00I0.IMG is loaded into [195AFC] once (6CB53).
  - It is centred on (A0h, 64h) by its width and height, each shifted
    right once as unsigned words. x, y, w and h go to [195F40],
    [195F3E], [195F42] and [195F3C].
  - The list at 195FF8 is set up (8CA9A) with:
    - the rectangle (x + 19h, y + 1Ah, 8Ch, 49h);
    - the up arrow (x + B3h, y + Bh, 8, 9);
    - the down arrow (x + B3h, y + 6Dh, 8, 9);
    - the bar (x + B3h, y + 16h, 9, 53h);
    - the colours 92h, 92h, F4h, 72h;
    - not drawn.

    The decompiler writes these offsets from the half sizes (B9h is
    A0h + 19h); the port writes them from x and y, as the disassembly
    does.
  - Each string is added with value 0 (8CCC8, sorted with [1940D8]
    bit 0) until an empty one.
  - [1940D4] bit 2 is set.
- **392AD `run`:**
  - The picture is copied at the signed words.
  - Escape returns -2. On the spell maker's popup ([195B7C] = 3817F) it
    first marks the effect slot [178A0A] + 2 x [195F30] (a signed word)
    unused with FFh.
  - Otherwise 8CFE6's answer less one, as a signed word, is the entry
    chosen when it is 0 or more.
  - Either of those clears bit 2 and frees the list (8CF0E).
  - Anything else draws the list (8D497) and returns -1.
- **75101 `popup_frame`:** it does nothing without a handler [195AE4].
  - With bit 2 set and an answer other than -1, a chosen entry runs the
    handler with it. Then the handler and [1A4C9C] are cleared.
  - Otherwise, with [1A4C9C] set, the shelf goes back (74C10,
    building.rs `put_back`) and the flag is cleared.

## The rumour ticker (src/ticker.rs)

- **13D2D `start`:**
  - the old block [178E54] is freed (rumor.c line 34h);
  - the text is kept there to free later only with [1940DA] bit 3,
    which is then cleared;
  - [196474] gets the text and [196470] gets 140h.
- **13DB6 `stop`:** frees the block (line 3Eh) and clears both.
- **13C56 `frame`:**
  - In 92h it copies (A1023) the characters that fit: (140h - x) / 4,
    signed and rounded toward 0, at most 50h.
  - It ends them with a NUL and draws them at (x as a word, 8Ch).
  - x moves 2 left.
  - Once -x is greater than the first character's width (5A442), that
    character is passed and x moves right by its width.
  - At the text's end the ticker stops.
  - A count below zero (x past 143h) makes the checked copy fault, as in
    the original.

## The vectors

harness/gen_clickscreen.py produces tests/vectors/clickscreen.txt,
checked by tests/clickscreen.rs.

- **Cases:** 1050: 900 random and 150 aimed (see Mutants). All exact:

  | Kind | Cases |
  | --- | --- |
  | Repair | 152 ok, 3 fault |
  | Daedra | 137 ok, 3 fault |
  | Menu | 152 ok, 5 fault |
  | Popup | 276 ok |
  | Ticker | 307 ok, 15 fault |

  The screens' faults are the aimed ones up with a freed picture.

- **Compared:** the screen, DGROUP, the colours, the scan codes, the
  heap, the mouse and the font's state.
- **Openers:** the screens' openers run first, their calls not logged.
  7D24F runs as part of the popup case, its calls logged.
- **Stubbed and logged:** 6CB53 (the real pictures, each in its own
  64K), 12B136 (the buttons let go), the buttons' handlers, and the
  popup's handler 74ABA.
- **Spins:** the escape spins are code hooks that let escape go.
- **Coverage:** every handler and close is reached; 26 popup choices
  are made.

## Mutants

| File | Applied | Missed |
| --- | --- | --- |
| src/clickscreen.rs | 87 | 5 |
| src/ticker.rs | 28 | 1 |

All six survivors are equivalent:
- **`close`:** freeing without the FREED check. A picture of 97979797h
  faults in the frame's copy before any close can run.
- **`open`:** the list words taken unsigned. 8CA9A keeps only their low
  words.
- **`run`:** escape returning -3, and the chosen entry taken from -1 up.
  8CFE6's answer less one is -1 only for an entry whose order word is
  FFFFh, and the popup's lists hold far fewer.
- **`popup_frame`:** a choice taken above -2. `run` gives only -2 or 0
  and up there.
- **`start`:** 13D2D's free line 34h. The frame's copy (A1023, line 23h)
  sets the checker's line again right after.

The aimed cases that catch the rest:
- the picture's x, y and height words just below 10000h (drawn
  partly on screen when signed);
- screens up with no picture, 0 or freed;
- a popup picture wider than the screen;
- the maker's slot just below 10000h, with escape;
- [195ADC] set;
- the ticker's x at 141h..143h;
- [188AAD] 1 and the line buffer's old bytes seeded;
- 13D2D run first in a third of the ticker cases.

## Remaining

- **Talk 14EA8:** its draw 15176 needs 16B5A, 16E61, 16F74, the
  scrolls 160D0 and 1612F, and a conversation set up as gen_talk does.
  Most of the logic (converse.rs) is ported. Not done.
- **The message box's other openers** 3EDF4, 3EEE0 and 3F09F lay
  TEXT.RSC records out through 3EAB4 and 3E8A8, which aren't ported.
  Not done.
- **The item maker** still reaches 392AD by a hook; `clickscreen::run`
  is now the port of it.
- **Screens still drawn only through hooks:** 8B080 (spfx.c), icons
  5D876, damage video 2F992, talk 14EA8, sheet.c 3CA57, qmisc.c 30D02,
  76AF4 and 3CFB9.
