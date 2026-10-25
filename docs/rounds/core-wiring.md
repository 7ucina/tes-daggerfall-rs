# Core wiring: qcom's Loader and 876AD from its callers (audit 8 #5)

## qcom's Loader — real

Type 8 of the interpreter (29958) loads quest `s%07d.qbn` through
`qinit::load` with qcom's `Loader` as its hooks. The Loader passed the
set-up's area routines 87F76 / 1E3D3 / 86397 on by address; they now take
`QinitHooks`' defaults (area.rs). The Loader also forwards `terrain()` to
its caller (a set-up's clocks ask it; it fell back to a call of 20057).

- gen_qcomload.py = gen_qinit.py with PART 'qcom' (own stream
  seed*1000+5): the interpreter on a quest of one type-8 action naming real
  S quests (some missing), on gen_qinit's region-17 session with
  MONSTER.BSA and the class files. 60 lines: 53 ok, 7 faults.
- tests/qinit.rs runs qinit.txt and qcomload.txt through one loop; with the
  old Loader the qcom test stops at "unexpected call 86397" (reached).
- Mutants 5/5: area_load / area_index / area_free overridden to do nothing,
  the loader's `?` dropped, the terrain answer ^1.

## 876AD inside the save loader's whole tree section — real

gen_burial.py PART 'tree' (gen_loadtreearea.py, loadtreearea.txt): each
case's world saved by the original's tree saver (7A71E..7A87B), read back
over itself by 7A983's tree section (7AB25..7ACC1) — header, 876AD for
real, the area object deleted, the area records, both trees, the links.
tests/burial.rs saves with `save_trees`, loads with `load_trees` (Replay;
load_area's real default; the tree reader's error box replayed as 50069).

- 120 cases (71 ok, 48 exits "Invalid object data." from the tree reader
  on the synthetic objects after the area entry, 1 fault) + aim 1 (own
  stream, 30 cases, location word 0: 14 ok, 16 exit).
- Mutants 5/7. Missed, unobservable: the area object's delete `?`
  (delete_one's only None is a latched fault, rolled back with everything
  after it); the area-bytes multiplier (overwritten at once by the 4-byte
  read of the count the save wrote).

## Still hooked, and why

- **crime (gen_crime)**: 876AD's only call site there is `to_court`
  (20D09..20D33), tested whole with 876AD real by gen_court. Running it from
  gen_crime's own cases needs a region session there: gen_crime is a
  bare-machine generator (~57 s alone) whose case setup would have to be
  rebuilt on RegionWorld.
- **saveload (gen_saveload)**: load_game's 876AD is load_header's, now run
  inside the whole tree section above; the rest of 7A983 (the other save
  files) has no other 876AD call. gen_saveload's own session has no region.
- **diseaseday**: the burial (663CC..6643F) runs 876AD for real in
  gen_burial; gen_diseaseday (~51 s) still stubs it (per the brief, no
  additions there).
