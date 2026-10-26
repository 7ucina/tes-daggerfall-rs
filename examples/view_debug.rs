//! The Engine's scene view once (debugging aid): the routines answered by
//! default during the view, the screen written raw to OUT and all of
//! memory to OUT.mem.
//!   view_debug OUT [REGION LOCATION d|t]    (DAGGER_EXE: FALL.EXE)
fn main() {
    let out = std::env::args().nth(1).expect("OUT");
    let img = daggerfall::exe::Image::load(&daggerfall::exe::Image::path()).unwrap();
    let a: Vec<String> = std::env::args().collect();
    let start = (a.len() > 4).then(|| (a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].as_bytes()[0]));
    let mut e = daggerfall::engine::Engine::scene_at(&img, start).unwrap();
    let before = e.defaulted().clone();
    let r = e.m.guard(|m| daggerfall::frame::camera(m, &mut e.h)).flatten();
    eprintln!("camera {:?} faulted {} errors {:?}", r, e.m.faulted(), e.h.errors);
    for (a, n) in e.defaulted() {
        let d = n - before.get(a).copied().unwrap_or(0);
        if d != 0 {
            eprint!("{a:X}x{d} ");
        }
    }
    eprintln!();
    let s = e.m.r32(0x14_3550) as usize;
    std::fs::write(&out, &e.m.mem[s..s + 64000]).unwrap();
    std::fs::write(format!("{out}.mem"), &e.m.mem).unwrap();
}
