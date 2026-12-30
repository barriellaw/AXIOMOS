# 43. Battery, sleep and heat

**Status:** Not built.
**Needs first:** 37.
**Needed by:** 45 for some laptops' microphones.

## Why

No code in AXIOM knows about batteries, lids or temperature. The tick runs a thousand times a
second whether anything happens or not, so a laptop would be warm and empty in a few hours.
Closing the lid would do nothing, and a full bag with a running laptop in it is dangerous.

## In scope

- Reading the battery, charger, lid, power button and temperatures.
- Using little power when nothing happens.
- Sleep and waking, and what happens when the battery runs out.
- Running the small programs in the ACPI tables, because all of the above is described there.

## Out of scope

- Writing memory to disk and turning off (hibernation): `docs/ROADMAP.md`, "Deferred". When the battery is nearly empty, AXIOM
  saves and turns off.
- Screen brightness: 42. Wake by network. Desktop PCs' fans beyond what the firmware does by
  itself.

## Design

**An interpreter for ACPI's bytecode (AML), in a corner of its own.** The tables hold small
programs that read the battery through the PC's own controller. There is no way round it on a
laptop. It is written like `dosrun/cpu.rs`: a model that can't reach anything except through a few
checked doors, tested on this computer with tables from real PCs.

**Sleep when nobody needs the processor, wake for a reason.** `arch::idle` sets the timer for the
next thing that is due instead of the next millisecond. A device's interrupt wakes the processor
and does nothing else; the poll that follows does the work (`docs/ROADMAP.md`, decision 2).

**S3 first, S0 idle later.** The reference PC's setup screen offers "Linux" sleep, which is S3:
the memory is kept, everything else is off, and the kernel starts devices again. The other kind
needs every device to be put to rest exactly right. The setup must be changed by the person, and
AXIOM tells them how.

## Where it goes

| File | Change |
|---|---|
| `system/aml/` | **new**. The interpreter: `parse.rs`, `run.rs`, `mod.rs`. No kernel types; doors are a trait. Add its `cargo:rerun-if-changed` line |
| `system/kernel/src/acpi.rs` | Doors for the interpreter; the embedded controller; events |
| `system/kernel/src/power.rs` | **new**. Battery, lid, heat, sleep, the plan to use |
| `system/kernel/src/arch.rs` | A timer for the next due time; saving and restoring the processor over sleep; the wake code |
| `system/kernel/src/task.rs` | `run_all` says when the next thing is due |
| `system/kernel/src/desktop.rs` | The battery in the bar; `tick` draws only when something changed |
| `system/kernel/src/sys.rs` | `0xA013` `POWER`; `/sys/class/power_supply` for Linux programs |
| `tests/aml.rs` | **new**. Tables from real PCs, and damaged ones |

## Contracts

### The interpreter

- Doors: memory and ports only inside the ranges the tables declare and that aren't normal memory;
  PCI settings; the embedded controller. Anything else is refused and logged once.
- Limits for each run: 1 million steps, 100 calls deep, 1 MB. Past them the run fails and the
  caller takes "unknown".
- It runs in its own kernel task and never while a device lock is held.

### `POWER` (`0xA013`)

`POWER(op, buf, len)`: 0 state, as lines `name=value`: `battery` (percent, or `none`), `charging`,
`minutes`, `health` (percent of its first capacity), `lid`, `heat` (degrees Celsius), `plan`. 1
sleep. 2 set the plan: `quiet`, `normal`, `fast`. 3 keep awake while this program runs, with a
reason people can read. 4 a count that rises with each change. 5 (96) a limit in milliwatts for this machine's chip,
0 for none: only for `/axiom/games`; outside the machine's own limits: 22. Op 0 gets the lines `watts` and `limit` then.

### What a person sees

| When | What happens |
|---|---|
| 10% left | `10% battery left, about <n> minutes.` once |
| 5% left | `The battery is almost empty. AXIOM will save your work and turn off in <n> minutes.` |
| 3% left | Files are written, programs are asked to close (103, with 60 seconds), AXIOM turns off |
| Lid closed, no other screen | Sleep after 5 seconds, always, also when the charger is in |
| Power button | A question: `Sleep`, `Turn off`, `Restart`, `Cancel`. Twice within a second: locks, and fingers don't open it (77). Held for 4 seconds: the PC cuts the power itself |
| 95 degrees | `This computer is very hot and is slowing down to cool.` At the PC's own critical point: save and turn off |
| A program keeps it awake | The battery panel names it |

### Sleep

1. Ask programs that asked to know (event kinds don't change; Linux programs see time jump). 2.
   Write files and flush. 3. Lock the screen, once 50 is built. 4. Each driver's `rest`, in the
   reverse order of starting. 5. Sleep. 6. Each driver's `wake`. A driver that fails is started
   anew. 7. The clock is read again: only how far it moved is added (97). If it wakes with the lid closed and no reason, it goes back
   to sleep after 10 seconds.

### Using less

- Nothing runs on a schedule shorter than 100 ms while nobody touches the computer. The clock is
  drawn once a minute.
- Deep rest through `MWAIT` with the states the processor lists. Its speed is left to the
  processor (HWP), with a hint for each plan.
- Pictures aren't drawn while the screen is off: after 5 minutes on battery, 10 on the charger.

## Stages

1. **The interpreter.** It loads the tables of ten different PCs and finds each device, on this
   computer.
2. **A timer for the next due time.** Counted in QEMU: fewer than 20 wakes a second when idle.
3. **Battery, lid, button, heat** on the reference PC, with the bar and the messages.
4. **Devices wake the processor.**
5. **Sleep (S3)** in QEMU, which can do it, then on the reference PC.
6. **Rest for each device** that nobody uses.
7. **S0 idle**, for PCs without S3. Only after everything else.

## Done when

- The reference PC, screen at half brightness, reads documents for 6 hours on a battery of at
  least 80% health. Write down the battery's health with the result.
- It sleeps and wakes 50 times, and loses less than 1% an hour asleep.
- An empty battery never loses a saved file.

## Tests

- `tests/aml.rs`: compare what each table gives with what the ACPICA tools (`acpiexec`) print,
  when this computer has them, else `SKIPPED`. Cut and change each table at random for a minute:
  no crash, no endless loop.
- `idle_is_quiet`: count wakes through a log line at the end of a script that sleeps.
- `sleep_and_wake`: QEMU's monitor `system_wakeup`; files, windows and sound go on.
- `attack`: `POWER` with bad addresses.
- **On the reference PC, by hand. Not run yet.** The two checks above; lid, button, charger in and
  out, also while asleep; a stick pulled out while asleep; the touchpad after waking (Lenovo's own
  notes say it may lag after S3).

## Open questions

- Which tables may be kept in this repository? Default: none, they are the makers' code. The test
  reads them from this computer and from a folder the owner fills.
- Should closing the lid with the charger in keep it running? Default: no. A setting for it, with
  a warning about bags.

## Documents to write from

- ACPI Specification 6.5: chapters 5 (tables), 7 (sleep), 10 (batteries), 11 (heat), 12 (embedded
  controller), 20 (AML).
- Intel Software Developer's Manual, volume 3: `MWAIT`, HWP, the TSC-deadline timer.
- The kernel's public description of `/sys/class/power_supply` (as a list of names; no code).
