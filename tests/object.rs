//! object.c / jmem.c against the original (harness/gen_object.py).
use daggerfall::machine::Machine;
use daggerfall::object::*;
mod common;
use common::hex;

const GLOBALS: [(u32, usize); 9] = [
    (0x19_5AC4, 4),
    (0x19_59A8, 4),
    (0x19_5BDC, 4),
    (0x19_5AF4, 4),
    (0x19_9770, 4),
    (0x18_7FDC, 4),
    (0x1A_9B00, 0x50),
    (0x18_8A40, 0x90),
    (0x19_5E18, 0x10),
];

fn traverse(m: &mut Machine, name: &str, root: u32, rule: u32) -> (u32, Vec<u32>) {
    let mut seen = Vec::new();
    let mut f = |m: &mut Machine, o: u32| {
        seen.push(o);
        (rule != 0xFFFF_FFFF && m.r8(o) as u32 == rule) as u32
    };
    let r = match name {
        "post" | "post2" => {
            post_order(m, root, &mut f);
            0
        }
        "pre" => {
            pre_order(m, root, &mut f);
            0
        }
        "post4" => {
            post_order_skip4(m, root, &mut f);
            0
        }
        "preopen" => {
            pre_order_open(m, root, &mut f);
            0
        }
        "preuntil" => {
            pre_order_until(m, root, &mut f);
            0
        }
        "search" => search(m, root, &mut f),
        "searchopen" => search_open(m, root, &mut f),
        _ => unreachable!(),
    };
    (r, seen)
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/object.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
        init(&mut m).unwrap();
        for op in p[1].split(" ; ") {
            let w: Vec<&str> = op.split(' ').collect();
            match w[0] {
                "w" => {
                    m.w32(hex(w[1]), hex(w[2]));
                    continue;
                }
                "b" => {
                    m.w8(hex(w[1]), hex(w[2]) as u8);
                    continue;
                }
                "h" => {
                    m.w16(hex(w[1]), hex(w[2]) as u16);
                    continue;
                }
                _ => {}
            }
            let (last, want) = w[w.len() - 1].split_once('=').unwrap();
            let (want, visits) = want.split_once('/').map(|(a, b)| (a, Some(b))).unwrap_or((want, None));
            let a: Vec<u32> = w[1..w.len() - 1].iter().chain([&last]).map(|s| hex(s)).collect();
            let mut seen = None;
            let got = match w[0] {
                "new" => new_object(&mut m, a[0], a[1], a[2]).unwrap(),
                "child" => create_child(&mut m, a[0], a[1], a[2]).unwrap(),
                "make" => make_object(&mut m, a[0], a[1] as u8, a[2], a[3] as u16, a[4] as u16).unwrap(),
                "clone" => clone(&mut m, a[0]).unwrap(),
                "unlink" => {
                    unlink(&mut m, a[0]);
                    hex(want)
                }
                "detach" => detach(&mut m, a[0]),
                "insert" => {
                    insert_after(&mut m, a[0], a[1]);
                    hex(want)
                }
                "add" => {
                    add_child(&mut m, a[0], a[1]);
                    hex(want)
                }
                "move" => move_to(&mut m, a[0], a[1]),
                "delete" => {
                    delete(&mut m, a[0]).unwrap();
                    hex(want)
                }
                "delone" => delete_one(&mut m, a[0]).unwrap(),
                "deltree" => delete_tree(&mut m, a[0]).unwrap(),
                "delkids" => {
                    delete_children(&mut m, a[0]).unwrap();
                    hex(want)
                }
                "find" => find_by_id(&mut m, a[0], a[1]),
                "newid" => new_id(&mut m, a[0]),
                "kind" => find_kind(&mut m, a[0], a[1] as u16),
                "count" => count_kind(&mut m, a[0], a[1] as u16),
                "item" => find_item(&mut m, a[0], a[1] as u16, a[2] as u16),
                "size" => pool_size(&m, a[0]),
                t => {
                    let (r, s) = traverse(&mut m, t, a[0], a[1]);
                    seen = Some(s);
                    if t.starts_with("search") { r } else { hex(want) }
                }
            };
            assert_eq!(got, hex(want), "{op} in session {}", p[0]);
            if let (Some(v), Some(s)) = (visits, seen) {
                let s: Vec<String> = s.iter().map(|o| format!("{o:x}")).collect();
                assert_eq!(s.join(","), v, "{op} visits in session {}", p[0]);
            }
        }
        let d: Vec<&str> = p[2].split(' ').collect();
        assert_eq!(m.dpmi_top, hex(d[2]), "arena top, session {}", p[0]);
        let arena = &m.mem[0x100_0000..m.dpmi_top as usize];
        assert_eq!(format!("{:08x}", common::fnv(arena)), d[0], "arena, session {}", p[0]);
        let g: Vec<u8> = GLOBALS.iter().flat_map(|&(a, n)| m.mem[a as usize..a as usize + n].to_vec()).collect();
        assert_eq!(format!("{:08x}", common::fnv(&g)), d[1], "globals, session {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 200);
}
