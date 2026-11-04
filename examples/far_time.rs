//! far_time REGION,LOCATION [terrain]: time growing the 2 x 2 blocks about
//! the start on a copy (engine::grow_far_block) and reading their ground.
use daggerfall::engine::{Engine, Input, Options};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p: Vec<u32> = a[1].split(',').map(|v| u32::from_str_radix(v, 16).unwrap()).collect();
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).unwrap();
    let opts = Options { region: Some(p[0] as u8), location: Some(p[1]), dungeon: Some(false), terrain: a.len() > 2, ..Options::default() };
    let mut e = Engine::new_game(&img, &opts).unwrap();
    e.turn(&Input::default());
    let mut copy = e.m.clone();
    let cell = e.m.r32(0xC_2893);
    let (col, row) = ((cell % 1000) & !1, (cell / 1000) & !1);
    for k in 0..4u32 {
        let b = (col + 2 + 2 * k, row + 2);
        let t = std::time::Instant::now();
        daggerfall::engine::grow_far_block(&mut copy, b);
        let t1 = t.elapsed();
        let g = daggerfall::scene::Ground::read(&copy).unwrap();
        let t2 = t.elapsed();
        let (_, mesh) = g.mesh_of(Some(g.slots[0]), 2);
        let trees = g.trees_of(Some(g.slots[0]));
        println!("block {b:?}: grown {t1:?}, read {:?}, mesh {:?} ({} verts, {} trees)", t2 - t1, t.elapsed() - t2, mesh.len(), trees.len());
    }
}
