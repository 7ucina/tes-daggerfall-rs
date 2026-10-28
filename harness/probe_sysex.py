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
       probe_sysex.py FALL.EXE GAMEDIR --scan

--scan: every song in MIDI.BSA (the FM and General MIDI sets alike),
loaded by 11870 and started by A27A0 as below, then each track's stream
walked from where the start left it (+5Bh, running status +42h) the way
the tick reads it (src/sos.rs's tick and event): a status byte when the
byte is 80h or more, else the running one; 9xh has+2 and a duration
(varlen), Ax/Bx/Exh has+2, Cx/Dxh has+1, F0h a dword length and its
bytes, FEh by marker (10h: [p+4]+9, 11h/15h: 8, 12h/14h/16h: 4, 13h:
0Ch), then the delta (varlen) - to the track's FFh 2Fh. Any other status
(8xh, F1h..FDh, FFh but 2Fh, an unknown marker) or a walk leaving the
song stops that track and counts as bad. Every track is read, whatever
device it is for. Line per song: song | tracks | events | sysex events
| bad walks; the last line: the totals.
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


def varlen_at(e, p):
    n = 0
    while e.u8(p + n) & 0x80:
        n += 1
    return n + 1


def scan():
    bsa = open(os.path.join(sys.argv[2], 'ARENA2', 'MIDI.BSA'), 'rb').read()
    count = int.from_bytes(bsa[:2], 'little')
    names = [bsa[len(bsa) - count * 0x12 + i * 0x12:][:0xE].split(b'\0')[0].decode() for i in range(count)]
    sums = [0, 0, 0, 0]
    for song in names:
        e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
        audiodpmi.install(e, d)
        e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, v, u: 0, None, 1, 0, UC_X86_INS_OUT)
        e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, u: 0, None, 1, 0, UC_X86_INS_IN)
        e.call(0x11016, stack=(0xFFFFFFFF, 0xA009), budget=500_000_000)
        e.w32(0x18dc64, 0x800)
        e.call(0xa1d3c, eax=0x7f)
        e.write(NAME, b'ARENA2\\MIDI.BSA\0')
        e.w32(0x1a3f44, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
        e.write(NAME + 0x20, song.encode() + b'\0')
        handle = e.call(0x11870, stack=(NAME + 0x20,), budget=50_000_000)
        hdr = e.u32(0x18baa0 + 4 * handle)
        size = e.u32(0x1a3f4c) - 0x20
        e.call(0xa27a0, eax=handle)
        ntracks = e.u16(hdr + 0xe4)
        events = sysex = bad = 0
        for i in range(ntracks):
            t = e.u32(e.u32(hdr + 0xe8) + 4 * i)
            p, running = e.u32(t + 0x5b), e.u8(t + 0x42)
            while True:
                if not hdr <= p < hdr + size:
                    bad += 1
                    break
                has = 1 if e.u8(p) >= 0x80 else 0
                status = e.u8(p) if has else running
                running = status
                d1 = e.u8(p + has)
                kind = status & 0xF0
                events += 1
                if kind == 0x90:
                    p += has + 2
                    p += varlen_at(e, p)
                elif kind in (0xA0, 0xB0, 0xE0):
                    p += has + 2
                elif kind in (0xC0, 0xD0):
                    p += has + 1
                elif status == 0xF0:
                    sysex += 1
                    p += e.u32(p + has) + has + 4
                elif status == 0xFE and 0x10 <= d1 <= 0x16:
                    p += {0x10: e.u8(p + 4) + 9, 0x11: 8, 0x15: 8, 0x13: 0xC}.get(d1, 4)
                elif status == 0xFF and d1 == 0x2F:
                    break
                else:
                    bad += 1
                    print('  bad: track %d at +%x status %x %x' % (i, p - hdr, status, d1), flush=True)
                    break
                p += varlen_at(e, p)
        for j, v in enumerate((ntracks, events, sysex, bad)):
            sums[j] += v
        print('%s | %d | %d | %d | %d' % (song, ntracks, events, sysex, bad), flush=True)
        e.close()
    print('songs %d, tracks %d, events %d, sysex %d, bad %d' % (len(names), *sums))


if len(sys.argv) > 3 and sys.argv[3] == '--scan':
    scan()
    sys.exit()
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
