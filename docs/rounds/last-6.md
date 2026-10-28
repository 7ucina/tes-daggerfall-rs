# Last round 6: hooks that did nothing

Last round 2 found the Engine's 1DC12 hook (`MapHooks::save_bits`) with an
empty body: the ported `map::save_bits` never ran, and audit 5's defaults
inventory couldn't see it, since an empty body answers nothing by address.
This round finds every such silent hook, routes or ports what it stands
for, and makes the inventory list the ones left on purpose.

## Finding them

`tools/silent_hooks.py` parses every `impl …Hooks for …` and every
`…Hooks` trait in src/ (text, no syn) and lists each method, or trait
default an impl leaves in place, whose body is empty or only a constant
(after discarding its own arguments). `real_*` switches (which pick a port
or the by-address path) are left out. On the merged tree (master plus last
round 2) it found 79: 25 adapter bodies and 54 trait defaults left in
place. Every one is now a route, a port call, or a marked no-op; the
script reports 0.

## The marker

`engine::noop(addr)`: a hook that stands for routine `addr` and does
nothing on purpose. With `ENGINE_DEFAULTS=FILE` it writes the same line as
a defaulted address with a fourth field `noop`, so the inventory lists it
beside the defaults (its first few calls, with the frames that reached
it). `tools/defaults_inventory.sh OUT` runs tests/turns.rs and every
engine_* test that way and writes one line per address: address, kind
(`default` / `noop`), first test, first frames. Trait defaults that do
nothing call it too, so a hook that falls back on one shows up.

## What each was

| Hooks | Stands for | Was | Now |
|---|---|---|---|
| TextHooks::hint (trait default; 14 impls, the Engine's Defaults, Screens, Creating, Quiz, Gen, RestartGen and the by-call adapters) | 1664A, %hnt/%hnt2: the conversation's answer | None (the code unported: the text stops) | **routed**: Defaults runs talk::hint with the conversation screen's hooks; 1664A by address routed the same in `Defaults::answer`; the by-call adapters call 1664A; the Engine's other adapters forward to Defaults |
| TextHooks::spell_name (13 impls) | 37856, %sp: the spellmaker's name entry | None | **routed**: by address (enginelast.rs's route to spellmaker::name_entry) |
| TextHooks::error (10 impls) | 50069, the fatal box | nothing | **routed** to the Engine's 50069 (kept as an error line; the box itself is the documented stand-in) |
| BreakVia's quest_symbol / building_npc (damage.rs) | 2CE9E / 342E3 | None / 0 | by address / quest::building_keeper (an item's name has no codes: not reached) |
| QuestionHooks / GenerateHooks / CustomHooks / IntroHooks cursor, hide_mouse, show_mouse (Quiz, Gen, Custom, Intro; Restart and RestartGen already ran them) | 12B2D3 / 12B2EB / 12B3ED, XnGine's pointer | nothing | **routed**: xninit's ported move/hide/show through `Defaults::pointer` (skipped where the caller stubs them: tests/creation.rs now stubs them as gen_creation does) |
| flip (6 adapters), FlcHooks::present (Movie) | A1023, the screen copied to the VGA page | nothing | noop: the front end's screen (A0000h is game code in this layout) |
| vga_clear (Intro, Restart) | A0040, the VGA page cleared | nothing | noop, as flip |
| QuestionHooks::confirm (Quiz) | 3B0B4, the yes/no box on the class offered | 0 | noop: an input-fed box (the scripted answer: taken) |
| AutomapHooks::stale_pick (Screens) | 2747E's local left by the last pick | nothing | noop: stale stack the port doesn't keep |
| DamageHooks::strike_stale, LinkHooks::cast_stale, SupportHooks::stale (trait defaults) | 5AFD5's, 5B408's, 77960's stale stack words | 0 | noop: stale stack (generators capture the real word) |
| FlcHooks::keys_up (trait default) | CE92C, XnGine's wait for keys let go | nothing | noop: the keyboard handler's |
| SampleHooks::lock; soundinit's and the audio's 994F0 / 9957D / 69B0E / 69B53 / A277F arms | DPMI lock/unlock, the 140 Hz timer slot | nothing / 0 | noop: nothing to keep |

Route arms that answer a constant without counting were checked too
(`grep` over engine*.rs, view.rs, frame.rs): 7606C and 93ECD do nothing in
the original; 50220/4F4B7/4BCFA are the Engine's set-up's own steps; the
lock and timer arms are now noops.

## Inventory

`tools/defaults_inventory.sh` (tests/turns.rs and the 24 engine_* tests,
all 25 pass both times):

- **before** (master + last round 2): 34 addresses answered by default.
- **after**: the same 34 defaulted, plus 7 listed only as `noop` and one
  as both: 3B0B4 (the class-offered box), 69B0E / 69B53 (the timer slot),
  994F0 / 9957D (DPMI lock, unlock), A1023 (the VGA copy), A277F (a
  buffer's size for a lock), A0040 (the VGA clear: by address elsewhere,
  noop in the intro). None is a ported routine: 1664A and the pointer
  routines run for real and so appear nowhere. The rest of the marked
  no-ops (the stale words, CE92C, 2747E) are not reached by these tests;
  they would be listed the same when they are.

## Checks

- tests/engine_routes.rs `last6_routes_run`: 1664A by address and %hnt
  through the Engine's TextHooks give TEXT.RSC record 64h's text in
  190FE4 (a topic already asked), not defaulted; the questionnaire's and
  the intro's pointer moved, shown, hidden for real, and left alone when
  stubbed; the fatal box's text kept; %sp answered.
- Mutation (src/engine.rs with engine_routes and creation; enginequiz.rs
  with engine_routes): 9 mutants, all caught - the 1664A route, the hint,
  error and spell_name routes, the pointer's three arms, its stub check
  (caught once the test stubbed one), Quiz's hide.
- After re-merging master (nothing new beyond last round 2): quick.sh on
  engine_routes, creation, turns, plus earlier on every engine_* test and
  the modules touched (attack, building, rumour, invwin, time, quest, vid,
  uisupport, linkframe, effect, blow, enter, frame, automap, soundinit,
  flc, audiosfx, sosdigi, talk, talkscreen, text, textrsc): all ok.
  `TESTS="engine_routes creation" LEAKCHECK=1 tools/test_all.sh`: 0
  failed. No generator changed. `cargo clippy --release --all-targets`:
  exit 0, no warnings.

## Left

- Gen's and Custom's pointer forwards (generate.c's and custom.c's
  screens) use the same `Defaults::pointer` as the tested Quiz and
  Intro, but no test reaches them unstubbed (tests/creation.rs stubs the
  pointer as gen_creation does); their mutants would survive.
- The scanner sees bodies that are empty or a constant; a hook that
  calls something irrelevant would pass it. The inventory's `noop` lines
  only show what the 25 binaries reach.
