# 10. Sound

**Status:** Built 2026-12-29: the card, `/dev/dsp` and `beep`, Windows programs, the DOS speaker, and Linux programs that use ALSA or `/dev/dsp`. Those that know only PulseAudio wait for 45.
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

**The stream is started with the first sound and never stopped.** From then on the card gets silence when nobody plays. A stopped stream keeps its pieces until it is released, so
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
| `src/image.rs`, `build.rs` | ALSA's settings and plugin, and libraries in folders of their own |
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
- **Once it runs, it never runs empty:** when nobody plays it gets two pieces of silence ahead. After a pause QEMU takes what comes next faster than it plays, to make up for the pause: tones got holes, and "heard" came
  up to 220 ms early. Sound servers may do the same with a buffer's worth.
- Control requests are only sent at the start and with the first sound, and wait 1 second at most, as `random.rs` does (`ps2::listen`). If the card has pieces and
  gives none back for 500 ms, sound goes on by the clock, unheard, with one line in the log, until a piece comes back. When nobody looked for 100 ms either, all of AXIOM stood still, as when a laptop sleeps, and the card isn't blamed. A bad status in an answer is ignored.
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
| `0xC004500A` | fragments | see "Linux programs" |
| `0x5008`, `0x500E` | post, don't wait | nothing; sets the non-blocking flag |

Numbers from `/usr/include/linux/soundcard.h`. Anything else answers 22.

- A block is the largest power of two up to an eighth of the queue, at least 256 bytes. (4096 was more than the whole queue at 8000 Hz.)
- `write` converts what fits, then waits (`Open::wait`) for room and goes on; with the non-blocking flag it answers how much it took, or 11. After a signal it answers what it
  took, or 4. After each wait the buffer is checked with `mem::still`. Bytes that aren't a whole frame yet stay in the voice for the next write. Nothing
  is ever copied before there is room for it.
- Opened only for reading, it answers 19: there is nothing to record with.
- `sync` waits until the voice is empty, the pieces at the card at that moment came back, and 30 ms more. A signal ends it (4). Without a card the clock ends it.
- Closing waits for nothing: queued sound keeps playing to its end, then the voice goes. The same when a program is closed.
- At most 32 voices, and 8 for one program (against mistakes, not malice: a program can start more of itself); one more answers 16. One that was closed counts until it is silent.
- After `fork` both have the same voice, as with any open file.
- Converting: a step of `rate << 16 / 48000` in `u64`; the place between two frames is kept from write to write; blended in `i64`. 8-bit to 16-bit by `(v - 128) << 8`; one channel to
  two by copying. Mixing: a sum in `i32`, held to `i16`.
- Turning off doesn't wait for sound. `beep` and the translators use `sync`.

### Windows

In `sound.rs`, written against `/dev/dsp`. Numbers are Microsoft's, from memory where no header here had them.

**What is heard.** `write` takes half a second ahead. So everything here writes only while less than 200 ms are unheard (`0x80045017`), at most 20 ms at once, and looks again every 5 ms.
A hundred weren't enough beside twenty busy programs: a round of their turns takes that long. What a program gives is heard after about 60 ms, whatever is kept ahead: only a new volume waits for those 200, and a program
that ends is heard that much longer.

**Voices.** `Beep` has one for the whole program, `PlaySound` another, `MessageBeep` a third (or it would end a program's music), each `waveOutOpen` has its own. When the kernel says 16, `waveOutOpen` answers 4 ("taken"), and
the others stay silent for as long as the sound would take.

- `Beep(frequency, milliseconds)`: a square wave at a quarter of full volume. 37 to 32767 Hz, otherwise 0 and error 87; above 20000 it is silent. When nothing of the last one is on its way any more, 60 ms of silence go first, or a tune of short ones has holes. Returns after that many milliseconds by the clock,
  without waiting for the 60 ms on their way: programs play tunes with it.
- `MessageBeep(kind)`: 880 Hz for 120 ms, without waiting, but all of it is written before it returns: it is heard also when the program ends right after. Always 1.
- `PlaySoundA/W(name, module, flags)`, `sndPlaySoundA/W(name, flags)`, asked in this order, because `0x40004` contains `4`: no name, or flag `0x40`, ends what plays; `0x40004` is a resource of the kind
  `WAVE` in `module`; `4` is memory; `0x10000` is one of Windows' own sounds, for which the tone of `MessageBeep` is played; else a file. A file that isn't there: the tone and 1, as in Windows, or 0
  with flag `2`. Flag `1` returns at once, `8` with `1` repeats until ended, and with `0x10` the answer is 0 while another plays. Otherwise a new sound ends the one before.
- What is played is read or copied whole before `PlaySound` returns, 64 MB at most. In a WAV the pieces are walked; the length of `data` is cut to what is there; an odd piece has a byte behind it.
  Kind 1, or `0xFFFE` whose own kind is 1; 8 or 16 bits; one or two channels; 4000 to 192000 Hz. Anything else, and one without `fmt ` before `data`, answers 0.
- `waveOutOpen(handle, device, format, to, own, flags)`: device 0 or -1, else 2. The same formats, else 32. Flag `1` only asks. Flags `& 0x70000`: `0x10000` tells a window, `0x30000` a function, `0x50000`
  an event, `0` nobody, others answer 8. Told are open `0x3BB`, close `0x3BC` and done `0x3BD`: a function gets `(device, message, own, header, 0)`, a window the device in `wParam` and the header in `lParam`,
  an event is only set. `GetMessage` sleeps 10 ms at most while a device tells a window: nothing else wakes it.
- The header, 48 bytes: address at 0, length `u32` 8, own 16, flags `u32` 24, rounds `u32` 28. Flags: done 1, prepared 2, first of a loop 4, last of a loop 8, waiting 16. `waveOutWrite` takes 1 away and sets 16;
  done takes 16 away and sets 1. Done means heard, or a little less: see below. One header with 4 and 8 is played as many rounds as it says, until `waveOutBreakLoop`. A loop over several headers is played once.
- A device has one thread, made with `kernel::thread`: it runs the program's function, which needs the thread's block and variables. No lock is held meanwhile, because programs call `waveOutWrite` from there.
  A header is touched only while it waits: the program frees it afterwards.
- A header is done when its last sample was heard; one with another waiting behind it up to 60 ms earlier, when the card can have it. Without that, programs with less than 100 ms in all came too late with every one.
- `waveOutReset` and `waveOutClose` wait until a function of the program that is just being told has come back, 2 seconds at most, and not when it is that function which calls them.
- `waveOutReset`: what waits is dropped, every header is done, in order, before it returns, and the position is 0. `waveOutPause`: what wasn't heard is taken back (unheard before `0x5000`, less unheard after it)
  and played after `waveOutRestart`. Up to 60 ms are still heard after both.
- `waveOutGetPosition`: written less unheard since the last reset, as milliseconds (1), frames (2) or bytes (4, and for every other kind).
- `waveOutSetVolume`: right in the upper 16 bits, left in the lower. The samples `winrun` writes are scaled, heard after 200 ms. With device number 0 it counts for devices opened later.
- Answers: 0 fine, 4 taken, 5 no such device, 8 not supported, 11 a bad argument, 32 a format that can't be played, 33 closed or taken back while something waits, 34 not prepared.
- What programs call to look for sound, or they would stop with code 120: `waveInGetNumDevs`, `midiOutGetNumDevs`, `midiInGetNumDevs`, `mixerGetNumDevs`, `auxGetNumDevs`, `joyGetNumDevs` answer 0; opening one of those 2;
  `waveOutMessage`, pitch and speed 8; `mciSendString`, `mciSendCommand` 306 ("not installed").

### DOS speaker

- Port `0x43`: bits 7 and 6 must be 2 (channel 2), else nothing. Bits 5 and 4: 3 low then high, 1 only low, 2 only high, 0 changes nothing. Then `0x42` takes the divisor. 0 counts as 65536. The tone is
  `1193182 / divisor` Hz, silent above 20000, at a quarter of full volume.
- Port `0x61`: bits 0 and 1 both set turn the speaker on. Reading gives them back as last written, bit 4 turned over at every reading (programs count it to wait), and bit 5 as channel 2's own state, from the clock
  and the divisor, when bit 0 is set. (Before, it always gave `0x20`.) Bit 1 without bit 0, and the timer's other kinds of counting, are a program that moves the speaker itself, to play samples: silent.
- **The tone doesn't come from `dosrun`'s loop,** which sleeps while a program waits for a key or by int 15h/86h, the usual way to time a beep. `port_out` notes when what changed; a thread makes samples of the
  notes, whole pieces of 10 ms, each once its time is over. Before the first one, and whenever nothing is on its way any more, it writes 60 ms of silence: so late may it come. Between two notes the wave goes on where it was. At most 4096 notes; then the newest takes the place of the last.
- The voice is opened when the speaker is first turned on. If that fails the program goes on in silence. At the end of the program the tone ends, and what was noted before is played first, 200 ms at most.
- The clock at `0x46C` moves 18.2 times a second. (It moved once a second, by 18.)

### Linux programs

**Neither ALSA in the kernel nor a sound server.** ALSA's library plays through `/dev/dsp` with a plugin of its own project, `libasound_module_pcm_oss.so` (package `libasound2-plugins`), and SDL2, OpenAL and libao know `/dev/dsp` themselves.
Tried on 2026-12-29 with a prototype: `aplay`, `speaker-test` and `ffplay` (as `dsp` and as `alsa`) played the right tones, as long as they should be. ALSA in the kernel would be forty calls for the same programs.
45's `/axiom/sound` stays what it is for: programs that know only PulseAudio, recording, and real cards.

- `/etc/asound.conf` is always on the disk and makes `/dev/dsp` ALSA's standard device, through ALSA's `plug`, which converts what a program has.
- When something on the disk needs `libasound.so.2`, `add_libraries` brings `/usr/share/alsa/alsa.conf` and the plugin along from this computer, if it has them. Programs from packages need the packages `libasound2-data` and
  `libasound2-plugins`; without the second ALSA says which file it misses.
- `add_libraries` also looks where a library says that its own are (`RUNPATH`), within the usual places: `libpulse.so.0`, which `ffplay` can't start without, keeps one in a folder of its own.
- More of `/dev/dsp`:

| Request | Name | Argument |
|---|---|---|
| `0xC004500A` | fragments | how many blocks in the upper 16 bits, their size as a power of two (4 to 16) in the lower. At most so much waits in the voice; at least 20 ms and at most half a second do. `0x7FFF` blocks: as many as there is room for |
| `0x800C5012` | place | writes `{ bytes the card took i32, whole blocks since the last time i32, the first modulo all blocks i32 }`, since the last reset. Never all blocks at once, but the last one the next time: exactly once round looks as if nothing had moved, and `aplay` waited for ever. **All blocks as asked,** also when fewer fit: ALSA counts with that. Taken by the card, not heard: with blocks shorter than 60 ms nothing would ever be free. It moves evenly, as below |
| `0x8004500F` | abilities | `0x1001`: version 1, knows the next two |
| `0x40045010`, `0x80045010` | trigger | without bit 1: what waits is dropped, which is how ALSA stops; 2. A voice plays as soon as something is written |

- **The place moves evenly.** (2027-01-01, for 46.) The card takes whole pieces of 10 ms, and sometimes two at once. Brave takes a film's time from the place, and when that jumped by 10 to 20 ms, 8 of 66 films lost too many pictures. So the place
  goes on with the clock at the voice's own speed, and is drawn to the middle of what it may be, by half of what is missing in each second: never more than the card took, never back, and never further behind than 20 ms.
  It may be behind only with what the program's blocks hold beyond 20 ms. One that asks for less wants to be heard at once, and would hear of room too late: for it the place jumps as before.
  The price: who goes by the place has less waiting. With Brave's four blocks of 2048 bytes a program may be held up for 64 ms before its sound has a hole, and 70 before (reckoned with a made-up card, not measured in AXIOM).
  It is even for who asks often. Asked every 100 ms it still jumps by up to 10 ms.
  Asked for the first time, or after a second in which nobody asked, it is what the card took.
  A voice that was asked for its place says that it has room (`poll`, `epoll`) only when a block is free by the place too. Else ALSA would be woken, find nothing free, and ask again at once. `space` and `write` go by what there really is.
- A program that asks for few small blocks is heard sooner, and breaks off sooner beside busy ones: that is its choice.
- Less than a piece in a voice waits for the rest while the card has two pieces or more. Without that, every sound with small blocks had a hole after 23 ms. Only when its last piece was whole, or one that writes a little at a time would cost all others two thirds of what they have ahead.

## Stages

1. **Card and one tone.** With the `fw_cfg` entry `opt/axiom/tone` present, the kernel plays 440 Hz for one second at the start, through the
   same `snd::poll` as everything later, and turns off. The longest time between two polls is measured beside ten busy programs, a large save and a big program that starts.
2. **`/dev/dsp`, voices, mixing, the shell's `beep`.**
3. **Windows.** `Beep`, `MessageBeep`, `PlaySound`, then `waveOut`.
4. **DOS speaker.**
5. **Linux programs,** by "Linux programs" above: the calls that ALSA's own plugin needs, ALSA's settings, and what `add_libraries` leaves out. `aplay`, `speaker-test` and `ffplay` must be heard.

## Done when

- The test below finds the tone in the file QEMU wrote.
- Two programs playing at once are both heard (two tones, both found).
- Wine's or another outside Windows program with sounds is heard. A person has to listen;
  record who checked and with what in `docs/STATUS.md`.
- With no sound card, every sound-using sample still runs and ends at the same time.

## Tests

Sound is written with `-audiodev wav,id=a0,path=<temp>.wav,out.frequency=48000` (44100 is QEMU's own choice otherwise). The file has no silence for times when nothing was
sent before the first sound; after it, pauses are as long as they were. Every test skips with a printed line when `qemu-system-x86_64 -device help` lacks `virtio-sound-pci`, and `AXIOM_NO_SKIP=1` makes that a failure.

- `a_tone_reaches_the_speaker`: stage 1's tone. 440 upward crossings of zero in a second, within 1 in 50 (440 Hz crosses 880 times, up and down); a second long; its peak; both channels alike.
- `beep 440 500; beep 880 500`: leading silence cut, then each half by itself.
- Mixing: a tone behind, and a longer one in front. In one stretch where both play, a discrete Fourier sum finds both, well above the level at 700 Hz.
- **Not dry:** a tone beside ten busy programs. The log's count stays small, and is clearly larger when `run_all` doesn't call `snd::poll`. Not exactly 0: the computer under QEMU may be busy too.
- Without a card, and with one that never answers: `beep 440 500` takes half a second, and AXIOM starts and turns off.
- `tests/sound.rs`, without QEMU: rates 4000 and 192000, all formats, odd lengths, cut at every byte, a format changed with sound queued, 32 voices at their loudest.
- `attack`: each request with its argument at a kernel address; `write` from one; `write` of `1 << 40` bytes; a 9th voice of one program and a 33rd of all; `fork` while
  writing; stopped and killed while waiting.
- Stage 5: `aplay`, `speaker-test` and `ffplay` of this computer, each found in the file, once with small blocks and beside a second one; skipped with a line when they aren't here, and GitHub installs them. `tests/sound.rs`: the
  blocks and the place with every rate, over more than one round.
- The place, for 46: beside a card that is late, takes two pieces at once, and runs a little slower or faster than the clock, it is never more than 4 ms off in a fifth of a second, once it has run for 8 seconds (`the_place_moves_evenly`, 20 ms before). Whoever is
  woken finds a block free by the place, and the voice is never empty (`whoever_is_woken_finds_room`). With little waiting it is behind by no more than what is beyond 20 ms (`with_little_waiting_the_place_is_hardly_behind`).
- Stages 3 and 4: a Windows and a DOS sample through the same file, and each once by the clock without a card. And, because these would pass although they are broken:
  the last header of a second is done after 0.9 to 1.3 s, and the position in the middle is between a third and two thirds; the function runs on another thread that has its own variables; reset, pause and close while
  something waits; two `Beep`s take as long as both; a pause between tones is measured by the clock, since the file doesn't show it; the DOS sample waits by int 15h/86h and by `0x46C`; divisor 0; a million writes to `0x42`;
  one second of `waveOut` beside twenty busy programs ends after 1.3 s at most (coming too late shows nowhere else).

## Open questions

- **Which QEMU versions have `virtio-sound-pci`?** It is recent. Default: when it is missing,
  `cargo run` starts without sound and says so once:
  `This computer's QEMU has no sound card AXIOM can use, so AXIOM will be silent.`
- **Volume control.** Default: one system volume in the kernel, 0 to 100, shown in spec 14's
  Settings when that exists; `waveOutSetVolume` scales what `winrun` writes. Until then nothing in AXIOM makes a loud program quieter.
- **Character 7,** which beeps in DOS and in terminals, stays silent. In terminals: 107, stage 4. In DOS: 16.

## Documents to write from

- virtio 1.2, section 5.14 (sound device).
- The Open Sound System programmer's guide for the `/dev/dsp` requests.
- Microsoft's documentation for `Beep`, `PlaySound` and the waveform-audio functions; the
  RIFF WAVE format description.
