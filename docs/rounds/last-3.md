# Last 3: SOS's sysex arm (audit 5, item 4)

Audit 5 found the guard at A80F1 (A77EB's sysex arm, the call to A6CB3)
under-evidenced: harness/probe_sysex.py had played 24 of MIDI.BSA's 131
songs, and the song-level jump's guard had failed in just that way. This
round takes the evidence question away: the arm is tested against the
original and the guard is gone.

## The arm, tested

src/sos.rs's `event` already had A77EB's F0h arm (A80D1..A812A): the
dword length at the data (+`has`), A6CB3 (`mov ax, ds`) for the
selector, A609F with the buffer past the length, the stream advanced by
length + `has` + 4. A6CB3 is that selector: DS is the flat data segment
(base 0), so `send_buf` reads the buffer at its offset, as the driver's
far pointer does. No vector reached the arm.

harness/gen_sysex.py (60 cases; tests/sysex.rs; `sysex:$G:1:60` in
tools/regen_check.sh): gen_audioseq's set-up, `k` interrupts, then one
playing track's stream (+5Bh) moved to a buffer at 320000h holding a
sysex event (F0h, a dword length 0..1FFh or 10000h..100FFh, the bytes),
in 28 of the 60 a second one under running status (a delta, no status
byte: `has` 0), a delta, then the track's own stream copied (its
running status written first when the next event leaves it out); +53h
set; 300 interrupts. The messages (three bytes each), their lengths and
the state after are compared. Every case takes the arm (the line's last
field counts A80D1 under the original: 32 once, 28 twice); all 60 match.
A payload past 64K is three bytes and one byte repeated, written in the
vector as +COUNT*BYTE+.

The trace of gen_sysex (tools/trace_reach.py) runs A6CB3 and A609F.

Mutation check (src/sos.rs, test sysex): 13 mutants over the arm and
send_buf (the length's offset and width, the buffer's offset, the
length passed, the call dropped, the advance, the result, the bytes the
driver sees), 13 caught. The length read as a word survived until the
lengths past 64K were added.

## Every song, scanned

`harness/probe_sysex.py FALL.EXE GAMEDIR --scan` reads every track of
every song in MIDI.BSA (FM and General MIDI sets alike, whatever device
a track is for), loaded and started by the original, walking each
stream the way the tick does to the track's FFh 2Fh. Result: 131 songs,
1286 tracks, 251112 events, every walk ending at its FFh 2Fh (no bad
status, none leaving its song), and no sysex event. So in play the arm
stays unused, as final 7b found from 24 songs; it is now tested anyway.

## Notes

- tools/lib_guards.tsv: A80F1 dropped.
- tools/coverage_notes.tsv: A6CB3 `inline` in `sos::event`, test sysex
  (was `unreachable` behind A80F1).
