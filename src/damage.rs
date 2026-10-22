//! damage.c: what a landed blow does besides hit points.
//!
//! Entity records (the "+47h" block the C code indexes from):
//!   8A   byte  career (monster kind, DFU's MonsterCareers numbering)
//!   E2   word  fatigue (64 per point)
//! The infection state lives in the record [195BE0] points at (the player):
//!   40   byte  flags; 10h = infection pending
//!   43   byte  must be < 8 to be infected
//!   6C   word  0 vampirism, 1 werewolf, 2 wereboar
//!   81   byte  1 = already infected
//!   1F3  dword game time the infection takes hold (now + 10E0h)

use crate::machine::Machine;
use crate::random::{rand, range};

pub const PLAYER: u32 = 0x19_5BE0;
pub const GAME_TIME: u32 = 0x19_5BF4;

/// Disease tables the bites pass to 65937.
pub const DISEASE_RAT: u32 = 0x17_A158;
pub const DISEASE_BAT: u32 = 0x17_A148;
pub const DISEASE_ZOMBIE: u32 = 0x17_A14C;
/// Paralysis, the spell effect spiders and scorpions add.
pub const PARALYSIS: u32 = 0x42;

/// Routines outside damage.c that a hit reaches.
pub trait HitHooks {
    /// 65937 (disease.c): catch the disease from `table`.
    fn disease(&mut self, m: &mut Machine, target: u32, table: u32);
    /// 5B772 (runspell.c): is the effect already on the target?
    fn has_effect(&mut self, m: &mut Machine, target: u32, effect: u32) -> u32;
    /// 5AAE4 (runspell.c): attacker puts the effect on the target.
    fn add_effect(&mut self, m: &mut Machine, attacker: u32, target: u32, effect: u32);
    /// 2F369: fatigue ran out; clears the screen and waits 16h ticks.
    fn black_out(&mut self, m: &mut Machine, target: u32);
}

/// 2F288: lycanthropy (kind 0 werewolf, 1 wereboar). Infects the player
/// record whoever was hit, as the original does.
pub fn infect_lycanthropy(m: &mut Machine, kind: u32) {
    let p = m.r32(PLAYER);
    if m.r8(p + 0x81) == 1 || m.r8(p + 0x43) > 7 {
        return;
    }
    let at = m.r32(GAME_TIME).wrapping_add(0x10E0);
    m.w32(p + 0x1F3, at);
    m.w16(p + 0x6C, kind.wrapping_add(1) as u16);
    m.w8(p + 0x40, m.r8(p + 0x40) | 0x10);
}

/// 2F2FA: vampirism; same guards and target as lycanthropy.
pub fn infect_vampirism(m: &mut Machine) {
    let p = m.r32(PLAYER);
    if m.r8(p + 0x81) == 1 || m.r8(p + 0x43) > 7 {
        return;
    }
    let at = m.r32(GAME_TIME).wrapping_add(0x10E0);
    m.w32(p + 0x1F3, at);
    m.w16(p + 0x6C, 0);
    m.w8(p + 0x40, m.r8(p + 0x40) | 0x10);
}

/// 2F02C: the attacker's special on a hit, by career.
pub fn monster_hit(m: &mut Machine, h: &mut impl HitHooks, attacker: u32, target: u32) {
    let roll = |m: &mut Machine, lo| range(m, lo, 100).unwrap();
    match m.r8(attacker + 0x8A) {
        0 => {
            if roll(m, 0) <= 5 {
                h.disease(m, target, DISEASE_RAT);
            }
        }
        3 => {
            if roll(m, 0) <= 2 {
                h.disease(m, target, DISEASE_BAT);
            }
        }
        6 | 20 => {
            if h.has_effect(m, target, PARALYSIS) == 0 {
                h.add_effect(m, attacker, target, PARALYSIS);
            }
        }
        9 => {
            if rand(m) < 400 {
                infect_lycanthropy(m, 0);
            }
        }
        10 => {
            let mut f = m.r16(target + 0xE2) as i32 - (range(m, 10, 30).unwrap() << 6);
            if f < 0 {
                f = 0;
            }
            m.w16(target + 0xE2, f as u16);
            if f == 0 {
                h.black_out(m, target);
            }
        }
        14 => {
            if rand(m) < 400 {
                infect_lycanthropy(m, 1);
            }
        }
        19 => {
            if roll(m, 1) <= 5 {
                h.disease(m, target, DISEASE_ZOMBIE);
            }
        }
        28 | 30 => {
            if rand(m) < 400 {
                infect_vampirism(m);
            } else if roll(m, 1) <= 2 {
                h.disease(m, target, DISEASE_RAT);
            }
        }
        _ => {}
    }
}
