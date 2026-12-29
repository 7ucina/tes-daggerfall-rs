//! Where the player's own copy of the game is: --game FOLDER, DAGGER_EXE,
//! ../ESdagger beside the repository, or Steam's own folder; and, where it
//! is in none of them, what to do about it in plain words.
use std::path::{Path, PathBuf};

/// 1.07.213's FALL.EXE: its size and its FNV-1a.
const SIZE: usize = 1_864_183;
const FNV: u64 = 0xAFCD_8906_1CDC_8FF5;

/// Steam's folder for the game, under its steamapps/common.
const STEAM: &str = "steamapps/common/The Elder Scrolls Daggerfall";

/// `name` in `dir`, in whatever case the disk has it.
pub fn child(dir: &Path, name: &str) -> Option<PathBuf> {
    let mut hits: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|e| e.path())
        .collect();
    hits.sort();
    hits.into_iter().next()
}

/// The FALL.EXE of a DAGGER folder (its data, ARENA2, beside it) at `at`,
/// or a folder or two under it: DAGGER, or Steam's DF/DAGGER.
fn within(at: &Path) -> Option<PathBuf> {
    let at = if at.is_file() { at.parent()?.canonicalize().ok()? } else { at.canonicalize().ok()? };
    let sub = child(&at, "DAGGER");
    let steam = child(&at, "DF").and_then(|d| child(&d, "DAGGER"));
    // (a folder of another name last: the game's own paths say DAGGER)
    [sub, steam, Some(at)].into_iter().flatten().find_map(|d| {
        child(&d, "ARENA2").filter(|a| a.is_dir())?;
        child(&d, "FALL.EXE").filter(|f| f.is_file())
    })
}

/// Where Steam may keep its games: Linux's places, then Windows'.
fn steam() -> Vec<PathBuf> {
    let mut at = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        for d in [".steam/steam", ".local/share/Steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam", "snap/steam/common/.local/share/Steam"] {
            at.push(home.join(d));
        }
    }
    for v in ["ProgramFiles(x86)", "ProgramFiles"] {
        at.extend(std::env::var_os(v).map(|d| PathBuf::from(d).join("Steam")));
    }
    at
}

fn stop(what: &str) -> ! {
    eprintln!(
        "{what}

This needs your own copy of Daggerfall, version 1.07.213. It is free on Steam:
  https://store.steampowered.com/app/1812390
Install it there and start this again. If your copy is somewhere else, say where:
  cargo run --release --features audio -- --gpu --game \"/path/to/the/game\"
(the folder called DAGGER, with FALL.EXE and ARENA2 in it, or the one holding it)"
    );
    std::process::exit(2)
}

/// The FALL.EXE to play, or the program ended with what to do.
pub fn game(asked: Option<&str>) -> PathBuf {
    let exe = if let Some(dir) = asked {
        within(Path::new(dir)).unwrap_or_else(|| stop(&format!("Daggerfall is not in {dir}: no FALL.EXE with an ARENA2 folder beside it.")))
    } else if let Some(p) = std::env::var_os("DAGGER_EXE").map(PathBuf::from) {
        if !p.is_file() {
            stop(&format!("DAGGER_EXE names {}, which is not there.", p.display()));
        }
        p
    } else {
        let beside = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ESdagger");
        let places = std::iter::once(beside).chain(steam().into_iter().map(|s| s.join(STEAM)));
        places.into_iter().find_map(|d| within(&d)).unwrap_or_else(|| stop("Daggerfall was not found on this computer."))
    };
    if let Some(d) = exe.canonicalize().ok().and_then(|e| Some(e.parent()?.to_path_buf())) {
        if !d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("DAGGER")) {
            stop(&format!("The game's folder must be called DAGGER: rename {}", d.display()));
        }
    }
    let same = std::fs::read(&exe).is_ok_and(|b| {
        b.len() == SIZE && b.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, &c| (h ^ c as u64).wrapping_mul(0x100_0000_01B3)) == FNV
    });
    if !same {
        eprintln!("{} is not version 1.07.213's, the one this was made from: it may not work.", exe.display());
    }
    exe
}
