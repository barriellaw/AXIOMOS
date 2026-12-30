# 104. Files, Notes, Monitor and Settings as programs

**Status:** Not built.
**Needs first:** nothing for stages 1 and 2; 103, stages 1 and 3 for Notes; 28, 33 and 102 for Files.

## Why

Four apps of the desktop run inside the kernel. A mistake in any of them stops the computer, with everything that is open: a wrong index in a list of files is a panic. They stand still with the desktop, and it with them, when a file is slow to read. And they are drawn by hand, beside a kit that does the same and
more. 35 put moving them off until "the kit has proved itself", and `docs/STATUS.md` still lists it. The kit is built, with an app and tests.

## In scope

- Monitor, Settings, Notes and Files as programs made with the kit, at `/axiom/`.
- What the kit lacks for that. What the kernel has to say that only it knows.
- Taking the old ones out.

## Out of scope

- New features. Each is moved as it is, with its sentences word for word. What 28, 29, 57, 74 and 78 want of them comes before or after, not with it.
- The desktop: windows, bar, menu, questions, `About`, messages, and the Terminal's window. They stay.
- **The box in which a person chooses a file.** It stays in the kernel for good; see Design.

## Design

**One at a time, the old one stays until the new one passes the old one's tests.** While one moves, the desktop takes `/axiom/<name>` when the file is there, and its own otherwise. The commit that takes the old one out is by itself, so it can be turned back.

**The box for files stays.** 13 draws it in the kernel, and 51 gives a program the right to a file because a person chose it there. If a program drew it, that program would decide who gets what, and a second one could look just like it. So `Body::Files` loses copying, renaming and all that 28 adds, and keeps listing and choosing.

**They get nothing that others don't.** Monitor reads `/proc`. Settings writes the file that anybody could write, and says so to the kernel by the call that exists. That keeps the kernel's list of special programs short, and shows at once where the kit or a call isn't good enough for others either. What Files needs from the kernel is what 33 and 57 plan for all.

**In the kernel nothing is left as a spare.** Two of each would mean mending everything twice. In a safe start, the Terminal, messages and the box are enough to repair something, and the four are ordinary programs from the start-up disk, which is there or nothing is.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/monitor.rs` | **new** |
| `system/userland/src/bin/settings.rs` | **new** |
| `system/userland/src/bin/notes.rs` | **new** |
| `system/userland/src/bin/folders.rs` | **new**. Files: a program named `files` is already there, for tests |
| `system/userland/src/kit/ui.rs` | `page`, below; a menu on the right button; `list` with several marked |
| `system/userland/src/kit/page.rs` | **new**. Text of many lines. The logic is `system/kernel/src/notes.rs`, which moves here |
| `system/kernel/src/desktop.rs` | Starts them; `front`, below; loses the four, and their halves of `click`, `key` and `draw` |
| `system/kernel/src/fs.rs` | `/proc` shows what only Monitor knows today |
| `system/kernel/src/settings.rs` | `choose` and `places` go; `apply` stays |
| `build.rs`, `tests/notes.rs`, `tests/settings.rs` | The new places |
| `docs/EXTENDING.md` | "Only one that needs kernel data" loses its example |

## Contracts

### For all four

- **The same words, sizes and keys as before.** The tests in `tests/axiom.rs` that open them go on unchanged but for places on the screen. Before moving one, write down each sentence it shows; the new one's commit names any that changed, and why.
- **From press to window at most 0.3 seconds** (48's target for Notes), measured in QEMU with KVM, on the third start. At most 12 MB of memory that is its own.
- **One of each, but for Notes and Files.** Pressing `Monitor` twice brings the first to the front. The desktop does it: it knows which process it started for which menu line, and lifts its window while that process lives.
- **Notes with a file that is already open** brings that window up. `/axiom/notes PATH` asks by a local socket, `/run/notes`, which the first one listens at: one line with the path, answer `open` or `no`. Nobody listens, or no answer in a second: it opens its own window.
- It can't start: the desktop's message as for any program, from `exec::identify` and `task::spawn`.
- **When it ends by a mistake** the person reads the kernel's usual sentence, and everything else goes on. That is what this spec is for.

### Monitor

- Reads `/proc/<n>/stat`, `status`, `cmdline`, and `/proc/meminfo`, once a second. Names come from `/proc/<n>/exe`'s last part, **never from `comm`:** a program chooses that (`AGENTS.md`). For what `Proc::name` makes for people out of a Windows program's name, `/proc/<n>/status` gets a line `AxiomName:`, through `name::shown`.
- `End program` sends 15, and 9 after 5 seconds, as the old one does; look there first (`Body::Monitor` in `click`), and keep whatever it really does. AXIOM's own needed parts aren't offered; the desktop tells them by `Proc::service`, so `status` gets `AxiomService: yes`.

### Settings

- Reads and changes `/etc/axiom/settings` with `settings/text.rs`, by `#[path]`: `change` alters one line and nothing else. Writes a new file beside it and renames it over the old one, then calls `SETTINGS` op 0. **What it shows is what is in use,** as `AGENTS.md` wants: `SETTINGS` gets op 2, which gives lines `zone Europe/Lisbon`, `clock 24`, `keys pt`, from `settings::now` and `layout`.
- The file is a link or a folder, or larger than what `small` reads: no change, and the sentence `choose` gives today.
- The list of places comes from the same two files as today, read with `text::places`.

### Notes, and `page`

- `ui.page(id: &str, t: &mut Text, only: Option<&str>) -> bool`: the kit's many lines, with marking, undo, wheel, scroll bars and 13's keys. `Text` is what `notes.rs` has, with all its rules (`replace` asks for memory first, a line keeps its end), and `tests/notes.rs` follows it. In a program, asking first is `try_reserve`.
- Only lines in sight are measured and drawn. A file of 4 MB with one line scrolls as smoothly as today's.
- Saving goes on being whole: a new file beside it, `fsync`, mode and times as before, then `renameat2`. **Through a link to the file it leads to.** Where that can't be done, as in a folder without rights or with a second name for the file, it writes over the old one, after a copy in the drafts (103). The old one uses `Node::replace`, which keeps the file's number; so 13's
  and 28's test for "changed by another program" goes by number, version and time, and has to be read again here.
- "Changed since you opened it": `stat`'s number, length, both times in nanoseconds. That can miss a change that a program hid by setting the time back; `ctime` shows it.
- Drafts and event 15 as 103 says. The question at closing is the kit's own window.

### Files

- `readdir` and `stat`, and 02's watching of folders when it is there; until then a look once a second at the folder's time, and only while the window is in front.
- What a double-click does is `OPEN_PATH` (33), which asks `exec::identify` as the desktop does. Copying, the bin, renaming and marks: 28, whose stages 2 to 4 are built **in the program and not in the kernel** if this spec's stage 4 comes first. Whoever starts either looks at the other's state.
- `front`: the menu's `Files`, and `Open the folder` elsewhere, start `/axiom/folders PATH`.

## Stages

1. **Monitor.** Nothing can be lost in it, and it shows what the kit lacks.
2. **Settings.**
3. **Notes,** with `page`. Not before 103's page asks everybody: `ask_stop` finds Notes only while it is in the kernel.
4. **Files.**
5. **The rest goes:** `system/kernel/src/notes.rs`, and what only those four used in `desktop.rs`, `gfx.rs` and `settings.rs`. The numbers before and after are written here: lines and bytes of the kernel.

## Done when

- The four are programs, each ended with signal 11 in the middle of its work, and the desktop and the others go on.
- `desktop.rs` has no `Body::Notes`, `Monitor` or `Settings`, and its `Files` only chooses.
- Every sentence in `docs/specs/14-settings.md`, `13-clipboard.md` and `28-files-and-notes.md` that a person can see in them is still shown by a test.

## Tests

- The old ones, first of all.
- `tests/kit.rs`: `page` against `Text` alone, 100,000 random keys and drags, wide letters, a line of 1 MB.
- `an_app_of_the_desktop_may_crash`: each of the four, by signal 11, 6 and 9, with work in it; Notes' draft comes back.
- `notes_opens_a_file_once`: twice from Files, from the Terminal, by a link, and while the first is stuck.
- `settings_change_one_line`: as `tests/settings.rs` has it, now from outside, with the file being replaced by somebody else in between.
- `attack`: `SETTINGS` op 2 with addresses and lengths that lie. The socket of Notes with a megabyte without a line end.

## Open questions

- The name of Files' program? Default: `folders`, and the window and the menu say `Files`.
- May the four be replaced by a person's own? Default: not here; 57 has the choice of what opens a kind of file.
- Terminal as well? Default: no. Its window is the kernel's view of a `Tty`, and it is what is left when nothing else starts.

## Documents to write from

- [35, a kit for apps](35-app-kit.md), "Contracts"; [28, Files and Notes](28-files-and-notes.md); [14, settings](14-settings.md); [13, the clipboard](13-clipboard.md).
- Linux manual pages: `proc(5)`, `renameat2(2)`, `inotify(7)`.
