//! fix-investigate's fixes (docs/fixes-catalogue.md), both sides: with the
//! fix off the original's result (the generator's recorded run), with it
//! on the corrected one.
//!
//! ReflexesIgnored (615E0, ai.rs `decide`): a creature's next-attack wait
//! adds ([creature + 82h] - 2) * 450, a byte moninit never sets, so every
//! creature waits as if the player had picked very high reflexes. Each of
//! harness/gen_ai.py's `decide` cases runs twice: off it matches the
//! original's (calls, digests, seed), on the only byte that may differ is
//! the creature's wait +74h, by (player +82h - creature +82h) * 450.
//!
//! RestartKeepsItems (3A3CE, intro.rs `new_game`): generate.c's RESTART
//! loops back clearing the record and the class but not the items the
//! background 245EF gave. Two creations recorded from dagger-view --play
//! (DV_SEQ), started as main starts (Engine::restart on the feed): a
//! Spellsword straight through, and the same with RESTART on the summary
//! and everything made again. Off, the restart's character holds the
//! first pass's items as well (harness/confirm_fixes.py restart_items: 13,
//! 15, 17 on the original); on, as many as the straight one.
//!
//! DiseaseSaveInverted (65937, disease.rs `catches`): the saving throw's
//! answer is the share that lands, and 100 (failed) is taken as escaping.
//! 300 seeds per resistance as harness/confirm_fixes.py disease_save runs
//! the original (no resistance 142, resistant 228, low tolerance 69,
//! critical weakness 0 caught): off the same counts, on in the right order.
//!
//! TouchCancelPractice (425F2 action 1Eh, input.rs `frame_input`): the
//! cancel refunds the points and takes the practice back from the aimed
//! spell's record even when a touch spell is held (address 47h then). A
//! held spell with one effect, its skill at 5 uses, cancelled in a whole
//! turn: off the touch spell keeps its use (confirm_fixes.py cancel_refund
//! on the original: aimed 5 -> 4, touch 5 -> 5), on it goes back to 4.
use daggerfall::ai::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::{PoolWorld, fill, hex};

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
    sight: Vec<u32>,
    block: Vec<u32>,
    col: Vec<[u32; 5]>,
    stale: Vec<u32>,
}

fn pop(v: &mut Vec<u32>) -> u32 {
    if v.is_empty() { 0 } else { v.remove(0) }
}

impl Rec {
    fn log(&mut self, tag: &str, v: &[u32]) {
        let mut s = tag.to_string();
        for x in v {
            s += &format!(" {x:x}");
        }
        self.calls.push(s);
    }
}

// tests/ai.rs's hooks, as the generator's stubs answer
impl AiHooks for Rec {
    fn heading(&mut self, _: &mut Machine, x0: u32, z0: u32, x1: u32, z1: u32) -> u32 {
        let v = (x0 ^ z0 ^ x1 ^ z1) & 0x7FF;
        self.log("H", &[x0, z0, x1, z1, v]);
        v
    }
    fn collide(&mut self, m: &mut Machine, obj: u32, to: &Move, flag: u32) {
        let mut a = vec![obj];
        a.extend(to.to);
        a.extend(to.turn);
        a.push(to.table);
        a.push(flag);
        self.log("C", &a);
        let [bits, fall, floor, surf, stuck] =
            if self.col.is_empty() { [0x10, 0, 0, 0, 0] } else { self.col.remove(0) };
        m.w16(0x19_6D64, (m.r16(0x19_6D64) & !0x13) | bits as u16);
        m.w32(0x19_5AB8, fall);
        m.w32(0x19_5C74, floor);
        m.w8(0x19_6277, surf as u8);
        if stuck == 0 {
            for (i, v) in to.to.into_iter().enumerate() {
                m.w32(obj + 7 + 4 * i as u32, v);
            }
        }
    }
    fn sight(&mut self, _: &mut Machine, a: u32, b: u32) -> u32 {
        let v = pop(&mut self.sight);
        self.log("V", &[a, b, v]);
        v
    }
    fn sound(&mut self, _: &mut Machine, id: u32, obj: u32, volume: u32) {
        self.log("S", &[id, obj, volume]);
    }
    fn block_at(&mut self, _: &mut Machine, x: u32, z: u32) -> u32 {
        let v = pop(&mut self.block);
        self.log("B", &[x, z, v]);
        v
    }
    fn call(&mut self, _: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        let mut a = args.to_vec();
        if addr == 0x5_B107 || addr == 0x2_E914 {
            a.push(0);
        }
        self.log(&format!("{addr:x}"), &a);
        0
    }
    fn stale(&mut self, _: &mut Machine) -> u32 {
        pop(&mut self.stale)
    }
}

fn list(s: &str) -> Vec<u32> {
    s.split(',').filter(|x| !x.is_empty()).map(hex).collect()
}

/// One `decide` case of ai.txt set up as tests/ai.rs does and run with
/// `fixes`: the calls, whether it ran, and the memory after.
fn run(pw: &mut PoolWorld, low: &[u8], line: &str, fixes: u64) -> (Vec<String>, bool, Vec<u8>) {
    let p: Vec<&str> = line.split(" | ").collect();
    let head: Vec<&str> = p[0].split(' ').collect();
    let n: u64 = head[0].parse().unwrap();
    let args: Vec<u32> = head[2..].iter().filter(|s| !s.is_empty()).map(|s| hex(s)).collect();
    let ans: std::collections::HashMap<&str, &str> = p[2].split(' ').filter_map(|kv| kv.split_once(':')).collect();
    pw.restore();
    pw.m.mem[..0x1_0000].copy_from_slice(low);
    let player = pw.player_sized(0x300);
    let world = pw.m.r32(common::WORLD);
    let _cam = pw.child(world, 0x80);
    let crs: Vec<u32> = (0..4).map(|_| pw.child(world, 0x300)).collect();
    let nb = list(ans["nb"]);
    let mut spells = Vec::new();
    for (&c, &k) in crs.iter().zip(&nb) {
        let bk = pw.child(c, 0x50);
        for _ in 0..k {
            spells.push(pw.child(bk, 0x59));
        }
    }
    for _ in 0..hex(ans["np"]) {
        spells.push(pw.child(player, 0x59));
    }
    for (k, &o) in [player].iter().chain(&crs).enumerate() {
        let b = fill(n * 8 + k as u64, 0x300);
        pw.m.mem[o as usize + 0x47..o as usize + 0x347].copy_from_slice(&b);
    }
    for (j, &s) in spells.iter().enumerate() {
        let b = fill(n * 64 + 8 + j as u64, 0x59);
        pw.m.mem[s as usize + 0x47..s as usize + 0x47 + 0x59].copy_from_slice(&b);
    }
    let m = &mut pw.m;
    for t in p[1].split(' ') {
        let f: Vec<&str> = t.split(':').collect();
        let (a, s, v) = (hex(f[0]) as usize, f[1].parse::<usize>().unwrap(), hex(f[2]));
        m.mem[a..a + s].copy_from_slice(&v.to_le_bytes()[..s]);
    }
    let col = ans["col"]
        .split(',')
        .filter(|x| !x.is_empty())
        .map(|t| {
            let v: Vec<u32> = t.split('.').map(hex).collect();
            [v[0], v[1], v[2], v[3], v[4]]
        })
        .collect();
    let mut h = Rec { sight: list(ans["sight"]), block: list(ans["block"]), col, stale: list(ans["stale"]), ..Default::default() };
    m.fixes = fixes;
    let a = |i: usize| args[i];
    let ok = m.guard(|m| decide(m, &mut h, a(0), a(1), a(2), a(3))).flatten().is_some();
    m.fixes = 0;
    (h.calls, ok, pw.m.mem.clone())
}

#[test]
fn reflexes_ignored_both_sides() {
    let Some(mut pw) = PoolWorld::new() else { return };
    let low = pw.m.mem[..0x1_0000].to_vec();
    let fix = 1u64 << daggerfall::fixes::REFLEXES_IGNORED.bit;
    let (mut cases, mut changed) = (0, 0);
    for line in common::vectors("ai.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        if p[0].split(' ').nth(1) != Some("decide") {
            continue;
        }
        let res: Vec<&str> = p[3].splitn(2, ' ').collect();
        if res[0] == "fault" || res[0] == "hang" {
            continue;
        }
        // off: the original's own run
        let (calls, ok, off) = run(&mut pw, &low, line, 0);
        assert!(ok, "{line}");
        assert_eq!(calls.join(" ; "), if res[1] == "-" { "" } else { res[1] }, "{line}");
        let want = p[4].rsplitn(2, ' ').collect::<Vec<_>>();
        assert_eq!(pw.digests(), want[1], "{line}");
        assert_eq!(pw.m.r32(SEED), want[0].parse::<u32>().unwrap(), "{line}");
        // on: the same but the wait, by the reflexes' difference
        let (calls_on, ok_on, on) = run(&mut pw, &low, line, fix);
        assert!(ok_on, "{line}");
        assert_eq!(calls_on, calls, "{line}");
        let b = hex(p[0].split(' ').nth(2).unwrap()) as usize;
        let diff: Vec<usize> = (0..off.len()).filter(|&i| off[i] != on[i]).collect();
        if !diff.is_empty() {
            assert!(diff.iter().all(|&i| (b + 0x74..b + 0x78).contains(&i)), "{line}: {diff:x?}");
            let r32 = |mem: &[u8], a: usize| u32::from_le_bytes(mem[a..a + 4].try_into().unwrap());
            let player = r32(&off, 0x19_5BE0) as usize;
            let delta = (off[player + 0x82] as i32 - off[b + 0x82] as i32) * 0x1C2;
            let (w_off, w_on) = (r32(&off, b + 0x74), r32(&on, b + 0x74));
            // the clamp (over 100000: 1500) may catch either side
            let clamped = w_off == 0x5DC || w_on == 0x5DC;
            assert!(clamped || w_on == w_off.wrapping_add(delta as u32), "{line}: {w_off} -> {w_on}, {delta}");
            changed += 1;
        }
        cases += 1;
    }
    assert!(cases > 100 && changed > 0, "{cases} decide cases, {changed} with the wait set");
}

/// The frames, each `keys/B@X,Y*N` (hex scan codes or '-'; buttons B at
/// X, Y; N frames): tests/turns.rs's `feed seq` form.
fn frames(seq: &[&str]) -> Vec<daggerfall::engine::Input> {
    use daggerfall::engine::Input;
    let mut out = Vec::new();
    for t in seq.concat().split(';') {
        let (t, n) = t.split_once('*').unwrap_or((t, "1"));
        let (k, mouse) = t.split_once('/').unwrap_or((t, ""));
        let keys = if k == "-" { Vec::new() } else { k.split(',').map(|c| hex(c) as u8).collect() };
        let mut inp = Input { keys, ..Input::default() };
        if let Some((b, xy)) = mouse.split_once('@') {
            let b: u8 = b.parse().unwrap();
            let (x, y) = xy.split_once(',').unwrap();
            inp.left = b & 1 != 0;
            inp.right = b & 2 != 0;
            inp.at = Some((x.parse().unwrap(), y.parse().unwrap()));
        }
        for _ in 0..n.parse::<usize>().unwrap() {
            out.push(inp.clone());
        }
    }
    out
}

fn cd_there() -> bool {
    let cd = daggerfall::exe::Image::path().parent().and_then(|p| p.parent()).map(|p| p.join("arena2"));
    cd.is_some_and(|d| d.join("PICK03I0.IMG").exists())
}

/// A new game made on `seq` through the title menu (as dagger-view starts
/// it), `fixes` on: the player's name and the number of items its entity
/// holds once the game starts.
fn created(img: &daggerfall::exe::Image, seq: &[&str], fixes: u64) -> (Vec<u8>, usize) {
    use daggerfall::engine::{Engine, Input, Options};
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};
    let queue = Rc::new(RefCell::new(VecDeque::from(frames(seq))));
    let (q, mut over) = (queue.clone(), 0);
    let mut e = Engine::new_game(img, &Options { fixes, ..Options::default() }).unwrap_or_else(|x| panic!("{x}"));
    e.h.feed = Some(Box::new(move |_| {
        q.borrow_mut().pop_front().unwrap_or_else(|| {
            over += 1;
            assert!(over < 500, "a screen still waits after the recorded frames");
            Input::default()
        })
    }));
    e.h.feed_view = true;
    e.h.mouse_at_read = true;
    assert!(e.restart().is_some(), "{:?}", e.h.errors);
    let p = e.m.r32(daggerfall::enter::PLAYER);
    let name = (0..5).map(|i| e.m.r8(p + i)).collect();
    let mut n = 0;
    let mut c = e.m.r32(e.m.r32(0x19_5AA0) + 0x3F);
    while c != 0 && n < 10_000 {
        n += 1;
        c = e.m.r32(c + 0x37);
    }
    (name, n)
}

#[test]
fn restart_keeps_items_both_sides() {
    let Some(img) = common::image() else { return };
    if !cd_there() {
        eprintln!("no CD directory: skipped");
        return;
    }
    let fix = 1u64 << daggerfall::fixes::RESTART_KEEPS_ITEMS.bit;
    let (name, once) = created(&img, &ONE, 0);
    assert_eq!(&name, b"Lyra\0");
    let (name, twice) = created(&img, &TWO, 0);
    assert_eq!(&name, b"Lyra\0");
    assert!(twice > once, "off: the restart's character keeps the first pass's items ({once} vs {twice})");
    let (_, once_on) = created(&img, &ONE, fix);
    let (_, twice_on) = created(&img, &TWO, fix);
    assert_eq!(once_on, once, "on: a straight creation is unchanged");
    assert_eq!(twice_on, once, "on: the restart's character holds one background's items");
}

const ONE: [&str; 20] = [
    "-*3;1f*3;-*8;-/1@92,60*3;-/0@92,60*3;-*5;-/1@128,129*3;-/0@128,129*3;-*5;-/1@192,104*3;",
    "-/0@192,104*3;-*5;-/1@160,90*3;-/0@160,90*3;-*5;-/1@105,74*3;-/0@105,74*3;-*5;1c*3;-*8;",
    "-/1@128,125*3;-/0@128,125*3;-*8;-/1@160,85*3;-/0@160,85*3;-*8;-/1@160,100*3;",
    "-/0@160,100*3;-*8;2a;2a,26;2a;-;15;-;13;-;1e;-*3;1c*3;-*11;-/1@282,182*3;-/0@282,182*3;",
    "-*8;-/1@24,24*3;-/0@24,24*3;-*3;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@282,182*3;-/0@282,182*3;-*10;-/1@120,35*3;-/0@120,35*3;-*4;-/1@234,35*3;",
    "-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;",
    "-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;",
    "-*4;-/1@120,83*3;-/0@120,83*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;",
    "-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;",
    "-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@120,132*3;-/0@120,132*3;",
    "-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;",
    "-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;",
    "-/1@234,133*3;-/0@234,133*3;-*4;-/1@282,182*3;-/0@282,182*3;-*10;-/1@282,182*3;",
    "-/0@282,182*3;-*20;-/1@282,182*3;-/0@282,182*3;-*20;1*3;-*13;1*3;-*13;1*3;-*13;1*3;-*13;",
    "-/1@160,100*3;-/0@160,100*3;-*10;-/1@190,118*3;-/0@190,118*3;-*10",
];

const TWO: [&str; 39] = [
    "-*3;1f*3;-*8;-/1@92,60*3;-/0@92,60*3;-*5;-/1@128,129*3;-/0@128,129*3;-*5;-/1@192,104*3;",
    "-/0@192,104*3;-*5;-/1@160,90*3;-/0@160,90*3;-*5;-/1@105,74*3;-/0@105,74*3;-*5;1c*3;-*8;",
    "-/1@128,125*3;-/0@128,125*3;-*8;-/1@160,85*3;-/0@160,85*3;-*8;-/1@160,100*3;",
    "-/0@160,100*3;-*8;2a;2a,26;2a;-;15;-;13;-;1e;-*3;1c*3;-*11;-/1@282,182*3;-/0@282,182*3;",
    "-*8;-/1@24,24*3;-/0@24,24*3;-*3;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@282,182*3;-/0@282,182*3;-*10;-/1@120,35*3;-/0@120,35*3;-*4;-/1@234,35*3;",
    "-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;",
    "-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;",
    "-*4;-/1@120,83*3;-/0@120,83*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;",
    "-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;",
    "-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@120,132*3;-/0@120,132*3;",
    "-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;",
    "-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;",
    "-/1@234,133*3;-/0@234,133*3;-*4;-/1@282,182*3;-/0@282,182*3;-*10;-/1@282,182*3;",
    "-/0@282,182*3;-*20;-/1@282,157*3;-/0@282,157*3;-*20;-/1@92,60*3;-/0@92,60*3;-*5;",
    "-/1@128,129*3;-/0@128,129*3;-*5;-/1@192,104*3;-/0@192,104*3;-*5;-/1@160,90*3;",
    "-/0@160,90*3;-*5;-/1@105,74*3;-/0@105,74*3;-*5;1c*3;-*8;-/1@128,125*3;-/0@128,125*3;-*8;",
    "-/1@160,85*3;-/0@160,85*3;-*8;-/1@160,100*3;-/0@160,100*3;-*8;2a;2a,26;2a;-;15;-;13;-;",
    "1e;-*3;1c*3;-*11;-/1@282,182*3;-/0@282,182*3;-*8;-/1@24,24*3;-/0@24,24*3;-*3;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;",
    "-/1@51,22*3;-/0@51,22*3;-*4;-/1@51,22*3;-/0@51,22*3;-*4;-/1@282,182*3;-/0@282,182*3;",
    "-*10;-/1@120,35*3;-/0@120,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;",
    "-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;",
    "-/1@234,35*3;-/0@234,35*3;-*4;-/1@234,35*3;-/0@234,35*3;-*4;-/1@120,83*3;-/0@120,83*3;",
    "-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;",
    "-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;-/1@234,84*3;-/0@234,84*3;-*4;",
    "-/1@234,84*3;-/0@234,84*3;-*4;-/1@120,132*3;-/0@120,132*3;-*4;-/1@234,133*3;",
    "-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;",
    "-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;-/0@234,133*3;-*4;-/1@234,133*3;",
    "-/0@234,133*3;-*4;-/1@282,182*3;-/0@282,182*3;-*10;-/1@282,182*3;-/0@282,182*3;-*20;",
    "-/1@282,182*3;-/0@282,182*3;-*20;1*3;-*13;1*3;-*13;1*3;-*13;1*3;-*13;-/1@160,100*3;",
    "-/0@160,100*3;-*10;-/1@190,118*3;-/0@190,118*3;-*10",
];

/// Diseases caught out of 300 seeds (confirm_fixes.py disease_save's
/// cases) with the resistance byte `at` (+230h + at) set to 40h, `fixes` on.
fn caught(m: &mut Machine, at: Option<u32>, fixes: u64) -> u32 {
    use daggerfall::object;
    let cls = 0x30_2000;
    m.mem[cls as usize..cls as usize + 0x40].fill(0);
    m.w32(0x19_5BEC, cls);
    m.w32(0x19_5BE0, 0x30_5000);
    m.w32(0x18_DDD4, 0);
    m.fixes = fixes;
    let mut n = 0;
    for seed in 0..300u32 {
        let world = m.r32(object::WORLD);
        let cre = object::create_child(m, world, 0, 0x300).unwrap();
        let block = cre + 0x47;
        m.mem[block as usize..block as usize + 0x300].fill(0);
        m.w8(block + 0x81, 5);
        if let Some(at) = at {
            m.w8(block + 0x230 + at, 0x40);
        }
        m.w32(SEED, seed.wrapping_mul(7919).wrapping_add(1));
        daggerfall::disease::catch_disease(m, cre, 0, 1, 0).unwrap();
        n += (m.r32(cre + 0x3F) != 0) as u32;
        object::delete_tree(m, cre).unwrap();
    }
    m.fixes = 0;
    n
}

#[test]
fn disease_save_inverted_both_sides() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    daggerfall::object::init(&mut m).unwrap();
    let cases = [None, Some(0), Some(2), Some(3)];
    // off: the original's counts (confirm_fixes.py disease_save)
    let off: Vec<u32> = cases.iter().map(|&c| caught(&mut m, c, 0)).collect();
    assert_eq!(off, [142, 228, 69, 0], "none, resistant, low tolerance, critical weakness");
    let fix = 1u64 << daggerfall::fixes::DISEASE_SAVE_INVERTED.bit;
    let on: Vec<u32> = cases.iter().map(|&c| caught(&mut m, c, fix)).collect();
    let (none, resistant, low, weak) = (on[0], on[1], on[2], on[3]);
    assert!(resistant < none && none < low && low <= weak && weak == 300, "fixed: {on:?}");
}

/// A spell held (`aimed` or touch) with one effect of type 1, its skill at
/// 5 uses and 10 points owed, cancelled by the key bound to action 1Eh in
/// one turn with `fixes` on: the points and the skill's uses after.
fn cancelled(img: &daggerfall::exe::Image, aimed: bool, fixes: u64) -> (u16, u16) {
    use daggerfall::engine::{Engine, Input, Options};
    let mut e = Engine::new_game(img, &Options { fixes, ..Options::default() }).unwrap_or_else(|x| panic!("{x}"));
    let m = &mut e.m;
    let p = m.r32(0x19_5BE0);
    let skill = m.r8(0x18_5C34 + m.r8(0x17_A84C + 1) as u32) as u32;
    let uses = p + 0x9D + 6 * skill + 2;
    m.w16(p + 0x8D, 20);
    m.w16(p + 0x8F, 100);
    m.w16(uses, 5);
    let world = m.r32(0x19_5AC4);
    let spell = daggerfall::object::create_child(m, world, 0, 0x59).unwrap();
    m.w8(spell, 9);
    for (i, b) in [1u8, 0, 0xFF, 0, 0xFF, 0].into_iter().enumerate() {
        m.w8(spell + 0x47 + i as u32, b);
    }
    m.w32(0x19_5B40, if aimed { spell } else { 0 });
    m.w32(0x19_5B48, if aimed { 0 } else { spell });
    m.w16(0x19_5F62, 10);
    let key = m.r8(daggerfall::input::BINDINGS + 0x1E);
    assert!(e.turn(&Input { keys: vec![key], ..Input::default() }).is_some(), "{:?}", e.h.errors);
    let p = e.m.r32(0x19_5BE0);
    (e.m.r16(p + 0x8D), e.m.r16(uses))
}

#[test]
fn touch_cancel_practice_both_sides() {
    let Some(img) = common::image() else { return };
    let fix = 1u64 << daggerfall::fixes::TOUCH_CANCEL_PRACTICE.bit;
    // off: the original's (confirm_fixes.py cancel_refund)
    assert_eq!(cancelled(&img, true, 0), (30, 4), "aimed, off");
    assert_eq!(cancelled(&img, false, 0), (30, 5), "touch, off: the use kept");
    // on: the touch spell's practice taken back too; the aimed unchanged
    assert_eq!(cancelled(&img, true, fix), (30, 4), "aimed, on");
    assert_eq!(cancelled(&img, false, fix), (30, 4), "touch, on");
}
