# Screens, round 10: the last hooked "screens", and the frame's routing (R48)

On top of routing.md, routing-2.md, screens-8.md and pictures-2.md.

## The five left are not screens (src/framemisc.rs)

The routines 1025B still reached by address after the screens, which the
earlier rounds listed as unported screens, draw no screen of their own:

| Address | File | What it is |
| --- | --- | --- |
| 2F992 | - | two timed flags dropped: [1959FC] once the minutes [195BF4] pass [195A0C], [195A08] once they pass [195A78] (unsigned; a time of 0 is none) |
| 3CFB9 | sheet.c | the sheet opened for a level gained (3B1F3(1)): [1940D9] bit 2, no creature about ([195B14] 0), mode 0, view mode [19626F] 10h, the player's level (+43h) under 9 |
| 30D02 | qmisc.c | the ten picture slots at 195A16 (10 bytes: a dword, 0 empty; the record) drawn along the top of the view with no screen up: the n-th filled one at (8 + 20h n, 24h) by 144FB4, its width and height words zero-extended |
| 3CA57 | sheet.c | training, mode 17h, by its state [190C34] (below) |
| 76AF4 | - | a dungeon's ambient sounds: area 3, [1962A1] clear, rand() under 14h: sound 149h + 7D6AE(0, 14) at the camera, volume 100 |

Training's states:
- **4D2h, asking.** From the guild's own menu ([196271] 2) straight to
  done. Without the fee [195D30] (7F2A8, the wealth) the box 1C6h and
  done. With it, [1940D8] bit 0 set, the offered skills (bytes at
  [190DE4], FFh-terminated) named one after another into the buffer at
  [195C44] (A0AD9 each, "sheet.c" line 267h, from the table 17CC27), an
  empty string last, the pick popup opened on them (7D24F,
  clickscreen::open) and the state 4D4h.
- **4D3h, done.** Shown and mode 0.
- **4D4h, picking.** While the popup is up ([1940D4] bit 2): a pick
  (392AD, clickscreen::run, not negative) of a skill whose value (+9Dh)
  is over 50 gets the box FB6h and done, returning at once. Otherwise the
  fee is taken (7F1E3), the minutes noted at the player's +209h, the
  skill's uses raised by 7D6AE(10, 20) times its word at 17B4C0 (3D01C),
  [12B508] 92h, the box 1465h, done, and 3 hours pass (4AB2F(B4h)). Done
  once the popup is down.
- Any other state: nothing.

The skill's byte is read through the list pointer read after the pick,
both times (the original keeps it in a local).

harness/gen_framemisc.py -> tests/vectors/framemisc.txt, tests/framemisc.rs:
720 cases (600 random, 120 aimed at the faulting reads: the player's
block, a slot's record, the offered list, the names' buffer at the top of
memory), all exact. Each case puts the fonts, a random screen, PICK00I0
and a random player block back on both sides. The slots' pictures are
ARENA2's small uncompressed IMGs, drawn for real (144FB4) and compared
over the whole screen. Training's picking runs the popup for real after
opening it on the offered names (7D24F, its calls not logged), with the
mouse, enter, the arrows, escape and the ticks set as gen_clickscreen
does. Stubbed and logged: 3B1F3, 3F09F, 4AB2F, 69938, 6CB53, 12B136.
Outcomes: the training box 1465h 14 times, FB6h 10, 1C6h 12; 27 level-up
openings; 18 ambient sounds (a seed whose next rand() is under 20h planted
for 60% of those cases).

## The frame runs the screens' ports (src/frame.rs)

1025B now runs, as the ports, besides routing.md's four:
- 4193C the spellbook (`spellbook::frame`), 433DA options, 56004 the
  item maker, 5D876 the magic-item list;
- the five routines above.

`ByCall` gives the four screens their hooks by address (the spellbook's
BookHooks/ShelfHooks with ScheduleHooks and PickHooks; MakerHooks with
item::ItemHooks, whose 3A0C0 runs for real; OptionsHooks; IconsHooks). A
file load 6CB53 is logged by its name alone, as 3F09F and 3EC2A are.

`FrameHooks::screen(addr)` (default false) lets a front end with its own
drawing and input run one of the four itself: the Engine answers true and
runs them with its `Screens` adapter, as before (the frame's by-address
hooks would leave them undrawn in the Engine). The tests' `Rec` keeps the
default, so frame.txt, frame2.txt and mainloop.txt check the ports.

gen_frame.py:
- no longer stubs 4193C, 433DA, 56004, 5D876, 2F992, 3CFB9, 3CA57, 76AF4,
  30D02;
- stubs 417C8 (the spellbook's opening, answering 0: shut), and from the
  screens only: options' 7EE38 and 6B2E2 (from 4330A), its buttons'
  handlers (from 433DA; 434F2 runs for real from 43414, escape's close),
  training's 4AB2F (from 3CA57);
- answers the waits on escape (4333B, 43500, 5D911, 56073, 560F0, 561E6)
  as the keyboard interrupt would, logged by address (tests/frame.rs's
  `Rec` clears the key on those calls);
- lets XnGine's drawing primitives and the text routines (12DB50, 144F68,
  144FB4, 144D00, 144ED8, 144E84, 7CA85, 7CA1F) run for real while one of
  the screens is on the stack: the ports draw with screen.rs;
- main's own and the input's stubs (main_only, input_only) fall through
  to the frame's stub where there is one (417C8 from the spellbook's
  frame, 4AB2F from training) instead of running the routine.

In main's loop's cases the input's escape now and then opens options
(4330A for real; 6CB53 answers OPTN00I0.IMG, placed at 1F40000h in every
case on both sides); its frame then faults in both at font 4's selection
(12DB50 for real: the frame's session has no fonts loaded), so mainloop's
frames that reach ok drop from 617 to 574 (faults 129 -> 133, bounds 2 ->
6, exits 105 -> 98). frame and frame2's outcome counts are unchanged; the
other three screens stay shut. frame, frame2, mainloop regenerated; all
pass.

## The Engine

- 5D74A / 5D876 / 5D97C run as `icons::open` / `frame` / `close` with the
  `Screens` adapter (its spin and mouse waits taking the feed; MAIN02I0
  loaded for real). Action 1Fh ("use magic item", input.rs) opens it.
  94FA8 (the chosen item used) stays a default.
- 4AB2F from training goes by address, as main's loop's own does: in the
  Engine it is a default (no time passes there either).

tests/engine_modal.rs: `the_magic_item_list_opens_draws_and_closes` - an
item with a use left in the pack, action 1Fh opens the list, the frame
draws MAIN02I0.IMG, Escape closes it.

## Mutants

src/framemisc.rs: 67 mutants. The first sweep missed 13, ten of them
inputs the cases never set; the generator now plants them and they are
caught: the level-up conditions each failed one at a time with values
that tell the masks and widths apart ([1940D9] 2, [195B14] 10000h, modes
5 and FFh, view modes 11h and 90h), areas past 3, a seed whose next
rand() is exactly 14h, a slot's flag of 10000h, a record's width or
height past 7FFFh (aimed), [196271] above 2. One did not build. Three are
equivalent:
- `pick as i16` for `pick as i32` in 4D4h: clickscreen::run answers an
  entry of a list of at most 7FFFh words, or -1, -2, -5.
- The training count's word zero-extended instead of sign-extended
  (17B4C0, a word over 7FFFh from skill 27h on): 3D01C adds the product's
  low word only.
- The state left 4D4h after a pick: a pick takes the popup down
  ([1940D4] bit 2), so the last check sets 4D3h anyway.

## Checks

After merging master (the Engine's 3D view, casting): quick.sh on frame,
frame2, mainloop, framemisc, icons, options, itemmaker, spellframe and
the seven engine tests - vectors the same, all pass. gen_framemisc,
gen_frame, gen_frame2 and gen_mainloop byte-identical with LEAKCHECK=1;
frame, framemisc and engine_modal pass under LEAKCHECK=1. Clippy clean.

## Left

- Still reached by address in the frame: the spellmaker 37014, the court
  2118B, 4C242, trade 685EC, the travel map 9AC43, 8B080 (the deferred
  save/load dispatcher, not a screen), talk 14EA8, 7CD98, the click.c
  screens 75968/75BF2/76826 and their popup 75101, the ticker 13C56 (the
  last two groups ported in screens-8, not routed here).
- In the Engine: 94FA8 (using the chosen item), 4AB2F (time passing) and
  the training's guild menu that sets mode 17h are defaults.
