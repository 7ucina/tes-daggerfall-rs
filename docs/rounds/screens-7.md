# Screens, round 7 (R37)

Three more screens are drawn for real and compared pixel for pixel,
across the full 320 x 200 frame:
- the modal message box, every frame of it;
- the options screen;
- the item maker.

The vectors were generated without SMC=1. The SMC audit found that
harness/smc.py was wrong, so nothing here imports it.

## The modal message box (src/msgbox.rs: `open`, `run`, `frame`, `close`)

- **3EC2A `open`** does nothing while a box is up ([196270] set).
  Otherwise, in this order:
  - it saves the screen into a new block ([19965C]) and selects font 4;
  - it copies the text and lays it out with 3D9B1. The flags are 8002h,
    or 8006h for kind 5, which also clears [196271]. The width is
    [178A08]. The work blocks are 2000h, or twice the text's length from
    1000h characters on;
  - 3DCF4 draws the layout into [199654], and the layout is freed;
  - the kind goes to [196270], the mode is pushed (7D0DA) and set to 8
    (shown 1), the held buttons are noted, the mouse is read, and the
    loop runs.
- **7D0DA / 7D12D `push_mode` / `pop_mode`** push and pop
  ([196272], [196274]) pairs at 1A53E8, with the depth as the word
  [1A5A52]. [19626F] holds the mode now on top (FFh with none).
- **3F71B `buttons`** draws one, two or three 20h x 10h pictures from
  BUTTONS.RCI ([195B90] + 200h x (picture - 1)):
  - one button at x 90h;
  - two at 70h and B0h;
  - three at 60h, 90h and C0h.

  The count is how many of [19608F], [196090] and [196091] are set
  before the first clear one. The y goes to [195F38]. With [1940D5]
  bit 40h it is moved as the box is moved (by its bottom [195F34]).
  3DCF4 now reaches it for real through `open`; tests/msgbox.rs still
  logs it.
- **3F89F `hit`** returns the first button whose scan code
  ([196033 + k], nonzero) is down. Failing that, it returns the button
  holding the mouse (strictly inside), if a mouse button is down and
  nothing is held from before. Otherwise it returns 0.
- **3F358 `frame`** runs while the mode is 8, or for kind 4. It draws
  the box transparent, centred, or by its bottom with bit 40h, in colour
  92h. Then the kind decides what closes the box:

  | Kind | What closes it |
  | --- | --- |
  | 1 | The countdown [195F2E] running out; [1940D5] bit 1 with neither the left nor the right button down; enter (7D068); a click once nothing is held. Each test runs only if the earlier ones failed. |
  | 2 | 8C5C9's answer (noted in [19966C]) being nonzero. |
  | 4 | [1940D5] bit 20h. |
  | 5 | Escape with [1940D4] bit 1; or a button, which sounds CBh, 6Eh and goes to [196271]. |

- **3F557 `close`** runs only with a box up:
  - it clears [1940D5] bits 1, 20h and 40h;
  - it frees the block, clears the kind and pops the mode;
  - it reads the mouse until the buttons are let go, then clears the
    held buttons and the mouse.
- **3F25E `run`** first takes the buttons as held. While the mode is 8,
  each frame:
  - puts the screen back from [19965C];
  - runs 4FF57 (0) when scan codes 1Dh, 2Dh and 2Ah are all down;
  - runs the box's frame, then 81425 and CDD81 (1);
  - runs 6987B every sixteenth frame of [1959AC].

  When the loop ends:
  - the BIOS ticks [46C] go to [195C40];
  - the saved screen is freed (FREED written);
  - the mouse is read until let go.

**harness/gen_boxrun.py** produces tests/vectors/boxrun.txt, checked by
tests/boxrun.rs.
- **Hooks:** 12B136 lets the buttons go. 8C5C9 answers from the case's
  list. CDD81 logs a digest of the whole screen, then sets the case's
  next event:
  - the mouse's buttons, x and y;
  - eight scan codes;
  - in the aimed cases, the held buttons [196279] (the input code
    between frames) and a y relative to [195F38].

  On the eighth frame CDD81 clears the mode, so a box nobody answers
  ends there.
- **Bounds:** bound.text, because a box code's operand byte can be `_`
  or `=`, and the expander collects a name from it.
- **Cases:**
  - Random (600): texts with the box's own codes, kinds 1, 2, 4 and 5,
    others, and words with high bits.
  - Aimed (120, their own stream): clicks by every button's edges with
    nothing held, scan code 0 down, the BIOS ticks, [196271] left set,
    and texts of FFFh, 1000h and 1001h characters.
- **Result:** 720 cases, all exact. Every frame's screen is compared.
  After the run, the test also compares the screen, DGROUP, the colours,
  the mouse, the scan codes and the heap.

## The options screen (src/options.rs)

- **4330A `open`** opens the screen when `forced` (a word) is set or,
  with no screen up, on escape (7D068). Escape is waited out first (the
  spin at 4333B). Then, in this order:
  - 7EE38 runs;
  - [187CA8] is set to 0 and the mode to 7;
  - OPTN00I0.IMG is loaded (6CB53);
  - shown is set to 1;
  - the screen is saved and 6B2E2 runs.

  It returns 1 while the mode is 7.
- **434F2 `close`** waits out escape (43500), then:
  - [187CA8] is set to 1 and the mode to 0;
  - the picture and the saved screen are freed;
  - shown is set to 0.
- **4359C `draw`** puts the saved screen back and copies the picture at
  its own x and y. Then it marks, in F6h:
  - each set check box (bits 0 and 1 of [195BF8]) with a 3 x 3 square at
    its button's right edge less 5, top plus 3;
  - each nonzero slider with a bar 3 high at x 5Bh:
    - the word +2 at y 40h;
    - the word +4 at y 48h;
    - the high byte of +0 at y 50h.

    Each bar is the value times 6Ch over 128, rounded toward 0.
- **433DA `frame`** runs only while the screen is open. It selects font
  4. Escape closes the screen; otherwise it draws. A click, with nothing
  held, on one of the ten buttons at 17B790 (inclusive rectangles) sounds
  CBh, 64h and runs that button's handler (the first match only).

**harness/gen_options.py** produces tests/vectors/options.txt, checked
by tests/options.rs.
- **Hooks:** the spins are code hooks that let escape go. 434F2, which
  is also a button's handler, runs for real when escape closes the
  screen.
- **Cases:**
  - Random (500): closed or opened first (4330A forced 1, or 10000h,
    which opens nothing); mouse on or by the buttons; escape;
    the settings.
  - Aimed (60): the picture or the settings at the top of memory, wide
    or negative sliders, and the picture's x, y and height words past 7FFFh (not its
    width, whose rows would read megabytes past the picture).
- **Result:** 600 cases, all exact (532 ok, 68 fault). Compared: the
  screen, DGROUP, the colours, the scan codes, the heap and the font's
  state.

## The item maker (src/itemmaker.rs)

- **55E35 `open`** returns 1 while a box is up over the maker ([19626F]
  0Ah under mode 8). Otherwise, with a kind, it opens the maker:
  - the kind goes to the word [190D68];
  - the game is unpaused;
  - [1940D8] bit 4 is set and bit 1 cleared;
  - the mode is set to 0Ah;
  - ITEM00I0.IMG, ITEM01I0.IMG and SPELLS.STD are loaded;
  - shown is set to 1;
  - 567CA `category` (0Fh) runs, then 55F0F `reset`.

  It returns 1 while the mode is 0Ah.
- **561D8 `close`** waits out escape (561E6). Then:
  - the game is paused again;
  - 97101 gives the object back if an item was being made;
  - the mode is set to 0;
  - both pictures are freed;
  - [1940D8] bit 4 is cleared and shown set to 0;
  - 4F3F6 runs.
- **562A1 `draw`** draws, in this order:
  - the category's tab (51h x 9, from ITEM01I0.IMG);
  - the gold (7F558, itoa);
  - with an item:
    - its name;
    - its gold (57CFB);
    - "points/capacity" (57AB4 and the word +3Dh, format 1756AE);
  - the item list 95D2C and the item's cell 934F6 (hooks);
  - in font 3, each chosen enchantment, positive on the left at x 0Ah
    and negative on the right at 6Ch, in 92h, or C1h for a preset. Each
    shows its type's name and, with a subtype, the subtype's name on the
    next row:
    - a spell name (57981) for positive types 0..2;
    - otherwise the type's table: 1857A1 for positive types, 1830E6 for
      negative type 0, 1858AB for other negative types.

    The rows are written to 190CEE and 190D02. The y is the row times
    [12DA44] plus 3Ch, as 16 bits.
- **56004 `frame`**, with the maker open:
  - runs 135E90, then shades the background on (CB552);
  - draws in font 4, then selects font 3;
  - with [1940D4] bit 4, runs the pick list (392AD). An entry, not
    negative, goes to the handler [195B7C] as its byte at work + FA00h,
    once escape and the mouse are let go, and the frame ends there;
  - otherwise escape closes the maker, unless the pick list answered -2:
    then escape is waited out (560F0);
  - with no pick list, a click with nothing held runs every one of the
    14h buttons at 185AF4 whose rectangle (exclusive) holds the mouse.
    Each sounds CBh, 64h and runs the handler with its number.

**harness/gen_itemmaker.py** produces tests/vectors/itemmaker.txt,
checked by tests/itemmaker.rs.
- **Hooks:** 561D8 and 567CA are also button handlers; they run for real
  from 56004's escape and from 55E35. The spell costs 3A0C0 are answered
  as gen_itemmakr answers them.
- **Cases:**
  - Random (400):
    - opened for real first (55E35 with kind 1, 2 or 10003h), shut, a
      box up over the maker, or one of mode 8 and [19626F] 0Ah alone;
    - a quarter of the opened cases keep the opening's own state;
    - the reset state starts random;
    - the choices and subtypes, a spellbook, the pick list's answers,
      the mouse on or by the buttons, and escape.
  - Aimed (40): the background, the tabs or the item at the top of
    memory.
- **Result:** 440 cases, all exact (372 ok, 68 fault). Compared: the
  screen, DGROUP, the colours, the scan codes, the heap, the mouse and
  the font's state.

## Mutants

| Code | Mutants | Missed | Missed mutants (all equivalent) |
| --- | --- | --- | --- |
| msgbox.rs (the modal box) | 69 | 6 | The lines given to `heap::release` (3B6h, 2CDh): they only name a bad free. 3F358's kind-4 test: `frame` only runs from `run`, under mode 8. Kind 1's `HELD = 0`: `close` clears it too, and the box always has a block. `<= 1000h` for the work size: 1000h characters give 2000h either way. The width unsigned: 3D9B1 compares it as a word. `HELD = MOUSE` before the mouse read: `run` sets it to 1 straight after. The scan code 0, button edge, [195F38] sign, ticks and [196271] mutants were caught once the aims were added. |
| options.rs | 50 | 4 | `/ 128` against `>> 7`: they differ only for a negative bar, whose fill runs to the top of memory either way. A slider of 1: its bar is 0 wide. The third slider's `& FF00h`: a high byte of 0 gives a bar 0 wide. The `return` after a handler: the ten rectangles don't overlap. The forced word, the font and the header mutants were caught after their aims. |
| itemmaker.rs | 96 | 5 | 567CA's `[1AA560] = 0`: 55F0F clears it again straight after (its other callers are buttons, hooks here). The left rows' memset of 1Dh bytes: its last byte is the right rows', set next. The two `[12AC02] = 0` around the pick list's handler: the second writes what the first did, and the handler is a hook. The 14h buttons' loop to 13h: the 20th rectangle is all zeros, and nothing is strictly inside it. The reset's sizes, the box-mode tests, the negative types and the font mutants were caught once the opening's own state, the half-box modes and the font and mouse digests were added. |

`=>` inside a `match` needs `@@` as mutate.py's separator; the three
button-x mutants were rerun that way and caught.

## Not done

- **Routing.** None of the three is wired into the Engine. Its 3EC2A
  hook still keeps the text, as the screens from rounds 5 and 6 do. The
  modal loop would wait there for input the Engine doesn't feed.
- **Item maker hooks.** The item list 95D2C and the item's cell 934F6
  are still hooks (invwin.rs has both behind its own hooks).
- **Remaining per-mode frames, still drawn only through hooks:**
  - 8B080 spfx.c;
  - click.c's screens: 75968, 75BF2, 76826 and 75101;
  - the icons 5D876;
  - the damage video 2F992;
  - talk 14EA8;
  - sheet.c 3CA57;
  - rumours 13C56;
  - qmisc.c 30D02;
  - 76AF4;
  - text.rsc 3CFB9.
- **Other text.c boxes.** The box's other openers (3EDF4, 3EEE0, and
  3F09F's message) still go through hooks.
