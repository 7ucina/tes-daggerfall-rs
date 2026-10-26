//! The view's own routines one at a time (src/view.rs) against the
//! original's (harness/gen_viewparts.py): on the scene session
//! (Engine::scene), the case's state (the view matrix or the identity, the
//! lights', objects' and flats' counts, the headings' or) and records in
//! the scratch at 1F00000 (the sun: its count and offset), then the
//! routine; EAX, the sphere test's carry,
//! XnGine's state and the scratch compared.
mod common;

use daggerfall::engine::Engine;
use daggerfall::machine::Machine;
use daggerfall::view;

const VIEW: u32 = 0x13_6E24;
const BUF: u32 = 0x1F0_0000;
const BUF_LEN: usize = 0x400;

fn state(m: &Machine) -> String {
    let mut xn = m.mem[0xC_0000..0x16_0000].to_vec();
    xn[0xBA8..0xBAC].fill(0);
    format!("xn {:08x} buf {:08x}", common::fnv(&xn), common::fnv(&m.mem[BUF as usize..BUF as usize + BUF_LEN]))
}

#[test]
fn view_routines_match_the_original() {
    let Some(img) = common::image() else { return };
    let mut bad = Vec::new();
    let mut n = 0;
    // one session, its memory put back before each case (these routines
    // reach nothing outside the machine); a new one after a fault
    let mut e = Engine::scene(&img).expect("scene");
    let base = e.m.mem.clone();
    for line in common::vectors("viewparts.txt").lines() {
        let f: Vec<&str> = line.split(" | ").collect();
        let case = f[0].trim_start_matches("case ");
        let w: Vec<&str> = f[1].split(' ').collect();
        let op = w[0];
        let a: Vec<u32> = w[1..].iter().map(|v| v.parse::<u64>().unwrap() as u32).collect();
        let st: Vec<u32> = f[2].split(' ').map(|v| v.parse().unwrap()).collect();
        if e.m.faulted() {
            e = Engine::scene(&img).expect("scene");
        }
        e.m.mem.copy_from_slice(&base);
        let m = &mut e.m;
        if st[0] != 0 {
            for i in 0..9 {
                m.w32(VIEW + 4 * i, if i % 4 == 0 { 1 << 20 } else { 0 });
            }
        }
        m.w32(0x13_690D, st[1]);
        m.w32(0x13_F76C, st[2]);
        m.w32(daggerfall::flats::ON, st[3]);
        m.w32(0xC_5404, st[4]);
        let r = m.guard(|m| -> (Option<u32>, bool) {
            match op {
                "sphere" => {
                    let (eax, cf) = view::sphere(m, a[0], a[1], a[2], a[3]);
                    (Some(eax), cf)
                }
                "light" => (Some(view::light(m, a[0], a[1], a[2], a[3], a[4], a[5])), false),
                "model" => {
                    let (rec, model) = (BUF, BUF + 0x100);
                    m.w32(rec, model);
                    m.w32(model + 0xC, a[4]);
                    for i in 0..3 {
                        m.w32(rec + 0x20 + 4 * i, a[1 + i as usize]);
                    }
                    view::queue_model(m, rec, a[0] as u8);
                    (None, false)
                }
                "flat" => (Some(view::queue_flat(m, a[0], a[1], a[2], a[3], a[4], a[5], a[6])), false),
                "noise" => (Some(view::noise(m, a[0], a[1])), false),
                "arcsine" => (Some(view::arcsine(m, a[0])), false),
                "heading" | "plus" => {
                    for i in 0..3 {
                        m.w16(BUF + 2 + 2 * i, a[i as usize] as u16);
                    }
                    if op == "heading" {
                        view::heading(m, BUF, a[3], a[4], a[5]);
                    } else {
                        view::heading_plus(m, BUF, a[3]);
                    }
                    (None, false)
                }
                "bottom" => {
                    m.w32(BUF + 4, a[0]);
                    m.w32(BUF + 0x30, 0x40);
                    for i in 0..a[0] {
                        m.w32(BUF + 0x40 + 0xC * i + 4, a[1 + i as usize]);
                    }
                    (Some(view::model_bottom(m, BUF)), false)
                }
                "sun" => {
                    m.w32(0x19_857C, a[0]);
                    for i in 0..3 {
                        m.w32(0x19_85C8 + 4 * i, a[1 + i as usize]);
                    }
                    view::sun(m);
                    (None, false)
                }
                _ => panic!("op {op}"),
            }
        });
        let m = &e.m;
        let got = match r {
            Some((eax, cf)) if !m.faulted() => {
                let eax = eax.map_or("-".to_string(), |v| format!("{v:08x}"));
                format!("ok | eax {eax} cf {} {}", cf as u8, state(m))
            }
            _ => "fault".to_string(),
        };
        let want = f[3..].join(" | ");
        let want = if want.starts_with("fault") { "fault".to_string() } else { want };
        if got != want {
            bad.push(format!("case {case} ({op}): want {want}, got {got}"));
        }
        n += 1;
    }
    assert!(n > 0);
    assert!(bad.is_empty(), "{} of {n} differ:\n{}", bad.len(), bad.join("\n"));
}
