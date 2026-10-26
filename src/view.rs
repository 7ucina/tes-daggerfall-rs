//! The Engine's 3D view: the routines the frame's view (10B11, frame.rs)
//! and the area loaders reach by address that are ported, routed to their
//! ports so the Engine draws the world as the original does.
//!
//! XnGine's picture path (picture.rs, texture.rs): 135D00 (a record,
//! loaded from TEXTURE.nnn if need be), 135DE4 (its header), 135E39 (drop
//! every picture), 135E90 (clear the use counts); disk.c's path resolver
//! 6D13E XnGine's loaders call through [1A4A04].

use crate::machine::Machine;
use crate::picture::{self, PictureHooks};
use crate::texture::{self, TexHooks};

/// What the view's ports reach outside themselves.
pub trait ViewHooks: PictureHooks + TexHooks {}

impl<T: PictureHooks + TexHooks> ViewHooks for T {}

/// `addr` called with `args` (EAX, EDX, EBX, ECX, then the stack), when it
/// is one this module routes: Some(EAX). None: not routed here. A port that
/// stops (the game ended, a fault) answers 0; the machine holds why.
pub fn route(m: &mut Machine, h: &mut impl ViewHooks, addr: u32, args: &[u32]) -> Option<u32> {
    let a = |i: usize| args.get(i).copied().unwrap_or(0);
    Some(match addr {
        0x13_5D00 => picture::fetch(m, h, a(0), a(1), a(2)).unwrap_or(0),
        0x13_5DE4 => picture::header(m, h, a(0), a(1), a(2)).unwrap_or(0),
        0x6_D13E => crate::disk::path(m, a(0)).unwrap_or(0),
        0x13_5E39 => {
            texture::reset(m, h);
            0
        }
        0x13_5E90 => {
            texture::clear_uses(m);
            0
        }
        _ => return None,
    })
}
