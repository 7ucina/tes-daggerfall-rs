"""sound.c's music under the original, op by op: the target for the port
of 11870 (sosez.c, a song from MIDI.BSA) and of SOS's stop A2857 (9E61A,
AC0ED, A067D), unload A0517, done A2941 and volumes A1D3C/A1A2B, driven
through sound.rs's ported 6974E (play by name), 697E3 (stop), 698EC
(again when done) and 698AF (volume), with timer interrupts between.

Per run (3 seeds' worth: argv[3] the first seed, argv[4] the ops per
run, the last a stop): a fresh boot; 11016 with no digital device and MIDI A009h (as
gen_audioopl), 18DC64 = 800h, A1D3C(7Fh), MIDI.BSA opened at [1A3F44];
music on ([1A3F5D] = 1) and the MIDI id [18DD54] = A009h, as 68A1D and
the configuration leave them. Then `ops` operations from the seed.

Lines: `run SEED | init | dev chan pit bsa | slots` (the start state a
port plants, as gen_audioseq's), then per op: `op ARGS | eax (0: the
four are void) | messages
(count:fnv, each as 3 bytes and the length) | allocations (A10A8 from
A00AF or A5F87: size:result, comma separated, - none) | frees (A117E:
ptr; A5FED's own first as uPTR:SIZE) | fnv of the state`: the timer arrays 18B5B4..18B740, the song
table 18BAA0..18BB28, the lock list, the device's channel records, the
sosez/sound.c words 18DC34, 1A3F30, 1A3F48, 1A3F4C, 1A3F5D and the name
1A3F50 (13), and the current song (its bytes, note list, channel table)
while [1A3F48] holds a buffer and its slot is loaded.

A fourth, aimed run follows the three (seed0 + 3; its ops from AIMED):
what audio-5's mutation check found the game's sound.c never reaches,
since it stops a song only through 697E3, which unloads it at once.
`sstop` is SOS's stop A2857 alone (the song stays loaded, so the rewind
after the stop, the flag clear and the note list are seen), `sdone` is
A2941 (eax: 1 not playing), and `again` (698EC) then starts the stopped
song. `hold N` takes the first N channel records (+1 bit 80h) at priority
0 (+10h), their held group pointed at an empty one at HOLD, so a song's
tracks find no record free: they are queued on the lock list (A7416)
and steal one another's, and the stop's AC0ED takes them off it. `pend`
puts a note-off entry on the playing song's list (A77EB's 90h: the first
free entry of the note list, at the list's tail) keyed FEh, a device and
channel no track has, for 10000h ticks: the stop's notes off (6Ch)
leave it, so the rewind's +FCh/+100h clears and the note list's fill
are what remove it.

A fifth run (seed0 + 4; its ops from STEAL) reaches lock()'s steal
branch (AB7B7, from AB9xx on), which no song in MIDI.BSA does: every
track of all 131 starts at priority 9 (+77h), every channel record at 9
(+10h), and no song has a priority (B0h 6Bh) or hold (6Ah) controller,
so no record is ever above a track's priority and the hold bit is never
set. `prio P` sets the first record a song's group holds (+1 bit 80h,
not the HOLD group) to priority P and the group's tracks' +77h with it,
as a 6Bh would; `lock` calls AB7B7 (eax) on the lock list's head as it
stands, `pop` takes the head off first (as A74BB: the link and +20h bit
20h) and then calls it; `grip` sets the head group's hold bit (its first
track's +21h bit 4), as a 6Ah would (`ungrip` clears it). eax is AB7B7's.
A sixth run (seed0 + 5; STEAL2) plays TAVERN.HMI, whose groups hold two
tracks each (so the steal's loop over the taker's group sets a second
track), with the records poked: `rprio I P` sets record I's priority,
`rbit I` its hold bit (+1 bit 4), `hprio P` every HOLD record's
priority. That orders the candidates so each of the two searches picks
other than its first or last match: the highest above the track (not a
held one), and with the group held the last at or below 9."""
import os
import random
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import audiodpmi  # noqa: E402
import dos  # noqa: E402
import emu  # noqa: E402
from fill import fnv  # noqa: E402
from unicorn import UC_HOOK_CODE, UC_HOOK_INSN  # noqa: E402
from unicorn.x86_const import UC_X86_INS_IN, UC_X86_INS_OUT, UC_X86_REG_ESP  # noqa: E402

seed0 = int(sys.argv[3]) if len(sys.argv) > 3 else 1
nops = int(sys.argv[4]) if len(sys.argv) > 4 else 60
SONGS = ['D1FM.HMI', 'FM_DNGN1.HMI', 'FDAY___D.HMI', 'FM_SUNNY.HMI', 'FM_RAIN.HMI', 'FSNEAK2.HMI',
         'FGOOD.HMI', 'FBAD.HMI', '11FM.HMI', 'FPALAC.HMI', 'FM_NITE3.HMI', 'D1.HMI', 'TAVERN.HMI',
         'd7fm.hmi', 'Fm_Sqr_2.hmi']
NAME = 0x300000
SEND = 0x1001000 + 0x68B
HOLD = 0x300100
# the aimed run's ops ('hold N' takes the records but the last N)
AIMED = ('play FM_SUNNY.HMI', 'irq 28', 'pend', 'irq 4', 'sstop', 'sdone', 'sstop', 'again', 'irq 1e', 'sdone', 'sstop',
         'irq 5', 'again', 'irq 40', 'sstop', 'irq 3',
         'hold 3', 'play D1FM.HMI', 'irq 3c', 'sdone', 'pend', 'pend', 'sstop', 'sdone', 'again', 'irq 28', 'volume 40',
         'irq 14', 'sstop', 'irq 2', 'again', 'irq 64',
         'hold 1', 'play FBAD.HMI', 'irq 80', 'sstop', 'again', 'irq a', 'volume 7f',
         'hold 5', 'play FM_DNGN1.HMI', 'irq 50', 'sstop', 'sdone', 'again', 'irq 32', 'stop')
# the fifth run's ops: lock()'s steal branch
STEAL = ('hold 1', 'play D1FM.HMI', 'irq 3c', 'prio 40', 'pop', 'irq 28', 'grip', 'pop', 'irq 14',
         'prio 40', 'lock', 'irq 1e', 'grip', 'lock', 'pop', 'irq 10', 'prio 7', 'pop', 'lock', 'irq 8', 'stop')
# the sixth run's: a song whose groups hold two tracks, records poked
STEAL2 = ('hold 2', 'play TAVERN.HMI', 'irq 3c', 'rprio 0 30', 'rprio 1 20', 'rprio 2 50', 'rbit 2', 'pop',
          'irq 20', 'grip', 'hprio 50', 'rprio 3 2', 'rbit 3', 'pop', 'irq 20', 'ungrip', 'hprio 0', 'pop',
          'irq 10', 'stop')
EXTRA = (AIMED, STEAL, STEAL2)


def state(e):
    b = e.read(0x18b5b4, 0x18c) + e.read(0x18baa0, 0x88) + e.read(0x18ba9c, 4)
    chan = e.u32(0x18c03c)
    b += e.read(chan, e.read(chan, 1)[0] * 0x24 + 1)
    for a, n in ((0x18dc34, 4), (0x1a3f30, 4), (0x1a3f48, 8), (0x1a3f5d, 1), (0x1a3f50, 13)):
        b += e.read(a, n)
    buf = e.u32(0x1a3f48)
    slot = e.u32(0x1a3f30)
    if buf not in (0, 0x97979797) and slot < 32 and e.u32(0x18baa0 + 4 * slot) == buf + 0x20:
        hdr = buf + 0x20
        b += e.read(hdr, e.u32(0x1a3f4c) - 0x20)
        b += e.read(e.u32(hdr + 0xde), (e.u16(hdr + 0xe2) & 0xFFFF) * 0x12)
        table = e.u32(hdr + 0xf8)
        b += e.read(table, e.read(table, 1)[0] * 5 + 1)
    if os.environ.get('SOSEZ_PARTS'):
        print('parts timer %08x songs %08x song %08x' % (fnv(e.read(0x18b5b4, 0x18c)), fnv(e.read(0x18baa0, 0x88)),
              fnv(e.read(buf + 0x20, 0x140)) if buf not in (0, 0x97979797) else 0), file=sys.stderr)
        for a in (0x18dc34, 0x1a3f30, 0x1a3f48, 0x1a3f4c, 0x18bb24):
            print('  %x=%x' % (a, e.u32(a)), file=sys.stderr)
        if buf not in (0, 0x97979797):
            print('  hdr ' + e.read(buf + 0x20, 0x140).hex(), file=sys.stderr)
    return fnv(b)


for run in range(3 + len(EXTRA)):
    seed = seed0 + run
    rng = random.Random(seed)
    e, d, _, _ = dos.boot(sys.argv[1], sys.argv[2], ['Z.CFG'])
    st = audiodpmi.install(e, d)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, v, u: 0, None, 1, 0, UC_X86_INS_OUT)
    e.uc.hook_add(UC_HOOK_INSN, lambda uc, p, s, u: 0, None, 1, 0, UC_X86_INS_IN)
    log = {'msgs': [], 'allocs': [], 'frees': [], 'size': None, 'on': False}

    def onsend(uc, addr, size, u):
        if not log['on']:
            return
        esp = uc.reg_read(UC_X86_REG_ESP)
        off, sel = struct.unpack('<II', e.read(esp + 8, 8))
        raw = e.read(emu.GDT + (sel & ~7), 8)
        base = raw[2] | (raw[3] << 8) | (raw[4] << 16) | (raw[7] << 24)
        log['msgs'].append(bytes(e.read(base + off, 3)) + bytes([e.u32(esp + 16) & 0xFF]))

    def oncall(uc, addr, size, u):
        if log['on']:
            log['size'] = e.reg('eax')

    def onret(uc, addr, size, u):
        if log['on']:
            log['allocs'].append('%x:%x' % (log['size'], e.reg('eax')))

    def onfree(uc, addr, size, u):
        if log['on']:
            log['frees'].append('%x' % e.reg('eax'))

    e.uc.hook_add(UC_HOOK_CODE, onsend, None, SEND, SEND)
    for c, r in ((0xa00bf, 0xa00c4), (0xa5fb2, 0xa5fb7)):
        e.uc.hook_add(UC_HOOK_CODE, oncall, None, c, c)
        e.uc.hook_add(UC_HOOK_CODE, onret, None, r, r)
    e.uc.hook_add(UC_HOOK_CODE, onfree, None, 0xa117e, 0xa117e)

    def onunlock(uc, addr, size, u):
        if log['on']:
            log['frees'].append('u%x:%x' % (e.reg('eax'), e.reg('edx')))

    e.uc.hook_add(UC_HOOK_CODE, onunlock, None, 0xa5fed, 0xa5fed)
    init = e.call(0x11016, stack=(0xFFFFFFFF, 0xA009), budget=500_000_000)
    e.w32(0x18dc64, 0x800)
    e.call(0xa1d3c, eax=0x7f)
    e.write(NAME, b'ARENA2\\MIDI.BSA\0')
    e.w32(0x1a3f44, e.call(0x12e04, eax=NAME, edx=0, ebx=0))
    e.w8(0x1a3f5d, 1)
    e.w32(0x18dd54, 0xA009)
    slots = []
    for i in range(16):
        if e.u32(0x18b5bc + 4 * i):
            slots.append('%x:%x:%x:%x:%x:%x' % (i, e.u32(0x18b5bc + 4 * i), e.u32(0x18b5fc + 4 * i),
                                                e.u32(0x18b63c + 4 * i), e.u32(0x18b67c + 4 * i),
                                                e.u32(0x18b6bc + 4 * i)))
    print('run %d | %x | dev=%x chan=%x pit=%x bsa=%x | %s' % (
        seed, init, e.u32(0x18c038), e.u32(0x18c03c), e.u32(0x18b5b8), e.u32(0x1a3f44), ','.join(slots) or '-'))
    current = None
    for k in range(nops if run < 3 else len(EXTRA[run - 3])):
        r = rng.random()
        log.update(msgs=[], allocs=[], frees=[], on=True)
        if run >= 3:
            op = EXTRA[run - 3][k]
            w = op.split(' ')
            eax = 0
            if w[0] == 'hold':
                chan = e.u32(0x18c03c)
                n = e.read(chan, 1)[0]
                e.write(HOLD, b'\0')
                for i in range(n - int(w[1], 16)):
                    rec = chan + 1 + i * 0x24
                    e.write(rec + 1, bytes([e.read(rec + 1, 1)[0] | 0x80]))
                    e.w32(rec + 0x10, 0)
                    e.w32(rec + 0x20, HOLD)
            elif w[0] == 'prio':
                chan = e.u32(0x18c03c)
                for i in range(e.read(chan, 1)[0]):
                    rec = chan + 1 + i * 0x24
                    if e.read(rec + 1, 1)[0] & 0x80 and e.u32(rec + 0x20) != HOLD:
                        p = int(w[1], 16)
                        e.w32(rec + 0x10, p)
                        group = e.u32(rec + 0x20)
                        for j in range(e.read(group, 1)[0]):
                            u = e.u32(group + 1 + j * 4)
                            e.write(u + 0x77, struct.pack('<H', p))
                        break
            elif w[0] in ('lock', 'pop'):
                t = e.u32(0x18ba9c)
                if w[0] == 'pop' and t:
                    e.w32(0x18ba9c, e.u32(t + 0x95))
                    e.write(t + 0x20, bytes([e.read(t + 0x20, 1)[0] & 0xDF]))
                eax = e.call(0xab7b7, eax=t, budget=20_000_000)
            elif w[0] in ('grip', 'ungrip'):
                t = e.u32(0x18ba9c)
                if t:
                    first = e.u32(t + 0x89)
                    b = e.read(first + 0x21, 1)[0]
                    e.write(first + 0x21, bytes([b | 4 if w[0] == 'grip' else b & 0xFB]))
            elif w[0] in ('rprio', 'rbit', 'hprio'):
                chan = e.u32(0x18c03c)
                for i in range(e.read(chan, 1)[0]):
                    rec = chan + 1 + i * 0x24
                    if w[0] == 'hprio' and e.u32(rec + 0x20) == HOLD:
                        e.w32(rec + 0x10, int(w[1], 16))
                    elif w[0] != 'hprio' and i == int(w[1], 16):
                        if w[0] == 'rprio':
                            e.w32(rec + 0x10, int(w[2], 16))
                        else:
                            e.write(rec + 1, bytes([e.read(rec + 1, 1)[0] | 4]))
            elif w[0] == 'pend':
                song = e.u32(0x18baa0 + 4 * e.u32(0x1a3f30))
                notes = e.u32(song + 0xde)
                i = 0
                while e.read(notes + i * 0x12 + 9, 1)[0] != 0xFF:
                    i += 1
                ent = notes + i * 0x12
                e.w32(ent, song)
                e.w32(ent + 4, e.u32(e.u32(song + 0xe8)))
                e.write(ent + 8, bytes([0xFE, 0x3C]))
                e.w32(ent + 0xa, 0x10000)
                e.w32(ent + 0xe, 0)
                if e.u32(song + 0x100) == 0:
                    e.w32(song + 0xfc, ent)
                else:
                    e.w32(e.u32(song + 0x100) + 0xe, ent)
                e.w32(song + 0x100, ent)
            elif w[0] == 'play':
                e.write(NAME + 0x20, w[1].encode() + b'\0')
                e.call(0x6974e, eax=NAME + 0x20, budget=60_000_000)
            elif w[0] == 'irq':
                for _ in range(int(w[1], 16)):
                    audiodpmi.raise_irq(e, st, 8)
            elif w[0] == 'sstop':
                eax = e.call(0xa2857, eax=e.u32(0x1a3f30), budget=20_000_000)
            elif w[0] == 'sdone':
                eax = e.call(0xa2941, eax=e.u32(0x1a3f30), budget=1_000_000)
            elif w[0] == 'again':
                e.call(0x698ec, budget=20_000_000)
            elif w[0] == 'volume':
                e.call(0x698af, eax=int(w[1], 16), budget=20_000_000)
            else:
                e.call(0x697e3, budget=20_000_000)
            log['on'] = False
            msgs = log['msgs']
            print('%s | %x | %x:%08x | %s | %s | %08x' % (
                op, eax, len(msgs), fnv(b''.join(msgs)), ','.join(log['allocs']) or '-',
                ','.join(log['frees']) or '-', state(e)))
            continue
        if k == nops - 1:
            # 697E3 last: once stopped, the next 6974E's own 697E3 would
            # size channel 0 (A277F) and fault, which the game never does
            # (it stops only at its shut-down)
            r = 0.7
        elif r >= 0.65 and r < 0.75:
            r = 0.4
        if r < 0.3 or current is None:
            # mostly a new song; sometimes the one playing again (a no-op)
            name = current if (current and rng.random() < 0.2) else rng.choice(SONGS)
            current = name
            e.write(NAME + 0x20, name.encode() + b'\0')
            op = 'play %s' % name
            e.call(0x6974e, eax=NAME + 0x20, budget=60_000_000)
        elif r < 0.65:
            n = rng.choice((1, 2, 3, rng.randrange(1, 200)))
            op = 'irq %x' % n
            for _ in range(n):
                audiodpmi.raise_irq(e, st, 8)
            eax = 0
        elif r < 0.75:
            op = 'stop'
            e.call(0x697e3, budget=20_000_000)
        elif r < 0.85:
            op = 'again'
            e.call(0x698ec, budget=20_000_000)
        else:
            v = rng.choice((0, 0x7f, rng.randrange(0x80), rng.randrange(0x100)))
            op = 'volume %x' % v
            e.call(0x698af, eax=v, budget=20_000_000)
        eax = 0  # the four are void
        log['on'] = False
        msgs = log['msgs']
        print('%s | %x | %x:%08x | %s | %s | %08x' % (
            op, eax, len(msgs), fnv(b''.join(msgs)), ','.join(log['allocs']) or '-',
            ','.join(log['frees']) or '-', state(e)))
    e.close()
