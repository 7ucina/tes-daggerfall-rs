# Screens, round 11: the frame's last ported callees (R51)

On top of screens-10.md, screens-8.md and screens-9.md.

## What the four addresses were

| Address | What it is | Now |
| --- | --- | --- |
| 37014 | the spellmaker's frame (spellmaker.rs, already ported) | run in the frame |
| 2118B | one step of the court (crime.rs `court_step`, already ported) | run in the frame |
| 4C242 | starting the quest 4C274 picked (qinit.rs `start_picked`, already ported) | run in the frame |
| 7CD98 | the frame's text panel: new, src/panel.rs | ported, run in the frame |

### The text panel (src/panel.rs)

7CD98 draws the text at [1A59E8] (set only by 7CD64, which nothing in
the game calls: the panel never shows in play) as a darkened box with
the text's lines centred on the view:
- the lines (CE300: up to a NUL or a carriage return, into 1903A4)
  counted and the widest measured (5A4A9; a signed word compare);
- the box CD0F1 (half the width plus 5 each side of 0A0h; 10 rows a line
  and 10 more, from 5Fh less 5 a line): each pixel replaced through the
  shade table's row 14h - the table's address with its low byte the
  pixel (the original keeps EAX's high bytes), rows 140h apart from the
  row table's start; a width or height of 0 runs round the 32 bits;
- each line at (0A5h less the half width, 64h less 5 a line, 10 rows
  apart) through 5A54A (12DBCC, the words sign-extended);
- shown as 1, the left button up and [196279] bit 0: the shown state put
  back from [196275] and the text dropped.

harness/gen_panel.py -> tests/vectors/panel.txt, tests/panel.rs: 720
cases (600 random, 120 aimed), all exact (601 ok, 119 faults). Each case
puts the fonts (a random one current), the screen and the 64K before it
(a box wider than the screen reaches there), a random shade table at
[136915] (not always 100h-aligned), the colour and the row table back on
both sides; texts of up to 22 lines (past 19 the box starts above the
row table's first entry), empty lines, lines wider than the screen,
bytes past 7Fh and line feeds; the shown states and the mouse. Aimed:
the text or the shade table at the top of memory. Compared: the screen
and the 64K before it, DGROUP, the colours, the font's state, the heap.

## The frame (src/frame.rs)

1025B now runs, besides screens-10's: 7CD98 `panel::frame`, 13C56
`ticker::frame` (screens-8), and through `screen()` (a front end with its
own drawing and input runs them itself, `FrameHooks::screen`) 75968 /
75BF2 / 76826 `clickscreen::frame`, 75101 `clickscreen::popup_frame`
(screens-8) and 14EA8 `talkscreen::frame` (screens-9). gen_frame.py no
longer stubs them; frame, frame2 and mainloop regenerated, their outcome
counts unchanged (none of these is up in the cases: the checks only).

Still by address in the frame, and stubbed in gen_frame, with the reason:
- 37014 the spellmaker: cases reach its mode (2) with random pictures and
  record; its drawing (CB552, 7CA1F, 7CAEB ...) runs for real in the
  original while the port calls it by address (a fault at 370EC).
- 2118B the court: cases reach its mode (15h) through 20C87 answered
  inside the links (Via), so [195BE8] is not the court's picture (the
  original faults copying it at 211C4; the port's copy reads 0).
- 4C242: a "monster" case's guild pick ([1961F5] 6Ch) loads a quest,
  whose callees run for real in the original and by address in the port.
Routing these in the frame needs gen_frame to stub their callees while
inside them (as screens-10's SCREEN_CODE does for the screens' drawing).

`ByCall` gained, for the Engine's use: CrimeHooks with damage's
ScreenHooks, QinitHooks (78566's stale word) and QcomHooks, TalkHooks and
TalkScreenHooks (174C3's stale colour through `stale`, 40C87 the guards
for real).

## The Engine (src/engine.rs)

- The click screens, their popup and the conversation screen run as
  their ports with the `Screens` adapter (`FrameHooks::screen` answers
  true for them): the escape spins (75A83, 75D0D, 76970, 15F5C, 14FCE)
  and the mouse waits take the front end's feed; pictures load for real;
  the conversation draws with screen.rs.
- 37740, the spellmaker's spin on its closing key: let go (its frame
  still a default in the Engine).
- 2118B the court's step and 4C242 starting a picked quest: the ports,
  guarded, their hooks by address through frame.rs's ByCall.
- 94FA8, the chosen magic item used: `invuse::use_item` for real (through
  building.rs's ActionHooks over `Screens`; its casts reach 5ABE6, the
  Engine's real cast).
- 4AB2F, minutes passing: `time::pass_minutes` for real (main's loop's
  minute a turn, training's three hours, the court's days); its unported
  callees by address. The Engine's tests pass with it.

## Mutants (src/panel.rs)

30 mutants (one rewritten after it did not build): 25 caught, 5 missed,
all equivalent:
- `>=` for `>` in the widest line, and `widest = w as u16`: the widest is
  only read as a signed word, and a tie keeps the same word.
- The line loop's end tested as "not CR" instead of "NUL": CE300 stops
  only at a NUL or a carriage return, so the byte before the next line is
  one of the two.
- `>> 1` for `/ 2` on the half width: the widest starts at 0 and is only
  replaced by a larger signed word, so the widest plus 10 is never
  negative.
- The text's x not sign-extended from a word: x is 0A5h less at most
  4004h, always inside a signed word.

The routing in frame.rs and engine.rs was not swept (turn budget).

## Checks

quick.sh on panel, talkscreen and the seven Engine tests; frame, frame2
and mainloop regenerated and passing. Not done in this round: the
mutation sweep of src/panel.rs and of the routing (turn budget).

## Left

- In the frame: 37014, 2118B, 4C242 (above), trade 685EC, the travel map
  9AC43, 8B080.
- In the Engine: the spellmaker's frame 37014 (a default); talk opening
  (converse with a person) is the Engine's default, so the talk screen
  only shows once something starts a conversation.
