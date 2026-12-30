# 97. The right time

**Status:** Not built.
**Needs first:** nothing for stages 1 and 2; 49, stage 3 (secure connections, built) and 63, stage 1 (services, built) for stage 3; 51 for who may set the clock; 55 for Windows on the same computer.

## Why

Nothing can set AXIOM's clock. `sys.rs` has no arm for 227, 164, 159 or 305, and `fs::init` takes the loader's `epoch` once and for good.
`docs/STATUS.md` names what follows: a wrong clock that shows 2026 or later is believed, by jobs too, and on a PC whose clock runs on local time, as
Windows keeps it, "everything would be hours off". Certificates are checked by this clock (49), so a dead battery on the mainboard means no web page,
no app and no update. Spec 44 lists the time among what AXIOM asks for by itself, and 55 wants to use it. No spec built it.

## In scope

- Setting the clock: by a program, by a person, and from the network.
- The PC's own clock: when it runs on local time, when it is dead, and writing it.
- What waits for a time of day when the clock is set.

## Out of scope

- Being a time server. Better than half a second: nobody has asked. Leap seconds: the clock repeats one, as Linux does.
- Choosing a zone from where somebody is: 55 and 14.
- Time limits for children: 70 counts by a clock that never goes back, and goes on doing so.

## Design

**The time comes over a secure connection, not by NTP.** AXIOM asks an address of its own with `https` and reads a number. NTP was turned down: its answers
aren't signed, so anybody in the same café could set the clock back and have an old, stolen certificate count again. The signed kind (NTS, RFC 8915) needs
a cipher and a protocol that AXIOM lacks; what it would add is precision nobody needs yet.

**The check of certificates gets no way round it.** The date decides whether a certificate counts, and a certificate is needed to learn the date. When the clock is
far off, that is a knot. Loosening the check for this one question was turned down: `AGENTS.md` allows no way round, and whoever can bend the clock bends everything after it. Two things keep the
knot rare: AXIOM never starts before a date it can be sure of, and when a certificate fails because of its date, the person is asked.

**Two clocks stay two.** `arch::now_ns()` never jumps and nothing here touches it. Only the difference to the time of day changes. Whatever measures a stretch of time already uses the first.

**The clock jumps, it isn't bent.** Making seconds a little shorter until the clock is right was turned down: the answer is good to half a second, so nothing below 2 seconds is corrected
at all, and above that a person would wait for hours.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/fs.rs` | `EPOCH` (whole seconds) becomes the difference in nanoseconds; `unix_ns`; `set_time_of_day` |
| `system/kernel/src/wait.rs` | A `Timer` by the time of day keeps the time it was given |
| `system/kernel/src/sys.rs` | 227, 164, 159, 305; 230 and the futex wait with `0x100` look at the clock again after a jump |
| `system/kernel/src/main.rs` | The earliest date; `power` writes the PC's clock |
| `system/kernel/src/settings/text.rs`, `system/kernel/src/settings.rs` | The key `pc-clock` |
| `system/kernel/src/desktop.rs` | Settings: the row `Date and time` |
| `system/userland/src/clock.rs` | **new**. What to do with an answer. No system calls; tested on the host |
| `system/userland/src/bin/clock.rs` | **new**. `/axiom/clock`: the command and the service |
| `system/services/clock.service` | **new**. The first service of AXIOM's own |
| `build.rs` | The date of the last commit, for the kernel; `put` lines |
| `tests/clock.rs` | **new**. `clock.rs` and `pc-clock`, without QEMU |

## Contracts

### Setting it

`fs::set_time_of_day(ns: u64) -> Result<(), i32>`: 22 for a time before the earliest date or after the year 2200. It changes the difference, raises a count `SET`, and logs how far it moved, in seconds.

| Call | Does |
|---|---|
| 227 `clock_settime(0, t)` | Sets it. Another clock: 22. Nanoseconds of a thousand million or more: 22 |
| 164 `settimeofday(t, zone)` | The same in microseconds. With `zone` alone: 0 and nothing happens, as the zone is 14's |
| 159 `adjtimex(buf)`, 305 `clock_adjtime(0, buf)` | With `modes` 0: the state. `status` has bit `0x40` (not in step) and the answer is 5 until the time was confirmed in this start, then 0. `ADJ_SETOFFSET` (`0x100`) moves the clock. Other modes: 1 |

Who may: anyone until 51 is built, and `log_passing!` names the program, as 39 does for `DISKS`. From 51 on `admin`, else 1. AXIOM's own `clock` service counts as `admin` for this alone.

### Whoever waits for a time of day

- A `Timer` with `wall` keeps the time it was given beside `at`. When `SET` has changed, `at` is worked out anew **before** anybody asks whether it rang. A time that is now past rings at once, one time, however many of its turns were jumped over.
- `timerfd_settime` with flag 2 (`TFD_TIMER_CANCEL_ON_SET`, together with 1): `read` answers 125 once after a jump, and `poll` says there is something to read.
- 230 on clock 0 with a fixed time, and futex waits with `0x100`, look at `SET` each time they wake, and go on or end by the new clock. `task::doze` gets a time that no longer holds, so **a jump forward ends every
  `wake_at` that came from the time of day**: mark those (`Task::by_day`) and set them to now.
- 63's watcher works its times out anew at a jump, and is built. Nothing changes there.

### The earliest date

`EARLIEST` is the date of the last commit, which `build.rs` asks `git log -1 --format=%ct` for; without git, 1 January 2026. The loader's time counts when it is later. Otherwise AXIOM starts at the later of `EARLIEST` and
the date in `/var/lib/axiom/clock`, and the log says `[axiom] the PC's clock says <date>, which can't be`. That file holds one line, seconds since 1970, and is written after a time was confirmed, at most once a day: a start in
which nothing changed must go on saving nothing. More than 32 bytes, not a number, or later than the PC's clock by over a year: as if it weren't there.

### Asking

- **The question:** `https://getaxiomos.org/time`, 10 seconds at most. The answer is at most 32 bytes: milliseconds since 1970 in digits, and a line end. An answer with an `Age` header above 0 came out of somebody's store and is refused. `http.rs` of `fetch` reads it, by `#[path]`.
- **What it says about AXIOM:** nothing. No name, no version, no number. The server sees an address on the Internet, as with news of updates (53).
- **When:** 5 seconds after the network is there, then once a day; after a failure in 5 minutes, then twice as long each time, up to 6 hours. In a script and with `--no-net`: never.
- **`judge(sent, came, answer, now)`** in `clock.rs`: the answer is taken for the middle between asking and hearing. More than 10 seconds between them: ask again. Off by 2 seconds or less: `Fine`. Before `EARLIEST`: `Refused`. Else `Set(to)`.
- **More than 5 minutes off,** the person hears it once: `The clock was <n> minutes slow and was put right.` (`hours`, `days`; `fast`.)
- **The certificate isn't valid on this date** (49 tells that apart from other failures): a window, once in each start: `AXIOM can't check what time it is.` / `This computer says <day> <month> <year>, <time>. Is that right?` `It's right`, `Set the clock`. After `It's right` the date counts as confirmed by a person
  and isn't asked about again in this start.
- **Switched off** in Settings with the others of 44's list: `services off clock`.

### By hand

`clock` prints the time, where it is from (`from the network, 3 hours ago`, `set by hand`, `from this PC, not checked`) and whether the PC's clock runs on local time. `clock set 2026-12-30 14:05` takes local time; an hour that doesn't exist that day (clocks go forward) is refused: `There is no 02:30 on that day: clocks go from 02:00 to 03:00.` One that
exists twice means the first. Settings: `Date and time`, with day, month, year, hour and minute, `Set`, and `Ask the network`.

### The PC's own clock

- **`pc-clock local`** in `/etc/axiom/settings`, or `utc`, which holds without a line. With `local` the kernel takes the zone's offset off the loader's time as soon as the settings are read; for the hour that comes twice, the later one.
  Between the start and that moment times are wrong by the offset, so `fs::init`'s own files get theirs afterwards.
- **It is noticed, not guessed:** when the network's time is off by the zone's present offset, to within 2 minutes, and that offset isn't 0, `clock` writes `pc-clock local`, once, and says so: `This PC's clock runs on local time, as Windows wants it. AXIOM leaves it that way.` 55 writes the line itself when it finds Windows.
- What the firmware says about a zone (`TimeZone` in its `EFI_TIME`) isn't believed. **Not confirmed:** that many PCs give 0 or "unknown" whatever is true; look at the reference PC and one other in stage 4. If both are right, use it.
- **Writing it:** in `power`, after everything is saved, when it is off by more than 2 seconds and the time was confirmed, through the firmware's `SetTime` (32 bytes into the runtime services, where `ResetSystem`, which `power` calls already, is at 104), with the same page tables and care. Last of all, so
  that firmware which hangs there costs nothing. In local time when `pc-clock` says so.

## Stages

1. **The clock can be set:** the calls, timers, sleepers, `EARLIEST`. With `attack`.
2. **By hand:** `/axiom/clock`, Settings.
3. **From the network,** against a server of the test. **It stays switched off in what people get until the owner has published `/time`** (see open questions).
4. **The PC's own clock:** `pc-clock`, noticing it, writing it back. In QEMU with `-rtc base=localtime`, then on the reference PC.

## Done when

- AXIOM started with the PC's clock three hours or two days off shows the right time within 10 seconds of having a network, and `clock` says where it is from.
- With a PC's clock in 2019 AXIOM starts at its own earliest date, `fetch` works, and the time is right afterwards.
- Windows and AXIOM on one PC, started in turn five times: both right each time.

## Tests

- `tests/clock.rs`: `judge` with late, negative, huge and cut answers; both nights when clocks change; `pc-clock` for every zone of this computer, there and back.
- `the_clock_can_be_set`: `waits` gets a part that moves nothing on this computer, and one that runs only inside AXIOM: a timer for a time that is jumped over rings once; 125 where asked for; a sleep by the first clock isn't shortened; `date` agrees.
- `the_network_puts_the_clock_right`: QEMU with `-rtc base=2027-05-01T00:00:00` and a server on this computer with a certificate from the test's own list, as `fetch_goes_by_the_clock` does. Then a server that lies: an answer from 1999, a megabyte, an `Age`, none at all, an unknown maker. The clock stays.
- **The first service of AXIOM's own** ends the state in which the watcher writes nothing. Run all tests with a small save disk, and `a_start_in_which_nothing_changed` too: `clock` must write no log line and no file where there is no network.
- `attack`: 227, 164, 159 and 305 with bad addresses, times below 0 and at the end of 64 bits; setting the clock 100,000 times while 32 timers wait.
- **On the reference PC, by hand. Not run yet.** The battery taken out; Windows in turn; `SetTime` really kept after the plug was pulled.

## Open questions

- **Which address, and may AXIOM ask it?** Default: `https://getaxiomos.org/time`, answered by the Worker in `site/`, which the owner publishes. Until then stage 3 is built and tested, and off. One address that somebody else runs would do as well, but then a stranger learns who uses AXIOM.
- Ask a second server, in case the first is wrong? Default: no. It is the one that updates come from, and whoever holds that has better ways to do harm.
- Tell programs of a jump? Default: only by the ways Linux has, above.

## Documents to write from

- Linux manual pages: `clock_settime(2)`, `settimeofday(2)`, `adjtimex(2)`, `timerfd_create(2)`.
- UEFI Specification 2.10, "Time Services": `EFI_TIME`, `GetTime`, `SetTime`.
- RFC 9110, `Date` and `Age`. RFC 8915, to see what is left out.
- The [service file](63-services.md) and [secure connections](49-cryptography.md) of AXIOM.
