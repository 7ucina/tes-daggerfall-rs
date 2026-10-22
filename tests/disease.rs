//! disease.c against the original (harness/gen_disease.py).
use daggerfall::disease::*;
use daggerfall::machine::Machine;
use daggerfall::random::SEED;
mod common;
use common::hex;

const CRE: u32 = 0x30_0000;
const OBJ: u32 = 0x30_1000;
const CLS: u32 = 0x30_2000;
const LIST: u32 = 0x30_3000;
const SIZE: usize = 0x400;
const MC: (usize, usize) = (0x18_8A40, 0x90);

struct Rec(Vec<String>);

impl DiseaseHooks for Rec {
    fn create_object(&mut self, _: &mut Machine, parent: u32, size: u32) -> u32 {
        self.0.push(format!("O {parent:x} 0 {size:x} {OBJ:x}"));
        OBJ
    }
}

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/disease.txt").lines() {
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = a[1].parse().unwrap();
        for (k, at) in [CRE, OBJ, CLS].into_iter().enumerate() {
            m.mem[at as usize..at as usize + SIZE].copy_from_slice(&common::fill(n * 4 + k as u64, SIZE));
        }
        m.mem[MC.0..MC.0 + MC.1].fill(0);
        let o: Vec<u32> = p[1].split(' ').map(hex).collect();
        let block = CRE + 0x47;
        m.w32(PLAYER, o[0]);
        m.w32(CLASS, CLS);
        m.w8(CLS + 1, o[2] as u8);
        m.w8(block + 0x81, o[1] as u8);
        m.w32(block + 0x89, o[3]);
        m.w32(0x18_DDD4, o[4]);
        m.w32(0x18_DDE0, o[5]);
        m.w32(SEED, hex(a[2]));
        let mut h = Rec(Vec::new());
        let res = match a[0] {
            "catch" => {
                let (which, forced) = (hex(a[3]), hex(a[4]));
                let list = if a[6] == "-" {
                    0
                } else {
                    for (i, k) in (0..a[6].len()).step_by(2).enumerate() {
                        m.w8(LIST + i as u32, u8::from_str_radix(&a[6][k..k + 2], 16).unwrap());
                    }
                    LIST
                };
                catch_disease(&mut m, &mut h, CRE, list, which, forced)
            }
            "special" => catch_special(&mut m, &mut h, CRE, hex(a[3]), hex(a[4])),
            _ => init_special(&mut m, OBJ + 0x47, hex(a[3])),
        };
        let r: Vec<&str> = p[2].splitn(2, ' ').collect();
        if r[0] == "fault" {
            assert_eq!(res, None, "{line}");
        } else {
            assert_eq!(res, Some(()), "{line}");
            let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
            assert_eq!(calls, r[1], "{line}");
            let mut ds: Vec<String> = [CRE, OBJ, CLS]
                .iter()
                .map(|&at| format!("{:08x}", common::fnv(&m.mem[at as usize..at as usize + SIZE])))
                .collect();
            ds.push(format!("{:08x}", common::fnv(&m.mem[MC.0..MC.0 + MC.1])));
            ds.push(format!("{:x}", m.r32(SEED)));
            assert_eq!(ds.join(" "), p[3], "{line}");
        }
        cases += 1;
    }
    assert_eq!(cases, 6000);
}
