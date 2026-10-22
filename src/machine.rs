//! The original's flat address space: the image's objects at their bases,
//! so data addresses in the port are the original's addresses.

use crate::dos::{Dos, root_for};
use crate::exe::Image;

/// Everything below is addressable: image, stack, and the DPMI arena at
/// 1000000h the heap grows into (as in harness/emu.py and dos.py).
pub const MEM_TOP: u32 = 0x200_0000;

pub struct Machine {
    pub mem: Vec<u8>,
    /// Next free byte of the modelled extender's DPMI arena (0 = none yet).
    pub dpmi_top: u32,
    pub dos: Dos,
}

impl Machine {
    pub fn new(image: &Image) -> Machine {
        let mut mem = vec![0u8; MEM_TOP as usize];
        for o in &image.objects {
            mem[o.base as usize..o.base as usize + o.data.len()].copy_from_slice(&o.data);
        }
        let root = image.path.as_deref().and_then(root_for);
        Machine { mem, dpmi_top: 0, dos: Dos::new(root) }
    }

    pub fn r8(&self, a: u32) -> u8 {
        self.mem[a as usize]
    }

    pub fn r16(&self, a: u32) -> u16 {
        u16::from_le_bytes(self.mem[a as usize..a as usize + 2].try_into().unwrap())
    }

    pub fn r32(&self, a: u32) -> u32 {
        u32::from_le_bytes(self.mem[a as usize..a as usize + 4].try_into().unwrap())
    }

    pub fn w8(&mut self, a: u32, v: u8) {
        self.mem[a as usize] = v;
    }

    pub fn w16(&mut self, a: u32, v: u16) {
        self.mem[a as usize..a as usize + 2].copy_from_slice(&v.to_le_bytes());
    }

    pub fn w32(&mut self, a: u32, v: u32) {
        self.mem[a as usize..a as usize + 4].copy_from_slice(&v.to_le_bytes());
    }
}
