//! turn_time REGION,LOCATION TURNS [capture]: the median and slowest turn
//! (ms) walking forward from the place, with the modern renderer's capture
//! (its far objects, towns, distant ground and land) on or off.
use daggerfall::engine::{Engine, Input, Options};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p: Vec<u32> = a[1].split(',').map(|v| u32::from_str_radix(v, 16).unwrap()).collect();
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).unwrap();
    let opts = Options { region: Some(p[0] as u8), location: Some(p[1]), dungeon: Some(false), terrain: true, ..Options::default() };
    let mut e = Engine::new_game(&img, &opts).unwrap();
    if a.len() > 3 {
        e.h.scene_capture = true;
        e.h.scene_reach = 0x8000;
        e.h.scene_land = 12.0;
        e.h.scene_wide = 2.0;
    }
    let turns: usize = a[2].parse().unwrap();
    let mut t = Vec::with_capacity(turns);
    for _ in 0..turns {
        let t0 = std::time::Instant::now();
        e.turn(&Input { keys: vec![0x48], ..Input::default() });
        t.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let mut s = t[100.min(turns / 2)..].to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    println!("median {:.2} p95 {:.2} max {:.1}", s[s.len() / 2], s[s.len() * 95 / 100], s[s.len() - 1]);
}
