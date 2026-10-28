# fin2-c: the Engine adapters' leftover survivors

Audit-7's "Remaining" item 2, row R-c, and item 3's routing-2 6B376.
Tests only; no source change.

## Tests

tests/engine_routes.rs:
- `fin2c_a_held_key_stays_the_last_key`: F12 pressed, held a turn, let
  go: [142307] 58h, 58h, 0 (apply_input's change loop over the 80h-byte
  scan table; `apply_input` is still the Engine's, used by `turn` and
  `Defaults::present`).
- `fin2c_the_sound_shut_down_runs_with_sound_on`: with sound on, 68B1B by
  address frees the melodic and drum banks (9797_9797h).
- `fin2c_a_change_of_shape_redraws_the_paper_doll`: a 5Ch spell cast from
  the book with a lycanthropy: the player becomes the wolf (+43h 9) and
  the paper doll takes the pending bit 8 of [1940D8] (engine.rs's
  `Screens` paper_doll).
- `fin2c_the_bank_waits_for_the_button_let_go`: 6B376 forced under a feed
  with the button held reads frames until the front end lets it go.
- `fin2c_a_casts_messages_reach_the_message_line`: 5ABE6 by address with
  effect 0Dh on the player (its note, SpellHooks) and effect 5 on a
  creature (" just died.", DamageHooks).

tests/engine_create.rs:
- `fin2c_the_custom_class_screen_is_drawn_as_checked`: the Engine's fed
  custom-class run (advantages page, an advantage picked by Enter twice)
  against the same run with customclass.rs's checked drawing (91h text,
  8Dh shadow, keyed pictures): the screens equal, pixel for pixel.
- `fin2c_a_scripted_name_is_cut_at_0eh`: a 20-letter scripted name is
  taken as its first 0Eh, then 0.

## Mutants

13 applied, 12 caught, 1 unreachable, 0 not applied, 0 build.

| File | Mutant | Result |
|---|---|---|
| src/enginequiz.rs | shadow 8Dh -> 8Eh; text 91h -> 92h; keyed blit as plain; name 0Eh -> 0Fh, 0Dh | 5 caught |
| src/engine.rs | apply_input's change loop 80h -> C8h | caught |
| src/engine.rs | `Screens`' paper_doll emptied | caught |
| src/enginestart.rs | 68B1B's route emptied | caught |
| src/enginecast.rs | SpellHooks's 7CBA1; DamageHooks's 7CBA1 (each with its own context) | 2 caught |
| src/enginecast.rs | `paper_doll` emptied | unreachable (below) |
| src/bankscreen.rs | 6B376's `while` -> `if` | caught |
| src/shutdown.rs | 9DAEE's build number as 0 | caught |

**Unreachable: enginecast.rs's `paper_doll`.** `Casting` is constructed
only by enginecast::cast (effect::cast), enginecast::tick
(effect::tick_effects) and enginetime's 65C38 (disease::daily_tick).
The change of shape 67027 (disease::shapechange) is reached through an
EffectHooks only from effect::start_ (`Shape`), and start_ runs only from
strike_cast_ - always with damage.rs's `Eff` wrapped around the hooks
(damage.rs `strike_cast_real`), whose own paper_doll answers 58E15 - and
from start_held, through `RealInv`, which requires InvHooks (`Casting`
implements none). Its other callers (disease::moon, spellbook.rs) take
ScheduleHooks, which `Casting` doesn't implement. So no path calls
`Casting::paper_doll`; the trait requires the method.

## Checks (after merging master)

- `tools/quick.sh engine_routes engine_create engine_cast shutdown`: exit 0.
- `LEAKCHECK=1 tools/test_all.sh` on those 4: 4 binaries, 0 failed, exit 0.
  No generator changed.
- `cargo clippy --release --all-targets`: exit 0, no warnings.

## Docs

The survivor notes in chargen-5.md, casting.md, hwlibs.md,
wholeframe-13.md, startup.md and routing-2.md say what catches each.
