//! A routine-by-routine Rust port of The Elder Scrolls II: Daggerfall
//! (FALL.EXE 1.07.213), checked against the original running under an
//! emulator.

pub mod archive;
pub mod boot;
pub mod clib;
mod boot_table;
pub mod character;
pub mod combat;
pub mod damage;
pub mod disk;
pub mod dos;
pub mod exe;
pub mod heap;
pub mod item;
pub mod machine;
pub mod printf;
pub mod random;
