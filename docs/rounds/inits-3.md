# inits-3: 4ED36's set-ups for real, main's file steps, Engine = scene.py

## Routed (already ported elsewhere, now called directly from gameinit.rs)

8036E `walk::set_regions`, 4F47C `newgame::new_world`, 1FE74
`map::load_tables`, 3522C `calendar::roll_weather` (with 1FFF1's climate
kind), 1B69D `factiontxt::load_text` (its box through the archive hooks),
77B03 `music::set_tables`, 7B0FC `save::clear_maps`. The Engine's
`Defaults::game_call` special case for 1FE74 is gone.

## Ported

- `src/setups.rs`: 3F5EF pop-ups (+3F630 select), 3D39D TEXT.RSC handle,
  50A90 casting animations (+50B02 free), 503AD FLATS.CFG (+ its parsers
  50607/5065A/505A3/50540, which count 6CB53's length down), 60FC3
  MAGIC.DEF, 50F81 save directory, 5F81F dungeon class files, 802B2 pointer,
  850EF model pool, 99689 colour tables (+CE663 ramp), 7EEAF, 50FFD, 7E066
  timer start (+7F671), 277FC step bob, 346C4 sky (+C816E cloud field,
  C82C2 sphere point).
- `src/xninit.rs`: 15C200 span buffer (was a TexHooks call; texture.rs
  now stops after it when it ends the game) and 12B45B pointer set (plain
  memory, not hardware).
- `src/gameinit.rs`: main's copyfile.dat check (10010's 100B2..100FB:
  open O_RDWR|O_CREAT|O_BINARY, close; the failure's message/exit through
  ConfigHooks) and 44D03(0), the version read (verstr.dat under the HD
  root, else the CD root, 50h bytes into 1903A4; the scanned build number
  only reaches the off debug print A148C; 44D03(1) not ported). The Engine
  runs both in main's order.

What's left by address in 4ED36: XnGine's timer drivers 152B00/152C40,
the PIT read CE8B2 (answered per case) and the sound start-up 68A1D.

## Bugs found

- 503AD finds its record again from [195C90] at every store; a line
  copied to 1903A4 without a CR (the file's length counter already run
  out) can run over the count. The first port cached the record.
- gen_gameinit: C's exit 9DB11 after XnGine's file error ran the C
  library's teardown (stream flags, heap) in the original; it now stops
  at the call, as gen_config does.

## Vectors

- `gen_gameinit` / tests/gameinit.rs, 80 cases: answers now carry the PIT
  count; [196281] planted. Log holds only c 152b00/152c40/ce8b2/68a1d, the
  driver call, waits, shut-downs and boxes. ~190 s to generate (each case
  now runs the set-ups' file loads for real).
- `gen_setups` / tests/setups.rs, 150 cases: each set-up alone on the
  post-4ED36 session with planted inputs (any EAX for 3F630, cast slots
  0/freed, made-up FLATS.CFG and MAGIC.DEF, missing save roots, dungeon
  count and [[195BF8]], timer and bob state, colour and sky tables).
- `gen_mainchecks` / tests/mainchecks.rs, 200 cases: the copy check (name
  planted, copyfile.dat present) and 44D03(0) (verstr.dat planted, removed,
  under the CD root; roots planted). The copy check's failure path isn't
  reachable in either DOS model (create always succeeds).

## Engine vs scene.py after 4ED36

Method as in inits-2 (scene.py's steps to the end of 4ED36 against the
Engine's memory at the end of `init_game`), plus a malloc trace (A95CE
on both sides). Now:
- every malloc matches in size and order (61), the heap layout and every
  pointer to it match; DOS handles match (archives 7..A);
- the ~208 KB was XnGine's span buffer 15C200 (4E620h bytes), a hook
  until now, plus the set-ups' own allocations; the "one more file" was
  3D39D's TEXT.RSC handle, held open (not 44D03/9DC59);
- 1903C8's 44 spaces were 44D03's version text (main's, now run);
- left, Engine-only scaffolding: its disk tables at 360000/368000 (the
  start-up scan isn't ported) and "MAPSAVE.SAV" at 1A5B88 in capitals
  (the image holds it in lower case). 323 → 127 bytes, 62 → 3 runs.

## Mutations

- src/setups.rs: 69 + 20 re-run with tests/setups.rs + 3 new; missed 2,
  equivalent as reached: the site lines of 5F81F's first sprintf (0x2B6)
  and of 50B02's frees (0x2F2 + k): overwritten by the next site before
  anything reads them.
- src/gameinit.rs wiring: 25; missed: `roll_weather(m, 0)` (the session's
  climate kind is 0), the second `set_regions` (802B2 already ran it;
  idempotent); 7EEAF's call was missed until [196281] was planted.
- main's checks: 11; missed: 44D03's first site line (overwritten by
  0x5C's before it's read).
- xninit: 8; missed: the pointer copy's last dword (the 16x16 picture's
  last rows are the cleared buffer's zeros, so nothing differs).
