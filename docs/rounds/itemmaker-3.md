# itemmakr.c's buttons and pick handlers (src/enchanting.rs)

Scope: the item maker's 26 table-reached routines left by itemmaker-2
(the button table 185AF4 and the pick handlers [195B7C]), bit-exact,
tested against the original and routed in the Engine.

## Ported

| Routine | What |
|---|---|
| 586AF | an item chosen from the shown slots [1AA568] (enchanted already: box 67Ch; no capacity: 67Bh); it leaves the equipment slots |
| 56EA7 / 57111 | the item put back / given (97101) |
| 56B40 / 56E5C | the positive / negative type list (574DA), with no item box 675h |
| 569D7 / 56CF8 | a type chosen: into the first free slot (5742F; full: 679h / 67Ah); a type with parameters opens their list (57342 below class 5, else 576FF); 0Bh/0Ch (8/9) exclude their opposite |
| 568D6 / 56BB0 | its parameter chosen; a soul (negative type 0) brings its presets (57F8B) |
| 568B1 / 56B88 | the left / right list's row under the mouse (57903) dropped (571C7; a soul takes its presets, 58473) |
| 5681F | the name prompt (8C566 and the box 3EC2A by address) |
| 58679 | the item list one on |
| 56EF0 | make the item: points against capacity (673h), gold (672h, 7F2A8 / 7F1E3) unless [195AE8] bit 2; the choices packed into +43h; 57F42's dump, 57DCA's soul used (8DA91 / 8DA4D), 57111, a sound, 55F0F |
| 57342 | spell classes 1..3 through 39E5F; class 4 the captured souls (8E3F7 with 57266) or "You have no captured spirits" unless the maker is of kind 2 |
| 7D3CA | the pick list of string pointers: 7D24F's lay-out shared (`clickscreen::open_list`) |

Kept quirks: the negative type choice (56CF8) never sets [190D66], so its
parameter handler (56BB0) numbers and excludes by the last positive type;
576FF's exclusion check reads twelve rows (the soul's two spell rows at
1998CC after the ten slots); 57342's class 4 puts the work buffer + 4E20h
into the first name pointer, which the walk then overwrites.

## Tests

`harness/gen_imbuttons.py` / `tests/imbuttons.rs`: 1650 cases (1500 and
150 aimed at the top of memory) on a booted object session, all exact.
Each makes the player and items / souls with 8DCE3, writes the maker's
state, runs one routine. Compared: the result, the calls by address
(3F09F, 3EC2A, 97101, 69938, 8C566, A0B42, 9DEA7, 6CE0D, 39E5F, 6CB53,
3A0C0), DGROUP, the heap arena and its top, the work buffer and the case
region. The rest runs for real: the item rules, money, the object walk
and deletes, the pick list (8CA9A / 8CCC8), the font select.

Generator notes (things that broke comparisons, not the port):
- the font state 12DA00..12DB00 is restored per case (57903 selects font
  3; a later case's pick list read its height);
- creature ids stay inside the names' table 1830E6 (0..48h), and types
  inside their side's cost table, and parameters below 40h: past them
  the pointers lead to low memory, which the two boots don't set alike;
- the player's spellbook [195B04] points into the case region (57BAE
  prices spell enchantments by it).

`tests/engine_enchant.rs`: in the Engine, an item chosen (586AF), a type
without a parameter (8) and one with (3, parameter 1) chosen through the
type list and the pick handlers, the item made: the block's enchantments,
its flag, the maker reset.

## Engine

The Engine's MakerHooks (Screens) run these routines when the item
maker's frame calls them, and `Defaults::answer` takes them by address
too. 39E5F goes to `spellmaker::library_names_by_id`.

## Mutants

`src/enchanting.rs`: 99 mutants. The first sweep missed 22 (3 didn't
build and 1 didn't apply: lines holding `=>`, rewritten with `@@`), most
of them in 57F8B's presets, which the first vectors barely reached. The
generator now aims at them (above), and the re-sweep leaves 7, each
equivalent or out of reach:

- 57147's slot sign-extended (`s16(slot)`): every caller passes a
  sign-extended slot already.
- a parameter compared as a word or a byte: the lists are never longer
  than 255.
- 576FF's stand-in type 100 vs 99: 58890 only looks for 19h and 0Eh, and
  its toggle is symmetric.
- 57266's soul byte sign- or zero-extended: creature ids stop at 48h.
- 57342's souls numbered 1000 vs 1001: no byte equals either, and 58890
  ignores both.
- 57F8B's positive spell table searched 27h vs 26h bytes: its byte at 26h
  is 0, which no soul's spell list holds.
- 57F8B's clamp `n > 5` vs `n > 4`: its body sets 5 either way.

Engine routes (`src/engine.rs`): 3 mutants, all caught (39E5F's route
after `engine_enchant` gained a spell enchantment).

## Left

- 95D2C, the item list's drawing (defaults-7's) and 934F6 stay hooks.
- 8C566's typing in the name field and the boxes run as the Engine's
  defaults answer them.
