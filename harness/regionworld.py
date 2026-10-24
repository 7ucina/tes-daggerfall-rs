"""Region-backed pool worlds: a booted session with the data paths and disk
tables set, MAPS.BSA, BLOCKS.BSA and HAZE.000 known to the disk layer,
MAPS.BSA open ([196AAC]), the object system started (8D8CC) and region
R's tables read by 1DD39 - the world 86B0B, 86794, 87F76, 1E3D3 and
876AD need (real locations, real dungeons). Restored before each case.
The port side's twin is tests/common's RegionWorld (same calls in the
same order, so object and heap addresses match).

    rw = RegionWorld(exe, game_dir, region)
    for case ...:
        rw.restore()
        ... rw.child / rw.player (PoolWorld's) ... e.call(routine) ...

With tables=True the session also has POLITIC, CLIMATE and REGFLAT loaded
(1FE74), so 866B4's region and climate checks see the real map.
rw.dungeon_ids holds the region's dungeon ids (MAPDITEM's list, left in
the work buffer by a read into a spare area); rw.locations and
rw.dungeons the counts ([196A28], [196A84])."""
import dos
from poolworld import PoolWorld

NAME, FILES_AREA, DIRS_AREA = 0x3F0000, 0x360000, 0x368000
WORK = 0x600000             # [195C44]
NAMEBUF = 0x610000          # [147954]
SPARE = 0x3A0000            # an area read once per session


class RegionWorld(PoolWorld):
    def __init__(self, exe, game, region, args=('Z.CFG',), tables=False):
        self.e, self.d, _, _ = dos.boot(exe, game, list(args))
        e = self.e
        e.write(0x1917E4, b'c:\\dagger\\arena2\\\0')
        e.write(0x191834, b'd:\\dagger\\arena2\\\0')
        e.w32(0x1A49FC, DIRS_AREA)
        e.w32(0x1A49F8, DIRS_AREA)
        e.w32(0x1A49F4, FILES_AREA)
        e.w32(0x1A4A00, FILES_AREA)
        e.w32(0x1A4A08, 0)
        for fn, s in ((0x6D491, 'MAPS.BSA'), (0x6D491, 'BLOCKS.BSA'), (0x6D491, 'HAZE.000'), (0x6D430, 'dummy')):
            e.write(NAME, s.encode() + b'\0')
            e.call(fn, eax=NAME)
        e.write(0x1a5b88, b'MAPSAVE.SAV\0')
        e.w32(0x195c44, WORK)
        e.w32(0x147954, NAMEBUF)
        e.write(NAME, b'MAPS.BSA\0')
        e.w32(0x196aac, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
        e.call(0x8d8cc)
        log = []
        e.record(0x1dc12, 'S', log, regs=('eax',))
        e.record(0xc2d81, 'C', log, regs=('eax', 'edx'), ret=lambda: 0)
        e.w8(0x196268, region)
        e.call(0x1dd39, eax=region)
        e.call(0x1e0c6, eax=SPARE, edx=0)
        self.region = region
        self.locations, self.dungeons = e.u32(0x196a28), e.u32(0x196a84)
        self.dungeon_ids = [e.u32(WORK + 8 * i + 4) for i in range(min(self.dungeons, 0x200))]
        if tables:
            # POLITIC.PAK, CLIMATE.PAK and REGFLAT.BIN by 1FE74 (the region
            # and climate under a position; zero in the booted session)
            for name in ('POLITIC.PAK', 'CLIMATE.PAK', 'REGFLAT.BIN'):
                e.write(NAME, name.encode() + b'\0')
                e.call(0x6D491, eax=NAME)
            e.call(0x1fe74)
        self.snap = dos.Snapshot(e, self.d)
