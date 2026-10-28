//! Character creation end to end against the original
//! (harness/gen_creation.py): intro.c's new game 3A3CE with the class
//! questionnaire, the background and generate.c's screens, run through
//! the Engine's own adapter (enginequiz.rs `Intro`, as
//! `Creation::intro` runs it) on the scripts the original ran - the
//! player and the class records, the rand seed, the screen, the work
//! buffer, DGROUP and the heap compared. The CD's ARENA2 must be there (the menu's and the map's
//! pictures are only on the CD).
use daggerfall::engine::Defaults;
use daggerfall::enginequiz::Intro;
use daggerfall::machine::Machine;
mod common;
use common::{fnv, hex, PoolWorld};

const SCREEN: u32 = 0x1E0_0000;
const WORK: u32 = 0x1E1_0000;
const FONTBASE: u32 = 0x1E4_0000;
const PSIZE: usize = 0x260;
const CLASSREC: u32 = 0x1E6_1000;
const TABLE: u32 = 0x1E6_3000;
const SEED: u32 = 0x18_89F0;

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn states(s: &str) -> Vec<(u8, u16, u16)> {
    s.split(' ')
        .filter(|t| !t.is_empty())
        .map(|t| {
            let v: Vec<u32> = t.split(',').map(hex).collect();
            (v[0] as u8, v[1] as u16, v[2] as u16)
        })
        .collect()
}

#[test]
fn creation_matches_the_original() {
    if common::image().is_none() {
        return;
    }
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let cd = daggerfall::exe::Image::path().parent().unwrap().parent().unwrap().join("arena2");
    if !cd.join("PICK03I0.IMG").exists() {
        eprintln!("no CD directory {}: skipped", cd.display());
        return;
    }
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| std::fs::read(dir.join(format!("FONT{i:04}.FNT"))).unwrap()).collect();
    // a pool-backed session (the background's items are objects), TEXT.RSC
    // opened once
    let Some(pw) = PoolWorld::new() else { return };
    let mut m = pw.m;
    put(&mut m, TABLE, b"ARENA2\\TEXT.RSC\0");
    let fd = daggerfall::clib::open(&mut m, TABLE, 0x200, 0);
    m.w32(daggerfall::text::TEXT_RSC, fd);
    m.w32(daggerfall::text::RSC_HANDLE, fd);
    let mut pw = PoolWorld::snapshot(m);
    let mut counts = std::collections::BTreeMap::<String, u32>::new();
    let mut defaulted = std::collections::BTreeMap::<u32, u64>::new();
    let mut cases = 0;
    for line in common::vectors("creation.txt").lines() {
        pw.restore();
        let player = pw.player_sized(0x47 + PSIZE as u32) + 0x47;
        let m = &mut pw.m;
        let f: Vec<&str> = line.split(" | ").collect();
        let head: Vec<&str> = f[0].split(' ').collect();
        let (n, seed) = (head[1], hex(head[2]) as u64);
        put(m, SCREEN, &common::fill(seed ^ 1, 64000));
        put(m, WORK, &common::fill(seed ^ 2, 0x10400));
        put(m, player, &common::fill(seed ^ 3, PSIZE));
        put(m, CLASSREC, &common::fill(seed ^ 4, 0x100));
        put(m, TABLE, &common::fill(seed ^ 5, 0x200));
        for i in 0..200 {
            m.w32(0x14_2950 + 4 * i, 320 * i);
        }
        m.w32(0x14_2930, 320);
        for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
            m.w32(0x14_2940 + 4 * i as u32, *v);
        }
        daggerfall::screen::font_reset(m);
        for (i, ft) in fonts.iter().enumerate() {
            let fa = FONTBASE + i as u32 * 0x4000;
            put(m, fa, ft);
            m.w32(daggerfall::screen::FONTS + 4 * i as u32, fa);
        }
        daggerfall::screen::font_select(m, 4);
        m.w32(0x14_3550, SCREEN);
        m.w32(daggerfall::intro::CLASS, CLASSREC);
        m.w32(0x19_5C44, WORK);
        put(m, daggerfall::disk::CD_PATH, b"C:\\ARENA2\\\0");
        m.w32(0x14_7954, TABLE + 0x100);
        m.w32(0x46C, seed as u32);
        m.w32(SEED, seed as u32 ^ 0x5EED);
        for a in [0x19_6271, 0x19_0D16, 0x12_AC00] {
            m.w8(a, 0);
        }
        // the custom class's creations: a button counts as let go at once
        // (the class list's and the skills' pick lists take a held click)
        if head.get(3) == Some(&"custom") {
            m.w8(0x12_AC02, 1);
        }
        let s: Vec<&str> = f[2].split(" / ").collect();
        let name = (0..s[5].len() / 2).map(|i| u8::from_str_radix(&s[5][2 * i..2 * i + 2], 16).unwrap()).collect::<Vec<u8>>();
        let mut h = Defaults::default();
        // gen_creation stubs the films and the new game's kit 3B1D6
        // (kludge.rs, which the Engine otherwise runs)
        h.stubbed.push(0x3_B1D6);
        // and generate.c's notice 3F181 (its DEFAULTED: the box the Engine
        // now puts up for real, which takes the rand state here)
        h.stubbed.push(0x3_F181);
        // and XnGine's pointer (moved, hidden, shown), which the Engine
        // draws for real
        h.stubbed.extend([0x12_B2D3, 0x12_B2EB, 0x12_B3ED]);
        let left;
        m.exit_code = None;
        let done = {
            let mut i = Intro {
                h: &mut h,
                mouse: states(s[0]).into(),
                keys: s[1].split(' ').filter(|t| !t.is_empty()).map(|t| hex(t) as u8).collect(),
                boxes: s[2].split(' ').filter(|t| !t.is_empty()).map(|t| hex(t) as u8).collect(),
                quiz: s[3].bytes().map(|b| b - b'0').collect(),
                answers: s[6].bytes().map(|b| (b - b'0') as u16).collect(),
                screens: states(s[4]),
                name: String::from_utf8_lossy(&name).into_owned(),
            };
            let r = common::run(m, |m| m.guard(|m| daggerfall::intro::new_game(m, &mut i)).flatten());
            left = format!(
                "left mouse {} keys {} boxes {} quiz {} screens {}",
                i.mouse.len(),
                i.keys.len(),
                i.boxes.len(),
                i.quiz.len(),
                i.screens.len()
            );
            r
        };
        let result = match done {
            Some(()) => "ok",
            None if m.exit_code.is_some() => "exit",
            None if m.latched() => "fault",
            None => "stop",
        };
        for (a, k) in &h.answered {
            *defaulted.entry(*a).or_default() += k;
        }
        assert_eq!(result, f[3], "result, case {n}: {} {:?} {left} defaulted {:x?}", f[0], h.errors, h.answered);
        let got = [
            fnv(&m.mem[player as usize..player as usize + PSIZE]),
            fnv(&m.mem[CLASSREC as usize..CLASSREC as usize + 0x100]),
            m.r32(SEED),
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[WORK as usize..WORK as usize + 0x1_0400]),
            fnv(&m.mem[0x17_0000..0x1B_4000]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        ];
        let want: Vec<&str> = f[4].split(' ').collect();
        for (i, what) in ["player", "class", "rand seed", "screen", "work buffer", "DGROUP", "heap"].iter().enumerate() {
            assert_eq!(format!("{:08x}", got[i]), want[i], "{what}, case {n}: {} (defaulted {defaulted:x?})", f[0]);
        }
        *counts.entry(result.to_string()).or_default() += 1;
        cases += 1;
    }
    eprintln!("{counts:?} defaulted {defaulted:x?}");
    assert!(cases > 0);
}
