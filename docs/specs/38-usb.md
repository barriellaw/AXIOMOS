# 38. USB, and the laptop's own keyboard and touchpad

**Status:** Not built.
**Needs first:** 37.
**Needed by:** 44 (network adapters), 45 (camera, headsets), 54 (outside disks), 60 (sticks,
phones), 77 (readers).

## Why

Keys and mouse come from `ps2.rs` only. A PC from the last fifteen years has USB, and often
nothing else. Without it AXIOM starts on a real PC and can't be used.

## In scope

- The one kind of USB controller current PCs have (xHCI), hubs, plugging in and out at any time.
- Keyboards, mice, tablets and storage sticks.
- The reference PC's own keyboard, TrackPoint and touchpad.

## Out of scope

- Older controllers (UHCI, OHCI, EHCI). USB4 and Thunderbolt tunnels: such a socket works as plain
  USB 3. Letting a Thunderbolt device reach memory waits for spec 52, stage 5.
- Network adapters: 44. Cameras and headsets: 45. Phones and what a person sees when a stick is
  plugged in: 60.
- Programs driving USB devices themselves (`/dev/bus/usb`). Spec 51 has a name for it (`usb`);
  77 builds it, for readers of fingers and cards.

## Design

**One controller driver in the kernel, polled like every device** (`docs/ROADMAP.md`, decision 2).
The controller writes what happened into a ring in memory; `usb::poll` reads it on the tick,
beside `ps2::poll`.

**Class drivers are small and separate.** Each gets a device and its pipes, and none sees the
controller. Putting them in userland was turned down for keyboards: they must work while programs
hang.

**A device is a stranger.** Any stick can claim to be a keyboard and any answer can be wrong.
Every length is checked against what arrived, not what was announced.

**The laptop's own keyboard first through PS/2.** ThinkPads of this kind have answered as PS/2 for
their keyboard and TrackPoint, and touchpads usually have a simple PS/2 mode, so `ps2.rs` may
already work. Look first. Full touchpad use, with several fingers, needs its real bus.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/usb/mod.rs` | **new**. Devices, their descriptions, hubs, `poll`, `init` |
| `system/kernel/src/usb/xhci.rs` | **new**. The controller: rings, slots, transfers |
| `system/kernel/src/usb/hid.rs` | **new**. Keyboards, mice, tablets, touchpads: reads the description of a report. No hardware access |
| `system/kernel/src/usb/storage.rs` | **new**. Sticks and disks, given to `blk` |
| `system/kernel/src/blk.rs` | `Disk` becomes one of several kinds; a disk can go away |
| `system/kernel/src/dev.rs` | `init` starts USB |
| `system/kernel/src/ps2.rs` | `Event` moves to where both can use it; key numbers from USB mapped to the ones `Key` has |
| `system/kernel/src/sys.rs` | `0xA01B` `DEVICES` |
| `tests/hid.rs` | **new**. Report descriptions from real devices and damaged ones, without QEMU |

## Contracts

### Controller

- Found by PCI class `0C 03 30`. Take it over from the firmware first (the legacy support
  capability), with a limit of one second; then reset.
- Every ring, context and buffer is in pages the driver owns (`mem::device`), never freed, never a
  program's. Give the controller the scratch pages it asks for.
- Each command and transfer has a limit: 5 s for a transfer, 1 s for a command. After that the
  device is reset once, then given up: `[axiom] usb: <device> stopped answering`.
- At most 128 devices, 5 hubs deep. A description longer than 4 KB is refused.

### Keyboards, mice, touchpads

- Read the report description, don't assume the simple "boot" form. Fall back to the boot form
  when the description is refused.
- Keys become the same `Key` values as PS/2 gives, so nothing after `ps2::event` changes. Caps
  Lock lights follow.
- Held keys repeat in the kernel: 500 ms, then 30 a second (no setting changes that yet).
- When a keyboard goes away, its held keys are let go.
- Touchpad: one finger moves, tap clicks, two fingers scroll (the wheel event, kind 7), two-finger
  tap is the right button. A touch wider than a finger is ignored, and so are touches within 300
  ms of a key.

### Sticks

"Bulk-only" transfers with these SCSI commands: `INQUIRY`, `TEST UNIT READY`, `READ CAPACITY` 10
and 16, `READ` and `WRITE` 10 and 16, `SYNCHRONIZE CACHE`. They appear as disks in `blk`, marked
removable. Pulled out while in use: every call answers 5, nothing waits.

### `DEVICES` (`0xA01B`)

`DEVICES(op, buf, len)`. `op` 0 writes one line for each device,
`kind<TAB>vendor<TAB>product<TAB>name<TAB>state`, and answers the length it needs. `op` 1 with a
name in `buf` makes a removable disk safe to pull out: writes everything, then answers 0. `op` 2
answers a count that rises with each change, for waiting. Names come from the device: letters
below 32 become `?`, at most 126 characters.

A person sees, once: `<name> was plugged in, but AXIOM has no driver for it.`

## Stages

1. **The controller, and a list.** `DEVICES` shows what is plugged into QEMU's `qemu-xhci`.
2. **Keyboard and mouse.** AXIOM is used in QEMU with `usb-kbd` and `usb-tablet`, PS/2 off.
3. **Hubs, in and out at any time.**
4. **Sticks.** Read and write through `blk`.
5. **The reference PC**: its sockets, its own keyboard, TrackPoint and touchpad.
6. **Touchpad with several fingers**, on whatever bus stage 5 finds. If it is I2C, its address is
   in ACPI's AML: do spec 43, stage 1 first.

## Done when

- The desktop tests pass with USB instead of PS/2 devices.
- A stick is pulled out during a copy: the copy fails with a plain message and AXIOM carries on.
- On the reference PC, a day of normal work needs no other keyboard or mouse.

## Tests

- Run the existing mouse and keyboard tests a second time with `-device qemu-xhci -device usb-kbd
  -device usb-tablet` and the PS/2 controller off (`-machine q35,i8042=off`, if this QEMU has it).
- `a_stick_can_be_pulled_out`: `device_del` through QEMU's monitor during a write.
- `tests/hid.rs`: descriptions of ten real devices as bytes, then each cut short at every length.
- `attack`: `DEVICES` with a kernel address and with a length that wraps.
- **On the reference PC, by hand. Not run yet.** Each socket with a stick, a keyboard and a hub;
  plug and unplug 50 times; two keyboards at once; the TrackPoint and its three buttons; the
  touchpad; a stick during sleep (after 43).

## Open questions

- Two controllers in one PC (Thunderbolt has its own)? Default: drive each found, with the same
  code.
- Should a new keyboard need a yes, since a stick can pretend to be one? Default: no while nobody
  is signed in; when somebody is, a **second** keyboard shows a notice (spec 57). A company may
  demand a yes (61).

## Documents to write from

- eXtensible Host Controller Interface for USB, revision 1.2, intel.com.
- Universal Serial Bus 3.2 and 2.0 specifications, usb.org.
- Device Class Definition for HID 1.11, and HID Usage Tables 1.5.
- USB Mass Storage Class, Bulk-Only Transport 1.0; the published drafts of SPC-4 and SBC-3.
- Microsoft's public "Windows Precision Touchpad" pages, for what touchpads report.
