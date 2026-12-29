//! The automap (automap.c): the screen 26904 the automap key opens, its
//! frame 26D8D, the dungeon's and the building's 3D map (27035, with the
//! objects through 83EDF), the buttons (the table at 17A02C: the step
//! bob 277FC, the pans 271D8/27267/272F6/27385, the turns 26F82/26FB6,
//! the slices 27414/27449, the exit 26FEA, a click on the map 2747E, a
//! note 26E87), the notes (27641, 276B8, 27717), the grid of blocks
//! 28A6E and the view's first set-up 27781.
//!
//! Outdoors ([1789FA] 1) only a town has a map, 27A10 (with its pans and
//! click 2814E, 28547), reached by address. XnGine's pieces go through
//! view.rs's routes (the view set-up, the frame 12A870, the light
//! 136AD8, the queues); the rest by address through `AutomapHooks`.

use crate::cstring::{memcpy_at, memmove_at, memset_at, strcpy_at, strlen};
use crate::machine::Machine;
use crate::object;
use crate::view::{self, ViewHooks};

/// What the automap reaches outside the port: XnGine's view (the routes
/// of view.rs, with their own hooks) and the routines by address.
pub trait AutomapHooks {
    type View: ViewHooks;
    fn view(&mut self) -> &mut Self::View;
    /// The routine at `addr`, with EAX, EDX, EBX, ECX, then the stack.
    /// CDD81(1) shows a frame (the front end answers the next frame's
    /// input there); 12B136 reads the mouse.
    fn call(&mut self, m: &mut Machine, addr: u32, args: &[u32]) -> u32;
    /// The keyboard interrupt letting go of escape [142309], which the
    /// screen waits on before it closes.
    fn release_key(&mut self, m: &mut Machine);
    /// 2747E's 12h-byte local `buf` before the pick fills it: the stack's
    /// leftovers (the pick leaves it untouched below the view, and the
    /// click reads it anyway).
    fn stale_pick(&mut self, m: &mut Machine, buf: u32);
}

const AREA: u32 = 0x17_89FA;
const CAMERA: u32 = 0x19_5AA4;
const WORLD: u32 = 0x19_5AC4;
const SCREEN: u32 = 0x14_3550;
const MOUSE: u32 = 0x12_AC00;
const MOUSE_X: u32 = 0x12_AC04;
const MOUSE_Y: u32 = 0x12_AC06;
/// The mouse's buttons at the last frame.
const LAST_MOUSE: u32 = 0x19_6279;
const ESCAPE: u32 = 0x14_2309;
const MARKERS: u32 = 0x1A_5C25;
/// The two pictures: the background (a whole screen) and the panel.
const BACKGROUND: u32 = 0x19_0DE4;
const PANEL: u32 = 0x19_0E18;
/// The map's centre (x, y, z) and its view: pitch, heading.
const CENTRE: u32 = 0x19_0BE4;
const PITCH: u32 = 0x19_0BF0;
const HEADING: u32 = 0x19_0BF4;
/// The eye's offset from the centre.
const EYE: u32 = 0x19_0BFC;
/// The step bob's phase (277FC): the panel hidden while set.
const BOB: u32 = 0x19_6DB8;
/// The note being shown, its object, and the note found last (27641).
const NOTE_TEXT: u32 = 0x19_6DAC;
const NOTE_OBJECT: u32 = 0x19_6DB0;
const NOTE_AT: u32 = 0x19_0DE8;
/// The automap object's data (+47h): the notes, 800h bytes.
const NOTES: u32 = 0x19_6DB4;
/// The note's editing buffer.
const EDIT: u32 = 0x19_03A4;
const FREED: u32 = 0x9797_9797;
/// "automap.c", for the checked library calls.
const FILE: u32 = 0x17_07AE;
/// The buttons: x0, y0, x1, y1 (words) and the handler, 0Ch each.
const BUTTONS: u32 = 0x17_A02C;
/// XnGine's camera (C23B8 pitch, C23BC heading, C23C0 roll, C23C4.. the
/// eye) and the view matrix.
const XN_VIEW: u32 = 0xC_23B8;
const MATRIX: u32 = 0x13_6E00;
/// XnGine's light scale.
const LIGHT_SCALE: u32 = 0x13_6911;
/// The frame refused (the textures dropped and loaded again).
const REFUSED: u32 = 0x13_2F58;
const VIEW_FLAGS: u32 = 0x19_40DB;

fn sx16(m: &Machine, a: u32) -> u32 {
    m.r16(a) as i16 as i32 as u32
}

fn s(v: u32) -> i32 {
    v as i32
}

/// An XnGine routine through view.rs's routes, else by address.
fn xn<H: AutomapHooks>(m: &mut Machine, h: &mut H, addr: u32, args: &[u32]) -> u32 {
    match view::route(m, h.view(), addr, args) {
        Some(r) => r,
        None => h.call(m, addr, args),
    }
}

/// 27781: the view's first set-up, once ([17A11D]): the eye 0, -600h
/// (-400h but in a dungeon) above, the pitch 200h, the heading 0, the bob
/// phase set.
pub fn first_view(m: &mut Machine) {
    if m.r8(0x17_A11D) != 0 {
        return;
    }
    m.w8(0x17_A11D, 1);
    m.w32(EYE, 0);
    m.w32(EYE + 4, if m.r8(AREA) == 3 { 0xFFFF_FA00 } else { 0xFFFF_FC00 });
    m.w32(EYE + 8, 0);
    m.w32(PITCH, 0x200);
    m.w32(HEADING, 0);
    m.w8(BOB, 1);
}

/// 271D8/27267/272F6/27385 (button `n`): the centre moved by (dx, dz)
/// turned by the map's heading; outdoors the town map's pan 2814E(n).
fn pan<H: AutomapHooks>(m: &mut Machine, h: &mut H, n: u32, dx: u32, dz: u32) -> u32 {
    if m.r8(AREA) == 1 {
        h.call(m, 0x2_814E, &[n]);
        return 0;
    }
    crate::objpass::heading_matrix(m, 0, m.r32(HEADING), 0, MATRIX);
    let (x, _, z) = crate::poly::transform(m, dx, 0, dz, MATRIX);
    m.w32(CENTRE, m.r32(CENTRE).wrapping_add(x));
    m.w32(CENTRE + 8, m.r32(CENTRE + 8).wrapping_add(z));
    0
}

/// 26F82 / 26FB6: the heading turned by `d` (11 bits).
fn turn(m: &mut Machine, d: u32) -> u32 {
    m.w32(HEADING, m.r32(HEADING).wrapping_add(d) & 0x7FF);
    0
}

/// 27414 / 27449: the slice moved up (to -C00h) or down (to C00h) by 10h.
fn slice(m: &mut Machine, up: bool) -> u32 {
    let y = s(m.r32(CENTRE + 4));
    if up && y > -0xC00 {
        m.w32(CENTRE + 4, (y - 0x10) as u32);
    } else if !up && y < 0xC00 {
        m.w32(CENTRE + 4, (y + 0x10) as u32);
    }
    0
}

/// 26FEA: the exit button: 1 (the screen closes); off the town map the
/// drawers set back (12A254(8)) and [CEA24] 60C00h.
fn exit(m: &mut Machine) -> u32 {
    if m.r8(AREA) != 1 {
        crate::xninit::set_drawers(m, 8);
        m.w32(0xC_EA24, 0x60C00);
    }
    1
}

/// 27641: the note of object `o` (its id's low word) among the notes,
/// each a word id, the text and its NUL: its text, or 0. [190DE8] is
/// left at the last note looked at.
pub fn find_note(m: &mut Machine, o: u32) -> u32 {
    let mut r = m.r32(NOTES);
    loop {
        if m.r8(r.wrapping_add(2)) == 0 {
            return 0;
        }
        m.w32(NOTE_AT, r);
        if m.r16(r) as u32 == m.r32(o.wrapping_add(0x1F)) & 0xFFFF {
            return r.wrapping_add(2);
        }
        r = r.wrapping_add(strlen(m, r.wrapping_add(2))).wrapping_add(3);
    }
}

/// 276B8: the note at [190DE8] taken out (the rest of the 800h moved
/// down over it).
pub fn drop_note(m: &mut Machine) {
    let at = m.r32(NOTE_AT);
    let n = strlen(m, at.wrapping_add(2)).wrapping_add(3);
    let count = m.r32(NOTES).wrapping_add(0x800).wrapping_sub(at).wrapping_sub(n);
    memmove_at(m, at, at.wrapping_add(n), count, FILE, 0x1EE, 4);
}

/// 27717: `text` added after the last note as object `o`'s.
pub fn add_note(m: &mut Machine, o: u32, text: u32) {
    let mut r = m.r32(NOTES);
    while m.r8(r.wrapping_add(2)) != 0 {
        r = r.wrapping_add(strlen(m, r.wrapping_add(2))).wrapping_add(3);
    }
    m.w16(r, m.r16(o.wrapping_add(0x1F)));
    strcpy_at(m, r.wrapping_add(2), text, 4, FILE, 0x1FA);
}

/// 26E87: the note button: with an object picked ([196DB0]), its note
/// (or nothing) into the editing buffer, edited (8C2D7 at 2, BFh, 12Ch
/// wide, 9, 32h long); the old note dropped and the new one added when
/// it isn't empty; the note found again, sound CEh.
fn note<H: AutomapHooks>(m: &mut Machine, h: &mut H) -> u32 {
    if m.r32(NOTE_OBJECT) == 0 {
        return 0;
    }
    if m.r32(NOTE_TEXT) != 0 {
        strcpy_at(m, EDIT, m.r32(NOTE_TEXT), 0xA0, FILE, 0xD5);
    } else {
        memset_at(m, EDIT, 0, 0x50, FILE, 0xD7, 0xA0);
    }
    if m.stopped() {
        return 0;
    }
    h.call(m, 0x8_C2D7, &[EDIT, 2, 0xBF, 0x12C, 9, 0x32]);
    if m.stopped() {
        return 0;
    }
    if m.r32(NOTE_TEXT) != 0 && m.r32(NOTE_AT) != 0 {
        drop_note(m);
    }
    if m.r8(EDIT) != 0 {
        add_note(m, m.r32(NOTE_OBJECT), EDIT);
    }
    let t = find_note(m, m.r32(NOTE_OBJECT));
    m.w32(NOTE_TEXT, t);
    h.call(m, 0x6_9938, &[0xCE, m.r32(CAMERA), 0x64]);
    0
}

/// 2747E: a click on the map: what XnGine drew under the mouse (13F4B);
/// an object there is flagged +16h bit 2 with the right button, else
/// picked with its note; nothing there clears the pick. Outdoors the town
/// map's click 28547.
fn click<H: AutomapHooks>(m: &mut Machine, h: &mut H) -> u32 {
    if m.r8(AREA) == 1 {
        h.call(m, 0x2_8547, &[]);
        return 0;
    }
    let buf = crate::walk::CLICK_BUF;
    h.stale_pick(m, buf);
    h.call(m, 0x1_3F4B, &[sx16(m, MOUSE_X), sx16(m, MOUSE_Y), buf]);
    if m.stopped() {
        return 0;
    }
    if m.r32(buf) & 1 != 0 {
        let o = m.r32(buf + 4);
        if m.r8(MOUSE) & 2 != 0 {
            m.w8(o.wrapping_add(0x16), m.r8(o.wrapping_add(0x16)) | 4);
        } else {
            m.w32(NOTE_OBJECT, o);
            let t = find_note(m, o);
            m.w32(NOTE_TEXT, t);
        }
    } else {
        m.w32(NOTE_OBJECT, 0);
    }
    0
}

/// The button handler at `addr` (from the table) for button `n`.
pub(crate) fn button<H: AutomapHooks>(m: &mut Machine, h: &mut H, addr: u32, n: u32) -> u32 {
    match addr {
        0x2_77FC => {
            crate::setups::bob_phase(m);
            0
        }
        0x2_71D8 => pan(m, h, n, 0, 0xFFFF_FFF0),
        0x2_7267 => pan(m, h, n, 0, 0x10),
        0x2_72F6 => pan(m, h, n, 0x10, 0),
        0x2_7385 => pan(m, h, n, 0xFFFF_FFF0, 0),
        0x2_6F82 => turn(m, 0x10),
        0x2_6FB6 => turn(m, 0xFFFF_FFF0),
        0x2_7414 => slice(m, true),
        0x2_7449 => slice(m, false),
        0x2_6FEA => exit(m),
        0x2_747E => click(m, h),
        0x2_6E87 => note(m, h),
        _ => h.call(m, addr, &[n]),
    }
}

/// 9DEAC: abs.
fn abs(v: u32) -> i32 {
    (v as i32).wrapping_abs()
}

/// A list of models (+0 kind, +2 number, +4 the model; 42h each) within
/// 64h of the slice.
fn slice_models<H: AutomapHooks>(m: &mut Machine, h: &mut H, mut at: u32, n: u32) {
    for _ in 0..n {
        if abs(m.r32(at.wrapping_add(0x28)).wrapping_sub(m.r32(CENTRE + 4))) <= 0x64 {
            let r = view::model_of(m, h.view(), m.r16(at) as u32, m.r8(at.wrapping_add(2)) as u32);
            m.w32(at.wrapping_add(4), r);
            if r != 0 {
                view::queue_model(m, at.wrapping_add(4), 0);
            }
        }
        at = at.wrapping_add(0x42);
    }
}

/// 83EDF: one object onto the map; EAX 1 while [1A949D] is set, else 0.
/// Hidden (+15h bits 200h, 400h), off a building's map ([1789FA] not 2)
/// unless seen (+15h bit 7, or the cheat [195AE8] bit 10h) or kind 22h
/// of +1Bh (& 1Fh) 0Ah, and there only kinds 6 and 20h (the picked one
/// blinking with the BIOS clock's bit 3); then within 2BCh of the slice
/// and 800h across of the centre: kind 22h a marker flat (with
/// [1A5C25]), 2Bh its models in the slice and on as kind 6 (the
/// original's switch falls through), 6 and 20h its model as the view
/// does, 38h its models in the slice.
pub fn object<H: AutomapHooks>(m: &mut Machine, h: &mut H, o: u32) -> u32 {
    if m.r8(0x1A_949D) != 0 {
        return 1;
    }
    let f = m.r16(o.wrapping_add(0x15));
    if f & 0x200 != 0 || f & 0x400 != 0 {
        return 0;
    }
    let kind = m.r8(o);
    if m.r8(AREA) != 2 {
        let marker = kind == 0x22 && (m.r16(o.wrapping_add(0x1B)) & 0x1F).wrapping_sub(2) == 8;
        if !marker {
            if f & 0x80 == 0 && m.r8(0x19_5AE8) & 0x10 == 0 {
                return 0;
            }
            if kind != 6 && kind != 0x20 {
                return 0;
            }
            if m.r32(NOTE_OBJECT) == o && m.r8(0x46C) & 8 == 0 {
                return 0;
            }
        }
    }
    if abs(m.r32(o.wrapping_add(0xB)).wrapping_sub(m.r32(CENTRE + 4))) > 0x2BC {
        return 0;
    }
    let d = crate::attack::across(m.r32(o.wrapping_add(7)), m.r32(o.wrapping_add(0xF)), m.r32(CENTRE), m.r32(CENTRE + 8));
    if s(d) > 0x800 {
        return 0;
    }
    m.w32(o.wrapping_add(0x2F), 0);
    m.w32(0xC_5404, 0);
    match kind {
        0x22 => {
            if m.r8(MARKERS) != 0 {
                let pic = m.r16(o.wrapping_add(0x1B)) as u32;
                if pic != 0 && pic != 0xFFFF {
                    let (x, y, z) = (m.r32(o.wrapping_add(7)), m.r32(o.wrapping_add(0xB)), m.r32(o.wrapping_add(0xF)));
                    let r = view::queue_flat(m, x, y, z, pic, 0xFFFF_FFFF, 4, 0x3F_0100);
                    m.w32(o.wrapping_add(0x2F), r);
                }
            }
        }
        0x2B => {
            let b = o.wrapping_add(0x47);
            slice_models(m, h, m.r32(b.wrapping_add(5)), m.r8(b) as u32);
            // fixes::INDOOR_MAP_MODELS: a building has no model of its own
            if !m.fix(&crate::fixes::INDOOR_MAP_MODELS) {
                model(m, h, o);
            }
        }
        6 | 0x20 => model(m, h, o),
        0x38 => slice_models(m, h, o.wrapping_add(0x47), m.r16(o.wrapping_add(0x1B)) as u32),
        _ => {}
    }
    0
}

/// 83EDF's kinds 6 and 20h (and 2Bh after its list): the model of
/// +1Dh/+1Bh at +47h, placed, headed and queued as 830C7 does.
fn model<H: AutomapHooks>(m: &mut Machine, h: &mut H, o: u32) {
    if m.r16(o.wrapping_add(0x1D)) == 0 {
        return;
    }
    let rec = o.wrapping_add(0x47);
    let r = view::model_of(m, h.view(), m.r16(o.wrapping_add(0x1D)) as u32, m.r16(o.wrapping_add(0x1B)) as u32);
    m.w32(rec, r);
    if r == 0 {
        return;
    }
    m.w32(rec.wrapping_add(0x20), m.r32(o.wrapping_add(7)));
    m.w32(rec.wrapping_add(0x24), m.r32(o.wrapping_add(0xB)));
    m.w32(rec.wrapping_add(0x28), m.r32(o.wrapping_add(0xF)));
    if m.r16(o.wrapping_add(0x1D)) == 0x3E6 {
        if !view::own_model(m, h.view(), o, rec) {
            return;
        }
    } else if m.r8(o.wrapping_add(0x23)) != 0xFF {
        view::heading_plus(m, o.wrapping_add(0x53), sx16(m, o.wrapping_add(0x24)));
    } else {
        if m.r16(o.wrapping_add(0x1D)) == 0x262 && m.r16(o.wrapping_add(0x1B)) == 0x20 {
            m.w32(0xC_5404, 3);
        }
        let b = sx16(m, o.wrapping_add(0x24)).wrapping_add(sx16(m, o.wrapping_add(3)));
        view::heading(m, o.wrapping_add(0x53), sx16(m, o.wrapping_add(1)), b, sx16(m, o.wrapping_add(5)));
    }
    view::queue_model(m, rec, 0);
}

/// 27035: the 3D map: XnGine's eye at the centre plus the eye's offset
/// turned by the heading, pitched [190BF0], headed -[190BF4]; the light
/// scale 1000h for the frame; the view set up (135E90, 12A4F0, 136AB4,
/// 137000, 137725); one light straight down the view (136AD8 of 1Ch,
/// kind 8) with the camera's own light off ([1940DB] bit 0); the objects
/// (83EDF over the world in a dungeon, else the camera's parent's
/// children); the frame (12A870(2)), done again with the textures
/// loaded when refused.
pub fn draw<H: AutomapHooks>(m: &mut Machine, h: &mut H) -> Option<()> {
    let light = m.r32(LIGHT_SCALE);
    crate::objpass::heading_matrix(m, 0, m.r32(HEADING), 0, MATRIX);
    let (x, y, z) = crate::poly::transform(m, m.r32(EYE), m.r32(EYE + 4), m.r32(EYE + 8), MATRIX);
    m.w32(XN_VIEW + 0xC, x.wrapping_add(m.r32(CENTRE)));
    m.w32(XN_VIEW + 0x10, y.wrapping_add(m.r32(CENTRE + 4)));
    m.w32(XN_VIEW + 0x14, z.wrapping_add(m.r32(CENTRE + 8)));
    m.w32(XN_VIEW, m.r32(PITCH));
    m.w32(XN_VIEW + 4, m.r32(HEADING).wrapping_neg() & 0x7FF);
    m.w32(XN_VIEW + 8, 0);
    m.w32(LIGHT_SCALE, 0x1000);
    xn(m, h, 0x13_5E90, &[]);
    xn(m, h, 0x12_A4F0, &[]);
    xn(m, h, 0x13_6AB4, &[]);
    let (a, b, c) = (m.r32(XN_VIEW), m.r32(XN_VIEW + 4), m.r32(XN_VIEW + 8));
    xn(m, h, 0x13_7000, &[a, b, c, MATRIX]);
    xn(m, h, 0x13_7725, &[MATRIX, MATRIX + 0x24]);
    m.w8(VIEW_FLAGS, m.r8(VIEW_FLAGS) | 1);
    let (lx, ly, lz) = crate::poly::transform_t(m, 0, 0, 0xFFFF, MATRIX);
    view::light(m, lx, ly, lz, 0x1C, 0, 8);
    let first = if m.r8(AREA) == 3 {
        m.r32(WORLD)
    } else {
        m.r32(m.r32(m.r32(CAMERA).wrapping_add(0x43)).wrapping_add(0x3F))
    };
    if m.faulted() {
        return None;
    }
    crate::objwalk::walk(m, first, &mut |m, o| {
        object(m, h, o);
        if m.stopped() { None } else { Some(()) }
    })?;
    m.w8(VIEW_FLAGS, m.r8(VIEW_FLAGS) & 0xFE);
    let r = xn(m, h, 0x12_A870, &[2]);
    if m.stopped() {
        return None;
    }
    if r != 0 || m.r8(REFUSED) != 0 {
        m.w8(REFUSED, 0);
        xn(m, h, 0x13_5E39, &[]);
    }
    m.w32(LIGHT_SCALE, light);
    if m.stopped() { None } else { Some(()) }
}

/// 28A6E: the grid of blocks over the map: a 2x2 dot for each of the
/// 32x32 cells holding a block (1940E4), the camera's block F0h, the
/// exit marker's (9A022(world, 8)) 84h, the rest 91h; [12B508] the last
/// colour.
pub fn grid(m: &mut Machine) {
    let cam = m.r32(CAMERA);
    let here = crate::objcode::grid_at(m, m.r32(cam.wrapping_add(7)), m.r32(cam.wrapping_add(0xF)));
    let mut exit = crate::objcode::first(m, m.r32(WORLD), 8);
    if exit != 0 {
        exit = crate::objcode::grid_at(m, m.r32(exit.wrapping_add(7)), m.r32(exit.wrapping_add(0xF)));
    }
    for row in 0..0x20u32 {
        for col in 0..0x20u32 {
            let v = m.r32(0x19_40E4 + (row * 0x20 + col) * 4);
            if v == 0 {
                continue;
            }
            let at = (0x1F - row) * 0x280 + 0xA00 + col * 2 + 8;
            let c = if v == here {
                0xF0
            } else if v == exit {
                0x84
            } else {
                0x91
            };
            m.w8(0x12_B508, c);
            let p = m.r32(SCREEN).wrapping_add(at);
            for d in [0, 1, 0x140, 0x141] {
                m.w8(p.wrapping_add(d), c);
            }
        }
    }
}

/// 26D8D: a frame of the screen: the fog off (14D23C(-1)), the mouse
/// hidden (12B2EB), the background copied to the screen, the panel drawn
/// (144F68) unless the bob's phase hides it, the 3D map (27035); off a
/// building's map the picked note's text (7CA1F at 2, BFh, 91h, 9Ch) and
/// the grid (28A6E); the compass (5DB95(1)), the mouse shown (12B3ED),
/// the buttons kept as last ([196279]), the mouse read (12B136) and its
/// cursor drawn (12B2D3).
pub fn frame<H: AutomapHooks>(m: &mut Machine, h: &mut H) -> Option<()> {
    h.call(m, 0x14_D23C, &[0xFFFF_FFFF]);
    h.call(m, 0x12_B2EB, &[]);
    memcpy_at(m, m.r32(SCREEN), m.r32(BACKGROUND), 0xFA00, FILE, 0xC0, 4);
    if m.stopped() {
        return None;
    }
    let pic = m.r32(PANEL);
    if m.r8(BOB) == 0 {
        let w = |m: &Machine, k: u32| m.r16(pic.wrapping_add(k)) as u32;
        let args = [w(m, 0), w(m, 2), w(m, 4), w(m, 6), pic.wrapping_add(0xC)];
        if m.faulted() {
            return None;
        }
        h.call(m, 0x14_4F68, &args);
    }
    draw(m, h)?;
    if m.r8(AREA) != 2 {
        if m.r32(NOTE_TEXT) != 0 {
            h.call(m, 0x7_CA1F, &[m.r32(NOTE_TEXT), 2, 0xBF, 0x91, 0x9C]);
        }
        grid(m);
    }
    h.call(m, 0x5_DB95, &[1]);
    h.call(m, 0x12_B3ED, &[]);
    m.w8(LAST_MOUSE, m.r8(MOUSE));
    h.call(m, 0x12_B136, &[]);
    h.call(m, 0x12_B2D3, &[sx16(m, MOUSE_X), sx16(m, MOUSE_Y)]);
    if m.stopped() { None } else { Some(()) }
}

/// 26904: the automap. Outdoors, inside a town's area (8661C), the town
/// map 27A10; elsewhere outdoors nothing. Else: the markers shown for
/// the while, the first view (27781), [CEA24] 100000h and the drawers 8
/// (12A254), the seen objects marked (28F56), AMAP00I0/AMAP01I0 loaded,
/// the centre at the camera, the view's window (12A2D0(A0h, 54h, A0h,
/// 55h)), the automap object (27515); in a dungeon with a camera's
/// parent ([195CB8], up to a kind-2Fh or kind-1 object) or in a building
/// (the camera's parent) a kind-6 arrow (model 3E7h) for the player, a
/// child of it. Then frames (26D8D) until escape or a button handler
/// answers nonzero: the arrows pan, a click (on a button with its sound
/// CBh when newly pressed) runs its handler. After escape is let go:
/// the pictures freed, the arrow deleted, the window as the view has it
/// ([[195BF8]] bit 0: 64h, else 4Dh), every object's seen flag cleared
/// (28F8B) and their +16h bit 2 (28DFD), the flags back.
pub fn screen<H: AutomapHooks>(m: &mut Machine, h: &mut H) -> Option<()> {
    let area = m.r8(AREA);
    if area == 1 {
        let cam = m.r32(CAMERA);
        if crate::arrive::in_area(m, m.r32(cam.wrapping_add(7)), m.r32(cam.wrapping_add(0xF))) {
            h.call(m, 0x2_7A10, &[]);
        }
        return if m.stopped() { None } else { Some(()) };
    }
    let markers = m.r8(MARKERS);
    m.w8(MARKERS, 1);
    m.w8(LAST_MOUSE, 0);
    first_view(m);
    m.w32(0xC_EA24, 0x10_0000);
    crate::xninit::set_drawers(m, 8);
    crate::keep::mark_seen(m)?;
    m.w8(0x19_629F, 1);
    let mode = m.r8(0x19_6272);
    m.w8(0x19_6272, 1);
    let bg = h.call(m, 0x6_CB53, &[0x17_0794, 0]);
    m.w32(BACKGROUND, bg);
    let panel = h.call(m, 0x6_CB53, &[0x17_07A1, 0]);
    m.w32(PANEL, panel);
    if m.stopped() {
        return None;
    }
    let cam = m.r32(CAMERA);
    for k in 0..3 {
        m.w32(CENTRE + k * 4, m.r32(cam.wrapping_add(7 + k * 4)));
    }
    m.w16(0x14_294C, 0xC7);
    crate::xninit::set_view(m, 0xA0, 0x54, 0xA0, 0x55);
    crate::keep::automap_object(m)?;
    m.w32(NOTE_AT, 0);
    let mut arrow = 0;
    let area = m.r8(AREA);
    if (m.r32(0x19_5CB8) != 0 && area == 3) || area == 2 {
        let mut p;
        if area == 3 {
            p = m.r32(0x19_5CB8);
            while p != 0 && m.r8(p) != 0x2F && m.r8(p) != 1 {
                p = m.r32(p.wrapping_add(0x43));
            }
        } else {
            p = m.r32(m.r32(CAMERA).wrapping_add(0x43));
        }
        if m.faulted() {
            return None;
        }
        if p != 0 {
            arrow = object::create_child(m, p, 0, 0x3E)?;
            m.w16(arrow + 0x1D, 0x3E7);
            m.w16(arrow + 0x1B, 0);
            let cam = m.r32(CAMERA);
            memcpy_at(m, arrow + 1, cam.wrapping_add(1), 0x12, FILE, 0x82, 4);
            m.w16(arrow + 3, 0x7FFu16.wrapping_sub(m.r16(arrow + 3)));
            let args = [sx16(m, arrow + 1), sx16(m, arrow + 3), sx16(m, arrow + 5), arrow + 0x53];
            xn(m, h, 0xC_7F07, &args);
            m.w8(arrow, 6);
            m.w16(arrow + 0x15, 0x80);
            m.w32(arrow + 0xB, m.r32(arrow + 0xB).wrapping_sub(0x28));
        }
    }
    let mut quit = 0;
    while quit == 0 {
        frame(m, h)?;
        if m.r8(0x14_2353) != 0 {
            pan(m, h, 2, 0x10, 0);
        } else if m.r8(0x14_2355) != 0 {
            pan(m, h, 3, 0xFFFF_FFF0, 0);
        } else if m.r8(0x14_2350) != 0 {
            pan(m, h, 0, 0, 0xFFFF_FFF0);
        } else if m.r8(0x14_2358) != 0 {
            pan(m, h, 1, 0, 0x10);
        }
        if m.stopped() {
            return None;
        }
        if m.r8(ESCAPE) != 0 {
            quit = 1;
        }
        if m.r8(MOUSE) & 3 != 0 {
            for i in 0..0xC {
                let b = BUTTONS + i * 0xC;
                let (x, y) = (m.r16(MOUSE_X) as i16, m.r16(MOUSE_Y) as i16);
                let w = |m: &Machine, k: u32| m.r16(b + k) as i16;
                if !(x > w(m, 0) && x < w(m, 4) && y > w(m, 2) && y < w(m, 6)) {
                    continue;
                }
                if m.r8(MOUSE) & 3 != 0 && m.r8(LAST_MOUSE) & 3 == 0 {
                    h.call(m, 0x6_9938, &[0xCB, m.r32(CAMERA), 0x64]);
                }
                quit = button(m, h, m.r32(b + 8), i);
                if m.stopped() {
                    return None;
                }
            }
        }
        h.call(m, 0x1_3A52, &[]);
        h.call(m, 0xC_DD81, &[1]);
        if m.stopped() {
            return None;
        }
    }
    if m.r8(ESCAPE) != 0 {
        h.release_key(m);
    }
    for (at, line) in [(BACKGROUND, 0xA8), (PANEL, 0xA9)] {
        let p = m.r32(at);
        if p != 0 && p != FREED {
            crate::heap::release(m, p, FILE, line);
            if m.stopped() {
                return None;
            }
            m.w32(at, FREED);
        }
    }
    if arrow != 0 {
        object::delete_one(m, arrow)?;
    }
    if m.r16(m.r32(0x19_5BF8)) & 1 != 0 {
        crate::xninit::set_view(m, 0xA0, 0x64, 0xA0, 0x64);
    } else {
        crate::xninit::set_view(m, 0xA0, 0x4D, 0xA0, 0x4D);
    }
    let world = m.r32(WORLD);
    crate::objwalk::walk(m, world, &mut |m, o| {
        m.w8(o + 0x15, m.r8(o + 0x15) & 0x7F);
        Some(())
    })?;
    unmark_all(m)?;
    m.w8(0x19_6272, mode);
    m.w8(MARKERS, markers);
    m.w8(0x19_629F, 0);
    if m.stopped() { None } else { Some(()) }
}

/// 28DFD / 28DDB: every object of the world (8E3F7's walk, 28DDB the
/// visit) with +16h bit 2 cleared.
fn unmark_all(m: &mut Machine) -> Option<()> {
    let world = m.r32(WORLD);
    crate::objwalk::walk(m, world, &mut |m, o| {
        m.w8(o + 0x16, m.r8(o + 0x16) & 0xFB);
        Some(())
    })
}
