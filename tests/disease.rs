//! disease.c on the real object system against the original
//! (harness/gen_disease.py): one session, a fresh one after each fault.
use daggerfall::disease::*;
use daggerfall::machine::Machine;
use daggerfall::object;
use daggerfall::random::SEED;
mod common;
use common::hex;

const CLS: u32 = 0x30_2000;
const LIST: u32 = 0x30_3000;
const REC: u32 = 0x30_4000;
const BLOCK: u32 = 0x300;
const MC: (usize, usize) = (0x18_8A40, 0x90);

fn session(img: &daggerfall::exe::Image) -> Machine {
    let mut m = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    object::init(&mut m).unwrap();
    m
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = session(&img);
    let mut cases = 0;
    for line in common::vectors("disease.txt").lines() {
        common::fresh_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = a[1].parse().unwrap();
        let world = m.r32(object::WORLD);
        let cre = object::create_child(&mut m, world, 0, BLOCK).unwrap();
        let block = cre + 0x47;
        put(&mut m, block, &common::fill(n * 4, BLOCK as usize));
        put(&mut m, CLS, &common::fill(n * 4 + 1, 0x40));
        put(&mut m, REC, &common::fill(n * 4 + 2, 0x40));
        m.mem[MC.0..MC.0 + MC.1].fill(0);
        let o: Vec<u32> = p[1].split(' ').map(hex).collect();
        m.w32(PLAYER, if o[0] == 1 { block } else { 0x30_5000 });
        m.w32(CLASS, CLS);
        m.w8(CLS + 1, o[2] as u8);
        m.w8(block + 0x81, o[1] as u8);
        m.w32(block + 0x89, o[3]);
        m.w32(0x18_DDD4, o[4]);
        m.w32(0x18_DDE0, o[5]);
        m.w32(SEED, hex(a[2]));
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
                catch_disease(&mut m, cre, list, which, forced)
            }
            "special" => catch_special(&mut m, cre, hex(a[3]), hex(a[4])),
            _ => init_special(&mut m, REC, hex(a[3])),
        };
        let r: Vec<&str> = p[2].split(' ').collect();
        assert_eq!(cre, hex(r[1]), "creature object: {line}");
        if r[0] == "fault" {
            assert_eq!(res, None, "{line}");
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
            m = session(&img);
        } else {
            assert_eq!(res, Some(()), "{line}");
            object::delete_tree(&mut m, cre).unwrap();
            let ds = format!(
                "{:08x} {:08x} {:08x} {:08x} {:x} {:x}",
                common::fnv(&m.mem[CLS as usize..CLS as usize + 0x40]),
                common::fnv(&m.mem[REC as usize..REC as usize + 0x40]),
                common::fnv(&m.mem[MC.0..MC.0 + MC.1]),
                common::fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
                m.dpmi_top,
                m.r32(SEED)
            );
            assert_eq!(ds, p[3], "{line}");
        }
        cases += 1;
    }
    assert_eq!(cases, 3000);
}
