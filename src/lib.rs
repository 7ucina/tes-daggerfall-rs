//! A routine-by-routine Rust port of The Elder Scrolls II: Daggerfall
//! (FALL.EXE 1.07.213), checked against the original running under an
//! emulator.

pub mod boot;
mod boot_table;
pub mod character;
pub mod combat;
pub mod damage;
pub mod exe;
pub mod heap;
pub mod machine;
pub mod random;
pub mod spell;
