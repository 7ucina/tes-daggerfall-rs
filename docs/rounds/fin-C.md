# fin-C: engine.rs's open route arms, first half

Audit-6's row C: the open engine.rs arms of docs/rounds/last-4-routes.txt
from 12B2D3 through 3A325 / 3AF3F (33 lines there; four of them the
same 4374C group line, three the 43CD6 group's, two the click screens'
group's). Every address of each arm was swept, not only the ones the
list names, so the sweep holds 40 mutants.

## Tests (tests/engine_routes.rs)

- `fin_c_routes_run`: each arm's port answers its address, and the
  address is not answered by default:
  - 12B2D3: the pointer moved.
  - 4F3F6's own 6CB53 and CB552: the sheet background loaded and shaded.
  - 142790: the key flush.
  - 69DAA: the ambient loops released.
  - 72916 / 73EDB: a hand drawn, the hands' pictures freed.
  - 28940: the old map files pruned. The DOS model's delete never
    touches the disk.
  - 417C8 / 4330A: the spellbook's and the options' openings.
  - 4374C through 43978: the nine options buttons.
  - 15F4E / 17348 / 1625D: the conversation's end, list click and ask.
  - 561D8: the item maker opened with 55E35, then closed (mode 0).
  - 5D97C: the magic-item list's close.
  - 5A1C8 / 5A3BC: a book's page picture (the count stepped) and the
    jump's field ([190D68] 4).
  - 75101: the pick popup's frame.
- `fin_c_click_screens_are_their_own`: click.c's frames 75968, 75BF2
  and 76826 and the closes 75A75 and 75CFF. Each has its screen up and
  escape down, and must free the picture at its own close's line
  ([188A9F]): 37Bh, 3BDh and 55Ch. That line catches the inner
  `Screen::Repair` / `Screen::Daedra` picks too. If one of those is
  renamed, the arm runs the generic menu's frame, which finds its screen
  not up, or its close, which uses the menu's line.
- `fin_c_option_screens_run_under_a_feed`: the sub-screens 43CD6, 43F9C
  and 445B5 run under a feed, stopped at their first arrow 8059B with
  `stop_at`. Each takes a frame's input and loads its pictures for real.
- `fin_c_movies_play_by_address`: 3A325 (the intro) and 3AF3F (the new
  game's three movies) play under a feed, each skipped by clicks, and
  the movie ends closed. As in engine_vid, the test skips without the
  CD's ARENA2.

## Sweep

`tools/mutate.py src/engine.rs engine_routes` renamed each address
(`0xADDR` -> `0xADDR_0`). Results: 40 mutants, 38 caught, 2 missed and
both equivalent, 0 not applied, 0 build failures (4226 s).

- **Equivalent: 4F3F6's 6CB53 arm** (engine.rs:600). Renamed, the
  closure falls to `self.answer(6CB53, args)`. `Defaults::answer`
  answers 6CB53 itself (engine.rs:681) with the same call,
  `disk::load_file(m, self, args[0], args[1])`, so it is the same port,
  the same hooks and the same result.
- **Equivalent: 4F3F6's A0024 arm** (engine.rs:605). Renamed, it falls
  to `self.answer(A0024, args)`, which `enginelast::route` answers first
  (enginelast.rs:95) with the same `heap::release(m, args[0], args[1],
  args[2])`.

Open from row C: none.

## Checks

After merging master (11cc469; one conflict in tests/engine_routes.rs,
where both sides appended tests and both are kept):

- `tools/quick.sh engine_routes`: ok, exit 0.
- `TESTS=engine_routes LEAKCHECK=1 tools/test_all.sh`: 1 binary, 0
  failed, exit 0.
- `cargo clippy --release --all-targets`: exit 0, no warnings.

No generator was added or changed, so there are no vectors to compare
with and without LEAKCHECK.
