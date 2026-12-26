# 63. Services and timed jobs

**Status:** Not built.
**Needs first:** nothing; 24, stage 3 (limits) for stage 3; 50 and 51 for stage 4.
**Needed by:** 44, 48, 49, 53, 54, 56, 61, 69, 71, 74, for the parts that run without a window.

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
| `system/kernel/src/main.rs` | `start`: `task::spawn("/axiom/services", ...)` before `desktop::welcome`; start it again if `exited` is set |
| `system/userland/src/bin/shell.rs` | Nothing: `services` is found as a program |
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
| `as` | A name from `/etc/passwd`; for a person's own service always that person | `nobody` |
| `socket`, `socket-mode` | A path under `/run`; octal | none; `600` |
| `after` | Names. A circle is refused, naming its members | empty |
| `again` | `always`, `on-failure`, `never` | `on-failure` |
| `ready` | `started`, or `says-so`: it writes `ready` and a new line to file 3 within 30 s | `started` |
| `every` / `at` | `15m`, `6h`, `1d` / `03:30`, `sun 03:30`, `start`, `sign-in` | none: it runs all the time |
| `missed` | `run` when the computer was off or asleep then, or `skip` | `run` |
| `only` | Any of `charger`, `free-network` (one that doesn't cost money), `idle` | none |
| `if-off` | One sentence for people: what is missing while it is off | needed for AXIOM's own |
| `memory`, `files` | Limits, set with `prlimit` before it starts | 512 MB, 1024 |

- An unknown line, or a value that isn't in the table, refuses the whole file:
  `backup.service line 4: AXIOM doesn't know "restart". Did you mean "again"?` A typing mistake
  must never quietly change what a service may do.
- **Folders,** later ones never replacing earlier: `/axiom/services.d` (AXIOM's, read-only),
  `/etc/axiom/services` (the administrator's), `/apps/<name>/<version>/services` (an app's, 56),
  `~/.config/axiom/services` (a person's). Two of one name in a folder that comes later: refused.
- **The socket** arrives as file 4, already listening. `AXIOM_SERVICE=<name>` is in the
  environment; so are `LISTEN_FDS=2`, `LISTEN_FDNAMES=ready:socket` and `LISTEN_PID`, so programs
  that know systemd's way of handing over sockets find theirs at 3 and 4. Without a `socket` line,
  file 4 isn't there and `LISTEN_FDS=1`.
- **Starting:** files 0, 1 and 2 are `/dev/null`, the log, the log; the folder is `/`; its own
  session; no terminal; signals at their defaults.
- **Stopping:** signal 15 to the whole group, 10 seconds, then 9. Turning off waits at most 15
  seconds for all of them together, and then `save::now` runs as today.
- **Failing:** started again after 1, 2, 4, 8 and 16 seconds. The sixth end within a minute gives
  it up, which is what 48 and 53 count. A person sees one notice (57), only for AXIOM's own and
  their own:
  `Backup stopped working and couldn't be started again. Your files are safe, but no new copies are being made.`
  The second sentence comes from the file: `if-off = "..."`, needed for AXIOM's own.
- **Logs:** `/var/log/services/<name>.log`, each line with the time in front; at 1 MB renamed to
  `.1`, and one old one is kept. A person's own: `~/.local/state/axiom/services/`. Mode 600.
- **Time jobs** use local time (14). An hour that doesn't exist when clocks change runs at the next
  minute that does; one that comes twice runs once. A job still running when its time comes again
  is not started twice; the log says so. Without a clock that can be trusted (before 1 January
  2026), `at` waits.
- **AXIOM without the watcher still works:** if `/axiom/services` ends six times in a minute the
  kernel logs it and goes on to the desktop. **Safe start** (37) runs AXIOM's own only.
- **Tests and `--script`** start no services. A script that wants them runs `services start NAME`.

### The command

`services` lists: name, `on`, `off`, `waiting` or `given up`, since when, memory, next time, what
it says. `services start|stop|again NAME`, `services on|off NAME` (from the next start as well),
`services log NAME`, `services check FILE`. It talks to the watcher over `/run/axiom/services`: one
request on a line, an answer of lines ending with `.`. A person may do all of this with their own;
the rest needs the administrator (50). `services add "every 1d at 03:30" COMMAND...` writes a file
into the person's folder and prints its path.

Settings shows the same list under `What runs by itself`, in the words of `says`, with a switch for
each. AXIOM's own that must stay on (`network`, `keys`) say why instead of having one.

## Stages

1. **The file reader and the times,** in `tests/services.rs`.
2. **The watcher and the command,** as user 0, with one service made for the test. The kernel
   starts it.
3. **Limits, jobs, `missed`, `only`, logs that turn over.**
4. **Own users, people's own services, `start-up` and `background`** asked for as 51 says.
5. **The specs that wait:** each adds its file to `system/services/` in its own change.

## Done when

- A script put in with `services add` runs at its time, and after the computer was off at that
  time.
- `dbus-daemon` or `sshd`, unchanged, runs as a service from a file of under ten lines.
- Killing any one service, or the watcher, leaves the desktop working and is over within 2 seconds.

## Tests

- `tests/services.rs`: every line of the table right and wrong; circles; the next time across both
  clock changes in Lisbon and in Sydney, across a leap day, and for a zone without them.
- `services_start_and_come_back`: a sample that ends with 1 five times and then stays; one that
  never says `ready`; one given up; the log's text; turning off with one that ignores signal 15.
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
