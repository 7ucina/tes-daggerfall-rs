# Audio round 5: the game audible

Status: the Engine plays the game's music and sound effects through the
ported sound.c, objlib.c's sample cache, sosez.c and HMI SOS, and
dagger-view (feature `audio`) turns them into sound.

## Ported bit-exact

- **src/sosez.rs** `load_song` (11870): a song by name from MIDI.BSA
  ([1A3F44]) into a heap buffer behind a cleared 20h-byte caller struct,
  loaded by A021C; the buffer at [18DC34]/[1A3F48], its size at [1A3F4C];
  -1 (and the buffer freed) when A021C refuses.
- **src/sos.rs** (additions): `stop` (A2857, with 9E61A `timer_remove`,
  AC0ED `all_off`, A067D `rewind`), `unload` (A0517), `done` (A2941),
  `song_volume` (A1A2B), `master_volume` (A1D3C). `SosHooks::free` (A5FED)
  is new, by address unless overridden. Kept: A2857 writes the slot-song
  entry for timer slot -1 too ([18B6B8], the last accumulator), A067D reads
  the song's flags before checking it exists.
- **src/samples.rs**: objlib.c's cache, 85A51 (a sample by id: the 256
  slots, the first slot with no data taken - its scan unbounded, kept)
  and 85BB2 (the trim: past 5FFFFh held, least recently loaded first
  until 40000h).
- **src/sound.rs** (additions): the play-by-id wrappers 69938, 6998C,
  699D8 (from a point, through a local object at `POINT`, the channel's
  source cleared again), 69A62 (-1: looping on channel 3) and 69AB8 (-2:
  forced); 85A51 by address.

### Vectors

- **harness/gen_sosez.py / tests/sosez.rs**: sound.c's 6974E (play by
  name), 697E3, 698EC and 698AF under the original with 11016's start state
  (as gen_audioopl), timer interrupts between, 180 ops over three runs
  (the last a stop: once stopped, a 6974E's own 697E3 sizes channel 0 and
  faults - the game only stops at its shut-down). Per op: the messages to
  the driver (and lengths), the allocations (A10A8 from A00AF/A5F87, size
  and result: the port answers from the record and checks the size), the
  frees (A117E) and a state digest (timer, song table, locks, channel
  records, sosez/sound.c words, the current song with its note list and
  table). All match.
- **harness/gen_sfxcache.py / tests/sfxcache.rs**: 900 ops over three
  sessions: 85A51 and the five wrappers with SOS's digital calls and
  DPMI's lock stubbed, the game clock stepped. Per op: result, calls,
  DGROUP below 1B4000 and the cached data. The port's allocations go to the
  ported heap (same boot, same 12E04): all match, trims included.

## The Engine (src/engineaudio.rs)

Always routed (music off - [1A3F5D] 0, as the harness's sessions and
tests/turns.rs - each returns as the original): 6974E/697E3/698EC/698AF/
6987B, 68C06, 696A3/696F9, the wrappers and 85A51. Before, these answered
0 by default.

`Options::sound` (off by default) reads HMIMDRV.386, MELODIC.BNK and
DRUM.BNK; game init's 68A1D then runs `engineaudio::start`. **Not
bit-exact**: it leaves what 68A1D, 1149A and 11016 leave for the sequencer
and sound.c (MIDI A009h in device slot 0 with heap channel records, the
ported driver's init, sosez's resets and the banks, SOS's timer with the
BIOS chain's slot, 18DC64, the master volume, MIDI.BSA, the channels free,
sound on) without HMISET.CFG, the drivers' own loading, the digital
driver's 90 Hz timer slot or the game's 140 Hz one (69B0E, CDDA8): so a
timer interrupt is one song tick, as in gen_audioopl.

`Engine::audio_ticks(n)` raises SOS's timer interrupts (`audio_rate`: the
PIT's rate, 120 Hz with a song); the OPL writes collect in
`Defaults::audio.opl` stamped with their interrupt. SOS's digital calls
become `Voice`s (the sample's bytes, rate, volume pair, pan, looping); a
voice is done when its length has played by the timer's count.

**tests/engine_audio.rs**: a new game with sound plays its song through
the Engine's own path (music::choose -> 6974E -> 697E3/11870/A27A0) and its
OPL writes over 2000 interrupts match gen_audioopl's per-500 digests for
that song; a sound by id (6998C) reaches the front end as a voice with
DAGGER.SND's bytes, done once played through.

## The front end (view, feature `audio`)

view/src/audio.rs: `Taker` raises a turn's worth of interrupts (55 ms)
and takes the OPL writes and voices; `Mixer` feeds the writes to
**nuked-opl3** 0.1 (a pure-Rust port of Nuked-OPL3, LGPL-2.1-or-later -
optional, so the default build and the tests don't link it) at 44.1 kHz
and mixes the voices (8-bit unsigned, linear volume, pan split). Live:
a thread pipes the stream to `aplay` or `pw-play` (no ALSA headers on
this machine for cpal; a pipe needs none). Headless: `--shot ... --wav
OUT.wav`.

## Mutation check

- **sos.rs additions** (sosez, audioseq): 32 mutants, 3 not applied (the
  line occurs twice), 12 missed at first; the unload's free sizes were a
  real gap (A5FED's size wasn't logged): gen_sosez now logs it and both
  size mutants are caught. The other 10:
  - unreachable by the game's songs in these runs: the rewind after a stop
    and the stop's flag clear (a stopped song is unloaded and freed before
    anything reads it; only a song ending by itself, then 698EC, would
    replay it), the lock list in AC0ED (no channel is ever stolen), the
    rewind's +FCh/+100h clears and its note-list fill (likewise), A2941's
    "not playing" (a stopped song is already unloaded: 0Ah);
  - equivalent: the unload's +21h bit 10h clear (the song is freed next),
    A1A2B's +106h write when reached from A1D3C (it writes back the value
    it was given).
  - **fin2-b (audit-7 R-b): the first eight now caught.** gen_sosez has a
    fourth, aimed run after the three (its lines appended; the first 183
    unchanged): `sstop` calls A2857 alone, so the song stays loaded and
    the digest shows the rewind after the stop, the flag clear and the
    note list; `sdone` logs A2941's eax (1 after a stop, 19h from a
    second stop); `again` (698EC) then starts the stopped song again,
    the path a song ending by itself takes. `hold N` takes all but N
    channel records (+1 bit 80h, priority 0, held group an empty one at
    300100h), so the tracks of the next song are queued on the lock list
    and the stop's AC0ED takes them off it. `pend` plants a note-off
    entry keyed FEh, which no track's notes off (6Ch) removes, so the
    rewind's +FCh/+100h clears are what empty the list. Ten aimed
    mutants (target/f2b/muts.txt): the stop's flag clear, its rewind
    call, AC0ED's lock_remove and its `!muted`, the rewind's +FCh and
    +100h clears and its FFh fill, A2941's 1, the stop's 80h test - all
    caught; the tenth, lock()'s steal branch (AB7B7's `lock_push(u)` of
    the robbed group), is missed, and a panic in that branch shows that
    no test reaches it (sosez, songjump, audioseq): a track steals only
    when lock() finds none free and a record whose priority +10h is
    above its own, which in the game's songs happens only at a song's
    start if a later track has a higher priority than an earlier one.
    Not in audio-5's list; left for a round that owns lock().
  - **fin2-f: lock()'s steal branch (AB7B7 from AB9xx) reached and
    swept.** No song in MIDI.BSA can reach it: a scan of all 131 songs
    (1,286 tracks; probe_sysex.py's stream walker, after 11870 and A27A0)
    finds every track at priority 9 (+77h), and the channel records
    start at 9 (sos.rs `channels`); no song has a priority (B0h 6Bh) or
    hold (6Ah) controller, the only writers of +77h and of the group's
    hold bit (first track's +21h bit 4). So no record is ever above a
    track's priority, and the hold search never runs. gen_sosez gets two
    more runs after the aimed one (its 253 lines unchanged):
    - the fifth (D1FM.HMI, all records but one held): `prio P` raises a
      song group's record and tracks to P (as a 6Bh would), `grip` sets
      the head group's hold bit (as a 6Ah would), and `pop`/`lock` call
      AB7B7 on the lock list's head with or without taking it off (as
      A74BB). The original steals three times, robbing a song group
      (its tracks queued and sent 6Ch), and runs the hold search twice;
    - the sixth (TAVERN.HMI, groups of two tracks): `rprio`, `rbit`,
      `hprio` set records' priorities and hold bits so each search's
      pick is neither its first nor its last match.
    28 mutants over the branch (target/f2f/muts.txt): 25 caught,
    including fin2-b's `lock_push(u)`. 3 equivalent:
    - `m.w16(t + 0x7B, ...)` before the robbed loop: the taker t is in
      its own group (`groups` adds every track to its group), and the
      group loop below writes the same record's channel to it;
    - `event(t, 6Ch)` (and with it that write's only reader, its `ch`):
      lock() goes past its `!muted` return only for a muted t, and
      nothing unmutes t before the call, so controller()'s 6Ch arm does
      nothing (`if !muted { notes_off }`);
    - the robbed track's song `s = u+43h` taken as t's: a held record's
      group is the playing song's (a stopped song's tracks are unlocked
      by AC0ED, and the game plays one song at a time: 6974E stops the
      last with 697E3 first), so u and t share +43h.
    Checks after merging master: `tools/quick.sh sosez` exit 0;
    gen_sosez byte-identical with LEAKCHECK=1; `TESTS=sosez LEAKCHECK=1
    tools/test_all.sh` exit 0 (1 binary, 0 failed); `cargo clippy
    --release --all-targets` exit 0, no warnings.
    Checks: `tools/quick.sh sosez` exit 0; gen_sosez byte-identical
    with LEAKCHECK=1; `TESTS=sosez LEAKCHECK=1 tools/test_all.sh` exit 0
    (1 binary, 0 failed); clippy exit 0, no warnings.
  - Without the aimed run the game can't show the +FCh/+100h clears:
    A067D's only call is A2857's, after AC0ED, whose 6Ch on every
    unmuted track removes every entry keyed by its device and channel
    (only unmuted tracks add entries), so the list is empty when they
    run.
- **samples.rs** (sfxcache): 17 mutants, 3 missed, none equivalent but
  not reached: past 255 slots, exactly 60000h held and exactly 40000h left.
- **sound.rs wrappers** (sfxcache): 9 mutants, 1 missed: the local
  object's first byte (play_at never reads it).
- **sosez.rs** (sosez): 7 mutants, 2 missed, equivalent: the 20h-byte
  struct's last byte and its song pointer (src/sos.rs's `load` writes the
  struct's copy at +A6h from its argument, the only caller's).
- engineaudio.rs and view/src/audio.rs (front-end side, not ports): not
  swept.

## Not done

- 68A1D/11016/1149A as the original runs them (the drivers' loading).
- The digital driver itself (HMIDRV.386, DMA): voices are mixed by the
  front end, not emulated.
- 68B1B (sound shut-down), 85CFC (the cache's release).
- The 140 Hz game timer slot (69B0E/CDDA8).
