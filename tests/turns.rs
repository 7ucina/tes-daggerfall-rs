//! Whole turns of main's loop against the original's (harness/gen_turns.py):
//! the scene session (Engine::scene_at), then turns in a row through
//! Engine::turn with the vectors' input, each turn's 320x200 screen and
//! DGROUP compared. A block's turns run on one session, so the first turn
//! that differs is the one that matters.
//!
//! DGROUP is compared with the C runtime's start-up stack 1B53D8..1B5520
//! zeroed: residue of the DOS start-up the Engine doesn't run, nothing
//! reads it.
//!
//! Not every turn matches yet (docs/rounds/wholeframe*.md list what
//! differs), so this is a ratchet: each block's run of leading turns
//! whose screen and DGROUP both match (after a matching set-up) must be
//! exactly `MATCHING` - a fix that lengthens it raises the number here.
//! Every difference is printed.
mod common;

use daggerfall::engine::{Engine, Input};

const SCREEN: u32 = 0x14_3550;
/// Per block (Privateer's Hold, outdoors at 17, 179, a town at 23, 0;
/// then rain outdoors, snow in the town, the dungeon with the view the
/// whole screen - the `poke` lines after their set-up; resting outdoors
/// "until healed"; passing out in Privateer's Hold, fed; a fight by a
/// random monster's marker, the weapon readied; a fall to the death,
/// the dying's countdown to its end, the dying's end 2FA97 and the
/// death/load screen 50E3F, stopped at the intro's 3A3CE; a fight by the
/// seventh marker; a house's door clicked in the town, its people
/// stepping aside and walking about; a house entered by its front door
/// under the open spell, walked in, and left by the door again; fed, a
/// quick save to slot 0 named in its box, then the options screen's load
/// button and slot 0 loaded back; fed with the view's clicks kept, a
/// general store entered by its front door, its welcome box closed, and
/// left by the door again; the same store walked into through its
/// vestibule's inner door and the first quest's giver behind the shelf
/// clicked; in Privateer's Hold the automap opened twice, its frames fed
/// the arrows and escape (`feed seq`), walking between; the house of
/// block 13 entered and its own automap opened twice so; fed, a quick
/// save to slot 0, then the fall to the death, the death/load screen and
/// main's restart into intro.c's 3A3CE: its main menu's L, the load
/// screen loading slot 0, and the saved game played on; and a whole new
/// game: main's restart into 3A3CE fed a character's creation (the main
/// menu's S, the province, the class, the background, generate.c's name,
/// face, points and summary), the start quests, then the tutorial's
/// boxes and walking on); a conversation in Daggerfall: the shop of the
/// buying block entered, its clerk clicked and the menu's Talk button,
/// the polite tone, "where is" a bank asked, a second heading's question,
/// goodbye and walking off; and a journey on the travel map outdoors: the
/// map's key, a region and a place clicked, the dialog's speed and
/// nights set and its begin button, arriving and walking there; and in
/// Privateer's Hold the icon bar clicked with each turn's mouse given at
/// its first read (`mouse at read`): OPTIONS, the options screen's
/// CONTINUE, the portrait and the sheet's EXIT, OPTIONS and escape: the
/// leading turns whose screen and DGROUP match the original's.
const MATCHING: [usize; 24] = [64, 64, 64, 32, 32, 32, 64, 32, 64, 39, 64, 32, 48, 24, 56, 83, 116, 16, 17, 60, 50, 84, 40, 60];
const RESIDUE: std::ops::Range<usize> = 0x1B_53D8..0x1B_5520;

/// DGROUP (170000..1B6000) with the residue zeroed, its digest.
fn dgroup(m: &[u8]) -> u32 {
    let mut dg = m[0x17_0000..0x1B_6000].to_vec();
    dg[RESIDUE.start - 0x17_0000..RESIDUE.end - 0x17_0000].fill(0);
    common::fnv(&dg)
}

#[test]
fn turns_match_the_original() {
    let Some(img) = common::image() else { return };
    let png = std::env::var("TURN_PNG").ok();
    let mut bad = Vec::new();
    let mut n = 0;
    let mut e: Option<Engine> = None;
    // per block: the leading turns whose screens matched, still leading
    let mut lead: Vec<(usize, bool)> = Vec::new();
    // TURN_VECTORS=FILE: another file's turns (a debugging aid)
    let text = match std::env::var("TURN_VECTORS") {
        Ok(f) => std::fs::read_to_string(f).unwrap(),
        Err(_) => common::vectors("turns.txt").to_string(),
    };
    for line in text.lines() {
        if let Some(s) = line.strip_prefix("start ") {
            let w: Vec<&str> = s.split(' ').collect();
            let start = (w[0] != "z")
                .then(|| (w[0].parse::<u8>().unwrap(), w[1].parse::<u32>().unwrap(), w[2].as_bytes()[0]));
            if let (Some(e), Some(_)) = (&e, std::env::var_os("TURN_DEFAULTS")) {
                eprintln!("defaulted in the turns: {:x?}", e.defaulted());
            }
            let mut s = Engine::scene_at(&img, start).expect("scene");
            // gen_turns stubs the video player C1500 (the death's movie)
            // on the original's side; a fed block would otherwise play it
            s.h.stubbed.push(0xC_1500);
            if std::env::var_os("TURN_DEFAULTS").is_some() {
                eprintln!("defaulted in the set-up: {:x?}", s.defaulted());
                eprintln!("mouse 12AC00: {:02x?}", &s.m.mem[0x12_AC00..0x12_AC10]);
                s.h.answered.clear();
            }
            e = Some(s);
            lead.push((0, true));
            continue;
        }
        let Some(e) = e.as_mut() else { continue };
        // a fed block: the frames shown inside a turn (a modal loop's)
        // take Enter held on the even ones, nothing on the odd, as
        // gen_turns's `present` does
        // `feed view`: as `feed`, but each turn's first mouse read finds
        // the turn's buttons (a click in the view), as gen_turns's 'view'
        // `feed view yes`: as `feed view`, every other frame between the
        // Enters taking Y (a yes/no box's answer)
        // `mouse at read`: each turn's mouse given at its first mouse
        // read, as the driver gives it (gen_turns's 'at read')
        if line == "mouse at read" {
            e.h.mouse_at_read = true;
            continue;
        }
        if line == "feed" || line == "feed view" || line == "feed view yes" {
            e.h.feed_view = line != "feed";
            let yes = line == "feed view yes";
            let mut k = 0u32;
            e.h.feed = Some(Box::new(move |_| {
                k += 1;
                assert!(k < 100_000, "a modal loop ran 100000 frames");
                let keys = match (k - 1) % 4 {
                    0 | 2 => vec![0x1C],
                    1 if yes => vec![0x15],
                    _ => Vec::new(),
                };
                Input { keys, ..Input::default() }
            }));
            continue;
        }
        // `feed seq A;B;..`: the k-th frame takes the k-th entry's input,
        // the list repeating: the keys (hex scan codes joined by ',', '-'
        // for none), then '/B@X,Y' (buttons B held, the cursor at X, Y)
        // and '*N' (N frames) where given; each turn's first mouse read
        // finds its buttons, as `feed view` (gen_turns's `seq_frames`)
        if let Some(list) = line.strip_prefix("feed seq ") {
            let mut seq: Vec<Input> = Vec::new();
            for t in list.split(';') {
                let (t, n) = t.split_once('*').unwrap_or((t, "1"));
                let (k, mouse) = t.split_once('/').unwrap_or((t, ""));
                let keys = if k == "-" { Vec::new() } else { k.split(',').map(|c| common::hex(c) as u8).collect() };
                let mut inp = Input { keys, ..Input::default() };
                if let Some((b, xy)) = mouse.split_once('@') {
                    let b: u8 = b.parse().unwrap();
                    let (x, y) = xy.split_once(',').unwrap();
                    inp.left = b & 1 != 0;
                    inp.right = b & 2 != 0;
                    inp.at = Some((x.parse().unwrap(), y.parse().unwrap()));
                }
                for _ in 0..n.parse::<usize>().unwrap() {
                    seq.push(inp.clone());
                }
            }
            e.h.feed_view = true;
            let mut k = 0usize;
            let frames = std::env::var_os("TURN_FRAMES").is_some();
            // TURN_DGEVERY=N: DGROUP before every N-th frame's input, to
            // TURN_PNG.fK.dg (a debugging aid, as gen_turns's)
            let every: Option<usize> = std::env::var("TURN_DGEVERY").ok().map(|v| v.parse().unwrap());
            let png = png.clone();
            e.h.feed = Some(Box::new(move |m| {
                if let (Some(n), Some(p)) = (every, &png) {
                    if k % n == 0 {
                        std::fs::write(format!("{p}.f{k}.dg"), &m.mem[0x17_0000..0x1B_6000]).unwrap();
                    }
                }
                k += 1;
                assert!(k < 100_000, "a modal loop ran 100000 frames");
                let inp = seq[(k - 1) % seq.len()].clone();
                // TURN_FRAMES: each frame fed, its input and the ticks (a
                // debugging aid, as gen_turns's)
                if frames {
                    eprintln!("  frame {} {:x?} {} {:?} ticks {:x}", k - 1, inp.keys, inp.left as u8, inp.at, m.r32(0x46C));
                    if std::env::var("TURN_BT").ok() == Some((k - 1).to_string()) {
                        eprintln!("{}", std::backtrace::Backtrace::force_capture());
                    }
                }
                inp
            }));
            continue;
        }
        // the block's turns stop at the routine's call (the turn reaching
        // it compared there: `bound ADDR`)
        if let Some(a) = line.strip_prefix("stop ") {
            e.h.stop_at = Some(common::hex(a));
            continue;
        }
        if let Some(p) = line.strip_prefix("poke ") {
            let v: Vec<u32> = p.split(' ').map(common::hex).collect();
            for i in 0..v[1] {
                e.m.w8(v[0] + i, (v[2] >> (8 * i)) as u8);
            }
            continue;
        }
        if let Some(want) = line.strip_prefix("setup | ") {
            let dg = &e.m.mem[0x17_0000..0x1B_6000];
            if let Some(p) = &png {
                std::fs::write(format!("{p}.s{n}.dg"), dg).unwrap();
            }
            let got = format!("dg {:08x}", dgroup(&e.m.mem));
            if got != want {
                bad.push(format!("setup before turn {n}: want {want}, got {got}"));
                if let Some((_, still)) = lead.last_mut() {
                    *still = false;
                }
            }
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let turn = f[0].trim_start_matches("turn ");
        let o: Vec<&str> = f[1].split(' ').collect();
        let keys = if o[0] == "-" { Vec::new() } else { o[0].split(',').map(|k| common::hex(k) as u8).collect() };
        let buttons = o[1].parse::<u8>().unwrap();
        let inp = Input {
            keys,
            left: buttons & 1 != 0,
            right: buttons & 2 != 0,
            dx: o[2].parse().unwrap(),
            dy: o[3].parse().unwrap(),
            at: o.get(4).map(|p| {
                let (x, y) = p.split_once(',').unwrap();
                (x.parse().unwrap(), y.parse().unwrap())
            }),
        };
        let r = e.turn(&inp);
        if std::env::var_os("TURN_MSGS").is_some() {
            eprintln!("turn {turn}: messages {:?}", std::mem::take(&mut e.h.messages));
        }
        let m = &e.m;
        let scr = m.r32(SCREEN) as usize;
        let screen = &m.mem[scr..scr + 64000];
        let got = match r {
            Some(()) => format!(
                "ok | screen {:08x} dg {:08x}",
                common::fnv(screen),
                dgroup(&m.mem)
            ),
            None if m.bounded() && e.h.stop_at.is_some() => format!(
                "bound {:x} | screen {:08x} dg {:08x}",
                e.h.stop_at.unwrap(),
                common::fnv(screen),
                dgroup(&m.mem)
            ),
            None => format!("stopped (fault {}, exit {:?})", m.faulted(), m.exit_code),
        };
        // TURN_PEEK=ADDR,LEN (hex): bytes after each turn (a debugging aid)
        if let Ok(pk) = std::env::var("TURN_PEEK") {
            let v: Vec<usize> = pk.split(',').map(|x| common::hex(x) as usize).collect();
            let hex: String = m.mem[v[0]..v[0] + v[1]].iter().map(|b| format!("{b:02x}")).collect();
            eprintln!("  peek {} {hex}", lead.last().map_or(0, |l| l.0));
        }
        if let Some(p) = &png {
            std::fs::write(format!("{p}.{n}.raw"), screen).unwrap();
            std::fs::write(format!("{p}.{n}.dg"), &m.mem[0x17_0000..0x1B_6000]).unwrap();
            std::fs::write(format!("{p}.{n}.xn"), &m.mem[0xC_0000..0x16_0000]).unwrap();
            if std::env::var("TURN_FULL").ok() == Some(n.to_string()) {
                std::fs::write(format!("{p}.{n}.mem"), &m.mem).unwrap();
            }
        }
        let want = f[2..].join(" | ");
        if got != want {
            bad.push(format!("turn {turn}: want {want}, got {got}"));
        }
        if let Some((k, still)) = lead.last_mut() {
            *still &= got == want;
            *k += *still as usize;
        }
        n += 1;
    }
    if let (Some(e), Some(_)) = (&e, std::env::var_os("TURN_DEFAULTS")) {
        eprintln!("defaulted in the turns: {:x?}", e.defaulted());
    }
    eprintln!("{} of {n} turns differ:\n{}", bad.len(), bad.join("\n"));
    let got: Vec<usize> = lead.iter().map(|l| l.0).collect();
    assert_eq!(got, MATCHING, "leading turns with the original's screen and DGROUP, per block");
}
