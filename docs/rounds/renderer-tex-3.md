# Renderer round: the set-up drawers (and the sky's family, not reached)

Follows docs/rounds/renderer-tex-2.md (src/pixcomp.rs, the lit and 64 x 64
drawers, the span loop wired to rendertex::draw_span).

## Ported (src/rendertex.rs `setup_drawer`, render.rs `span`)

A surface's first span goes through a set-up drawer (12A009's entries 0,
1 and 4, and 12A7A0). Each gathers the surface's lights, picks the real
drawer from a table by the result (0: unlit, 4: a constant shade in +14h,
8: a light routine the maker generated), stores it in +3Ch, and jumps to
it with the span loop's registers. render.rs's drawer dispatch moved into
`render::span`: after a set-up drawer it re-reads +3Ch and dispatches
again (solid, textured or the hook), as the `jmp` does.

- **12A700 / 12A7A0**: 15BC42 / 15BC9C, the drawer from 12A01D (155800,
  155820, 155920), +40h becomes the colour 149980[+40h's +1 byte].
- **12A740**: +40h to the texture (its record's +0Ch, then +0Eh on),
  15BC9C, the drawer from 12A041 (156E60 / 157240), +50h/+54h/+58h the
  16-pixel steps (+24h, +30h, +5Ch << 4).
- **15BB8C**: the texture record's pixel routine (+0Ah) to +44h, its first
  dword to +4Ch, its texels to +40h; 15BC42; the drawer from 12A029, 0Ch
  further on (the 16-pixel ones) when |+5Ch| < 2^18; 15BAC0; +18h the
  face's +0Ch less the start coordinate (bits 26.. of the u sum under
  bits 10.. of the v sum).
- **15BC42**: the object's +39h |= 2, +60h = 2^32 / +5Ch (`idiv` of 1:0;
  the game's divide-error handler gives 0 for 0, +-1), the shade the
  face's +1 byte x 100h + 186A0h (0 if it reaches [13691D]), the object's
  light list through 158C0C's callbacks.
- **15BC9C**: +60h likewise, the shade [136911] (0 from 3F00h) plus
  [136915], the surface's own list (+14h) through 158C00's.
- **The walk**: 18h-byte entries, the light object first (-1 ends it).
  The kind is the object's **+18h** (`inc eax` for the -1 test, then
  `[eax+17h]`). A bare `ret` callback leaves the previous `add esi, 18h`'s
  carry. The end: 158C18[k] - 15BCE8 (the shade to +14h, 4) or the maker
  for k / 4 lights (8).
- **15BF75, a point light**: distance along the normal (+48h) past the
  face's plane (+14h); its square's high dword d2 against the reach;
  reach / d2 x strength (> 100h) to [158C28 + k], 40000000h / d2 (> 80h)
  to [158C34 + k]; the light's offset from the object through the
  object's matrix +1C20h (13749E) >> 8 to [158C40/4C/58 + k]; the third
  goes straight to the 3-light maker.
- **15C046 / 15C08C, directional**: facing the surface (negative dot
  product: the face's normal / the surface's own +50h..+58h), the shade
  grows (15C046: `neg`, `imul`, `shr 15`; 15C08C: `imul`, `sar 15`; both
  & FFFFFF00); reaching [13691D] stops the walk (0).
- **13749E**: a vector through a 3 x 3 fixed-point matrix (x 16, the
  high dwords summed). **15BAC0**: the face's two texture vectors through
  the object's matrix to +24h..+38h, +50h, +54h; it patches each vector's
  first component into two `mov eax, imm` (15BAE8/15BB0C, 15BB4D/15BB6E)
  it then runs - the port writes them and reads them back.

A light kind outside the game's tables (a callback that isn't one of
these) is not modelled: the port stops (bound_stop); no case makes one.

## Cases (gen_rendertex)

- **Block 6** (own stream seed x 1000 + 6, 300): a set-up drawer called
  as the span loop calls it on a surface wired to a face, an object (its
  matrix, position, light list), a normal, matrices and a texture record
  (15BB8C: its pixel routine from the real compiler 15C274); lights of
  kinds 0/4/8 (0Ch too through 158C00), point lights past the plane at
  distances their reach accepts or not; +5Ch at 0, +-1, +-2, around 2^18;
  the shade limits on both sides. 297 ok, 3 faults.
- **Block 7** (own stream seed x 1000 + 7, 200): block 6's case, then
  aimed - three and four accepted point lights; the falloff edge
  v = 100h exactly (reach = d2 x 2^j, strength 100h >> j); 40000000h / d2
  = 80h exactly (d2 = 800000h and neighbours); a directional light (the
  face's or the surface's own) putting the shade exactly on [13691D] or
  one either side; the colour table 149980 planted (booted it is all
  zeros - XnGine's init fills it - so the colour index didn't matter).
  197 ok, 3 faults.
- Each line lists its planted dwords in order (`addr:value`); the test
  replays them and runs `render::span` with hooks that fail if called
  (every drawer a set-up picks is ported).
- Harness: blocks 6/7 fill the texels and the pixel pool every case (left
  over from an earlier case they leaked into the next - found when the
  first lines disagreed). The divisions 15BC53, 15BCA6, 15BFAE, 15BFCC
  (not in functions.tsv) get the divide-error handler.
- The first 3300 lines (blocks 0..5) are byte-identical; the whole file
  regenerates identical under LEAKCHECK=1.

## Mutations (tools/mutate.py)

- **rendertex.rs set-up code: 41 written, 38 caught** after block 7 (block
  6 alone: 32). The 3 misses can't change behaviour:
  - one_over's `q < i32::MIN` test: only d = -1 reaches it, where the
    mutant's truncated -2^32 is 0 as well;
  - the point light's `t <= p` vs `<`: at equality the distance is 0, so
    the light returns Go with nothing written either way;
  - the bare-ret callbacks' carry: it is set only by an entry at or past
    FFFFFFE8h, whose read faults first.
- **render.rs's re-dispatch: 3 written, 2 caught.** The miss drops the
  fault check after a set-up drawer: after a latched fault the drawer's
  writes are rolled back and its calls dropped.

## What's left of the drawers

- **The sky's 155610 family**: 155610 (a surface setup that picks
  157620 / 157800 / 157B20 by the scene's lights and [14CC10..]) and the
  drawers 157620, 157800, 157B20, 157E20 (~1000 lines of disassembly,
  reached from the span loop for sky surfaces queued by 12A814). Not
  started.
- The polygon pass builds the surfaces these set-up drawers read; the
  cases plant them. A test through the real polygon loop's surfaces is
  the next check once the object pass runs on a real scene.
