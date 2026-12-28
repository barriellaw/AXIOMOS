# 63. Services and timed jobs

**Status:** Stage 1 built 2026-12-27 (`64b3538`, `843e722`, `3c26aec`, `5c941f7`): reading the files,
their order, and when a job is due. Nothing starts by itself yet; stages 2 to 5 aren't built.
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
| `system/zone.rs` | There since stage 1. Time zones, as 14 describes them; that spec's `settings.rs` uses it too. **Stage 2 gives it a `cargo:rerun-if-changed` line in `build.rs`:** until then no program inside AXIOM uses it |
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
| `name` | `[a-z0-9-]{1,32}`, the same as the file's name before `.service`. An app's: the app's name, alone or with `-` and more behind it. It belongs to the app with the longest name that fits, and an app whose name isn't of this form can't have services | needed |
| `says` | 1 to 80 letters, for people | needed |
| `run` | A full path and its arguments: a text without quotes of either kind, split at spaces, or a list taken word for word, `["/bin/sh", "-c", "echo a b"]` | needed |
| `as` | A name from `/etc/passwd`, or `person`: once for each person signed in, from sign-in to sign-out. An app's service is `person` or `nobody`, a person's own always `person`; anything else is refused. Whether there is such a user is for the watcher to look up, from stage 4 | `nobody`; `person` for a person's own |
| `socket`, `socket-mode` | A path under `/run`, or `127.0.0.1:PORT` for AXIOM's own (76), held also while the service is off; `$RUN/keys` means the person's folder there and needs `as = "person"`, which can have no other: it runs once for each person; three octal digits, `"600"`. `/run/axiom/` is for AXIOM's own only, `/run/user/` written out for nobody, and an app's lies in `$RUN/app/<app>/`, which the watcher makes and nobody else uses (an app may be called `pulse` or `keys`): otherwise anyone's file could take the name of a socket that others trust | none; `600` |
| `after` | Up to 32 names, of services in the same folder or an earlier one. A circle is refused, naming its members | empty |
| `again` | `always`, `on-failure`, `never`. Not `always` with `every` or a time in `at`: that would never end | `on-failure` |
| `ready` | `started`, or `says-so`: it writes `ready` and a new line to file 4 within 30 s | `started` |
| `every` | `15m`, `6h`, `2d`, from 1 minute to 366 days: this long after its last start, by the clock, also over a power-off | none |
| `at` | `03:30` (each day), `sun 03:30` (each week), `start` (not with `as = "person"`), `sign-in` (only with it). Not together with `every`. With neither, it runs all the time | none |
| `missed` | `run` when the computer was off or asleep then, or the person signed out; or `skip`. Only with `every` or a time in `at` | `run` |
| `on` | `yes`, or `no`: off until someone turns it on | `yes` |
| `stays-on` | One sentence saying why it can't be turned off. Only in AXIOM's own files | none |
| `only` | Any of `charger`, `free-network` (one that doesn't cost money), `idle` | none |
| `if-off` | One sentence for people: what is missing while it is off | needed for AXIOM's own |
| `memory`, `files` | Limits, set with `prlimit` before it starts. `"200 MB"` or `"2 GB"`, 1 MB to 1024 GB; a number from 16 to 65536 | 512 MB, 1024 |

- **How it is written.** One `name = value` on a line; blank lines and lines that begin with `#` are skipped. A value is
  `"text"`, a number, or a list of texts in `[ ]`. In a text, `\"` and `\\` stand for `"` and `\`, and nothing else follows a
  `\`. Nothing follows a value on its line, and no comma comes before `]`. Windows line ends and a
  byte-order mark in front are fine. At most 64 KB. Paths begin with `/` and have no `..`, no
  empty part and nothing that can't be shown; that of a socket has 107 bytes at most, as Linux wants, with
  `$RUN` counted as `/run/user/4294967295`.
- **What people read** (`says`, `if-off`, `stays-on`) can all be shown: no control characters, none that can't be
  seen, and none that turn the direction of a line round. 200 letters at most for the last two. Both lists say whose
  each service is, or an app's could call itself AXIOM's.
- **Why `run` has two forms:** the value stands in double quotes, so double quotes can't also hold words together in it.
  `services add` writes the list.
- **`only` needs 43 and 44** to know the answers (`idle`: no key or pointer for 5 minutes). Until
  they are built, a file with it is refused, saying so.
- An unknown line, or a value that isn't in the table, refuses the whole file:
  `backup.service line 4: AXIOM doesn't know "restart". Did you mean "again"?` A typing mistake
  must never quietly change what a service may do. The guess comes from a short list of systemd's words, then from names that
  are one or two letters away, less than half of the word; otherwise there is none. The first thing
  that is wrong is told, in words like these:
  ```
  backup.service line 4: this isn't a line like name = "value".
  backup.service line 7: "run" is there twice.
  backup.service: the line "says" is missing.
  backup.service line 1: the name has to be the same as the file's, "backup".
  backup.service line 5: "every" can't be "0m". It takes a time from "1m" to "366d", like "6h".
  backup.service line 6: "at" and "every" can't be used together.
  backup.service line 3: only AXIOM's own services may use "stays-on".
  backup.service line 8: "only" can't be used yet: AXIOM doesn't know about batteries and paid networks.
  backup.service isn't text.
  Backup.service has to be renamed: in front of ".service" it takes 1 to 32 of a to z, 0 to 9 and -.
  nightly.service has to be renamed: an app's services are called "sync", or "sync-" and more.
  sync-files.service in /apps/sync/1/services isn't used: that name belongs to the app "sync-files".
  ```
  What the file says is cut to 40 letters, and what can't be shown is left out, before a message repeats it.
- **Folders,** later ones never replacing earlier: `/axiom/services.d` (AXIOM's, read-only),
  `/etc/axiom/services` (the administrator's), `/apps/<name>/<version>/services` (an app's, 56),
  `~/.config/axiom/services` (a person's). Two of one name, or with one socket: the later one is refused, and in
  one folder the later by name, with
  `backup.service in /etc/axiom/services isn't used: there is already a service called "backup".` or
  `... isn't used: "keys" already has the socket /run/keys.` A file that is refused keeps its name, or a mistake in it would
  let somebody else's take its place; but one that can't have that name takes it from nobody. Of an app only the
  version in use is read. A person's are compared with the first three folders and their own, never with another
  person's.
- **`after` waits only for what will come.** It is as if the other one had been given up, and the service starts with
  a line in its log, when nobody has that name in the same folder or an earlier one (a person's file could otherwise
  hold up AXIOM's own), and when that one is off, has `every` or a time in `at`, can't start, or is `person` and this
  one isn't. In a circle the members alone are refused:
  `These services wait for each other, so none of them can start: a, b, c.`
- **The socket** arrives as file 3, already listening, with `LISTEN_FDS=1`, `LISTEN_FDNAMES=<name>`
  and `LISTEN_PID`. That is how systemd hands one over, so programs that know it need no change.
  Without a `socket` line none of the three is set and 3 is closed: `dbus-daemon` given a pipe
  there stops with "Passed socket has wrong type" (run on Linux, 2026-12-26).
- **`ready`** is a pipe at file 4, there only with `ready = "says-so"`, and `AXIOM_READY=4` says
  so. Nothing within 30 seconds counts as an end: it is stopped and `again` decides. Services that
  name it in `after` start when it is ready, or when it is given up, with a line in their logs. The socket of one that is off
  or given up is closed and its name removed, or programs would wait at it for ever; only a port (76) is kept.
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
- **The watcher ends:** its children can't be waited for by a new one, and their sockets' names are still taken. So
  the kernel sends 9 to every program with `Proc::service` set, and starts the watcher again when they are gone; it
  removes the sockets that service files name, and nothing else (76 and 80 keep files under `/run/axiom`), and starts
  everything afresh. Programs a person started aren't marked and go on.
- **What it remembers:** `/var/lib/axiom/services`, and `~/.local/state/axiom/services/state` for a
  person's own: a line each, `name on|off|- since last-start last-end result when`, times in seconds since 1970.
  Written beside and renamed. `-` means that nobody has chosen, and the file's `on` decides. `since` is when the
  service was first seen, last turned on, or got another time: `when` is its `every` or `at` as last seen.
  Without it, a job put in while the computer goes off before its first time would never count as missed.
- **Failing:** started again after 1, 2, 4, 8 and 16 seconds. The sixth end in a row with less than a minute of
  running, once ready, before each gives it up, which is what 48 and 53 count. For a job that ends only this run: its next
  time stands, and the tries in between don't change its last start. A person sees one notice (57), only for AXIOM's own and
  their own:
  `Backup stopped working and couldn't be started again. Your files are safe, but no new copies are being made.`
  The second sentence comes from the file: `if-off = "..."`, needed for AXIOM's own.
- **Logs:** `/var/log/services/<name>.log`, each line with the time in front; at 1 MB renamed to
  `.1`, and one old one is kept. AXIOM's own write no names of files or pages into them
  (81). The watcher adds `started` and `ended` with the result, so that a job which prints nothing still says when it
  ran. A person's own: `~/.local/state/axiom/services/`. Mode 600.
- **In a person's folder** the watcher works with that person's rights, on ordinary files only and following no links:
  otherwise a link would show them a file they may not read, or let them write one. At most 256 services in a folder.
- **Time jobs** use local time, from `system/zone.rs`. Until 14 is built the zone is UTC, and
  `services` says so beside each time. An hour that doesn't exist when clocks change runs at the
  next minute that does; one that comes twice runs once, the first time. So each day has one such time,
  and it can lie after midnight: `sat 23:30` in Nuuk when clocks go forward at 23:00. A time that comes while the job still
  runs is left out, whatever `missed` says; the log says so. Without a clock that can be trusted (before 1
  January 2026), `at` waits.
- **When a job is due:** `at`: at the first of its times after its last start or after `since`, whichever is later, so what
  was turned off on purpose has missed nothing. `every`: so long after its last start, and at once when it never started. If
  that has passed, it runs once, however many times were missed; with `skip` it doesn't when more than 60 seconds have
  passed, and waits for its next time (`every`: the last start plus so many whole steps).
- **A clock that was wrong:** a last start or a `since` more than an hour ahead of the clock doesn't count, or it
  would silence a job for years. For `at` one before 2026 doesn't either; setting such a clock right must not start
  every job with `at` at once, nor leave one whose time always finds the computer off without a run. (One with `every`
  runs once then, as after a long time off.) So as soon as the clock is
  right the watcher puts right what a wrong one left (`settled` in `read.rs`), and writes that down: a last start that
  doesn't count is forgotten and `since` becomes the present time; a `since` that doesn't count becomes the last
  start, or the present time. While the clock itself is before 2026, `at` waits.
- **When the time zone changes,** `since` of every job with `at` becomes the present time, and the watcher works all
  times out anew. Otherwise moving west would run a daily job at once a second time, and an earlier time would be
  slept through.
- **AXIOM without the watcher still works:** if `/axiom/services` ends six times in a minute the
  kernel logs it and goes on to the desktop. **Safe start** (37) runs AXIOM's own only.
- **`/axiom/services watch [FILE...]`** is the watcher; with files, only those. Anything else is
  the command. The kernel doesn't start it when it was given a script (`opt/axiom/script`), so a
  script that wants services runs `/axiom/services watch FILE &` first. Tests with a desktop do get
  it.

### The command

`services` lists: name, `on`, `off`, `waiting` or `given up`, since when, memory, next time, whose
it is, what it says. `services start|stop|again NAME`, `services on|off NAME` (remembered),
`services log NAME`, `services check FILE`. It talks to the watcher over `/run/axiom/services`: one
request on a line, an answer of lines ending with `.`. A person may do all of this with their own;
the rest needs the administrator (50). `services add "at 03:30" COMMAND...` writes a file into the
person's folder and prints its path. It makes the first word a full path, takes the name from it, with a number if that is
taken, uses the command as `says`, and refuses a line end. The folders are read again after `add`, `on`, `off` and `again`.

Settings shows the same list under `What runs by itself`, in the words of `says`, with a switch for
each. Those with `stays-on` show that sentence instead of a switch.

## Stages

1. **The file reader and the times,** in `tests/services.rs`.
2. **The watcher and the command,** as user 0, with one service made for the test. The kernel
   starts it.
3. **Limits, jobs, `missed`, `services add`, logs that turn over.** Gate 1's check passes here.
4. **Own users, `as = "person"` for more than one, `only`, `start-up` and `background`** asked for
   as 51 says. On a station (81), which throws `/var` away, the state lies in `/var/lib/axiom/keep/`.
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
