//! Shop prices, haggling and buying spells against the original
//! (harness/gen_trade.py).
use daggerfall::machine::Machine;
use daggerfall::trade::*;
mod common;
use common::hex;

const SHOPB: u32 = 0x30_0000;
const PBLOCK: u32 = 0x30_1000;
const BASK: u32 = 0x30_2000;
const REC: u32 = 0x30_3000;

#[derive(Default)]
struct Rec {
    calls: Vec<String>,
}

impl TradeHooks for Rec {
    fn message(&mut self, _: &mut Machine, n: u32, k: u32) {
        self.calls.push(format!("M {n:x} {k:x}"));
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

/// gen_trade.apply, with the asked/offered values from the line.
fn apply(m: &mut Machine, n: u64, s: &[u32]) {
    put(m, SHOPB, &common::fill(n * 5, 0x100));
    put(m, PBLOCK, &common::fill(n * 5 + 1, 0x400));
    m.w32(SHOP, SHOPB);
    m.w8(SHOPB + 0x19, s[0] as u8);
    m.w8(REGION, s[1] as u8);
    m.w32(PLAYER, PBLOCK);
    m.w16(PBLOCK + 0xF1, s[2] as u16);
    m.w16(PBLOCK + 0x2A, s[3] as u16);
    m.w32(0x19_5BF4, s[4]);
    m.w32(SHOP_KIND, s[5]);
    m.w8(0x19_40DB, s[6] as u8);
    m.w8(0x19_6274, s[7] as u8);
    m.w8(0x19_6271, s[8] as u8);
    m.w32(SPELL_FACTOR, s[9]);
    m.w8(HAGGLING, s[10] as u8);
    m.w16(0x18_F092 + 0x50 * (s[1] & 0xFF), s[11] as u16);
    m.w32(ASKED, s[12]);
    m.w32(OFFERED, s[13]);
}

fn digests(m: &Machine) -> String {
    format!(
        "{:x} {:x} {:x} {:08x}",
        m.r32(ASKED),
        m.r32(OFFERED),
        m.r8(HAGGLING),
        common::fnv(&m.mem[PBLOCK as usize..PBLOCK as usize + 0x400])
    )
}

fn plain(m: &mut Machine, line: &str) {
    let p: Vec<&str> = line.split(" | ").collect();
    let h: Vec<&str> = p[0].split(' ').collect();
    let n: u64 = h[1].parse().unwrap();
    let s: Vec<u32> = p[1].split(' ').map(hex).collect();
    apply(m, n, &s);
    let mut r = Rec::default();
    let res = match h[2] {
        "b" => {
            m.w32(BASKET, BASK);
            let mut prev = BASK + 0x3F;
            if h[3] != "-" {
                for (i, it) in h[3..].iter().enumerate() {
                    let (fl, v) = it.split_once('.').unwrap();
                    let a = BASK + 0x100 * (i as u32 + 1);
                    put(m, a, &common::fill(n * 5 + 2 + i as u64, 0x80));
                    m.w16(a + 0x15, hex(fl) as u16);
                    m.w32(a + 0x6B, hex(v));
                    m.w32(prev, a);
                    prev = a + 0x37;
                }
            }
            m.w32(prev, 0);
            basket_price(m)
        }
        "r" => region_price(m, hex(h[3]) as i32),
        "s" => shop_price(m, hex(h[3]) as i32),
        "o" => {
            let (a, sel) = h[3].split_once('/').unwrap();
            offer(m, hex(a) as i32, hex(sel))
        }
        "m" => {
            remark(m, &mut r);
            m.r32(0) as i32 // the original returns whatever EAX held; not compared
        }
        "d" => deal(m),
        _ => spell_price(m, &mut r, hex(h[3]) as i32),
    };
    let o: Vec<&str> = p[2].splitn(2, ' ').collect();
    if h[2] != "m" {
        assert_eq!(format!("{:x}", res as u32), o[0], "{line}");
    }
    let calls = if r.calls.is_empty() { "-".to_string() } else { r.calls.join(" ; ") };
    assert_eq!(calls, o[1], "{line}");
    assert_eq!(digests(m), p[3], "{line}");
}

fn session(img: &daggerfall::exe::Image, line: &str) {
    let p: Vec<&str> = line.split(" | ").collect();
    let n: u64 = p[0].split(' ').nth(1).unwrap().parse().unwrap();
    let mut m = daggerfall::boot::boot(img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    daggerfall::object::init(&mut m).unwrap();
    let world = m.r32(daggerfall::object::WORLD);
    let po = daggerfall::object::create_child(&mut m, world, 0, 0x100).unwrap();
    m.w32(PLAYER_OBJECT, po);
    let a: Vec<&str> = p[2].split(' ').collect();
    if a[1] == "1" {
        let bk = daggerfall::object::create_child(&mut m, po, 0, 0x80).unwrap();
        m.w8(bk, 2);
        m.w16(bk + 0x67, 0x1B);
        m.w16(bk + 0x69, 0);
    }
    let letter = hex(a[3]);
    if letter != 0 {
        let lt = daggerfall::object::create_child(&mut m, po, 0, 0x80).unwrap();
        m.w8(lt, 2);
        m.w16(lt + 0x67, 0x1B);
        m.w16(lt + 0x69, 2);
        m.w32(lt + 0x6B, letter);
    }
    let s: Vec<u32> = p[1].split(' ').map(hex).collect();
    apply(&mut m, n, &s);
    for sk in 0..0x23u32 {
        let v = ((n as i64 * 31 + sk as i64 * 7) % 106 - 5) as u16;
        m.w16(PBLOCK + 0x9D + 6 * sk, v);
    }
    m.w16(PBLOCK + 0xF1, s[2] as u16);
    let rec: Vec<u8> = (0..a[0].len()).step_by(2).map(|i| u8::from_str_radix(&a[0][i..i + 2], 16).unwrap()).collect();
    put(&mut m, REC, &rec);
    m.w32(SPELL_ON_SALE, REC);
    m.w32(PBLOCK + 0x85, hex(a[2]));
    let mut r = Rec::default();
    let res = buy_spell(&mut m, &mut r);
    let o: Vec<&str> = p[3].splitn(2, ' ').collect();
    if o[0] == "fault" {
        assert_eq!(res, None, "{line}");
        assert_eq!(m.exit_code, None, "the port ended the game where the original faulted");
        return;
    }
    assert_eq!(res, Some(()), "{line}");
    let calls = if r.calls.is_empty() { "-".to_string() } else { r.calls.join(" ; ") };
    assert_eq!(calls, o[1], "{line}");
    let arena = &m.mem[0x100_0000..m.dpmi_top as usize];
    let d = format!("{} {:x} {:08x}", digests(&m), m.dpmi_top, common::fnv(arena));
    assert_eq!(d, p[4], "{line}");
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let mut m = Machine::new(&img);
    let mut cases = 0;
    for line in common::vectors("trade.txt").lines() {
        common::leak_case(&mut m);
        if line.starts_with("S ") {
            session(&img, line);
        } else {
            plain(&mut m, line);
        }
        cases += 1;
    }
    assert_eq!(cases, 6200);
}
