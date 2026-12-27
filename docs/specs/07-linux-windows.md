# 07. Linux programs with windows

**Status:** Stages 1 and 2 built 2026-12-26 (`80650a5`, `3aae849`, `a1135a4`, `81ccb10`, `d4db189`, `02dfb36`, `a0127b5`). Stage 3 waits for spec 13. Stage 4 is
measured, not built.
**Needs first:** 02 (epoll), 03 (local sockets).
**Needed by:** 46, 66.

## Where what was built differs

Where this list and the rest of this page disagree, this list is right.

1. **Every core request is answered.** The libraries end a program on any error, so requests that AXIOM can do nothing with are taken and
   logged once, and those that want an answer get a true or an empty one. Error 17 is only for numbers that aren't core requests.
2. **Memory and work have limits,** because one picture of the largest size would take all of AXIOM's memory. A program may hold 64 MB of
   pictures (all together 256), 4 MB of properties (64), 256 KB of names, and 16 MB that it hasn't read. A request that would draw far too
   much ends its program, and long work lets other programs have their turn. In the worst cases tried on
   the computer AXIOM is built on, others wait about two thirds of a second for each connection that does this. A program with many connections can
   still hold up all X11 windows.
3. **`hello-x` isn't in `/programs`,** where it would be a line in the menu. Tests get it from `axiom_host::HELLO_X`.
4. **A program that hangs can be closed.** If it was asked to close and says nothing for 5 seconds, closing its window again ends it.
5. **Places on the screen are made up,** as the desktop doesn't say where a window is. They fit together, so menus open where they belong.
   A menu belongs to the window it names itself (`WM_TRANSIENT_FOR`), or else the one in front, or else the newest.
6. **Programs can't reach each other.** Pictures, keys, windows and properties of another program are refused as if they weren't there, apart from
   what a selection needs. Spec 51 asks for this.

What the desktop really sends, which the table under "Window events" didn't have right:

| Event | What is so | So the server |
|---|---|---|
| 2 moved | Only over the window, or while dragging from it | Keeps the last place. `xeyes` looks at the mouse only there |
| 4 button up | Only when both buttons are up | Lets go of every button it had pressed |
| 7 wheel | Down is positive, and there is no place | Uses the last place |
| 8 click beside a menu | Comes instead of the click, and no button up follows | Finds the window under it and adds the button up |
| 1 and 6 keys | Go to the window on top, which may be a menu. A key let go is told to the window it was pressed in | Gives them to the window that has X11's keyboard focus |
| Focus | There is no event | Works it out from showing, clicks and keys |
| Caps Lock | Isn't among the modifiers | Compares the letter with Shift |

## Why

Third on the owner's list. `docs/STATUS.md`: "Linux programs cannot open windows." A Linux
program draws by talking to a display server over a local socket. AXIOM has no sockets (spec
03) and no display server. The desktop's windows are reachable only through AXIOM's own
calls (`0xA000` to `0xA009`), which no existing Linux program knows.

## In scope

- An X11 display server, `/axiom/xserver`, as an ordinary userland program.
- One new kernel call so that program can wait for window events and sockets together.
- A small sample that speaks the protocol directly, for the tests.
- Running unmodified X11 programs copied from this computer.

## Out of scope

- Wayland. Later, on top of spec 03's shared memory and file passing; many toolkits will use
  X11 when Wayland is absent.
- 3D (GLX, DRI3, Present): 84. Its stage 1 draws with the processor.
- The shared-memory picture extension (MIT-SHM). It needs System V shared memory, which spec
  03 leaves out. Programs fall back to sending pictures over the socket. 84, stage 1 adds both.
- Being a window manager for X11 programs. The desktop in `desktop.rs` already places, moves
  and closes windows.
- Fonts beyond AXIOM's own bitmaps on the server side. Modern toolkits draw their own text.

## Design

**X11 first** (`docs/ROADMAP.md`, decision 5). The core protocol is requests and replies over
one local socket at `/tmp/.X11-unix/X0`. Nothing else is needed to get a window on screen.

**The server is a translator-style program**, like `winrun`: it turns one world's requests
into AXIOM's window calls. Each top-level X11 window becomes one AXIOM window
(`WIN_CREATE`). The server keeps the picture of each top-level window, including its child
windows, in its own memory and sends it with `WIN_PAINT` after each batch of drawing.

**Windows inside windows are the server's business.** The desktop knows nothing of them. The
server keeps the tree, clips drawing to each window's rectangle, and works out which window a
click landed in.

**Nothing is remembered behind a window.** When part of a window needs drawing again (shown,
resized), the server sends the program an expose event and the program draws. This is what
the protocol expects by default.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/xserver/main.rs` | **new**. Socket, connections, the event loop |
| `system/userland/src/bin/xserver/proto.rs` | **new**. Reading requests, writing replies, events and errors |
| `system/userland/src/bin/xserver/tree.rs` | **new**. Windows, properties, atoms, selections |
| `system/userland/src/bin/xserver/draw.rs` | **new**. Drawing contexts, pixmaps, shapes, pictures, text |
| `system/userland/src/bin/hello-x.rs` | **new** sample. Speaks the protocol with no library |
| `system/userland/src/lib.rs` | `WIN_WAIT` constant |
| `system/kernel/src/sys.rs` | Arm `0xA00F` |
| `system/kernel/src/fs.rs` | `What::Windows(i32)` (the owning program's number); `readable()` asks the desktop |
| `system/kernel/src/desktop.rs` | `pub fn has_event(pid) -> bool`; `welcome()` starts the server |
| `system/kernel/src/task.rs` | `spawn` adds `DISPLAY=:0` to the environment list |
| `build.rs` | `put` for `axiom/xserver` and `programs/hello-x` |
| `docs/ARCHITECTURE.md` | Row for `0xA00F`; a section like "The Windows translator" |

## Contracts

### `WIN_WAIT` (`0xA00F`)

No arguments. Returns a file number. The file is readable exactly when `WIN_EVENT` would
return an event at once for this program. Reading it answers 22; it exists to be waited on
with `poll` or epoll. `winrun` may use it later; nothing requires that.

### Window events the server receives

`WIN_EVENT` fills `[u32; 6]`: window, kind, then four values (`desktop.rs`, where
`events.push_back` is called):

| Kind | Meaning | Values | X11 event sent |
|---|---|---|---|
| 1 | key down | scan code, character, modifiers (1 shift, 2 control, 4 alt) | KeyPress |
| 6 | key up | same | KeyRelease |
| 2 | pointer moved | x, y | MotionNotify, and Enter/LeaveNotify when the window under it changes |
| 3 | button down | x, y, button (1 left, 2 right), double | ButtonPress (button 1 or 3) |
| 4 | button up | x, y, button | ButtonRelease |
| 7 | wheel | amount | ButtonPress and ButtonRelease of button 4 (up) or 5 (down) |
| 5 | close asked | | see below |
| 8 | click outside a frameless window | x, y | ButtonPress on the root, so menus close |

Confirm kind 2 and the wheel's sign in `desktop.rs` before relying on this table.

Close: if the window has a `WM_PROTOCOLS` property listing `WM_DELETE_WINDOW`, send a
ClientMessage of that kind. Otherwise close that program's connection.

Key codes: X11 key code = scan code + 8 for unextended keys. Extended keys arrive with the
top bit set (`ps2.rs`); map them through a table to the usual X11 codes (arrows 111, 113,
114, 116; Home 110; End 115; Page Up 112; Page Down 117; Insert 118; Delete 119).
`GetKeyboardMapping` answers from a table built from the same layout as `PLAIN` and `SHIFT`
in `ps2.rs`.

### Connection set-up

The program sends byte order (`l`, `0x6C`; refuse `B` with a failure reply saying
"big-endian programs are not supported"), version 11.0 and optional authorisation, which is
accepted without checking. Reply with:

- one screen, its size from the `SCREEN` call;
- one visual: true colour, depth 24, 32 bits per pixel, masks `0xFF0000`, `0x00FF00`,
  `0x0000FF`;
- picture formats for depth 1, 24 and 32;
- a resource number range of `0x200000` per connection;
- largest request 65535 units, vendor `AXIOM`.

### Requests

Stage 2 must answer all of these correctly. Numbers are the protocol's.

| Group | Requests |
|---|---|
| Windows | CreateWindow 1, ChangeWindowAttributes 2, GetWindowAttributes 3, DestroyWindow 4, DestroySubwindows 5, ReparentWindow 7, MapWindow 8, MapSubwindows 9, UnmapWindow 10, ConfigureWindow 12, GetGeometry 14, QueryTree 15, TranslateCoordinates 40 |
| Names and properties | InternAtom 16, GetAtomName 17, ChangeProperty 18, DeleteProperty 19, GetProperty 20, ListProperties 21 |
| Selections | SetSelectionOwner 22, GetSelectionOwner 23, ConvertSelection 24, SendEvent 25 |
| Input | GrabPointer 26, UngrabPointer 27, GrabButton 28, GrabKeyboard 31, UngrabKeyboard 32, AllowEvents 35, QueryPointer 38, SetInputFocus 42, GetInputFocus 43, GetKeyboardMapping 101, GetModifierMapping 119, GetPointerMapping 117, Bell 104 |
| Fonts | OpenFont 45, CloseFont 46, QueryFont 47, ListFonts 49 (one font, `fixed`, from AXIOM's `mono` bitmaps) |
| Drawing | CreatePixmap 53, FreePixmap 54, CreateGC 55, ChangeGC 56, CopyGC 57, SetClipRectangles 59, FreeGC 60, ClearArea 61, CopyArea 62, PolyPoint 64, PolyLine 65, PolySegment 66, PolyRectangle 67, PolyArc 68, FillPoly 69, PolyFillRectangle 70, PolyFillArc 71, PutImage 72, GetImage 73, PolyText8 74, ImageText8 76 |
| Colours and cursors | CreateColormap 78, FreeColormap 79, AllocColor 84, AllocNamedColor 85, QueryColors 91, CreateCursor 93, CreateGlyphCursor 94, FreeCursor 95, RecolorCursor 96 (cursors are accepted and not shown) |
| Other | QueryExtension 98, ListExtensions 99, NoOperation 127 |

Anything else gets an error reply of kind 17 (not implemented) and a line on the server's
error output: `xserver: request <number> isn't there yet`.

Extensions: only `BIG-REQUESTS` (so that large pictures fit in one request).
`QueryExtension` answers "not present" for every other name and logs the name once, which is
how stage 4 learns what real toolkits want.

Events sent: KeyPress 2, KeyRelease 3, ButtonPress 4, ButtonRelease 5, MotionNotify 6,
EnterNotify 7, LeaveNotify 8, FocusIn 9, FocusOut 10, Expose 12, DestroyNotify 17,
UnmapNotify 18, MapNotify 19, ReparentNotify 21, ConfigureNotify 22, PropertyNotify 28,
SelectionClear 29, SelectionRequest 30, SelectionNotify 31, ClientMessage 33.

### Mapping to AXIOM's windows

- A child of the root without the override flag: `WIN_CREATE` with owner 0. Its title follows
  the `WM_NAME` and `_NET_WM_NAME` properties through `WIN_TITLE`.
- A child of the root with the override flag (menus, tooltips): `WIN_CREATE` with an owner,
  which the desktop draws without a frame. The owner is the program's most recent ordinary
  window.
- ConfigureWindow on a top-level window: `WIN_SIZE`. A size change from the desktop side
  arrives how `winrun/gui.rs` learns of it today; do the same and send ConfigureNotify then
  Expose.
- Unmapping closes the AXIOM window; mapping creates it again.

### Limits, because programs are not trusted

- A request longer than 16 MB closes the connection.
- A pixmap or window wider or taller than 16384 gets an error reply of kind 11 (no memory).
- At most 64 connections and 4096 resources per connection.
- Every length in a request is checked against the request's own length before use. The
  server must never panic on bad input; a bad request gets an error reply.

## Stages

1. **`WIN_WAIT`, connection set-up, one window, PolyFillRectangle, PutImage, Expose, close.**
   `hello-x` opens a 300 by 200 window filled with colour `0x2060C0` and prints `shown`.
2. **The whole request table.** `xeyes`, `xclock` and `xlogo` from this computer run.
3. **Selections and the clipboard** joined to spec 13's `CLIP_SET` and `CLIP_GET` when that
   is built: the server owns the `CLIPBOARD` and `PRIMARY` selections on behalf of other
   kinds of program.
4. **What toolkits ask for.** Run an SDL, a GTK and a Qt program; read the logged extension
   names; add the ones that stop the program from starting. Each addition is its own small stage
   with its own test. Tried on 2026-12-26, one program each, and RENDER stopped none of them:

   | Kind | Program | What happened | Build |
   |---|---|---|---|
   | SDL | `ffplay` with its own test picture | Plays in a window. No sound | Nothing for the window. Sound is spec 10 |
   | Qt | `kcalc` | Hangs before its window. The same server code shows it whole on this computer | In the kernel: futex operation 5 (`FUTEX_WAKE_OP`), which gets error 38. Then look again: `/etc/machine-id` and fonts are missing too |
   | GTK 3 | `zenity --info` | Ends at once: "XInput2 support not found on display" | XInput 2 (`XInputExtension`). Then look again |

   In that order. All of them also asked for XKEYBOARD, RANDR and MIT-SHM, and Qt for XFIXES, SHAPE, SYNC, RENDER and XINERAMA; they went on
   without. Programs need files besides their libraries: Qt its `platforms/libqxcb.so`, and `ffplay` a library in a folder of its own.

## Done when

- `hello-x` shows its window and the test reads the colour from the screen.
- `xeyes` copied from this computer opens, and its eyes follow the pointer. Record it in
  `docs/STATUS.md`.
- Closing the window from the desktop ends the program cleanly.
- A stream of ten million random bytes sent to the socket does not end the server.

## Tests

- New test `a_linux_program_opens_a_window` in `tests/axiom.rs`, following
  `the_desktop_can_be_used_with_a_mouse`: start AXIOM with a window (`Remote`), run
  `hello-x` from the Programs window, wait on the pixel colour, close it from the menu.
- When `/usr/bin/xeyes` exists on this computer, a second step adds it through `extra` and
  waits for its window; otherwise print `SKIPPED: xeyes`.
- A script-mode test starts `/axiom/xserver &` and runs a small sender of bad bytes
  (`hello-x --garbage`), then `hello-x --check`, which connects and prints `server alive`.
- `attack`: `WIN_WAIT` takes no address. Add one step that reads from the file it returns
  into a kernel address (error 14 or 22).

## Open questions

- **Start the server with the desktop, or on first use?** Default: with the desktop
  (`desktop::welcome`), run the way the desktop runs programs that have no terminal (the
  `quiet` list in `Desk`). It costs a little memory and removes a race.
- **Programs that insist on a window manager** (they wait for a ReparentNotify or read
  `_NET_SUPPORTED`). Default: set `_NET_SUPPORTED` and `_NET_SUPPORTING_WM_CHECK` on the root
  with a short list, and never reparent.
- **Drawing speed for full-window pictures.** Default: accept a copy per update. Measure
  before adding shared memory.

## Documents to write from

- "X Window System Protocol", X Consortium Standard, version 11 (the protocol document, not
  any implementation).
- "Inter-Client Communication Conventions Manual" for `WM_PROTOCOLS`, `WM_NAME`, selections.
- "Big Requests Extension" protocol document.
