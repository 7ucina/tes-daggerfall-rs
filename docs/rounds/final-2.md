# Final round 2: the last game ports

STATUS.md's round 2: the 14 game routines (1.0 KB) audit-4 left hooked
or unported. All are ported in `src/lastports.rs`, checked against the
original by `harness/gen_lastports.py` / `tests/lastports.rs` (1200
cases: result, calls by address, DGROUP and the work areas; faults
included, a sixth of the cases aim a pointer at the top of memory).

| routine | what | port | routed |
|---|---|---|---|
| 53F1D / 53F61 / 53FE9 | custom class: attribute buttons 1, 3, 7 (53E83) | `attribute_button` | customclass.rs's handler table (already ran 53E83) |
| 54371 / 54393 / 543B5 | custom class: reputation sliders 1-3 (5425C) | `reputation_button` | the same |
| 164CD | talk.c: does the player speak the tongue? 1 | `speaks` | talk.rs inlines it |
| 7CAEB | number centred in a box (A0DD9, 7CA85) | `number_box` | enginelast.rs (the spellmaker's setting page) |
| 90572 | a recipe's ingredients chosen (8F89A) | `choose_recipe` | enginelast.rs, 8F89A for real (potion.rs) |
| 7D62B | the list popup's colours, then 3F09F(id, 5) | `list_popup` | enginelast.rs (crime, effect, spellmaker, damage) |
| 769C6 | the menu's Talk button: 76952, then 756C6 | `talk_button` | engine.rs beside 769ED; 76952 is clickscreen::close for real |
| 13438 | lock wrapper (1345E) | `pick_lock` | dead: no reference in the image |
| 5B6AE | resistance sum | `resistance_sum` | dead: no reference in the image (spellbook.rs) |
| 390AD | spell flag 20h, [19962E] cleared | `spell_flag` | dead: only the handler of 17B317's entry 21h (the setting page's close box), which 38911 tests inline; its loops run 0..Bh and Bh..21h, and the drag's index [19962A] stays below Bh |

Findings:

- 7CAEB pops 0Ch but its one caller (38911) pushes three words: the
  colours 91h / 9Ch and the value. The frame's `number` hook passes only
  the box and the value, so the route supplies 91h / 9Ch.
- 7D62B's 1-argument hook call (the spellmaker's `menu`, from 390D3)
  stands for 390D3's full call (6ACh, B, A, 0 / 65h, 64h, 0); the route
  fills those in.
- 90572 compares the carried ingredients' words with the recipe's bytes
  sign-extended, so a group or kind past 7Fh is never found (the
  generator plants such rows).

Raw references: the scratchpad's refs.py (4-byte values and E8/E9
targets over the fixed-up image) found 769C6 at 187628 (MENU_BUTTONS
entry 0), 390AD at 17B4AB, 53F1D/54371 in customclass's table, 164CD
called from 15674, 90572 from 90426, and nothing for 13438 or 5B6AE.

Checks: 24 mutants of lastports.rs, all caught but one, which was equivalent:
7CAEB's x was cut to 16 bits, but the halved sum of two words already fits
in a word. That cut is now dropped. tests/lastports.rs and
engine_routes.rs's `final2_routes_run` pass with LEAKCHECK=1, the
generator is byte-identical with LEAKCHECK on, and clippy and the view's
clippy are clean.
