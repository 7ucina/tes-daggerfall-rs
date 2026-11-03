//! The terrain mode's heights over a stretch of the world, as a picture
//! (relief_map COL0 ROW0 COLS ROWS OUT.pgm; a pixel a quarter cell, a
//! grey level 200 units).
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a[i].parse::<f64>().unwrap();
    let (c0, r0, cols, rows) = (n(1), n(2), n(3), n(4));
    // a Wrothgarian game started (its levels and locations noted)
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).unwrap();
    let opts = daggerfall::engine::Options { region: Some(0x10), location: Some(0), dungeon: Some(false), terrain: true, ..Default::default() };
    let _e = daggerfall::engine::Engine::new_game(&img, &opts).unwrap();
    let (w, h) = ((cols * 4.0) as usize, (rows * 4.0) as usize);
    let mut px = Vec::new();
    let (mut lo, mut hi) = (999.0f64, -1.0f64);
    for j in 0..h {
        for i in 0..w {
            let (x, zz) = ((c0 + i as f64 / 4.0) * 32768.0, (r0 + j as f64 / 4.0) * 32768.0);
            let v = daggerfall::relief::level(x, zz).unwrap_or(0.0);
            lo = lo.min(v);
            hi = hi.max(v);
            px.push((v / 200.0).min(255.0) as u8);
        }
    }
    println!("{lo:.1}..{hi:.1}");
    let mut out = format!("P5 {w} {h} 255\n").into_bytes();
    out.extend(px);
    std::fs::write(&a[5], out).unwrap();
}
