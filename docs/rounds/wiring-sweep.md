# Wiring sweep (audit 8 queue #6-#9, minus the frame)

## Now real

- **87281, the house's front door, from the attack's break-in**
  (attack.rs 7D... bashed front door, after 287BD). `AttackHooks::front_door`
  defaults to `keep::front_door` through `AttackEnter`: 7CBA1, 3F09F and
  69938 go through the damage hooks (`message`, `message_id`, `sound`, as
  dmgstubs tags them), 70370 and 138E4 run ported (`guild::count_toward`,
  `attack::judge_lock`), the rest by address. gen_attack no longer stubs
  87281; it stubs the front door's unported callees (60430, 6077F, 5F75B,
  69D36, 76CF7; 9A6D0 answers bit 3 of its first argument on both sides).
  191 attack lines changed (every break-in), 126 run the whole front door;
  the random draws are unchanged. Mutants 3/8; the misses can't show from
  the attack - it sets the record's +0Fh bit 10h first, so 86F50 returns at
  that flag and never reaches the lock pick (69938, 70370) or the judgement
  (138E4); the `?` after the call and the archive box only follow a fault
  (rolled back).
- **287BD from click's adapter**: the by-address override is gone, so the
  map note runs `keep::mark_place` there too. No click vector reaches it
  (tests/click's attack_call panics on 287BD and passes), so it's
  untested from click; attack, talk and keep test the routine.
- **5AAE4, the links' trap spell** (6480F kind 9): `LinkHooks::cast`
  defaults to `linkframe::cast_real` = `effect::add_effect` over `Via`,
  which now also answers SpellHooks, ItemHooks, MissileHooks and
  EffectHooks by address (5ABE6, the cast proper, ported); the landing's
  stale word from `cast_stale` (default 0). gen_linkframe aim block 3
  (seed*1000+3, 200 lines after the 2600 earlier, byte-identical): crafted
  spellbook entries cast for real (5AAE4 real only from 6480F; the runtime
  stubbed as gen_effect does; 2F490 real inside the cast; 5B408's stale
  slot planted 0): 190 ok, 10 faults. Mutants 6/18; the 12 misses can't
  show from the links:
  - the `?` and the fault check before the cast: only after a fault
    (rolled back) or a game end (none reached);
  - the stale word (`^1`, default 64h): read only when a spell lands on its
    own record; the links' target is always the player;
  - 5ABE6's interception (2 mutants): 5ABE6 is cast only from the hit
    queue (the frame's 7D7BA), not from 5AAE4;
  - paper doll, hands: only from 5AFD5's 5Ch change of shape;
  - notice and the three item hooks: only from the item window's actions,
    which the type-28h open reaches without clicks.

## Still hooked, and why

- **20057 in qcom, qinit, travel and the tree loader**: their generators
  answer it with a formula patched in as code on both sides (travel time
  deterministic without region tables), and many QcomHooks adapters rely
  on the by-address default. terrain_at itself is checked on real regions
  in gen_region (2010F/20057/2001F, and travel's pixel cost through
  RealTerrain). Wiring it needs CLIMATE (1FE74) in each of those sessions.
- **5A9F8 (weapon casting) in the damage generators**: DamageHooks has no
  effect runtime (EffectHooks needs Spell/Item/Missile hooks), so a real
  default means every DamageHooks implementor (dmgstubs' ~8 generators)
  growing them. gen_effect runs 5A9F8 for real (strike blocks).
- **2F369 (black-out)**: HitHooks has no time-passing or screen hooks;
  the real black-out passes two weeks. Same breadth problem; one blow line
  reaches it.
