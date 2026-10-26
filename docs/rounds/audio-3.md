# Audio round 3: the SOS sequencer mapped in full, its start state recorded; not ported yet

Status: **the sequencer is not ported.** This round read every routine on
the song path (decompile checked against the disassembly), measured what
state the tick reads, and extended gen_audioseq so a port can rebuild the
start state without dumping memory. The port (src/sos.rs) and
tests/audioseq.rs are the next round's work; everything below is what it
needs.

## What gen_audioseq now records (tests/vectors/audioseq.txt)

Fields 1-4 unchanged (song, init/handle, the 45 reset messages before the
first tick, per-500-tick message digests). Appended:

- `dev=a009 chan=10000ac song=.. size=.. notes=.. table=.. pit=ffff
  slots=i:cb:rate:step:acc:song,...`: the start state, read after the load
  and before the start. That's the device id and its channel-record array
  ([18C03C]), where the song (MIDI.BSA member, `size` bytes) was put,
  A021C's two allocations (the note list [song+DEh], A7658's channel table
  [song+F8h]), the PIT divisor [18B5B8] and the timer's live slots. Every
  song has one slot before the start: 15, callback 9E8BB (the BIOS chain),
  rate FF00h, step 10000h, accumulator FFFFFFFFh.
- an fnv of the state after the start (song bytes, note list, channel
  table, channel records, the timer arrays 18B5B4..18B740), so the port's
  load + start can be checked before any tick.
- `AUDIOSEQ_DUMP=SONG` prints a song's messages (local debugging).

## What the tick reads (measured: a memory hook over 300 ticks of D1FM)

Outside the song, its note list and channel table, the sequencer touches
only: the song table 18BAA0 (and [18B6FC], the song the timer slot names),
the device table 18C038 + dev*13Eh (+0 id, +4 channel records, +8 the
driver's far entry), the channel records (count byte + n * 24h), the lock
list [18BA9C], the master volume [18BB24], and the timer arrays (18B5B8 PIT
divisor, 18B5BC callbacks, 18B5FC rates, 18B63C steps, 18B67C
accumulators, 18B6BC songs). The rest of init (driver load, DPMI) never
reaches the tick. A port can start from: Machine::boot (DGROUP's static
tables), the device entry planted from the line, the channel records
built by a port of 9EC82's tail (below), the song read from MIDI.BSA at
`song`, and its own A021C/A27A0. A7658's table memory is zero before the
load in every recorded run.

## The routines

- **Channel records** (9EC82 from 9F104): count = [163D48 + id*4]. Record i
  (24h bytes from base+1):
  - +0 flags: 8400h when the channel is -1, else 0
  - +4: 0
  - +8 channel = [id*40h - F428Ch + i*4] (DGROUP)
  - +0Ch: -1
  - +10h: 9
  - +14h: 7Fh
  - +18h: 7Fh
  - +1Ch: 0
  - +20h: 0

  Then 9F3B4 sends B0|ch 7B 0, B0|ch 07 0, B0|ch 79 0 through A609F, per
  channel != -1. Those are the 45 "before" messages (channel 9 is -1).
- **Master volume** A1D3C: [18BB24] = v, then A1A2B per loaded song.
- **Load** A021C:
  - A1720 compares the song's signature with "HMI-MIDISONG061595", and the
    song takes the first free slot of 18BAA0[32].
  - The caller's 20h-byte struct is copied to song+A6h; +11Eh = struct[1]
    (0 from sosez), +C8h = handle, +C6h = -1, +106h = 7Fh, +104h = 0.
  - The offsets at +22h/+F4h/+D6h/+DAh/+E8h are relocated unless +21h has
    bit 40h.
  - Per track: relocate. A724F's B23C1 picks the device from the track's
    list at +99h (A000h matches ids A000..A001/A008, A002h matches
    A002/A009); device A005 also runs A55A2. A7593 inserts the track into
    the active list by +47h priority.
  - The note list = alloc(+E2h * 12h), filled with FFh.
  - A7658 groups tracks by (device, +79h channel). The table is a byte
    count, then per group a byte n and n dwords. Each track's +85h = its
    group and [+F4h + prio*4] = the group.
  - **Kept bug:** each track's +89h = the group's first dword, **read
    before it is written**, so the first member gets the allocator's
    leftover (0 in every recorded run).
- **Start** A27A0 calls 9E2BB(rate +D4h, callback A07F7):
  - takes a free slot; the divisor is 1234DCh/rate;
  - the PIT is reprogrammed (9E7E2: [18B5B8] = divisor) when the divisor is
    below the current one, and the accumulators are rescaled by
    (old<<16)/new;
  - steps are (rate<<16)/(1234DCh/[18B5B8]); FF00h slots are
    123333h/(1234DCh/[18B5B8]) (10000h while the PIT is FFFFh).
- **IRQ** 9E81D, per slot: accumulator += step. When bit 16 carries, the
  high word is cleared, [18B6FC] = the slot's song (unless FFh), and the
  callback runs.
- **Tick** A07FC (via A07F7), song = 18BAA0[[18B6FC]]. Runs only if +20h
  bit 20h is clear and bit 8000h is set:
  - +CAh/+CEh +1.
  - The note-off list (+FCh head, +100h tail; 12h-byte entries: song,
    track, +8 dev<<4|ch, +9 note, +0Ah ticks, +0Eh next) is counted down.
    An expired entry is sent through A77EB(80h) and unlinked (+8/+9 = FFh).
  - A8661 (fade).
  - Per active track (+8Dh link): +4Fh +1, then repeat while the song still
    plays and the delta (+53h) was 0 before its decrement:
    - running status comes from +42h;
    - A77EB(song, track, status, d1, d2, d3, has-status) runs the event;
    - a nonzero return reads the next variable-length delta (A8842) and
      advances +5Bh.
- **Events** A77EB, by status high nibble. A muted track (+20h bit 10h)
  sends nothing but still updates the controller cache at +7Dh, indexed
  through the song's map at +26h+controller.
  - **80h:** sends 90h|ch note 0 (len 3) and **returns 0**, leaving the
    track's pointer and delta, so the track stalls.
  - **90h:** pointer += has+2; the duration (var-len) is read and skipped.
    Unless muted: the first free note entry (+9 == FFh; an unbounded scan)
    is appended to the note-off list, channel 9's velocity is scaled by
    [+81h]+1Ch / 7Fh (0 when the song's +20h has bit 1), and 90h|ch is
    sent.
  - **A0h, C0h, D0h, E0h:** send, cache, advance. C0h is len 2, cache +8Eh;
    D0h is len 2, cache +91h; E0h caches d2 at +8Fh.
  - **B0h:**
    - **07h volume** = ((sx16(+106h)*v)/7Fh * [18BB24])/7Fh * rec+18h /7Fh,
      all u32 wrapping (rec = [+81h]; +14h raw, +1Ch scaled). Not sent when
      rec+8 == 9.
    - **67h/68h:** when d2 == 73h, all four masks (+67h..+73h) are set to
      FFh (67h) or 0 (68h). Otherwise **both clear bit 0** of mask[d2>>5].
      Kept bug: the shift count is d2 & 20h, so it's always 0, and 67h
      clears instead of setting.
    - **69h:** d2 == 0 runs ABBD8 when not muted, else AB7B7.
    - **6Ah:** the group lock, bit 4 on the record or on the group's first
      track (+89h)+21h, with A74BB/A751F + AB7B7.
    - **6Bh:** priority (+77h) and rec+10h; relocks on a change.
    - **6Ch:** notes off for the channel from the note-off list. It
      **returns 1 without advancing**.
    - **77h:** callback +12Ah.
    - **Others:** send + cache.
  - **F0h:** sysex; the length dword is at the pointer; A609F; advance
    len+has+4.
  - **FEh** (HMI markers, by d1):
    - 10h: skip.
    - 11h/13h: branch/loop. A counter byte, callbacks +122h/+126h, a jump
      relative to the track, 6Ch on the channel, ABE82 replays the
      controller cache, +4Fh reloaded, the delta re-read, return 0.
    - 12h/14h.
    - 15h/16h: song-level jumps through B1437 (B1521).
  - **FFh:**
    - 2Fh, end of track: unlinked from the active list, +E6h -1. With none
      left, A2857 stops the song (9E61A, AC0ED, A067D) and callback +11Eh
      runs.
    - Any other meta **returns 0**, stalling the track.
- **Channel lock:**
  - AB7B7: a free record is taken, its tracks marked, and ABC2C replays the
    cache. With none free, the lowest-priority record is stolen: 6Ch goes
    to its tracks and they're queued on the lock list (A7416). The drum
    channel 9 maps straight to record 9.
  - ABBD8 releases; A74BB/A751F manage the lock list.
  - ABC2C/ABE82 are the cache replays: 07h rescaled, 68h → program, 69h →
    bend, 6Ah → aftertouch, 6Bh → pressure. ABC2C reads the cache through
    GS, base 0 here.
- **Device send** A60E3: the three bytes go on the stack (status, d1, d2;
  always three, with d2 whatever was passed for a 2-byte message), then a
  far call to [18C040 + dev*13Eh], which is the driver's 30h:68Bh, with the
  length.

## Plan for the port (next round)

- **src/sos.rs over Machine memory at these addresses.** The code depends
  on the exact layouts: the note-list scan, the group tables and the
  caches.
- **A hooks trait** for:
  - the send (to src/opl3drv.rs or a recorder);
  - the allocator (A5F87: the line's addresses);
  - the unported tails (A55A2, B1437, A2857's stop, and the callbacks,
    none of which sosez sets). These return an error, so a test shows if a
    song reaches them.
- **tests/audioseq.rs**, in order:
  1. boot, then plant the device and timer from the line;
  2. build the channel records and check the 45 resets;
  3. load and start, and check the `loaded` fnv;
  4. raise 2000 IRQs and check the four block digests.
- **tests/audioopl.rs** through the driver.

## Not done

- The port (src/sos.rs), tests/audioseq.rs, the whole-song tests/audioopl.rs.
- The low-note debt item (gen_audiodrv keeps notes >= 12: the original's
  octave loop runs ~357M rounds below that with a bend; not settled).
