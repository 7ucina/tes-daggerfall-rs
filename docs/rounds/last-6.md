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
