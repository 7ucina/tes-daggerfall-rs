# Movement round 2: random monsters, picking, clicks, animation

## 1. The random monsters' kind 40h (the "ascr0149" game end): fixed

The dungeon's random-monster markers (file 638Fh, record & 1Fh = 0Fh)
take their creature (+13h) through two 100h-byte tables 263D0 rolls
(arrive.rs `lights`, misread there as light levels; the docs now say
what it is): `+13h = table[+13h]`, the table by the marker's height
against its block's floor. 263D0 fills them with 25BDD, which the Engine
answered with a constant 40h - so every marker was kind 40h, and meeting
one made 78566 look for ASCR0149.ANC (40h + 55h) and end the game. The
port's dungeon builder was right; the Engine's default was the bug.

**25BDD is the random encounter's creature**, now ported bit-exact in
`src/encounter.rs` with its callees 1FFF1 (the climate's class), 7DF35
(the building a point is in) and 86560 (a point inside the location's
map):

- the table: the dungeon's type in a dungeon ([1789FA] 3); else inside
  the location's map ([196A80] set, 86560) a building's by its kind
  (7DF35: 27h..2Ch) or the streets' by the climate's class (none at
  night: FFFFFFFFh straight back); outside the climate's table by day or
  night; table 13h when the argument is nonzero;
- a slot drawn about the player's level (+81h): 81 in 100 level-3 to
  level+3, to 95 0 to level+1, else 0 to level+2 (0 to 13h past level
  5); below 0 it is 0 to 5, past 13h 0Eh to 13h;
- drawn again while the creature is 0Ah, 1Dh or 2Ah with the settings'
  bit 4, or 12h/17h in a town with [196280].

The draw-again loop never ends only on an all-refused window; no window
of the game's 45 tables is one (checked), so the port's per-call bound
(`DRAWS`, `bound_stop`; the generator's bound.count at 25BFC reset at
each call) is a safety stop only. **A first version counted with
`Machine::count_bound`, whose count is per outermost run: 263D0's 200h
calls in one Engine turn tripped it and stopped the machine** (the
tables came out 0 and the markers unmapped) - counted per call now.

- `harness/gen_encounter.py` / `tests/encounter.rs`: 1500 cases, all
  exact (133 faults, 39 nights; the table pointers past 2Ch, the
  camera, location, player and settings at the top of memory, the
  location's edges, building chains with and without the flag and
  index, 96969696h).
- `tests/engine_encounter.rs`: the new game's markers hold creatures of
  the dungeon's table or table 13h; standing by each in turn makes its
  creature and the game goes on.

## 2. Point-blank missile hits: the original's order, kept

A missile let go at a creature within reach of its first step is hit
and queued (7D774) during the click, and the next frame's sweep (7DC28)
clears the hit queue at its start, before its 7D7BA casts it: the hit is
lost. The main loop (mainloop.rs `iteration`, compared against the
original's 101BE loop) runs the frame (with the sweep) before 81425's
walk, where the held missile is let go (5BCDE); the sweep's clearing is
7DC28's own (sweep.rs, its vectors). So the original loses it too - a
kept bug, not a divergence; nothing changed.

## 3. Picking: XnGine's 12A608 and the flats' 155508 ported

`src/xnpick.rs` (see its doc): 155508 walks the flats queue from the
last entry, each flat's corners by its kind through the drawer's own
routines (flatpoly.rs `by_kind`, now shared with 154E20), and takes the
first whose corners hold the point unprojected at its depth; 12A608
walks the point's row of the last frame's S-buffer for the span holding
x (its surface record is the answer, the point's depth and view point
in 120288..) and prefers a nearer flat.

Kept quirks: a point outside the view takes the original off its own
stack (the epilogue pops a value it never pushed) - the port stops
there (`bound_stop`, the generator at 12A6C3 reached without the push);
a row list made into a cycle is bounded (SPAN_LIMIT per call); the
depth's `div` overflows to the divide-error handler's 0.

- `harness/gen_xnpick.py` / `tests/xnpick.rs`: 1500 cases (135DE4
  stubbed and logged with its answer).

Routed in the Engine (enginemove.rs): 12A608, 13F4B (pick.rs for real
through it), and the click handlers 74024 hands on by kind: 75E08
items, 75EA2 people, 75FFF switches, 76460 chests, 76088 doors (the
last acting click's stack word 0), 762B6 corpses, 763C6 person-like
flats.

## 4. Creature animation and noises

- 62700 by address (the click, time, arrival, quest and building hook
  sets) now runs `ai::act` through the frame's AI hooks.
- 6310D: nothing reaches it by address - the frame's creature AI
  (`ai::frame`, run for real by frame.rs) calls `ai::noise` itself.

## Mutants

- `src/encounter.rs`: 69 mutants, all caught in the end. The first
  sweep missed the streets' tables of climate classes 2, 4 and 5 and a
  building of kind 0Bh (classes only a few climates give: 34h/ADh/E3h,
  A9h/E5h, 65h/E6h-E8h), a low location pointer and the south edge's
  top bit: the generator now weights those climates and kinds, draws
  low location pointers and full 24-bit edges.
- `src/xnpick.rs`: 48 mutants, all caught in the end. The first sweep
  missed eight - the flat's edges as exact ties, its depth's rounding
  and the flat/span depth tie, the signed compares for negative points
  and x's high half: an aimed block (300 cases on its own stream: an
  identity heading and scales equal to the flat's depth, so the point
  and the corners are placed exactly; spans of the depth giving the
  flat's exactly; views with negative left and top) catches them.
- Engine routes (enginemove.rs: 12A608, 13F4B, 62700, the pick's
  arguments): 4 of 4 caught. `flatpoly::by_kind` (the refactor out of
  154E20) is covered by flatpoly's own vectors, unchanged.

## Vectors

- encounter.txt: 1500 cases; xnpick.txt: 1800 (1500 random, 300
  aimed; 174 faults and 166 bounds in the random block).
