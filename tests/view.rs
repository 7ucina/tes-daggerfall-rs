//! The Engine's 3D view against the original's (harness/gen_view.py): the
//! scene session (Engine::scene, harness/scene.py's steps: Privateer's
//! Hold), the camera moved by the case's offsets, then the view 10B11
//! (frame.rs's `camera`) with everything the Engine routes (src/view.rs:
//! the objects 82DF6, the models and pictures loaded for real, the frame
//! 12A870), and the 320x200 screen compared. Blocks after a `start` line
//! begin elsewhere (Engine::scene_at): outdoors and in a town. XnGine's
//! state (C0000..160000: the queues, the lights, the surfaces) is compared
//! too. A `start ... water X Z LEVEL` line is a flooded dungeon: the
//! camera put in a block with water, the level its +19h (3478D's).
mod common;

use daggerfall::engine::Engine;

const CAMERA: u32 = 0x19_5AA4;
const SCREEN: u32 = 0x14_3550;

#[test]
fn view_matches_the_original() {
    let Some(img) = common::image() else { return };
    let png = std::env::var("VIEW_PNG").ok();
    let mut bad = Vec::new();
    let mut n = 0;
    let mut start = None;
    let mut water: Option<(i32, i32, i32)> = None;
    for line in common::vectors("view.txt").lines() {
        if let Some(s) = line.strip_prefix("start ") {
            let w: Vec<&str> = s.split(' ').collect();
            start = Some((w[0].parse::<u8>().unwrap(), w[1].parse::<u32>().unwrap(), w[2].as_bytes()[0]));
            // a flooded dungeon: the camera in a block with water, the
            // level its +19h (as 3478D sets it)
            water = (w.get(3) == Some(&"water"))
                .then(|| (w[4].parse().unwrap(), w[5].parse().unwrap(), w[6].parse().unwrap()));
            continue;
        }
        let f: Vec<&str> = line.split(" | ").collect();
        let case = f[0].trim_start_matches("case ");
        let o: Vec<&str> = f[1].split(' ').collect();
        let (dx, dz) = (o[0].parse::<i32>().unwrap(), o[1].parse::<i32>().unwrap());
        let (yaw, pitch) = (common::hex(o[2]), common::hex(o[3]));
        let mut e = Engine::scene_at(&img, start).expect("scene");
        let m = &mut e.m;
        let cam = m.r32(CAMERA);
        if let Some((x, z, level)) = water {
            m.w32(cam + 7, x as u32);
            m.w32(cam + 0xF, z as u32);
            m.w32(0x12_DE00, level as u32);
        }
        m.w32(cam + 7, m.r32(cam + 7).wrapping_add(dx as u32));
        m.w32(cam + 0xF, m.r32(cam + 0xF).wrapping_add(dz as u32));
        m.w32(0x19_59B8, yaw);
        m.w32(0x19_59BC, pitch);
        m.w8(0x1A_5C25, o[4].parse::<u8>().unwrap());
        let r = m.guard(|m| daggerfall::frame::camera(m, &mut e.h)).flatten();
        let m = &e.m;
        let scr = m.r32(SCREEN) as usize;
        let screen = &m.mem[scr..scr + 64000];
        let got = match r {
            Some(()) if !m.faulted() => {
                // XnGine's state, the DOS model's last read length taken as 0
                let mut xn = m.mem[0xC_0000..0x16_0000].to_vec();
                xn[0xBA8..0xBAC].fill(0);
                format!("ok | screen {:08x} xn {:08x}", common::fnv(screen), common::fnv(&xn))
            }
            _ => format!("stopped (fault {})", m.faulted()),
        };
        let want = f[2..].join(" | ");
        if let Some(p) = &png {
            std::fs::write(format!("{p}.{case}.raw"), screen).unwrap();
        }
        if got != want {
            bad.push(format!("case {case}: want {want}, got {got}"));
        }
        n += 1;
    }
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
