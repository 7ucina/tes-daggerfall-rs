"""Pool-backed worlds for generators whose routines create, give or
delete objects: a booted session with the object system started (8D8CC),
restored before each case, in which the player, the inventory containers
and items are real pool objects made by the original's own 8DCE3 (new
child object) and 5E540 (make item). The port side's twin is
tests/common's PoolWorld: the same calls in the same order leave the
same pool, so object addresses in vectors mean the same on both sides.

    pw = PoolWorld(exe, game_dir)
    for case ...:
        pw.restore()
        player = pw.player()            # world child, 4 containers
        o = pw.item(player, 0x1b, 2)    # an item object under the player
        ... e.call(routine) ...
        pw.digests()                    # DGROUP, the arena, the arena top"""
import dos
from fill import fnv

WORLD = 0x195ac4
PLAYER_OBJECT = 0x195aa0
PLAYER = 0x195be0
# the four inventory containers (1959E0, the third, is where bank.c
# puts letters of credit)
CONTAINERS = 0x1959d8
# DGROUP below the stack
DGROUP = (0x170000, 0x1B4000 - 0x170000)
# the memory checker's record of the last checked call (site, operation)
CHECKER = [(0x188a9b, 9), (0x188aba, 4), (0x188aa3, 1), (0x188acc, 1)]


class PoolWorld:
    def __init__(self, exe, game, args=('Z.CFG',)):
        self.e, self.d, _, _ = dos.boot(exe, game, list(args))
        self.e.call(0x8d8cc)
        self.snap = dos.Snapshot(self.e, self.d)

    def restore(self):
        self.snap.restore()

    def world(self):
        return self.e.u32(WORLD)

    def child(self, parent, size):
        """8DCE3(parent, 0, size): a new blank child object."""
        return self.e.call(0x8dce3, eax=parent, edx=0, ebx=size)

    def player(self, size=0x200, containers=4):
        """The player object (a world child; [195AA0], its block at
        [195BE0]) and its inventory containers (world children at
        1959D8.., made after the player)."""
        p = self.child(self.world(), size)
        for k in range(containers):
            self.e.w32(CONTAINERS + 4 * k, self.child(self.world(), 0x10))
        self.e.w32(PLAYER_OBJECT, p)
        self.e.w32(PLAYER, p + 0x47)
        return p

    def item(self, parent, group, kind):
        """An item object (kind 2, block 6Bh) under `parent`, made by
        5E540 (which may call the magic item/artifact/book routines for
        groups 4, 5, 7: stub them where those groups are asked for)."""
        o = self.child(parent, 0x6b)
        self.e.w8(o, 2)
        self.e.call(0x5e540, eax=group, edx=kind, ebx=o + 0x47)
        return o

    def digests(self, skip=()):
        """DGROUP below the stack (the (address, size) spans in `skip`
        read as zero), the heap arena (the pool lives in it) and the
        arena top."""
        dg = bytearray(self.e.read(*DGROUP))
        for a, n in skip:
            dg[a - DGROUP[0]:a - DGROUP[0] + n] = bytes(n)
        return '%08x %08x %x' % (fnv(bytes(dg)),
                                 fnv(self.e.read(0x1000000, self.d.arena - 0x1000000)), self.d.arena)
