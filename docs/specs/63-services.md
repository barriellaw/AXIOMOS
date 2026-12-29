# 63. Services and timed jobs

**Status:** Stage 1 built 2026-12-27 (`64b3538`, `843e722`, `3c26aec`, `5c941f7`): reading the files,
their order, and when a job is due. Stage 2 built 2026-12-28 (`989332f`, `a162138`, `dcda418`, `937dea1`, `ad08a4e`, `d975d62`, `d628e51`): the watcher, the
command, and turning off. Stage 3 built 2026-12-28 (`d9a5366`, `7acf3f9`, `58fe520`, `5a7113e`, `affdec0`, `084617b`): jobs, `services add`, a person's folder. Of stage 4 the limits, built 2026-12-28 (`6ac285b`, `9d28dac`, `c7d01e2`, `8109004`). The rest of stage 4, and stage 5, aren't built. What stage 4 finds is under "Notes for stage 4".
**Needs first:** 24, 43, 44, 50 and 51, all for stage 4. Of 24 it was stage 3, the limits: that part of stage 4 is built.
**Needed by:** 44, 48, 49, 53, 54, 56, 61, 69, 71, 73, 74, 78, for the parts that run without a window.

## Why

Nothing in AXIOM starts by itself. `start` in `system/kernel/src/main.rs` opens the desktop, or
runs one script, and that was all until stage 2. Yet the specs name `/axiom/network`, `sound`, `keys`, `update`,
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
| `system/userland/src/bin/services/main.rs` | **new**. `/axiom/services`: the watcher and the command. Of this folder only this file makes system calls |
| `system/userland/src/bin/services/watch.rs` | **new**. What to do when: tries, states, `ready`, requests, what is remembered. No system calls, for `tests/services.rs` too |
| `system/userland/src/bin/services/read.rs` | **new**. The files, and working out the next time. No system calls, so `tests/services.rs` can include it by `#[path]` |
| `system/userland/src/bin/services/add.rs` | **new**. What `services add` understands and writes: the time, cron's fields, the name, the file. No system calls |
| `system/services/` | **new**. One file for each of AXIOM's own, put at `/axiom/services.d/`. `build.rs` copies every `.service` file there, so a spec only adds its file. A `README.md` says how |
| `system/zone.rs` | There since stage 1. Time zones, as 14 describes them; that spec's `settings.rs` uses it too. **Stage 2 gives it a `cargo:rerun-if-changed` line in `build.rs`:** until then no program inside AXIOM uses it |
| `system/kernel/src/task.rs` | `Proc::service`, inherited by children; `spawn` takes no terminal when given none; `signal_group` says whether anyone is in the group |
| `system/kernel/src/fs.rs`, `system/kernel/src/save/mod.rs` | `/run` is made at start and is never saved |
| `system/kernel/src/sys.rs` | `0xA006` through `main::leave`; `setsid`, a signal to a group and `0x540E` as on Linux, below |
| `system/kernel/src/desktop.rs` | Turning off goes through `main::leave`; no keys and clicks while that lasts |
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
| `memory`, `files` | What each of its programs may have: `"200 MB"` or `"2 GB"`, 1 MB to 1024 GB, of memory that can be written (limit 2 of 24, not 9: much is only reserved, and programs made with Go would not even start); and open files (limit 7), a number from 16 to 65536, of which more than 4096 is refused until 89 raises the most. Both are set as the lower and the upper limit, so its programs can't raise them while they run. They stop mistakes, not attackers (24) | 512 MB, 1024 |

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
  backup.service line 9: "files" can't be more than 4096 yet.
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
  person's. Before 50 the person's folder is `/home/.config/axiom/services`.
- **`after` waits only for what will come.** It is as if the other one had been given up, and the service starts with
  a line in its log, when nobody has that name in the same folder or an earlier one (a person's file could otherwise
  hold up AXIOM's own), and when that one is off, was stopped, has ended for good, has `every` or a time in `at` (also while it runs, and between its tries), can't start, or is `person` and this
  one isn't. In a circle the members alone are refused:
  `These services wait for each other, so none of them can start: a, b, c.`
- **The socket** arrives as file 3, already listening, with `LISTEN_FDS=1`, `LISTEN_FDNAMES=<name>`
  and `LISTEN_PID`. That is how systemd hands one over, so programs that know it need no change.
  Without a `socket` line none of the three is set and 3 is closed: `dbus-daemon` given a pipe
  there stops with "Passed socket has wrong type" (run on Linux, 2026-12-26).
- **`ready`** is a pipe at file 4, there only with `ready = "says-so"`, and `AXIOM_READY=4` says
  so. Nothing within 30 seconds counts as an end: it is stopped and `again` decides. Services that
  name it in `after` start when it is ready, or when it is given up, with a line in their logs. The socket of one that is off
  or given up is closed and its name removed, or programs would wait at it for ever; only a port (76) is kept. For the same reason a job's socket is there only while
  the job runs, and that of a service with `at = "start"` or `"sign-in"` isn't made again when only the watcher restarted.
- **No terminal:** a session that `setsid` (112) makes has none, so `/dev/tty` gives error 6, and a program that leads its group
  gets error 1 from it and keeps its terminal. Call 16 with `0x540E` gives the leader of a session without a terminal the one
  it names, and makes its group the one that Ctrl+C reaches. All of this is as on Linux; before stage 2 `setsid` kept the terminal. From 04 on it answers 1 while
  another session still has that terminal.
- **Folders of sockets:** the kernel makes `/run`; the watcher makes `/run/axiom` and whatever else a socket's path needs, mode 755. If something that isn't a socket
  has the name, or a folder can't be made, the service can't start, and its log says why.
- **Starting:** file 0 is `/dev/null`, 1 and 2 a pipe to the watcher, which puts the time in front
  of each line and writes the log. The folder is `/`; its own session; no terminal; signals at their
  defaults. In the environment: `AXIOM_SERVICE=<name>`, `PATH=/bin:/usr/bin:/usr/local/bin`,
  `HOME=/home`, `USER=root` (from stage 4 what `/etc/passwd` says), the variables above, and nothing of the watcher's own; also the lines of
  `/run/axiom/proxy.env` if there is one (76), and for `person` also
  `XDG_RUNTIME_DIR=/run/user/<number>`. The watcher makes that folder (mode 700, that person's)
  before the first of them starts and empties it after sign-out. **49, 45 and 71 mean this folder.**
- **Before 50** there is one person, number 0, signed in from start, and every service runs as 0
  whatever `as` says. `services` then has a line on top:
  `Everything here runs as the administrator until AXIOM has accounts.` The person's folder is read
  from stage 3 on.
- **Stopping:** signal 15 to the whole group, 10 seconds, then 9. A signal to a group nobody living is in gives error 3, as on Linux:
  that is how the watcher knows that a group is gone, for it can't wait for its children's children.
- **When the main program ends** and nobody asked for that, the rest of its group gets signal 9 before anything is started again, or
  there would be two copies. So a service stays in the foreground: one that goes on by itself in the background is ended. **A gap:** a child
  that makes a session of its own (`setsid`, as `daemon` does) is in another group. If it does so before that signal, neither this nor `stop`
  reaches it; it ends with the watcher, because the kernel's mark goes with it. `check` and `docs/EXTENDING.md` say so. Closing the gap takes groups that can't be
  left, which belong with the limits of 24.
- **Turning off:** `0xA006` and the desktop's `Off` and `Restart` call `main::leave(restart)`. It
  notes the wish, sends signal 15 to the watcher and returns; a program that made the call waits in
  `task::doze`. The loop in `start` calls `power` as soon as the watcher has ended, or after 15
  seconds. `power` saves, as today. With no watcher running, `leave` calls `power` at once. While AXIOM turns off, a watcher that ended is never started again. A second call changes
  whether it restarts, and never the 15 seconds. Whoever called gets signal 15 like everybody if it is a service, and error 4 then, so that it can end.
  From the desktop the kernel asks `save::may_stop` a second time once the watcher has ended, because services write until then: if something
  can't be saved, AXIOM stays on, says so, and starts the watcher again. Only the watcher that the kernel
  started counts; the end of a script turns off at once. The watcher stops all services at the same time, not one after another.
  Until AXIOM is off, keys and clicks do nothing: what is typed into Notes then would be lost without a question. After one
  second a window says `AXIOM is turning off. It waits for its services to finish.`
- **The watcher ends:** its children can't be waited for by a new one, and their sockets' names are still taken. So
  the kernel sends 9 to every program with `Proc::service` set, and starts the watcher again when they are gone; it
  removes the sockets that service files name and its own dead one, and nothing else (76 and 80 keep files under `/run/axiom`), and starts
  everything afresh, except what has `at = "start"` or `"sign-in"` and ran before: `/run/axiom/ran` has those names, and is gone when AXIOM
  itself starts again. Programs a person started aren't marked and go on. Only sockets are removed, never a file that has such a
  name. A watcher first connects to `/run/axiom/services`: if somebody answers, it says so and ends, or a second one, typed by
  hand, would take the sockets away from the first.
- **What it remembers:** `/var/lib/axiom/services`, and `~/.local/state/axiom/services/state` for a
  person's own: a line each, `name on|off|- since last-start last-end result when`, times in seconds since 1970.
  Written beside and renamed. For example:
  ```
  backup off 1798452000 1798452000 1798452005 signal-15 -
  keys - 1798452000 1798452000 - - -
  tidy on 1798452000 - - - start
  ```
  A `-` stands for what isn't known. The result is a code, `signal-` and its number, `cannot` for one that couldn't be started, or `given-up` for a job that failed six times, so that this is still known tomorrow. `when` has no
  space: `start`, `sign-in`, and from stage 3 `every-21600`, `03:30`, `sun-03:30`. A line that makes no sense is left out and the others count. The line
  of a service that isn't there now is kept, up to 1,000 of them; an `off` for one with `stays-on` doesn't count. `-` in the second place means that nobody has chosen, and the file's `on` decides. `since` is when the
  service was first seen, last turned on (also in its file, or because its file is back), or got another time: `when` is its `every` or `at` as last seen, `off` for a job whose times didn't count, or `-` once its file is gone.
  Without it, a job put in while the computer goes off before its first time would never count as missed.
  The last start is written when a run begins, before the program is there: otherwise a job whose program is missing would always be due. For a job it is also on the disk by then (call 162), or one that takes AXIOM along would do so again at
  every start. Its tries after that don't change it. A name that passes from a person to the administrator, or back, is a new service: the old one is as if its file were gone. The two files are kept apart: a line in a person's says nothing about a service of AXIOM's or the administrator's, or
  `keys off` there would turn off AXIOM's own. A person's file is written only when something of theirs changed, and a safe start neither reads nor writes it.
- **Failing:** started again after 1, 2, 4, 8 and 16 seconds. The sixth end in a row with less than a minute of
  running, once ready, before each gives it up. 48 and 53 mean this. For a job every end counts that `again` answers with a new try,
  however long the run was, and so it does with `at = "start"` or `"sign-in"` unless `again` is `always`: a backup that fails after ten minutes would otherwise start again for ever. For a job, giving up ends only this run: its next
  time stands and has six tries of its own, and the tries in between don't change its last start. It counts as `given up` until the next run begins; for 53 that says nothing about a version, because a backup also fails when its disk is away. A person sees one notice (57), only for AXIOM's own and
  their own:
  `Backup stopped working and couldn't be started again. Your files are safe, but no new copies are being made.`
  The second sentence comes from the file: `if-off = "..."`, needed for AXIOM's own. Until 57 is built it is a window (`0xA007`)
  with the title `Backup stopped working`, and only for AXIOM's own. For a job the title is `Backup failed` and the text
  `Backup failed 6 times in a row. AXIOM tries again at its next time.` with the sentence from the file; it comes only when the run before wasn't given up too, or an hourly job would open a window every hour.
- **Logs:** `/var/log/services/<name>.log`, each line with the time in front; at 1 MB renamed to
  `.1`, and one old one is kept. AXIOM's own write no names of files or pages into them
  (81). The watcher adds `started` and `ended` with the result, so that a job which prints nothing still says when it
  ran. A person's own: `~/.local/state/axiom/services/`, which counts towards the eighth below. Mode 600. A line longer than 4,096 bytes becomes several, and control
  characters are left out. **Logs never keep a person's files from being saved:** lines that would make all logs together, old ones
  included, larger than an eighth of what is free on the save disk are dropped, and the next line that finds room is
  `12 lines were left out: there was no room for them.` Lines are collected and written every 30 seconds, when 64 KB
  have come together, when the service ends, and when somebody asks for a log: each write puts off saving everybody's files, and saves the log whole. With no services the watcher writes nothing, not even a folder.
- **In a person's folder** the watcher works with that person's rights, on ordinary files only and following no links:
  otherwise a link would show them a file they may not read, or let them write one. At most 256 services in all. A folder on the way there may be a link, as people do with
  `~/.config`; that is why stage 4 may not switch on accounts before the watcher takes on the person's rights for both folders.
- **Whatever the folder,** the watcher opens a file without waiting, takes only ordinary ones, follows no link, and reads 64 KB and one byte at
  most: a pipe called `x.service` would otherwise stop it for good. Those beyond 256 aren't used, and the list says so.
  All files together count up to 1 MB, AXIOM's own first and a person's last: the watcher may use some of the kernel's own memory (26), so nobody may make it keep much. What services printed is written down early for the same reason, when it is 1 MB together.
- **Time jobs** use local time, from `system/zone.rs`. Until 14 is built the zone is UTC, and
  `services` says so beside each time. An hour that doesn't exist when clocks change runs at the
  next minute that does; one that comes twice runs once, the first time. So each day has one such time,
  and it can lie after midnight: `sat 23:30` in Nuuk when clocks go forward at 23:00. A time that comes while the job still
  runs is left out, whatever `missed` says; the log says so once for each run: `Its time came while it was still running, so that one is left out.` One that
  comes between two tries begins a new run, and the tries are counted on, or a job of a few seconds that always fails would never be given up. A run that was cut off, by turning off or with the power, counts as a run and isn't made up for. Without a clock that can be trusted (before 1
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
  start, or the present time. While the clock itself is before 2026, `at` waits. A clock that shows a wrong day after that is believed: once it is right, jobs may run once too often.
- **The watcher looks at the clock** at least once a minute while there is a job that is on, and works all times out anew when the clock has jumped.
- **Before a job begins at its time** the folders are read again: whoever has deleted its file, or changed what it does, needn't tell anybody. `start` doesn't read them. While a file isn't used because something is wrong with it, the watcher also looks every
  10 minutes, so that a mistake put right counts without a command; a time missed because of it is made up for.
- **A folder that can't be read** (no memory, a disk that doesn't answer) isn't an empty one: what was known of it goes on counting, and the list says which one it is. The other folders count as always.
- **Another time in the file** counts as soon as the folders are read, not from the next start as other changes do: otherwise the job would run once more at its old
  time. One that ran all the time and now has a time goes on until it ends, and then waits for it; the other way round it starts at once.
- **When the time zone changes** (from 14 on), `since` of every job with `at` becomes the present time, and the watcher works all
  times out anew. Otherwise moving west would run a daily job at once a second time, and an earlier time would be
  slept through.
- **AXIOM without the watcher still works:** if `/axiom/services` ends six times in a minute the
  kernel logs `[axiom] services: given up after six ends in a minute` and goes on without it. The kernel gives it `/dev/null` as files 0 to 2; what stopped it by a mistake of its own is in
  `/var/log/services.log`. **Safe start** (37) runs AXIOM's own
  only: the kernel then starts `/axiom/services watch --own`, and `services` says `This is a safe start: only AXIOM's own services run.`
- **`/axiom/services watch [FILE...]`** is the watcher; with files, only those, and they count as the administrator's. Anything else is
  the command. The kernel doesn't start it when it was given a script (`opt/axiom/script`), so a
  script that wants services runs `/axiom/services watch FILE &` first. Tests with a desktop do get
  it.

### The command

`services` lists: name, state, since when, memory, next time (from stage 3), whose
it is, what it says, and below that the files that aren't used and why. The watcher answers `list` with a line each: name, state, since when,
bytes of memory, the next time or `-`, whose, what it says, with tabs between them, times in seconds since 1970, and the states `on`, `waiting`, `off`, `ended`, `given-up`;
then for each file that isn't used a line of `-`, a tab and the reason. Settings and 53 read this. The states: `on`; `waiting`, for `after`, for `ready`, or between two
tries, and a job until its next time; `off`; `ended`, by itself or with `stop`; `given up`. `services start|stop|again NAME`, `services on|off NAME` (remembered),
`services log NAME`, `services check FILE`. It talks to the watcher over `/run/axiom/services`: one
request on a line of at most 1,024 bytes, an answer of lines that begins with `ok` or `no` and ends with `.`. The answer comes when the thing
is done: `stop` when the group is gone, `start` when the service is ready. The command ends with 0 or 1. `log` and `check` read the file themselves; `log`
first asks the watcher, if there is one, to write down what it has (`logs`). They do so once the name is one that a service can have. Without a watcher the list says
`Services aren't running, so there is nothing to list.` The watcher hears 16 at once. Each has 10 seconds to send its request and 10 to
read the answer; how long the thing takes in between doesn't count. When all places are taken, the one that has gone longest without a whole request has to
go, or if there is none, the one that has waited longest; what it asked for is still done. `start` and `again` answer `no`, and why, as soon as the first try fails.

`stop` and `start` hold until the watcher starts again, usually with AXIOM, except for a job. `start` also works for one that is off or given up, and counts its
tries from 0. `stays-on` refuses `stop` and `off` with its sentence. `check` goes by the administrator's rules unless the file is in AXIOM's or a person's folder. It refuses a link, as the watcher does. It also says that a service has to stay in the foreground, and
what it may have: `Each of its programs may use 512 MB of memory and have 1024 files open.`

For a job:

| Command | What it does | It answers |
|---|---|---|
| `start` | Runs it now, also when it is off. That counts as its last start | `nightly runs.` |
| `stop` | Ends this run and its tries, also one that still waits for those in `after`. The next time stands | `nightly has ended.`, or `nightly isn't running. To leave out its times, type "services off nightly".` |
| `on`, `off` | Whether its times count. `on` doesn't run it, unless it has `every` and that has passed | `nightly runs next at 2026-12-29 03:30 UTC.`, `nightly runs now.` or `nightly waits until the clock is set.`; `nightly has ended.` or `nightly is off.` |
| `again` | Reads its file. Stops it and starts it if it is running, or between two tries; if not, only the time counts | `nightly runs.`, or as `on`; `nightly is off.` |

A person may do all of this with their own;
the rest needs the administrator (50).

**`services add WHEN COMMAND...`** writes a file into the person's folder. `WHEN` is one word for the shell: `"at 03:30"`, `"at sun 03:30"`, `"at sign-in"` or `"every 6h"`.
- The program is looked up in `PATH`, or from the present folder if there is a `/` in it, and written with its full path. If it can't run, `add` says why and writes nothing.
- The name is the program's, without what follows its last dot: small letters, everything else a `-`, none of those at the ends, at most 32 with a number behind it when it is taken (`backup-2`). `job` if nothing is left. Taken is what any of the folders has, what was refused, what has a log, and what
  is remembered, or a new job could begin with an old one's `off` or last start.
- `says` is the command, cut to 80 letters. `run` is the list. A line end, or a letter that can't be shown, is refused. What is written has passed `read` first, and never takes the place of a file.
- Services run in `/`. An argument without a `/` or `-` in front that names something in the present folder, `.` and `..` too, is refused, or `rm -r tmp` would take AXIOM's `/tmp`:
  `"tmp" would be looked for in /, not in this folder. Write its whole path: /home/project/tmp`
- For a job it adds `again = "never"`, as cron does: many scripts end with something else than 0 and mean nothing by it. Whoever wants tries takes the line out.
- It prints the path of the file, what the watcher answers to `again NAME`, and `To turn it off, type "services off backup". To remove it, delete that file.` Without a watcher:
  `Services aren't running. It counts from their next start.` In a safe start: `This is a safe start. It counts from the next ordinary start.` If the watcher doesn't take it, the file goes again. When there are 256 already, `add` refuses: the new one could push out another.
- One with `at sign-in` runs now as well, like whatever else is put in.
- Any other `WHEN`: `"at 25:00" can't be used. It takes "at 03:30", "at sun 03:30", "at sign-in" or "every 6h", with the quotes.`
- Five fields as cron has them are refused, with what does the same or nearly: `30 3 * * *` is `at 03:30`, `30 3 * * 0` is `at sun 03:30`; `*/15 * * * *` is about `every 15m` and `0 * * * *` about `every 1h`, for steps that fit into the hour or the day:
  `AXIOM doesn't take cron's fields. Write "at 03:30" instead.` and `AXIOM doesn't take cron's fields. The nearest is "every 15m", counted from each start.` For others it says what `WHEN` takes.

`add`, `on`, `off` and `again` read the folders first and then look for the name. What
runs is left alone: a changed file counts from its next start, one whose file is gone is stopped, and a new one is started.

Settings shows the same list under `What runs by itself`, in the words of `says`, with a switch for
each. Those with `stays-on` show that sentence instead of a switch.

## Stages

1. **The file reader and the times,** in `tests/services.rs`.
2. **The watcher and the command,** as user 0, with one service made for the test. The kernel
   starts it. Logs turn over at 1 MB. A file with `every` or a time in `at` keeps its name but isn't used:
   `nightly.service isn't used: AXIOM can't start jobs at a time yet.` Not yet: the lines of `proxy.env` (76), `/apps` (56), a person's
   folder, and `prlimit`, to which AXIOM says yes without doing anything.
3. **Jobs, `missed`, `services add`, a person's folder.** Gate 1's check passes here.
4. **The limits,** built. **Own users, `as = "person"` for more than one, `only`, `start-up` and `background`** asked for
   as 51 says. On a station (81), which throws `/var` away, the state lies in `/var/lib/axiom/keep/`.
5. **The specs that wait:** each adds its file to `system/services/` in its own change.

## Done when

- A script put in with `services add` runs at its time, and after the computer was off at that
  time.
- `dbus-daemon` or `sshd`, unchanged, runs as a service from a file of under ten lines.
- Killing any one service, or the watcher, leaves the desktop working and is over within 2 seconds.

## Tests

- `tests/services.rs`: weeks of jobs: at their times, missed, failing, still running, changed, with a clock that jumps; what `add` writes is read back word for word; every line of the table right and wrong; circles; the next time across both
  clock changes in Lisbon and in Sydney, across a leap day, and for a zone without them.
- `services_start_and_come_back`, a script that runs `watch FILE... &`: a sample that ends with 1 five times and
  then stays; one that never says `ready`; one given up; one that leaves a child behind; the socket; the log's text and that it
  turns over; `/dev/tty` can't be opened; the command.
- `a_job_runs_after_a_night_off`: put in with one command in the evening, AXIOM off at its time, on in the morning, and on again at noon: it ran once. `a_job_runs_while_axiom_is_on`. QEMU's `-rtc base=` sets the clock.
- `a_job_that_takes_axiom_along_runs_once`: the power goes as soon as it has begun. `a_command_becomes_a_job`: what `add` writes, says and refuses. `a_folder_that_cannot_be_read_stops_nobody`.
- `a_person_has_services_too`: both folders, both states, one name in both.
- With a desktop, because there the kernel starts the watcher: `the_watcher_comes_back`, one copy of each service afterwards;
  `turning_off_waits_for_services`, with one that ignores signal 15; `axiom_works_without_services`; `one_given_up_is_told`; a
  safe start.
- `dbus_runs_as_a_service`: this computer's `dbus-daemon`, unchanged.
- `trouble_is_explained_and_stays_contained`: a file with a misspelt line shows the message above.
- Also in `services_start_and_come_back`, because `attack` uses up all memory and would hide which one did harm: a million bytes without a new
  line to `/run/axiom/services`; 100 clients that stay and say nothing; one that never reads; a service name of `../../etc/passwd`.
- `attack`, from stage 4: an ordinary person stopping `keys`.

## Notes for stage 4

- **Before accounts are switched on,** the watcher has to take on the person's rights for everything in their two folders: reading files, the state, the logs. Today it is the
  administrator there, and a folder on the way may be a link. `gather`, `remember`, `write` and `add_one` in `main.rs` are the places.
- The limits are set in `child` in `main.rs`, last before `execve`: the watcher's own files have higher numbers than a service may use. A limit that can't be set is told like a program that can't start.
- The limit on memory holds for each program of a service by itself, not for all of them together. What it writes to `/tmp`, shares, or makes read-only isn't counted. Until services have users of their own, one can also change its own file and ask for `again`.
- 512 MB is half of what QEMU gives AXIOM. Threads that do nothing count with their whole stack: with 8 MB each, about 60 fit. `xz -9` doesn't, and needs a line `memory`.
- A service that can't start because of its limit says so and names the line. One that fails later because of it only shows what its program printed: the watcher can't know the reason.
- `read::next` takes a zone, and `plan` in `watch.rs` and `services check` in `main.rs` give it none, which is UTC. 14, stage 2, changes those two places, the words `UTC` in the answers, and `since` when the zone changes.
- A window about a job is only for AXIOM's own. A person's own failing job is seen in `services` and its log until 57 is built.
- A job of AXIOM's own that hangs for weeks is told to nobody: only its log says that its times are left out. The first one with a time should decide after how long that is worth a window.
- A clock that shows a wrong day after 1 January 2026 is believed. When it is put right, jobs may run once too often, or wait for up to an hour more than they should.
- Small things left from the review of stage 3: a job that was given up and then turned off is listed as `given up` after a restart, not `off`; a clock put right while a job with
  `every` runs makes it run twice (nothing in AXIOM can set the clock yet); five messages that aren't quite true: `at its next time` for a job that is off, what `check` says of
  a file with `on = "no"`, what the help says of `stop` and `on` for a job, `Services aren't running` when the watcher only dropped the request, and `1 lines were left out`.
- When the save disk is full, a job's last start can't be saved, and one that takes AXIOM along would do so at each start.
- A service, or anything it starts, that calls `setsid` or `setpgid` leaves its group, and `stop` doesn't reach it. `timeout` in a service's script does. Only groups that can't be left would close that, and no spec has them yet.

## Open questions

- Should `every` allow cron's five fields? Default: no; `at` and `every` cover what people ask for,
  and `services add` refuses `* * * * *` with the line that would do the same.
- Start a service only when somebody connects to its socket? Default: not at first. The sockets are
  already there, so it can be added as `start = "asked"` without changing any service.

## Documents to write from

- `man 3 sd_listen_fds` for the names of the variables. `man 2 prlimit`, `man 7 daemon`.
- POSIX.1-2017 on sessions and process groups.
