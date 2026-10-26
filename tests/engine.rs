//! The Engine: a new game reaches Z.CFG's start (a dungeon, Privateer's
//! Hold in region 17 with the shipped Z.CFG) and runs turns of main's loop;
//! the same input gives the same state, turn for turn (replay).
mod common;

use daggerfall::engine::{Engine, Input, Options};

fn script(k: u32) -> Input {
    Input { keys: if k % 3 == 0 { vec![0x48] } else { vec![] }, left: k % 5 == 0, dx: (k as i32 % 7) - 3, ..Input::default() }
}

fn run(turns: u32) -> (Vec<u32>, Engine) {
    let img = common::image().unwrap();
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    let mut digests = vec![e.digest()];
    for k in 0..turns {
        e.turn(&script(k)).expect("turn");
        digests.push(e.digest());
    }
    (digests, e)
}

#[test]
fn new_game_reaches_the_start_and_replays() {
    if common::image().is_none() {
        return;
    }
    let (a, e) = run(12);
    let s = e.state();
    assert_eq!((s.region, s.area), (17, 3), "Z.CFG's start: region 17, a dungeon");
    assert!(s.health > 0 && s.health == s.health_max);
    assert_eq!(s.frame, 12);
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    let (b, _) = run(12);
    assert_eq!(a, b, "same input, same state each turn");
}

/// A new game starts where the original's does: Privateer's Hold's kind-6
/// marker (x, z as the original's camera after main's new game under the
/// emulator, harness/scene.py: 3590654, 11189641; its height -5 there
/// differs - the floor height 2455D is not ported, the marker's is -25).
#[test]
fn new_game_starts_at_the_original_marker() {
    let Some(img) = common::image() else { return };
    let e = Engine::new_game(&img, &Options::default()).expect("new game");
    let s = e.state();
    assert_eq!((s.x, s.z), (3_590_654, 11_189_641), "start x, z");
}

/// Held forward (action 0 bound to W, scan 11h), the player walks: the
/// keys' direction, the speed and the steps (walk.rs), on the Engine's
/// flat-floor stand-in for collisions.
#[test]
fn holding_forward_walks() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.bind(0, 0x11);
    let s0 = e.state();
    for _ in 0..30 {
        e.turn(&Input { keys: vec![0x11], ..Input::default() }).expect("turn");
    }
    let s1 = e.state();
    let moved = (s1.x - s0.x).abs() + (s1.z - s0.z).abs();
    assert!(moved > 0, "walked: {s0:?} -> {s1:?}");
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    eprintln!("walked {moved} units: {s0:?} -> {s1:?}");
}

/// A room model (the converted format modeltest.rs reads) at `at`: a
/// floor `below` under the point and four walls `half` away in x and z,
/// in world units (the model's are << 8), every face's normal inward.
fn room(m: &mut daggerfall::machine::Machine, at: u32, half: i32, below: i32, above: i32) -> u32 {
    let (h, lo, hi) = (half << 8, below << 8, -(above << 8));
    let v = |x: i32, y: i32, z: i32| [x, y, z];
    // y grows downwards: the floor at +lo
    let quads: [[[i32; 3]; 4]; 5] = [
        [v(-h, lo, -h), v(h, lo, -h), v(h, lo, h), v(-h, lo, h)],
        [v(-h, hi, -h), v(h, hi, -h), v(h, lo, -h), v(-h, lo, -h)],
        [v(-h, hi, h), v(h, hi, h), v(h, lo, h), v(-h, lo, h)],
        [v(-h, hi, -h), v(-h, hi, h), v(-h, lo, h), v(-h, lo, -h)],
        [v(h, hi, -h), v(h, hi, h), v(h, lo, h), v(h, lo, -h)],
    ];
    let (verts, norms, faces) = (0x40u32, 0x40 + 20 * 12, 0x40 + 20 * 12 + 5 * 12);
    let planes = faces + 5 * 0x28;
    let w = |m: &mut daggerfall::machine::Machine, a: u32, x: i32| m.w32(at + a, x as u32);
    w(m, 0xC, 4 * h);
    w(m, 0x1C, planes as i32);
    w(m, 0x20, 5);
    w(m, 0x30, verts as i32);
    w(m, 0x34, norms as i32);
    for (f, q) in quads.iter().enumerate() {
        let c: Vec<i32> = (0..3).map(|k| q.iter().map(|p| p[k]).sum::<i32>() / 4).collect();
        let cr = |a: [f64; 3], b: [f64; 3]| {
            [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        };
        let d = |a: [i32; 3], b: [i32; 3]| [(a[0] - b[0]) as f64, (a[1] - b[1]) as f64, (a[2] - b[2]) as f64];
        let mut q = *q;
        let n = cr(d(q[1], q[0]), d(q[2], q[0]));
        // inward: towards the room's centre (the origin)
        if (0..3).map(|k| n[k] * -(c[k] as f64)).sum::<f64>() < 0.0 {
            q.reverse();
        }
        let n = cr(d(q[1], q[0]), d(q[2], q[0]));
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        for (k, c) in n.iter().enumerate() {
            m.w32(at + norms + 12 * f as u32 + 4 * k as u32, (c * 256.0 / len).round() as i32 as u32);
        }
        let fo = faces + 0x28 * f as u32;
        m.w8(at + fo, 4);
        for (j, p) in q.iter().enumerate() {
            let vi = 4 * f as u32 + j as u32;
            for (k, &x) in p.iter().enumerate() {
                w(m, verts + 12 * vi + 4 * k as u32, x);
            }
            m.w32(at + fo + 8 + 8 * j as u32, 12 * vi);
        }
        // one plane a face: its sphere, the one entry
        let po = planes + 0x18 * f as u32;
        for (k, &x) in c.iter().enumerate() {
            w(m, po + 4 * k as u32, x);
        }
        w(m, po + 0xC, 2 * h.max(lo - hi));
        m.w16(at + po + 0x10, 1);
        m.w32(at + po + 0x12, fo);
        m.w16(at + po + 0x16, 4 * f as u16);
    }
    at
}

/// Held forward, the player walks into a wall and stops there
/// (collide.rs's 234EB with modeltest.rs's model tests). The dungeon's
/// own models aren't loaded yet (the model cache is unported), so one of
/// the player's cell's models gets a room about the start: a floor under
/// the player and walls 100h away.
#[test]
fn walking_into_a_wall_stops() {
    let Some(img) = common::image() else { return };
    let mut e = Engine::new_game(&img, &Options::default()).expect("new game");
    e.bind(0, 0x11);
    let m = &mut e.m;
    // XnGine's hit-list scratch (XnGine's init isn't run by the Engine yet)
    m.w32(0x14_7954, 0x3C_0000);
    let me = m.r32(0x19_5AA4);
    let mut holder = 0;
    daggerfall::sweep::dungeon_cells_by(m, me, &mut |m, at| {
        let first = m.r32(m.r32(at) + 0x3F);
        daggerfall::object::pre_order_open(m, first, &mut |m, o| {
            if holder == 0 && m.r8(o) == 6 {
                holder = o;
            }
            0
        });
    });
    assert_ne!(holder, 0, "a kind-6 object about the player");
    let model = room(m, 0x3B_0000, 0x100, 0x30, 0x100);
    m.w32(holder + 0x47, model);
    for k in 0..3 {
        let v = m.r32(me + 7 + 4 * k);
        m.w32(holder + 0x47 + 0x20 + 4 * k, v);
        m.w32(holder + 0x47 + 0x2C + 4 * k, 0);
    }
    let s0 = e.state();
    let mut path = vec![(s0.x, s0.z)];
    for _ in 0..600 {
        e.turn(&Input { keys: vec![0x11], ..Input::default() }).expect("turn");
        let s = e.state();
        path.push((s.x, s.z));
    }
    // the wall ahead is 100h off; the player stops short of it by its
    // own radius and stays there, still pressing forward
    let (x1, z1) = path[path.len() - 1];
    assert!(z1 - s0.z > 0x80 && z1 - s0.z < 0x100 && x1 == s0.x, "walked to the wall: {path:?}");
    assert!(path[300..].iter().all(|&p| p == (x1, z1)), "stopped at the wall: {path:?}");
    assert!(e.h.errors.is_empty(), "{:?}", e.h.errors);
    eprintln!("stopped {} units on, at the wall 100h away", z1 - s0.z);
}
