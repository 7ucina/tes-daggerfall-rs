# Renderer round: the pixel compiler, the lit textured drawer, 12A740's drawers, the span loop wired

Follows docs/rounds/renderer-tex.md (src/rendertex.rs, gen_rendertex).

## Ported

- **15C274, the per-texture pixel compiler** (src/pixcomp.rs `compile`):
  the texture loader (135FA5) calls it for each texture with EAX the
  texture's slot (+2 the record; the bytes at the record plus its +0Eh)
  and EDX the coordinate mask. It patches the template at 15C300 (1A2h
  bytes: eight 34h-byte entries of two pixels, then `ret`) - each pixel's
  mask (+7 / +21h of an entry) and texture address (+0Fh / +29h) - and
  copies it to the next slot of the pool [15C150] ([15C158] the count,
  300h slots). The count goes up before the check: when it reaches 300h
  the pool is full, the frame is refused ([132F58] = 1) and EAX is 0; the
  template isn't patched then. The record's +0Ah takes EAX (135FAA).
- **The pixel routine itself** (`pixcomp::run`), run from memory: per
  pixel EAX byte-swapped with its second byte replaced by EBX's, masked,
  the texel read from the patched address, the light (a shade table's
  address, its low byte replaced by the texel) giving the colour; the
  first pixel of a pair takes the light into EDX and steps ESI by EBP,
  the second reuses EDX. A `ret` (C3h) at a pixel's first byte ends the
  call: the drawer stops a partial run that way.
- **156A80 / 156A94, the lit textured drawer** (rendertex.rs `tex_lit`):
  the first span doubles +50h/+54h/+58h, swaps +18h's halves and moves
  +3Ch to 156A94. The light at each 16-pixel run's start and end from the
  surface's generated light routine (+14h; row term patched at 156AC9 /
  156BAE / 156C59, x term from 120AC0, the reciprocal table << 9 as its
  ECX), the run drawn by the texture's pixel routine (+44h) with the
  light stepped (l1 - l0) >> 3 per pair. Here u is the coordinate's high
  word and v its low (the unlit drawers have them the other way); the
  run's step is du << 12 over dv >> 4. The remainder (n pixels) takes the
  exact coordinates and light at its last pixel (depth + (n - 1) x +5Ch,
  x term + 120AC0[n]), the steps times 0FFFFh / n (147980, both through
  their own sites), a `ret` patched at the routine plus 156A00[n] (the
  pixel starts 0, 1Ch, 34h, ...) and that byte put back to 0Fh after.
- **156E60 / 157240, 12A740's 64 x 64 drawers** (rendertex.rs `tile`):
  the texel index is the coordinate's bits 8..13 under bits 24..29
  (mask 3F3Fh); the start coordinate is +18h plus v x r's high half over
  (u x r) >> 16 (`shr`; the loop's is `sar`), the reciprocal taken raw
  (no shift). Each 16-pixel run's step is the run's exact end coordinate
  less the stepped one, each half / 16, the low half's top 4 bits dropped
  and its bit 11 extended (`sar ecx,4; shl cx,4; sar cx,4`); texels in
  pairs (word stores), 157240's through the shade table +14h (patched at
  15730Bh). 156E60 counts runs (count >> 4); 157240 compares an end
  address (157486). The remainder: the exact coordinate at pixel n, its
  halves' steps from 148980 (the low, sign-extended, `imul`'s high
  dword) and 147980 (the high), a `ret` patched into the tail 156D40 /
  157100 (offsets 156D20 / 157600; 11h / 13h bytes a pixel) and put back
  to 8Bh. 157240's remainder reads its reciprocal through 1574B1, which
  is NOT among the sites XnGine's init patches (the 20 PATCH_SITES): in
  the game it reads from 186A0h + 4 x index, the static value - a kept
  bug the port follows by reading the site.
- **The span loop wired** (render.rs): a drawer the loop has no case for
  goes to `rendertex::draw_span`; only drawers it doesn't port fall back
  to `RenderHooks::call`.

## Cases

- gen_rendertex block 4 (own stream seed x 1000 + 4, 300 cases): the
  original's compiler, then a light maker (1..3 lights), then the drawer
  (156A80 or 156A94). Pool counts at the end (2FDh..300h: refused, the
  drawer not called), masks reaching past the 128 KB texture and the top
  of memory, spans straddling the top. 284 ok, 16 faults.
- gen_rendertex block 5 (own stream seed x 1000 + 5, 300 cases): 156E60 /
  157240 with counts at the run's edges, depths at the reciprocal
  table's ends, extreme gradients, stores straddling the top, textures
  and shade tables against it; 157240's code past 157400 digested too.
  266 ok, 34 faults.
- gen_render block 2 (own stream seed x 1000 + 2, 200 views): surfaces
  with the eight ported textured drawers (and solid ones) reached through
  the real span loop on gen_rendertex's set-up; a span's depth is its
  surface's base + start x 40h + row x 100h. 191 ok, 9 faults. Without
  the wiring the port sends these drawers to the hook and the calls
  differ.

Each block left the earlier lines of its vector file byte-identical
(rendertex: 3000 then 3300; render: 1800).

## Mutations (tools/mutate.py)

- pixcomp.rs: 26 written, 25 caught. The miss is equivalent: `ah = bh`
  vs `ah` = the unswapped EAX's second byte - at every pixel's start EAX
  equals EBX (the drawer passes both the coordinate, and each pixel ends
  `mov eax, ebx`).
- rendertex.rs, tile + tex_lit: 60 written (2 not applied: their text
  occurs twice; 1 didn't build: `=>` in a match arm), rewritten with
  context, all caught; of the 57 run first, 49 caught. The one real gap -
  the remainder's low half sign-extended or not - only showed once the
  set-ups planted 148980 (0FFFFFFFFh / n, as XnGine's init leaves it):
  without it the table read booted zeros. gen_rendertex.setup, tests
  rendertex/render plant it now (block 5: 89 lines changed; render block
  2: its 200 lines, the C0000.. digest covers the table; earlier lines of
  both files byte-identical). The other 7 are equivalent:
  - `sar` vs `shr` before keeping the low 16 bits (tile_coord's two
    modes, the start's mode, the remainder's u, tex_lit's dv >> 4 and
    its remainder's v): only bits above 16 differ;
  - tex_lit's first reciprocal site 156AB7 vs the loop's 156B9F: init
    patches both to the same table.
- render.rs, the wiring (`draw_span` skipped, everything to the hook): caught
  by render's block 2.

## Not ported / next

- The set-up drawers 12A700 / 15BB8C / 12A740 / 12A7A0 and the light
  gathering 15BC42 / 15BC9C (per light 158C0C / 158C00, then 158C18's
  routine for the count). They pick the drawer from the tables at
  12A01D / 12A041 by the lighting result and (12A740) point +40h at the
  texture's bytes ([[+40h]+0Ch] + its +0Eh) and set +50h/+54h/+58h to
  +24h/+30h/+5Ch << 4. They need the polygon pass's surfaces and the
  lights' records, and a hooks path through draw_span.
- The sky's 155610 family (157620/157800/157B20/157E20) from the second
  queue (154ED0).
- The texture loader around 15C274 (135F30..135FC0: the record's +8 flag
  word, the size table 129EC0, the mask, 135FCF's transparency scan) -
  the pictures round's area.
