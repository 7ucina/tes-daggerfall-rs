# Damage traits and the terrain lookup

Audit 8 leftovers from the wiring sweep: 2F369 (black-out), 5A9F8
(weapon casting) and 20057 (terrain) from their callers.

## Real now

- **20057 from the save loader's tree section** (95663c4):
  `TreeLoadHooks::place_player` defaults to `map::terrain_at` (it notes
  the climate under the position read from SAVETREE.DAT). gen_burial's
  load and tree parts run on RegionWorld with its tables (CLIMATE) and
  stop stubbing 20057; tests/burial uses the default. All 300 loadarea
  and 150 loadtreearea lines changed (the stub's call gone, the climate
  bytes noted). Mutants (burial): call dropped, x/z swapped, position
  moved 800000h caught; moved 8000h missed - one map pixel, inside the
  same climate run (not a wiring gap). **Caught now** (fin2-d): that held
  only for the random positions, not for a save made beside a climate
  edge. gen_burial's load part has an aim 1 (60 cases, its own stream,
  after the 300): positions whose map pixel's climate, asked of the
  original's 20057, differs from the next pixel's in both x and z. All
  four one-pixel moves (x or z, +8000h or -8000h) are caught by burial.
- **20057 from qcom's travel time** (5e82854): `QcomHooks::terrain`
  defaults to `map::terrain_at`. gen_qinit's qcom part (gen_qcomload)
  builds its region-17 session with the tables and no longer writes the
  terrain formula over 20057, so the original runs its own lookup - every
  one of the 60 cases asks it 300-2400 times through the set-up's clocks.
  tests/qinit answers qcomload lines with the real lookup on a
  with_tables session; qinit.txt keeps the formula and regenerates
  byte-identical. All 60 qcomload lines changed (54 ok, 6 faults).
  Mutants on `map::terrain_at`: the DFh climate test and the kinds-table
  read caught by qinit; the climate number noted at 19627B (not in
  qinit's digests) caught by burial. The adapters relying on the default
  (click, building, inventory, damage, arrive, qmisc, quests, saveload)
  still pass - none reaches 20057.
- **2F369 from a monster's hit** (a165061): `HitHooks::black_out`
  defaults to `damage::black_out` (screen cleared, two weeks of time
  passing, the clock waited on), its callees through new HitHooks
  methods `hit_time`, `hit_screen`, `hit_real_rumours` (defaults panic /
  true; every existing implementor overrides black_out). New
  `gen_hitblack.py` = gen_crime PART 'hitblack' on gen_crime's
  time-passing session: 160 hits 2F02C on their own stream (seed*1000+2),
  career mostly 10, fatigue near the drain's reach; 30% plant fatigue at
  exactly the drain's roll << 6 (+0/+1/-1), the roll computed from the
  seed. 61 lines black out, 6 fault. tests/crime's loop became
  `run(file, ...)` with a `hitblack` op (monster_hit under common::run).
  crime.txt regenerates byte-identical. Mutants (crime) 5/5: the default's
  call dropped, hit_time/hit_screen answering 0, real_rumours inverted,
  f == 0 -> f <= 1 (caught once the roll-aimed cases landed). ~7 s.

## Still hooked

- **5A9F8 (weapon casting) from the damage callers**: its call site's
  arguments are already compared (98 death lines log `cast spell target`)
  and the routine is checked directly by gen_effect's strike blocks (900
  cases). A real default needs DamageHooks to answer the whole effect
  runtime (EffectHooks = SpellHooks + DamageHooks + ItemHooks +
  MissileHooks) - a by-address adapter like linkframe's `Via` plus a
  `cast_call`/stale-word hook - and gen_death would need gen_effect's
  runtime stubs (missilestubs, 3A0C0/5AFD5, the planted spellbook, the
  landing's stale capture). Not done this round.
- **20057 in travel**: already on real terrain in gen_region (travel's
  pixel cost); gen_travel keeps its formula.
- **20057 in qinit.txt's own cases**: they keep the formula (the main
  stream); the quest set-up's real lookup is covered by qcomload.
