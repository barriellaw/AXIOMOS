# 10. Sound

**Status:** Stages 1 and 2 built 2026-12-29: the card, `/dev/dsp` and `beep`. Stages 3 to 5 aren't.
**Needs first:** 01 (devices).
**Needed by:** 16 (DOS sound).

## Why

Sixth on the owner's list. AXIOM is silent:

- No sound device code exists in the kernel, and `axiom_host::computer` asks QEMU for no
  sound card.
- `winrun/gui.rs` line 445: `MessageBeep` answers 1 and does nothing. `winmm` is in
  `BUILT_IN` but holds no playing functions.
- `dosrun/main.rs` `port_out` ignores every port except the palette's; `port_in` answers
  `0x20` for port `0x61`. The PC speaker is not modelled.

## In scope

- A driver for the virtio sound card, playing only.
- Mixing several programs' sound into one stream.
- A simple device file, `/dev/dsp`, that programs write samples to.
- Linux programs that play sound, through QEMU's card (stage 5, decided by the owner on 2026-12-29).
- Windows: `Beep`, `MessageBeep`, `PlaySound`, and the `waveOut` functions.
- DOS: the PC speaker.

## Out of scope

- Recording, and sound cards in real PCs. Spec 45, which also has the mixer and PulseAudio's protocol.
- DirectSound, XAudio2, WASAPI. They sit behind Windows' component system, which AXIOM does
  not have. Spec 33 describes it; they can follow once both are built.
- Sound Blaster for DOS: spec 16. AdLib (FM): spec 83, stage 4.
- MIDI.

## Design

**The kernel mixes; programs write plain samples.** The kernel keeps one output stream at
48000 Hz, two channels, signed 16-bit. Each open of `/dev/dsp` is one voice with its own format.
**What a program writes is converted at once, in `write`,** and a voice's queue holds only the output
format: half a second, 96,000 bytes, asked for when the voice is made (`mem::tight` first, error 12). So
mixing is one bounded sum, a new rate or format only counts for what is written after it, and nothing
a program chose makes the mixer's work longer.

**One mixer, two clocks.** The same function takes the next 10 ms from every voice. The card asks for it by giving a
piece back; without a card, with one that went silent, or in a safe start, the time does (`arch::now_ns`).
Programs take equally long either way.

**When nobody plays, nothing is sent.** The stream is started with the first sound and never stopped: QEMU's card goes on
where it was when pieces come again (tried with 8.2.2). A stopped stream keeps its pieces until it is released, so
nothing may wait for them after a stop.

**It stays the simple one.** Spec 45 puts a mixer into a program, `/axiom/sound`, that owns recording, real cards and what
Linux's sound servers offer. It can sit on one voice of this one. Nothing beyond this page is added here.

**Use the oldest, simplest program interface first.** `/dev/dsp` is "write bytes, set rate
with a control call". AXIOM's own translators can use it at once, which is where the sound
people will actually hear comes from: Windows and DOS programs.

Turned down as the first step: ALSA's kernel interface. It is what Linux programs expect,
but it is some forty control calls with negotiated parameter ranges, and nothing AXIOM runs
today needs it.

**No floating point in the kernel.** Rate conversion is linear, in fixed point.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/snd.rs` | **new**. The card, `/dev/dsp`'s voices, the clock without a card |
| `system/kernel/src/snd/mix.rs` | **new**. Converting and mixing. Imports nothing from the kernel; `tests/sound.rs` uses it without QEMU |
| `system/kernel/src/dev.rs` | `snd::init()`, not in a safe start; `snd::poll()` in `dev::poll` |
| `system/kernel/src/task.rs` | `run_all` calls `snd::poll()` between two turns too, after `CUR` is empty again |
| `system/kernel/src/blk.rs`, `save/mod.rs` | `snd::poll()` while the disk writes or flushes, and while `save` adds up a large file. **Never while something is read:** `Queue::send` asks for memory, and `lazy` may hold on to what that takes back |
| `system/kernel/src/fs.rs` | `Dev::Dsp`; `/dev/dsp` in `fs::init`; `What::Voice(Rc<snd::Voice>)` with arms in `writable`, `write`, `Drop for Open` (read answers 22) |
| `system/kernel/src/wait.rs` | `ready`, `waitable`, and `arrivals`: a count raised whenever a voice gets room, or edge-triggered epoll hangs |
| `system/kernel/src/sys.rs` | `open` makes a voice, after `room_for(1)`; `ioctl` handles the requests below; `meta_open`: a character device, 14:3 |
| `src/lib.rs` | `-audiodev <backend>,id=a0` and `-device virtio-sound-pci,audiodev=a0,streams=1`. **`streams=1`:** the default, 2, opens a recording voice on this computer, probably its microphone. Scripts and tests get no card unless they ask |
| `src/main.rs` | For `cargo run`, the first of `pipewire`, `pa`, `alsa`, `sdl` with which QEMU really starts: `-audiodev help` lists what was compiled in, and one whose server isn't there ends QEMU. Tried with the device, no disk, and `quit` on its monitor. None: `none` |
| `system/userland/src/bin/winrun/sound.rs` | **new**. `winmm` playing functions and `Beep`. Remove `MessageBeep` from `gui.rs` |
| `system/userland/src/bin/dosrun/main.rs` | Ports `0x42`, `0x43`, `0x61` in `port_out` and `port_in`; a speaker voice |
| `system/userland/src/bin/beep.rs` | **new**. `beep [HERTZ [MILLISECONDS]]`. A program, because AXIOM's shell runs only programs behind (`&`). In `/axiom`, with a link in `/bin`, not in `/programs`, whose lines the menu's tests count |
| `system/userland/src/bin/shell.rs` | `beep` in `HELP` |

## Contracts

### The card

virtio kind 25 (device number `0x1059`). Queue 0 control, 1 events, 2 playing, 3 recording.
Its own configuration block: `{ jacks u32, streams u32, channel_maps u32 }`.

Control requests are sent on queue 0 as a request part and a reply part the device writes.
The reply starts with a `u32` status; `0x8000` means it worked.

| Code | Request | Body after `{ code u32 }` |
|---|---|---|
| `0x0100` | stream information | `{ first u32, count u32, size u32 }`; reply is `count` records of `size` bytes |
| `0x0101` | set parameters | `{ stream u32, buffer_bytes u32, period_bytes u32, features u32, channels u8, format u8, rate u8, pad u8 }` |
| `0x0102` | prepare | `{ stream u32 }` |
| `0x0104` | start | `{ stream u32 }` |
| `0x0105` | stop | `{ stream u32 }` |
| `0x0103` | release | `{ stream u32 }` |

Format 5 is signed 16-bit little-endian. Rate 7 is 48000 Hz. Use the first stream whose
information says its direction is output (direction byte 0).

Sound goes on queue 2, one request per period: `{ stream u32 }`, then the samples, then a
reply part `{ status u32, latency u32 }`.

Checked on 2026-12-29 against `/usr/include/linux/virtio_snd.h` and QEMU 8.2.2. Of the stream information (32 bytes): formats
`u64` at 8, rates `u64` at 16, direction `u8` at 24, fewest and most channels at 25 and 26. If the card, the output stream, format 5, rate 7 or
two channels are missing, log `[axiom] no sound card`; `/dev/dsp` works by the clock.

- A piece is 10 ms, 1920 bytes. `period_bytes` 1920, `buffer_bytes` as many as are kept queued. QEMU gives one back about every 10 ms, the
  first two together, sometimes two at once.
- **Six are queued,** which is 60 ms of delay. Four ran dry when refilled every 35 ms and not at 22. Measured between two calls of `snd::poll`: 5 ms beside ten programs that never rest, 31 while 120 MB
  are read and copied, 37 while they are saved (144 before `save` and `blk` called it).
- Control requests are only sent at the start and with the first sound, and wait 1 second at most, as `random.rs` does (`ps2::listen`). If the card has pieces and
  gives none back for 500 ms, it counts as gone: one line in the log, reset, and on by the clock. A bad status in an answer is ignored.
- Running dry while a voice still has sound is counted, and said in the log once and when the computer turns off. **No file QEMU writes shows it:** a starved
  run is only shorter, without a gap.
- Pieces are the driver's own pages (spec 01). Nothing a program wrote is given to the card directly.

### `/dev/dsp`

A voice starts as 8000 Hz, one channel, unsigned 8-bit, the historical default.

| Request | Name | Argument (an `i32` read and written back) |
|---|---|---|
| `0x5000` | reset | none; drops queued sound |
| `0x5001` | sync | none; waits until queued sound has played |
| `0xC0045002` | rate | 4000 to 192000; others clamp |
| `0xC0045003` | stereo | 0 or 1 |
| `0xC0045005` | format | 8 unsigned 8-bit, 16 signed 16-bit little-endian. Others: write back 16 |
| `0xC0045006` | channels | 1 or 2 |
| `0xC0045004` | block size | the block below |
| `0x8010500C` | space | writes `{ blocks free i32, blocks i32, size of one i32, bytes free i32 }`, in the voice's own format |
| `0x80045017` | delay | bytes, in the voice's own format, that were written and not heard yet, the card's pieces included |
| `0x8004500B` | formats | writes `0x18`: 8 and 16 |
| `0xC004500A` | fragments | read and ignored: the blocks stay as they are |
| `0x5008`, `0x500E` | post, don't wait | nothing; sets the non-blocking flag |

Numbers from `/usr/include/linux/soundcard.h`. Anything else answers 22.

- A block is the largest power of two up to an eighth of the queue, at least 256 bytes. (4096 was more than the whole queue at 8000 Hz.)
- `write` converts what fits, then waits (`Open::wait`) for room and goes on; with the non-blocking flag it answers how much it took, or 11. After a signal it answers what it
  took, or 4. After each wait the buffer is checked with `mem::still`. Bytes that aren't a whole frame yet stay in the voice for the next write. Nothing
  is ever copied before there is room for it.
- Opened only for reading, it answers 19: there is nothing to record with.
- `sync` waits until the voice is empty, the pieces at the card at that moment came back, and 30 ms more. A signal ends it (4). Without a card the clock ends it.
- Closing waits for nothing: queued sound keeps playing to its end, then the voice goes. The same when a program is closed.
- At most 32 voices, and 8 for one program; one more answers 16. One that was closed counts until it is silent.
- After `fork` both have the same voice, as with any open file.
- Converting: a step of `rate << 16 / 48000` in `u64`; the place between two frames is kept from write to write; blended in `i64`. 8-bit to 16-bit by `(v - 128) << 8`; one channel to
  two by copying. Mixing: a sum in `i32`, held to `i16`.
- Turning off doesn't wait for sound. `beep` and the translators use `sync`.

### Windows

In `sound.rs`, written against `/dev/dsp`:

- `Beep(frequency, milliseconds)`: a square wave at one quarter volume. Returns when done.
- `MessageBeep(kind)`: an 880 Hz tone for 120 ms, without waiting.
- `PlaySoundA/W(name, module, flags)`, `sndPlaySoundA/W`: a WAV file by path, or from memory
  when flag `4` is set; flag `1` returns at once; flag `8` loops until called with a null
  name. Only uncompressed WAV (format tag 1). Anything else returns 0.
- `waveOutGetNumDevs` (1), `waveOutGetDevCapsA/W`, `waveOutOpen`, `waveOutPrepareHeader`,
  `waveOutUnprepareHeader`, `waveOutWrite`, `waveOutReset`, `waveOutPause`,
  `waveOutRestart`, `waveOutClose`, `waveOutGetPosition`, `waveOutSetVolume`,
  `waveOutGetVolume`. A device handle owns one `/dev/dsp` file and one thread that writes
  queued headers in order, sets the "done" flag (bit 0) in each, and tells the program in the
  way `waveOutOpen` asked for: a callback function, a window message (`0x3BD` for done), or
  an event.

### DOS speaker

Port `0x43` with value `0xB6` then two writes to `0x42` set a divisor; the tone is
`1193182 / divisor` Hz. Bits 0 and 1 of port `0x61` both set mean the speaker is on.
`port_in(0x61)` returns the last value written with bit 5 toggling as now. While on, `dosrun`
writes a square wave to its voice in step with its own clock.

## Stages

1. **Card and one tone.** With the `fw_cfg` entry `opt/axiom/tone` present, the kernel plays 440 Hz for one second at the start, through the
   same `snd::poll` as everything later, and turns off. The longest time between two polls is measured beside ten busy programs, a large save and a big program that starts.
2. **`/dev/dsp`, voices, mixing, the shell's `beep`.**
3. **Windows.** `Beep`, `MessageBeep`, `PlaySound`, then `waveOut`.
4. **DOS speaker.**
5. **Linux programs.** The part of spec 45 that plays through QEMU's card, without USB or a real PC. Not planned yet: whether it is ALSA's device files in the kernel or
   45's `/axiom/sound` over a local socket is decided in a commit of its own before it is built, with the programs that must then be heard named.
   Until it is built, most Linux programs stay silent, and `docs/STATUS.md` says so.

## Done when

- The test below finds the tone in the file QEMU wrote.
- Two programs playing at once are both heard (two tones, both found).
- Wine's or another outside Windows program with sounds is heard. A person has to listen;
  record who checked and with what in `docs/STATUS.md`.
- With no sound card, every sound-using sample still runs and ends at the same time.

## Tests

Sound is written with `-audiodev wav,id=a0,path=<temp>.wav,out.frequency=48000` (44100 is QEMU's own choice otherwise). The file has no silence for times when nothing was
sent. Every test skips with a printed line when `qemu-system-x86_64 -device help` lacks `virtio-sound-pci`, and `AXIOM_NO_SKIP=1` makes that a failure.

- `a_tone_reaches_the_speaker`: stage 1's tone. 440 upward crossings of zero in a second, within 1 in 50 (440 Hz crosses 880 times, up and down); a second long; its peak; both channels alike.
- `beep 440 500; beep 880 500`: leading silence cut, then each half by itself.
- Mixing: a tone behind, and a longer one in front. In one stretch where both play, a discrete Fourier sum finds both, well above the level at 700 Hz.
- **Not dry:** a tone beside ten busy programs. The log's count stays small, and is clearly larger when `run_all` doesn't call `snd::poll`. Not exactly 0: the computer under QEMU may be busy too.
- Without a card, and with one that never answers: `beep 440 500` takes half a second, and AXIOM starts and turns off.
- `tests/sound.rs`, without QEMU: rates 4000 and 192000, all formats, odd lengths, cut at every byte, a format changed with sound queued, 32 voices at their loudest.
- `attack`: each request with its argument at a kernel address; `write` from one; `write` of `1 << 40` bytes; a 9th voice of one program and a 33rd of all; `fork` while
  writing; stopped and killed while waiting.
- Stages 3 and 4: a Windows and a DOS sample through the same file, and each once by the clock without a card. **Their contracts above haven't been mended yet**: before stage 3.

## Open questions

- **Which QEMU versions have `virtio-sound-pci`?** It is recent. Default: when it is missing,
  `cargo run` starts without sound and says so once:
  `This computer's QEMU has no sound card AXIOM can use, so AXIOM will be silent.`
- **Volume control.** Default: one system volume in the kernel, 0 to 100, shown in spec 14's
  Settings when that exists; `waveOutSetVolume` sets the voice's own.

## Documents to write from

- virtio 1.2, section 5.14 (sound device).
- The Open Sound System programmer's guide for the `/dev/dsp` requests.
- Microsoft's documentation for `Beep`, `PlaySound` and the waveform-audio functions; the
  RIFF WAVE format description.
