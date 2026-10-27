//! XnGine's waits on the VGA status port 3DAh (CD308, CD31A): the
//! inventory window's frame and the text field's end call the pair to
//! sit out a vertical retrace. Each reads the port until its retrace bit
//! (3) is as it wants and changes nothing else: AX and DX are pushed and
//! popped back. The port reads go to `status`, a stand-in for the
//! hardware (the Engine's answers at once, tests/vgawait.rs feeds the
//! original's reads); each returns how many it took.

/// Bit 3 of 3DAh: the vertical retrace.
const RETRACE: u8 = 8;

/// CD308: read 3DAh until the retrace bit is set (a retrace has begun).
pub fn wait_retrace(status: &mut impl FnMut() -> u8) -> u32 {
    let mut reads = 1;
    while status() & RETRACE == 0 {
        reads += 1;
    }
    reads
}

/// CD31A: read 3DAh until the retrace bit is clear (the retrace is over).
pub fn wait_display(status: &mut impl FnMut() -> u8) -> u32 {
    let mut reads = 1;
    while status() & RETRACE != 0 {
        reads += 1;
    }
    reads
}
