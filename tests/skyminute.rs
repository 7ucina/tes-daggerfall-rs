//! The sky's minute 34F3F (src/sky.rs `minute`, with the orbit 351B6)
//! against the original's (harness/gen_skyminute.py): the scene session
//! (Engine::scene_at), each case's minutes, view turns and headings set,
//! then XnGine's view headings and matrices and the sun's and moon's
//! places compared.
mod common;

use daggerfall::engine::Engine;

const STATE: [(usize, usize); 3] = [(0xC_23B8, 12), (0x13_6E00, 0x48), (0x19_8580, 0x40)];

#[test]
fn the_sky_minute_matches_the_original() {
    let Some(img) = common::image() else { return };
    let mut bad = Vec::new();
    let mut n = 0;
    let mut session: Option<(Engine, Vec<u8>)> = None;
    for line in common::vectors("skyminute.txt").lines() {
        if line.starts_with("start") {
            let e = Engine::scene_at(&img, Some((17, 179, b't'))).expect("scene");
            let mem = e.m.mem.clone();
            session = Some((e, mem));
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let c: Vec<u32> = f[1].split(' ').map(common::hex).collect();
        let (e, mem) = session.as_mut().expect("a start line first");
        e.m.mem.copy_from_slice(mem);
        let m = &mut e.m;
        m.w32(0x19_5BF4, c[0]);
        m.w32(0x19_59B8, c[1]);
        m.w32(0x19_59BC, c[2]);
        let v = m.r32(0x19_5A98);
        m.w16(v + 1, c[3] as u16);
        m.w16(v + 3, c[4] as u16);
        daggerfall::sky::minute(m);
        let st: Vec<u8> = STATE.iter().flat_map(|&(a, l)| m.mem[a..a + l].to_vec()).collect();
        let got = if m.faulted() { "fault".to_string() } else { format!("ok | st {:08x}", common::fnv(&st)) };
        let want = f[2..].join(" | ");
        let want = if want.starts_with("fault") { "fault".to_string() } else { want };
        if got != want {
            bad.push(format!("{}: want {want}, got {got}", f[0]));
        }
        n += 1;
    }
    assert!(n > 0, "no cases");
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
