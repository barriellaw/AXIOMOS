# 116. A session bus, and the boxes that programs ask for on it

**Status:** Not built.
**Needs first:** nothing.
**Needed by:** 51.

## Why

Linux programs with windows ask the desktop for things over D-Bus: a file, several files, a folder, to open a link, whether the person likes it dark. AXIOM starts no bus. So they do without, each in its own way:

- **Programs that know only the portal get no box at all** (`docs/STATUS.md`). Those that know `zenity` get AXIOM's box (`file-box`, 46), which shows every file whatever kinds the program named, and can choose neither a folder nor several files.
- Several specs count on a bus that nobody starts: 57 wants notices by it, 72 tells programs there what is light and dark, 80 lists the file box of the portal among what an app can use, 92 wants to pass pictures of the screen.
- 51 has the portal as its fourth stage, and waits for 50. A box that lets a person choose a file needs neither.

The bus itself works: `dbus_runs_as_a_service` in `tests/axiom.rs` runs this computer's `dbus-daemon`, unchanged, from a service file.

## In scope

- One session bus for the desktop, on disks that have programs which use it.
- `/axiom/portal`: choosing and saving files, several files, folders, kinds of file; opening links and files; light or dark.
- The same in AXIOM's box itself, so that `file-box` and Windows programs can have it.

## Out of scope

- Screenshots, recording, keys for the whole system, and asking before a program may: 51, 92. Notices: 57. Secrets: 49. The bus for the whole computer (`system`).
- AXIOM's own bus. `dbus-daemon` has run and is what programs are tried with.
- Giving a program access to just the chosen file: 51. Until then every program can read all files, and the answer is a name.
- `IFileOpenDialog` for Windows programs: 33, which uses the new modes of `PICK_FILE`.

## Design

**The bus is other people's, the portal is AXIOM's.** `xdg-desktop-portal` was turned down: it needs a second program of some desktop's behind it, GLib, and a place to keep permissions that 51 would have to replace.

**Two programs, and only where somebody could use them.** The bus is a service with a socket (63). The portal is started by the kernel, as the watcher over services is, on a disk that has the bus. A disk without such programs has neither. Turned down: letting the bus start the portal at the first question. Whatever the watcher starts carries the mark of a service (`Proc::service`), and so does all that comes from it: a marked program gets no box (`alone`), and a browser that the portal opened would have a service's limits and be ended like one.

**The box belongs to who asked.** The portal asks the bus which process sent the question, never the program itself, and the kernel puts the box over that program's window with that program's name. The kernel takes that from nobody else: it knows the portal because it started it.

**What this doesn't protect before 50.** Every program is user 0. One that means harm can put its own socket in the bus' place, or take the portal's name before the portal has it, and then ask in another's name. There is a third way, tried on 2027-01-01: the bus remembers the number of the process that *connected*. One that connects, leaves the line to a child and becomes Brave by `execve` has the child's questions shown in Brave's name. Such a program could draw a box itself as well, so until 50 nothing is lost by it. **But 51 and 92 may not take the number alone as proof** of who asks.

**One process for each box.** `PICK_FILE` waits, and the kernel lets a program have one box. So the portal makes a copy of itself (`fork`, no `exec`) for each question: the question is in its memory, the answer comes back through a pipe. **First of all the copy closes the bus and every other copy's pipe, calls `prctl(1, 9)`, and ends if its parent isn't the portal any more.** Otherwise it outlives a portal that ends, and holds its line: the bus then keeps the name for it, and no new portal gets it (tried). Its box would stay, too: `program_gone` goes by the copy and by who asked. When the asking program takes its question back or ends, that process is ended, and the kernel takes the box away as it does today.

## Where it goes

| File | Change |
|---|---|
| `system/services/with/bus.service` | **new**. In a folder of its own, because `build.rs` puts every `.service` of `system/services` on every disk |
| `system/services/with/bus.conf` | **new**. Settings for `dbus-daemon`, at `/axiom/bus.conf` |
| `src/image.rs` | `add_bus`: both, and `dbus-daemon`, when something on the disk uses D-Bus |
| `build.rs` | `portal` is built and always on the disk |
| `system/kernel/src/main.rs` | Starts `/axiom/portal` and looks after it, beside `services` |
| `system/apps.rs`, `system/kernel/src/task.rs`, `system/userland/src/begin.rs` | `BUS` and `PORTAL`: variables that count only when a file is there, as `LETTERS` does |
| `system/userland/src/bin/portal/main.rs` | **new**. The connection, the questions, one process for each box |
| `system/userland/src/bin/portal/wire.rs` | **new**. D-Bus messages, without system calls |
| `system/userland/src/bin/portal/ask.rs` | **new**. What the questions mean, without system calls |
| `system/userland/Cargo.toml` | `portal` as a program |
| `system/kernel/src/desktop.rs` | `Pick`: several, a folder, kinds of file |
| `system/kernel/src/sys.rs` | Arm `0xA00D` |
| `system/userland/src/lib.rs` | `pick_files`, beside `pick_file` |
| `system/userland/src/bin/file-box/ask.rs`, `system/userland/src/bin/file-box/main.rs` | `--multiple`, `--directory`, `--file-filter` |
| `tests/portal.rs` | **new**. `wire.rs` and `ask.rs`, without QEMU |
| `tests/axiom.rs` | Below |

## Contracts

### The bus

`add_bus` does something when a file on the disk needs `libdbus-1.so.3` or `libgio-2.0.so.0`, as `add_gtk` looks for its own, and the builder's computer has `/usr/bin/dbus-daemon` (with 115, the list). Without it the disk is made all the same, without a bus.

```
name = "bus"
says = "Lets programs talk to each other"
if-off = "Programs can't ask for files or talk to each other."
stays-on = "Programs with windows would end."
run = ["/usr/bin/dbus-daemon", "--config-file=/axiom/bus.conf", "--address=systemd:", "--nofork", "--nopidfile"]
socket = "/run/session-bus"
```

It lies at `/axiom/services.d/bus.service`. Until 50 there is one bus, for the one person there is.

`bus.conf`, tried with `dbus-daemon` 1.14.10 on 2027-01-01:

```xml
<busconfig>
  <type>session</type>
  <listen>unix:path=/run/session-bus</listen>
  <auth>EXTERNAL</auth>
  <auth>ANONYMOUS</auth>
  <allow_anonymous/>
  <policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy>
  <limit name="max_message_size">1048576</limit>
  <limit name="max_message_unix_fds">16</limit>
  <limit name="max_completed_connections">256</limit>
</busconfig>
```

- **`listen` has to be there,** or it doesn't start, although `--address` overrides it. No folder for services that the bus would start is named.
- **`ANONYMOUS` is for programs that `/axiom/as-person` started,** such as Brave. They say that they are user 1000, the kernel tells the bus 0, and `EXTERNAL` refuses a claim that isn't so. Then `gdbus`, `dbus-send` and whatever uses the C library of D-Bus take `ANONYMOUS` by themselves. The bus still knows their process (tried with a client in a user room, and with one that claimed a wrong number). It lets in nobody who couldn't come in anyway. With 50 both lines go.
- `BUS`: `DBUS_SESSION_BUS_ADDRESS=unix:path=/run/session-bus`, **only when that socket is there** when a program is started. A program told of a bus that isn't there waits for it.
- `PORTAL`: `GTK_USE_PORTAL=1`, only when `/run/session-portal` is there. The portal makes that empty file once it has its name, and deletes it as soon as it loses the bus or the name. When somebody else has the name it makes none, and asks again every second. The kernel deletes the file when the portal ends. **Never without the portal:** GTK 3 shows nothing at all then, where today it draws its own box. Qt takes the portal when its plugin `xdgdesktopportal` is on the disk and `QT_QPA_PLATFORMTHEME` names it; stage 3 tries that, and sets nothing otherwise.
- **Printing:** with that variable GTK asks `org.freedesktop.portal.Print`, which isn't there, and says that it can't print. Nothing can be printed in AXIOM today. 60 adds that interface, or takes the variable back.
- **The portal's life:** `task::spawn`, without a terminal, when the desktop is there, the socket is there, and it is neither a safe start nor a script. After an end it is started again 5 seconds later, and given up after six ends in a minute, as the watcher is. It connects to `/run/session-bus`, never to what a variable says. When the bus goes it ends the boxes and tries again every second.
- In a safe start AXIOM's own services run (`--own`), so the bus does too. The portal doesn't, and GTK draws its own boxes.
- **When the bus ends, programs with GLib end too,** by signal 15 (tried), unless they say otherwise. That is why the file has `stays-on`: `services stop bus` and `services off bus` are refused with that sentence. `services again bus` isn't, and ends them: it is for whoever repairs something.

### What goes over the line

The first bytes: a zero, `AUTH EXTERNAL` with the user's number in hexadecimal digits of its letters, `NEGOTIATE_UNIX_FD`, `BEGIN`. Then messages of version 1, lowest byte first or last as the first letter says (`l`, `B`).

`wire.rs`: `read(&[u8]) -> Result<Option<(Message, usize)>, Bad>` and `write(&Message) -> Vec<u8>`. Values are `enum Value { Byte, Bool, I16, .., Text, Path, Sign, File, List, Pair, Row, Any }`.

- **Two kinds of wrong.** When the frame is broken, nobody can tell where the next message begins: a wrong first byte or version, a header that isn't whole, a length above 1 MB. The connection is closed and made anew. The bus checks all that before, so it means a broken bus.
- Everything else concerns one message and its sender, who gets `org.freedesktop.DBus.Error.InvalidArgs`: lists more than 32 deep, or rows more than 32, a list whose bytes don't come out even, filling that isn't zero, text that isn't UTF-8 or holds a zero, a path or name against the rules, a signature that doesn't fit the body, fewer files than the header says. **One program's nonsense never closes the others' boxes.**
- At most 100,000 values for one message, counted before they are kept. A list of bytes is one value.

### What the portal answers

Name `org.freedesktop.portal.Desktop`, object `/org/freedesktop/portal/desktop`. Every interface has `version`.

| Interface, version | Calls |
|---|---|
| `org.freedesktop.portal.FileChooser`, 4 | `OpenFile(ssa{sv})`, `SaveFile(ssa{sv})`, `SaveFiles(ssa{sv})`: each gives `o` |
| `org.freedesktop.portal.OpenURI`, 3 | `OpenURI(ssa{sv})`, `OpenFile(sha{sv})`; `OpenDirectory` is refused with a reason until Files can be told a folder from outside |
| `org.freedesktop.portal.Settings`, 2 | `ReadAll(as)` gives `a{sa{sv}}`, `ReadOne(ss)` `v`, and the older `Read(ss)` a `v` with another `v` in it; the signal `SettingChanged(ssv)` |
| `org.freedesktop.DBus.Introspectable`, `Properties`, `Peer` | What `gdbus` and GTK ask |

Anything else: the error `org.freedesktop.DBus.Error.UnknownMethod`. An interface that isn't built isn't named, because programs go by that.

**A question and its answer.** The call gives the path `/org/freedesktop/portal/desktop/request/<sender>/<token>`: the sender's name without its `:`, each `.` as `_`, and `handle_token` from the options, or a random one. `handle_token` may hold letters, digits and `_`, at most 64; else `org.freedesktop.DBus.Error.InvalidArgs`. The signal `Response(ua{sv})` of `org.freedesktop.portal.Request` comes there, to the sender alone: 0 chosen, 1 the person didn't want to, 2 it couldn't be asked. `Close()` ends the question without an answer, and only its sender may call it.

Options of the boxes: `multiple`, `directory`, `filters` (`a(sa(us))`), `current_filter`, `current_name`, `current_folder` and `current_file` (bytes that end with a zero), `accept_label`, `modal`, `choices`. `choices` are answered with what they begin with, because AXIOM's box has no room for them; `accept_label` and `modal` are read and left out. An option of the wrong type is the same error, an unknown one nothing.

Answers: `uris` (`as`), each `file://` with every byte but letters, digits and `/-._~` written as `%XX`, so that a name that isn't text stays itself; `current_filter` when there were filters, as it was given, and left out when the person took the added `All files`; `choices`.

- `SaveFiles` asks for one folder and answers with one name in it for each of `files`. A name that is there gets ` (1)`, as the interface asks.
- `OpenURI` gives `http` and `https` to `/axiom/open`, which decides. `file:` is refused there, as the interface asks. `OpenFile` takes an open file, finds its path by `/proc/self/fd/N`, looks whether that is still the same file, and gives it to `/axiom/open`.
- `Settings`: `org.freedesktop.appearance`, `color-scheme` is 0 (no wish) until 72 has one, then 1 dark, 2 light. Everything else isn't there: `org.freedesktop.portal.Error.NotFound`.

**One box for one program at a time:** the kernel refuses a second over the same windows (16). Up to three more of the same sender wait in line, and begin when the one before has ended. The fifth, and whoever comes when 32 wait in all, gets 2. So does a program that is a service: it has nobody to ask (6).

### `PICK_FILE` (`0xA00D`), more than today

The first argument: 0 open, 1 save, **2 a folder.** Its upper 32 bits: for which program, or 0. **Only a process that the portal made may name one** (else error 1): its `Proc::starter` is the portal that the kernel started and holds, and its `Proc::exe` is still `/axiom/portal`. Somebody who starts that file by himself has another starter. Then the box is that program's (`belongs`), its name is in the box, `alone` is asked about *it*, its terminal decides whether the box comes in front (`ours` in `pick` compares `p.tty`, and the copy has none), and `Pick::starter` is that program, so that the box goes when it ends. One that nobody has: 3.

The request of six numbers: the flags get 2, **several files,** allowed with mode 0 only. The sixth is the address of a text of kinds, or 0. One line for each kind, a name, a tab, and patterns with a space between two: `Pictures<tab>*.png *.jpg`.

- The box says `<program> asks for files to open.` or `... asks for a folder.` For a folder, name and ending have to be 0.
- A pattern is `*`, `*.` with an ending, or a whole name. Capitals don't matter. At most 16 lines, 64 patterns each, 4,096 bytes; anything else is error 22. When saving, the kind only chooses what shows and never changes the name.
- The box shows the kind above its buttons; a click, or Tab and the arrows, goes to the next. `All files` is always the last, added when no kind has `*`. Folders always show. Which kind was chosen comes back in `rax`'s upper 32 bits, counted from 0.
- **Several:** Control with a click or the space key marks, Shift marks up to there, Control+A all files that show. Marks go when the folder changes. The line says `3 files marked`. The answer is the paths with a zero between two, at most 256 files and 64 KB; more can't be marked, and the line says so.
- **A folder:** files show, grey, and can't be chosen. The button says `Choose this folder`, and means the one that is open, or the marked one in it.
- The least room for an answer stays 4,096 bytes; with "several" it is 65,536, else error 34. The length in `rax` stays in the lower 32 bits, so nothing changes for today's callers.

`file-box` takes `--multiple` with `--separator`, `--directory`, and `--file-filter="Name | *.png *.jpg"`. A name that holds the separator ends as today, with the sentence and 255.

**What programs send is wider than that, and never an error.** Chromium writes `*.[pP][nN][gG]`: `ask.rs` of both programs makes a plain ending of letters in pairs. A kind with any other pattern, or beyond the limits, becomes `All files` under its own name. So `zenity` with odd filters goes on working as today.

A kind by its MIME name (type 1) becomes patterns by a table of 40 in `ask.rs`; `image/*` is all of them that begin so. One that isn't in the table makes the kind `All files`, never an empty list.

## Stages

1. **The bus:** the service, `add_bus`, the variables. `dbus-send` and `gdbus` reach it from the desktop.
2. **The box:** kinds, several, folders, in `PICK_FILE` and `file-box`.
3. **The portal:** files, links, light and dark.

## Done when

- On a disk with GTK 3 programs, one that uses `GtkFileChooserNative` opens three pictures chosen in AXIOM's box, and saves a fourth. A Qt program does the same, or `docs/STATUS.md` says what it lacked.
- Brave, if it is there, saves a page through the box of the portal, and the box stands over Brave's window.
- A disk without programs that use D-Bus has the same list (`/axiom/files`) as before, but for `/axiom/portal`.

## Tests

- `tests/portal.rs`: messages that `gdbus` and `dbus-daemon` of this computer wrote, read and written again to the same bytes; 200,000 damaged ones; each rule above broken once; every option with a wrong type; paths with every byte from 1 to 255.
- `the_desktop_has_a_bus`: `gdbus call --session` from the Terminal, from a program started in the menu, from one that `/axiom/as-person` started, and after `services again bus`. A GTK window that was open then has ended, and one started afterwards reaches the bus. `services off bus` is refused. The service file is the one in `/axiom/services.d`. A disk without D-Bus has no variable, nor has a safe start the portal's.
- `a_program_asks_by_the_portal`: a small program that keeps one connection open until `Response` came (`gdbus call` leaves the bus with its first answer, and the box would rightly go at once; it is good for `Settings`, `version` and wrong arguments): open, save, several, a folder, taken back by `Close`, the asking program ended, the second and the fifth question at once, one from a service, nonsense from one program while another's box is open, the portal ended by hand with a box open: the box goes, and a new portal answers. The title names the asking program, and the box lies over its window. A page opened by `OpenURI`: the app has no mark of a service and no limit of 512 MB.
- `a_program_asks_for_a_file` and its neighbours go on as they are. `attack` expects 22 today for mode 2 and for flag 2: those two lines change. New there: kinds by Tab, 257 files marked, a folder whose name isn't text.
- `attack`: `PICK_FILE` with each address of the request in the kernel, 17 kinds, a line without a tab, 65,535 bytes of room for several, mode 3, "several" with "save", another program's number from a program that isn't the portal, from `/axiom/portal` started by `attack` itself, and a number that nobody has.

## Open questions

- Should programs in rooms (46) reach the bus? Default: as the room's own files allow. Brave's pages have none; its main program does.
- `Inhibit`, `Notification`, `Account` of the portal? Default: not named, so programs take their other way.
- Two people at once? Default: with 50 the socket moves to `$RUN/bus`, and the service gets `as = "person"`. The place is in one constant.
- GTK programs start the help for blind people over the bus (`org.a11y.Bus`) and wait for it? **Not confirmed.** Default: if stage 1 shows a wait, `NO_AT_BRIDGE=1` goes into the variables until 58 has an answer to it.

## Documents to write from

- "D-Bus Specification", freedesktop.org: message format, names, `EXTERNAL`. `dbus-daemon(1)` for the settings.
- "XDG Desktop Portal" documentation, flatpak.github.io: `FileChooser`, `OpenURI`, `Settings`, `Request`. Check versions and types there.
- [13](13-clipboard.md) for `PICK_FILE`, [46](46-browser-and-office.md) for `file-box` and `open`, [63](63-services.md) for service files.
