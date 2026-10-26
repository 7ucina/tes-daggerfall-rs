//! The Engine's scene session (Engine::scene, harness/scene.py's steps)
//! written out whole, to compare with the original's (debugging aid):
//!   scene_dump OUT    (DAGGER_EXE: FALL.EXE)
fn main() {
    let out = std::env::args().nth(1).expect("OUT");
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).unwrap();
    let e = daggerfall::engine::Engine::scene(&img).unwrap_or_else(|s| panic!("scene: {s}"));
    eprintln!("errors {:?} arena top {:x}", e.h.errors, e.m.dpmi_top);
    for (a, n) in e.defaulted() {
        eprint!("{a:X}x{n} ");
    }
    eprintln!();
    std::fs::write(out, &e.m.mem).unwrap();
}
