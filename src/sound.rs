//! sound.c: the music by name, and the sound effects' four channels.
//!
//! The song playing is named at 1A3F50 (13 bytes) with its handle at
//! [1A3F30]; music is on while [1A3F5D] is set. The driver (697E3 stop,
//! 11870 load, A277F/994F0 the channel at [18DC34], A27A0 play) is
//! presentation: calls by address.
//!
//! The channels: four records of 10Ch bytes at 1A3AE8, each HMI's SOS
//! sample structure (0F0h bytes: +0 the sample, +0Ch and +10h its length,
//! +2Ch the volume pair, +30h the loop count, +34h the rate, +38h bits,
//! +3Ch channels, +40h/+44h the pitch and the pan) then the game's own:
//! +F0h the SOS handle (12345678h: free), +F4h the priority, +F8h the
//! volume, +FCh the object the sound comes from, +100h its position (12
//! bytes). Channel 3 is kept for priority -1. The SOS calls (A2460 done,
//! A2504 start, A2687 stop, A20BF pan, A1ED5 volume, all on the digital
//! driver [18DD60]) go by address through ScreenHooks.

use crate::attack::{across, turn, with_height};
use crate::cstring::{memcpy_at, memset_at, stricmp, strcpy_at};
use crate::damage::ScreenHooks;
use crate::machine::Machine;
use crate::random::div0;
use crate::text::heading;

const SONG: u32 = 0x1A_3F50;
const HANDLE: u32 = 0x1A_3F30;
const MUSIC_ON: u32 = 0x1A_3F5D;
const CHANNEL: u32 = 0x18_DC34;
const SOUND_C: u32 = 0x17_5ACC;

/// 6974E: play the song named `name` unless it is the one playing (names
/// compared ignoring case): the old one stopped, the name kept (checked
/// strcpy, 13 bytes), the new one loaded and its handle kept, the channel
/// reset when there is one, and the song started.
pub fn play_music(m: &mut Machine, h: &mut impl ScreenHooks, name: u32) {
    if m.r8(MUSIC_ON) == 0 || stricmp(m, SONG, name) == 0 {
        return;
    }
    h.screen(m, 0x6_97E3, &[]);
    strcpy_at(m, SONG, name, 0xD, SOUND_C, 0x176);
    let handle = h.screen(m, 0x1_1870, &[SONG]);
    m.w32(HANDLE, handle);
    let ch = m.r32(CHANNEL);
    if ch != 0 {
        let v = h.screen(m, 0xA_277F, &[ch]);
        h.screen(m, 0x9_94F0, &[ch, v]);
    }
    let handle = m.r32(HANDLE);
    h.screen(m, 0xA_27A0, &[handle]);
}

const CHANNELS: u32 = 0x1A_3AE8;
const CH: u32 = 0x10C;
const FREE: u32 = 0x1234_5678;
const DIGI: u32 = 0x18_DD60;
const DIGI_ID: u32 = 0x18_DD5C;
const MIDI_ID: u32 = 0x18_DD54;
const CURRENT: u32 = 0x1A_3F34;
const RANGE: u32 = 0x1A_3F2C;
const NEAR_OBJECT: u32 = 0x1A_3F1C;
const LAST_FACING: u32 = 0x1A_3F38;
const SONG_PTR: u32 = 0x1A_3F48;
const SETTINGS: u32 = 0x19_5BF8;
const OPTIONS: u32 = 0x19_5BEC;
const REVERSE: u32 = 0x19_62B3;
const CAMERA: u32 = 0x19_5AA4;
const MUSIC_VOLUME: u32 = 0x18_6DEC;

fn rec(ch: u32) -> u32 {
    CHANNELS + ch * CH
}

fn handle(m: &Machine, ch: u32) -> u32 {
    m.r32(rec(ch) + 0xF0)
}

/// A2460 (sosDIGISampleDone): a 16-bit answer.
fn done_sample(m: &mut Machine, h: &mut impl ScreenHooks, hd: u32) -> bool {
    let digi = m.r32(DIGI);
    h.screen(m, 0xA_2460, &[digi, hd]) & 0xFFFF != 0
}

/// The volume pair the SOS structure and A1ED5 take: the volume's low word
/// sign-extended, in both halves.
fn pair(v: u32) -> u32 {
    let w = v as i16 as i32 as u32;
    (w << 16) | w
}

/// `v * setting / 128`, the division truncating (the original's sbb idiom).
fn scaled(m: &Machine, v: i32) -> u32 {
    let s = m.r16(m.r32(SETTINGS) + 2) as i16 as i32;
    (v.wrapping_mul(s) / 128) as u32
}

/// 68BA8: channel `ch`'s sound comes from object `obj` (0: none); its
/// position (+7, 12 bytes) copied by the checked memcpy (sound.c 5Fh).
pub fn set_source(m: &mut Machine, obj: u32, ch: u32) {
    m.w32(rec(ch) + 0xFC, obj);
    if obj != 0 {
        memcpy_at(m, rec(ch) + 0x100, obj + 7, 0xC, SOUND_C, 0x5F, 4);
    }
}

/// 68DA6: copy the source's position `src` (12 bytes) to `dst` (sound.c
/// 94h), then the volume and pan of a sound there heard by the camera.
/// Nearer than 19h: the sound-volume setting's 7FFFh / 128, centred.
/// Else the volume falls off to 0 at [1A3F2C] (7FFFh - d * 7FFFh / range,
/// a range of 0 dividing by zero's handler: 7FFFh), at most 7FFFh, then
/// scaled by the setting / 128; the pan is the turn from the camera's
/// facing to the heading of the sound (C808D, 62EF7), folded back past
/// 200h and scaled to 8000h, mirrored with [1962B3], on the side 62EF7
/// reports. 62EF7 writes its side over the local holding the distance;
/// when the headings are equal it writes nothing and the distance (above
/// 0) picks the side.
fn place(m: &mut Machine, dst: u32, src: u32) -> Option<(u32, u32)> {
    memcpy_at(m, dst, src, 0xC, SOUND_C, 0x94, 4);
    let cam = m.r32(CAMERA) + 7;
    let a = across(m.r32(cam), m.r32(cam + 8), m.r32(src), m.r32(src + 8));
    let d = with_height(m.r32(cam + 4).wrapping_sub(m.r32(src + 4)), a) as i32;
    if d < 0x19 {
        return Some((scaled(m, 0x7FFF), 0x8000));
    }
    let range = m.r32(RANGE) as i32;
    let mut vol = if d > range { 0 } else { 0x7FFF - div0(d.wrapping_mul(0x7FFF), range) };
    if vol > 0x7FFF {
        vol = 0x7FFF;
    }
    let to = heading(m, m.r32(cam), m.r32(cam + 8), m.r32(src), m.r32(src + 8))?;
    let facing = m.r16(m.r32(CAMERA) + 3) as i16 as i32 as u32;
    let mut side = d as u32;
    let mut t = turn(facing, to, &mut side) as i32;
    if t > 0x200 {
        t = 0x200 - (t - 0x200);
    }
    t = t.wrapping_shl(15) / 0x200;
    if m.r8(REVERSE) != 0 {
        t = t.wrapping_neg();
    }
    let pan = if (side as i32) > 0 { t.wrapping_add(0x8000) } else { 0x8000i32.wrapping_sub(t) } as u32;
    Some((scaled(m, vol), pan))
}

/// 68C06: the sound effects once a frame (with sound on): each channel's
/// index noted at [1A3F34]; a finished one freed; one coming from an
/// object gets the hearing range (140h for the object at [1A3F1C], else
/// 400h with option bit 0 at [195BEC]+4, else 300h), its position, volume
/// (kept at +F8h) and pan again - channel 3 stopped when it falls silent,
/// the others given the new pan and volume. Then the camera's facing is
/// kept at [1A3F38].
pub fn update(m: &mut Machine, h: &mut impl ScreenHooks) -> Option<()> {
    if m.r8(MUSIC_ON) == 0 {
        return Some(());
    }
    for ch in 0..4 {
        m.w32(CURRENT, ch);
        let hd = handle(m, ch);
        if hd == FREE {
            continue;
        }
        if done_sample(m, h, hd) {
            m.w32(rec(ch) + 0xF0, FREE);
            continue;
        }
        let obj = m.r32(rec(ch) + 0xFC);
        if obj == 0 {
            continue;
        }
        let range = if obj == m.r32(NEAR_OBJECT) {
            0x140
        } else if m.r16(m.r32(OPTIONS) + 4) & 1 != 0 {
            0x400
        } else {
            0x300
        };
        m.w32(RANGE, range);
        let (vol, pan) = place(m, rec(ch) + 0x100, obj + 7)?;
        m.w32(rec(ch) + 0xF8, vol);
        if vol == 0 && ch == 3 {
            stop(m, h, 3);
            continue;
        }
        let digi = m.r32(DIGI);
        let hd = handle(m, ch);
        h.screen(m, 0xA_20BF, &[digi, hd, pan]);
        let digi = m.r32(DIGI);
        let hd = handle(m, ch);
        h.screen(m, 0xA_1ED5, &[digi, hd, pair(vol)]);
    }
    let facing = m.r16(m.r32(CAMERA) + 3) as i16 as i32 as u32;
    m.w32(LAST_FACING, facing);
    Some(())
}

/// A2504 (sosDIGIStartSample) on channel `ch`'s structure; the handle kept.
fn start(m: &mut Machine, h: &mut impl ScreenHooks, ch: u32) {
    let digi = m.r32(DIGI);
    let hd = h.screen(m, 0xA_2504, &[digi, rec(ch)]);
    m.w32(rec(ch) + 0xF0, hd);
}

/// 68F5E: play `sample` (`len` bytes) coming from object `obj` (0: where
/// the channel's last sound was) at priority `pri`; the channel or -1
/// (sound off, no digital driver, nothing free). Priority -1 takes channel
/// 3 when it is free (else -1), priority 7Fh and forced; any other looks
/// for a free channel among 0..2 (a finished one freed and taken), and with
/// none stops the first whose priority is below `pri` - its handle left for
/// the start to overwrite - and takes it; -2 means 7Fh and forced, a forced
/// play going ahead on channel 3 even when nothing was stopped. The
/// structure: cleared (sound.c F6h), then the sample, its length twice,
/// the volume pair, rate 2B11h, pitch 8000h, the pan, loop count -1 when
/// forced else 0, 8 bits, 1 channel; started by A2504.
pub fn play_at(m: &mut Machine, h: &mut impl ScreenHooks, sample: u32, len: u32, obj: u32, pri: u32) -> Option<u32> {
    if m.r8(MUSIC_ON) == 0 || m.r32(DIGI_ID) == 0xFFFF_FFFF {
        return Some(0xFFFF_FFFF);
    }
    let mut pri = pri;
    let mut forced = false;
    let mut ch;
    if pri == 0xFFFF_FFFF {
        pri = 0x7F;
        forced = true;
        ch = 3;
        if handle(m, 3) != FREE {
            return Some(0xFFFF_FFFF);
        }
    } else {
        ch = 0;
        while ch < 3 {
            let hd = handle(m, ch);
            if hd == FREE {
                break;
            }
            if done_sample(m, h, hd) {
                m.w32(rec(ch) + 0xF0, FREE);
                break;
            }
            ch += 1;
        }
        if pri == 0xFFFF_FFFE {
            pri = 0x7F;
            forced = true;
        }
        if ch == 3 {
            ch = 0;
            while ch < 3 {
                if (m.r32(rec(ch) + 0xF4) as i32) < pri as i32 {
                    let digi = m.r32(DIGI);
                    let hd = handle(m, ch);
                    h.screen(m, 0xA_2687, &[digi, hd]);
                    break;
                }
                ch += 1;
            }
        }
        if !forced && ch == 3 {
            return Some(0xFFFF_FFFF);
        }
    }
    m.w32(CURRENT, ch);
    set_source(m, obj, ch);
    let src = m.r32(rec(ch) + 0xFC);
    let from = if src != 0 { src + 7 } else { rec(ch) + 0x100 };
    let (vol, pan) = place(m, rec(ch) + 0x100, from)?;
    let r = rec(ch);
    memset_at(m, r, 0, 0xF0, SOUND_C, 0xF6, 4);
    m.w32(r + 0xF4, pri);
    m.w32(r, sample);
    m.w32(r + 0xC, len);
    m.w32(r + 0x2C, pair(vol));
    m.w32(r + 0x34, 0x2B11);
    m.w32(r + 0x40, 0x8000);
    m.w32(r + 0x44, pan);
    m.w32(r + 0x30, if forced { 0xFFFF_FFFF } else { 0 });
    m.w32(r + 0x10, len);
    m.w32(r + 0x38, 8);
    m.w32(r + 0x3C, 1);
    start(m, h, ch);
    Some(ch)
}

/// The data of DAGGER.SND's sample `id` from objlib.c's cache (85A51, by
/// address), with its size from [195CB4].
fn sample(m: &mut Machine, h: &mut impl ScreenHooks, id: u32) -> (u32, u32) {
    let s = h.screen(m, 0x8_5A51, &[id]);
    (s, m.r32(crate::samples::SIZE))
}

/// 69938: DAGGER.SND's sound `id` played from object `obj` at priority
/// `pri` (68F5E), with sound on; else -1.
pub fn play_sound(m: &mut Machine, h: &mut impl ScreenHooks, id: u32, obj: u32, pri: u32) -> Option<u32> {
    if m.r8(MUSIC_ON) == 0 {
        return Some(0xFFFF_FFFF);
    }
    let (s, len) = sample(m, h, id);
    play_at(m, h, s, len, obj, pri)
}

/// 6998C: sound `id` played as it is (694B8), with sound on; else -1.
pub fn play_sound_plain(m: &mut Machine, h: &mut impl ScreenHooks, id: u32) -> u32 {
    if m.r8(MUSIC_ON) == 0 {
        return 0xFFFF_FFFF;
    }
    let (s, len) = sample(m, h, id);
    play_plain(m, h, s, len, false)
}

/// The stand-in for 699D8's stack local: an object whose first byte is 0
/// and whose position (+7) is the point given.
const POINT: u32 = crate::disk::SCRATCH + 0xA000;

/// 699D8: sound `id` played from the point (x, y, z) at priority `pri`:
/// a local object at the point is the source, cleared again from the
/// channel (+FCh) once the play has a channel.
pub fn play_sound_at(m: &mut Machine, h: &mut impl ScreenHooks, id: u32, x: u32, y: u32, z: u32, pri: u32) -> Option<u32> {
    if m.r8(MUSIC_ON) == 0 {
        return Some(0xFFFF_FFFF);
    }
    m.w8(POINT, 0);
    m.w32(POINT + 7, x);
    m.w32(POINT + 0xB, y);
    m.w32(POINT + 0xF, z);
    let (s, len) = sample(m, h, id);
    let ch = play_at(m, h, s, len, POINT, pri)?;
    if ch as i32 > -1 {
        m.w32(rec(ch) + 0xFC, 0);
    }
    Some(ch)
}

/// 69A62 (priority -1: channel 3, looping) and 69AB8 (-2: forced): sound
/// `id` from object `obj`, with sound on; else -1.
pub fn play_sound_kept(m: &mut Machine, h: &mut impl ScreenHooks, id: u32, obj: u32, looping: bool) -> Option<u32> {
    if m.r8(MUSIC_ON) == 0 {
        return Some(0xFFFF_FFFF);
    }
    let (s, len) = sample(m, h, id);
    play_at(m, h, s, len, obj, if looping { 0xFFFF_FFFF } else { 0xFFFF_FFFE })
}

/// 69281 (`ui` set: priority 7Fh, rate 2B67h, loop count -1) and 694B8
/// (priority 5Ah, rate 2B11h, the second length +10h left 0): play
/// `sample` (`len` bytes) as it is - full
/// volume, centred, no object. A channel among 0..2 that is free or
/// finished (a finished one is not marked free), else the first whose
/// priority is below this one's, stopped; the channel or -1.
pub fn play_plain(m: &mut Machine, h: &mut impl ScreenHooks, sample: u32, len: u32, ui: bool) -> u32 {
    if m.r8(MUSIC_ON) == 0 || m.r32(DIGI_ID) == 0xFFFF_FFFF {
        return 0xFFFF_FFFF;
    }
    let pri: i32 = if ui { 0x7F } else { 0x5A };
    let mut ch = 0;
    while ch < 3 {
        let hd = handle(m, ch);
        if hd == FREE || done_sample(m, h, hd) {
            break;
        }
        ch += 1;
    }
    if ch == 3 {
        ch = 0;
        while ch < 3 {
            if (m.r32(rec(ch) + 0xF4) as i32) < pri {
                let digi = m.r32(DIGI);
                let hd = handle(m, ch);
                h.screen(m, 0xA_2687, &[digi, hd]);
                break;
            }
            ch += 1;
        }
    }
    if ch == 3 {
        return 0xFFFF_FFFF;
    }
    let r = rec(ch);
    memset_at(m, r, 0, 0xF0, SOUND_C, if ui { 0x123 } else { 0x150 }, 4);
    m.w32(r + 0xF4, pri as u32);
    m.w32(r, sample);
    m.w32(r + 0xC, len);
    m.w32(r + 0x2C, 0x7FFF_7FFF);
    m.w32(r + 0x34, if ui { 0x2B67 } else { 0x2B11 });
    m.w32(r + 0x40, 0x8000);
    m.w32(r + 0x44, 0x8000);
    if ui {
        m.w32(r + 0x30, 0xFFFF_FFFF);
        m.w32(r + 0x10, len);
    }
    m.w32(r + 0x38, 8);
    m.w32(r + 0x3C, 1);
    m.w32(r + 0xFC, 0);
    start(m, h, ch);
    ch
}

/// 696A3: stop channel `ch` if it plays.
pub fn stop(m: &mut Machine, h: &mut impl ScreenHooks, ch: u32) {
    let hd = handle(m, ch);
    if hd != FREE {
        let digi = m.r32(DIGI);
        h.screen(m, 0xA_2687, &[digi, hd]);
        m.w32(rec(ch) + 0xF0, FREE);
    }
}

/// 696F9: has channel `ch` finished (1 when free; else A2460's answer,
/// sign-extended from 16 bits)?
pub fn finished(m: &mut Machine, h: &mut impl ScreenHooks, ch: u32) -> u32 {
    let hd = handle(m, ch);
    if hd == FREE {
        return 1;
    }
    let digi = m.r32(DIGI);
    h.screen(m, 0xA_2460, &[digi, hd]) as u16 as i16 as i32 as u32
}

/// 697E3: stop the song (with sound on and a song loaded): stop and
/// unload it (A2857, A0517), unlock its buffer (A277F, 9957D), free it
/// (sound.c 189h) and mark it freed (97979797h), and the MIDI channel
/// pointer [18DC34] cleared.
pub fn stop_music(m: &mut Machine, h: &mut impl ScreenHooks) {
    if m.r8(MUSIC_ON) == 0 || m.r32(SONG_PTR) == 0 {
        return;
    }
    let hd = m.r32(HANDLE);
    h.screen(m, 0xA_2857, &[hd]);
    let hd = m.r32(HANDLE);
    h.screen(m, 0xA_0517, &[hd]);
    let ch = m.r32(CHANNEL);
    let v = h.screen(m, 0xA_277F, &[ch]);
    let ch = m.r32(CHANNEL);
    h.screen(m, 0x9_957D, &[ch, v]);
    let p = m.r32(SONG_PTR);
    if p != 0 && p != 0x9797_9797 {
        h.screen(m, 0xA_0024, &[p, SOUND_C, 0x189]);
        m.w32(SONG_PTR, 0x9797_9797);
    }
    m.w32(CHANNEL, 0);
}

/// 6987B: the music volume [186DEC] again (A1D3C), with sound and a MIDI
/// driver.
pub fn music_volume_again(m: &mut Machine, h: &mut impl ScreenHooks) {
    if m.r8(MUSIC_ON) != 0 && m.r32(MIDI_ID) != 0xFFFF_FFFF {
        let v = m.r32(MUSIC_VOLUME);
        h.screen(m, 0xA_1D3C, &[v]);
    }
}

/// 698AF: set the music volume (A1D3C) and keep it at [186DEC].
pub fn set_music_volume(m: &mut Machine, h: &mut impl ScreenHooks, v: u32) {
    if m.r8(MUSIC_ON) != 0 && m.r32(MIDI_ID) != 0xFFFF_FFFF {
        h.screen(m, 0xA_1D3C, &[v]);
        m.w32(MUSIC_VOLUME, v);
    }
}

/// 698EC: start the song again when it has finished (A2941's 16-bit
/// answer, then A27A0), with sound, a song and a MIDI driver.
pub fn replay_music(m: &mut Machine, h: &mut impl ScreenHooks) {
    if m.r8(MUSIC_ON) == 0 || m.r32(SONG_PTR) == 0 || m.r32(MIDI_ID) == 0xFFFF_FFFF {
        return;
    }
    let hd = m.r32(HANDLE);
    if h.screen(m, 0xA_2941, &[hd]) & 0xFFFF != 0 {
        let hd = m.r32(HANDLE);
        h.screen(m, 0xA_27A0, &[hd]);
    }
}
