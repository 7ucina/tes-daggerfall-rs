//! The bank's whole screen against the original
//! (harness/gen_bankscreen.py): the frame 6B6BB with its real drawing -
//! the saved screen, BANK00I0.IMG, the account's figures (the wealth
//! 7F349, the due date through 4633F), or the houses' / ships' page
//! (BANK01I0.IMG, the rows, the arrows BANK01I1/2.IMG) - in the game's
//! fonts; the calls, the screen, DGROUP, the colours and the heap
//! compared.
use daggerfall::bankscreen::{self, BankScreenHooks};
use daggerfall::machine::{MEM_TOP, Machine};
use daggerfall::screen;
use daggerfall::text::TextHooks;
mod common;
use common::{fill, fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E1_0000;
const SAVED: u32 = 0x1E3_0000;
const BACK: u32 = 0x1E4_0000;
const PAGEP: u32 = 0x1E5_0000;
const ON: u32 = 0x1E5_8000;
const OFF: u32 = 0x1E5_9000;
const ACC: u32 = 0x1E5_A000;
const BLOCK: u32 = 0x1E5_B000;
const OBJS: u32 = 0x1E6_0000;

struct Rec {
    calls: Vec<String>,
    open: u32,
}

impl TextHooks for Rec {
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        common::log(m, &mut self.calls, format!("2ce9e {name:x} {kind:x} {other:x}"));
        None
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        common::log(m, &mut self.calls, format!("342e3 {building:x}"));
        0
    }
}

impl BankScreenHooks for Rec {
    fn open(&mut self, m: &mut Machine, forced: u32) -> u32 {
        common::log(m, &mut self.calls, format!("6b376 {forced:x} {:x}", self.open));
        self.open
    }
    fn close(&mut self, m: &mut Machine) {
        common::log(m, &mut self.calls, "6b510".into());
    }
    fn sound(&mut self, m: &mut Machine, sound: u32, source: u32, volume: u32) {
        common::log(m, &mut self.calls, format!("69938 {sound:x} {source:x} {volume:x}"));
    }
    fn button(&mut self, m: &mut Machine, handler: u32, _: u32) {
        // 6B510 is the leave button's handler too: the generator's one stub
        let s = if handler == 0x6_B510 { "6b510".into() } else { format!("h{handler:x}") };
        common::log(m, &mut self.calls, s);
    }
    fn view(&mut self, m: &mut Machine, count: u32, records: u32) {
        common::log(m, &mut self.calls, format!("6c29b {count:x} {records:x}"));
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let art = |name: &str| std::fs::read(dir.join(name)).unwrap();
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| art(&format!("FONT{i:04}.FNT"))).collect();
    let (b0, b1) = (art("BANK00I0.IMG"), art("BANK01I0.IMG"));
    let (aon, aoff) = (art("BANK01I1.IMG"), art("BANK01I2.IMG"));
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("bankscreen.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<&str> = f[0].split(' ').collect();
        let (seed, font, open) = (hex(a[2]) as u64, hex(a[3]), hex(a[4]));
        put(&mut m, SCREEN, &fill(seed ^ 1, 64000));
        put(&mut m, SAVED, &fill(seed ^ 2, 64000));
        put(&mut m, BACK, &b0);
        put(&mut m, PAGEP, &b1);
        put(&mut m, ON, &aon);
        put(&mut m, OFF, &aoff);
        put(&mut m, ACC, &fill(seed ^ 4, 0x40));
        put(&mut m, BLOCK, &fill(seed ^ 5, 0x100));
        put(&mut m, OBJS, &[0; 0x2000]);
        put(&mut m, MEM_TOP - 0x1_0000, &fill(seed ^ 3, 0x1_0000));
        for i in 0..200 {
            m.w32(screen::ROWS + 4 * i, 320 * i);
        }
        m.w32(screen::PITCH, 320);
        for (i, v) in [0u32, 0, 319, 199].iter().enumerate() {
            m.w32(screen::CLIP + 4 * i as u32, *v);
        }
        screen::font_reset(&mut m);
        for (i, font) in fonts.iter().enumerate() {
            let fa = FONTBASE + i as u32 * 0x4000;
            put(&mut m, fa, font);
            m.w32(screen::FONTS + 4 * i as u32, fa);
        }
        screen::font_select(&mut m, font);
        m.w32(screen::SCREEN, SCREEN);
        let addrs: Vec<u32> = f[1].split(' ').map(hex).collect();
        for (at, v) in [
            bankscreen::SAVED,
            bankscreen::BACKGROUND,
            bankscreen::PAGE_PIC,
            bankscreen::ARROWS_ON,
            bankscreen::ARROWS_OFF,
            daggerfall::bank::ACCOUNT,
        ]
        .iter()
        .zip(&addrs)
        {
            m.w32(*at, *v);
        }
        m.w32(0x19_5BE0, BLOCK);
        m.w32(0x19_5AA0, OBJS);
        let mut prev = OBJS + 0x3F;
        if f[2] != "-" {
            for (i, o) in f[2].split(' ').enumerate() {
                let v: Vec<u32> = o.split(':').map(hex).collect();
                let at = OBJS + 0x100 * (i as u32 + 1);
                m.w8(at, v[0] as u8);
                m.w16(at + 0x67, v[1] as u16);
                m.w16(at + 0x69, 2);
                m.w32(at + 0x6B, v[2]);
                m.w32(prev, at);
                prev = at + 0x37;
            }
        }
        for p in f[3].split(' ') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            match v[0] {
                1 => m.w8(v[1], v[2] as u8),
                2 => m.w16(v[1], v[2] as u16),
                _ => m.w32(v[1], v[2]),
            }
        }
        let mut h = Rec { calls: Vec::new(), open };
        let got = common::run(&mut m, |m| bankscreen::frame(m, &mut h));
        let result = match got {
            Some(()) if !m.latched() => "ok",
            _ if m.latched() => "fault",
            _ => "stop",
        };
        assert_eq!(result, f[5], "result: {}", f[0]);
        let calls = if h.calls.is_empty() { "-".to_string() } else { h.calls.join(" ; ") };
        assert_eq!(calls, f[4], "calls: {}", f[0]);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        ];
        let got: Vec<String> = dig.iter().map(|v| format!("{v:08x}")).collect();
        assert_eq!(got.join(" "), f[6], "digests: {}", f[0]);
        cases += 1;
    }
    assert_eq!(cases, 675);
}
