# Routing, round 4 (R59)

On top of routing-3.md.

## Master's engine_talk failure (fixed first, 0578522)

`talking_to_a_creature_opens_the_conversation` failed on master after the
whole-turn parity merge: TALKED_TO set, mode 0. Not a port bug: the
greeting 18ACE (converse.rs `greeting`) refuses when the standing is
under a 0..15 roll less 10, and the test's creature (of no faction,
standing 0) passed only on the roll its seed happened to reach - the
parity merge changed the turns' random draws and the roll came up 2. The
test's creature now belongs to a social group (type 2, 7 or 9, not the
guards' 4) the player stands at 50 with, over every roll.

## Talking to people: 59973 (src/person.rs)

char.c's person block, what the conversation reads about a person (kind
8 or 35h): cleared (A0040, 230h bytes at 19991C), its flags, the
region's byte (1841E3), the faction (its +47h word for kind 8, else and
when 0 the region's type-0Fh ruler, 191DA), the name (an individual
faction's own, else 8B48B), four words seeded from its +1Fh; the seed is
put back as the first rand() it drew. The Engine answered it with 0.

- harness/gen_personblock.py / tests/personblock.rs: 1500 cases on
  gen_names.py's session (NAMEGEN.DAT; faction trees from factree.py,
  half their nodes in the case's region, a third of those type 0Fh; an
  individual on the person's own id in 30%), all match.
- Engine: 59973 runs person::block; tests/engine_talk.rs
  `talking_to_a_person_reads_its_block` talks to a person (kind 8)
  through 756C6: its block holds its name and faction, the conversation
  opens, 59973 isn't defaulted.
- Mutants: 24, 22 caught. Missed, equivalent: OR-ing the flags word
  (it was cleared just before), and dropping the id's sign extension
  before faction::find (find narrows the id to 16 bits itself). Two
  first-pass misses were gaps, now caught: the clear's last byte (the
  generator leaves a byte there) and an id with the top bit set.

## frame2's hang lines (gen_frame.py)

routing-3's 14 monster-block `hang` lines were not a fill running off
memory: the quest load's random place pick (87E68, area.rs
`random_with`) drew for ever - a place fitting no location - calling the
checked memset (A0040 -> A1944 -> AB6C0 -> B7207) some 830,000 times in
the 40M budget. The port gives up at the 301st draw of the run
(area::DRAW_LIMIT, Machine::count_bound); gen_frame.py now stops the
original there too (bound.count(e, 87E68, 300)): the 14 frames are
compared `bound` lines again (state and calls up to the stop).

## A spell's pending step 8B080 (framemisc.rs `pending`)

Not a screen: spfx.c's per-frame step for a pending effect ([195B2C]):
1 is Recall's (the anchor set - area kind, world and dungeon words,
region - and 7E0FB(1); or, anchored, the return there: 876AD, 7E14E(1),
the anchor's 30h bytes cleared; or the box FA1h without one); anything
else is a routine waiting on the pick popup's answer (392AD,
clickscreen::run). The frame (1025B) runs the port; gen_frame.py runs
8B080 for real, stubbing 7E0FB, 876AD and 7E14E with the port's
argument counts.

## The modes block (gen_frame.py PART 1: 240 cases, a stream each)

Each case puts the game in one of the modes the frame's ported screens
and systems wait for, with its globals set: the item maker, the
magic-item list, click.c's three screens, the pick popup, the text
panel, the ticker, framemisc's level-up, timers, training and pictures,
a spell's pending step, the spellmaker, the court. Pictures are
OPTN00I0.IMG or zeros (MODE_PIC); texts and lists sit in a zeroed region
(MODE_TEXT); the screen [143550] points at a cleared buffer
(MODE_SCREEN). HUDZ+400h..MODE_SCREEN+FA00h is cleared every case on
both sides. Run alone and in sequence, every case matched before the
final regeneration.

Harness findings (each a gen_frame.py fix):
- The cases leave the screen [143550] at A0000h, game code in this
  layout: any screen's 64000-byte copy there runs over the memcpy itself
  (routing-3's court finding holds for every screen).
- A call of address 0 (a handler never set: the spellmaker's pick
  callback) runs the original into low memory for ever. The frame's
  adapter (ByCall::call) now stops at a call of 0 with bound_stop, and
  gen_frame.py stops the original on arriving at 0: a `bound` line.
- `inside` (which of 37014/2118B/4C242 runs) stayed set after a fault
  inside one, so the next case's stubs logged as if inside it: reset
  each frame.
- A picture pointer of 0 reads low memory's words as a size; the blits
  ran past the budget. A zero picture at HUDZ was written over by a
  screen (the HUD's shared header at HUDZ+100h leaked into the next
  case): modes have their own MODE_PIC.
- `in_screen` scanned 80h stack dwords for a screen's return address;
  data words fell in the new code ranges. It walks the EBP chain now.
- click.c's screens, the popup's frame and run, and the conversation's
  frame and drawing draw with XnGine's primitives for real, as their
  ports do (SCREEN_CODE). From the conversation's code 8B48B (the name)
  and its buttons' handlers (at its two `call [179B80+]`) are stubbed,
  and TEXT.RSC's 4A6B5 runs (text.rs reads the records itself). The
  escape spins of click.c (75A83, 75D0D, 76970) and the conversation
  (15F5C, 14FCE) let the key go, as the others do.

## Left

- The conversation 14EA8 is out of the modes block: one case drawing
  its log ran the original past the budget (`hang`) where the port
  finished - not investigated. Its stubs above stay in place.
- No mutation re-sweep of frame.rs's routing on the new vectors, nor a
  sweep of framemisc.rs `pending`: out of time.
- The spellmaker adapter's non-drawing hooks (routing-3) are reached
  only by the modes' spellmaker cases; unchecked.
- Trade 685EC stays by address: its body runs only in mode 0Dh, which
  only the uncalled 684E9 sets (tavern.rs).
