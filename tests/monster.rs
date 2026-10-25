//! moninit.c's outfitting against the original (harness/gen_monster.py).
use daggerfall::itemgen::ItemHooks;
use daggerfall::machine::Machine;
use daggerfall::monster::*;
use daggerfall::object::{create_child, init};
use daggerfall::random::SEED;
mod common;
use common::hex;

const BOOK: u32 = 0x33_0000;
const LIST: u32 = 0x34_0000;
const CSIZE: u32 = 0x300;
const PSIZE: u32 = 0x200;

struct Rec(Vec<String>);

impl ItemHooks for Rec {
    fn magic_item(&mut self, _: &mut Machine, item: u32, arg: u32) {
        panic!("magic item {item:x} {arg:x}: groups 2 and 3 never make one");
    }
    fn artifact(&mut self, _: &mut Machine, item: u32, arg: u32) {
        panic!("artifact {item:x} {arg:x}");
    }
    fn book(&mut self, _: &mut Machine, item: u32, kind: u32) {
        panic!("book {item:x} {kind:x}");
    }
}

impl MonsterHooks for Rec {
    fn outfitted(&mut self, _: &mut Machine, creature: u32) {
        self.0.push(format!("O {creature:x}"));
    }
}

fn digest(m: &Machine, a: u32, n: u32) -> String {
    format!("{:08x}", common::fnv(&m.mem[a as usize..(a + n) as usize]))
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    init(&mut m).unwrap();
    // each case starts from this session: the image's objects and the arena
    let top = m.dpmi_top;
    let base = m.mem[0x1_0000..0x1B_6000].to_vec();
    let arena = m.mem[0x100_0000..top as usize].to_vec();
    // low memory (dos.Snapshot restores it) and the book and list area
    // 330000h..350000h (gen_monster's AREA0): a case fills only its own book
    let low = m.mem[..0x1_0000].to_vec();
    let area = m.mem[0x33_0000..0x35_0000].to_vec();
    let mut cases = 0;
    for line in common::vectors("monster.txt").lines() {
        common::leak_case(&mut m);
        let p: Vec<&str> = line.split(" | ").collect();
        m.mem[0x1_0000..0x1B_6000].copy_from_slice(&base);
        let grown = m.dpmi_top as usize;
        m.mem[top as usize..grown].fill(0);
        m.mem[0x100_0000..top as usize].copy_from_slice(&arena);
        m.dpmi_top = top;
        m.mem[..0x1_0000].copy_from_slice(&low);
        m.mem[0x33_0000..0x35_0000].copy_from_slice(&area);
        let head: Vec<&str> = p[0].split(' ').collect();
        let n: u64 = head[0].parse().unwrap();
        let world = m.r32(0x19_5AC4);
        let player = create_child(&mut m, world, 0, PSIZE).unwrap();
        let cre = create_child(&mut m, world, 0, CSIZE).unwrap();
        let (pb, cb) = (player + 0x47, cre + 0x47);
        m.mem[cb as usize..(cb + CSIZE - 0x47) as usize].copy_from_slice(&common::fill(n * 2, (CSIZE - 0x47) as usize));
        m.mem[pb as usize..(pb + PSIZE - 0x47) as usize].copy_from_slice(&common::fill(n * 2 + 1, (PSIZE - 0x47) as usize));
        let mut ids = Vec::new();
        for f in p[1].split(' ') {
            if let Some(b) = f.strip_prefix("book:") {
                ids = (0..b.len()).step_by(2).map(|i| u8::from_str_radix(&b[i..i + 2], 16).unwrap()).collect();
                continue;
            }
            let v: Vec<&str> = f.split(':').collect();
            let (a, w, x) = (hex(v[0]), v[1].parse::<u32>().unwrap(), hex(v[2]));
            match w {
                1 => m.w8(a, x as u8),
                2 => m.w16(a, x as u16),
                _ => m.w32(a, x),
            }
        }
        let nbook = ids.len().max(1);
        m.mem[BOOK as usize..BOOK as usize + nbook * 0x59].copy_from_slice(&common::fill(n + 900_000, nbook * 0x59));
        for (i, &sid) in ids.iter().enumerate() {
            m.w8(BOOK + i as u32 * 0x59 + 0x49, sid);
        }
        m.w32(SEED, hex(head[1]));
        let mut h = Rec(Vec::new());
        let op: Vec<&str> = p[2].split(' ').collect();
        let a = |i: usize| hex(op[i]);
        let res: Option<u32> = match op[0] {
            "hp" => Some(monster_health(&mut m, a(1) as i32, a(2) as i32) as u32),
            "chp" => class_health(&mut m, a(1) as i32, a(2) as i32, a(3) as i32).map(|v| v as u32),
            "spells" => {
                let l = op[1];
                for (i, k) in (0..l.len()).step_by(2).enumerate() {
                    m.w8(LIST + i as u32, u8::from_str_radix(&l[k..k + 2], 16).unwrap());
                }
                give_spells(&mut m, cre, LIST).map(|_| 0)
            }
            "maybe" => maybe_item(&mut m, &mut h, cre, a(1), a(2), a(3), a(4), a(5) as i32),
            "equip" => equip(&mut m, &mut h, cre, cb, a(1)).map(|_| 0),
            "poison" => poison_weapon(&mut m, cre).map(|_| 0),
            "outfit" => outfit(&mut m, &mut h, cre).map(|_| 0),
            o => panic!("{o}"),
        };
        let r: Vec<&str> = p[3].splitn(2, ' ').collect();
        if r[0] == "fault" {
            assert_eq!(res, None, "{line:.200}");
            assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
        } else {
            // routines returning nothing leave EAX as it was: compare only
            // where the original returns a value
            if matches!(op[0], "hp" | "chp" | "maybe") {
                assert_eq!(res, Some(hex(r[0])), "{line:.200}");
            } else {
                assert!(res.is_some(), "{line:.200}");
            }
        }
        // the calls and state, up to the fault on a fault line
        {
            let calls = if h.0.is_empty() { "-".to_string() } else { h.0.join(" ; ") };
            assert_eq!(calls, r[1], "{line:.200}");
            let top_now = m.dpmi_top;
            let ds = [
                digest(&m, cb, CSIZE - 0x47),
                digest(&m, pb, PSIZE - 0x47),
                digest(&m, BOOK, nbook.max(1) as u32 * 0x59),
                digest(&m, 0x100_0000, top_now - 0x100_0000),
                format!("{:x}", m.r32(SEED)),
            ];
            assert_eq!(ds.join(" "), p[4], "{line:.200}");
        }
        cases += 1;
    }
    assert_eq!(cases, 3000);
}
