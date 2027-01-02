# 45. Real sound, camera and Bluetooth

**Status:** Not built.
**Needs first:** 10 for stages 1 and 2; 38 for stage 3 on; 43, stage 1 for some laptops' microphones.
**Needed by:** 66, for sound and the camera.

## Why

Spec 10 plays sound through QEMU's virtual card. It can't record, and a real PC has none of that.
A video call needs a microphone, a camera, a way to listen without the other side hearing itself,
and often a headset without a wire.

## In scope

- HD Audio, the reference PC's sound, and USB headsets. Recording.
- The two ways Linux programs reach sound: ALSA's devices and the PulseAudio protocol.
- USB cameras, for Linux programs.
- Bluetooth: keyboards, mice, headphones, headsets.
- Showing when the camera or microphone is on.

## Out of scope

- Professional sound with very short delays, MIDI, surround. Fingerprint readers: 77, which also says
  why faces are left out.
- Printing or files over Bluetooth. Cameras built into tablets that aren't USB inside.
- PipeWire, except the part that 92's portal needs. Sharing the screen in a call: 51, the permission `screen`, and spec 07's server.

## Design

**One mixer, in a program, not the kernel.** (Until this is built, the kernel mixes: 10. Then `/dev/dsp` feeds `/axiom/sound`, and the translators stay as they are.) `/axiom/sound` owns the card, mixes, and speaks
PulseAudio's protocol on a local socket. Firefox lists PulseAudio among its needs, and Brave loads
ALSA's library, whose settings file can send it to the same socket. (Since 10, `/etc/asound.conf` sends it to `/dev/dsp` with ALSA's own plugin; this spec changes that file, and needs no `/dev/snd`.) The kernel's part stays small:
a ring of samples in, a ring out.

PipeWire's protocol was turned down for now: programs that speak it still speak the older one.

**Cameras through the interface programs know** (`/dev/video0`, V4L2), with only the calls that
asking for a picture needs.

**Asking comes first.** Camera and microphone are permissions (`docs/ROADMAP.md`, decision 10).
Until spec 51 is built, the indicator still works and the first use by each program is logged.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/hda.rs` | **new**. HD Audio: controller, and codecs through their own description |
| `system/kernel/src/usb/audio.rs`, `system/kernel/src/usb/video.rs` | **new**. USB headsets and cameras |
| `system/kernel/src/snd.rs` | From spec 10: several cards, recording |
| `system/kernel/src/sys.rs` | The control calls of `/dev/video*` and `/dev/snd/*` |
| `system/userland/src/bin/sound.rs` | **new**. The mixer and the PulseAudio protocol |
| `system/kernel/src/bt.rs` | **new**. The Bluetooth card over USB: only carries packets |
| `system/userland/src/bin/bluetooth.rs` | **new**. Everything above that: finding, pairing, keyboards, sound |

## Contracts

- **HD Audio:** codecs are read as a graph; the path from a stream to a socket is found, not
  written down for each model. A model that needs more gets one line in a table with its number
  and the reason. Sounds stop within 20 ms of pulling out headphones, and go on in the speakers
  **only** if they were playing there before.
- **Volume** is remembered for each output. A new output starts at 30%. Never above 100% by
  itself.
- **PulseAudio protocol** 32, over `$XDG_RUNTIME_DIR/pulse/native`: signing in, playing,
  recording, volume, lists, being told of changes. Unknown commands get "not supported".
- **V4L2 calls:** ask what it can do, list formats, sizes and rates, set format, ask for buffers
  (shared memory), queue, take, start, stop. Formats `YUYV` and `MJPG`.
- **Indicator:** a camera or microphone in use shows a coloured mark and the program's name in the
  bar. It is drawn by the kernel from what the driver is doing. No program can hide it. Pressing
  it offers `Turn off for <name>`.
- **Off means off:** with the switch in quick settings off, the driver doesn't start the device,
  whatever any program was allowed.
- **Echo:** `/axiom/sound` offers a microphone with the computer's own sound taken out, as
  programs find it on Linux (`module-echo-cancel` by name). Browsers have their own; this is for
  the rest.
- **Bluetooth pairing:** only while the person has the Bluetooth window open. Show the number and
  ask `Does <name> show <number>?` Keys are kept as spec 49 says. Low Energy "Secure Connections"
  where the device can; a device that can't is named as less safe.
- **Sound over Bluetooth:** SBC for listening, CVSD and mSBC for calls. The Intel card needs a
  program from Intel first, as its Wi-Fi half does: the same open question as spec 44's.

## Stages

1. **Recording and several cards** in QEMU (`intel-hda` with `hda-duplex`).
2. **`/axiom/sound`**, with `paplay` and `parec` from Ubuntu's package `pulseaudio-utils`, and a program that knows only
   PulseAudio. This stage and the one before need nothing but QEMU, and end the silence that `docs/STATUS.md` names.
3. **USB headset**, then the reference PC's own sound.
4. **USB camera**, first with `v4l2-ctl` and `ffmpeg`, then Brave.
5. **Indicator and switch.**
6. **Bluetooth** with a USB stick that needs no firmware given to it: keyboards and mice, then
   sound.
7. **The reference PC's Bluetooth**, after the question about firmware is answered.

## Done when

- A one-hour video call in Brave on the reference PC, with its own camera, microphone and
  speakers, and nobody hears themselves.
- Headphones in and out, wired and Bluetooth, during the call.

## Tests

- QEMU's `-audiodev wav` for what is played: a tone comes out as the same tone. Recording: feed a
  known sound in, compare.
- The two protocols compared with this computer's answers to the same questions, as `waits` does.
- No camera exists in QEMU. A recorded conversation with a real one is played back to the driver
  by a test, with lengths and pictures damaged.
- `attack`: every control call of `/dev/video0` and `/dev/snd` with bad addresses and counts.
- **On the reference PC, by hand. Not run yet.** Speakers, microphones, headphone socket, camera,
  two USB headsets, sound after sleep, volume keys.

## Open questions

- Are the reference PC's microphones on the HD Audio chip or on Intel's sound processor, which
  needs Intel's firmware? Default: look in stage 3; if the second, a USB or wired headset is what
  works.
- Better Bluetooth sound (AAC, aptX)? Default: no; both have licences.

## Documents to write from

- Intel High Definition Audio Specification 1.0a.
- USB Audio 1.0 and 2.0, USB Video Class 1.5, usb.org.
- Bluetooth Core Specification 5.4, and the profiles HID, HOGP, A2DP, HFP, bluetooth.com.
- The public description of V4L2's calls (kernel.org, userspace documentation); PulseAudio's
  protocol notes (`PROTOCOL` in its source, a description, not code).
