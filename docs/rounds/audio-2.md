# Audio round 2: the OPL3 driver ported, the sequencer mapped

## Done

**HMI's OPL3 MIDI driver** (src/opl3drv.rs): HMIMDRV.386's "HMI MIDI
Driver For OPL3" (ID A009h) - MIDI messages in, OPL3 port writes out.
The driver keeps its state in arrays at fixed offsets of its own image,
and some writes run past one array into the next, so the port works on
the image itself, read from the player's HMIMDRV.386 (driver records:
30h-byte header, image length at +24h, ID at +28h). Banks converted in
place (0CD6h). API: `Opl3Driver::from_file`, `init` (54Ah), `set_bank`
(602h, melodic then drum), `send` (68Bh), output in `writes` as (port
offset 0..3 from 388h, value) - ready for an OPL3 emulator.

Verified:
- gen_audiodrv: the original driver at 30h:68Bh on synthetic messages
  from seeds (1000 random cases + two aim blocks; first 1001 lines
  byte-identical after the aims), tests/audiodrv.rs. Mutations 33
  caught; one equivalent (the controllers' (x << 7) >> 6 vs note-on's
  x << 1: every attenuation byte reachable is <= 3Fh).
- On real traffic: the original's MIDI messages for all 24 songs of
  gen_audioopl (2000 ticks each), traced at the driver entry and fed to
  the port, give the original's OPL streams exactly - 461,000 writes
  (examples/opltrace.rs replays such a trace).
- tests/audioopl.rs: the writes before a song plays (driver init,
  sosez's resets, banks) match every song's first OPL writes.

**The sequencer's target** (gen_audioseq, tests/vectors/audioseq.txt):
per song, digests of the MIDI messages SOS sends the driver, before the
first tick and per 500 ticks (each message with its tick). A sequencer
port is checked against these without the driver; through the driver it
must then reproduce gen_audioopl's OPL digests.

## Not done: HMI's SOS sequencer

Mapped (FALL.EXE, "HMI-MIDISONG061595"):
- **Timer** 9E2BB (register event: rate Hz -> slot, PIT divisor
  1234DCh/fastest rate, step = (rate << 16) / (1234DCh / divisor),
  existing accumulators rescaled when the PIT speeds up), 9E81D (per IRQ:
  each slot's accumulator += step, fires when bit 16 carries, high word
  cleared), IRQ0 handler A3BE1. At 120 Hz a 120 Hz song fires every IRQ.
- **Song** (song header in the HMI file itself, offsets relative to it):
  +21h flags, +D4h rate, +E2h note-list entries (x12h each, allocated at
  +DEh, free = byte +9 FFh), +E4h track count, +E8h track table,
  +ECh active track list, +FCh/+100h pending note-off list, +104h..
  +11Ch fade (A8661), +C8h handle, +CAh/+CEh tick counters.
- **Load** 11870 (MIDI.BSA) -> A021C: header check (A1720), handle slot
  in 18BAA0[32], pointers relocated, per track A724F (device check) and
  A7593 (activate), A7658 (device/channel set-up).
- **Start** A27A0: 9E2BB(song rate, A07F7), flags |= 80h.
- **Tick** A07FC: counters; pending note-offs counted down (+0Ah) and
  sent; A8661 (fade); per active track (link +8Dh): +4Fh ticks++, while
  +53h (delta) runs out: the event at +5Bh (running status +42h) through
  A77EB, then A8842's variable-length delta.
- **Events** A77EB (3.6 KB): 80h through A60E3 (device send); 90h with an
  HMI duration (variable length after the note) queued on the note-off
  list, drum velocity scaled by the channel record's volume; A0h; B0h
  with HMI's own controllers 67h..6Fh (track ownership/priority: 67h/68h
  masks at +67h..+73h, 69h/6Ah/6Bh channel lock/restore through
  A74BB/A751F/AB7B7/ABC2C, 6Ch notes off for the channel), 07h scaled by
  the song volume (+106h) and the master volume (18BB24h) and kept in the
  channel record (+81h: +14h raw, +18h, +1Ch scaled), 77h; C0h, D0h,
  E0h; F0h (A609F); FEh HMI branch/loop markers (track pointer and delta
  reloaded); FFh meta, 2Fh end of track (song stops when none are left).
  Tracks are remapped to device channels (+5Fh device, +7Bh channel).
- **Device send** A60E3 -> A3E28 -> the driver's far entry (68Bh).

Plan: port the above as a struct-based player (song bytes from MIDI.BSA
through archive.rs, timer slots, tracks, the note-off list, channel
records) feeding `Opl3Driver::send`; check message digests against
audioseq.txt first, then OPL digests against audioopl.txt
(tests/audioopl.rs then replays whole songs). Then audio plan steps 2-3
(an OPL3 emulator for output; the sample cache and effect mixing).
