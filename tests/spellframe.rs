//! The spellbook's whole screen against the original
//! (harness/gen_spellframe.py): the frame 4193C with its real drawing -
//! the book's picture, the points, the pick list 7D53F (its input, the
//! thumb, the entries) and the page 41E7D - on the game's art; the
//! screen, DGROUP, the colours and the heap compared.
use daggerfall::machine::Machine;
use daggerfall::picklist::{self, PickHooks};
use daggerfall::spellbook::{self, BookHooks, ShelfHooks};
use daggerfall::{heap, screen};
mod common;
use common::{fill, fnv, hex};

const SCREEN: u32 = 0x1E0_0000;
const FONTBASE: u32 = 0x1E1_0000;
const SAVED: u32 = 0x1E3_0000;
const BOOK: u32 = 0x1E4_0000;
const KINDS: u32 = 0x1E5_0000;
const SHEET: u32 = 0x1E8_0000;
const BLOCK: u32 = 0x1E9_8000;
const OBJS: u32 = 0x1EA_0000;
const KINDSN: usize = 0x2_8000;
const SHEETN: usize = 0x1_4000;
const PICKLIST_C: u32 = 0x17_6E38;

/// The book's drawing run for real; open says the book is open; the
/// rest (casting, closing, the buttons) is never reached while browsing.
struct Real {
    opened: u32,
}

impl daggerfall::disease::ScheduleHooks for Real {
    fn message(&mut self, _: &mut Machine, _: u32) {
        unreachable!("browsing casts nothing")
    }
    fn notice(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("browsing casts nothing")
    }
    fn paper_doll(&mut self, _: &mut Machine) {
        unreachable!("browsing casts nothing")
    }
    fn hands(&mut self, _: &mut Machine) {
        unreachable!("browsing casts nothing")
    }
}

impl BookHooks for Real {
    fn open(&mut self, _: &mut Machine, forced: u32) -> u32 {
        assert_eq!(forced, 0);
        self.opened += 1;
        1
    }
    fn picture(&mut self, m: &mut Machine, pic: u32) {
        let w = |m: &Machine, at: u32| m.r16(pic.wrapping_add(at)) as i32;
        let (x, y, ww, hh) = (w(m, 0), w(m, 2), w(m, 4), w(m, 6));
        screen::picture(m, x, y, ww, hh, pic.wrapping_add(0xC));
    }
    fn text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, a: u32, b: u32) {
        screen::text_in(m, text, x as i32, y as i32, a as u8, b as u8);
    }
    fn font(&mut self, m: &mut Machine, n: u32) {
        screen::font_select(m, n);
    }
    fn poll(&mut self, m: &mut Machine, list: u32) -> u32 {
        picklist::run(m, list).unwrap_or(u32::MAX)
    }
    fn show(&mut self, m: &mut Machine, record: u32) {
        spellbook::page(m, record);
    }
    fn sound(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {
        unreachable!("no button is pressed")
    }
    fn say(&mut self, _: &mut Machine, _: u32) {
        unreachable!("browsing casts nothing")
    }
    fn broadcast(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("browsing casts nothing")
    }
    fn cast(&mut self, _: &mut Machine, _: u32, _: u32, _: u32) {
        unreachable!("browsing casts nothing")
    }
}

impl PickHooks for Real {
    fn blit(&mut self, _: &mut Machine, _: u32, _: u32, _: u32, _: u32, _: u32) {
        unreachable!("the book's list is not drawn")
    }
}

impl ShelfHooks for Real {
    fn button(&mut self, _: &mut Machine, _: u32) {
        unreachable!("no button is pressed")
    }
    fn help(&mut self, _: &mut Machine, _: u32, _: u32) {
        unreachable!("the book stays open")
    }
    fn key(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("the frame opens through BookHooks::open")
    }
    fn not_ready(&mut self, _: &mut Machine, _: u32) {
        unreachable!("the frame opens through BookHooks::open")
    }
    fn load(&mut self, _: &mut Machine, _: u32) -> u32 {
        unreachable!("the frame opens through BookHooks::open")
    }
    fn release_key(&mut self, _: &mut Machine) {
        unreachable!("the book stays open")
    }
    fn mouse(&mut self, _: &mut Machine) {
        unreachable!("the book stays open")
    }
    fn back(&mut self, _: &mut Machine, _: u32, _: &[u32]) {
        unreachable!("the book stays open")
    }
}

fn put(m: &mut Machine, at: u32, b: &[u8]) {
    m.mem[at as usize..at as usize + b.len()].copy_from_slice(b);
}

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
}

#[test]
fn matches_original() {
    let Some(img) = common::image() else { return };
    let dir = daggerfall::exe::Image::path().parent().unwrap().join("ARENA2");
    let art = |name: &str| std::fs::read(dir.join(name)).unwrap();
    let fonts: Vec<Vec<u8>> = (0..5).map(|i| art(&format!("FONT{i:04}.FNT"))).collect();
    let books = [art("SPBK00I0.IMG"), art("SPBK01I0.IMG")];
    let (mask, icons) = (art("MASK04I0.IMG"), art("ICON00I0.IMG"));
    let base = daggerfall::boot::boot(&img, &["Z.CFG"], &["PATH=C:\\"]).unwrap().m;
    let mut m = Machine::new(&img);
    m.mem.copy_from_slice(&base.mem);
    m.dpmi_top = base.dpmi_top;
    let mut cases = 0;
    for line in common::vectors("spellframe.txt").lines() {
        common::fresh_case(&mut m);
        let f: Vec<&str> = line.split(" | ").collect();
        let a: Vec<u32> = f[0].split(' ').skip(1).map(hex).collect();
        let (seed, font, book) = (a[1] as u64, a[2], a[3] as usize);
        let s: Vec<u32> = f[1].split(' ').map(hex).collect();
        let (points, max, current, mode) = (s[0], s[1], s[2], s[3]);
        put(&mut m, SCREEN, &fill(seed ^ 1, 64000));
        put(&mut m, SAVED, &fill(seed ^ 2, 64000));
        put(&mut m, BOOK, &books[book]);
        put(&mut m, KINDS, &mask);
        put(&mut m, KINDS + mask.len() as u32, &fill(seed ^ 3, KINDSN - mask.len()));
        put(&mut m, SHEET, &icons);
        put(&mut m, SHEET + icons.len() as u32, &fill(seed ^ 4, SHEETN - icons.len()));
        put(&mut m, BLOCK, &fill(seed ^ 5, 0x200));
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
        m.w32(0x19_96F8, SAVED);
        m.w32(0x19_5BE8, BOOK);
        m.w32(spellbook::KINDS, KINDS);
        m.w32(spellbook::ICON_SHEET, SHEET);
        m.w32(0x19_5BE0, BLOCK);
        m.w16(BLOCK + 0x8D, points as u16);
        m.w16(BLOCK + 0x8F, max as u16);
        for (i, rec) in f[4].split(" ; ").enumerate() {
            let o = OBJS + 0x100 * i as u32;
            let mut b = vec![9u8];
            b.resize(0x47, 0);
            b.extend(bytes(rec));
            put(&mut m, o, &b);
            m.w32(spellbook::LISTED + 4 * i as u32, o);
        }
        m.w16(spellbook::CURRENT, current as u16);
        m.w8(0x19_6270, mode as u8);
        let items = heap::alloc(&mut m, 0x8980, PICKLIST_C, 0x28);
        put(&mut m, items, &bytes(f[3]));
        put(&mut m, spellbook::BOOK_LIST, &bytes(f[2]));
        m.w32(spellbook::LIST_ITEMS, items);
        for p in f[5].split(' ') {
            let v: Vec<u32> = p.split(':').map(hex).collect();
            match v[0] {
                1 => m.w8(v[1], v[2] as u8),
                2 => m.w16(v[1], v[2] as u16),
                _ => m.w32(v[1], v[2]),
            }
        }
        let mut h = Real { opened: 0 };
        let got = common::run(&mut m, |m| spellbook::frame(m, &mut h));
        let result = match got {
            Some(()) if !m.latched() => "ok",
            _ if m.latched() => "fault",
            _ => "stop",
        };
        assert_eq!(result, f[6], "result: {}", f[0]);
        assert_eq!(h.opened, 1);
        let dig = [
            fnv(&m.mem[SCREEN as usize..SCREEN as usize + 64000]),
            fnv(&m.mem[0x17_0000..0x1B_0000]),
            fnv(&m.mem[0x12_B500..0x12_B510]),
            fnv(&m.mem[0x100_0000..m.dpmi_top as usize]),
        ];
        let got: Vec<String> = dig.iter().map(|v| format!("{v:08x}")).collect();
        assert_eq!(got.join(" "), f[7], "digests: {}", f[0]);
        cases += 1;
    }
    assert_eq!(cases, 600);
}
