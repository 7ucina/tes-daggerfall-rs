//! Entering buildings and talking to their people (click.c): the shelf
//! of a shop or house filled on entry and put back on leaving, the
//! person-click dispatcher by building kind (751DB), the plain talk
//! (756C6), a house's door (7461D) and the activate dispatcher (74024).
//!
//! The shelf is the static object at 1960D9h (its first child [196118]):
//! entering moves the building's stock objects (kind 24h, +1B the
//! building's picture word) onto it as items, or fills it once a visit
//! (the pictures seen this visit are listed at 1A4B80, [1A4C8C] of them);
//! leaving (74C10, through [195ADC]) puts it back under [195AEC] as kind
//! 24h. Books (kinds 10, 11, 14) are listed by title from books\bokNNNNN.txt
//! (75172) for a pick menu (7D24F, its handler 74ABA in [195AE4]).
//!
//! The screens (758F0 repair, 767A6 the generic menu, 75B7A the daedra)
//! only note their state ([196274] the screen, [196272] up) and load their
//! picture. The shelf's item window (922F6) and the ground's (926AD) open
//! through invwin.rs. Everything unported - and the ported services with
//! worlds of their own (guild halls 6DC35, talk 15674, the quest file
//! loader 4BDB7) - goes to `BuildingHooks::call` by address; a dungeon's
//! door loads it (arrive 86794, keep 28C72) and a house's front door
//! (keep 87281) runs, their callees by address through `EnterHooks`.

use crate::calendar::building_open;
use crate::click;
use crate::cstring::{strcpy_at, strlen};
use crate::damage::question;
use crate::faction;
use crate::guild::membership;
use crate::heap::mc_site;
use crate::itemgen::{item_of_kind, ItemHooks};
use crate::machine::Machine;
use crate::object::{create_child, delete_children, detach, move_to, new_id};
use crate::politics::region_faction;
use crate::printf::sprintf_args;
use crate::qinit::building_record;
use crate::random::range;

/// The shelf object; [196118] is its first child.
pub const SHELF: u32 = 0x19_60D9;
const FIRST: u32 = 0x19_6118;
/// The building's picture word while inside.
const PICTURE: u32 = 0x19_5F58;
/// Where leaving puts the shelf back.
const BACK_TO: u32 = 0x19_5AEC;
/// The leaving handler (74C10 while a shelf is out).
const ON_LEAVE: u32 = 0x19_5ADC;
const SEEN: u32 = 0x1A_4B80;
const SEEN_COUNT: u32 = 0x1A_4C8C;
/// The camera, whose position new items take.
const CAMERA: u32 = 0x19_5AA4;
const BOOK_IDS: u32 = 0x19_0444;
const PLAYER: u32 = 0x19_5BE0;
const SCREEN: u32 = 0x19_6274;
const SCREEN_UP: u32 = 0x19_6272;
const MSG: u32 = 0x19_03A4;
const CLICK_C: u32 = 0x17_6198;
const BOOK_FMT: u32 = 0x17_627D;
/// Flags: 1940D7 bit 1 a closed building's stock only; 1940D9 bit 1 open.
const SHOP_FLAGS: u32 = 0x19_40D7;
const OPEN_FLAGS: u32 = 0x19_40D9;
const REGION: u32 = 0x19_6268;
/// The quest file picked by 4C274 (a name; 0 none).
const PICKED: u32 = 0x19_61F5;

pub trait BuildingHooks {
    /// An unported callee `addr` (or a ported one run elsewhere) with its
    /// arguments (EAX, EDX, EBX, ECX, then the stack, in order); its EAX.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
}

/// The ported callees' own hooks, by address.
pub struct ByCall<'a, H: BuildingHooks>(pub &'a mut H);

impl<H: BuildingHooks> ItemHooks for ByCall<'_, H> {
    fn magic_item(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_0430, &[item, arg]);
    }
    fn artifact(&mut self, m: &mut Machine, item: u32, arg: u32) {
        self.0.call(m, 0x6_077F, &[item, arg]);
    }
    fn book(&mut self, m: &mut Machine, item: u32, kind: u32) {
        self.0.call(m, 0x5_F75B, &[item, kind]);
    }
}

impl<H: BuildingHooks> crate::qcom::QcomHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

fn at_camera(m: &mut Machine, o: u32) {
    let cam = m.r32(CAMERA);
    for k in [7, 0xB, 0xF] {
        let v = m.r32(cam + k);
        m.w32(o + k, v);
    }
}

/// 74AF2: move the stock of building `a` (its children of kind 24h whose
/// +1B word is `pic`, and - `kind` not FFFFFFFFh - whose item group +67h
/// is `kind`; with 1940D7 bit 1 only those whose +8Ah word is FFFFh) onto
/// the emptied shelf as items at the camera. Returns how many.
pub fn restock(m: &mut Machine, a: u32, kind: u32, pic: u32) -> Option<u32> {
    let mut n = 0;
    delete_children(m, SHELF)?;
    let mut o = m.r32(a + 0x3F);
    while o != 0 {
        let next = m.r32(o + 0x37);
        if m.r8(o) == 0x24
            && m.r16(o + 0x1B) as u32 == pic
            && (m.r8(SHOP_FLAGS) & 2 == 0 || m.r16(o + 0x8A) as i16 == -1)
            && (kind == 0xFFFF_FFFF || m.r16(o + 0x67) as u32 == kind)
        {
            n += 1;
            m.w8(o + 0x15, m.r8(o + 0x15) & 0xFD | 0x20);
            detach(m, o);
            move_to(m, SHELF, o);
            at_camera(m, o);
            m.w8(o, 2);
        }
        o = next;
    }
    Some(n)
}

/// 76A32: was the building with picture `pic` stocked this visit.
pub fn visited(m: &Machine, pic: u32) -> u32 {
    let n = m.r32(SEEN_COUNT) as i32;
    (0..n.max(0)).any(|i| m.r32(SEEN + 4 * i as u32) == pic) as u32
}

fn note_visit(m: &mut Machine, pic: u32) {
    let n = m.r32(SEEN_COUNT);
    m.w32(SEEN_COUNT, n.wrapping_add(1));
    m.w32(SEEN.wrapping_add(n << 2), pic);
}

/// 74C10: put the shelf's items back under [195AEC] as the building's
/// stock (kind 24h, flag 2, +1B the building's picture word).
pub fn put_back(m: &mut Machine) {
    m.w32(ON_LEAVE, 0);
    let mut o = m.r32(FIRST);
    while o != 0 {
        let next = m.r32(o + 0x37);
        m.w8(o + 0x15, m.r8(o + 0x15) | 2);
        detach(m, o);
        let to = m.r32(BACK_TO);
        move_to(m, to, o);
        m.w8(o, 0x24);
        let pic = m.r16(PICTURE);
        m.w16(o + 0x1B, pic);
        o = next;
    }
}

/// 75172: the first EAh bytes of book `id`'s file (books\bok%05d.txt)
/// into `buf`, read as they come (no end mark added). None where the
/// original faults.
pub fn book_title(m: &mut Machine, buf: u32, id: u32) -> Option<()> {
    mc_site(m, CLICK_C, 0x24A);
    sprintf_args(m, MSG, BOOK_FMT, &[id])?;
    let f = crate::disk::open(m, MSG)?;
    crate::clib::read(m, f, buf, 0xEA);
    crate::clib::close(m, f);
    Some(())
}

/// 74C81: entering shop-like building record `rec` of building `a`
/// (picture word `pic`). Its stock of books (group 7) is moved onto the
/// shelf; with none, and not stocked this visit, the shelf gets a book
/// per two of the record's quality (+19h; at least one) of kind
/// quality / 6. Bookshops (kind 10, 11, 14) list the shelf's books by
/// title for a pick (7D24F); the others open the shelf's window (922F6).
/// None where the original faults.
pub fn enter_shop(m: &mut Machine, h: &mut impl BuildingHooks, a: u32, rec: u32, pic: u32) -> Option<()> {
    m.guard(|m| enter_shop_body(m, h, a, rec, pic))?
}

fn enter_shop_body(m: &mut Machine, h: &mut impl BuildingHooks, a: u32, rec: u32, pic: u32) -> Option<()> {
    m.w16(PICTURE, pic as u16);
    let n = restock(m, a, 7, pic)?;
    if n == 0 && visited(m, pic) == 0 {
        note_visit(m, pic);
        let q = m.r8(rec + 0x19) as u32;
        let count = (q >> 1).max(1);
        for _ in 0..count {
            let o = create_child(m, SHELF, 0, 0x6B)?;
            m.w8(o, 2);
            at_camera(m, o);
            m.w8(o + 0x15, m.r8(o + 0x15) | 0x20);
            item_of_kind(m, &mut ByCall(h), 7, m.r8(rec + 0x19) as u32 / 6, o + 0x47)?;
        }
    }
    if matches!(m.r8(rec + 0x18), 0xA | 0xB | 0xE) {
        let buf = m.r32(0x19_5C44);
        let start = buf.wrapping_add(1000);
        let mut p = start;
        let mut i = 0u32;
        let mut o = m.r32(FIRST);
        while o != 0 {
            let id = m.r16(o + 0x86);
            m.w16(BOOK_IDS + 2 * i, id);
            book_title(m, buf, m.r16(BOOK_IDS + 2 * i) as u32)?;
            i += 1;
            strcpy_at(m, p, buf, 4, CLICK_C, 0x1DF);
            p = p.wrapping_add(strlen(m, p) + 1);
            o = m.r32(o + 0x37);
        }
        m.w8(p, 0);
        h.call(m, 0x7_D24F, &[start]);
        m.w32(0x19_5AE4, 0x7_4ABA);
        m.w8(SCREEN_UP, 1);
        m.w32(ON_LEAVE, 0x7_4C10);
        m.w32(BACK_TO, a);
        m.w8(0x1A_4C9C, 1);
    } else {
        crate::invwin::open_over(m, &mut ByCall(h), SHELF, 1, 4)?;
        m.w32(ON_LEAVE, 0x7_4C10);
        m.w32(BACK_TO, a);
    }
    Some(())
}

/// 74ECA: entering any other building record `rec` of building `a`
/// (picture word `pic`): whether it is open now (4B28C) sets 1940D9 bit 1
/// and clears 1940D7 bit 1 (or the reverse); its stock (any group) is
/// moved onto the shelf; with none, and not stocked this visit, it is
/// filled by kind (5EE0C, itemgen::stock_shelf: kind + 20h and the
/// quality), a house (kind 0)
/// with a 1Bh/4 item a quarter of the time (1..100 under 25); a kind 9
/// building with no stock gets two 17h items (kinds 1 and 0) with fresh
/// ids. The shelf's window opens (922F6, 1 when open). None where the
/// original faults.
pub fn enter_house(m: &mut Machine, h: &mut impl BuildingHooks, a: u32, rec: u32, pic: u32) -> Option<()> {
    m.guard(|m| enter_house_body(m, h, a, rec, pic))?
}

fn enter_house_body(m: &mut Machine, h: &mut impl BuildingHooks, a: u32, rec: u32, pic: u32) -> Option<()> {
    m.w16(PICTURE, pic as u16);
    if building_open(m, rec)? != 0 {
        m.w8(OPEN_FLAGS, m.r8(OPEN_FLAGS) | 2);
        m.w8(SHOP_FLAGS, m.r8(SHOP_FLAGS) & 0xFD);
    } else {
        m.w8(OPEN_FLAGS, m.r8(OPEN_FLAGS) & 0xFD);
        m.w8(SHOP_FLAGS, m.r8(SHOP_FLAGS) | 2);
    }
    let n = restock(m, a, 0xFFFF_FFFF, pic)?;
    if n == 0 && visited(m, pic) == 0 {
        note_visit(m, pic);
        let kind = m.r8(rec + 0x18) as u32;
        let q = m.r8(rec + 0x19) as u32;
        crate::itemgen::stock_shelf(m, &mut ByCall(h), SHELF, kind + 0x20, q)?;
        if m.r8(rec + 0x18) == 0 && range(m, 1, 100)? < 0x19 {
            crate::invuse::make_carried(m, &mut ByCall(h), SHELF, 0x1B, 4)?;
        }
    }
    if n == 0 && m.r8(rec + 0x18) == 9 {
        for kind in [1, 0] {
            let o = create_child(m, SHELF, 0, 0x6B)?;
            m.w8(o, 2);
            m.w8(o + 0x15, m.r8(o + 0x15) | 0x21);
            let id = new_id(m, m.r32(m.r32(0x19_5AC4) + 0x1F) >> 16);
            m.w32(o + 0x1F, id);
            at_camera(m, o);
            item_of_kind(m, &mut ByCall(h), 0x17, kind, o + 0x47)?;
        }
    }
    let open = (m.r8(OPEN_FLAGS) & 2 != 0) as u32;
    crate::invwin::open_over(m, &mut ByCall(h), SHELF, open, 4)?;
    m.w32(ON_LEAVE, 0x7_4C10);
    m.w32(BACK_TO, a);
    Some(())
}

/// 74ABA: book `i` of the list picked: the screen down, the book read
/// (59B7B, its id sign-extended) and the shelf put back.
pub fn book_picked(m: &mut Machine, h: &mut impl BuildingHooks, i: u32) {
    m.w8(SCREEN_UP, 0);
    let id = m.r16(BOOK_IDS.wrapping_add(i.wrapping_mul(2))) as i16 as i32 as u32;
    h.call(m, 0x5_9B7B, &[id]);
    put_back(m);
}

/// A screen with picture `name`: already up ([196274] = `id`) gives 1;
/// `on` 0 gives 0; else, once 12AC00 is clear (12B136 waits), the picture
/// loads (6CB53) into [195BE8] and the screen is noted up. `note` is the
/// generic menu's title, kept in [1A4C80] while waiting.
fn screen(m: &mut Machine, h: &mut impl BuildingHooks, id: u8, name: u32, on: u32, note: bool) -> u32 {
    if m.r8(SCREEN) == id {
        return 1;
    }
    if on == 0 {
        return 0;
    }
    if note {
        m.w32(0x1A_4C80, on);
    }
    while m.r8(0x12_AC00) != 0 {
        h.call(m, 0x12_B136, &[]);
    }
    let p = h.call(m, 0x6_CB53, &[name, 0]);
    m.w32(0x19_5BE8, p);
    m.w8(SCREEN, id);
    m.w8(SCREEN_UP, 1);
    1
}

/// 758F0: the repair screen (repr01i0.img, 1Ah).
pub fn repair_screen(m: &mut Machine, h: &mut impl BuildingHooks, on: u32) -> u32 {
    screen(m, h, 0x1A, 0x17_62DD, on, false)
}

/// 767A6: the generic menu (gnrc01i0.img, 1Ch) titled `title`.
pub fn menu_screen(m: &mut Machine, h: &mut impl BuildingHooks, title: u32) -> u32 {
    screen(m, h, 0x1C, 0x17_6322, title, true)
}

/// 75B7A: the daedra's screen (daed00i0.img, 1Bh).
pub fn daedra_screen(m: &mut Machine, h: &mut impl BuildingHooks, on: u32) -> u32 {
    screen(m, h, 0x1B, 0x17_62EA, on, false)
}

/// 4CD80: the person of faction 1FEh, the first time ([1997AE]), starts
/// its quest file (4BDB7 at 1A5BE4); 1 then.
pub fn first_quest(m: &mut Machine, h: &mut impl BuildingHooks, word: u32) -> u32 {
    if m.r8(0x19_97AE) == 0 && m.r16(word) == 0x1FE {
        m.w8(0x19_97AE, 1);
        h.call(m, 0x4_BDB7, &[0x1A_5BE4]);
        return 1;
    }
    0
}

/// 756C6: talk to `npc`: its id into [195A84] (59973); the quest events
/// (31843 for 1Ch and 1, 4BBD8 for 1Ch, 47h and 1, and 2C406 for a person
/// of a faction) are offered first; none taking it, a person of no quest
/// with +49h bit 80h makes its offer (4CB5D, the bit cleared) and, no
/// quest file picked, the talk starts (15674). None where an event faults.
pub fn person(m: &mut Machine, h: &mut impl BuildingHooks, npc: u32) -> Option<()> {
    m.guard(|m| person_body(m, h, npc))?
}

fn person_body(m: &mut Machine, h: &mut impl BuildingHooks, npc: u32) -> Option<()> {
    let id = h.call(m, 0x5_9973, &[npc]);
    m.w32(0x19_5A84, id);
    let word = m.r16(npc + 0x47) as u32;
    let mut taken = h.call(m, 0x3_1843, &[0x1C, npc, 0]);
    taken |= h.call(m, 0x3_1843, &[1, 0, npc]);
    taken |= crate::quests::trigger(m, &mut ByCall(h), 0x1C, npc, 0)?;
    taken |= crate::quests::trigger(m, &mut ByCall(h), 0x47, npc, 0)?;
    taken |= crate::quests::trigger(m, &mut ByCall(h), 1, 0, npc)?;
    if m.r8(npc) == 8 && word != 0 {
        taken |= h.call(m, 0x2_C406, &[word]);
    }
    if taken != 0 {
        return Some(());
    }
    if m.r8(npc) == 8 && m.r8(npc + 0x26) == 0 && m.r8(npc + 0x49) & 0x80 != 0 {
        h.call(m, 0x4_CB5D, &[npc]);
        m.w8(npc + 0x49, m.r8(npc + 0x49) & 0x7F);
        if m.r8(PICKED) != 0 {
            return Some(());
        }
    }
    h.call(m, 0x1_5674, &[npc]);
    Some(())
}

/// 4CB5D: a person's own offer (`npc` 0: none): its faction (192EE of the
/// signed word at +47h) of type 4 other than 197h rolls a quest file (4C274
/// 'R', 0, '0', 'C'), any other one of 'A', 'K', '0', 'C' unless [1789FA]
/// is 3 (the region's quests done), at the player's level (+81h).
pub fn offer(m: &mut Machine, npc: u32) -> Option<()> {
    if npc == 0 {
        return Some(());
    }
    // (192EE sign-extends the id itself)
    let f = faction::find(m, m.r16(npc + 0x47) as u32);
    let level = m.r8(m.r32(PLAYER) + 0x81);
    if m.r8(f) == 4 && m.r16(f + 0x21) != 0x197 {
        crate::quests::pick(m, [0x52, 0, 0x30, 0x43], level).map(|_| ())
    } else if m.r8(0x17_89FA) != 3 {
        crate::quests::pick(m, [0x41, 0x4B, 0x30, 0x43], level).map(|_| ())
    } else {
        Some(())
    }
}

/// Does faction `f` (or its parent, +58h) have id `id`.
fn of_faction(m: &Machine, f: u32, id: u16) -> bool {
    m.r16(f + 0x21) == id || (m.r32(f + 0x58) != 0 && m.r16(m.r32(f + 0x58) + 0x21) == id)
}

/// 751DB: a person clicked to talk. Noted ([1A4C88], [195CE8], its
/// faction word [195F68]); its faction (192EE of +47h, else the region's
/// of type 0Fh). A person of no quest whose faction is 354h (then the
/// region's of type 7, whose id it takes) or of type 7 with a parent may
/// offer a quest (4C274 'R'-files of the region's feature and 'C') when
/// [195A00] lists none of that faction; one picked ends it. Then the
/// faction 1FEh's first quest; a faction of type 8 brings up the daedra's
/// screen. Out of a building, or with no rule below, it is plain talk
/// (756C6). The Thieves Guild (2Ah) and the Dark Brotherhood (6Ch) deal
/// with members (6DC35); by the building's kind: banks (3) the banking
/// menu, shops (0, 5, 6, 8, 12) the selling menu, a smith (2) or armourer
/// (9) with +47h bit 3 the repair screen (1A4C9D 2 or FFh), 13 likewise
/// (3, +49h bit 3), guild halls (11, 14) 6DC35, the tavern (15) its screen 1EE84 -
/// each only to people marked (+49h bit 3) as serving. None where the
/// original faults.
pub fn talk(m: &mut Machine, h: &mut impl BuildingHooks, npc: u32) -> Option<()> {
    m.guard(|m| talk_body(m, h, npc))?
}

fn talk_body(m: &mut Machine, h: &mut impl BuildingHooks, npc: u32) -> Option<()> {
    let w = npc + 0x47;
    m.w32(0x1A_4C88, npc);
    m.w32(0x19_5CE8, npc);
    let word = m.r16(w);
    m.w16(0x19_5F68, word);
    let rec = building_record(m, npc);
    let mut f = faction::find(m, m.r16(w) as i16 as i32 as u32);
    if f == 0 {
        f = region_faction(m, m.r8(REGION) as u32, 0xF)?;
    }
    if m.r8(npc + 0x26) == 0 && (m.r16(w) == 0x354 || (m.r8(f) == 7 && m.r8(f + 1) != 0xFF)) {
        if m.r16(w) == 0x354 {
            f = region_faction(m, m.r8(REGION) as u32, 7)?;
            if f != 0 {
                let id = m.r16(f + 0x21);
                m.w16(w, id);
            }
        }
        if click::has_id(m, m.r16(f + 0x21) as i16 as i32 as u32) == 0 {
            let level = m.r8(m.r32(PLAYER) + 0x81);
            let feature = click::region_feature(m);
            crate::quests::pick(m, [0x52, 0, feature as u8, 0x43], level)?;
            if m.r8(PICKED) != 0 {
                return Some(());
            }
        }
    }
    if m.faulted() {
        return None;
    }
    if m.r8(npc + 0x26) == 0 && first_quest(m, h, w) != 0 {
        return Some(());
    }
    let word = m.r16(w);
    if word != 0 && word != 0xFFFF && m.r8(faction::find(m, word as i16 as i32 as u32)) == 8 {
        daedra_screen(m, h, 1);
        return Some(());
    }
    if rec == 0 {
        return person(m, h, npc);
    }
    if of_faction(m, f, 0x2A) && membership(m, 3) != 0 {
        h.call(m, 0x6_DC35, &[npc]);
        return Some(());
    }
    if of_faction(m, f, 0x6C) && membership(m, 0) != 0 {
        h.call(m, 0x6_DC35, &[npc]);
        return Some(());
    }
    if of_faction(m, f, 0x6C) && membership(m, 0) == 0 {
        return person(m, h, npc);
    }
    let serving = m.r8(w + 2) & 8 != 0;
    match m.r8(rec + 0x18) {
        0 | 5 | 6 | 8 | 0xC => {
            if serving {
                m.w32(0x1A_4C84, npc);
                m.w32(0x1A_4C98, 0x7_6A15);
                menu_screen(m, h, 0x17_6297);
                return Some(());
            }
        }
        2 | 9 => {
            if m.r16(w) & 8 != 0 {
                let k = if m.r8(rec + 0x18) == 2 { 2 } else { 0xFF };
                m.w8(0x1A_4C9D, k);
                m.w32(0x1A_4C90, npc);
                repair_screen(m, h, 1);
                return Some(());
            }
        }
        3 => {
            m.w32(0x1A_4C98, 0x6_B376);
            m.w32(0x1A_4C84, npc);
            if serving {
                menu_screen(m, h, 0x17_628F);
                return Some(());
            }
        }
        0xB | 0xE => {
            h.call(m, 0x6_DC35, &[npc]);
            return Some(());
        }
        0xD => {
            if serving {
                m.w8(0x1A_4C9D, 3);
                m.w32(0x1A_4C90, npc);
                repair_screen(m, h, 1);
                return Some(());
            }
        }
        0xF => {
            if serving {
                return crate::tavern::enter(m, h);
            }
        }
        _ => {}
    }
    person(m, h, npc)
}

/// 7461D: activate the object of pick record `pick` (+4) if it is a
/// building's or a dungeon's door (kinds 6, 2Bh, 38h); 1 when it led into
/// a building. The door's picture archive (+2 word of [195DC0] >> 7; one
/// ending in 74 counts as 74) and record decide: 38h and 14Bh (a dungeon:
/// not on foot a message, else the dungeon loaded, arrive 86794, and its
/// automap, keep 28C72); with a building record, 4Ah (a house's door: on
/// foot and outdoors 287BD and the front door, keep 87281, else 873DE)
/// and 47h, 48h and 51h (shops: 48h record 3 a closed house picked open,
/// 135E6 at level 13h, gets treasure 5FA0E 0Eh and its stock; others below
/// record 4 7499C); with none, 4Ah says it has nothing of value, 5Fh asks
/// to leave the dungeon (7DDC9 26h, answered yes: the window over the
/// ground, invwin 926AD; else the
/// automap saved (save.rs 28BCD, for real), and the area left, enter 86D37). None where the
/// original faults or
/// the game ends (`m.exit_code`).
pub fn door(m: &mut Machine, h: &mut impl BuildingHooks, pick: u32) -> Option<u32> {
    m.guard(|m| door_body(m, h, pick))?
}

fn on_foot(m: &Machine) -> bool {
    m.r16(m.r32(PLAYER) + 0x40) & 0x600 == 0
}

/// A dungeon's door: on foot the dungeon whose id is the world's is
/// loaded (86794(-1), arrive.rs) and its automap (28C72, keep.rs); else
/// the message `msg`. None where the load faults or ends the game.
fn dungeon(m: &mut Machine, h: &mut impl BuildingHooks, msg: u32) -> Option<()> {
    if on_foot(m) {
        crate::arrive::load_dungeon(m, &mut ByCall(h), 0xFFFF_FFFF)?;
        crate::keep::load_automap(m)?;
    } else {
        h.call(m, 0x7_CBA1, &[msg]);
    }
    Some(())
}

fn door_body(m: &mut Machine, h: &mut impl BuildingHooks, pick: u32) -> Option<u32> {
    let obj = m.r32(pick + 4);
    let rec = building_record(m, obj);
    if !matches!(m.r8(obj), 6 | 0x2B | 0x38) {
        return Some(0);
    }
    let w = m.r16(m.r32(0x19_5DC0) + 2) as u32;
    let mut arch = w >> 7;
    let record = w & 0x7F;
    if arch % 100 == 0x4A {
        arch = 0x4A;
    }
    if rec != 0 {
        match arch {
            0x38 | 0x14B => dungeon(m, h, 0x17_61A0)?,
            0x4A => {
                if !on_foot(m) {
                    h.call(m, 0x7_CBA1, &[0x17_61C4]);
                } else if m.r8(m.r32(m.r32(CAMERA) + 0x43)) == 1 {
                    let key = m.r16(rec + 0x12);
                    let found = (0..0x15).any(|i| m.r16(0x18_7644 + 2 * i) == key);
                    m.w8(0x19_6263, found as u8);
                    crate::keep::mark_place(m, &mut ByCall(h), obj, rec)?;
                    crate::keep::front_door(m, &mut ByCall(h), rec)?;
                } else {
                    h.call(m, 0x8_73DE, &[]);
                    m.w8(0x19_6263, 0);
                }
            }
            0x47 | 0x48 | 0x51 => {
                if arch == 0x48 && record == 3 {
                    if building_open(m, rec)? == 0
                        && crate::enter::pick_lock(m, &mut ByCall(h), rec, 0x13, obj)? != 0
                    {
                        let female = m.r16(m.r32(PLAYER) + 0x40) as u32 & 1;
                        let level = m.r8(rec + 0x19) as u32;
                        crate::creature::treasure(m, &mut ByCall(h), 0xE, SHELF, level, female)?;
                        m.w32(BACK_TO, obj);
                        put_back(m);
                        let pic = m.r32(0x19_5D54);
                        enter_house(m, h, obj, rec, pic)?;
                        return Some(1);
                    }
                } else if (record as i32) < 4 {
                    let pic = m.r32(0x19_5D54);
                    click::enter_building(m, h, obj, rec, pic)?;
                    return Some(1);
                }
            }
            _ => {}
        }
    } else {
        match arch {
            0x38 | 0x14B => dungeon(m, h, 0x17_61E8)?,
            0x4A => {
                h.call(m, 0x7_CBA1, &[0x17_620C]);
            }
            0x5F => {
                if m.r32(0x19_59E8) != 0 {
                    let id = question(m, 0x26);
                    h.call(m, 0x3_F09F, &[id, 5]);
                } else {
                    m.w8(0x19_6271, 2);
                }
                if m.r8(0x19_6271) == 1 {
                    m.w8(0x19_62B1, 1);
                    crate::invwin::open(m, &mut ByCall(h), 1, 0, 2)?;
                } else {
                    crate::save::save_automap(m)?;
                    let here = m.r16(m.r32(0x19_5AC4) + 0x1B) as u32;
                    crate::enter::leave(m, &mut ByCall(h), here)?;
                }
            }
            _ => {}
        }
    }
    Some(0)
}

/// 873DE: leaving a house by its front door: the building record of the
/// camera's parent (7DF35); the objects under 196120 deleted (8DA1C); the
/// door left unlocked (7E3CD with 0, 0); a flat of the house's kind 6
/// (9A6D0 on the parent's first child); the camera stepped out (C810C on
/// [195C88]) and moved under the world (8DD46); a kind-18h building's
/// world flagged too (9A6D0); 76CF7; outdoors (1789FA 1), [1940D5] bit 1,
/// [1A4A1D], [195A9C] and [1A4A14] cleared; sounds off (69D36); and a
/// place waiting to be noted on the map ([1A41E4], with [1A41DC]) noted
/// (287BD) and cleared. None where the original faults.
pub fn leave_house(m: &mut Machine, h: &mut impl BuildingHooks) -> Option<()> {
    let parent = m.r32(m.r32(CAMERA) + 0x43);
    let rec = building_record(m, parent);
    crate::object::delete_children(m, 0x19_6120)?;
    crate::keep::lock_door(m, rec, 0, 0);
    let first = m.r32(m.r32(m.r32(CAMERA) + 0x43) + 0x3F);
    h.call(m, 0x9_A6D0, &[first, 6]);
    door_step(m, m.r32(0x19_5C88));
    let world = m.r32(0x19_5AC4);
    move_to(m, world, m.r32(CAMERA));
    if m.r8(rec.wrapping_add(0x18)) == 0x18 {
        h.call(m, 0x9_A6D0, &[m.r32(0x19_5AC4), 6]);
    }
    h.call(m, 0x7_6CF7, &[]);
    m.w8(0x17_89FA, 1);
    m.w8(0x19_40D5, m.r8(0x19_40D5) | 2);
    m.w8(0x1A_4A1D, 0);
    m.w32(0x19_5A9C, 0);
    m.w32(0x1A_4A14, 0);
    h.call(m, 0x6_9D36, &[]);
    if m.r32(0x1A_41E4) != 0 {
        let (obj, r) = (m.r32(0x1A_41E4), m.r32(0x1A_41DC));
        crate::keep::mark_place(m, &mut ByCall(h), obj, r)?;
        m.w32(0x1A_41E4, 0);
    }
    if m.faulted() {
        None
    } else {
        Some(())
    }
}

/// C810C (XnGine): the camera stepped back out of door `d`: the heading
/// matrix of the door's object's angles (+2C, +30, +34 of [d+4];
/// 137000, into [147954]), the door's vector ([d+48]) through it
/// (13749E), and the camera's x and z less (each * 80h + 80h) >> 8.
pub fn door_step(m: &mut Machine, d: u32) {
    let o = m.r32(d.wrapping_add(4));
    let mat = m.r32(0x14_7954);
    let (a, b, c) = (m.r32(o + 0x2C), m.r32(o + 0x30), m.r32(o + 0x34));
    crate::objpass::heading_matrix(m, a, b, c, mat);
    let v = m.r32(d.wrapping_add(0x48));
    let (x, y, z) = (m.r32(v), m.r32(v + 4), m.r32(v + 8));
    let (rx, _, rz) = crate::modeltest::turn(m, x, y, z, mat);
    let cam = m.r32(CAMERA);
    let step = |v: u32| ((v.wrapping_mul(0x80).wrapping_add(0x80)) as i32 >> 8) as u32;
    m.w32(cam + 7, m.r32(cam + 7).wrapping_sub(step(rx)));
    m.w32(cam + 0xF, m.r32(cam + 0xF).wrapping_sub(step(rz)));
}

/// 74024: activate: a missile held for release ([195B40]) is let go
/// instead (type 3 at the camera, 5C6A2 and 7D7BA; else 5BCDE). Otherwise
/// within reach (80h) the object's sound (64589, 2) and a door (7461D);
/// what that did not take, with the world unchanged ([196A88]), goes by
/// the object's kind to its click handler (75E08 items, 75E7B (7653C,
/// look_at), 75EA2 people, 75F48 creatures, 75FFF switches, 76460
/// chests, 7606C (nothing), 76088 doors, 762B6 corpses, 763C6 flats,
/// 76503 (7653C below screen 4)). None where the original faults or the
/// game ends.
pub fn activate(m: &mut Machine, h: &mut impl BuildingHooks, pick: u32, obj: u32) -> Option<()> {
    m.guard(|m| activate_body(m, h, pick, obj))?
}

fn activate_body(m: &mut Machine, h: &mut impl BuildingHooks, pick: u32, obj: u32) -> Option<()> {
    let world = m.r32(0x19_6A88);
    m.w32(0x19_5AE0, pick);
    let held = m.r32(0x19_5B40);
    if held != 0 {
        // the held spell runs for real (missile.rs): an area spell goes off
        // at the camera (5C6A2) and its queued hits are cast (7D7BA), any
        // other is let go at the cursor (5BCDE)
        if m.r8(held + 0x4E) == 3 {
            m.w32(0x19_5D5C, 0);
            at_camera(m, held);
            crate::missile::area(m, &mut ByCall(h), held)?;
            crate::missile::cast_queued(m, &mut ByCall(h))?;
        } else {
            crate::missile::let_go(m, &mut ByCall(h), held)?;
        }
        m.w32(0x19_5B40, 0);
        return Some(());
    }
    let near = m.r32(click::DISTANCE) as i32 <= 0x80;
    if near {
        h.call(m, 0x6_4589, &[obj, 2]);
    }
    if near && door(m, h, pick)? != 0 {
        return Some(());
    }
    if world != m.r32(0x19_6A88) {
        return Some(());
    }
    let handler = match m.r8(obj) {
        2 => 0x7_5E08,
        // 75E7B: 7653C
        6 => return look_at(m, h, obj),
        8 => 0x7_5EA2,
        0x12 => 0x7_5F48,
        0x20 => 0x7_5FFF,
        0x21 => 0x7_6460,
        // 7606C does nothing
        0x22 => return Some(()),
        0x2B => 0x7_6088,
        0x2C => 0x7_62B6,
        0x35 => 0x7_63C6,
        // 76503: 7653C below screen 4
        0x38 => {
            if m.r8(0x19_6276) <= 3 {
                look_at(m, h, obj)?;
            }
            return Some(());
        }
        _ => return Some(()),
    };
    h.call(m, handler, &[pick, obj]);
    Some(())
}

/// The opening hours (open, close) per building kind, byte pairs.
const HOURS: u32 = 0x17_C5B8;
/// "...closed... %d ... %d" (the hours a closed building keeps).
const CLOSED_FMT: u32 = 0x17_62F7;
/// The picked model's record (74024 notes it).
const PICKED_MODEL: u32 = 0x19_5AE0;

/// 7653C: an object of a block looked at from outside (75E7B, and 76503
/// below screen 4): a kind-38h object picked on model 1A1h/27h is 1D739.
/// Otherwise, standing in a block (its parent of kind 26h) with a
/// building record (7DF35) not of kind 17h, the building is noted on the
/// town map (287BD), its name (8BD50) said (7CBA1) and, unless of kind 1,
/// open now (4B28C) or of kind 0Eh on, its hours too (sprintf of 1762F7
/// with 17C5B8's pair into 1903A4, click.c 4FAh). None where the original
/// faults or the map's load ends the game.
pub fn look_at(m: &mut Machine, h: &mut impl BuildingHooks, obj: u32) -> Option<()> {
    if m.r8(obj) == 0x38
        && m.r16(m.r32(PICKED_MODEL) + 0xE) as i16 == 0x1A1
        && m.r16(m.r32(PICKED_MODEL) + 0x10) as i16 == 0x27
    {
        h.call(m, 0x1_D739, &[]);
        return Some(());
    }
    if m.r8(m.r32(obj + 0x43)) != 0x26 {
        return Some(());
    }
    let rec = building_record(m, obj);
    if rec == 0 || m.r8(rec + 0x18) == 0x17 {
        return Some(());
    }
    crate::keep::mark_place(m, &mut ByCall(h), obj, rec)?;
    let name = crate::names::building_name(m, &mut ByCall(h), rec)?;
    h.call(m, 0x7_CBA1, &[name]);
    let kind = m.r8(rec + 0x18) as u32;
    if kind != 1 && building_open(m, rec)? == 0 && kind < 0xE {
        mc_site(m, CLICK_C, 0x4FA);
        let open = m.r8(HOURS + kind * 2) as u32;
        let close = m.r8(HOURS + kind * 2 + 1) as u32;
        sprintf_args(m, MSG, CLOSED_FMT, &[open, close])?;
        h.call(m, 0x7_CBA1, &[MSG]);
    }
    Some(())
}

// The adapters' remaining hooks: everything by address.

impl<H: BuildingHooks> crate::archive::ArchiveHooks for ByCall<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: BuildingHooks> crate::text::TextHooks for ByCall<'_, H> {
    fn hint(&mut self, m: &mut Machine, alt: u32) -> Option<u32> {
        Some(self.0.call(m, 0x1_664A, &[alt]))
    }
    fn spell_name(&mut self, m: &mut Machine) -> Option<u32> {
        Some(self.0.call(m, 0x3_7856, &[]))
    }
    fn quest_symbol(&mut self, m: &mut Machine, name: u32, kind: u32, other: u32) -> Option<u32> {
        Some(self.0.call(m, 0x2_CE9E, &[name, kind, other]))
    }
    fn building_npc(&mut self, m: &mut Machine, building: u32) -> u32 {
        crate::quest::building_keeper(m, building)
    }
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.call(m, 0x5_0069, &[msg]);
    }
}

impl<H: BuildingHooks> crate::map::RegionHooks for ByCall<'_, H> {
    fn leave_area(&mut self, m: &mut Machine) {
        self.0.call(m, 0x8_6314, &[]);
    }
    fn load_region(&mut self, m: &mut Machine, region: u32) {
        self.0.call(m, 0x1_DF7F, &[region]);
    }
}

// The inventory window (922F6, 926AD) runs ported; what it reaches
// unported goes by address.
impl<H: BuildingHooks> crate::inventory::InvHooks for ByCall<'_, H> {
    fn break_item(&mut self, m: &mut Machine, item: u32) -> Option<()> {
        self.0.call(m, 0x9_6F95, &[item]);
        Some(())
    }
    fn message(&mut self, m: &mut Machine, id: u32, flag: u32) {
        self.0.call(m, 0x3_F09F, &[id, flag]);
    }
    fn quest_call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
    fn remove_effect(&mut self, m: &mut Machine, effect: u32) {
        self.0.call(m, 0x8_A4E4, &[effect]);
    }
    fn start_spell(&mut self, m: &mut Machine, obj: u32) {
        self.0.call(m, 0x5_AFD5, &[obj]);
    }
}

impl<H: BuildingHooks> crate::inventory::EquipHooks for ByCall<'_, H> {
    fn sound(&mut self, m: &mut Machine, id: u32, at: u32, volume: u32) {
        self.0.call(m, 0x6_9938, &[id, at, volume]);
    }
}

// The held spell's missile routines (missile.rs): their unported callees
// by address (buffers given as their values, MissileHooks::call).
impl<H: BuildingHooks> crate::missile::MissileHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

impl<H: BuildingHooks> crate::invuse::ActionHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
}

impl<H: BuildingHooks> crate::enter::EnterHooks for ByCall<'_, H> {
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32 {
        self.0.call(m, addr, args)
    }
    // a dungeon's door (86794) builds its blocks by address: gen_building
    // stubs 35D6D (the adapter never reaches a town's 86B0B)
    fn dungeon_block(&mut self, m: &mut Machine, rec: u32) -> Option<()> {
        self.0.call(m, 0x3_5D6D, &[rec]);
        Some(())
    }
}

impl<H: BuildingHooks> crate::monster::MonsterHooks for ByCall<'_, H> {
    fn outfitted(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x4_D195, &[creature]);
    }
}

impl<H: BuildingHooks> crate::creature::CreatureHooks for ByCall<'_, H> {
    fn texture(&mut self, m: &mut Machine, id: u32) -> u32 {
        self.0.call(m, 0x13_5D00, &[id, 5, 0])
    }
    fn texture_wait(&mut self, m: &mut Machine) {
        self.0.call(m, 0x13_5E39, &[]);
    }
    fn extra_pictures(&mut self, m: &mut Machine, id: u32) {
        self.0.call(m, 0xC_DC99, &[id]);
    }
    fn animation(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x6_2700, &[creature, 0, 0x30]);
    }
    fn treasure_extra(&mut self, m: &mut Machine, creature: u32) {
        self.0.call(m, 0x6_14FB, &[creature]);
    }
    fn place(&mut self, m: &mut Machine, creature: u32) -> u32 {
        self.0.call(m, 0x7_7960, &[creature, 0x60, 0x12C])
    }
}
