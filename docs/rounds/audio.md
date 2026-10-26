# Audio round: the sound and music stack

## Stack map

| layer | where | what |
|---|---|---|
| game: song choice | FALL.EXE 77B03, 77B9E, 78463 | which song when (src/music.rs, ported) |
| game: sound.c | FALL.EXE 68A1D..69B53 | init/shutdown (68A1D/68B1B), the four sample channels, play/stop, music by name and volume (src/sound.rs, ported except init/shutdown and the 69938.. wrappers) |
| game: objlib.c sample cache | FALL.EXE 85A51, 85BB2 | 256 slots of 10h at 1A842C (last use, id, size, data) filled from DAGGER.SND (a BSA, [1A9448]) - not ported |
| game: sosez.c | FALL.EXE 11016 init, 112A1 shutdown, 1149A HMISET.CFG, 1167F a WAV/RAW sample, 11870 a song from MIDI.BSA, 1198A a bank file | the glue to HMI's library; [1A3F5E] = MIDI device A002h/A009h (OPL2/OPL3) - not ported |
| HMI SOS library (static in FALL.EXE, "HMI-MIDISONG061595", "HMI-DIGIPATCH102395") | about 9DC59..A3C8D | timer 9E1A1/9E281/9E2BB (register event)/9E61A, the IRQ0 handler A3BE1 (int 21h 25h, int 8), MIDI driver init 9EC82 / uninit 9F253, digital 9F4DE / 9F9A7, instrument banks 9FEE5, songs A021C init / A0517 uninit / A27A0 start / A2857 stop / A2941 done / A277F, master volume A1D3C, samples A2504 start / A2687 stop / A2460 done / A20BF pan / A1ED5 volume - not ported |
| HMI drivers (loaded at run time) | HMIMDRV.386 (MIDI: the OPL3 one is "HMI MIDI Driver For OPL3"), HMIDRV.386 (digital: SB16 etc.), HMIDET.386 (detection) | OPL register writes (388h-38Bh), SB DSP/DMA - not ported |
| data | ARENA2/MIDI.BSA (131 .HMI songs, FM arrangements alongside General MIDI ones), MELODIC.BNK/DRUM.BNK (OPL patches), ARENA2/DAGGER.SND (effects), HMISET.CFG | |

## Done

- **Which song when** (src/music.rs): 77B03, 77B9E, 78463 bit-exact. Kept
  bug: 78463's two tables are swapped (FM gets d1.hmi .., General MIDI
  d1fm.hmi ..). gen_audiomusic 3300 lines; mutations 43/45 (2 unobservable).
- **Sound-effect channels and music controls** (src/sound.rs): 68C06,
  68DA6, 68F5E, 69281, 694B8, 68BA8, 696A3, 696F9, 697E3, 6987B, 698AF,
  698EC. gen_audiosfx 3700 lines; mutations 37/45 (8 unobservable, listed in
  8571388).
- **The original's OPL3 music under the emulator** (harness/audiodpmi.py,
  gen_audioopl): DPMI descriptors, int 21h DS:EDX through them and the
  interrupt vectors, installed on one Dos instance (dos.py untouched).
  11016 loads the OPL3 driver and both banks, sets the PIT to 120 Hz
  (divisor 26D7h); a song loads and starts, and each raised IRQ0 runs the
  SOS sequencer and the driver. gen_audioopl: 24 songs x 2000 ticks, the
  OPL write streams digested per 500 ticks - the reference a ported
  sequencer + OPL driver must reproduce. Deterministic, 41 s.

## Plan for audio output in a front end

1. Port HMI's SOS MIDI sequencer (A021C/A27A0/the tick in A3BE1's event
   chain: HMP/HMI event parsing, tempo, channel state) and the OPL3 driver
   (HMIMDRV.386's OPL3 section: note on/off, patch loading from the banks,
   voice allocation) to Rust; verify against gen_audioopl's streams (first
   48 writes exact, then the per-500-tick digests).
2. Feed the OPL register stream to an OPL3 emulator (Nuked OPL3, as the
   Arena port's front end did) at 120 Hz ticks, mixed at 44.1/48 kHz.
3. Digital effects: port 85A51's cache and the 69938.. wrappers; mix the
   8-bit samples per channel at the rates the structure gives (2B11h =
   11025 Hz, 2B67h = 11111 Hz), with the ported volume pair and pan.
4. General MIDI devices would need a synth (soundfont); the OPL path is
   the one the original's FM arrangements were written for.

## Not done / blockers

- The SOS library and the drivers are not ported (step 1 above: the
  largest piece; driver code runs in its own code segment).
- 85A51/85BB2 (the sample cache), the 69938.. wrappers, sosez.c, 68A1D/
  68B1B (init/shutdown), 78235 (ambient sounds per frame).
- Digital audio (HMIDRV.386, Sound Blaster DMA) was not run under the
  emulator: it needs DMA/IRQ modelling; the effects' state is game-side
  and ported, the mixing would be the front end's.
