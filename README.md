# Daggerfall in Rust

![The city of Daggerfall over its rooftops, drawn by the port's modern renderer](docs/screenshot.png)

The Elder Scrolls II: Daggerfall (1996), rebuilt to run on a modern computer
without DOS or an emulator. It plays by the original's exact rules with its
[known bugs fixed](docs/fixes.md), and can draw the world with modern lighting,
shadows, weather and long views.

You need your own copy of the game, which is free on Steam.

## How to play

This is tested on Linux, with a graphics card that supports Vulkan. The code
also compiles for Windows, but nobody has tried playing it there yet, and it
would have no sound.

**1. Get Daggerfall.** Install
[The Elder Scrolls II: Daggerfall](https://store.steampowered.com/app/1812390)
from Steam. It is free. (If Steam says it isn't available on Linux: right-click
the game, Properties, Compatibility, and tick the box to force a compatibility
tool.) You don't need to start it.

**2. Get Rust and a few tools.** Install Rust from
[rustup.rs](https://rustup.rs). You also need git and a C compiler; on Ubuntu,
Mint or Debian:

    sudo apt install git build-essential

**3. Download this and play.** In a terminal:

    git clone https://github.com/7ucina/tes-daggerfall-rs.git
    cd tes-daggerfall-rs/game
    cargo run --release --features audio -- --gpu

The first start takes a few minutes to build; after that it starts at once.
Next time, only the last two lines are needed.

## Controls

These are the original's own keys.

| Key | Does |
|---|---|
| Arrow keys | Walk and turn |
| Left click | Use, open, pick up, talk |
| A | Draw or put away your weapon |
| Right button held, mouse moved | Swing your weapon |
| Escape, then Controls, Mouse, View | Look around with the mouse (Enter brings the cursor back) |
| J | Jump |
| Page Up, Page Down | Swim or float up and down |
| F1, F2, F3, F4 | Click to steal, grab, look, talk |
| F5, F6 | Character sheet, inventory |
| Backspace, Q | Spellbook, cast the last spell again |
| M, W | Map of where you are, travel map |
| L, N | Logbook, notebook |
| R | Rest |
| I | Your condition |
| Escape | Options: save, load, quit |

## Useful options

Add these to the end of the command, after `--gpu`:

| Option | Does |
|---|---|
| `--fullscreen` | Fills the screen |
| `--no-fixes` | Keeps the original game's own bugs, which are otherwise fixed |
| `--terrain` | Real hills and mountains in place of the flat land |
| `--load 0` | Goes straight into your first save (0 to 5) |
| `--mute` | No sound |

Leave out `--gpu` for the original 1996 look. [All the options](docs/OPTIONS.md).

## If something goes wrong

- **"Daggerfall was not found on this computer"**: your copy isn't in Steam's
  usual place. Say where it is, with the folder that has `FALL.EXE` and
  `ARENA2` in it:

      cargo run --release --features audio -- --gpu --game "/path/to/DAGGER"

- **"It may not work"**: your copy is another version. This needs 1.07.213.
- **No sound**: it plays through `aplay` or `pw-play`. On Ubuntu, Mint or
  Debian: `sudo apt install alsa-utils`.
- **No window, or an error about graphics**: update your graphics driver, or
  leave out `--gpu`.

Your saves, and the keys you set in Controls, are kept in the game's own
folder, so games saved in the original load here too.

## More

- [How it compares with Daggerfall Unity](docs/BENCHMARK.md)
- [The bugs it fixes](docs/fixes.md)
- [How it was made and tested, and working on it](docs/DEVELOPING.md)

This is an unofficial fan project, not affiliated with or endorsed by
Bethesda Softworks or ZeniMax Media.

## Licence

MIT (LICENSE), for this project's own code; it gives no rights to the game,
which belongs to its owners. The optional `audio` feature uses `nuked-opl3`,
which is LGPL-2.1-or-later.
