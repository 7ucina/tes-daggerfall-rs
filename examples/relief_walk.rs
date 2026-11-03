//! relief_walk REGION,LOCATION TURNS KEY [terrain]: hold KEY (hex scancode)
//! for TURNS turns from the place, printing the player's x, y, z (and the
//! terrain mode's rise there) every 25 turns, and the turns over 8 ms.
use daggerfall::engine::{Engine, Input, Options};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p: Vec<u32> = a[1].split(',').map(|v| u32::from_str_radix(v, 16).unwrap()).collect();
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).unwrap();
    let opts = Options { region: Some(p[0] as u8), location: Some(p[1]), dungeon: Some(false), terrain: a.len() > 4, ..Options::default() };
    let mut e = Engine::new_game(&img, &opts).unwrap();
    let turns: usize = a[2].parse().unwrap();
    let key = u8::from_str_radix(&a[3], 16).unwrap();
    let t0 = std::time::Instant::now();
    let mut slow = vec![];
    for t in 0..turns {
        let t1 = std::time::Instant::now();
        if e.turn(&Input { keys: vec![key], ..Input::default() }).is_none() {
            println!("stopped at {t}: {:?}", e.h.errors);
            break;
        }
        let ms = t1.elapsed().as_secs_f64() * 1000.0;
        if ms > 8.0 {
            slow.push((t, ms as u32));
        }
        if t % 25 == 0 || t == turns - 1 {
            let s = e.state();
            let l = daggerfall::relief::rise(s.x as f64, daggerfall::relief::ORIGIN_Z - s.z as f64);
            println!("{t}: x {} y {} z {} rise {:?} ({:.1} s)", s.x, s.y, s.z, l.map(|l| l as i32), t0.elapsed().as_secs_f32());
        }
    }
    println!("turns over 8 ms: {slow:?}");
}
