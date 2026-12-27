# Against Daggerfall Unity (2026-12-27)

Daggerfall Unity 1.1.1 (no mods) and this port's `--gpu` window, each alone
on the same card (RTX 3060 Ti, i7-4820K, Linux), full screen at 1920 x 1080
on a private 240 Hz desktop, sound off, standing in the same place at the
same time from the same save (Unity reads the original's saves; its dungeon
save was moved to the spot by hand, as its importer starts outside). The view
turns on the spot for 8 s. Unity "default" is as shipped, "everything on" its
own SMAA, ambient occlusion, bloom, every shadow and the longest terrain
distance, the nearest to what the port always draws.

No frame cap (Unity: vsync and cap off; port: `GPU_UNCAPPED=1`), frames a
second, and the time 99% of frames come within:

| | Unity, default | Unity, everything on | port |
|---|---|---|---|
| Daggerfall city, noon | 172 (10.6 ms) | 142 (12.2 ms) | 428 (3.0 ms) |
| Daggerfall city, night | 171 (12.2 ms) | 136 (13.8 ms) | 427 (3.3 ms) |
| Crosswich, woods | 321 (4.6 ms) | 218 (6.4 ms) | 346 (3.5 ms) |
| Privateer's Hold, hall | 618 (3.0 ms) | 118 (20.6 ms) | 585 (2.7 ms) |

Both held to 73 a second, the port's own pace (range over the four scenes):

| | Unity, default | Unity, everything on | port |
|---|---|---|---|
| processor, % of a core | 104-170 | 134-177 | 48-74 |
| memory (PSS) | 831-923 MB | 948-1003 MB | 214-357 MB |
| graphics memory | 374-511 MB | 383-629 MB | 449-769 MB |
| card's power | 28-43 W | 43-77 W | 34-47 W |

From launch to standing in the world: the port 0.8-1.6 s; Unity 7-8 s to
its title, then 1.2-4 s to load.

What it does not say: the two draw different pictures (Unity's view is
wider, its woods barer; the port has grass, corner shade and lamp shadows),
and Unity's outdoor frames wait on the processor, an old one here: a newer
one would narrow the gap. One machine, one maker's card. Unity's numbers
are two runs' mean (one at 73 a second); the port's one run after the
pacing fix, two in the Hold. An earlier pair of its uncapped runs in the
other scenes were within 2%. In those the port's game runs fast (a turn a
frame), which is more work than play asks.
