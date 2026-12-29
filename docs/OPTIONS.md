# Every option

Given after the `--` of the README's command:
`cargo run --release --features audio -- --gpu --fullscreen`.

The game starts the way the original's `main` does: the title menu, then
Load Saved Game or Start New Game. The whole PC keyboard reaches it, and it
uses its own bindings (the controls file Z.CFG names). The `audio` feature
is its sound, through `aplay` or `pw-play`.

- `--game FOLDER`: where your copy of the game is (its DAGGER folder, or the
  one holding it). Without it: `DAGGER_EXE` (the path of FALL.EXE),
  `../ESdagger` beside this repository, then Steam's own folder
- `--fullscreen`; `--mute`; `--gpu-size WxH`: the window's size
  (without `--gpu` the picture keeps the 4:3 shape the original's 320x200
  screen has on a monitor, black at the sides or above and below)
- `--saves DIR`: saves (and the keys set in Controls) kept under `DIR/DAGGER/` instead of the game's own
  `SAVE0`..`SAVE5`
- `--load N`: straight into save slot N, 0 to 5 (the title menu if it is
  empty)
- `--intro`: the intro movie before the title menu
- `--fps N`: the window's pace (about 73 frames a second by default, the
  game's timer moved on by each frame's share, as the original runs on a
  fast machine; `--fps 18` is a BIOS tick a frame, as the tests run it)
- `--quick`, `--class N`, `--quiz ABC..`: skip the title menu with a
  made character
- `--quest FILE`: the new game with one of the game's own quests already
  started (`--start 11,4CF,t --quest S0000977.QBN`: Daggerfall by night,
  with King Lysandus' ghosts in its streets from the first evening)
- `--gpu`: the modern renderer (game/src/gpu.rs, on Vulkan through wgpu):
  the world the original is about to draw, read out of the game each
  frame (src/scene.rs) and drawn at the window's size - sun and moon with
  shadows near and far, the game's own lamps casting theirs, shade in
  corners, glow, sun shafts, a slight relief on walls and ground, trees
  that sway, grass where the ground is green (`--gpu-no-grass` without),
  ghosts and wraiths as a pale light seen through,
  water, wet ground under rain, snow, the sky
  smoothed with its sun (a cloud deck under a dull sky, the sun hidden
  and a mist in the hollows), whole towns, the ground and its trees out
  to some 4 km as the original grows them, the land and other towns out
  to 12 km - with the original's interface, boxes and screens over it
  (the game's own Full Screen option, in its options box, leaves only the
  bars and compass, as Daggerfall Unity's view). The game is still the original's to the byte
  (tests/farview.rs), anti-aliased (4x multisampling) and widened to the
  window's shape (the sky from the game's own panorama, the interface
  kept to its own proportions; `--gpu-narrow` the original's framing).
  `--gpu-near` keeps
  the original's distance; the textures are blended between their
  texels (`--gpu-crisp`: the original's crisp pixels instead). With
  `--shot` or `--play`, `--gpu N` draws the shots at N times 320 x 200
  (`--gpu-size WxH` another size; `--minute M` and `--weather K` set the
  time and weather for a shot - K the kind, 3 fog, 4 rain, 5 snow, 128
  more overcast;
  `--date DAY[,MINUTE]` starts a new game on that day of the year (0 to
  359, 180 midsummer), in its season's pictures;
  `GPU_TRACE=FILE` writes each frame's game and GPU times; docs/BENCHMARK.md
  sets it beside Daggerfall Unity). It draws a
  1920x1200 frame in about 2 ms (dungeons) to 5 ms (woods, cities) on an
  RTX 3060 Ti
- `--shot F --song NAME --wav OUT --turns N` (with sound built in): one of
  the game's songs alone, N BIOS ticks of it, into OUT
- `--enhanced`: the special graphics mode (src/farview.rs). Outdoors the
  whole town about you is drawn, not the original's 75 m, the trees out to
  800 m and the world's terrain out to 4 km (`--far KM` another reach,
  `--relief R` the distant hills R times as high), lit and hazed to match.
  The game played is still the original's to the byte (tests/farview.rs);
  off by default
- `--terrain`: real terrain, a change to the game itself (src/relief.rs):
  every region's ground raised over the original's to its lore, the
  heights you walk on and every renderer draws, not a picture. The
  Wrothgarian Mountains and the Orsinium area get ranges up to a
  kilometre high, the Dragontail Mountains and the lands under them
  lower, sharper ones, High Rock's north high hills, its heartland and the
  Ilessan Hills rolling ones, its west and Hammerfell's rock stepped
  bluffs, the moors swells, the deserts dunes. Neighbouring regions'
  shapes blend at their borders, the coasts ease down to the original's
  shores, and towns and dungeon entrances stand level (try `--start
  10,0,t --terrain --gpu`; `examples/relief_places R` lists starts in
  region R). Indoors the game is the same (tests/relief.rs); off by default
- `--start R,L,t|d`: start a new game at region R, location L (hex),
  outdoors or in its dungeon
- `--no-fixes`, `--fix A,B`: the original's own bugs are corrected by
  default (docs/fixes.md); `--no-fixes` keeps them all, the game then the
  original's to the byte, and `--fix` corrects only those named
  (`--list-fixes`)
- `--play SCRIPT --out DIR`: headless, the input from a script (keys,
  clicks, typing, shots: game/src/script.rs) - for checking a change
  through the real screens; it can also place the player (`warp`,
  `stand`), set the clock (`clock`, `lapse`) and film (`rec`, `cut`,
  with ffmpeg, and its sounds when built with `audio`)
