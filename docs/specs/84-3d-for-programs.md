# 84. 3D for programs

**Status:** Not built.
**Needs first:** 11 (part A); 42, stage 2 for stage 2 on; 52, stage 5 before a real card is used by anyone but its builder.
**Needed by:** 85, 87, 89.

## Why

No game that draws in three dimensions can run. `/dev/dri` doesn't exist, the X11 server answers "no" to every
extension but BIG-REQUESTS and XInput 2 (`tree.rs`, request 98), and `sys::ioctl` knows terminals and sockets only. Decision 13 in
`docs/ROADMAP.md` says that Steam, Proton and Mesa run as they are, so AXIOM has to offer what they already ask for.

Traced on this PC on 2026-12-26 (Mesa 25.2.8, UHD 770):

| Program | Asked the display for | Asked the kernel for |
|---|---|---|
| `glxgears`, drawn by the processor | GLX, MIT-SHM, XKEYBOARD, Generic Event | nothing on `/dev/dri`. `shmget`, `shmat`, `shmctl` |
| `glxgears`, drawn by the card | GLX, DRI3, Present, XFIXES, XKEYBOARD | the server's open card file, 20 kinds of `ioctl`, `/sys/dev/char/226:1/device/` |
| `vkcube`, by the processor | DRI3, Present, MIT-SHM, RANDR, SYNC, XFIXES | nothing on `/dev/dri` |
| `vkcube`, by the card | DRI3, Present, RANDR, SYNC, XFIXES | `/dev/dri/renderD128` |

## In scope

- Mesa drawing with the processor, in a window, through today's X11 server.
- `/dev/dri/renderD128` as Linux offers it: buffers, passing them to other programs, and fences.
- The first card behind it: QEMU's virtio graphics card with 3D.
- The X11 extensions 3D programs ask for.

## Out of scope

- Real cards: 85, 86. Showing a picture without copying it, full screen, pacing: 87.
- `/dev/dri/card0`, which chooses screen modes. The desktop owns the screens (42). Whoever opens it gets error 2.
- Cards for guests: not planned (68). Films decoded by the card: "Deferred" in `docs/ROADMAP.md`.
- DirectX. Proton's own parts turn it into Vulkan (89).

## Design

**Linux's interface, not one of ours.** Mesa has a driver for each card and each talks to the kernel in that card's own
dialect behind `/dev/dri/renderD128`. Offering the same means Mesa, Steam's copy of Mesa and Proton run unchanged. An
interface of AXIOM's own was turned down: someone would have to write and keep a Mesa driver for it, and the copy
inside Steam's container would never have it.

**The kernel moves buffers; the card's driver in userland thinks.** The kernel gives out memory, checks numbers, hands
commands to the card, says when they are done, and cleans up. It doesn't read or judge what is drawn.

**Memory follows decision 15.** A buffer's pages belong to the driver. The program maps the driver's pages; the driver
never takes the program's. So the rule in `AGENTS.md` still holds for all other devices.

**Fences are polled,** like all devices (decision 2): from `dev::poll`, once each turn of the main loop while the card is
busy.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/drm/mod.rs` | **new**. Card files, buffers, the common `ioctl`s |
| `system/kernel/src/drm/table.rs` | **new**. Handles, limits, who still uses a buffer. No kernel types; tested on the host |
| `system/kernel/src/drm/sync.rs` | **new**. Fences and sync objects. No kernel types; tested on the host |
| `system/kernel/src/drm/virtio.rs` | **new**. The 3D commands of the card that 42 finds |
| `system/kernel/src/dev.rs` | `drm::poll()` in `poll` |
| `system/kernel/src/fs.rs` | `Dev::Render`; `What::{Card, Buffer, Fence, SyncObj}`; `/dev/dri`, and the lines under `/sys` below |
| `system/kernel/src/mem.rs` | `Back::Buffer`: a mapping of a buffer's pages. `Space::{fault, split, protect}`, `sys::mremap` and `let_go` must each know it: `split` moves the offset by an `if let` that names `File` and `Shared` only, so the compiler won't tell. `alloc_run(pages)`, **new**: pages that lie together. `free_frame` gives single pages back to a list and never joins them, so runs would be used up for good: runs that come back get a list of their own, and neighbouring free pages are joined again |
| `system/kernel/src/virtio.rs` | Capability kind 8, the region where the card shows its own memory (stage 4) |
| `system/kernel/src/sys.rs` | `mmap` and `ioctl` of the new kinds; `shmget`, `shmat`, `shmctl`, `shmdt` (29 to 31, 67) |
| `system/userland/src/bin/xserver/gl.rs` | **new**. GLX, DRI3, Present, SYNC, MIT-SHM, Generic Event, XFIXES' regions. No system calls |
| `system/userland/src/bin/xserver/main.rs`, `tree.rs` | Open files that arrive with a request; the `Desktop` trait learns `map` and `trigger` |
| `src/lib.rs` | `--3d` for `cargo run` |
| `tests/card.rs` | **new**. `table.rs` and `sync.rs` under nonsense, without QEMU |

## Contracts

### Files

- `/dev/dri/renderD128`: character device 226:128, mode 666, there only when a driver started. `/dev/dri/by-path` isn't
  made.
- Under `/sys/dev/char/226:128/device/`: `vendor`, `device`, `subsystem_vendor`, `subsystem_device`, `revision` (as
  `0x1af4` and a new line), `uevent` with `DRIVER`, `PCI_ID`, `PCI_SLOT_NAME`, and `subsystem`, a link whose last part is
  `pci`. The same folder under `/sys/devices/pci0000:00/<slot>/`, with `drm/renderD128`. Mesa read exactly these. They
  tell of the graphics card only.

### `ioctl`

The number carries the size of what it points to. Take the smaller of that and the kernel's own size, fill the rest with
zeros, and write back the same number of bytes. A size above 256: 22. An unknown number on the card's file: 22; on a buffer's or fence's file: 25, as `sys::ioctl` answers
today, since programs take that as "no such call" and go another way. One that only `card0` answers: 13. **Addresses inside a struct**
(`VERSION`, `GETPARAM`, `GET_CAPS`, lists of handles) go through `mem::user` or `mem::put` like any other. Every count in a request: at most 4,096, else 22. All numbers and layouts are in `drm.h` and `virtgpu_drm.h` (MIT), in `/usr/include/drm/` on this PC.

| Common | What it does here |
|---|---|
| `VERSION` 0x00 | Name `virtio_gpu`, 0.1.0. The name chooses Mesa's driver |
| `GET_CAP` 0x0c | `PRIME` 3, `SYNCOBJ` 1, `SYNCOBJ_TIMELINE` 1, `TIMESTAMP_MONOTONIC` 1. Others: 0, answered as success |
| `GEM_CLOSE` 0x09 | The program's name for the buffer goes; the buffer goes with its last user |
| `PRIME` 0x2d, 0x2e | A buffer as an open file and back. The same buffer twice in one card file gives the same handle |
| `SYNCOBJ` 0xbf to 0xc5, 0xca to 0xcd, 0xcf | Create, destroy, to and from a file, wait, reset, signal, and the timeline kinds |

- `SYNCOBJ_WAIT` and `TIMELINE_WAIT` take a time on the monotonic clock, not a delay. **Look first:** what is done answers 0 whatever the time, also 0 and -1 (tried on
  this PC). Only if it isn't done and the time, which is signed, is past: 62. An object without work yet, and no `WAIT_FOR_SUBMIT`: 22. They wait with
  `task::doze`; a fence that is done clears `wake_at` of who waits for it, and so does handing in work for who waits with `WAIT_FOR_SUBMIT` or `WAIT_AVAILABLE`.
- `HANDLE_TO_FD` gives a file of the object itself, which shows later work too; with the flag `EXPORT_SYNC_FILE`, one of the fence that it holds now.
- A buffer's file answers `lseek` to its end with its size, `mmap`, and `DMA_BUF_IOCTL_SYNC` (`0x40086200`). Beginning
  to read waits for the work and, on virtio, where the picture lies with the host, brings it back by the size and format kept from `RESOURCE_CREATE`. **On a file opened not to wait it starts that and answers 11,
  and the file is ready to read when it is done,** so that a server can wait in `epoll`. Every buffer that a piece of work names counts as written by it, since the list doesn't tell. A fence's file is ready to read when it is done; merging two is
  `SYNC_IOC_MERGE`.

### Buffers

- Whole pages, filled with zeros before anyone sees them. At most 65,536 handles for each open card file, 1 GB for one
  buffer. All buffers together: half the memory. A buffer is made of at most 16,384 runs of pages (QEMU takes no more): else 12.
- For each opening at most 65,536 sync objects, 64 contexts and 4,096 unfinished points on one timeline; 256 openings of the card. Everything that is kept
  asks `mem::tight` first. Past any of these: 12, and never a stop.
- **The offset for `mmap`** is a number the kernel gives out. It works only through an opening that holds a handle to that buffer: else 13. Offset and length lie
  inside the buffer: else 22.
- **A buffer's pages go back only when all four are true:** no handle, no open file and no mapping is left; the last
  fence that names it is done; the card has taken it out of its tables; and the card has said that it forgot the old
  address. `table.rs` holds that rule in one function, `free_now`.
- A mapping's entries carry `NOT_OURS` and leave through `let_go`. `fork` shares them. Making a mapping of a buffer
  executable, by `mmap` or later by `mprotect`: 13. Writing by way of a file opened for reading only: 13.
- `I915_GEM_USERPTR` and its like, which let a card reach a program's own memory, answer 19, for every card.

### virtio

- PCI number `0x1050`, features 3D (bit 0), blobs (bit 3) and context (bit 4) when offered. The queue belongs to `screen/virtio.rs`
  (42); 3D sends through it. Work waits in a list of the kernel's; at most half of the queue
  holds 3D, the rest is the desktop's.
- **Programs are kept apart by the card's contexts,** which here take the place of page tables of their own (decision 15). Each opening has one. A buffer is attached to
  it when the opening gets a handle and detached when the last handle goes. Work names its opening's context, never one from the program.
- `virtgpu` numbers 0x01 to 0x0b. `EXECBUFFER` copies the commands into a run of the driver's pages before sending, at most 1
  MB (such runs are taken once, when the driver starts, and used again: 1 MB in single pages would be 256 parts, and the queue takes 128); the program can't change them afterwards. At most 64 pieces of work wait for each program; the next one waits,
  or gets 11 when the file says not to wait.
- `GETPARAM`: `value` is the **address** of an `i32`, though the header shows a number. 1 and 2 are true; 3 (`RESOURCE_BLOB`), 4 and 6 as the card offers; 7 the sets it lists; others 22.
- **Memory that the card shows** (stage 4, `HOST_VISIBLE`) lies in its region and not in the driver's pages. It is a second kind of buffer: `RESOURCE_MAP_BLOB`, mapped by address,
  its place free again after the answer to `UNMAP_BLOB`. `free_now` asks for that answer instead of the fourth condition.
- A card that says nothing for 5 seconds while work waits is reset. **On virtio that ends everybody's 3D work,** with an error on each fence, and 42 sets its screen up again at once.
    The blame goes to the program that handed in the work, not to who opened the file, which for windows is the X11 server: its work is refused on every opening (5) until it is started anew, and the log names it. Only when the reset itself fails is 3D off for all:
  `The graphics card stopped answering. Programs that draw in 3D need to be opened again.`

### The X11 server

- Requests may bring open files. `main.rs` reads with `recvmsg` and hands `tree.rs` numbers; `gl.rs` says when to close
  them. At most 16 wait for one program. A file that no request claims is closed.
- **DRI3 1.2:** `Open` gives a **new** opening of the card file, never the server's own: handles belong to an opening.
  `PixmapFromBuffer(s)` with one plane and no special layout. `FenceFromFD`: a page of shared memory whose first number
  is a futex; `trigger` writes 1 and wakes everyone.
- `PixmapFromBuffer` takes only a card's buffer, asked by `PRIME_FD_TO_HANDLE` on an opening of the server's own, which refuses anything else: `BadAlloc`. The handle is closed with
  the pixmap. Such a buffer can't change its size, so the server maps it, after comparing `lseek` with stride times height.
- **The server never touches a page that a program can take away.** A shared piece could shrink between a check and the reading, and the server would end for everyone.
    MIT-SHM therefore answers 1.1, without `AttachFd`. The fence's file: the server itself puts `F_SEAL_SHRINK` on it, then checks that it holds 4 bytes, then maps it; if it can't be sealed, `BadMatch`. Programs don't seal it: `libxshmfence` on this PC
  makes it with the flag that allows sealing and leaves it so. `memfd_create` and `fcntl` know seals since stage 3 of 46.
- **Present 1.2:** `Pixmap` waits for its fence, whose number is looked at on every beat, since it is a futex in memory and no file gets ready. Then it calls `DMA_BUF_IOCTL_SYNC` on the buffer's file, opened not to wait, and waits for that in `epoll`: the server has one thread. Then it copies, then sends `CompleteNotify` and `IdleNotify`. Until 87 the beat is
  60 a second by the clock, and `QueryCapabilities` answers 0.
- **GLX 1.4, direct drawing only:** the requests that ask for versions, names and configurations, contexts, windows and
  their attributes. `Render` and `RenderLarge`, which would make the server draw: `BadRequest`.
- **Generic Event 1.0,** which carries Present's events, and **XFIXES 2:** its regions, which 07 takes without doing anything (`clip.rs`). RANDR, XKEYBOARD and the first four requests of Present are there since stage 2 of 46 (`randr.rs`, `xkb.rs`, `present.rs`): this stage goes on in `present.rs`, and with the numbers from 134 for requests, 91 for events and 144 for errors.
- **MIT-SHM:** 16 million bytes at most for one picture. System V pieces can't change their size, so those are mapped.
- **`shmget` and its kin:** at most 4,096 pieces, together a quarter of the memory. Mode bits as for files. `IPC_RMID` takes away the key only: the number works for `shmat` and `IPC_STAT` as long as somebody maps the piece, because Mesa
  removes it before the server has attached it (traced here). It goes with its last mapping. One whose maker has
  ended and that nobody maps goes too. Programs of two apps don't see each other's (51). The X11 server may attach any, but does so only when the piece's maker (`IPC_STAT`) belongs to the same app as the program that asks
  (`SO_PEERCRED`), else `BadAccess`: otherwise one program could have the server read another's memory for it.
- Everything is charged to `Meter`. Each new request gets a line in `costs`.

### Starting

`cargo run -- --3d` adds the 3D card and QEMU's 3D window. QEMU without it: `This computer's QEMU has no 3D graphics card,
so programs draw with the processor.` and AXIOM starts all the same.

**On this PC it doesn't load:** QEMU 8.2.2 says `failed to open module ... undefined symbol: qemu_egl_display` for `virtio-vga-gl` and
`virtio-gpu-gl-pci`. The missing name is in the module `ui-opengl`; stage 2 begins by finding out whether `-display gtk,gl=on` or
`-display egl-headless` loads that first. The module there says `blobs and virgl are not compatible (yet)`, so Vulkan through
Venus needs a newer QEMU. **Not confirmed:** 9.2 or later (docs.mesa3d.org, "Virtio-GPU Venus").

## Stages

1. **Mesa with the processor.** GLX and MIT-SHM in the server, the four shared memory calls, Mesa and its files by 11.
   `glxgears`. `vkcube` with lavapipe if it draws without DRI3 and Present, else in stage 3. Under Xvfb, which has no DRI3, it ended with 0 here; without Present it is untried. This is what 42 had as its stage 6.
2. **The card file and buffers:** `table.rs`, `sync.rs`, passing buffers between two programs. OpenGL through virgl,
   by a program without a window that reads its picture back.
3. **DRI3 and Present:** `glxgears` in a window, drawn by this PC's card.
4. **Vulkan through Venus,** where QEMU offers it. `vkcube`.
5. **A day of it:** three programs at once, one killed while it draws, for an hour, with no page lost.

## Done when

- `glmark2` and a named open-source 3D game draw the same picture in AXIOM as on this PC's Linux in QEMU with the same card.
- `vkcube` runs with lavapipe on a computer without any card.
- After 1,000 starts and kills of a program that draws, the count of free pages has changed by at most 16. 100 starts go before, because the kernel's
  heap keeps the pages of small pieces.

## Tests

- `three_d_by_the_processor`: a program from here draws one triangle with Mesa; pixels at three places.
- `three_d_by_the_card`: the same with `--3d`. `SKIPPED: a 3D card in QEMU` where it doesn't load.
- `tests/card.rs`: 100,000 random orders of create, share, map, submit, finish, close and reset against a simple model;
  `free_now` is never true while the model says someone uses the buffer. Taking any of its four conditions out fails it.
- `tests/xserver.rs`: each new request with every length wrong; files that nobody claims; a shared piece made smaller.
- `attack`: each `ioctl` with a kernel address, with the size field at 0 and at its greatest; handles and offsets of another opening;
  `mmap` past a buffer's end; `mprotect` of a buffer to executable (13); the middle of a mapping taken out and both ends read; 65,537 sync objects; an ordinary `memfd` as a pixmap (`BadAlloc`); a fence's file made smaller after it was handed over (1); the number of another app's shared piece in `ShmAttach` (`BadAccess`); a buffer's file closed while mapped and drawing; 65,537 handles; a wait that ends at `u64::MAX` (62), and the same for an object that is done (0).

## Open questions

- **MIT-SHM or not?** Default: yes, here. Both software drawers asked for it, and 46 left it to measuring.
- **A list of allowed layouts (modifiers)?** Default: only the plain one until 85 needs more.
- **What does a program get when AXIOM has no 3D at all?** Default: no `/dev/dri`. Mesa then draws with the processor by
  itself.

## Documents to write from

- `drm.h`, `drm_mode.h`, `virtgpu_drm.h` (MIT). Linux's "DRM Userland Interfaces" and "Buffer Sharing and Synchronization",
  docs.kernel.org.
- Virtual I/O Device (VIRTIO) Version 1.2, section 5.7, with the 3D commands.
- The protocol texts of DRI3, Present, SYNC, MIT-SHM and GLX, x.org. The numbers are in
  the headers of the package `x11proto-dev` (MIT), which this PC doesn't have installed.
- docs.mesa3d.org: "Environment Variables", "LLVMpipe", "VirGL", "Virtio-GPU Venus".
