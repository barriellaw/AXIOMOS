# 51. Apps that ask before they reach

**Status:** Not built.
**Needs first:** 46 (stages 1 and 4), 50; 116 for stage 4.
**Needed by:** 56, 60, 61, 67, 68, 69, 70, 73, 74, 76, 78, 79, 80, 81.

## Why

Any program a person starts can read every file they have, look at every window, and send it all
away. Accounts (50) keep people apart, not a person from a bad program. `AGENTS.md` says "safe for
trusted programs only", and people download programs they shouldn't trust. This spec is what would
let that sentence go.

## In scope

- For each app: what it may reach, asked when it first tries, remembered, and easy to take back.
- The same for Linux, Windows and DOS programs.
- Defences against what one program can learn from the processor about another.

## Out of scope

- Deciding whether an app is good: 56. Company rules: 61. Mistakes in the kernel itself: 20, which
  must be finished before the claim is made.
- Programs' own sandboxes: 46. Trying a program with everything it does set aside: 73. Showing
  where each app connected: 74. `machines`, the right to run whole systems: 68.

## Design

**Ask at the moment of use, in words about the thing.** A list of permissions at installing was
turned down: people press yes. An app that opens a file through the system's file box needs no
question at all: choosing the file is the answer.

**The kernel holds the rule, not the program.** An app is a set of programs started from one place.
Each `Proc` carries its app's number, children inherit it, and nothing can change it. The checks
sit beside 50's in the same few functions.

**An unmodified program must not break.** An answer of "no" looks like something it already
handles: a missing file, no network, no camera.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/allow.rs` | **new**. Apps, their permissions, the question, the last uses |
| `system/kernel/src/fs.rs` | `may` (50) asks `allow` too; an app's own home folder |
| `system/kernel/src/sock.rs`, `system/kernel/src/net/` | Which app is at which end |
| `system/kernel/src/desktop.rs` | The questions; the page in Settings |
| `system/kernel/src/sys.rs` | `0xA015` `ALLOW` |
| `system/kernel/src/arch.rs`, `task.rs` | Stage 5 |
| `system/samples/` | A hostile program for the tests |

## Contracts

### The permissions

| Name | Without it | The question |
|---|---|---|
| `files` | The app sees its own folder, and files picked for it | `<app> wants to open your files in <folder>.` |
| `network` | No connection leaves | Asked only of apps from outside the store |
| `local-network` | Computers and printers nearby can't be reached | `<app> wants to find devices on your network.` |
| `camera`, `microphone` | None is there | `<app> wants to use the camera.` |
| `screen` | A picture of the app's own windows only | `<app> wants to record your screen.` The person picks which window |
| `input` | Keys, and controllers (88), only while its window is in front; no made-up keyboard or mouse | `<app> wants to see everything you type.` In red |
| `bluetooth`, `usb`, `printer` | None is there | `<app> wants to use <device>.` |
| `card` (77) | None is there | `<app> wants to use your card to prove who you are.` |
| `location` | Error | `<app> wants to know where you are.` |
| `notices` | Its notices go to the list, silently | `<app> wants to show you notices.` |
| `background` | Stopped a minute after its last window closes | `<app> wants to keep running after you close it.` |
| `start-up` | Not started by itself | `<app> wants to start when you sign in.` |
| `assist` | Can't read or press other apps' controls | `<app> wants to read and control other apps.` In red |
| `admin` | See 50 | 50's window, each time |
| `machines` | `/dev/kvm` can't be opened (68) | `<app> wants to run whole systems.` |

- Buttons: `Allow`, `Only this time`, `Don't allow`. With a controller `Don't allow` is marked first (91). Escape and closing mean `Don't allow`. No
  button is chosen beforehand, and none works in the first half second, so that a press meant for
  something else doesn't answer.
- Asked twice at most; after two times no, only Settings changes it (for an assistant's task, 79: until that
  task ends). At most one question at a
  time; a program that is refused 100 times a second is just refused.
- Settings shows for each app what it may do and when it last did. Permissions not used for 90 days
  are taken back, with a line in the notices.

### What an app is

From the store: its name in the list (56). Otherwise the file that was started, with its SHA-256; a
changed file is a new app, and says so. The terminal is an app with everything of the person's, and
programs started in it by typing belong to it; `ask <program>` starts one as an app of its own. A
program kept after a try (73) is one app with everything it installed, whatever its files are
called. A program whose recipe says `assistant = true` doesn't belong to the terminal either: `exec` starts
it through `/axiom/assist` (79).

### Files

- An app's home folder is `/home/<person>/.apps/<app>/`, shown to it as `$HOME`. Folders such as
  Documents appear in it and are asked for on first use.
- A file chosen in the box (`PICK_FILE`, spec 13) or dropped on the app's window is given to that
  app, that one file, until it closes; `recent files` keep working for 30 days.
- X11 programs use the box through the "desktop portal" on D-Bus, which GTK, Qt and Chromium
  programs know.
- Never given by `files`, whatever is answered: `/etc/accounts`, other apps' folders, the keeper's
  store (49), Brave's passwords, and the places below. Each needs its own yes, by name, where there
  is one.
- **What runs later, or lets someone in.** The one list; 69, 72 and 73 use it, and `allow.rs` has
  it as a table:

  | Place | For an app |
  |---|---|
  | `/etc/axiom`, `~/.config/axiom`: settings, `run` shortcuts, services | Never |
  | `~/.config/autostart`, the Start menu's `Startup`, `Run` keys of the registry | `start-up` |
  | What a shell reads at start: `~/.profile`, `~/.bashrc`, `~/.bash_profile`, `~/.bash_login`, `~/.zshrc`, `~/.zshenv`, `~/.zprofile`, `~/.config/fish` | Its own yes, by name |
  | `~/.ssh`, and where tools keep keys: `~/.netrc`, `~/.git-credentials`, `~/.config/gh`, `~/.aws`, `~/.config/gcloud`, `~/.azure`, `~/.kube`, `~/.docker/config.json`, `~/.gnupg` | Its own yes, by name |

  These are the person's own; copies in an app's home folder start nothing. Whoever makes AXIOM
  start something from another place adds it here first.
- `~/.local/state/axiom` can be written by AXIOM's own programs only, and there is no yes for it.

### Windows, copying, D-Bus

- An X11 program can't read another program's window, send it keys, or hear its keys. Spec 07's
  server gives each app its own view of the window tree.
- Reading the clipboard without a key or a press of the mouse by the person in that program's window within the last second: refused, and shown once as a small line (102 has what files need besides). For X11 programs it is `xserver` that reads: judge the program it reads for.
- D-Bus: each app talks to the services named in its recipe.

### `ALLOW(op, buf, len)` (`0xA015`)

0 what may I do, as lines `name=yes|no|ask`. 1 ask for a name now. 2 list all apps, 3 change one:
only for Settings, which is known by its place on the checked system disk (52), or is a part of the kernel, as the window of 14 is, and then needs no call; 2 also for `/axiom/care` (78).

## Stages

1. **The app's number and `files`,** for programs from outside the store. The hostile program can't
   read Documents.
2. **Questions, Settings.**
3. **Network, camera, microphone, screen, input,** and X11's walls.
4. **The portal:** 116 has made it, with boxes, links, and light or dark. Here it learns to ask: a chosen file is given to that app alone, a screenshot needs `screen`, and each app's own bus names are checked. The number that the bus gives isn't proof of who asks: a process can connect, hand the line to a child and become another program. See "Open questions". `/axiom/file-box`, which answers to `zenity` since stage 5 of 46, and `/axiom/open` stay for programs that look for those, under the same rules.
5. **The processor's leaks:** separate page tables for kernel and programs where the processor
   needs it; clearing its guesses between apps; two apps never at once on one core; clocks no finer
   than 1 microsecond for apps without a window in front. Measure the cost of each.
6. **Outside people try to break it,** paid for finding ways through. Then, and only if 20 is
   finished, change the sentence in `AGENTS.md`.

## Done when

- A program made to steal gets nothing, tried by someone who didn't write this.
- Brave, the ArtCraft launcher with two Craft apps, LibreOffice and Notepad do a day's work with at
  most three questions each.
- Five beginners, shown the questions, can say in their own words what each would allow.

## Tests

- `thief`: a program for each line of the table that tries every way we know: links, `/proc`,
  `ptrace`, another program's socket, `LD_PRELOAD` for a trusted one, changing its own file, a
  window over the question, keys sent to it.
- The same through `winrun` and `dosrun`.
- `attack`: `ALLOW` with bad addresses, and 2 and 3 from an app.
- Tests that use today's freedom get the permissions by name in their set-up, not by a switch that
  turns the checks off.

## Open questions

- **How does the portal learn that the program behind a line is still the one that connected?** The bus holds the socket and gives a
  number, no more, and the kernel has no call that answers this. Default: until there is one, a question over the bus gets what a person
  chooses in a box for that one time, and never a lasting permission.
- Ask about `network` at all? Default: no for store apps, which declare it on their page; yes for
  others.
- Old programs that write beside themselves? Default: an app's own folder looks writable; changes
  go to its home (layers, spec 47).

## Documents to write from

- The XDG Desktop Portal interfaces, flatpak.github.io.
- Intel's published guidance on side channels (L1TF, MDS, Spectre variants) for 11th generation
  processors.
- Felt and others, "Android Permissions: User Attention, Comprehension, and Behavior" (2012).
