# fin-B: creation's text field and pointer (audit-6 items 2, 3)

## Item 2: the name typed for real

`Gen` (generate.c, 9063D) and `Custom` (custom.c, 52DC3) in
src/enginequiz.rs wrote the character's and the class's name whole at
the text field's first frame, even under a front end's feed.

Now, under a feed:
- `field_open` runs textfield.rs's 8C566 and `field_frame` its 8C5C9, as
  `RestartGen` already did.
- Each mouse read is a frame shown through `Defaults::present`, the
  Engine's whole-input model. That model includes XnGine's keyboard
  handler: the last key [142307] and the shift bits [142388], which
  8C5C9's key read (1427A8) needs. The old local `apply` wrote only the
  scan table, so no key could ever reach the field.
- custom.c's name loop (53A89 as 53B22 runs it) reads no mouse, so each
  of its field frames presents a frame first. In the original, the
  keyboard interrupt feeds that loop.

Without a feed (the scripted runs and every vector), nothing changes:
`engine_generate::the_screens_make_the_character`, `engine_create`,
`engine_intro` and `engine_quiz` pass as before. The turn blocks go
through `Restart`/`RestartGen`, not `Gen`/`Custom`.

dagger-view's `--create` runs `Engine::new_game_fed`, so `Gen` and
`Custom` run on its window's feed: the name can now be typed.

## Item 3: the pointer forwards

New tests, all fed:
- `engine_generate::fed_screens_type_the_name_and_draw_the_pointer`:
  `Engine::new_game_fed` through generate.c's whole guided run.
  - The background's box is clicked away first.
  - "Ysolde" is typed with the shift held over the Y, then Enter.
  - Then the script's frames, each let-go held six frames more: a fed
    frame is one BIOS tick, and 91817's held arrow steps once six have
    passed.
  - Checks: the name, the face, the reflex, every point spent and the
    screens closed. At every frame after the first, the pointer is shown
    ([147964] bit 0), at the last mouse fed ([12AC04/06]), and its
    picture (12AD10) is on the screen where it was drawn ([12AF1C/20]).
- `engine_generate::the_name_field_hides_a_shown_pointer`: the screens
  entered with the pointer shown, as intro.c's class screens leave it.
  The name's field must hide it before its first frame. The feed ends
  the screens by panicking ("fed out"), which the test catches.
- `engine_create::fed_custom_class_types_the_name_and_draws_the_pointer`:
  custom.c's screens on a booted Engine.
  - The name button (handler 53B22) is clicked, "Mage" and Enter typed.
  - Then the help button (53DA9) is clicked. Its pop-up's loop (custom.rs
    `choose`) is the one place where `Custom::cursor` alone draws the
    pointer: the main page's redraw hides and shows it each frame anyway.
  - The same pointer check runs at every frame.

Mutants (tools/mutate.py, src/enginequiz.rs, against
engine_create,engine_generate): 13. Each forward's OLD carries enough of
its neighbours to be unique; audit-6's sixth mutant failed on that.

| Mutant | Result |
|---|---|
| Gen cursor (12B2D3) dropped | caught |
| Gen hide_mouse (12B2EB) dropped | caught (the shown-pointer test) |
| Gen show_mouse (12B3ED) dropped | **equivalent** |
| Custom cursor dropped | caught (the help pop-up) |
| Custom hide_mouse dropped | caught |
| Custom show_mouse dropped | caught |
| Gen / Custom `textfield::open` dropped under a feed | caught, caught |
| Gen field_frame's feed branch dropped | caught |
| Custom field_frame's `present` dropped | caught |
| Custom field_frame's `textfield::frame` dropped | caught |
| Gen / Custom mouse's `present` dropped | caught, caught |

Why Gen's show_mouse is equivalent: its only call is generate.rs:450,
53A89's show once Enter ends the field. That call always follows the
same iteration's `frame` (90C3A, generate.rs:246). `frame` clears
[147964] bit 0 and moves the pointer (12B2D3 = hide, then show), which
sets the bit again. The cursor's result is ignored, and its clipping
(12B326) can't fault, since it is arithmetic on DGROUP words only. So
12B3ED at 450 always finds bit 0 set and returns at once.

## The scan widened

`tools/silent_hooks.py --stores` adds a `store` tag: methods that call
nothing but the machine's reads and writes and std's helpers, and that
write something, whether memory or an adapter field. Run on the old
enginequiz.rs, it lists `Gen`'s and `Custom`'s `field_open` and
`field_frame`; plain `silent_hooks.py` doesn't. On the current tree it
lists four:

- `FrameHooks for Defaults::stale` (engine.rs): 13F4B's stale stack
  words, a model of uninitialised reads (documented there).
- `SheetOpenHooks` / `LogOpenHooks for Defaults::release_key`
  (engine.rs): the key let go at once ([142309] = 0). These are hardware
  waits. Unlike `Picks`/`Map`'s `release_key`, which feed frames until
  the key is let go (`Defaults::let_go`), these don't wait on a feed.
  That is outside this round's files (engine.rs); noted for row A/C.
- `FlcHooks for Movie::dac_read`: the VGA DAC read from the Engine's
  palette copy, a hardware stand-in.

## Checks (after merging master, 3cca798)

- `tools/quick.sh` on engine_generate, engine_create, engine_intro,
  engine_quiz, generate, creation, custom, customclass and turns: all ok
  (exit 0).
- `LEAKCHECK=1 tools/test_all.sh` on the same 9 binaries: 0 failed
  (exit 0). No generator changed.
- `cargo clippy --release --all-targets`: exit 0, no warnings.

## Not done here

`Quiz` and `Intro` still use the local `apply` under a feed, which writes
no last key. `Intro::key` reads 1427A8 when fed, so intro.c's menu keys
can't be typed in dagger-view; its menus can only be clicked. This is
outside items 2 and 3. Making them use `Defaults::present` is the
one-line fix.
