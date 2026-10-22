//! The Watcom heap against the original (harness/gen_heap.py).
use daggerfall::heap::*;
mod common;
use common::hex;

const ARENA: u32 = 0x100_0000;
const VARS: [(u32, usize); 3] = [(0x18_8A40, 0x90), (0x18_D750, 0x20), (0x1A_D41D, 1)];

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/heap.txt").lines() {
        let mut m = daggerfall::machine::Machine::new(&img);
        let p: Vec<&str> = line.split(" | ").collect();
        for (a, k) in VARS {
            m.mem[a as usize..a as usize + k].fill(0);
        }
        let g = |k: &str| hex(p[1].split(' ').find_map(|kv| kv.strip_prefix(&format!("{k}="))).unwrap());
        m.w32(HEAP_FIRST, g("first"));
        m.w32(HEAP_ROVER, g("rover"));
        m.w32(HEAP_LARGEST, g("largest"));
        m.w32(AMBLKSIZ, g("amblk"));
        m.w32(GROWABLE, g("grow"));
        m.w32(MEM_END, g("end"));
        m.w8(EXTENDER, g("ext") as u8);
        m.w8(EXTENDER_SUB, g("sub") as u8);
        m.w8(MC_FLAGS, g("flags") as u8);
        m.w8(HEAP_BUSY, g("busy") as u8);
        m.dpmi_top = ARENA;
        for op in p[2].split(" ; ") {
            let w: Vec<&str> = op.split(' ').collect();
            match w[0] {
                "m" => {
                    let (size, want) = w[1].split_once('=').unwrap();
                    assert_eq!(malloc(&mut m, hex(size)), hex(want), "{op} in {line}");
                }
                "a" => {
                    let (line_no, want) = w[3].split_once('=').unwrap();
                    let got = alloc(&mut m, hex(w[1]), hex(w[2]), hex(line_no));
                    assert_eq!(got, hex(want), "{op} in case {}", p[0]);
                }
                "f" => free(&mut m, hex(w[1])),
                "r" => release(&mut m, hex(w[1]), hex(w[2]), hex(w[3])),
                _ => unreachable!(),
            }
        }
        let vars: Vec<u8> = VARS.iter().flat_map(|&(a, k)| m.mem[a as usize..a as usize + k].to_vec()).collect();
        let o: Vec<&str> = p[3].split(' ').collect();
        assert_eq!(format!("{:08x}", common::fnv(&vars)), o[0], "vars, case {}", p[0]);
        assert_eq!(m.dpmi_top, hex(o[1]), "arena top, case {}", p[0]);
        let used = &m.mem[ARENA as usize..m.dpmi_top as usize];
        assert_eq!(format!("{:08x}", common::fnv(used)), o[2], "arena, case {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 1500);
}
