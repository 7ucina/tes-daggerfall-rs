# Whole turns part 18: an item bought

Task: a turns block that buys an item: find a store of kind 0, 5, 6, 8
or 0Ch whose serving person can be clicked from the floor, enter, walk
to the clerk, click, open the selling window, pick an item, buy (haggle
if it occurs), leave - full screen and DGROUP parity.

## The shop

Town (23, 0) has no selling shop (its building kinds: 9, 0Dh, 0Fh x 4,
12h x 36). Daggerfall city (17, 1231) has several; the nearest to the
scene's start is building record 116CB44 (kind 5, object 16DFDB0, at
x 679D80h, z 8F1201h). A ring scan round it (placements facing it, the
door's picks by 13F4B, archives 74/47/48/51, within 80h) finds its door
from x 679EBCh, z 8F133Dh, heading 480h, clicked at (2, 2). Inside there
is no vestibule; one person, 16E0536 (faction 1FEh, +49h bit 3:
serving), stands behind the counter about 134h units off. 75EA2 talks
only within 100h, so 8 steps after 11 turns right; its head is then
clicked at (160, 72).

The clerk is of faction 1FEh, so 751DB's 4CD80 would start the first
quest instead (as block 16's person); the set-up marks it given
([1997AE] = 1). With 5000 gold poked (+85h) to pay with.

## The block (new block 17, `buy`, 116 turns)

gen_turns `buy` / `buy_script` under a new feed, `view yes`:

- door, 11 turns right, 8 steps, the clerk clicked: 751DB's kind-5 rule,
  the selling menu (gnrc01i0, "Talk / Sell / Exit");
- its second button (769ED): the menu closed, [1A4C98] = 76A15 run:
  75B3F, the trade window (922F6 mode 2, the shop buying from the
  player). The character carries nothing: an empty slot and the sell
  button clicked (nothing happens), the window left by its exit;
- the shelf behind the counter clicked (272, 80): the trade window buying
  (kind 1) with the shelf's books; the first picked (738 asked), the buy
  button: 97A85's remark is a yes/no box ("You have bargained me long
  and hard ... 446 gold"), answered Y; 446 paid (5000 -> 4554); the
  window left (its close runs [195ADC] = 74C10, the shelf put back);
- 30 turns right to the front door, clicked (42, 44): outside, walking.

Buying in Daggerfall is from the shelves; the clerk's window is the
selling one. The block does both: the clerk's window opened, the item
bought from the shelf.

All 116 turns match the original on screen and DGROUP.

## Port changes

- clickscreen.rs `menu_action` (769ED): the generic menu's second
  button, the menu closed (76952) then [1A4C98] called. It was answered
  0 by default (the menu stayed up). The first button (769C6, talk) is
  not reached by the block and is left unported.
- enginedraw.rs: CE31C answered by image.rs's `copy_block` when its
  stack argument (the source's stride) is passed - the trade window's
  paper doll (922F6's draw: 5 arguments). The spellmaker's hook passes
  4 and stays a no-op, as before.
- enginelast.rs: 74C10 routed to building.rs's `put_back` (already
  ported; checked against the decompilation).

## The feed: `feed view yes`

The haggle's yes/no box answers to Y (7DDC9 sets 196033 = 15h), not
Enter: under the plain feed the Engine's loop ran 100000 frames. The new
feed (gen_turns `present`, tests/turns.rs) keeps Enter on the even
frames and gives Y on every fourth (k % 4 = 1), so a plain message box
still closes as before. Only block 17 uses it.

## Checks

- tests/turns.rs: all 17 blocks hold; MATCHING ends in 116 (910 turns,
  0 differing).
- After merging master: `tools/quick.sh turns engine_routes engine` ok
  (turns regenerates identical); `TESTS="turns engine_routes engine"
  LEAKCHECK=1 tools/test_all.sh` ok; block 17 regenerates byte-identical
  with `LEAKCHECK=1`; `cargo clippy --release --all-targets` clean.
- Mutants (tools/mutate.py, turns): 8 of 8 caught - menu_action's close,
  its call and [1A4C98]; the CE31C route's argument count, stride and
  height; the 74C10 route; the 769ED route in engine.rs.

Scratch (not committed): tests/zz_buy*.rs (building lists, the door
ring scan, the clerk/door/shelf click grids, shots with PAL.PAL).
