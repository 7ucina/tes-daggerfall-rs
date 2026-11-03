//! relief_places REGION: the region's locations that lie in its own shaped
//! area (POLITIC.PAK), deepest inside first: index, cell, rise there.
use daggerfall::engine::{Engine, Options};
use daggerfall::relief::{region, rise, ORIGIN_Z};
fn main() {
    let r = u8::from_str_radix(&std::env::args().nth(1).unwrap(), 16).unwrap();
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).unwrap();
    let opts = Options { region: Some(r), location: Some(0), dungeon: Some(false), terrain: true, ..Options::default() };
    let e = Engine::new_game(&img, &opts).unwrap();
    let m = &e.m;
    let (table, n) = (m.r32(daggerfall::map::LOCATIONS), m.r32(daggerfall::map::LOCATION_COUNT));
    let mut found = vec![];
    for i in 0..n {
        let rec = table + i * 0x11;
        let (x, zz) = ((m.r32(rec + 4) & 0x1FF_FFFF) as f64, ORIGIN_Z - (m.r32(rec + 8) & 0xFF_FFFF) as f64);
        let (c, w) = ((x / 32768.0) as i64, (zz / 32768.0) as i64);
        if region(c, w) != Some(r) {
            continue;
        }
        // how many of the 7 x 7 cells about it are the region's
        let inside = (-3..=3).flat_map(|a| (-3..=3).map(move |b| (a, b))).filter(|(a, b)| region(c + a, w + b) == Some(r)).count();
        found.push((inside, i, c, w, rise(x, zz).unwrap_or(0.0), m.r8(rec + 0xC)));
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    println!("{} of {n} in the area", found.len());
    for (inside, i, c, w, h, d) in found.iter().take(6) {
        println!("{i:x}: cell {c},{w} inside {inside}/49 rise {h:.0} dungeon {d:x}");
    }
}
