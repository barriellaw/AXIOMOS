# 103. Turning off without losing work

**Status:** Not built.
**Needs first:** nothing for stages 1 to 3; 40 for how often drafts may be written; 51 for who may change the list of what was open.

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

**Nobody is ended without a person's press.** After a while the page says who is still there. It never counts down, but for a battery that is nearly empty.

**What comes back is what was open, not how it was.** The programs with the files they were started with, in their places. Saying more would be a promise that AXIOM can't keep for programs it didn't write.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/desktop.rs` | `Leaving`, the page; `ask_stop` begins it; the list is written and read; Notes' drafts |
| `system/kernel/src/open.rs` | **new**. The list of what was open, as text. Imports nothing from the kernel |
| `system/kernel/src/settings/text.rs` | The key `open-again` |
| `system/userland/src/kit/ui.rs` | `Event::Leave`, `ui.leaving()` |
| `system/userland/src/bin/winrun/gui.rs` | `WM_QUERYENDSESSION`, `WM_ENDSESSION` |
| `system/userland/src/bin/xserver/main.rs` | Passes over event 15; the closing that follows is as today |
| `tests/open_again.rs` | **new**. `open.rs`, without QEMU |

## Contracts

### Closing

`ask_stop(restart)` becomes `leave_desktop(why)`; `why`: 0 off, 1 restart, 2 sign out (50), 3 the battery is empty.

1. A second one while the first runs only changes `why`. New programs can't be started from the desktop meanwhile; one that starts another can.
2. The list of what is open is made now, before anything closes.
3. Every window without an owner, from the front to the back, gets **event 15 and then event 5**. Event 15: `[window, 15, why, seconds, 0, 0]`; `seconds` is 0 where there is no end. A program that doesn't know 15 passes over it (the kit and the server do, for every number they don't know) and does with 5 what it always does. One that knows it can put its work
   aside and close without a question. Notes with changes ask as today.
4. A window that is gone is done. A program of which a window is left may show its question: **questions of programs come to the front, one at a time,** and what is behind waits.
5. **After 3 seconds with something left the page comes,** at the side, not over the questions:

```
AXIOM is turning off.

Still open:
  Letter to Ana - Writer        has a question for you      [ Show ]
  Budget.xlsx                   isn't answering             [ Show ]  [ Close it anyway ]

[ Don't turn off ]                          [ Turn off anyway ]
```

- `has a question for you`: the program has made a new window since step 3, or has read event 5 and its window is still there. `isn't answering`: it hasn't read event 5 after 5 seconds. A person who presses `Cancel` in a program's own question finds it on this page as the first kind.
- `Don't turn off` ends it all. What has closed stays closed; the page then says `3 windows were closed.` with `Open them again`, which uses the list.
- `Turn off anyway` asks no second time, and says beside it what it means: `What isn't saved in these 2 windows will be lost.` Enter never presses it.
- When no window is left, or by that button: `stop(restart)`, and from there everything as today: `may_stop`, `main::leave`, services, `power`.
- **Programs without a window** (in a terminal): a Terminal in which something other than the shell is in front counts as a window, with `<name> is still running in it.` The shell alone closes without a word. A command begun with `&` isn't looked for.
- **With `why` 3** the page has 60 seconds, shown and counted, and then does `Turn off anyway`. Notes' drafts are written before.

### Windows and the kit

- `winrun` turns event 15 into `WM_QUERYENDSESSION` (`0x11`) to every top window of the program, `lParam` 0, 1 with `why` 1 or 3 (**not confirmed** what programs do with the bits; look at Wine's Notepad and one large program). All answered other than 0: `WM_ENDSESSION` (`0x16`) with 1, and the program ends when it comes back from it. One answered 0:
  `WM_ENDSESSION` with 0 to those that were asked, and the event 5 that follows is dropped, because the program has said that it wants to stay.
- `ui.leaving() -> Option<Why>`: in `Pass::Hear`, once. An app that calls it and then `ui.close()` isn't asked again by `on_close`.

### Opening again

`/var/lib/axiom/open-again`, written by the kernel, mode 600, at most 64 KB and 40 entries. One entry for each window without an owner, front one last:

```
program /programs/kcalc
word -style
word fusion
in /home/letters
place 200 140 640 480
```

- `program`, `word` and `in` hold names as bytes: what isn't printable ASCII, and `\`, as `\xNN`. Kinds: `program`, `notes` (with the file), `files` (with the folder), `terminal` (with the folder its shell is in), `monitor`, `settings`. An entry with anything unknown in it is left out, and the others count.
- For a program, what `task::spawn` was given for the one the desktop started, **not what `/proc` says it calls itself**. A program started by another, or typed in a terminal, isn't in the list. **A terminal comes back empty:** nothing that ran in it is started again.
- **Read once,** at the start of the desktop, and deleted before the first program is started, so that a program that brings AXIOM down doesn't do so at every start. In a safe start it is left alone and nothing is opened.
- Each window with a `place` gets it if it lies on the screen, at least its title. For a program: the first window it makes within 20 seconds.
- A file that is gone: `notes` and `files` say so in one message for all: `Not opened again, because they aren't there any more: <names>.` A program that is gone: the same sentence.
- **`open-again yes`** or `no` in `/etc/axiom/settings`, and a row in Settings: `Open again what was open`. Without a line: after `Restart` yes, after `Turn off` no. After 53's update always.
- Left out: tries (73), what an assistant started (79), and everything on a station (81).
- From 51 on only the kernel may write the file: an app that could would start something of its own at every start. It is on 51's list "What runs later".

### Drafts

While a Notes window has changes, its whole text is written to `/var/lib/axiom/drafts/<number>` 5 seconds after the last key, and at the latest every 30 seconds: first a line with the path as above, then the text. Mode 600. It goes when the text is saved, or thrown away by a person's `Don't save`.

At the start of the desktop, for each draft that is there: Notes opens with that text, marked as changed, and the bar says `This wasn't saved last time.` When the file on the disk is newer than the draft, 28's question about a newer file comes when saving, as always. A draft on a full disk: `Notes can't keep a draft: the disk is full.` once.

## Stages

1. **Asking everybody:** `leave_desktop`, event 15, the page.
2. **`winrun`** and the kit.
3. **Drafts.**
4. **Opening again.**

## Done when

- With a changed text in Notes, in Wine's Notepad, in an X11 program and a job in a Terminal, `Turn off` turns nothing off until each was dealt with, and each can be saved on the way.
- The plug pulled while somebody types in Notes: at most the last 30 seconds are missing after the start.
- Restart with six windows open: they are there again, in their places.

## Tests

- `tests/open_again.rs`: there and back with names of every byte; cut, huge and nonsense files never panic; 41 entries.
- `turning_off_asks_everybody`: `to-do`, `clicker.exe`, `yad`, `stuck`, which never answers, and `sleep` in a Terminal. Every button of the page. A program that makes a new window each time one closes: the page is still there and `Turn off anyway` works.
- `notes_keeps_a_draft`: the power cut as in `a_power_cut_at_any_write_leaves_a_whole_save`; drafts of two windows; one of a file that was changed meanwhile.
- `what_was_open_comes_back`, and `a_program_that_stops_axiom_does_so_once`: with `crash_on_purpose` behind the first program of the list.
- 28's tests of turning off still pass, or say in the commit why their words changed.
- `attack`: a program that floods the desktop with windows while it turns off; a list of what was open with addresses in place of numbers.

## Open questions

- After `Turn off`, open again as well? Default: no. Who turns a computer off mostly has finished; who restarts it hasn't.
- Tell a program in a Terminal, with signal 1? Default: yes, when its window closes, which is what happens today.
- Keep drafts for the kit's apps too? Default: only through what an app writes itself. 104's Notes takes this over when it leaves the kernel, with the same files.

## Documents to write from

- [28, Files and Notes](28-files-and-notes.md), "Questions"; [43, power](43-power.md); [63, services](63-services.md), "Turning off".
- Microsoft Learn: `WM_QUERYENDSESSION`, `WM_ENDSESSION`, "Shutdown Changes for Windows Vista".
