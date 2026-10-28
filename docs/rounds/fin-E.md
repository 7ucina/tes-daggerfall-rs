# fin-E: view.rs's old survivors

Audit-6's row E: the view.rs mutants engine3d-2, engine3d-3, engine3d-4
and scenes left "not reached by the data". All are now caught or argued
equivalent.

## What changed

harness/gen_viewobj.py (tests/viewobj.rs) keeps its 800 random cases and
adds 104 aimed ones after them (`aimed`):

- record 3E6h's own record: kind 2 at 1A945E, and kinds 6/20h at +47h
  (+2Ch.. set beforehand, 73B3E answering 1);
- kinds 6/20h's heading or: models 262h/20h, and 611/20h and 262h/2
  beside it;
- kind 7 with the parent's kind 4 and others;
- kind 9 in flight, frames 0-4 of the scene's pictures, the parent's
  +17h set;
- a town block (38h): file 0D2h flats lit with [199808] 0, and file 0C9h
  flats records 0-0Bh at across 2FFh / 300h / 301h with rand() 63h-65h;
- flying creatures on their floor's tie (-1, 0, +1), kind 1Dh beside
  them, and the floor across the sign (7FFFFFFFh, 80000000h). Their
  script is a fixed `3 f 1; 4 10h`: the random scripts can run past the
  scratch into memory the port's scene doesn't share (three cases did);
- the whole objects pass 82DF6 (KIND 102): areas 1-4, the sun's count,
  the climate table's two bytes at its kind and the world's first
  objects' flags bit 0 (`sun table flags`, three new fields on every
  line).

`q` now also holds the model cache's node table up to record 3E6h's own
record (1A5C2C..1A949C). Without it, model_of's climate variant and
own_model's fields were invisible to this test.

## Mutants

The list is in docs/rounds/fin-E-mutants.txt: 77 view.rs mutants over
model_of, plain_flat, own_model, 830C7's arms, block_flat, creature,
block_sound, advance and objects_. Against viewobj and view, **69 are
caught and 8 are equivalent**:

- own_model's `+30h = sx16(+5)` as the unsigned word: own_heading
  (73ADF) has just written +5 as the yaw & 7FFh, so its top bit is 0.
- Kind 7's level `(+17h x flicker) as i32 >> 8` unsigned: the flicker is
  100h less the noise >> 3. The noise interpolates the table at C4100,
  which holds 0..FFh (read from the scene), with weights 0..100h, so it
  stays in 0..FFh and the flicker in E1h..100h. The product is at most
  FFFFh x 100h, under 2^31.
- The town flat's scale `flicker x E1h >> 8` unsigned: at most
  100h x E1h, for the same reason.
- The town flat's light count 40h as 41h: light() clamps the count to
  20h.
- 85DE4's `across` with x and z swapped, or with the camera and flat
  swapped: C7FD9 is |dx| + |dz| less half the smaller, symmetric in both.
- 7E246's `now` shifted unsigned: the two differ only in bits 27-31,
  which the `<< 5` and the 16-bit +13h drop.
- 7E246's `0..=7D0h` as `0..7D0h`: t is a multiple of 20h and 7D0h is
  not.

The first six are new arguments. The last two are engine3d-3's.

## Checks

After merging master (fin-A, -B, -C, -F, -g, -h in):
- `quick.sh viewobj view viewparts`: exit 0 (viewobj regenerated the same).
- gen_viewobj under LEAKCHECK=1: byte-identical.
- `TESTS="viewobj view viewparts" LEAKCHECK=1 tools/test_all.sh`: exit 0,
  3 binaries, 0 failed.
- `cargo clippy --release --all-targets`: exit 0, no warnings.
