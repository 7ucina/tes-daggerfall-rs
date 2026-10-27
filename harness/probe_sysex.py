"""Which of SOS's sequencer paths do the game's songs take, played whole?
For A6CB3 (`mov ax, ds`), called only from the event handler A77EB's
sysex arm (status F0h: A80D1, the call at A80F1), and the song-level
jump B1437 (A77EB's FEh 15h/16h markers, A8598/A8634).

Plays every song of gen_audioseq's list (the same boot, init with the
OPL3 device A009h, and start) until no track has reached an event it had
not reached before for QUIET ticks - the song has gone round: it is
periodic, its loops and jumps repeating (or every track ended) - or MAX
ticks pass. A track for a device other than A009h never plays (B23C1
picks the device per track).

Usage: probe_sysex.py FALL.EXE GAMEDIR [MAX]   (default 400000 ticks)
Line per song: song | ticks run | last new event's tick | tracks seen /
in the song | events by status high nibble | sysex events | B1437 calls
(first tick). The last line: the totals."""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import audiodpmi  # noqa: E402
import dos  # noqa: E402
from unicorn import UC_HOOK_CODE, UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_IN, UC_X86_INS_OUT, UC_X86_REG_EBX, UC_X86_REG_EDX  # noqa: E402

# gen_audioseq's song list and name buffer (it runs at import, so copied)
SONGS = ['D1FM.HMI', 'FM_DNGN1.HMI', 'FM_DNGN3.HMI', 'FDAY___D.HMI', 'FM_SUNNY.HMI', 'FM_RAIN.HMI',
         'FMOVER_S.HMI', 'FSNEAK2.HMI', 'FGOOD.HMI', 'FBAD.HMI', 'FM_SQR_2.HMI', '11FM.HMI', 'FCURSE.HMI',
         'FPALAC.HMI', 'FM_NITE3.HMI', '23FM.HMI', '17FM.HMI', '06FM.HMI', 'D7FM.HMI', '30FM.HMI',
         'D1.HMI', 'DUNGEON.HMI', 'SUNNYDAY.HMI', 'TAVERN.HMI']
NAME = 0x300000
MAX = int(sys.argv[3]) if len(sys.argv) > 3 else 400000
QUIET = 30000
EVENT = 0xA77EB    # A77EB: eax song, edx track, ebx status
SYSEX = 0xA80D1    # status F0h
JUMP = 0xB1437
total, jumps_total = 0, 0
for song in SONGS:
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    st = audiodpmi.install(e, d)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, v, u: 0, None, 1, 0, UC_X86_INS_OUT)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, u: 0, None, 1, 0, UC_X86_INS_IN)
    nib = {}
    events = set()     # (track, data pointer) reached
    tracks = set()
    tick = [0]
    newest = [0]
    sysex = [0]
    jumps = []

    def onevent(uc, addr, size, u):
        track = uc.reg_read(UC_X86_REG_EDX)
        status = uc.reg_read(UC_X86_REG_EBX) & 0xFF
        nib[status >> 4] = nib.get(status >> 4, 0) + 1
        k = (track, e.u32(track + 0x5b))
        if k not in events:
            events.add(k)
            newest[0] = tick[0]
        tracks.add(track)

    def onsysex(uc, addr, size, u):
        sysex[0] += 1

    e.uc.hook_add(UC_HOOK_CODE, onevent, None, EVENT, EVENT)
    e.uc.hook_add(UC_HOOK_CODE, onsysex, None, SYSEX, SYSEX)
    e.uc.hook_add(UC_HOOK_CODE, lambda uc, a, s, u: jumps.append(tick[0]), None, JUMP, JUMP)
    e.call(0x11016, stack=(0xFFFFFFFF, 0xA009), budget=500_000_000)
    e.w32(0x18dc64, 0x800)
    e.call(0xa1d3c, eax=0x7f)
    e.write(NAME, b'ARENA2\\MIDI.BSA\0')
    e.w32(0x1a3f44, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    e.write(NAME + 0x20, song.encode() + b'\0')
    handle = e.call(0x11870, stack=(NAME + 0x20,), budget=50_000_000)
    hdr = e.u32(0x18baa0 + 4 * handle)
    ntracks = e.u16(hdr + 0xe4)
    e.call(0xa27a0, eax=handle)
    while tick[0] < MAX and not (events and tick[0] - newest[0] >= QUIET):
        audiodpmi.raise_irq(e, st, 8)
        tick[0] += 1
    total += sysex[0]
    jumps_total += len(jumps)
    print('%s | %d | %d | %d/%d | %s | %d | %d%s' % (
        song, tick[0], newest[0], len(tracks), ntracks, ' '.join('%Xx:%d' % kv for kv in sorted(nib.items())),
        sysex[0], len(jumps), ' (first %d)' % jumps[0] if jumps else ''), flush=True)
    e.close()
print('sysex %d, B1437 %d' % (total, jumps_total))
