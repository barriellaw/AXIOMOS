# 104. Files, Notes, Monitor and Settings as programs

**Status:** Not built.
**Needs first:** 101, stage 3 (how a test reads an app's window); 29, stage 2 for Monitor, Notes and Files, which can be made larger today; 103, stages 1 and 3 for Notes; 28, stage 3, 33 and 102, stage 3 for Files.

## Why

Four apps of the desktop run inside the kernel. A mistake in any of them stops the computer, with everything that is open: a wrong index in a list of files is a panic. They stand still with the desktop, and it with them, when a file is slow to read. And they are drawn by hand, beside a kit that does the same and
more. 35 put moving them off until "the kit has proved itself", and `docs/STATUS.md` still lists it. The kit is built, with an app and tests.

## In scope

- Monitor, Settings, Notes and Files as programs made with the kit, at `/axiom/`.
- What the kit lacks for that. What the kernel has to say that only it knows.
- One way to ask what a file is and whether it can run.
- Taking the old ones out.

## Out of scope

- New features. Each is moved as it is, with its sentences word for word. What 28, 29, 57, 74 and 78 want of them comes before or after, not with it.
- The desktop: windows, bar, menu, questions, `About`, messages, and the Terminal's window. They stay.
- **The box in which a person chooses a file.** It stays in the kernel for good; see Design.

## Design

**One at a time, the old one stays until the new one passes the old one's tests.** While one moves, the desktop takes `/axiom/<name>` when the file is there, and its own otherwise. The commit that takes the old one out is by itself, so it can be turned back.

**The box for files stays.** 13 draws it in the kernel, and 51 gives a program the right to a file because a person chose it there. If a program drew it, that program would decide who gets what, and a second one could look just like it. So `Body::Files` loses copying, renaming and all that 28 adds, and keeps listing and choosing.

**They get nothing that others don't,** but for one thing: only Notes may say which file its window shows (`WIN_FILE`). Monitor reads `/proc`. Settings writes the file that anybody could write, and says so to the kernel by the call that exists. That keeps the kernel's list of special programs short, and shows at once where the kit or a call isn't good enough for others either. What Files needs from the kernel is what 33 and 57 plan for all.

**In the kernel nothing is left as a spare.** Two of each would mean mending everything twice. In a safe start, the Terminal, messages and the box are enough to repair something, and the four are ordinary programs from the start-up disk, which is there or nothing is.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/monitor.rs` | **new** |
| `system/userland/src/bin/settings.rs` | **new** |
| `system/userland/src/bin/notes.rs` | **new** |
| `system/userland/src/bin/folders.rs` | **new**. Files: a program named `files` is already there, for tests |
| `system/userland/src/kit/ui.rs` | `page`, below; a menu on the right button; `list` with several marked |
| `system/userland/src/kit/page.rs` | **new**. Text of many lines. The logic is `system/kernel/src/notes.rs`, which moves here; the kernel includes it by `#[path]` until stage 5 |
| `system/kernel/src/desktop.rs` | Starts them and lifts their windows; loses the four, and their halves of `click`, `key` and `draw` |
| `system/kernel/src/sys.rs` | `0xA027` `WIN_FILE`; `0xA028` `REPLACE`; `0xA005` says more |
| `system/kernel/src/fs.rs` | `/proc/axiom`, `/proc/axiom-programs` |
| `system/kernel/src/settings.rs` | `choose` and `places` go; `apply` stays |
| `build.rs`, `tests/notes.rs`, `tests/settings.rs` | The new places |
| `docs/EXTENDING.md` | "Only one that needs kernel data" loses its example |

## Contracts

### For all four

- **The same words, sizes and keys as before.** The tests in `tests/axiom.rs` that open them go on. Where one waits for a line in the kernel's log, such as `question: ..`, it now waits for that text in the window, through 101's `controls` and `text`: a program can't write into the log. Before moving one, write down each sentence it shows; the new one's commit names any that changed, and why.
- **From press to window at most 0.3 seconds** (48's target for Notes), measured in QEMU with KVM, on the third start. At most 12 MB of memory that is its own.
- **One of each, but for Notes and Files.** Pressing `Monitor` twice brings the first to the front. The desktop does it: it knows which process it started for which menu line, and lifts its window while that process lives.
- **`WIN_FILE(window, path, len)`** (`0xA027`): "this window of mine shows this file"; `len` 0: none. The kernel keeps the path, with links followed, and the file's node if there is one; either being the same counts. **Telling is asking:** when another window has the file already, that one comes to the front, the answer is 1 and nothing is kept; else 0. So two that start at the same moment can't both have it. **Only windows of processes that were started from `/axiom/notes` count,** and only they may call it (else 1): otherwise any program could say
  that it has a file, and Notes would never open it. With `window` 0 a Notes that has no window yet claims the file for its process; the claim goes over to its first window, and ends with the process. So Notes asks before anything is on the screen, and ends at once when the answer is 1. While only a claim is there, there is nothing to bring to the front, and the second one ends all the same. It tells again after saving under another name; there a 1 is 28's sentence that the file is open in another window. 103's list takes the file from here.
- It can't start: the desktop's message as for any program, from `exec::identify` and `task::spawn`. Without memory: `There isn't enough free memory to open <name>.`, which the desktop says now, since the app can't.
- **When it ends by a mistake** the person reads the kernel's usual sentence, and everything else goes on. That is what this spec is for.
- **`REPLACE(path, path_len, bytes, len, seen)`** (`0xA028`), for every program: puts these contents into the file **in one step, if it is still the one in `seen`,** `{ number u64, version u64 }`. Otherwise 116, and nothing has changed. Afterwards `seen` has the new version.
  - `seen` all 0: only if nothing is there; the file is then made, as `open` makes one. `bytes` 0: changes nothing and fills `seen`, all 0 when nothing is there. Whoever reads a file asks before and after; the same twice means that it read one state.
  - It is `Node::replace`, which Notes uses today. **The file stays the same one,** with its number, its mode and its other names, and a program that has it open goes on with it. Links are followed. The right is that to write the file, or the folder when it is new. Memory is asked for first: 12. At most 64 MB: 27.
  - Exchanging two files by `renameat2` was looked at and turned down: a program that has the old file open goes on writing into one that is about to be deleted, and what is written between the exchange and the look at it is lost.
  - Changes through mapped memory raise no version, here as in Notes today. 40 has to keep the version for files that somebody asked about.
- **`/proc/axiom`**, for everybody, lines of a name and a value: `address`, `received`, `sent` (bytes), `safe-start yes|no`, `keeps yes|no` (`save::keeps`), `zone`, `clock`, `keys` as they are **in use**, and `clock-at-start` (97).

### Monitor

- Reads **`/proc/axiom-programs`**, `/proc/meminfo` and `/proc/axiom`, once a second. The first is new and has a line for each program with all that Monitor shows: number, state, time used, memory, `needed` or `-`, and last its name, between tabs. Three files for each program was turned down: each path below `/proc` makes all files of all programs anew (`refresh_proc`), so 100 programs would cost 30,000 times one, every second, with nobody else having a turn.
- The name is `Proc::name`, **never `comm`:** a program chooses that (`AGENTS.md`). It can come out of a command line, so every control character in it, and `\`, is written as `\xNN`: one with a line end could add a line of its own.
- `End program` sends 9 at once, as the old one does. An end by 9 without a `story` shows no message today, whoever sent it, and that stays. It offers every program, as now, a person's own services too, but for the watcher over services and the X server: those two are `needed`.
- `No network: this is a safe start` and the address with bytes in and out, from `/proc/axiom`.

### Settings

- If 107's stage 4 is built, the row `Sound when a terminal calls` comes along; it is a line in the settings file like the others.
- Reads and changes `/etc/axiom/settings` with `settings/text.rs`, by `#[path]`: `change` alters one line and nothing else. Then calls `SETTINGS` op 0. **What it shows is what is in use,** from `/proc/axiom`, as `AGENTS.md` wants, never what the file says. `These choices last until AXIOM is turned off.` from `keeps`.
- **In the order `choose` has:** the zone is looked for first; `/etc/axiom` is made if it isn't there; a link is followed, and the file it leads to is changed; one that leads nowhere, or something that is no file, gets the sentence of today; and `Programs keep their old time: /etc/localtime is no file.` stays. Read `choose` line by line before it goes.
- **Somebody else may write at the same moment:** it writes with `REPLACE`, and after a 116 it begins anew with the new contents, 3 times at most.
- **If 97 is built:** the row `Date and time` starts `/axiom/clock set ..` and `/axiom/clock ask` and shows what they print. Settings itself gets no right to set the clock: `set` asks for `admin` by 50's window, as 97 says. 51's `ALLOW` ops 2 and 3, which take a part of the kernel for granted, then know `/axiom/settings` by its place.
- The list of places comes from the same two files as today, read with `text::places`.

### Notes, and `page`

- `ui.page(id: &str, t: &mut Text, only: Option<&str>) -> bool`: the kit's many lines, with marking, undo, wheel, scroll bars and 13's keys. `Text` is what `notes.rs` has, with all its rules (`replace` asks for memory first, a line keeps its end), and `tests/notes.rs` follows it. In a program, asking first is `try_reserve`.
- Only lines in sight are measured and drawn. A file of 4 MB with one line scrolls as smoothly as today's.
- **Saving goes on being whole and asks before it writes over somebody's change.** Today the look and the write are one step, in which no other program has a turn. It stays one: `REPLACE`, with what Notes saw when it read the file or last saved it. After a 116 comes 28's question, and `Save mine` asks for the present `seen` and writes.
- **`fsync` comes after that, and its failing changes nothing:** with a full or silent disk the text is in the file, in memory, as it is today, and the desktop says what it says today about the disk. A person who wants to make a text shorter to get room must be able to.
- Drafts and event 15 as 103 says. **Notes writes its own drafts,** with the number that it got by making the file with "only if it isn't there". At its start the desktop looks into the folder and starts `/axiom/notes --draft <n>` for each, **and once when a Notes ends by a mistake,** a signal other than 9, with 103's `.opening` as the guard against going round; Notes does the renaming to `.opening` and back. The question at closing is the kit's own window.

### Files

- `readdir` and `stat`, and 02's watching of folders when it is there; until then a look once a second at the folder's time, and only while the window is in front.
- **What a file is:** the list shows a sign, a kind and whether it can run, for each. `0xA005` gives only the reason today. With a fourth argument of 1 it answers three lines: family, label, reason, the last one empty when it can run. Files asks for the lines in sight only.
- What a double-click does is `OPEN_PATH` (33). Copying, the bin, renaming and marks move as 28 built them. 28's stage 4, if it isn't built by then, is built in the program.
- The menu's `Files`, and `Open the folder` elsewhere, start `/axiom/folders PATH`.

## Stages

1. **Settings.** Its window has one size, so it waits for nothing in 29. `/proc/axiom` and `REPLACE`.
2. **Monitor.** After 29's stage 2: the kit asks for a window that can be made larger.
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
- `an_app_of_the_desktop_may_crash`: each of the four, by signal 11, 6 and 9, with work in it; Notes' draft comes back at once. After 9, which is what `End program` sends, no sentence is expected, and the draft comes back at the next start.
- `notes_opens_a_file_once`: twice from Files, from the Terminal, by a link, and while the first is stuck; a program that isn't Notes says it has the file.
- `notes_asks_before_it_overwrites`: another program that writes the file 10,000 times while Notes saves 100 times: no text of either is lost without a question. It writes in three ways: into the open file, by a new one that is renamed, and with `REPLACE`. A full save disk: a shorter text can be saved.
- `settings_change_one_line`: as `tests/settings.rs` has it, now from outside, with the file being replaced by somebody else in between.
- 200 programs while Monitor is open: a program that counts keeps at least nine tenths of its speed.
- `attack`: `REPLACE` on a folder, a pipe, `/proc`, a file one may not write, with 64 MB and without memory; `WIN_FILE` and the longer `0xA005` with addresses and lengths that lie, on another program's window, and from a program that isn't Notes; a Windows program whose name has a line end and a whole line of `/proc/axiom-programs` in it.

## Open questions

- The name of Files' program? Default: `folders`, and the window and the menu say `Files`.
- May the four be replaced by a person's own? Default: not here; 57 has the choice of what opens a kind of file.
- Terminal as well? Default: no. Its window is the kernel's view of a `Tty`, and it is what is left when nothing else starts.

## Documents to write from

- [35, a kit for apps](35-app-kit.md), "Contracts"; [28, Files and Notes](28-files-and-notes.md); [14, settings](14-settings.md); [13, the clipboard](13-clipboard.md).
- Linux manual pages: `proc(5)`, `inotify(7)`.
