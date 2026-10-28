//! The optional fixes: the original's own bugs, each corrected only when
//! asked (docs/fixes.md). Off - the default everywhere - the port is the
//! original to the byte, bugs included, and every test runs so. A fix is a
//! `Fix` here, listed in `ALL`, and a branch `if m.fix(&fixes::NAME)` at
//! the faulty spot of the routine that has the bug; its test shows the
//! original's behaviour with the fix off and the corrected one with it on.
use crate::machine::Machine;

/// One fix: its bit in `Machine::fixes`, its name (dagger-view --fix),
/// what it corrects (a line) and where the bug is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fix {
    pub bit: u32,
    pub name: &'static str,
    pub summary: &'static str,
    /// The routine(s) in FALL.EXE and the faulty logic.
    pub cause: &'static str,
}

/// Every fix, by bit.
pub const ALL: &[Fix] = &[];

/// The fix named `name` (without regard to case).
pub fn by_name(name: &str) -> Option<&'static Fix> {
    ALL.iter().find(|f| f.name.eq_ignore_ascii_case(name))
}

/// The mask with every fix on.
pub fn all() -> u64 {
    ALL.iter().fold(0, |m, f| m | 1 << f.bit)
}

/// The mask of the fixes named in `list` (comma-separated; "all" for all).
/// Err with the first name not known.
pub fn parse(list: &str) -> Result<u64, String> {
    let mut mask = 0;
    for name in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if name.eq_ignore_ascii_case("all") {
            mask |= all();
            continue;
        }
        let f = by_name(name).ok_or_else(|| format!("no fix named {name}"))?;
        mask |= 1 << f.bit;
    }
    Ok(mask)
}

impl Machine {
    /// Whether fix `f` is on.
    pub fn fix(&self, f: &Fix) -> bool {
        self.fixes & 1 << f.bit != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixes_are_well_formed() {
        for (i, f) in ALL.iter().enumerate() {
            assert!(f.bit < 64, "{}: bit {}", f.name, f.bit);
            assert!(ALL[..i].iter().all(|g| g.bit != f.bit && !g.name.eq_ignore_ascii_case(f.name)), "{} twice", f.name);
            assert!(!f.summary.is_empty() && !f.cause.is_empty(), "{}: undocumented", f.name);
        }
        assert_eq!(parse("").unwrap(), 0);
        assert_eq!(parse("all").unwrap(), all());
        assert!(parse("NoSuchFix").is_err());
    }
}
