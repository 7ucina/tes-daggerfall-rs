# Hardware stubs and the remaining library routines (2026-10-27)

STATUS.md rounds 7 (decide the hardware stubs, route the shut-down's
by-address calls) and 8 (the remaining library routines). Branch
worktree-agent-aef2079a7249dcda6.

## Round 7: hardware stubs

Every routine below talks to hardware or the DOS extender (interrupt
vectors, the PIT, the PIC, DPMI, BIOS, the joystick port, the drivers'
cards). The Engine's front end owns those jobs (input, timing, video,
audio), so the port keeps them as by-address calls that the generators
stub on the original's side too. Each one now has a `stubbed` line in
tools/coverage_notes.tsv that names its port call site and the test
that drives the call site with it stubbed (`coverage.py --classes`
validates them):

| address | what it does | port call site | test |
|---|---|---|---|
| 12B47E | int 33h 0Bh mouse motion (the Engine's apply_input writes the motion) | walk::arrow | walk |
| 13A52, 13AB6, 2B5EF, C7F00 | timing and time-slice (C7F00: int 2Fh 1680h) | mainloop::iteration | turns |
| 152B00 | joystick probe (port 201h) and an int 1Ch hook | gameinit::init | gameinit |
| 152C40 | joystick calibration | optscreens::calibrate | optscreens |
| CDD81 | present the frame (via 14395C) | frame::show | frame |
| CE88D | shut-down's hardware restore | shutdown::shutdown | shutdown |
| CE8B2 | PIT read | setups::timer_start | setups |
| CE8C4 | copy the real-mode IVT (1 KB from 0) to CDE4F | mainloop::restart | frame |
| 7EF20 | DPMI 0101h: free the DOS block [1A5A54], clear [196281] | shutdown::shutdown | shutdown |
| 7EF86 | DPMI 0300h: real-mode int 33h | turnmisc::mouse_poll | turnmisc |
| 12A230, 149EF8 | free XnGine's buffers | shutdown::shutdown / quit_all | shutdown |
| 142764, 152BA8 | put back the int 9 / 1Ch vectors | shutdown::xn_done / shutdown | shutdown |
| 143700 | close the video, int 10h | shutdown::xn_done | shutdown |
| C0580 | put back int 24h and unlock its handler (9957D) | shutdown::xn_done | shutdown |
| 9E8FF, 9E9C2, 9E95B, 9EC0A | start and shut down SOS's two driver systems | soundinit::init / shutdown | soundinit |
| 9F4DE, 9F9A7, 9F253, 9FEE5 | load and unload the drivers; hand a bank to the MIDI driver | soundinit::init / shutdown | soundinit |
| A3C53, A3C99, A3DAC, A3D54, A3D80 | PIT, timer vector, PIC mask | soundinit::timer_init / timer_uninit | soundinit |
| A1ED5, A20BF | a digital voice's volume and pan, to the driver (the front end's Voice takes them) | sound::update | sfxcache |
| A277F | a buffer's size for a DPMI lock | sound::play_music | audiosfx |

Already settled before this round: A0040 (the checked memset) is
ported as cstring.rs. Only its clears of the VGA page (A0000h, which is
game code in this flat layout) stay defaulted on both sides. 9DB11
(exit) already had its note.

The shut-down's ported calls are now routed in `enginestart::route`
instead of defaulted:

- 86314: `enter::leave_region`
- 68B1B: `soundinit::stop` (a no-op with sound off)
- 9DA1C: `config::note_at`
- 9DAEE: `stdio::printf`, with its arguments laid at `printf::SCRATCH_VA`

`engine_routes::startup_routines_run` checks each of them (86314 clears
`map::LOCATION_COUNT`, and 9DAEE prints "%d.\n" 1234 for 6) and asserts
that none is in `defaulted()`.

## Round 8: the remaining library routines

### Ported: the C runtime's heap walk and checks

- A2A84 `_heapwalk`
- A2A76 `_nheapwalk`
- A2A2B `_heapchk`
- A29BA (the memory checker's block check)

All of these are in heap.rs (`heap_walk`, `nheap_walk`, `heap_chk`,
`block_chk`). The two checks are ported for the checker-off case,
[188ACB] = 0, which is how the shipped game runs. With the checker on
they return None, so the call falls back by address.

They fix a latent Engine bug. turnmisc's `heap_check` (6A54B, reached
when [187CAD] is set) loops on A2A76 until it gets a nonzero answer.
The Engine's default answer was 0, so the loop spun 1M times to the
bound. 6A54B now passes its entry (cleared first, as the original's
stack local is) at `turnmisc::WALK_ENTRY`, and the Engine routes the
three calls (`enginestart::route`).

Tests:

- harness/gen_heapwalk.py and tests/heapwalk.rs, 600 cases. Each case
  builds a heap through B8191/B828B as gen_heap does, sometimes breaks
  one block's length (a bad node: 0, 1 or a negative length), then walks
  it from 0, from a block, or from a heap's own header. Every step's entry is compared, plus the
  answers (434 walks end at 4, 104 at 3 for a bad node, 62 at 1 for an
  empty heap), both checks, the runtime variables and the arena.
- `engine_routes::heap_walk_runs` runs 6A54B with the check on: the walk
  ends with no bound stop and the entry is cleared. A walk from the
  first block finds a block, and none of the three is defaulted.
- turnmisc's vectors are unchanged. Its test leaves A2A76's argument out
  of the call log because the generator records no registers for it.

Mutation check (tools/mutate.py):

- heap.rs: all 21 mutants caught. Three of them first survived the
  sweep, so the generator gained two things:
  - starts at a heap's own header, which catch `h <= p` → `h < p` and
    `p < next` → `p <= next`;
  - a digest of the runtime variables between the two checks, which
    catches `_heapchk`'s operation code 2 → 3.
- One survivor is equivalent and was dropped. When the walk looks for
  the heap that owns a block, it starts at [18D75C], and the port does
  the same (A2AA1 `mov edx, [18D75C]`). The only caller, A2A76, passes
  that same value as the heap argument, so the mutant `h = heap` behaves
  identically.
- enginestart.rs routes: 9 of the 10 mutants are caught, including
  every heap route, 9DA1C's argument order (the test now checks
  MC_FILE/MC_LINE/MC_OP) and 9DAEE's argument layout.
- The one survivor is 68B1B routed to `{}`. With sound off, as the
  Engine tests' game has it, `soundinit::stop` returns at once, so
  emptying the route changes nothing the test can see. The sound-on
  path is covered by tests/soundinit. fin2-c: caught with sound on by
  `engine_routes::fin2c_the_sound_shut_down_runs_with_sound_on` (the
  melodic and drum banks freed).
- turnmisc.rs: dropping the entry clear in 6A54B is caught by a stale
  entry in `heap_walk_runs`.

### Not ported, documented

- **scanf's %e/%f/%g/%[/%c conversions.** No call in the game reaches
  them. The only scanf calls are sscanf A16F8 from 44DC0 with "%d" and
  the fscanf wrapper A31A6 from 82811 with "%s %s".
- **A545A, A55A2.** These are only for SOS device type A005h, which the
  game's OPL setup never configures, and no generator stubs them.
- **B1437.** This handles the FEh song-jump marker, which no song uses.
- **The memory checker with the checker on.** That path never runs in
  the shipped game.
- **197 library routines classed none-reached.** The static call graph
  reaches them, but no traced play reaches them: the C runtime's unused
  paths, the printf/scanf variants above, and SOS's unused device types.
  They remain candidates for later porting only if a trace reaches them.

## Coverage (`tools/coverage.py --classes`)

| | tested | ported | modelled | stubbed | hooked | none-reached |
|---|---|---|---|---|---|---|
| lib, before | 182 / 31,026 B | 30 | 26 | 1 / 24 B | 46 / 7,240 B | 198 / 22,146 B |
| lib, after | 186 / 31,385 B | 30 | 26 | 17 / 3,703 B | 27 / 3,359 B | 197 / 21,989 B |

Game (below C0000h): stubbed went from 6 routines to 22 (6,070 B). XnGine
has 12 stubbed. Library hooked went from 46 to 27: every SOS hardware
call now has a decision recorded, and the heap routines are tested.
