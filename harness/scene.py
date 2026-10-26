"""A real scene: the session main (10010) builds before its loop, with
XnGine and every loader real - XnGine's init 4FDB8, the game's init 4ED36
(texture memory 136026, ARCH3D.BSA, MAPS.BSA, DAGGER.SND, MONSTER.BSA,
the model cache 850EF, the tables, a new world), a new character's
figures (50220) and the start position (4F4B7: region [1A5C2B] made
current, the dungeon loaded by 86794 with its blocks, models and
textures). The renderer rounds take whole-frame vectors from it.

What main does that the harness can't, and what stands in:
- CE918 waits on the BIOS clock [46C] (a timer interrupt): moved on by
  the wait instead (as harness/xninit.py does);
- 152B00 (XnGine's timer/sound driver start-up) waits on an interrupt
  too: stubbed, logged;
- 68A1D (the sound start-up) returns 1 as it does with sound; 4ED36 ends
  with the "Unable to initialize the sound" box otherwise;
- 4F3F6, the character screen 50220 shows, is stubbed;
- main's own file check 9DC59 answers -1 under dos.py (main would call its
  exit helpers 9DA1C/9DAEE/9DB11; the harness goes on);
- 4FF11, 4BA70 and 3A325 (the intro's screens and movies) and 3A3CE (the
  new-game screens) aren't run: 50220 and 4F4B7 stand for what 3A3CE
  decides, with the default character the booted data holds, as
  src/engine.rs does. What main does after them before its loop (the
  sound start 4AB2F - it faults in SOS without a sound driver - and a few
  flags) doesn't touch the view: the frame draws the 3D view without it;
- 4FF2E (the palette to the DAC) waits on the retrace: [1997F4] is
  copied to `dac` instead.

XnGine patches its own code while it draws, and unicorn would run stale
translations of it: the scene drops a translation when its code is
written (harness/smc.py). Without that the first frame digests 6b8a2245
(an emulator artifact); with it f5371181, as stepping the generated
drawers one instruction at a time gives.

    s = Scene(exe, game)          # ~5 s
    s.restore()                   # before each case (and flushes TBs)
    s.e.call(0x1025b, budget=...) # one frame: ~23M instructions, ~17 s

With the shipped Z.CFG the start is Privateer's Hold (region 17, a
dungeon: [1789FA] = 3, location 0B3h)."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import dos  # noqa: E402
import smc  # noqa: E402
from unicorn import UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_OUT  # noqa: E402

SCREEN = 0x143550            # XnGine's screen pointer (320x200 bytes)


class Scene:
    def __init__(self, exe, game, args=('Z.CFG',)):
        self.e, self.d, _, argv = dos.boot(exe, game, list(args))
        e = self.e
        # the VGA DAC: OUT 3C8h (write index), OUT 3C9h (r, g, b, 6 bits
        # each; the index steps after each byte). Only watched: the game's
        # own state never reads it back.
        self.dac = bytearray(768)
        self.dac_at = 0
        self.dac_writes = 0
        e.uc.hook_add(UC_HOOK_INSN, self._out, None, 1, 0, UC_X86_INS_OUT)
        self.log = []
        e.fatal_box('X', self.log)
        e.stub(0xce918, lambda m: e.w32(0x46c, (e.u32(0x46c) + m.reg('eax')) & 0xffffffff))
        e.record(0x152b00, 'TMR', self.log, regs=())
        e.record(0x68a1d, 'SND', self.log, regs=(), ret=lambda: 1)
        e.record(0x4f3f6, 'CHR', self.log, regs=())
        e.call(0x827c3, eax=e.u32(argv + 4))
        r = e.call(0x9dc59) & 0xFFFFFFFF
        if r < 0x80000000:
            e.call(0xa3917, eax=r)
        e.call(0x5a661, eax=0, edx=0, ebx=0x13F, ecx=199)
        e.call(0x4fdb8, budget=300_000_000)
        e.call(0x44d03, eax=0)
        e.call(0x4ed36, budget=1_000_000_000)
        e.call(0x50220)
        e.call(0x4f4b7, budget=1_000_000_000)
        # the game's palette is at [1997F4]; main's 4FF11/4FF2E would push
        # it to the DAC but wait on the vertical retrace (12D851), so it's
        # copied here for pictures (the game never reads the DAC back)
        pal = e.read(e.u32(0x1997F4), 768)
        self.dac[:] = bytes(c & 0x3F for c in pal)
        # XnGine patches its own code while it draws: translations of
        # written code must go, or patched instructions run with their old
        # bytes (harness/smc.py; the frame's digest changes without it)
        smc.install(e)
        self.snap = dos.Snapshot(e, self.d)

    def _out(self, uc, port, size, value, _):
        if port == 0x3C8:
            self.dac_at = (value & 0xFF) * 3
        elif port == 0x3C9:
            self.dac[self.dac_at % 768] = value & 0x3F
            self.dac_at += 1
            self.dac_writes += 1

    def png(self, path, pixels=None, w=320, h=200):
        """Write the screen (or `pixels`, palette indices) as an RGB PNG in
        the DAC's colours (6-bit values scaled to 8)."""
        import struct
        import zlib
        pix = self.screen() if pixels is None else pixels
        pal = bytes(min(255, c * 255 // 63) for c in self.dac)
        raw = b''.join(b'\0' + b''.join(pal[3 * i:3 * i + 3] for i in pix[y * w:(y + 1) * w])
                       for y in range(h))

        def chunk(t, d):
            return struct.pack('>I', len(d)) + t + d + struct.pack('>I', zlib.crc32(t + d))
        with open(path, 'wb') as f:
            f.write(b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', struct.pack('>IIBBBBB', w, h, 8, 2, 0, 0, 0))
                    + chunk(b'IDAT', zlib.compress(raw)) + chunk(b'IEND', b''))

    def restore(self):
        self.snap.restore()
        # XnGine patches its own code (the span loop, the drawers):
        # translations of the patched code must go
        self.e.uc.ctl_flush_tb()

    def screen(self):
        return self.e.read(self.e.u32(SCREEN), 320 * 200)
