# 97. The right time

**Status:** Not built.
**Needs first:** nothing for stages 1 and 2; 49, stage 3 (secure connections, built) for stage 3; 51 for who may set the clock.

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
a protocol that AXIOM lacks; what it would add is precision nobody needs yet.

**The check of certificates gets no way round it.** The date decides whether a certificate counts, and a certificate is needed to learn the date. When the clock is
far off, that is a knot. Loosening the check for this one question was turned down: `AGENTS.md` allows no way round, and whoever can bend the clock bends everything after it. Two things keep the
knot rare: a PC's clock that can't be right is replaced by a date AXIOM is sure has passed, and when a certificate fails because of its date, the person is asked.

**Two clocks stay two.** `arch::now_ns()` never jumps and nothing here touches it. Only the difference to the time of day changes.

**The clock jumps, it isn't bent.** Making seconds a little shorter until the clock is right was turned down: nothing below 2 seconds is corrected
at all, and above that a person would wait for hours.

**The PC's clock may be somebody else's too.** Windows keeps local time in it and changes it by an hour twice a year. So AXIOM **leaves alone what is a multiple of a quarter of an hour**: that is no slow clock, it is another zone or another
rule for summer. Only what is left over is a clock that runs wrong, and is put right.

**A short program, not a service.** The desktop starts `/axiom/clock ask`, as it starts the watcher over services, and the program ends when it knows. A service was turned down: the watcher writes down each start, and today a start of AXIOM in which nothing happened writes nothing.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/fs.rs` | The line `clock-at-start` in `/proc/axiom`; `EPOCH` (whole seconds) becomes the difference in nanoseconds; `unix_ns`; `set_time_of_day` |
| `system/kernel/src/wait.rs` | Timers set to a fixed time of day move with a jump |
| `system/kernel/src/task.rs` | After a jump: `Proc::plan` for each program, and sleepers look again |
| `system/kernel/src/sys.rs` | 227, 164, 159, 305; 230 and the futex wait with `0x100` |
| `system/kernel/src/main.rs` | The earliest date; `power` writes the PC's clock |
| `system/kernel/src/settings/text.rs`, `system/kernel/src/settings.rs` | The keys `pc-clock` and `network-time` |
| `system/kernel/src/desktop.rs` | Settings: the row `Date and time`. Starts `/axiom/clock ask` |
| `system/userland/src/clock.rs` | **new**. What to do with an answer. No system calls; tested on the host |
| `system/userland/src/bin/clock.rs` | **new**. `/axiom/clock` |
| `system/userland/src/bin/fetch/http.rs`, `tests/fetch.rs` | `Head` gets `age` |
| `system/userland/src/bin/services/read.rs`, `system/userland/src/bin/services/watch.rs`, `system/userland/src/bin/services/main.rs` | Whether the clock is set is asked of the kernel |
| `build.rs` | The date of the last commit, for the kernel; `put` lines |
| `tests/clock.rs` | **new**. `clock.rs` and `pc-clock`, without QEMU |

## Contracts

### Setting it

`fs::set_time_of_day(ns: u64) -> Result<(), i32>`: 22 for a time before 2026 or after 2200. It changes the difference and raises a count `SET`. How far it moved is said with `log_passing!`, at most once a minute: a program could make many such lines.

| Call | Does |
|---|---|
| 227 `clock_settime(0, t)` | Sets it. Another clock: 22. Nanoseconds of a thousand million or more: 22 |
| 164 `settimeofday(t, zone)` | The same in microseconds. With `zone` alone: 0 and nothing happens, as the zone is 14's |
| 159 `adjtimex(buf)`, 305 `clock_adjtime(0, buf)` | Always gives the state. `modes` 0 changes nothing. `ADJ_SETOFFSET` (`0x100`, with `ADJ_NANO` `0x2000` in nanoseconds) moves the clock. `ADJ_STATUS` (`0x10`) may only set or clear bit `0x40`. Other modes: 1 |

`status` has two bits: `0x40` (`STA_UNSYNC`), **not confirmed**, until somebody clears it in this start; and `0x1000` (`STA_CLOCKERR`), **a guess**: the PC's clock couldn't be right, and nobody has set it since. The answer is 5 while `0x40` is set, else 0. Setting the clock takes `0x1000` away and leaves `0x40`.

Who may: anyone until 51 is built, and `log_passing!` names the program. From 51 on `admin`, else 1. **`/axiom/clock` has no right of its own but for asking the network:** the kernel gives it at `execve`, to `/axiom/clock` from the start-up disk with `ask` as its only argument, whoever starts it, and it ends with that program. `clock set` and `clock set-pc` need `admin` of whoever started them, by 50's window. If the right went with the file, any app could start `clock set` with a date of last year, and an old, stolen
certificate would count again.

`/run/axiom/clock` holds one line: `network` or `person`, and the time of it in seconds since 1970. `/axiom/clock` and the Settings window write it. It is for showing; nothing is decided by it.

### Whoever waits for a time of day

- **Only a timer that was set to a fixed time of the first clock moves.** One that was set as "in 10 minutes" isn't touched, although `wall` is true for it today: `Timer` gets `fixed`, set in `set` when `time` and `wall` are both true, and the difference that held then.
- Every function of `Timer` first compares that difference with the present one. If they differ, `at` moves by as much the other way (never below 1), and `before` becomes `fired` + 1, as in `Timer::set`, so that `Open::arrivals` never shows an old number, also when it had rung several times: a program with edge-triggered epoll would hang. Then the new difference is kept.
- What is past now is ready at once. What had rung before the jump and wasn't read stays there to be read, also after a jump back. `read` gives the number of turns, as `due` does already; a signal comes once, with the rest as its overrun.
- `Proc::plan` is called for every program after a jump: `task::alarms` looks at `Proc::next` and not at the timers.
- `timerfd_settime` with flag 2 (`TFD_TIMER_CANCEL_ON_SET`, together with 1): `read` answers 125 once after a jump, and `poll` says there is something to read.
- 230 on clock 0 with a fixed time, and futex waits with `0x100`, work `wake_at` out from the time of day **each time they go round**. At a jump every thread that sleeps until a time is woken once. So each such wait must look at its own time before it says that it has passed: check that in all callers of `rest` and `doze`.
- 63's watcher works its times out anew at a jump. **Two things change there.** It asks the kernel whether the clock is a guess (`status`, bit `0x1000`) in place of comparing with `SET`, **in all three places:** `settled` and `next` in `read.rs`, and `tick` in `watch.rs`. While it is a guess, `settled` gives back what it was given and `next` nothing for `at`; when it stops being one, `tick` does what it does today when `SET` is passed. A guess is always later than 2026, and often months old: with the old comparison every last start would be dropped, and
  all jobs with `at` would run at once when the clock is right, which 63 forbids. The bound `SET` inside `settled` stays. And a clock that is put right while a job with `every` runs makes it run twice today (63, "Known gaps"): mend that in stage 1.

### A PC's clock that can't be right

The loader's time counts if it is in 2026 or later, as now. Otherwise it is **a guess**: the later of the date of the last commit (`build.rs` asks `git log -1 --format=%ct`; without git, 1 January 2026) and the date in `/var/lib/axiom/clock`. The log says `[axiom] the PC's clock says <date>, which can't be`.

- That file holds one line, seconds since 1970, written after a time was confirmed by the network, at most once a day and never in a start in which nothing was confirmed. It is read after `save::init`, so files of the start-up disk keep the commit's date. More than 32 bytes, not a number, before the commit's date or more than 5 years after it: as if it weren't there.
- A clock that is more than a day earlier than that file's date is a guess too: a day, because local time can be 14 hours off. One between 2026 and the commit is believed when there is no such file: the tests rest on that.
- 82 adds the newest signed thing seen, in the same two places.

### Asking

- **`network-time yes`** or `no` in `/etc/axiom/settings`. What holds without a line is one constant, `ASKS`: **`no` until the owner has published the address** (see open questions).
- **When:** the desktop starts `/axiom/clock ask` 5 seconds after a network is there, then once a day; after a failure in 5 minutes, then twice as long each time, up to 6 hours. Never two at once. In a script there is no desktop, so never; in a safe start and with `--no-net` there is no network.
- **The question:** `https://getaxiomos.org/time`, 10 seconds at most. **The address is a constant. No argument, variable or setting changes it:** from 51 on this is the one program that may set the clock, and whoever could give it an address of their own could set it. For tests `/etc/hosts` leads that name to an address that QEMU passes on to the test's server on port 443 (`guestfwd`, **not tried yet**), with the test's list in the place of `/axiom/roots.pem`. The answer is at most 32 bytes: milliseconds since 1970 in digits, and a line end. An `Age` above 0 came out of somebody's store and is refused, and so is a redirect. `http.rs` of `fetch` reads it, by `#[path]`; `ask` there is told whether the connection stays open and whether it names itself, which it always does today. A server that closes all the same: the one answer there is counts.
- **What it says about AXIOM:** nothing. No name, no version, no number. The server sees an address on the Internet, as with news of updates (53).
- **`judge(sent, came, answer, now, least)`** in `clock.rs`, `least` being the commit's date from `build.rs`: `sent` is when the question itself went out, on a connection that was there already. The answer is taken for the middle. More than 1 second between them: ask again on the same connection, 3 times at most, and take the shortest. Off by no more than 2 seconds and half that gap: `Fine`. Before the commit's date: `Refused`. Else `Set(to)`. After `Fine` and `Set` it clears `0x40`.
- **More than 5 minutes off,** the person hears it once: `The clock was <n> minutes slow and was put right.` (`hours`, `days`; `fast`.)
- **The certificate isn't valid on this date** (`Why::Time` in `fetch`): a window, once in each start: `AXIOM can't check what time it is.` / `This computer says <day> <month> <year>, <time>. Is that right?` `It's right`, `Set the clock`. Somebody on the network can bring that window up with an old certificate of their own. So `It's right` only closes it: it confirms nothing, and the PC's clock isn't written because of it.
- Exit codes: 0 known, 1 couldn't ask, 2 the date was in the way.

### By hand

`clock` prints the time, where it is from (`from the network, 3 hours ago`, `set by hand`, `from this PC, not checked`, `a guess: this PC's clock isn't set`) and what `pc-clock` says. `clock set 2026-12-30 14:05` takes local time; an hour that doesn't exist that day (clocks go forward) is refused: `There is no 02:30 on that day: clocks go from 02:00 to 03:00.` One that
exists twice means the first. Settings: `Date and time`, with day, month, year, hour and minute, `Set`, and `Ask the network`, which starts `/axiom/clock ask` whatever `network-time` says. Setting by hand clears `0x40`. `clock set-pc` writes AXIOM's time into the PC's clock at the next turning off, whole and as `pc-clock` says, whatever the quarters are. It leaves the file `/var/lib/axiom/clock-set-pc` for that, which from 51 on only `admin` may make; `power` deletes it, saves, and then writes the clock. It asks first: `Is another system on this PC? It will see the new time too.` `Set it`, `Cancel`. In a script `--yes`.

### The PC's own clock

- **`pc-clock local`** in `/etc/axiom/settings`, or `utc`, which holds without a line. With `local` the kernel takes the zone's offset off the loader's time, **once, in `settings::init`**; for the hour that comes twice, the later one. A line that is written later counts from the next start: `settings::apply` runs at every change, and would take the offset off again.
- **How far it is off** is the PC's clock at the start against the time as it is known now: line `clock-at-start` in `/proc/axiom` (104 has the file; whoever is first makes it) gives the loader's time and `now_ns` then. Its **quarters** are the nearest multiple of 15 minutes, 0 below 10 minutes; the **rest** is what is left over, never more than 7.5 minutes but for that case.
- **It is noticed, not guessed:** when the time from the network shows that the quarters are the zone's present offset, and that offset isn't 0, `clock` writes `pc-clock local`, once, and says so: `This PC's clock runs on local time, as Windows wants it. AXIOM leaves it that way.` 55 writes the line itself when it finds Windows.
- Until a zone is chosen that can't be told. AXIOM's own time is right all the same, from the network, at each start.
- What the firmware says about a zone (`TimeZone` in its `EFI_TIME`) isn't believed. **Not confirmed:** that many PCs give "unknown" whatever is true; look at the reference PC and one other in stage 4.
- **Writing it,** in `power`, after `save::now` and before turning off or restarting. Only when the time was confirmed and the rest is more than 2 seconds. **What is written is the right time with the quarters left as they were:** a clock on New York's time that is 5 minutes slow is off by 5 hours and 5 minutes, and gets back only the 5. More than 14 hours off is always a wrong clock: then what `pc-clock` says is written. **A clock that is wrong by hours and shares its PC with nobody** stays wrong by them, and AXIOM corrects itself from the network at each start; `clock set-pc` writes it on a person's word.
- By the firmware's `GetTime` and then `SetTime` (24 and 32 bytes into the runtime services; `ResetSystem`, which `power` calls already, is at 104), with the same page tables and care. The fields for zone and summer go back as `GetTime` gave them.
- **Firmware that hangs there** would keep the PC on, and each time again. So before the call a file `/var/lib/axiom/clock-try` is made and saved, and afterwards deleted and saved. If it can't be saved, the PC's clock isn't written. A start that finds it never writes the PC's clock again, and the log says so.
- **After sleep** (43, step 7) only how far the PC's clock moved while asleep is added, never its time itself.

## Stages

1. **The clock can be set:** the calls, timers, sleepers, the guess, 63's two changes. With `attack`.
2. **By hand:** `/axiom/clock`, Settings.
3. **From the network,** against a server of the test. `ASKS` stays `no`.
4. **The PC's own clock:** `pc-clock`, noticing it, writing it back. In QEMU, as the test below does it, then on the reference PC.

## Done when

- AXIOM started with the PC's clock seven minutes or two days off shows the right time within 10 seconds of having a network, and `clock` says where it is from.
- With a PC's clock in 2019 AXIOM starts at its guess, `fetch` works, and the time is right afterwards.
- Windows and AXIOM on one PC, started in turn five times, once with no zone chosen in AXIOM and once over a night when clocks change: both right each time.

## Tests

- `tests/clock.rs`: `judge` with late, negative, huge and cut answers; both nights when clocks change; `pc-clock` for every zone of this computer, there and back; the rule of 15 minutes: every zone, 5 minutes slow and 5 fast.
- `the_clock_can_be_set`: `waits` gets a part that runs only inside AXIOM, where no other clock is touched: a timer for a fixed time that is jumped over rings; one set as "in 10 minutes" doesn't; one that repeats gives its turns; a jump back and edge-triggered epoll; 125 where asked for; a sleep by the first clock isn't shortened; `date` agrees.
- `the_network_puts_the_clock_right`: QEMU with `-rtc base=` two hours ahead of this computer's clock, which lies in the 30 days for which the test's certificates count, and a server on this computer with a certificate from the test's own list, as `fetch_goes_by_the_clock` does. Then a server that lies: an answer from 1999, a megabyte, an `Age`, a redirect, none at all, an unknown maker. The clock stays.
- `a_pc_shared_with_windows`: `-rtc base=` with a fixed date and a zone's offset worked in, the zone given with `opt/axiom/zone`; with no zone chosen, with one, an hour off, and 5 minutes slow besides. AXIOM **restarts inside the same QEMU** (`changed_run` with `reboot`), and the loader's time after it is what was written: a new QEMU would read `base` again.
- Once 51 is there, in `attack`: an app without `admin` starts `clock set` and `clock set-pc`, `clock ask` with a second argument, and a copy of `/axiom/clock` in its own folder; it makes `clock-set-pc` itself. The clock stays.
- `tests/services.rs`: a last start later than the guess is still there afterwards, and nothing runs at once when the clock is put right.
- The tests that start with a clock in 2020 or in 2026 (`fetch_goes_by_the_clock`, those of `services`) go on; the one that expects `The clock isn't set` now gets it from `0x1000`.
- A desktop with a small save disk and no network, started twice: the second start writes nothing.
- `attack`: 227, 164, 159 and 305 with bad addresses, times below 0 and at the end of 64 bits; setting the clock 100,000 times while 32 timers wait: the log has two lines of it at most for each minute.
- **On the reference PC, by hand. Not run yet.** The battery taken out; Windows in turn; `SetTime` really kept after the plug was pulled.

## Open questions

- **Which address, and may AXIOM ask it?** Default: `https://getaxiomos.org/time`, answered by the Worker in `site/`, which the owner publishes. Until then stage 3 is built and tested, and off. One address that somebody else runs would do as well, but then a stranger learns who uses AXIOM.
- Ask a second server, in case the first is wrong? Default: no. It is the one that updates come from, and whoever holds that has better ways to do harm.
- Tell programs of a jump? Default: only by the ways Linux has, above.

## Documents to write from

- Linux manual pages: `clock_settime(2)`, `settimeofday(2)`, `adjtimex(2)`, `timerfd_create(2)`.
- UEFI Specification 2.10, "Time Services": `EFI_TIME`, `GetTime`, `SetTime`.
- RFC 9110 for redirects, RFC 9111 for `Age`. RFC 8915, to see what is left out.
- [63, services](63-services.md), jobs; [49, secure connections](49-cryptography.md).
