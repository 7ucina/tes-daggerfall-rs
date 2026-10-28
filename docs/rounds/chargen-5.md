# chargen-5: custom.c's screens

Scope: the custom-class screens 52DC3, 53494, 537B6 (rules already in
custom.rs), pixel-exact, generator + tests; routed through the Intro
adapter; gen_creation extended with custom-class creations; mutation
sweep.

## Ported (src/customclass.rs)

- **52DC3** the driver: the class record reset (skills FFh, 8 hit points
  per level, specials word 1400h, attributes 50 by CE483), or loaded from
  the class file named at 195C94; the pictures (cust00/08/09/03/01/02)
  loaded and the buffers allocated (190DF4 the screen as loaded, 190DE4
  the dagger's background read back, 190DE8 the cursor's); then each
  frame: 425F2, [196279] = the buttons, 12B136, the cursor; no button:
  190D86 = 0, 190D72/74 = 10h; on the main page the attribute arrows
  (lower 185650 then raise 185644, each its sound 69938 and its handler);
  190D86 counted down; the table (1854F4 28 buttons / 18565C 6 / 1856A4 3,
  1 while a pick menu is open) into [19983C]; unless [196274] is 8 a click
  on the first button the mouse is strictly inside (a fresh one on the
  main page, else the left button held); the page drawn (53494(1), 537B6
  or custom.rs's 54526), 54DC5, the flip; the tick. Until [190D6C]; then
  the eight blocks freed (lines D9..E0) and 190DE4.. cleared (200h).
- **53494** the main page; **537B6** the reputations page (columns up in
  C5h or down in F6h from row 51h/52h, 5 pixels a point; the sum
  negated). Both draw for real (144E84 / 144ED8 / 144F68 / 144FB4 /
  144D00 / 7CA1F / 7CA85).
- **53A89 as 53B22 runs it** (the class name, 0Eh, its callback 53494(0),
  which returns 0) and **53DA9** the help menu (choose over 18082A, the
  message at 1856C8 + 2 x choice, kind 1).
- Handlers dispatched by their addresses: 539D2, 53B22, 53B51 + 32h k
  (the 12 skills), 53DA9, 53DE6, 53E24, 53E62, 53EFE.. (8 attributes),
  5400B, 54082, 54352.. (5 groups), 543F9, 54AAF, 54AE0, 550D6, 54F81,
  54FC8 to custom.rs; any other to `ClassHooks::handler`.
- `ok()` here also stops on `m.stopped()`: custom.rs's drawing goes
  through hooks whose own guards can stop the run.

## Engine

`enginequiz.rs` `Custom` (CustomHooks + ClassHooks): drawing for real,
files loaded for real, the mouse from the feed or `Intro`'s mouse queue
(ticks + 7 a read; none left: a bound stop), the pop-up menus, 425F2,
3F358, 3F09F, 5559C (the class's save), 6998C, 69938 to `Defaults` by
address; the name taken whole (0Eh) at the field's first frame.
`Intro::call(52DC3)` now runs it (was a default); `custom_class()` runs it
alone.

## Tests

- `harness/gen_customclass.py` / `tests/customclass.rs`: 600 cases, all
  exact (main 115, reps 85 ok + 36 fault, name 58, help 57, run 20 ok +
  221 stop + 8 fault). The screen, DGROUP, the heap, the player, the
  class, 12B500.., 147960.. and the pictures' region compared, and every
  hook call. Run cases: wandering clicks over every page (arrows held,
  hit points held past their repeat, the right button held), some from a
  CLASSnn.CFG, 'full' ones naming the class, picking the 12 skills from
  the menu and accepting.
- `harness/gen_creation.py` / `tests/creation.rs`: 12 custom-class
  creations appended after the 24 (whose lines are unchanged): the class
  list's upper button, the scroll bar's foot (rows 9.. in view), row 9
  (entry 12h, the custom class) - [12AC02] = 1 on both sides so a held
  click picks - then the custom screens (name, 12 skills from the list,
  some trades / reputations / an advantages pick cancelled, OK). 10
  complete; all 36 match the original (5559C, the save, defaulted on both
  sides: 7 accepted classes).

## Mutation check

- `src/customclass.rs`: 101 mutants, 90 caught. The first sweep missed 14
  and 11 didn't build (match arms: rewritten with `@@`); aimed cases (hit
  points held past the 20-frame repeat, the right button held, skill
  23h, 190D86, 190FE0) catch the real gaps. The 11 left:
  - equivalent: SAVED's bit 2 cleared then set again before anything
    reads it; `>> 1` vs `/ 2` on a positive sum; the dagger's row 73h
    (every frame redraws the page after 54DC5 moved it, a stop comes
    before any drawing); the alloc / free sites' lines (0x69, 0x6D, 0x71,
    0xD9, 0xE0: the memory checker's site is overwritten before read);
    the tick's start (the first frame's mouse reads move [46C] past it
    either way); skill 23h drawn (its name pointer is the list's 0: an
    empty string).
  - unreachable: one button while a pick menu is open (the driver never
    sees the 10h bit at a click: menu_choice runs inside 54526 and
    end_pick clears it).
- `enginequiz.rs` `Custom`: 8 mutants, 4 caught (the route, the ticks,
  the menu answers). Missed: the drawing hooks' shadow colour and keyed
  blit (creation compares the end, after generate.c redraws - the
  customclass test checks the drawing), the stop's button release (rolled
  back), the name's 0Eh (no custom creation types a longer name).
  fin2-c: the shadow and text colours, the keyed blit and the name's 0Eh
  (both ways) are caught (5 of 5) by
  `engine_create::fin2c_the_custom_class_screen_is_drawn_as_checked` (the
  Engine's fed run - the advantages page, an advantage picked with
  Enter - against customclass.rs's checked drawing, screen for screen)
  and `fin2c_a_scripted_name_is_cut_at_0eh`.

## Left

- The class's save 5559C is a default in the Engine (and stubbed in
  gen_creation).
- The adapter's drawing hooks are only checked through tests/customclass's
  own recorder.
