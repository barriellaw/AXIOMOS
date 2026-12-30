# 103. Turning off without losing work

**Status:** Not built.
**Needs first:** nothing for stages 1 to 4; 40 for how often drafts may be written; 50 for several people; 51 for who may change what is kept here; 90, stage 2 for which X11 program has which window.

## Why

Promise 2 of `docs/MAIN_OS.md` says that work isn't lost. `ask_stop` in `system/kernel/src/desktop.rs` looks for `Body::Notes` with changes and for nothing else. A letter in a Linux or Windows program that isn't saved is gone, without a word, when somebody presses `Turn off`. After a restart the desktop is empty, so
people put restarts off, and with them the updates of 53. And 43 will turn a laptop off by itself at 3% of battery.

## In scope

- Asking every window before turning off, and showing which ones still wait.
- Telling programs that it is the computer that ends, not only their window.
- Opening again what was open.
- Notes keeps what is typed, also when the power goes.

## Out of scope

- Keeping other programs' memory over a restart. Too much can't be put back: connections, open files, windows' insides.
- Sleep: 43. Services: 63 has its own order, and it stays. Updates: 53 decides when.
- `reboot` and `poweroff` in a script (`0xA006`): the script decided, as 28 says.

## Design

**The windows close, one by one, as if a person closed each.** Every program already knows that: it asks about its own work in its own words. When the last window is gone, AXIOM turns off. A list of "programs with unsaved work", which programs would have to report, was turned down: almost none would, and AXIOM would say that all is well.

**Nobody who still has a window is ended without a person's press.** After a while the page says who is still there. It never counts down, but for a battery that is nearly empty.

**What comes back is what was open, not how it was.** The programs with the files they were started with, in their places. Saying more would be a promise that AXIOM can't keep for programs it didn't write.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/desktop.rs` | `Leaving`, the page; `ask_stop` begins it; the list is written and read; Notes' drafts |
| `system/kernel/src/open.rs` | **new**. The list of what was open and the head of a draft, as text. Imports nothing from the kernel |
| `system/kernel/src/settings/text.rs` | The key `open-again` |
| `system/kernel/src/main.rs` | With an empty battery nothing is asked any more |
| `system/userland/src/kit/ui.rs` | `Event::Leave`, `ui.leaving()` |
| `system/userland/src/bin/xserver/input.rs` | The third value of event 5 |
| `system/userland/src/bin/winrun/res.rs` | An open menu closes at 5 and 15 and hands both on to `pump`. Today its loop drops them |
| `system/userland/src/bin/winrun/gui.rs` | `WM_QUERYENDSESSION`, `WM_ENDSESSION`; `DefWindowProcA` and `DefWindowProcW` answer 1 to the first |
| `tests/open_again.rs` | **new**. `open.rs`, without QEMU |

## Contracts

### Closing

`ask_stop(restart)` becomes `leave_desktop(why)`; `why`: 0 off, 1 restart, 2 sign out (50), 3 the battery is empty.

1. **Can the files be kept?** `save::may_stop` is asked first, while everything is still open, and what it says today comes then. With `why` 3 it goes on whatever the answer.
2. A second one while the first runs only changes `why`. New programs can't be started from the desktop meanwhile; one that starts another can.
3. The list of what is open is made now, before anything closes, and stays in memory.
4. Every program with a window gets **event 15 once,** on its frontmost window without an owner: `[window, 15, why, seconds, 0, 0]`; `seconds` is 0 where there is no end. Then every window without an owner, from the front to the back, gets **event 5**, with a 2 as its third value: nobody pressed this window's button. `xserver` ends a program at once that can't be asked (one without `WM_DELETE_WINDOW`); with a 2 it leaves it alone, and it stands on the page. **Terminals come last,** when no program has a window any more. A program that doesn't know 15 passes over it (the kit, `winrun` and `xserver` do, for every number they don't know) and does with 5 what it always does. One that knows it can put its work
   aside and close without a question. Notes with changes ask as today.
5. **Done is a program that has ended,** not one whose window is gone: many write their file or their settings after that, and `power` waits for nobody. For X11 programs it is the process that the desktop started. One that had a window and is still there without one: the page says `<name> is finishing`; after 10 seconds it gets signal 15, and 5 seconds later nobody waits for it any more. It has no window left to ask with. New windows of programs, which are mostly their questions, come to the front as always.
6. **After 3 seconds with something left the page comes:**

```
AXIOM is turning off.

Still open:
  Letter to Ana - Writer        is still open                    [ Show ]
  Paint                         waits for you to choose a file   [ Show ]
  Budget.xlsx                   isn't answering                  [ Show ]  [ Close it anyway ]

[ Don't turn off ]                          [ Turn off anyway ]
```

- **Nothing covers the page:** it is drawn over every window at the right edge, 420 dots wide, and moves to the left one when a program's newest window lies under it. Its buttons take no press in the first half second: it comes by itself, and a click may be meant for something else.
- `isn't answering`: it hasn't read event 5 after 5 seconds, as today's rule for a program that is stuck. `waits for you to choose a file`: the box is open, and it gets no event until it is closed. Everything else: `is still open`. **The page doesn't say that a program has a question:** the kernel can't know that.
- **X11 programs:** the server reads for all of them, so theirs always say `is still open`, and have `Close it anyway` after 5 seconds. It sends event 5 with a 1 as its third value, and the server then ends that one program whatever it said. Without the 1 a program that shows its question has been heard, and would only be asked again; never signal 9 to the window's process, which is the server. When the server itself hasn't read for 5 seconds, all of them say `isn't answering`, in one row: `Linux programs with windows`.
- `Don't turn off` ends it all. What has closed stays closed; the page then says `3 windows were closed.` with `Open them again`: those entries of the list whose program or window is gone. The list goes when the page is closed.
- `Turn off anyway` asks no second time, and says beside it what it means: `What isn't saved in these 2 windows will be lost.` Windows of Notes are counted there until stage 3. From then on the button first writes every draft and calls `save::now()`, and in their place stands `Notes keeps what you typed.`, but only when `save::keeps()`. If the writing fails, the page stays and says so. Enter never presses it. A box for a file that is open is closed with "nothing chosen".
- When nobody is left, or by that button: **the list is written, or an old one deleted, as `open-again` says;** then `stop(restart)`, and from there everything as today: `main::leave`, services, `power`.
- **Programs without a window** (in a terminal): a Terminal in which something other than the shell is in front counts as a window, with `<name> is still running in it.` So does one whose session has any other process than the shell, begun with `&` for instance: closing a Terminal sends 9 to all of them, and `kcalc &` would be ended in the middle of its question. The shell alone closes without a word.
- **With `why` 3** the page has 60 seconds, shown and counted, and then does `Turn off anyway`. **Not confirmed** that 3% lasts that long: measure it with 43 on the reference PC. Drafts are written first. Then neither `stop` nor `services` asks `may_stop` again: it calls `leave(false, false)`. Programs that saved meanwhile may have filled the disk, and AXIOM would stay on, with everything closed, until the battery is empty.

### Windows and the kit

- `winrun` turns event 15 into `WM_QUERYENDSESSION` (`0x11`) to every top window of the program, and **holds event 5 back until all have answered:** `pump` takes all events at once, and `WM_CLOSE` would be there first. `lParam`: 0 for off and restart, `0x80000000` for signing out, `0x40000000` for the battery. Never 1: that asks a program to save by itself without asking.
  - `DefWindowProc` answers 1 to it. Today it answers 0 to all it doesn't know, which here would mean "I want to stay".
  - One answered 0: `WM_ENDSESSION` (`0x16`) with 0 to those that were asked, and no `WM_CLOSE`: the program has said that it wants to stay.
  - All answered 1, at least one of them in its own code: it has looked after its work. `WM_ENDSESSION` with 1, and the program ends when that comes back.
  - All 1, and all by `DefWindowProc`: the program knows nothing of this. `WM_ENDSESSION` isn't sent; `WM_CLOSE` follows, and it asks as it always does.
- `ui.leaving() -> Option<Why>`: in `Pass::Hear`, once. An app that calls it and then `ui.close()` isn't asked again by `on_close`.

### Where it is kept

`~/.local/state/axiom/`, mode 700: the list as `open-again`, drafts in `drafts/`. In the home, because from 50 on every person has a desktop of their own, and nobody may get another's windows or texts. From 51 on only the kernel and AXIOM's own programs may write there, since an app that could would start something of its own at every start; **51's list "What runs later" gets a line for it.** On a station (81) it goes with everything else.

### Opening again

At most 64 KB and 40 entries, front one last. **One for each program that the desktop started,** from the menu, a file or this list, and that still runs; and one for each window of the desktop's own:

```
program /programs/kcalc
word -style
word fusion
in /home/letters
place 200 140 640 480
```

- `program`, `word` and `in` hold names as bytes: what isn't printable ASCII, and `\`, as `\xNN`. Kinds: `program`, `notes` (with the file), `files` (with the folder), `terminal` (with the folder its shell is in), `monitor`, `settings`. An entry with anything unknown in it is left out, and the others count.
- For a program, what `task::spawn` was given, **not what `/proc` says it calls itself**. The desktop keeps that from now on: `quiet` has only the process and its terminal. A program started by another, or typed in a terminal, isn't in the list. **A terminal comes back empty:** nothing that ran in it is started again.
- One `place` for each of its windows without an owner. An X11 program's windows belong to the server: until `PLAY` op 1 (90) says whose they are, its entry has none.
- **Read once,** at the start of the desktop. **Then it is deleted, `save::now()` is called, and only then is the first program started.** Without that the deletion would reach the disk up to 30 seconds later, and a program that brings AXIOM down would do so at every start. In a safe start it is left alone and nothing is opened.
- The first windows a program makes within 20 seconds get its places, in order, if at least the title lies on the screen.
- What is gone is said in one message for all: `Not opened again, because they aren't there any more: <names>.`
- **`open-again yes`** or `no` in `/etc/axiom/settings`, and a row in Settings: `Open again what was open`. Without a line: after `Restart` and an empty battery yes, after `Turn off` and signing out no. A list that is there at the start is always opened: whether to was decided when it was written. A line holds after 53's update as well.
- Left out: tries (73), what an assistant started (79), and everything on a station (81). A person who has forbidden an app `start-up` (51) hasn't forbidden this: it was open, and they were asked by the row in Settings.

### Drafts

While a Notes window has changes, its whole text is written to `drafts/<n>` 5 seconds after the last key, and at the latest every 30 seconds, and `save::now()` is called. `<n>` is the lowest number for which neither `<n>` nor `<n>.opening` is there; **no rename in that folder ever replaces a file** (`renameat2`, flag 1), or a new text would take the place of the one that was kept; the window keeps it. Windows' own numbers begin at 1 at each start and would write over an old draft.

- First lines, as in the list: `path`, and `was <length> <sum>`, the length and SHA-256 of the file as it was read or last saved; then an empty line and the text. The file's number and version, by which 28 notices a change, are new after each start.
- It goes when the text is saved, or thrown away by a person's `Don't save`.
- **At the start of the desktop, before the list:** for each draft Notes opens with that text, marked as changed, and the bar says `This wasn't saved last time.` The list then leaves out a window for that file. When the file no longer has that length and sum, 28's question about a newer file comes when saving.
- **One that stops AXIOM does so once:** before a draft is opened it gets the ending `.opening`, saved; after the window was drawn, its name back. One found with that ending isn't opened, and Notes says where it lies: `A text that wasn't saved is in <path>.` In a safe start none is opened, with the same sentence.
- A full disk: `Notes can't keep a draft: the disk is full.` once.

## Stages

1. **Asking everybody:** `leave_desktop`, event 15, the page.
2. **`winrun`** and the kit.
3. **Drafts.**
4. **Opening again.**

## Done when

- With a changed text in Notes, in Wine's Notepad, in an X11 program and a job in a Terminal, `Turn off` turns nothing off until each was dealt with, and each can be saved on the way.
- The plug pulled while somebody types in Notes: at most the last 35 seconds are missing after the start.
- Restart with six windows open: they are there again, in their places.

## Tests

- `tests/open_again.rs`: there and back with names of every byte; cut, huge and nonsense files never panic; 41 entries.
- `turning_off_asks_everybody`: `to-do`, `clicker.exe`, `yad`, `stuck`, which never answers, and `sleep` in a Terminal. Every button of the page. A program that makes a new window as large as the screen each time one closes: the page is still there and `Turn off anyway` works. Two X11 programs, one of them stopped: `Close it anyway` ends that one alone. One that shows its question: the button ends it. One without `WM_DELETE_WINDOW`: nothing happens to it before a press. `yad &` typed in a Terminal. A Windows program with its menu open. One that writes its file 2 seconds after its window has gone: the file is there after the start. A disk that can't be written: AXIOM says so before anything closes.
- `windows_programs_are_asked`: three samples: one that knows nothing of `WM_QUERYENDSESSION` and asks at `WM_CLOSE`; one that says 0; one that saves and says 1.
- `notes_keeps_a_draft`: the power cut as in `a_power_cut_at_any_write_leaves_a_whole_save`; drafts of two windows; one of a file that was changed meanwhile; an old draft beside a new window; `crash_on_purpose` while one is opened, then a new window with changes, then another start: both texts are there.
- `what_was_open_comes_back`, and `a_program_that_stops_axiom_does_so_once`: with `crash_on_purpose` behind the first program of the list.
- 28's tests of turning off still pass, or say in the commit why their words changed.
- `attack`: a program that floods the desktop with windows while it turns off; a list of what was open with addresses in place of numbers.

## Open questions

- After `Turn off`, open again as well? Default: no. Who turns a computer off mostly has finished; who restarts it hasn't.
- Tell a program in a Terminal, with signal 1, before 9? Default: yes, 1 and 5 seconds later 9; today it is 9 at once. In stage 1, for every closing of a Terminal.
- Keep drafts for the kit's apps too? Default: only through what an app writes itself. 104's Notes takes this over when it leaves the kernel, with the same files.

## Documents to write from

- [28, Files and Notes](28-files-and-notes.md), "Questions"; [43, power](43-power.md); [63, services](63-services.md), "Turning off".
- Microsoft Learn: `WM_QUERYENDSESSION`, `WM_ENDSESSION`, "Shutdown Changes for Windows Vista".
