# 10. Sound

**Status:** Not built.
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
- Windows: `Beep`, `MessageBeep`, `PlaySound`, and the `waveOut` functions.
- DOS: the PC speaker.

## Out of scope

- Recording, and sound cards in real PCs. Spec 45, which also has the mixer and PulseAudio's protocol.
- Linux's modern sound interface (ALSA's device files under `/dev/snd`) and the sound
  servers built on it. Stage 5 says what it would take. Until then most Linux programs stay
  silent, and that is stated plainly in `docs/STATUS.md`.
- DirectSound, XAudio2, WASAPI. They sit behind Windows' component system, which AXIOM does
  not have. Spec 33 describes it; they can follow once both are built.
- Sound Blaster for DOS: spec 16. AdLib (FM): spec 83, stage 4.
- MIDI.

## Design

**The kernel mixes; programs write plain samples.** The kernel keeps one output stream at
48000 Hz, two channels, signed 16-bit. Each open of `/dev/dsp` is one voice with its own
format and its own queue. Each time the card wants more, the kernel converts every voice to
the output format, adds them with clipping, and hands the result over.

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
| `system/kernel/src/snd.rs` | **new**. Card driver, voices, the mixer |
| `system/kernel/src/dev.rs` | `snd::init()`, `snd::poll()`. Add `dev::poll()`, called in the main loop before `task::run_all()`, if it isn't there yet |
| `system/kernel/src/fs.rs` | `Dev::Dsp`; `/dev/dsp` in `fs::init`; `What::Voice(Rc<snd::Voice>)` with arms in `writable`, `write` (read answers 22) |
| `system/kernel/src/sys.rs` | `open` makes a voice; `ioctl` handles the requests below |
| `src/lib.rs` | Add `-audiodev <backend>,id=a0` and `-device virtio-sound-pci,audiodev=a0`. Backend: `wav` with a path for tests; for `cargo run`, the first of `pipewire`, `pa`, `alsa`, `sdl` that `qemu-system-x86_64 -audiodev help` lists, else `none` |
| `system/userland/src/bin/winrun/sound.rs` | **new**. `winmm` playing functions and `Beep`. Remove `MessageBeep` from `gui.rs` |
| `system/userland/src/bin/dosrun/main.rs` | Ports `0x42`, `0x43`, `0x61` in `port_out` and `port_in`; a speaker voice |
| `system/userland/src/bin/shell.rs` | A `beep` builtin, in `builtin` and `HELP` |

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

Check every number above against section 5.14 of the virtio specification before coding. If
the card or the output stream is missing, log `[axiom] no sound card` and make `/dev/dsp`
accept and discard writes at the right speed, so programs behave the same.

- Period: 10 ms, 1920 bytes. Keep four periods queued. `snd::poll()` refills as the device
  returns them.
- Buffers are driver-owned pages (spec 01). Nothing a program wrote is given to the card
  directly.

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
| `0xC0045004` | block size | writes 4096 |
| `0x8010500C` | space | writes `{ fragments i32, total i32, size i32, bytes i32 }` |

- `write` queues bytes and waits (`Open::wait`) while the voice holds more than half a second
  of sound; with the non-blocking flag it answers 11. Check the buffer with `mem::still`
  after waiting.
- Closing waits for nothing: queued sound keeps playing to its end, then the voice goes.
- At most 32 voices; opening one more answers 16.
- Mixing: for each output frame, each voice contributes its current sample, converted (8-bit
  to 16-bit by `(v - 128) << 8`; one channel to two by copying) and stepped by
  `voice_rate / 48000` in 16.16 fixed point with linear blending. Sum in `i32`, clamp to
  `i16`.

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

1. **Card and one tone.** With the `fw_cfg` entry `opt/axiom/tone` present, the kernel plays
   440 Hz for one second at start.
2. **`/dev/dsp`, voices, mixing, the shell's `beep`.**
3. **Windows.** `Beep`, `MessageBeep`, `PlaySound`, then `waveOut`.
4. **DOS speaker.**
5. **Later: ALSA's device files**, so that unmodified Linux programs make sound:
   `/dev/snd/controlC0` and `/dev/snd/pcmC0D0p`, the parameter-negotiation calls, and
   `write`-style playing. Write it as its own spec; decide then whether to serve it in the
   kernel or by a small sound server over spec 03's sockets.

## Done when

- The test below finds the tone in the file QEMU wrote.
- Two programs playing at once are both heard (two tones, both found).
- Wine's or another outside Windows program with sounds is heard. A person has to listen;
  record who checked and with what in `docs/STATUS.md`.
- With no sound card, every sound-using sample still runs and ends at the same time.

## Tests

- New test `a_tone_reaches_the_speaker` in `tests/axiom.rs`: start with
  `-audiodev wav,id=a0,path=<temp>.wav`, script `beep 440 500; beep 880 500`. After
  power-off read the WAV on this computer and count zero crossings in each half: near 440
  and 880 per second, within 5 percent. Skip with a printed line when
  `qemu-system-x86_64 -device help` lacks `virtio-sound-pci`.
- Mixing: `beep 440 500 & beep 1000 500; wait`. A small discrete Fourier sum at 440 and
  1000 Hz in the test finds both well above the level at 700 Hz.
- `attack`: each `/dev/dsp` request with its argument at a kernel address; `write` from a
  kernel address; `write` of `1 << 40` bytes.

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
