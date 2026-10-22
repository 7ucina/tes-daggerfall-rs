//! Calendar routines against the original (harness/gen_calendar.py).
use daggerfall::calendar::*;
use daggerfall::random::SEED;
mod common;
use common::hex;

#[test]
fn matches_original() {
    let Some(mut m) = common::machine() else { return };
    let mut cases = 0;
    for line in include_str!("vectors/calendar.txt").lines() {
        let (head, want) = line.split_once(" | ").unwrap();
        let h: Vec<u32> = head.split(' ').skip(1).map(hex).collect();
        let got = match head.split(' ').next().unwrap() {
            "split" => {
                m.w32(CLOCK, h[0]);
                split_clock(&mut m);
                let f: Vec<String> = [0x19_5B24, 0x19_5B38, 0x19_5B28, 0x19_5B4C, 0x19_5B3C]
                    .iter()
                    .map(|&a| format!("{:x}", m.r32(a)))
                    .chain([m.r8(0x19_5F24), m.r8(0x19_5F25)].iter().map(|b| format!("{b:x}")))
                    .collect();
                add_month(&mut m);
                format!("{} {}", f.join(" "), m.r32(CLOCK))
            }
            "date" => {
                const BUF: u32 = 0x30_0000;
                m.mem[BUF as usize..BUF as usize + 64].fill(0);
                m.mem[0x18_8A40..0x18_8AD0].fill(0);
                let r = date_string(&mut m, h[0], BUF).unwrap();
                let text: Vec<u8> = m.mem[BUF as usize..].iter().take_while(|&&b| b != 0).copied().collect();
                let hexed: String = text.iter().map(|b| format!("{b:02x}")).collect();
                format!("{r:x} {hexed} {:08x}", common::fnv(&m.mem[0x18_8A40..0x18_8AD0]))
            }
            "hindex" => format!("{:x}", holiday_index(&m, h[0], h[1])),
            "htoday" => format!("{:x}", holiday_today(&m, h[0], h[1])),
            "weather" => {
                m.w32(SEED, h[0]);
                m.w32(CLOCK, h[1]);
                m.mem[0x19_5E2A..0x19_5E32].fill(0);
                roll_weather(&mut m, h[2]);
                let w: String = (0..6).map(|i| format!("{:02x}", m.r8(WEATHER + i))).collect();
                format!("{w} {:x}", m.r32(SEED))
            }
            o => panic!("{o}"),
        };
        assert_eq!(got, want, "{line}");
        cases += 1;
    }
    assert_eq!(cases, 15000);
}
