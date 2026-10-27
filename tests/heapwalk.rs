//! The C runtime's heap walk _nheapwalk A2A76 (_heapwalk A2A84), _heapchk
//! A2A2B and the checker's block check A29BA, checker off, against the
//! original (harness/gen_heapwalk.py).
use daggerfall::heap::*;
mod common;
use common::hex;

const ARENA: u32 = 0x100_0000;
const VARS: [(u32, usize); 3] = [(0x18_8A40, 0x90), (0x18_D750, 0x20), (0x1A_D41D, 1)];
const ENTRY: u32 = 0x30_0000;

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut cases = 0;
    for line in common::vectors("heapwalk.txt").lines() {
        let mut m = daggerfall::machine::Machine::new(&img);
        let p: Vec<&str> = line.split(" | ").collect();
        for (a, k) in VARS {
            m.mem[a as usize..a as usize + k].fill(0);
        }
        let g = |k: &str| hex(p[1].split(' ').find_map(|kv| kv.strip_prefix(&format!("{k}="))).unwrap());
        m.w32(AMBLKSIZ, g("amblk"));
        m.w32(GROWABLE, 1);
        m.w32(MEM_END, 0x1B_5520);
        m.w8(EXTENDER, 1);
        m.w8(MC_FLAGS, g("flags") as u8);
        m.dpmi_top = ARENA;
        if p[2] != "-" {
            for op in p[2].split(" ; ") {
                let w: Vec<&str> = op.split(' ').collect();
                let (a, b) = w[1].split_once('=').unwrap_or((w[1], ""));
                match w[0] {
                    "m" => assert_eq!(malloc(&mut m, hex(a)), hex(b), "{op}, case {}", p[0]),
                    "f" => free(&mut m, hex(a)),
                    "x" => m.w32(hex(a), hex(b)),
                    _ => unreachable!(),
                }
            }
        }
        // the entry: fill(case) with the start's pointer over its first dword
        let n: u64 = p[0].parse().unwrap();
        m.mem[ENTRY as usize..ENTRY as usize + 16].copy_from_slice(&common::fill(n, 16));
        m.w32(ENTRY, hex(p[3]));
        let want: Vec<u32> = p[4].split(',').map(hex).collect();
        let mut seen = Vec::new();
        let mut got = Vec::new();
        for _ in 0..400 {
            let a = nheap_walk(&mut m, ENTRY);
            got.push(a);
            seen.extend_from_slice(&m.mem[ENTRY as usize..ENTRY as usize + 14]);
            if a != 0 {
                break;
            }
        }
        assert_eq!(got, want, "the walk's answers, case {}", p[0]);
        let o: Vec<&str> = p[5].split(' ').collect();
        assert_eq!(format!("{:08x}", common::fnv(&seen)), o[0], "the entry after each step, case {}", p[0]);
        let vars = |m: &daggerfall::machine::Machine| {
            let v: Vec<u8> = VARS.iter().flat_map(|&(a, k)| m.mem[a as usize..a as usize + k].to_vec()).collect();
            format!("{:08x}", common::fnv(&v))
        };
        let chk = heap_chk(&mut m).expect("checker off");
        assert_eq!(chk, hex(o[1]), "_heapchk, case {}", p[0]);
        assert_eq!(vars(&m), o[2], "vars after _heapchk, case {}", p[0]);
        let blk = block_chk(&mut m).expect("checker off");
        assert_eq!(blk, hex(o[3]), "the block check, case {}", p[0]);
        assert_eq!(vars(&m), o[4], "vars after the block check, case {}", p[0]);
        let q: Vec<&str> = p[6].split(' ').collect();
        assert_eq!(m.dpmi_top, hex(q[0]), "arena top, case {}", p[0]);
        let used = &m.mem[ARENA as usize..m.dpmi_top as usize];
        assert_eq!(format!("{:08x}", common::fnv(used)), q[1], "arena, case {}", p[0]);
        cases += 1;
    }
    assert_eq!(cases, 600);
}
