# Audio round 4: HMI SOS's sequencer ported, every song exact through the OPL3 driver

Status: **src/sos.rs plays all 24 songs exactly as the original**, both at
the driver boundary (tests/audioseq.rs) and as OPL register writes through
src/opl3drv.rs (tests/audioopl.rs). It is not routed in the Engine yet
(see "Not done").

## What's ported (src/sos.rs)

Over the original's memory, at the original's addresses:

- `channels`: 9EC82's tail (a device's channel records) and 9F3B4 (the
  B0h 7Bh/07h/79h resets per channel but -1).
- `load`: A021C (signature, song slot, the caller's struct at +A6h,
  relocation) with A724F (B23C1's device pick, the track's relocation and
  first delta), A7593 (the active list by +47h) and A7658 (the channel
  groups).
- `start`: A27A0 with 9E2BB (a timer slot; the PIT sped up and the other
  slots' accumulators rescaled).
- `irq`: 9E81D, one timer interrupt (each slot's accumulator steps; the
  tick or the hooks run on a carry).
- `tick`: A07FC (the note-off list, A8661's fade, each track's events).
- `event`: A77EB, every status: notes with their note-off entries,
  aftertouch, controllers (07h volume, 67h/68h masks, 69h lock, 6Ah group
  lock, 6Bh priority, 6Ch notes off, 77h callback), program, pressure,
  bend, sysex, HMI's FEh markers (10h-16h) and FFh 2Fh's end of track.
- The channel lock: AB7B7 (a free record, a stolen one, or the lock
  list), ABBD8, ABC2C and ABE82 (the cache replays), A7416 / A74BB /
  A751F (the lock list).

Hooks (`SosHooks`): the device's driver entry (three bytes and a length),
A5F87 (the song's two allocations), and by address anything else: other
timer callbacks (the BIOS chain 9E8BB), the song's callbacks
(+11Eh/+122h/+126h/+12Ah), A2857 (stop), B1437 (song jumps), A1A2B (a
song's volume, from the fade), A55A2, the PIT (A3C53) and the PIC mask
(A3D54/A3D80).

Kept as the original has them: 67h and 68h both clear bit 0 of a mask (the
shift count is the controller's bit 20h, which wraps to 0); an 80h event
and any meta but 2Fh return 0, so their track stalls; 6Ch doesn't advance;
ABE82 sends a volume under its loop index, not 07h.

Correction to audio-3.md: A7658 writes the group's first track before it
reads it back into +89h, so +89h is always the group's first track.

## Tests

- **tests/audioseq.rs** (24 songs): each song's start state is rebuilt
  from its vector line (tests/sosrun) and MIDI.BSA: device slot 0, the
  device's flag bit 0 the driver load sets, the timer's slots and its bit
  0, the master volume 7Fh. Then `channels`, `load`, `start` and 2000
  `irq`s. Checked: the 45 resets, the handle, the state after the start,
  the four 500-tick message digests, the state after the last tick (with
  the device entry's flags and id), every message's length, and that no
  hook outside the hardware ones is called. All 24 pass.
- **tests/audioopl.rs** `songs_match_every_song`: the same run feeding
  src/opl3drv.rs (init, the resets, MELODIC.BNK and DRUM.BNK), against
  harness/gen_audioopl.py's per-500-tick OPL digests and total OPL write
  count. All 24 songs pass.
- **harness/gen_audioseq.py** gains two fields at the end of each line:
  the state after the last tick, and an fnv of every message's length (the
  driver entry's third stack argument). The earlier fields are unchanged.

## What the songs reach

A probe over the 2000 ticks of every song: note on/off, controllers 00h,
01h, 07h, 0Ah, 40h, 5Bh, 5Dh, 69h (lock), 79h, 7Bh, program, bend, the
FEh 10h, 12h and 14h markers, AB7B7's free-record path and ABC2C. Never
reached: 6Ah, 6Bh, 6Ch, 67h/68h, 77h, sysex events, FEh 11h/13h/15h/16h,
FFh 2Fh, the lock steal and the lock list, ABBD8, ABE82, the fade. Those
are ported from the decompile (checked against the disassembly where it
mattered) but have no vectors.

## Mutation check (src/sos.rs)

95 mutants. The first sweep missed 34. After adding the end state and
the lengths to the vectors, 12 of those are caught. The other 22:

- **Equivalent on the game's data:**
  - only device A009 is ever loaded (B23C1's A000h range, A7658's device
    compare, the note entry's dev<<4);
  - the HMI files already hold 0 at a track's +4Fh;
  - +C6h's -1 is overwritten by the start;
  - the PIT divisor never equals the song's, and 0x1234DDh divides to the
    same steps;
  - an accumulator's bits 17+ are never set (the high word is cleared on
    every carry), so `& 3` and a byte clear behave the same;
  - a free note entry has both +8 and +9 FFh;
  - the FEh 12h/14h byte copy writes a byte equal to the one already
    there.
- **Not reached by these songs** (all now caught by gen_songjump's aimed
  cases; docs/rounds/fin-F.md):
  - equal track priorities (A7593's `<` vs `<=`);
  - a paused song (+20h bit 20h);
  - a status byte of exactly 80h;
  - 67h/68h masks;
  - a slot's song byte of FEh vs FFh at the end;
  - ABC2C replaying a cache that holds values (a track locks before its
    cache is set, so every replay finds FFh).
- **Not observable:** the note table's size goes to the allocator, which
  the test answers from the recorded addresses.
- **Didn't build:** one mutant (the FF00h slot's step), from a list line
  that was cut off.

## Not done

- **The Engine doesn't play music.** sound.rs's 6974E (`play_music`) is
  ported but calls 697E3 (stop and free the old song: A2857, AC0ED, A067D,
  9E61A, A0517), 11870 (load from MIDI.BSA) and A27A0 by address, and
  MUSIC_ON ([1A3F5Dh]) stays 0 because sosez's init 11016 (driver load,
  device and timer set-up) isn't ported. Routing needs those ported, an
  Engine timer drive (`sos::irq` at the PIT rate) and a front end that
  feeds src/opl3drv.rs to an audio device.
- **Paths without vectors:** see "What the songs reach". Covering them
  needs either longer runs (the songs' loops and ends are past 2000
  ticks; the emulator takes about 25 s per song per 2000 ticks) or aimed
  synthetic songs.
- **The low-note debt item** from audio-3 (gen_audiodrv keeps notes >= 12)
  is untouched.
