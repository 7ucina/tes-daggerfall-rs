# Status (2026-10-28, master d410413 + audit-8's fixes)

A bit-exact Rust port of Daggerfall's FALL.EXE, checked routine by
routine against the original running under unicorn (docs/HARNESS.md).
Measurement details: docs/rounds/audit-8.md (this audit), audit-7.md, audit-6.md, audit-5.md,
audit-4.md, audit-3.md, audit-2.md, audit-coverage.md and reach.md.

**Verdict at audit-8: done** - every item of the definition below holds (audit-8.md).

## Done

- **Routines.** Nothing is left in coverage.py's open classes
  (`ported`, `exercised`, `hooked`, `none-*`) for game code, the
  libraries or XnGine. Game code (2298 routines, 574 KB): **94.6%
  tested**, 4.6% dead, 0.7% modelled/stubbed, 0.1% unreachable.
  Libraries (758, 98.5 KB): 39.0% tested, 32.4% unreachable behind named
  guards, 18.8% modelled/stubbed, 9.8% dead. XnGine (358, 81 KB): **97.5%
  tested**, 2.4% stubbed, 0.1% dead. `tools/coverage.py --classes
  --traces DIR` reproduces this (DIR from tools/trace_reach.py per
  generator). A dead/stubbed/modelled/unreachable note now decides a
  routine's class before the static rule (fin-H).
- **Reachability.** All 255 generators traced at full case count:
  2792 routines run under some differential test (audit-8); every
  routine counted tested is among them, no dead or unreachable one is;
  every inline note's routine runs in its own test's trace. Every dead note re-checked with rawrefs/fixrefs,
  every library unreachable note with libguards.
- **Tests.** 255 generators and vector files, 268 test binaries. Every
  merge runs tools/gate.sh (cached regen, all tests, LEAKCHECK on touched
  tests, faultcheck on changed vectors, clippy for the crate and the
  viewer).
- **Whole turns.** tests/turns.rs runs the original's main loop and
  `Engine::turn` side by side and compares the full 320x200 screen and
  DGROUP every turn: **1177 turns in 23 blocks** all match - Privateer's
  Hold, outdoors, a town, rain, snow, the compass, resting, passing out,
  two fights, a fall to the death through the death ending, a door in
  town, a house entered and left, save then load, a store entered and
  left, a quest-giver clicked, buying a book with a haggle, the automap
  in a dungeon and in a house, the restart after a death into a loaded
  game, a whole new game from the main menu through creation into the
  tutorial, a conversation through the talk screen, and a journey on
  the travel map.
- **Engine defaults.** 43 addresses over turns and every engine_* test:
  36 answered by default (hardware/extender noted stubbed, the shut-down,
  the fatal box, screens shown only under a feed) and 7 only marked
  `noop`; none a ported routine (CE8A0 now runs its port, fin2-e).
  That counts what those tests reach: play-testing on 2026-12-28 found
  about 100 more ported routines reached by address and answered 0 (the
  bank's buttons, the spell shop, training, the court), now connected in
  src/enginelinks.rs and checked by tests/engine_links.rs.
  A second pass the same day (random play over every screen, 1.9 million
  frames) found nine more, buttons only one of their screens ran (the
  potion maker's, the item maker's tabs and list arrows, the spell
  shop's Exit, the spellbook's icon); and three freezes or stops: the
  history page, a map note with an arrow held, and the endless-loop
  limits (`count_bound`) adding up over a long-open screen's frames
  (`Machine::frame_shown` starts them over).
  Then: Exit on the title did nothing (the quit routine returned to the
  menu's loop: `Machine::ended_stop` gives a loop no frame once the game
  has ended); a light far off read past the memory and stopped the game
  (rendertex.rs `light`, `Machine::playing`); and an empty slot loaded
  from the title starts a game with no character, the original's own
  (the optional fix LoadScreenBack).
  Then some 1,700 places and 228 quests started and walked, and long games
  saved and loaded as they went: a loaded creature's animation is cleared
  (C010F was answered 0); a quest whose text file the game lacks no
  longer takes TEXT.RSC's handle with it (msgbox.rs `file_box`, played
  games only). The original's own there: offering such quests, and two
  quests in one building ("Duplicate quest map ID." at the next save) -
  the optional fixes QuestWithoutText and QuestPlaceTwice.
  Then every monster fought, every spell cast, items of every group used,
  diseases run for weeks and long stays in dungeons: who hears a blow
  (6328F) was answered 0 from a click's or a link's attack; and a touch
  spell an item readied, held on leaving a dungeon, ends the original
  ("error 2", seen in DOSBox-X) - the optional fix HeldSpellLeft.
  Then characters made through the title's screens (every class, custom
  ones with their advantages), journeys, deaths, the shapechanged, and
  the modern renderer over towns and dungeons; and the memory of both
  compared at the title and with one save loaded (alike but for clocks,
  handles and the sound card's). Three of the port's own: a frame's step
  of 55 ms set at the title, so each box of a character's making had them
  fall a little and land, some hurt or dead, in the first turn (the
  original's step is 0 until a frame has run); the mouse went to 319, 199
  where the driver's range is 310, 194 (CE69A), and a right click at the
  right edge picked a point off the screen, which cut the turn short
  (engine.rs `MOUSE_MAX`); and CDD81(0) did not wipe the screen after the
  frame it shows (143B80), so the transport box kept the view and the
  mouse left arrows over it (screen.rs `after_shown`).
  Then every command-line option with good and bad values, `--enhanced`
  outdoors by season and hour, ships, and games of many weeks. The
  port's own: a bad option value ended in a panic, or was passed over
  without a word (game/src/options.rs checks them all first); the long
  view's far hills came out teal or near black (the band's average colour
  was shaded, not its texels: farview.rs `ground_colours`), and the
  original's own cut-off showed through it as a pale tree and a blue
  line; and a game stopped by a loop's limit (`Machine::count_bound`,
  set for recorded runs) while creatures were made waited for ever for a
  picture (creature.rs `create`): the limits are 64 times as wide in a
  game played, and the wait ends when the run has stopped. The original's
  own: the two weeks a nymph's blows cost roll for encounters throughout,
  and the crowd that makes can end the game ("internal error at 206 ...
  Insufficient texture memory", seen in DOSBox-X with two weeks passed at
  once in the wild) - the optional fix CollapseCrowd.
  Then (2026-12-29) the real window in a Wayland desktop, with real keys
  and mouse, and random play with every optional fix on (some 600 games,
  1.7 million frames: nothing stopped). All in the window's own code, which
  the tests that feed the Engine never pass: keys held while another window
  took the keyboard stayed down (Alt after every Alt+Tab); a key or click
  let go within a frame was lost; the mouse-look (VIEW in the controls)
  turned only as far as the cursor could go (now held in its place, its
  motion read: game/src/held.rs); the desktop's cursor showed over the
  game's; with `--gpu` the world was drawn over the character sheet and the
  inventory (the opening turn's scene kept with the screen's picture); and
  `--gpu` on Wayland waited a second for a frame after every few (Fifo;
  Mailbox now). The original's own: loans overdue - the optional fix
  LoanCollectors.
  Then, the same day, the game with its sound on (every round before was
  muted), a stand-in for `aplay` timing what reached it. Silent: the title,
  a new character's screens, the movies, and every map, box and menu that
  runs its own loop inside a turn - the timer was raised once a turn; now at
  each frame shown (`engineaudio::frame`, `Defaults::listener`). Sounds came
  half a second late (aplay's own buffer; a tenth now); `pw-play` without
  aplay never played (it wants `--raw`); a movie's sound blocks are joined
  without a gap. The controls screen's file (BETAPLYR.DAT: keys, mouse) was
  never put on the disk, so changed keys were lost at each end; it is now,
  each file is written whole, closing the window waits for a save on its
  way, and one that fails is said in the window's title. Enter held when the
  save's name was asked for answered it at once (the front end's keys are a
  keyboard's now, told once and repeated: `engine::Keyboard`), and with
  VIEW on the cursor was held on the save and load screens.
  `tools/silent_hooks.py`: 0 silent; `--stores`: two model stand-ins
  (FrameHooks::stale, FlcHooks::dac_read).
- **Fed input.** Every Engine input loop on daggerfall's paths presents
  a frame or lets its key go through the feed (audit-7's sweep; the
  intro's and questionnaire's input, the sheet's and logbook's Escape
  and the note editor fixed by fin-I and audit-7).

## What "done" means for the whole port

1. **Every reachable routine is accounted for**: tested (ported and run
   under a differential test, cited), or `modelled`/`stubbed` in
   tools/coverage_notes.tsv with evidence, or `dead` from raw references.
   coverage.py's `ported`, `exercised`, `hooked` and every `none-*` class
   empty for game code and XnGine; for the libraries, every routine a
   game path reaches is tested and the rest are noted unreachable.
2. **Zero unowned Engine defaults**: the ENGINE_DEFAULTS inventory over
   turns.rs and every engine_* test lists only addresses noted `stubbed`
   (hardware/extender, by design on both sides) or shown only when a
   front end feeds input.
3. **The playable path is on ports**: daggerfall's intro, character
   creation, a new game, walking, fighting, talking, trading, travel,
   resting and save/load run without a by-address stand-in other than
   the stubbed hardware; tests/turns.rs covers each with whole-turn parity.
4. **Clean checks**: the full LEAKCHECK suite passes, faultcheck finds no
   uncompared fault line, clippy is clean, every round's mutation
   survivors are equivalent or documented unreachable.

## Remaining work (audit-8.md)

None. audit-7's list is closed (fin2-a..fin2-f: CE8A0 run in the
Engine, the old survivors caught or argued, the three weak arguments
replaced by aimed cases, lock()'s steal branch reached). audit-8's fresh
sweep of every round doc found three old survivors no audit had listed
and closed them: xnanim's op 9 clear (gen_viewobj's aimed op-9 cases),
3FDD2's distance in the Engine route (a stand-still route test), and
234EB's answer on a fault (equivalent). It also answered fin-2a's
question: no shipped building can make the original's automap take a
kind 2Bh's fall-through (only a building's outside has +1Dh set, and it
is the camera's parent, never walked). **Open mutation survivors: 0.**

## Playing and the optional fixes

- **daggerfall plays the game** (docs/OPTIONS.md): it starts as main
  does (Engine::restart into the title menu), shows the game's own
  screen, takes the whole keyboard and the mouse (the icon bar through
  `mouse_at_read`, checked against the original in the 24th turns block),
  and keeps saves on disk. Fed creation through `new_game_fed` keeps the
  name and frees the player (tests/engine_fedintro.rs).
- **Fixes mode** (docs/fixes.md): 16 of the original's own bugs, each
  reproduced in FALL.EXE under the harness first (docs/fixes-catalogue.md,
  harness/confirm_fixes.py) and corrected only behind its bit; off is
  the original to the byte: the default for the Engine and the tests, while
  the game played has every fix on (since 2026-12-29; `--no-fixes`). Tests
  tests/fixes_*.rs show each both ways.
- **Catalogue:** 18 fixes (bits 0..17). fix-investigate-2 confirmed and
  fixed ForbiddenHandToHand and OpenSpellLockLevel, and showed
  LycanthropyRecastCrash is RecastMissingSpell (covered); fix-thumbnail
  added ShortcutSaveThumbnail (bit 18). fix-investigate-3 (2026-12-27)
  took the remaining Unconfirmed rows: DroppedGoldVanishes, LycanVampire,
  InfoArmourValue, InfoDamageRange and ItemMakerWeaponOnly confirmed and
  fixed (bits 19..23, 24 fixes in all), SkillsOver100 and the poison
  immunity report shown not to be bugs of 1.07.213. Still unreproduced:
  the High Elf paralysis report alone.

## Known debts (still open, from docs/rounds/*.md)

- **Audio:** the digital driver HMIDRV.386 isn't emulated (the front end
  mixes voices; A2504 stays a stand-in), nor is the OPL2 driver (a
  separate file, not FALL.EXE's code); 85CFC is ported (shutdown.rs); the song paths the shipped songs never take
  (controllers 6Ah/6Bh, sysex, channel stealing) are tested on synthetic
  songs (last-3, fin2-b, fin2-f).
- **Coverage gaps in tests:** no interior view case; the
  automap's town cases still stub 27A10; weather windows of zero size
  (the ICEBP divide resume); the Intro adapter's second-pass write-backs;
  pflc's >100h-frame trim (unreachable by the data); heap growth through DOS
  for never-booted images is a stop, not modelled (quests-5).
- **Harness:** ICEBP step-over after the game's #DE handler; unicorn
  write hooks miss writes by arena-generated drawer code.
- **Tools:** trace_reach.py can't see a routine a stub sometimes lets run
  (an undercount: conditional `record ... unless` stubs hide 6 tested routines); a full trace at full case counts takes ~3.3 h at 5 jobs; turns, spellshop and vid need about 2400-3000 s each.
- **Engine conveniences:** daggerfall's audio uses aplay/pw-play;
  `Options::sound` off by default; `--create` untried interactively.
  Then, the same day, ten of the original's bugs that Daggerfall Unity
  corrects and the fixes lacked (bits 31..40, tests/fixes_unity.rs), and the
  quest patch DFQFIX 3.3 (157 files, 75 quest programs). FALL.EXE and the port
  load every one alike (gen_qinit on the patched files, two seeds, 508 cases).
  Each was then started in three regions with the fixes off and on, all its
  texts read, saved, loaded, 45 days passed, saved and loaded again; the
  shipped versions of the same quests likewise. With the fixes on none failed
  but S0000100, once: its enemies left standing for 40 days fill the object
  memory, patched or not. With them off, the known QuestPlaceTwice, and two of
  the original's own that nobody had named: QuestMapMark and QuestNowhere
  (bits 41, 42, tests/fixes_quests.rs). The patch's own fault: A0C00Y06 and
  A0C10Y05 seek their first place next to itself, so they are never offered
  (FALL.EXE: 0 of 124 tries, the shipped ones 58).

## Checks at this audit (audit-8.md)

- **LEAKCHECK=1 tools/test_all.sh:** 268 binaries, 0 failed (1870 s).
- **faultcheck on all vectors:** 157 files with fault lines; 155
  compared, 0 uncompared; sosdigi and xninit carry no digests, as before.
- **cargo clippy --release --all-targets:** exit 0, no warnings (crate
  and view/), before and after audit-8's fixes.
- **Full trace:** 255 generators at full case count, all exit 0; 2792
  routines run; every tested routine runs in some trace; no dead or
  unreachable one does; every inline note runs in its test's trace.
- **Engine defaults run:** turns + every engine_* test pass.
