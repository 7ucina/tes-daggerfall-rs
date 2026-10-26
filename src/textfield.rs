//! The text field the message box types into (the travel map's find
//! prompt, a riddle's answer, the spellmaker's name): 8C566 sets it up on
//! a buffer; the box's loop then runs its frame 8C5C9 (still by address).
use crate::machine::Machine;

/// XnGine's scan table (as input.rs's KEYS) and the count of keys in its
/// buffer.
const KEYS: u32 = 0x14_2308;
const KEY_COUNT: u32 = 0x14_2307;
/// The field: a key held over from the last frame (cleared), its buffer,
/// the text as it was (A0h bytes), its length and its room.
const HELD: u32 = 0x1A_9AB0;
pub const BUFFER: u32 = 0x19_5B94;
const BEFORE: u32 = 0x19_0B44;
const LENGTH: u32 = 0x1A_9AAE;
const ROOM: u32 = 0x1A_9AAC;
/// 8C566's source file name for the checked copy (A0AD9, line 79h).
const FILE: u32 = 0x17_6E2C;

/// 142790 (XnGine): the scan table's 80h bytes and the key count cleared.
pub fn flush(m: &mut Machine) {
    for i in 0..0x20 {
        m.w32(KEYS + 4 * i, 0);
    }
    m.w8(KEY_COUNT, 0);
}

/// 8C566: the keys flushed (142790), no key held, `buf` the field's
/// buffer, its text kept as it was (A0AD9 into 190B44, the size noted as
/// A0h), its length (strlen A0DF4) and its room `n` as words.
pub fn open(m: &mut Machine, buf: u32, n: u32) {
    flush(m);
    m.w8(HELD, 0);
    m.w32(BUFFER, buf);
    crate::cstring::strcpy_at(m, BEFORE, m.r32(BUFFER), 0xA0, FILE, 0x79);
    m.w16(LENGTH, crate::cstring::strlen(m, buf) as u16);
    m.w16(ROOM, n as u16);
}
