//! talk.c: the rules of a conversation - whether a person will talk, how
//! well disposed they are, the language fee, a creature's garbled speech,
//! the answer to "where is", region events and the rumour ticker's text
//! (rumor.c).
//!
//! Globals (talk.c's state):
//!   1965E0  dword  the object talked to
//!   19659C  dword  its creature block (people: 59973's; creatures +47h)
//!   195A84  dword  the same block, for others
//!   196594  dword  its faction record, then the first ancestor of kind
//!                  2, 7 or 9 when there is one; 196590 the faction itself
//!   195D34  dword  disposition toward the player (signed)
//!   1965EC  dword  a 1000h-byte heap block for the face picture
//!                  (97979797h once freed)
//!   1966AA  word   flags (bit 0: a creature that speaks a tongue)
//!   1966A8  word   the tongue's skill; 1966A6 word the tongue
//!   1966B9  byte   1 while the language fee is being settled; 1966B6 its
//!                  step (0..3); 195D58 the fee
//!   196271  byte   the last yes/no answer (1 yes, 2 no)
//!   190D10  byte   a face was loaded
//!   191016         the garbled sentence
//! Faction record fields: +0 kind, +1 region, +1D reputation (word),
//! +21 id, +33 face (word), +36 social kind (0..4), +58 parent.
//! Player block ([195BE0]): +28 word minutes the fee's journey takes,
//! +2A personality, +40 bit 0 sex, +85 gold carried, +91 a reputation
//! word per social kind, +9D+6n skill n (+9F its uses).

use crate::converse::converse;
use crate::cstring::strcat_at;
use crate::disease::{resistance, wears_enchantment};
use crate::faction;
use crate::guild::membership_bits;
use crate::heap::{alloc, release};
use crate::damage::question;
use crate::machine::Machine;
use crate::object::find_by_id;
use crate::random::range;
use crate::time::TimeHooks;
use crate::text::{quest_list, TextHooks};

pub const TALKED_TO: u32 = 0x19_65E0;
pub const BLOCK: u32 = 0x19_659C;
pub const BLOCK_SHARED: u32 = 0x19_5A84;
pub const FACTION: u32 = 0x19_6594;
pub const OWN_FACTION: u32 = 0x19_6590;
pub const DISPOSITION: u32 = 0x19_5D34;
pub const FACE: u32 = 0x19_65EC;
pub const FLAGS: u32 = 0x19_66AA;
pub const TONGUE_SKILL: u32 = 0x19_66A8;
pub const TONGUE: u32 = 0x19_66A6;
pub const FEE_ACTIVE: u32 = 0x19_66B9;
pub const FEE_STEP: u32 = 0x19_66B6;
pub const FEE: u32 = 0x19_5D58;
pub const ANSWER: u32 = 0x19_6271;
pub const FACE_LOADED: u32 = 0x19_0D10;
pub const GARBLED: u32 = 0x19_1016;

const PLAYER: u32 = 0x19_5BE0;
const CONTROLS: u32 = 0x19_5BF8;
const REGION: u32 = 0x19_6268;
/// Per creature career: tongue skill word, tongue word.
const TONGUES: u32 = 0x17_9ACC;
const FREED: u32 = 0x9797_9797;
const TALK_C: u32 = 0x17_03F0;
const NO_RESPONSE: u32 = 0x17_03F7;

/// Routines outside talk.c a conversation reaches (TextHooks: those of
/// TEXT.RSC's records and the quests' symbols; TimeHooks: time passing's,
/// the fee's journey running time.rs's 4AB2F for real).
/// TalkHooks::crime_seen's default: 41347 (guards::seen) with each line
/// of sight through `line_of_sight`.
pub fn crime_seen<H: TalkHooks + ?Sized>(m: &mut Machine, h: &mut H) -> Option<u32> {
    crate::guards::seen(m, &mut |m, a, b| h.line_of_sight(m, a, b))
}

pub trait TalkHooks: TextHooks + TimeHooks {
    /// 3F09F: message box `id`.
    fn message(&mut self, m: &mut Machine, id: u32);
    /// 3F09F(id, 5): the yes/no box `id` (answering into [196271]); by
    /// default as `message`, which the harness logs alike.
    fn question(&mut self, m: &mut Machine, id: u32) {
        self.message(m, id);
    }
    /// 7CBA1: the notice line `text`.
    fn notice(&mut self, m: &mut Machine, text: u32);
    /// 59973: a person object's creature block.
    fn person_block(&mut self, m: &mut Machine, obj: u32) -> u32;
    /// 17DE3: is the topic's place `place` known (nonzero)? By default the
    /// real routine (`place_known`, its error box through TextHooks'
    /// `error`; a fault or the box gives 0 here, the machine's latch and
    /// exit code set); tests without the map override it.
    fn place_known(&mut self, m: &mut Machine, place: u32) -> u32
    where
        Self: Sized,
    {
        place_known(m, &mut ErrorBox(self), place, PLACE_AREA).unwrap_or(0)
    }
    /// 287BD: mark `obj`'s place `record` on the map - by default the
    /// real routine (keep::mark_place, its texts through these hooks).
    /// None where it faults or a load ends the game.
    fn reveal(&mut self, m: &mut Machine, obj: u32, record: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::keep::mark_place(m, self, obj, record)
    }
    /// 4A748: running quest `quest`'s message `msg` (its QRC, 3E7D7)
    /// expanded into 190FE4 (text.rs; 1664A passes width 0). None where
    /// the record's expansion gives None.
    fn quest_message(&mut self, m: &mut Machine, quest: u32, msg: u32) -> Option<()>
    where
        Self: Sized,
    {
        crate::text::quest_message(m, self, quest, msg, 0)
    }
    /// C7FD9 (XnGine): distance between two points.
    fn distance(&mut self, m: &mut Machine, x1: u32, z1: u32, x2: u32, z2: u32) -> u32;
    /// 41347: which of the guards about see the player (bit 0 a person,
    /// bit 1 a guard): run for real (guards::seen) by default, each line
    /// of sight through `line_of_sight`. None where the original faults.
    fn crime_seen(&mut self, m: &mut Machine) -> Option<u32> {
        crime_seen(m, self)
    }
    /// 23C72 (XnGine): whether `a` sees `b`.
    fn line_of_sight(&mut self, m: &mut Machine, a: u32, b: u32) -> u32;
    /// 40C87: send the guards (`reason`).
    fn send_guards(&mut self, m: &mut Machine, reason: u32);
    /// 12DB50 (XnGine): the screen's mode `n`.
    fn mode(&mut self, m: &mut Machine, n: u32);
    /// 6CB53 with no destination: picture file `name` loaded onto the heap.
    fn load_image(&mut self, m: &mut Machine, name: u32) -> u32;
    /// 411BF: person `obj`'s face picture into `face` (`person_face`).
    fn person_face(&mut self, m: &mut Machine, obj: u32, face: u32) -> Option<()> {
        person_face(m, obj, face)
    }
    /// 17A61: list line `text` at (`x`, `y`), colour `colour` (None: the
    /// stale stack word 174C3 passes), `width` wide (`list_line`).
    fn list_item(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, colour: Option<u32>, width: u32)
    where
        Self: Sized,
    {
        list_line(m, self, text, x, y, colour, width);
    }
    /// 7CA1F: draw `text` at (`x`, `y`) in `colour`, `width` wide (the
    /// values sign-extended words; None: 174C3's stale colour).
    fn draw_text(&mut self, m: &mut Machine, text: u32, x: u32, y: u32, colour: Option<u32>, width: u32);
    /// 12B136: take the next input event (while [12AC00] is set).
    fn drain(&mut self, m: &mut Machine);
    /// 7D068: whether key `code` was pressed.
    fn pressed(&mut self, m: &mut Machine, code: u32) -> u32;
}

/// TextHooks' error box as the area code's (both are 50069).
struct ErrorBox<'a, H: TextHooks>(&'a mut H);

impl<H: TextHooks> crate::archive::ArchiveHooks for ErrorBox<'_, H> {
    fn error(&mut self, m: &mut Machine, msg: u32) {
        self.0.error(m, msg);
    }
}

/// Where 17DE3's area lives: its stack local [ebp-30h] in the original,
/// here a fixed place among the stack locals (disk::SCRATCH; not part of
/// any compared state).
pub const PLACE_AREA: u32 = crate::disk::SCRATCH + 0x6800;
/// Topic places: 87D71's kind and sub per place (signed words).
const PLACE_KINDS: u32 = 0x17_9CC8;
const PLACE_SUBS: u32 = 0x17_9C8E;
/// The name of the town a "where is" answer names.
const PLACE_NAME: u32 = 0x19_572C;

/// 17DE3: is topic place `place` known in the region: a town offering
/// its kind and sub (87D71) read into `area`; found (+0Ch an object),
/// its name is copied to 19572C (checked strcpy, 20h noted, talk.c
/// 64Ah) and the area let go (86397). 1 when found, else 0.
pub fn place_known(m: &mut Machine, h: &mut impl crate::archive::ArchiveHooks, place: u32, area: u32) -> Option<u32> {
    let kind = m.r16(PLACE_KINDS.wrapping_add(place.wrapping_mul(2))) as i16 as i32 as u32;
    let sub = m.r16(PLACE_SUBS.wrapping_add(place.wrapping_mul(2))) as i16 as i32;
    crate::area::town_offering(m, h, area, kind, sub)?;
    if m.r32(area + 0xC) == 0 {
        return Some(0);
    }
    crate::cstring::strcpy_at(m, PLACE_NAME, m.r32(area + 0x10), 0x20, TALK_C, 0x64A);
    crate::area::free(m, area);
    Some(1)
}

/// 713B3: the player's knightly rank when the order (membership 80h)
/// belongs to this region, else 0.
pub fn knight_rank(m: &mut Machine) -> u32 {
    let member = membership_bits(m, 0x80);
    if member == 0 {
        return 0;
    }
    let order = faction::find(m, m.r16(member + 3) as i16 as i32 as u32);
    if m.r8(order.wrapping_add(1)) == m.r8(REGION) { m.r8(member) as u32 } else { 0 }
}

/// 15674: start talking to `obj` (a person, kind 8 or 35h, or a creature,
/// kind 12h): refusals, the disposition, then the language fee or the
/// conversation.
pub fn start(m: &mut Machine, h: &mut impl TalkHooks, obj: u32) -> Option<()> {
    m.w32(FACE, 0);
    m.w8(FACE_LOADED, 0);
    m.w32(TALKED_TO, obj);
    if m.r16(obj + 0x19) & 0x8000 != 0 {
        h.message(m, 0x1C25);
        return Some(());
    }
    let kind = m.r8(obj);
    if kind != 8 && kind != 0x12 && kind != 0x35 {
        h.message(m, 0x1C24);
        return Some(());
    }
    if kind == 0x35 && m.r16(obj + 0x1D) & 1 != 0 {
        h.notice(m, NO_RESPONSE);
        return Some(());
    }
    m.w16(FLAGS, 0);
    let block;
    if kind == 8 || kind == 0x35 {
        block = h.person_block(m, obj);
        m.w32(BLOCK, block);
        m.w8(FLAGS, m.r8(FLAGS) & 0xFE);
    } else {
        block = obj + 0x47;
        m.w32(BLOCK, block);
        let career = m.r8(block + 0x43) as u32;
        if career < 0x2B {
            m.w8(FLAGS, m.r8(FLAGS) | 1);
        }
        let skill = m.r16(TONGUES + career * 4);
        m.w16(TONGUE_SKILL, skill);
        m.w16(TONGUE, m.r16(TONGUES + career * 4 + 2));
        if skill == 0 {
            h.message(m, 0x1C24);
            return Some(());
        }
        if skill == 1 {
            m.w8(FLAGS, m.r8(FLAGS) & 0xFE);
        }
    }
    m.w32(BLOCK_SHARED, block);
    let fid = m.r16(block.wrapping_add(0x227)) as i16 as i32 as u32;
    let fac = faction::find(m, fid);
    m.w32(FACTION, fac);
    let face = alloc(m, 0x1000, TALK_C, 0x212);
    m.w32(FACE, face);
    if m.r8(fac) == 4 {
        let n = m.r16(fac.wrapping_add(0x33)) as u32;
        load_face(m, n)?;
    }
    let mut f = fac;
    while f != 0 && !matches!(m.r8(f), 2 | 7 | 9) {
        f = m.r32(f + 0x58);
    }
    m.w32(OWN_FACTION, fac);
    if f != 0 {
        m.w32(FACTION, f);
    }
    let social = m.r32(FACTION);
    let mut disp = m.r16(social.wrapping_add(0x1D)) as i16 as i32;
    m.w32(DISPOSITION, disp as u32);
    disp = disp.wrapping_add(knight_rank(m) as i32);
    m.w32(DISPOSITION, disp as u32);
    let sk = m.r8(m.r32(FACTION).wrapping_add(0x36)) as u32;
    if sk < 5 {
        let rep = m.r16(m.r32(PLAYER).wrapping_add(sk * 2 + 0x91)) as i16 as i32;
        disp = disp.wrapping_add(rep);
        m.w32(DISPOSITION, disp as u32);
        disp = disp.wrapping_add(resistance(m, sk) as i32);
    } else {
        disp = disp.wrapping_add(resistance(m, 100) as i32);
    }
    m.w32(DISPOSITION, disp as u32);
    if wears_enchantment(m, 0) != 0 {
        let pers = m.r16(m.r32(PLAYER) + 0x2A) as i16 as i32;
        disp = disp.wrapping_add(pers / 5);
        m.w32(DISPOSITION, disp as u32);
    }
    if disp < -0x14 {
        h.message(m, 0x1C25);
        let face = m.r32(FACE);
        if face != 0 && face != FREED {
            release(m, face, TALK_C, 0x232);
            m.w32(FACE, FREED);
        }
        return Some(());
    }
    m.w8(FEE_ACTIVE, 0);
    let block = m.r32(BLOCK);
    if m.r16(block.wrapping_add(0x227)) as i16 as i32 == 0x200
        && (m.r16(m.r32(PLAYER) + 0x40) & 1) != (m.r16(block.wrapping_add(0x40)) & 1)
        && m.r16(m.r32(CONTROLS)) & 4 == 0
    {
        // 164CD (does the player speak it?) always says yes
        m.w8(FEE_ACTIVE, 1);
        m.w8(FEE_STEP, 0);
        return Some(());
    }
    converse(m, h, m.r32(TALKED_TO))?;
    Some(())
}

/// 7DDC9 (damage::question): the yes/no question `id`, shown by 3F09F.
fn ask(m: &mut Machine, h: &mut impl TalkHooks, id: u32) {
    let id = question(m, id);
    h.question(m, id);
}

/// 15A50: one step of settling the language fee: ask, name a fee of
/// 50..75 less the disposition (none at 0 or below), take it from the
/// gold carried (refunded with a message if that runs below 0), the time
/// passes, then talk. Returns the fee flag (1 while settling); None where
/// the conversation's start (14AE8) faults.
pub fn fee_step(m: &mut Machine, h: &mut impl TalkHooks) -> Option<u32> {
    if m.r8(FEE_ACTIVE) == 1 {
        let step = m.r8(FEE_STEP);
        let mut finish = false;
        match step {
            0 => {
                ask(m, h, 0x1C20);
                m.w8(FEE_STEP, 1);
            }
            1 => {
                if m.r8(ANSWER) == 2 {
                    converse(m, h, m.r32(TALKED_TO))?;
                } else {
                    let fee = range(m, 0x32, 0x4B).unwrap().wrapping_sub(m.r32(DISPOSITION) as i32);
                    m.w32(FEE, fee as u32);
                    if fee > 0 {
                        ask(m, h, 0x1C22);
                        m.w8(FEE_STEP, 3);
                    } else {
                        ask(m, h, 0x1C21);
                        m.w8(FEE_STEP, 2);
                    }
                }
            }
            3 => {
                if m.r8(ANSWER) == 1 {
                    let p = m.r32(PLAYER);
                    let fee = m.r32(FEE);
                    m.w32(p + 0x85, m.r32(p + 0x85).wrapping_sub(fee));
                    if m.r32(p + 0x85).wrapping_add(fee) < fee {
                        m.w32(p + 0x85, m.r32(p + 0x85).wrapping_add(fee));
                        h.message(m, 0x1C23);
                        m.w8(FEE_ACTIVE, 0);
                    } else {
                        finish = true;
                    }
                } else {
                    finish = true;
                }
            }
            2 => finish = true,
            _ => {}
        }
        if finish {
            if m.r8(ANSWER) == 2 {
                converse(m, h, m.r32(TALKED_TO))?;
            } else {
                let minutes = m.r16(m.r32(PLAYER) + 0x28) as i16 as i32 as u32;
                crate::time::pass_minutes(m, h, minutes)?;
                converse(m, h, m.r32(TALKED_TO))?;
            }
        }
    }
    Some(m.r8(FEE_ACTIVE) as u32)
}

/// 169D4: what a creature's `sentence` sounds like: the player's tongue
/// skill gets its uses set to 1 (not added to), then unless a 1..100 roll
/// falls within the skill, 2..4 random words of the tongue (its quest
/// list, 4A044) in 191016. None where reading a word does, or where the
/// copy faults: 191016 lies 32h bytes into 190FE4, where 4A044 leaves the
/// word, so a word that long is appended onto itself without end.
pub fn garble(m: &mut Machine, h: &mut impl TalkHooks, sentence: u32) -> Option<u32> {
    m.guard(|m| garbled(m, h, sentence)).flatten()
}

fn garbled(m: &mut Machine, h: &mut impl TalkHooks, sentence: u32) -> Option<u32> {
    let skill = m.r16(TONGUE_SKILL) as u32 * 6;
    let p = m.r32(PLAYER);
    m.w16(p.wrapping_add(skill).wrapping_add(0x9F), 1);
    let value = m.r16(p.wrapping_add(skill).wrapping_add(0x9D)) as i16 as i32;
    if range(m, 1, 100).unwrap() <= value {
        return Some(sentence);
    }
    let words = range(m, 2, 4).unwrap();
    m.w8(GARBLED, 0);
    for _ in 0..words {
        let tongue = m.r16(TONGUE) as u32;
        let w = quest_list(m, h, tongue)?;
        strcat_at(m, GARBLED, w, TALK_C, 0x423, 4);
        if m.faulted() {
            return None;
        }
    }
    Some(GARBLED)
}

/// Topic state 166C5 reads.
pub const ASKING: u32 = 0x19_65DC;
pub const TOPIC: u32 = 0x19_5D28;
pub const TOPIC_INDEX: u32 = 0x19_65E8;
pub const TOPIC_PLACES: u32 = 0x19_6488;
pub const ANSWERS: u32 = 0x19_657C;
pub const WORLD: u32 = 0x19_5AC4;
pub const PLAYER_OBJ: u32 = 0x19_5AA4;
pub const OUTDOORS: u32 = 0x17_89FA;

/// 166C5: the answer (a text id) to the current topic. Asking where
/// something is (mode 2): an item's place is shown on the map when it is
/// within 800h, or on a 1..100 roll of 25 or less, outdoors. Otherwise the
/// topic's answer word from the 6-byte records at [19657C], with 8000h
/// when it has a flag (kept in 190D11); `alt` prefers the second answer.
/// None where the map note (287BD) faults or ends the game.
pub fn answer(m: &mut Machine, h: &mut impl TalkHooks, alt: u32) -> Option<u32> {
    if m.r32(ASKING) == 2 {
        let topic = m.r32(TOPIC);
        if m.r16(topic + 4) != 0 {
            return Some(0x64);
        }
        let record = m.r32(topic + 0x12);
        if record == 0 {
            let place = m.r8(TOPIC_PLACES.wrapping_add(m.r32(TOPIC_INDEX))) as u32;
            return Some(if h.place_known(m, place) != 0 { 0xA } else { 0xB });
        }
        let world = m.r32(WORLD);
        let obj = find_by_id(m, world, m.r32(record + 0x14));
        m.w32(0x19_5A90, m.r32(obj + 7));
        m.w32(0x19_5A94, m.r32(obj + 0xF));
        if m.r8(OUTDOORS) == 1 {
            let me = m.r32(PLAYER_OBJ);
            let (x, z, px, pz) = (m.r32(obj + 7), m.r32(obj + 0xF), m.r32(me + 7), m.r32(me + 0xF));
            let d = h.distance(m, x, z, px, pz) as i32;
            if d < 0x800 || range(m, 1, 100).unwrap() <= 0x19 {
                h.reveal(m, obj, m.r32(m.r32(TOPIC) + 0x12))?;
                return Some(0x1CA4);
            }
        }
        return Some(0x1CA5);
    }
    let own = m.r16(m.r32(OWN_FACTION).wrapping_add(0x21));
    if own != 0x326 && own != 0x34A {
        m.w8(0x19_66B4, 1);
    }
    let rec = m.r32(ANSWERS).wrapping_add(m.r32(TOPIC_INDEX).wrapping_mul(6));
    let flag = if m.r16(rec + 4) != 0 {
        m.w8(0x19_0D11, m.r8(rec + 4));
        0x8000
    } else {
        0
    };
    let second = m.r16(rec + 2) as i16 as i32 as u32;
    if alt != 0 && m.r16(rec + 2) != 0 {
        return Some(flag | second);
    }
    if m.r16(rec) != 0 {
        return Some(flag | m.r16(rec) as i16 as i32 as u32);
    }
    Some(flag | second)
}

/// 1664A: the answer to the current topic (166C5, `alt` as there) said
/// into 190FE4: a flagged one (8000h) is message `id & 7FFFh` of the
/// running quest numbered [190D11] (4BB64, kept in [199780] and [199764]
/// even when none runs; 4A748 the quest's QRC record), else TEXT.RSC's record `id`
/// (4A6B5). The expander's %hnt and %hnt2 (TextHooks::hint).
pub fn hint(m: &mut Machine, h: &mut impl TalkHooks, alt: u32) -> Option<u32> {
    let id = answer(m, h, alt)?;
    if id & 0x8000 != 0 {
        let q = crate::quests::find(m, m.r8(0x19_0D11) as i8 as i32 as u32);
        m.w32(0x19_9780, q);
        m.w32(0x19_9764, q);
        h.quest_message(m, q, id & 0x7FFF)?;
    } else {
        crate::text::text_record(m, h, id, 0, 0)?;
    }
    Some(crate::text::WORK)
}

/// 1811D: how far the place of topic record `record` is from the player.
pub fn distance_to(m: &mut Machine, h: &mut impl TalkHooks, record: u32) -> u32 {
    let world = m.r32(WORLD);
    let obj = find_by_id(m, world, m.r32(record + 0x14));
    let me = m.r32(PLAYER_OBJ);
    let (x, z, px, pz) = (m.r32(obj + 7), m.r32(obj + 0xF), m.r32(me + 7), m.r32(me + 0xF));
    h.distance(m, x, z, px, pz)
}

/// Region event state (rumor.c): per region a 50h-byte record at
/// 18F044: +0 a duration byte per event (1Dh events), +1Dh an active
/// flag per event, +3Ah an active flag per event category, +4Ch the
/// faction id of event 12h. Events' categories at 178E58, their duration
/// ranges (min, max bytes) at 178EAF.
pub const REGION_EVENTS: u32 = 0x18_F044;
const EVENT_CATEGORY: u32 = 0x17_8E58;
const EVENT_DAYS: u32 = 0x17_8EAF;

/// 13E17: event `event` begins in region `region`: an event of the same
/// category already running is ended (every event of the category is
/// cleared), the duration is rolled, and event 12h names a random faction
/// of kind 1. None where the original faults (no faction of the kind).
pub fn start_event(m: &mut Machine, region: u32, event: u32) -> Option<()> {
    let base = REGION_EVENTS.wrapping_add(region.wrapping_mul(0x50));
    let cat = m.r8(EVENT_CATEGORY.wrapping_add(event)) as u32;
    if m.r8(base.wrapping_add(0x3A).wrapping_add(cat)) != 0 {
        for i in 0..0x1Du32 {
            if m.r8(EVENT_CATEGORY.wrapping_add(event)) == m.r8(EVENT_CATEGORY + i) {
                m.w8(base.wrapping_add(0x1D).wrapping_add(i), 0);
            }
        }
    }
    m.w8(base.wrapping_add(0x1D).wrapping_add(event), 1);
    m.w8(base.wrapping_add(0x3A).wrapping_add(cat), 1);
    let lo = m.r8(EVENT_DAYS.wrapping_add(event.wrapping_mul(2))) as i32;
    let hi = m.r8(EVENT_DAYS.wrapping_add(event.wrapping_mul(2)).wrapping_add(1)) as i32;
    let days = range(m, lo, hi)?;
    m.w8(base.wrapping_add(event), days as u8);
    if event == 0x12 {
        let f = faction::random_of_kind(m, 1)?;
        m.w16(base.wrapping_add(0x4C), m.r16(f.wrapping_add(0x21)));
    }
    Some(())
}

/// 13F06: event `event` ends in region `region` (its category with it).
pub fn end_event(m: &mut Machine, region: u32, event: u32) {
    let base = REGION_EVENTS.wrapping_add(region.wrapping_mul(0x50));
    m.w8(base.wrapping_add(0x1D).wrapping_add(event), 0);
    let cat = m.r8(EVENT_CATEGORY.wrapping_add(event)) as u32;
    m.w8(base.wrapping_add(0x3A).wrapping_add(cat), 0);
}

/// The rumour ticker: its text, the heap block to free with it, the
/// scroll position and the flag (8 in 1940DA) saying the text is a heap
/// block.
pub const RUMOUR_TEXT: u32 = 0x19_6474;
pub const RUMOUR_BLOCK: u32 = 0x17_8E54;
pub const RUMOUR_X: u32 = 0x19_6470;
pub const RUMOUR_FLAGS: u32 = 0x19_40DA;
const RUMOR_C: u32 = 0x17_02CC;

/// 13D2D: show rumour `text` (scrolling in from x 140h); the previous
/// block is freed, and `text` is kept to free later when flag 8 says it
/// is a heap block (the flag is then cleared).
pub fn set_rumour(m: &mut Machine, text: u32) {
    let old = m.r32(RUMOUR_BLOCK);
    if old != 0 && old != FREED {
        release(m, old, RUMOR_C, 0x34);
    }
    let keep = if m.r8(RUMOUR_FLAGS) & 8 != 0 { text } else { 0 };
    m.w32(RUMOUR_BLOCK, keep);
    m.w32(RUMOUR_TEXT, text);
    m.w32(RUMOUR_X, 0x140);
    m.w8(RUMOUR_FLAGS, m.r8(RUMOUR_FLAGS) & 0xF7);
}

/// 13DB6: the rumour is gone (its block freed).
pub fn clear_rumour(m: &mut Machine) {
    let old = m.r32(RUMOUR_BLOCK);
    if old != 0 && old != FREED {
        release(m, old, RUMOR_C, 0x3E);
    }
    m.w32(RUMOUR_BLOCK, 0);
    m.w32(RUMOUR_TEXT, 0);
}

/// 16AA3: face picture `face` read into the face block [1965EC] (4096
/// bytes at face * 4096 of FACES.CIF; from 1000 a child's, one of six
/// picked by the dice - CHLD00I0.RCI's first six for 1000, the next six
/// above); [190D10] set. None where the original stops (6D13E's path).
pub fn load_face(m: &mut Machine, face: u32) -> Option<()> {
    m.w8(0x19_0D10, 1);
    let (name, at) = if (face as i32) < 1000 {
        (0x17_0411, face)
    } else {
        let base = if face == 1000 { 0 } else { 6 };
        let k = range(m, 0, 5)?;
        (0x17_0404, (base + k) as u32)
    };
    let fd = crate::disk::open(m, name)?;
    crate::clib::lseek(m, fd, at.wrapping_shl(12), 0);
    let buf = m.r32(0x19_65EC);
    crate::clib::read(m, fd, buf, 0x1000);
    crate::clib::close(m, fd);
    Some(())
}

fn sx16(v: u32) -> u32 {
    v as u16 as i16 as i32 as u32
}

/// 5A4A9: the width of `s` in the current font: each character's font word
/// (at 6 + 4 * (c - 21h), the index a signed word; a space [12DA40])
/// summed in 16 bits, plus the spacing [12DA48] for each character but
/// spaces.
pub fn text_width(m: &Machine, s: u32) -> u32 {
    let (mut sum, mut n, mut p) = (0u32, 0u32, s);
    loop {
        let c = m.r8(p) as u32;
        if c == 0 || m.faulted() {
            break;
        }
        if c == 0x20 {
            sum = sum.wrapping_add(m.r16(0x12_DA40) as u32);
        } else {
            n = n.wrapping_add(1);
            let at = m.r32(0x12_DA74).wrapping_add(6).wrapping_add(sx16(c.wrapping_sub(0x21)) << 2);
            sum = sum.wrapping_add(m.r16(at) as u32);
        }
        p = p.wrapping_add(1);
    }
    sx16(sum).wrapping_add(sx16(m.r16(0x12_DA48) as u32).wrapping_mul(n))
}

/// 17A61: a list line: drawn (7CA1F at `x` + [196580] in 16 bits, the
/// font words [142940] = 6 and [142948] = 64h meanwhile, put back after)
/// and its width (5A4A9) noted in [196578] when wider (signed) than any
/// so far.
pub fn list_line(m: &mut Machine, h: &mut impl TalkHooks, text: u32, x: u32, y: u32, colour: Option<u32>, width: u32) -> Option<()> {
    let f1 = m.r16(0x14_2940);
    m.w16(0x14_2940, 6);
    let f2 = m.r16(0x14_2948);
    m.w16(0x14_2948, 0x64);
    let at = sx16(x.wrapping_add(m.r16(0x19_6580) as u32));
    h.draw_text(m, text, at, sx16(y), colour.map(sx16), sx16(width));
    let w = text_width(m, text);
    if w as i32 > m.r32(0x19_6578) as i32 {
        m.w32(0x19_6578, w);
    }
    m.w16(0x14_2940, f1);
    m.w16(0x14_2948, f2);
    if m.faulted() { None } else { Some(()) }
}

/// The faces file (TFAC00I0.RCI: 1000h-byte pictures).
const FACES: u32 = 0x17_0DC9;
/// The 24 pictures (+1Bh >> 7) with faces of their own, then each one's
/// first face (words).
const FACE_PICTURES: u32 = 0x17_B66D;
const FACE_FIRST: u32 = 0x17_B69D;
/// Each terrain kind's group of face sets.
const FACE_GROUPS: u32 = 0x17_B667;

/// 411BF: person `obj`'s face picture (1000h bytes) into `face`, read from
/// TFAC00I0.RCI. One rand() is drawn and kept; the generator is seeded with
/// the person's id (+1Fh, its halves or'ed) for the choice and put back to
/// the kept draw after. A person whose picture (+1Bh >> 7) is one of the 24
/// at 17B66D takes that one's first face plus rand() % 24; otherwise a
/// building kind (504D8 of +1Bh) naming a face (+4) gives it, and failing
/// that the climate's terrain kind (1FFF1) picks a group of sets (17B667,
/// eight a group), rand() & 3 one of its first four (the next four for a
/// woman: [195A84] +40h bit 0) and rand() % 10 a face from that set's
/// first. None where the original faults.
pub fn person_face(m: &mut Machine, obj: u32, face: u32) -> Option<()> {
    m.guard(|m| person_face_at(m, obj, face)).flatten()
}

fn person_face_at(m: &mut Machine, obj: u32, face: u32) -> Option<()> {
    let kept = crate::random::rand(m);
    let id = m.r32(obj + 0x1F);
    crate::random::srand(m, id | id >> 16);
    let pic = (m.r16(obj + 0x1B) as u32) >> 7;
    let found = (0..0x18).map(|k| FACE_PICTURES + 2 * k).find(|&a| m.r16(a) as u32 == pic);
    let index = match found {
        Some(at) => {
            let base = sx16(m.r16(FACE_FIRST + (at - FACE_PICTURES)) as u32) as i32;
            (crate::random::rand(m) as i32 % 0x18).wrapping_add(base)
        }
        None => {
            let rec = crate::qinit::building_kind(m, m.r16(obj + 0x1B) as u32);
            if rec != 0 && m.r16(rec + 4) != 0 {
                m.r16(rec + 4) as i32
            } else {
                let t = crate::map::climate_kind(m);
                let set = ((m.r8(FACE_GROUPS + t) as i32) << 3).wrapping_add(crate::random::rand(m) as i32 & 3);
                let woman = if m.r16(m.r32(0x19_5A84) + 0x40) & 1 != 0 { 4 } else { 0 };
                let at = (set.wrapping_add(woman) as u32).wrapping_mul(2);
                let base = sx16(m.r16(FACE_FIRST.wrapping_add(at)) as u32) as i32;
                (crate::random::rand(m) as i32 % 10).wrapping_add(base)
            }
        }
    };
    let fd = crate::disk::open(m, FACES)?;
    crate::clib::lseek(m, fd, (index as u32) << 12, 0);
    crate::clib::read(m, fd, face, 0x1000);
    crate::clib::close(m, fd);
    crate::random::srand(m, sx16(kept));
    if m.faulted() { None } else { Some(()) }
}
