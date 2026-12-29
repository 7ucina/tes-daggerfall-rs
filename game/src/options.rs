//! The command line looked over before anything starts: an option that
//! isn't one, or a value it can't take, said in plain words instead of
//! being passed over (a misspelled --fullscreen, --load 9) or stopping
//! the program later (--class 18, --gpu-size 0x0).

/// What follows an option.
#[derive(Clone, Copy)]
enum Takes {
    Nothing,
    /// Anything: a file, a folder, a name.
    Any,
    /// A whole number between the two.
    Whole(u32, u32),
    /// A number, above the first or (`true`) from it.
    Number(f64, bool),
    /// --gpu: a whole number between the two, or nothing.
    Maybe(u32, u32),
    /// --gpu-size: WxH, each 1 to 8192 (the renderer's largest picture).
    Size,
    /// --start: REGION,LOCATION,t|d, the numbers in hex.
    Start,
    /// --date: DAY[,MINUTE].
    Date,
    /// --quiz: answers a, b and c.
    Answers,
    /// --press: scan codes in hex, commas between.
    Scans,
    /// --minute: a whole number in hex.
    Hex,
}
use Takes::*;

const OPTIONS: [(&str, Takes); 39] = [
    ("--class", Whole(0, 17)),
    ("--date", Date),
    ("--enhanced", Nothing),
    ("--far", Number(0.0, true)),
    ("--fix", Any),
    ("--fixes", Nothing),
    ("--fps", Number(0.0, false)),
    ("--fullscreen", Nothing),
    ("--game", Any),
    // (320 x 200 times it, within the 8192)
    ("--gpu", Maybe(1, 25)),
    ("--gpu-crisp", Nothing),
    ("--gpu-narrow", Nothing),
    ("--gpu-near", Nothing),
    ("--gpu-no-grass", Nothing),
    ("--gpu-size", Size),
    ("--intro", Nothing),
    ("--list-fixes", Nothing),
    ("--load", Whole(0, 5)),
    ("--minute", Hex),
    ("--mute", Nothing),
    ("--name", Any),
    ("--no-fixes", Nothing),
    ("--out", Any),
    ("--play", Any),
    ("--plot", Nothing),
    ("--press", Scans),
    ("--quest", Any),
    ("--quick", Nothing),
    ("--quiz", Answers),
    ("--relief", Number(0.0, true)),
    ("--save", Whole(0, 5)),
    ("--saves", Any),
    ("--shot", Any),
    ("--song", Any),
    ("--start", Start),
    ("--terrain", Nothing),
    ("--turns", Whole(0, u32::MAX)),
    ("--wav", Any),
    ("--weather", Whole(0, 255)),
];

/// What `v` should have been, where it isn't.
fn wrong(takes: Takes, v: &str) -> Option<String> {
    let hex = |s: &str| u32::from_str_radix(s, 16).ok();
    let whole = |a: u32, b: u32| v.parse::<u32>().is_ok_and(|n| (a..=b).contains(&n));
    let (ok, want) = match takes {
        Nothing | Any => return None,
        Whole(a, u32::MAX) => (whole(a, u32::MAX), "a whole number".to_string()),
        Whole(a, b) | Maybe(a, b) => (whole(a, b), format!("a number from {a} to {b}")),
        Number(a, from) => (v.parse::<f64>().is_ok_and(|n| n.is_finite() && (n > a || from && n == a)), format!("a number {} {a}", if from { "from" } else { "above" })),
        Size => (
            v.split_once('x').is_some_and(|(w, h)| [w, h].iter().all(|n| n.parse::<u32>().is_ok_and(|n| (1..=8192).contains(&n)))),
            "WIDTHxHEIGHT, each up to 8192 (1280x800)".into(),
        ),
        Start => {
            let p: Vec<&str> = v.split(',').collect();
            (
                (2..=3).contains(&p.len()) && hex(p[0]).is_some_and(|r| r < 62) && hex(p[1]).is_some() && p.get(2).is_none_or(|k| ["t", "d"].contains(k)),
                "REGION,LOCATION,t or d: the region 0 to 3D and the location in hex (11,4CF,t is Daggerfall)".into(),
            )
        }
        Date => {
            let p: Vec<Option<u32>> = v.split(',').map(|n| n.trim().parse().ok()).collect();
            (p.len() <= 2 && p[0].is_some_and(|d| d < 360) && p.get(1).is_none_or(|m| m.is_some_and(|m| m < 1440)), "DAY or DAY,MINUTE: the day 0 to 359, the minute 0 to 1439".into())
        }
        Answers => (!v.is_empty() && v.bytes().all(|b| b"abcABC".contains(&b)), "the questions' answers, each a, b or c".into()),
        Scans => (v.split(',').all(|k| u8::from_str_radix(k, 16).is_ok()), "scan codes in hex with commas between".into()),
        Hex => (hex(v).is_some(), "a number in hex".into()),
    };
    (!ok).then_some(want)
}

/// The arguments (without the program's name) as the options take them, or
/// what is wrong with the first that isn't right.
pub fn check(args: &[String]) -> Result<(), String> {
    let mut i = 0;
    while let Some(a) = args.get(i) {
        i += 1;
        let Some(&(name, takes)) = OPTIONS.iter().find(|o| o.0 == a) else {
            return Err(if a.starts_with('-') { format!("There is no option {a}.") } else { format!("\"{a}\" follows no option that takes it.") });
        };
        let next = args.get(i).filter(|v| !v.starts_with("--"));
        match (takes, next) {
            (Nothing, _) | (Maybe(..), None) => {}
            (_, None) => return Err(format!("{name} needs {}.", wrong(takes, "").unwrap_or_else(|| "a name after it".into()))),
            (_, Some(v)) => {
                if let Some(want) = wrong(takes, v) {
                    return Err(format!("{name} {v}: it takes {want}."));
                }
                i += 1;
            }
        }
    }
    Ok(())
}

/// The fixes of the original's own bugs asked for (docs/fixes.md): every
/// one, unless --no-fixes (none: the original as it was) or --fix A,B (those
/// alone; with --fixes, every one all the same). Err for a name there is no
/// fix of.
pub fn fixes(args: &[String]) -> Result<u64, String> {
    let has = |name: &str| args.iter().any(|a| a == name);
    let named = match args.iter().position(|a| a == "--fix").and_then(|i| args.get(i + 1)) {
        Some(list) => Some(daggerfall::fixes::parse(list)?),
        None => None,
    };
    Ok(match named {
        _ if has("--fixes") => daggerfall::fixes::all(),
        Some(mask) => mask,
        None if has("--no-fixes") => 0,
        None => daggerfall::fixes::all(),
    })
}

#[cfg(test)]
mod tests {
    use super::{check, fixes};
    use daggerfall::fixes::{DATE_SUFFIX, LOCK_HINT, all};

    #[test]
    fn the_fixes_are_on_unless_asked_otherwise() {
        let of = |line: &str| fixes(&line.split_whitespace().map(String::from).collect::<Vec<_>>());
        let two = 1 << DATE_SUFFIX.bit | 1 << LOCK_HINT.bit;
        assert_eq!(of("--gpu"), Ok(all()));
        assert_eq!(of("--fixes"), Ok(all()));
        assert_eq!(of("--gpu --no-fixes"), Ok(0));
        assert_eq!(of("--fix DateSuffix,LockHint"), Ok(two));
        assert_eq!(of("--no-fixes --fix DateSuffix,LockHint"), Ok(two));
        assert!(of("--fix Nonsense").is_err());
    }

    fn on(line: &str) -> Result<(), String> {
        check(&line.split_whitespace().map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn the_documented_options_pass() {
        for line in [
            "",
            "--gpu",
            "--gpu --fixes",
            "--gpu --no-fixes",
            "--gpu --game /path/to/DAGGER",
            "--gpu --gpu-size 1920x1200 --fullscreen --mute",
            "--play s.txt --out d --gpu 3 --fps 73 --saves x --start 11,4CF,t --quest S0000977.QBN",
            "--shot m.ppm --turns 1750 --start 11,4CF,t --date 170,700 --weather 128 --wav m.wav --minute 2d0",
            "--start 10,0 --terrain --enhanced --far 0 --relief 1.5",
            "--class 17 --name Bob --load 0 --fix A,B --press 1,3f --quiz abcABC",
        ] {
            assert_eq!(on(line), Ok(()), "{line}");
        }
    }

    #[test]
    fn what_is_wrong_is_said() {
        for (line, says) in [
            ("--fulscreen", "no option --fulscreen"),
            ("--gpu --start 11 1f t", "--start 11"),
            ("--quick 5", "\"5\""),
            ("--class", "--class needs a number from 0 to 17"),
            ("--class --quick", "--class needs"),
            ("--class 18", "0 to 17"),
            ("--load 9", "0 to 5"),
            ("--fps 0", "above 0"),
            ("--fps nan", "above 0"),
            ("--gpu 0", "1 to 25"),
            ("--gpu-size 0x0", "8192"),
            ("--gpu-size 9000x20", "8192"),
            ("--start 3E,0,t", "REGION"),
            ("--start 11,1f,q", "REGION"),
            ("--date 360", "359"),
            ("--quiz xyz", "a, b or c"),
            ("--saves", "--saves needs a name"),
        ] {
            let e = on(line).expect_err(line);
            assert!(e.contains(says), "{line}: {e}");
        }
    }
}
