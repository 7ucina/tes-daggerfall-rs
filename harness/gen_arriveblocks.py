"""Arriving in an area with the block builders run for real
(tests/arrive.rs's with_real_blocks): gen_arrive.py's cases and sessions,
but a town's blocks (1EC32, townblock.rs) and each dungeon block (35D6D,
dungeonblock.rs) built by the original rather than stubbed. Their XnGine
callees are stubbed as gen_townblock / gen_dungeonblock stub them: 14B45B
the ground's height (the case's base plus 13h per call), CE808 SZ (base
plus 101h per call), 85163 MDL (base xor the call count), 135DE4 PIC and
135D00 PD (0 for the case's first `nils` calls, then the records at
79F100 / 7A0000, the latter's +0Ch part at 7A1000; all three filled by
the case's steps), 135E39 TW and C7F07 OR. The line's answers end with
the SZ and MDL bases and `nils`.

A large town or a dungeon makes thousands of objects; fastobj.py's native
pool allocator and find-by-id keep this within budget (gen_arrive.py
installs them).

    gen_arriveblocks.py FALL.EXE GAME [seed] [count]"""
import os
import runpy

runpy.run_path(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'gen_arrive.py'),
               init_globals={'REAL_BLOCKS': True}, run_name='__main__')
