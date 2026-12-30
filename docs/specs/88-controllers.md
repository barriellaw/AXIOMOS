# 88. Controllers and the mouse in games

**Status:** Not built.
**Needs first:** nothing for stages 1 to 3; 38 for stage 4; 45 for stage 5; 51 before programs may make keyboards.
**Needed by:** 83 (stage 4), 87, 89, 90 (stage 2), 91, 93, 95, 96.

## Why

A game controller can't be used: `/dev/input` doesn't exist, and `ps2.rs` is the only input. A game where the mouse turns
the head can't be played either: event 2 gives a place on the screen, so the view stops when the pointer reaches the
edge.

Linux programs find controllers through `/dev/input` and, for some models, `/dev/hidraw`. Steam also makes up controllers of
its own through `/dev/uinput`: all three names are in the files of the Steam client on this PC (`steamclient.so`,
`libSDL3.so`).

## In scope

- `/dev/input/event*`, `/dev/uinput` and `/dev/hidraw*` for controllers, as Linux offers them.
- Who may read one, and when.
- Holding the pointer in a window and telling the program only how far the mouse moved.
- Xbox and PlayStation controllers by cable, then by Bluetooth. Rumble.

## Out of scope

- Keyboards and mice in `/dev/input`. See Design.
- Steering wheels with force, dance mats and flight sticks: they work as far as the general driver takes them.
- Old `/dev/input/js*` files. Moving round AXIOM itself with a controller: 91.
- Built-in controls of handhelds: 96. Controllers over a network: 95.

## Design

**Linux's files.** SDL, Wine and Steam read them already.

**Only controllers are there.** A file with every key pressed would be a way to read passwords, and X11 programs already get
the keys meant for them. This is decision 17.

**Only the program in front gets anything.** Else a program in the background could follow what somebody plays, or a
game would go on turning while its player writes a message.

**"Program" has to mean the family.** Under Proton the window belongs to one process, the controller is read by
another, and Steam by a third. All descend from what the person started, so the family is what counts. Asking which process
owns the window was turned down for that reason.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/input/mod.rs` | **new**. Devices, who reads, going to the back and to the front |
| `system/kernel/src/input/pad.rs` | **new**. Turns what a controller says into buttons and sticks. No kernel types; tested on the host |
| `system/kernel/src/input/made.rs` | **new**. `/dev/uinput` |
| `system/kernel/src/fs.rs` | `Dev::{Input, Made, Raw}`; `/sys/class/input`, `/run/udev/data` |
| `system/kernel/src/sys.rs` | Their `ioctl`s; `0xA024` `PLAY`, ops 1 (stage 1) and 2 (stage 2) |
| `system/kernel/src/task.rs`, `exec.rs` | `Proc::family`; `Proc::file`, the node a program was started from, copied by `new_proc` (`Proc::exe` is only a path) |
| `system/kernel/src/save/mod.rs` | `unsaved`: `/sys` and `/run` too, or controllers would come back from the person's disk (63 needs `/run` as well) |
| `system/userland/src/lib.rs` | `PLAY` |
| `system/kernel/src/desktop.rs` | The held pointer; event 13; `front_family()` |
| `system/kernel/src/ps2.rs` | Movement instead of a place while the pointer is held |
| `system/kernel/src/sock.rs` | `peer_family` beside `peer_pid`, kept from when it connected. Stage 3: a netlink socket (family 16, protocol 15) that says when a controller comes or goes |
| `system/kernel/src/usb/pad.rs` | **new**, stage 4. Controllers on 38's USB |
| `system/userland/src/bin/xserver/` | Stage 1: `PLAY` op 1 after each new window. Stage 2: raw movement in XInput 2 (`xi.rs`); `GrabPointer` with a window to stay in; XFIXES hiding the pointer |
| `system/userland/src/bin/winrun/gui.rs` | `ClipCursor`, `SetCursorPos`, `RegisterRawInputDevices`, `GetRawInputData` for the mouse |
| `system/userland/src/bin/pads.rs` | **new**. For tests: makes a controller, or reads one |
| `tests/pads.rs` | **new**. `pad.rs` with descriptions from real controllers, and damaged ones |

## Contracts

### The family

`Proc::family` is the number of the process that the desktop started (`task::spawn`). `new_proc` copies it from the parent, and
it stays when that parent ends or `setsid` is called. A script's family is the script. `PLAY` op 5 (90) begins a family inside another; the kernel keeps which lies in which, at most 8 deep. If 99 is built first, a family is a group with its mark 2, and this field isn't made.

| In front | The family in front |
|---|---|
| A program's window | That program's |
| Terminal | That of the program it started |
| An X11 window | The client's: `PLAY` op 1 (90's table), by `peer_family`, so that it holds when the process that connected has ended. A window that belongs to another (a menu, a hint) has that one's from the start. Any other new window of the server changes nothing about who is in front until op 1 |
| AXIOM's own windows and questions, the menu, or nothing | None: nobody gets events |

**The families that the one in front lies in count as in front too,** for controllers only: a game started by Steam has its own family, and
Steam has to go on reading the controller.

This spec's stage 1 builds `Proc::family`, `front_family()`, the arm for `0xA024` and op 1. 90's stage 2 waits for that.

### `/dev/input/eventN`

- Character device 13, 64 + N, mode 660, N from 0 and used again only when nobody has the old one open. 32 at most.
- Reading gives whole events of 24 bytes: seconds, microseconds, type `u16`, code `u16`, value `i32`. A buffer below 24: 22.
  The time is from the clock chosen with `EVIOCSCLOCKID` (0, 1 or 7).
- Each opening has its own queue of 256. Full: it is emptied and holds one `SYN_DROPPED`, then goes on at the next report.
- `EVIOCGVERSION` 0x010001, `GID`, `GNAME`, `GPHYS`, `GUNIQ`, `GPROP`, `GKEY`, `GBIT`, `GABS`, `GRAB`, `REVOKE`, `SFF`, `RMFF`,
  `GEFFECTS`. `SABS` and the keyboard ones: 22. `GUNIQ` answers empty without the permission `usb`: a serial number names
  a person.
- **Going to the back:** each opening of that family gets every button up, every axis at rest and a `SYN_REPORT`, once. Then
  nothing: `GKEY` and `GABS` answer the state at rest, and rumble can't be started. Else asking them again and again would follow every press. **Coming to the front:** the buttons and axes as they are now. At rest is 0 for buttons, and for an axis
  the value it had when the controller came.
- **Whose opening it is:** the family of whoever opened the file. A reader from another family, to whom it was handed or left, gets 19.
  A program with 51's `input` gets all of it always.
- `EVIOCGRAB` keeps a controller from other openings of the same family **and of the families inside it**, so that a game doesn't see both Steam's
  controller and the real one. Never from a family that it lies in.
- `poll` and epoll wake through `Open::arrivals`.

### What a controller looks like

Sticks `ABS_X`, `Y`, `RX`, `RY` from -32768 to 32767, down positive; triggers `ABS_Z`, `RZ` 0 to 255; cross `ABS_HAT0X`,
`HAT0Y`; `BTN_SOUTH`, `EAST`, `NORTH`, `WEST`, `TL`, `TR`, `SELECT`, `START`, `MODE`, `THUMBL`, `THUMBR`. Names, makers' and
models' numbers are the real ones, because SDL's own list of controllers goes by them.

The `MODE` button (the maker's sign) goes to the family in front, and held for one second to AXIOM (91).

### `/dev/uinput`

- 10:223. Set up by `UI_SET_EVBIT`, `KEYBIT`, `ABSBIT`, `FFBIT`, `UI_DEV_SETUP`, `UI_ABS_SETUP`, or the older way of writing one
  1,116-byte description. `UI_DEV_CREATE`, `UI_DEV_DESTROY`, `UI_GET_SYSNAME`, and the two pairs for rumble.
- **Buttons 0x120 to 0x13f, 0x150, 0x151, 0x220 to 0x223 and 0x2c0 to 0x2e7, and axes below 0x2f.** 0x140 to 0x14f are pens and touch, which
  move the pointer, and so are `ABS_MT_*` (0x2f to 0x3d). Asking for any other key, those, or `EV_REL`, would make a keyboard or a mouse: error 1 without 51's `input`, and until 51 is built always.
- A made-up controller goes when its last opening closes. 8 for each family and 16 in all, so that a real one always finds a number. **One counts until its number is free again,** that is, until its last reader
  has closed it too: else a program could make some, keep them open and use up all 32. `GPHYS` says `made by <program>`, and the
  Monitor lists it.
- It is read only by the family that made it and those inside it, unless the maker has `input`.
- **AXIOM itself never listens to a made-up one:** not its questions, the sign-in, or the held `MODE` button. **The kernel's own test controller** (stage 1) is there only when
  the `fw_cfg` entry `opt/axiom/pad` is: it counts as a real one, presses `BTN_SOUTH` for 100 ms in every 200, and writes the count into the log. `desk_with` gets a way to pass QEMU such an entry.
- A maker that doesn't answer `UI_BEGIN_FF_UPLOAD` within a second: the game gets 110.

### Finding them

- SDL and Wine use `libudev`: `/sys/class/input/eventN/` with `dev`, `uevent` and `device/{name,id/,capabilities/}`; and
  `/run/udev/data/c13:<64 + N>` with `E:ID_INPUT=1` and `E:ID_INPUT_JOYSTICK=1`. `/run/udev/control` exists and is empty.
- Coming and going: the netlink message in `libudev`'s own form. SDL's present source uses `udev`, and only when starting that fails
  watches `/dev/input` (inotify, or the folder's time every 3 seconds). Stage 3 begins with a trace of the version that is really used.

### Holding the pointer: `PLAY`, op 2, and event 13

- `PLAY(2, window, on)` (`0xA024`, spec 90). The window must be the caller's (9), in front, and under the pointer with its inside (16).
- **Asking has to be earned:** 16 also while the menu or a question is open, and until the person has pressed a mouse button inside that window since it last came to the front, and since the person last ended a hold.
  Otherwise a program could take the pointer back at once, or a window that opens by itself could catch it. (`GrabPointer` answers `NotViewable` then.)
- While held, the pointer isn't drawn and events 2 stop. Instead: event 13, `[window, 13, dx, dy, 0, 0]`, both as signed
  numbers, the mouse's own steps without any speeding up. Waiting ones are added together, never dropped. Buttons and the
  wheel go to that window only, with the place where the pointer was: `Desk::click` goes by the place, and a press nobody can see might close something.
- **The person can always get out:** the Windows key pressed and let go by itself, Alt+Tab (also with one window), the menu, a question from AXIOM, and the window going to the
  back or closing end it: `[window, 13, 0, 0, 1, 0]`. The pointer is then where it was. No program can take that away. The Windows key with another key (92) doesn't end it.
  If 29 isn't built, this spec handles the key (extended `0x5B`, `0x5C`): it opens the menu.
- In QEMU the pointer comes as a place (`vmware` in `ps2.rs`). While held, ask for movement with command 41,
  `0x4C455252`, and for places again with `0x53424152`. QEMU 8.2.2's `hw/i386/vmmouse.c` takes both and marks movement
  with `0x10000`, which `ps2.rs` reads already. The tests must send `rel` events; `Remote::click` sends places.
- X11: XInput 2's `RawMotion` for programs that asked for it, **only to the client whose window is in front. `RawKeyPress` and `RawKeyRelease` go to nobody else either:** on other systems they are a known way to hear
  what is typed elsewhere. Keys work so since `d4ef84d`. **Movement, buttons and the wheel don't yet:** the desktop sends them to the window under the pointer,
  in front or not, so `raw` must also ask whether the client owns `input.front()`.
- **X11, the pointer itself.** Op 2 is asked for when the pointer is hidden (by XFIXES, or by a cursor whose mask is empty, for which `tree.rs` must keep the picture) and the program then calls `GrabPointer` with a window to stay in, or `WarpPointer`
  into its own window: many older games do that. While held, the server keeps a place of its own, adds each `dx, dy`, keeps it inside the window, and sends `MotionNotify` from it as well as `RawMotion`; `WarpPointer` sets it.
  With a pointer that can be seen, as in strategy games, `GrabPointer` and `ClipCursor` don't hold it, and the log says so.

### Rumble

`EV_FF` with `FF_RUMBLE` only, 16 effects, at most 5 seconds each, stopped when the family goes to the back.

### Real controllers

- Stage 4: those that describe themselves (HID), and Xbox controllers by cable, which don't (`xpad`'s way: interface class
  0xff, subclass 0x5d or 0x47). At most 1,000 reports a second. Everything a controller says is checked by `pad.rs`: a
  description of at most 4,096 bytes, 256 fields.
- `/dev/hidraw*` for PlayStation, Nintendo and Steam controllers only, by a list of numbers, with the same rule of who reads: in the back,
  reading, `HIDIOCGINPUT` and `HIDIOCGFEATURE` answer 11.
  Never for keyboards, security keys (67) or readers (77).

### Awake

A button or a stick moved past a tenth, on a real controller and heard by the family in front, counts as a key press for 43 (the screen goes dark) and 50 (locking).

## Stages

1. **A made-up controller:** the family, `/dev/input`, `/dev/uinput`, front and back. `pads` makes one, `evtest` reads it.
2. **The held pointer,** with XInput 2's raw movement. An open-source shooter drawn by the processor.
3. **`libudev` and coming and going.** SDL's `testcontroller`, with controllers made by `pads`.
4. **By cable:** Xbox, PlayStation, and one cheap one without a name. `hidraw`, rumble.
5. **By Bluetooth,** on 45.

## Done when

- Ten named controllers are used by the same game in AXIOM and on Linux and every button does the same.
- With a game in the back, a program of its family reads nothing for a minute of button presses, by events or by asking `GKEY`, `GABS` and hidraw 1,000 times a second.
- Plugged out and in 50 times during a game, it goes on each time.

## Tests

- `a_controller_reaches_only_the_game_in_front`: two families, a Terminal each, opened through `desk_with` and not `inside`, which makes one family. **Both read the kernel's test controller,** since one made by `pads` can be read only by its maker's family;
  change which is in front. Both logs are compared with the kernel's count. Then the same with one from `pads`. The steps that need several families are here too: 17 made-up ones by three, an open one handed to another family, 32 made and kept open.
- `the_pointer_can_always_get_out`: a program that holds the pointer and asks again at once after each end: 16 until its window is clicked. With one window and
  Alt+Tab; with a program in the back that opens a window by itself and asks.
- `tests/pads.rs`: descriptions from ten controllers; each with every byte wrong; a million random reports.
- `attack`: each `ioctl` with a kernel address and the length in its number at its greatest; `uinput` with a key below
  0x100, a pen, 9 controllers, a maker that never answers about rumble, an axis whose least is above its greatest; `PLAY` op 1 from a program that isn't the server (1), op 2 on another program's window (9).
- **By hand, on a real PC. Not run yet.** The ten controllers; Bluetooth at 5 metres; a controller whose battery runs out.

## Open questions

- **Several people, one controller each?** Default: all controllers go to the family in front, in the order they came.
- **A controller while the screen is locked (50)?** Default: only to the sign-in's own letters (91), and only from a real one.
- **Should speeding up of the mouse be offered in games?** Default: no. Games have their own setting.

## Documents to write from

- `linux/input.h`, `input-event-codes.h`, `uinput.h`, `hidraw.h` in `/usr/include/linux/`: numbers and layouts only.
  "Linux Input Subsystem userspace API" and "Linux Gamepad Specification", docs.kernel.org.
- "Device Class Definition for HID" 1.11 and "HID Usage Tables", usb.org.
- The X Input Extension 2.x and XFIXES protocol texts, x.org. Microsoft's pages on Raw Input.
