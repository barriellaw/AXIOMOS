# 63. Services and timed jobs

**Status:** Not built.
**Needs first:** nothing; 24, stage 3 (limits) for stage 3; 43, 44, 50 and 51 for stage 4.
**Needed by:** 44, 48, 49, 53, 54, 56, 61, 69, 71, 73, 74, 78, for the parts that run without a window.

## Why

Nothing in AXIOM starts by itself. `start` in `system/kernel/src/main.rs` opens the desktop, or
runs one script, and that is all. Yet the specs name `/axiom/network`, `sound`, `keys`, `update`,
`backup`, `apps` and `manage`, all of which must run without a window. Spec 48 starts them again
when they crash, 53 calls an update good only if "no service of AXIOM's was given up", 50 keeps
numbers 1 to 999 for them. **No spec says who starts them, in what order, as whom, or where their
messages go.** Without one answer each of those specs would invent its own.

A techie has the same gap: there is no way to run a script every night.

## In scope

- One program that starts, watches, stops and lists services: AXIOM's own, apps', and a person's.
- Jobs at a time or every so often.
- Where their messages go, and what a person sees when one fails.

## Out of scope

- What each service does: its own spec. Whether an app may stay or start by itself: `background`
  and `start-up` in 51. Programs that hang with a window: 48.
- Reading systemd's unit files or offering its D-Bus calls. A Linux tree (47) can bring its own.

## Design

**One ordinary program, `/axiom/services`, not kernel code.** The kernel starts it and starts it
again if it ends. Everything else is its child. Starting each service from `main.rs` was turned
down: a mistake in ordering would then be a kernel change.

**A service is a small text file.** The same `name = "value"` lines as an app's recipe (46), so
there is one form to learn. Using systemd's format was turned down: people would expect all of it
to work, and a file that is half understood is worse than one that is refused.

**Order comes from sockets, not from lists.** `/axiom/services` makes each service's socket itself,
before starting anything, and hands it over. A program that connects early waits in the queue
instead of failing. `after` exists for the few cases where that isn't enough.

**A job is a service with a time.** One list, one log, one way to stop it.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/services/main.rs` | **new**. `/axiom/services`: the watcher and the command |
| `system/userland/src/bin/services/read.rs` | **new**. The files, and working out the next time. No system calls, so `tests/services.rs` can include it by `#[path]` |
| `system/services/` | **new**. One file for each of AXIOM's own, put at `/axiom/services.d/`. A `cargo:rerun-if-changed` line and `put` lines in `build.rs` |
| `system/zone.rs` | **new**. Time zones, as 14 describes them; that spec's `settings.rs` uses it too |
| `system/kernel/src/task.rs` | `Proc::service`, inherited by children; `spawn` takes no terminal when given none; a session without one can't open `/dev/tty` |
| `system/kernel/src/fs.rs`, `system/kernel/src/save/mod.rs` | `/run` is made at start and is never saved |
| `system/kernel/src/sys.rs`, `system/kernel/src/desktop.rs` | Turning off goes through `main::leave` |
| `build.rs` | `/axiom/services.d`, and the link `/bin/services` |
| `system/kernel/src/main.rs` | `leave`, below; `start`: `task::spawn("/axiom/services", ...)` before `desktop::welcome`; start it again if `exited` is set |
| `tests/services.rs` | **new**. The files and the times, without QEMU |

## Contracts

### The file

```
name = "backup"
says = "Copies your files to your backup disk"
if-off = "Your files are safe, but no new copies are being made."
run = "/axiom/backup --service"
as = "backup"
socket = "/run/axiom/backup"
after = ["keys"]
memory = "200 MB"
files = 256
```

| Line | Values | Default |
|---|---|---|
| `name` | `[a-z0-9-]{1,32}`, the same as the file's name before `.service` | needed |
| `says` | Up to 80 letters, for people | needed |
| `run` | A full path and its arguments, split as `tests/outside.rs` splits `args:` | needed |
| `as` | A name from `/etc/passwd`, or `person`: once for each person signed in, from sign-in to sign-out. A person's own service is always `person` | `nobody` |
| `socket`, `socket-mode` | A path under `/run`, or `127.0.0.1:PORT` for AXIOM's own (76), held also while the service is off; `$RUN/keys` means the person's folder there; octal | none; `600` |
| `after` | Names. A circle is refused, naming its members | empty |
| `again` | `always`, `on-failure`, `never` | `on-failure` |
| `ready` | `started`, or `says-so`: it writes `ready` and a new line to file 4 within 30 s | `started` |
| `every` | `15m`, `6h`, `2d`: this long after its last start, by the clock, also over a power-off | none |
| `at` | `03:30` (each day), `sun 03:30` (each week), `start`, `sign-in`. Not together with `every`. With neither, it runs all the time | none |
| `missed` | `run` when the computer was off or asleep then, or `skip` | `run` |
| `on` | `yes`, or `no`: off until someone turns it on | `yes` |
| `stays-on` | One sentence saying why it can't be turned off. Only in AXIOM's own files | none |
| `only` | Any of `charger`, `free-network` (one that doesn't cost money), `idle` | none |
| `if-off` | One sentence for people: what is missing while it is off | needed for AXIOM's own |
| `memory`, `files` | Limits, set with `prlimit` before it starts | 512 MB, 1024 |

- **`only` needs 43 and 44** to know the answers (`idle`: no key or pointer for 5 minutes). Until
  they are built, a file with it is refused, saying so.
- An unknown line, or a value that isn't in the table, refuses the whole file:
  `backup.service line 4: AXIOM doesn't know "restart". Did you mean "again"?` A typing mistake
  must never quietly change what a service may do.
- **Folders,** later ones never replacing earlier: `/axiom/services.d` (AXIOM's, read-only),
  `/etc/axiom/services` (the administrator's), `/apps/<name>/<version>/services` (an app's, 56),
  `~/.config/axiom/services` (a person's). Two of one name in a folder that comes later: refused.
- **The socket** arrives as file 3, already listening, with `LISTEN_FDS=1`, `LISTEN_FDNAMES=<name>`
  and `LISTEN_PID`. That is how systemd hands one over, so programs that know it need no change.
  Without a `socket` line none of the three is set and 3 is closed: `dbus-daemon` given a pipe
  there stops with "Passed socket has wrong type" (run on Linux, 2026-12-26).
- **`ready`** is a pipe at file 4, there only with `ready = "says-so"`, and `AXIOM_READY=4` says
  so. Nothing within 30 seconds counts as an end: it is stopped and `again` decides. Services that
  name it in `after` start when it is ready, or when it is given up, with a line in their logs.
- **Starting:** file 0 is `/dev/null`, 1 and 2 a pipe to the watcher, which puts the time in front
  of each line and writes the log. The folder is `/`; its own session; no terminal; signals at their
  defaults. In the environment: `AXIOM_SERVICE=<name>`, `PATH`, `HOME`, `USER`, the lines of
  `/run/axiom/proxy.env` if there is one (76), and for `person` also
  `XDG_RUNTIME_DIR=/run/user/<number>`. The watcher makes that folder (mode 700, that person's)
  before the first of them starts and empties it after sign-out. **49, 45 and 71 mean this folder.**
- **Before 50** there is one person, number 0, signed in from start, and every service runs as 0
  whatever `as` says. `services` then has a line on top:
  `Everything here runs as the administrator until AXIOM has accounts.` The person's folder is read
  from stage 3 on.
- **Stopping:** signal 15 to the whole group, 10 seconds, then 9.
- **Turning off:** `0xA006` and the desktop's `Off` and `Restart` call `main::leave(restart)`. It
  notes the wish, sends signal 15 to the watcher and returns; a program that made the call waits in
  `task::doze`. The loop in `start` calls `power` as soon as the watcher has ended, or after 15
  seconds. `power` saves, as today. With no watcher running, `leave` calls `power` at once.
- **The watcher ends:** its children can't be waited for by a new one, and their sockets' names are
  still taken. So the kernel sends 9 to every program with `Proc::service` set, and starts the
  watcher again when they are gone; it removes old names under `/run/axiom` and starts everything
  afresh. Programs a person started aren't marked and go on.
- **What it remembers:** `/var/lib/axiom/services`, and `~/.local/state/axiom/services/state` for a
  person's own: a line each, `name on|off last-start last-end result`, times in seconds since 1970.
  Written beside and renamed. `on` there wins over the file's.
- **Failing:** started again after 1, 2, 4, 8 and 16 seconds. The sixth end within a minute gives
  it up, which is what 48 and 53 count. A person sees one notice (57), only for AXIOM's own and
  their own:
  `Backup stopped working and couldn't be started again. Your files are safe, but no new copies are being made.`
  The second sentence comes from the file: `if-off = "..."`, needed for AXIOM's own.
- **Logs:** `/var/log/services/<name>.log`, each line with the time in front; at 1 MB renamed to
  `.1`, and one old one is kept. A person's own: `~/.local/state/axiom/services/`. Mode 600.
- **Time jobs** use local time, from `system/zone.rs`. Until 14 is built the zone is UTC, and
  `services` says so beside each time. An hour that doesn't exist when clocks change runs at the
  next minute that does; one that comes twice runs once. A job still running when its time comes
  again is not started twice; the log says so. Without a clock that can be trusted (before 1
  January 2026), `at` waits.
- **AXIOM without the watcher still works:** if `/axiom/services` ends six times in a minute the
  kernel logs it and goes on to the desktop. **Safe start** (37) runs AXIOM's own only.
- **`/axiom/services watch [FILE...]`** is the watcher; with files, only those. Anything else is
  the command. The kernel doesn't start it when it was given a script (`opt/axiom/script`), so a
  script that wants services runs `/axiom/services watch FILE &` first. Tests with a desktop do get
  it.

### The command

`services` lists: name, `on`, `off`, `waiting` or `given up`, since when, memory, next time, what
it says. `services start|stop|again NAME`, `services on|off NAME` (remembered),
`services log NAME`, `services check FILE`. It talks to the watcher over `/run/axiom/services`: one
request on a line, an answer of lines ending with `.`. A person may do all of this with their own;
the rest needs the administrator (50). `services add "at 03:30" COMMAND...` writes a file into the
person's folder and prints its path.

Settings shows the same list under `What runs by itself`, in the words of `says`, with a switch for
each. Those with `stays-on` show that sentence instead of a switch.

## Stages

1. **The file reader and the times,** in `tests/services.rs`.
2. **The watcher and the command,** as user 0, with one service made for the test. The kernel
   starts it.
3. **Limits, jobs, `missed`, `services add`, logs that turn over.** Gate 1's check passes here.
4. **Own users, `as = "person"` for more than one, `only`, `start-up` and `background`** asked for
   as 51 says.
5. **The specs that wait:** each adds its file to `system/services/` in its own change.

## Done when

- A script put in with `services add` runs at its time, and after the computer was off at that
  time.
- `dbus-daemon` or `sshd`, unchanged, runs as a service from a file of under ten lines.
- Killing any one service, or the watcher, leaves the desktop working and is over within 2 seconds.

## Tests

- `tests/services.rs`: every line of the table right and wrong; circles; the next time across both
  clock changes in Lisbon and in Sydney, across a leap day, and for a zone without them.
- `services_start_and_come_back`: started by a script; a sample that ends with 1 five times and
  then stays; one that never says `ready`; one given up; the log's text; turning off with one that
  ignores signal 15; the watcher killed, and one copy of each afterwards; `/dev/tty` can't be
  opened.
- `trouble_is_explained_and_stays_contained`: a file with a misspelt line shows the message above.
- `attack`: a million bytes without a new line to `/run/axiom/services`; a service name of
  `../../etc/passwd`; from stage 4, an ordinary person stopping `keys`.

## Open questions

- Should `every` allow cron's five fields? Default: no; `at` and `every` cover what people ask for,
  and `services add` refuses `* * * * *` with the line that would do the same.
- Start a service only when somebody connects to its socket? Default: not at first. The sockets are
  already there, so it can be added as `start = "asked"` without changing any service.

## Documents to write from

- `man 3 sd_listen_fds` for the names of the variables. `man 2 prlimit`, `man 7 daemon`.
- POSIX.1-2017 on sessions and process groups.
