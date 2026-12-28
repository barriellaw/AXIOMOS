# 37. Starting on a real PC

**Status:** Stage 1 built 2026-12-27 (`77fada5`): the ISO starts as a CD and as a USB stick, in QEMU. Stage 2 built 2026-12-27 (`2352d78`): turning off and restarting through the ACPI tables, in QEMU. Stage 3a built 2026-12-27 (`aa50004`): the start-up checks and the clock, in QEMU. Stage 3b built 2026-12-27 (`e574468`, `cf2382c`): messages kept over a restart, and the restart after a crash, in QEMU. Stage 3c built 2026-12-27 (`9b11772`, `1c27db9`): the start menu and the safe start, in QEMU. 4 and 5 aren't.
**Needs first:** nothing.
**Needed by:** 38, 39, 41, 42, 43, 48, 68. 44 and 45 stand on 38.

## Where what was built differs

- `tests/iso.rs` changes the arguments of the virtual computer itself; `src/lib.rs` still makes every `.iso` a CD.
- The unit test of the table is in `src/iso.rs`, not in a file of its own.
- `src/image.rs` changed too: the volume's table of clusters was one sector short at some sizes.
- Stage 2: `acpi::table` takes the memory to read from and the root's address, not only the name. Later code calls it with `mem::firmware`
  and `BootInfo.acpi`; that memory is never handed out, so no table is copied or kept.

## Why

Before stage 1:

AXIOM has only ever run in QEMU (`docs/STATUS.md`). Four things stand between it and a real PC,
before any driver:

- `src/iso.rs` writes a CD with a CD's start-up list and no partition table. Copied to a USB
  stick, most PCs won't find it.
- When something goes wrong the reason goes to a serial line (`log!`), which laptops don't have.
  `panic_screen` shows some of it, once.
- Nothing reads the ACPI tables, where a PC says how many processors it has, how to turn off and
  where its devices are. `main::power` knows QEMU's way.
- `arch::init` was written for one kind of machine. Real firmware leaves the processor in other
  states.

## In scope

- Naming one reference PC and writing down what is in it.
- A stick made from the ISO starts there.
- Reading the fixed ACPI tables, and turning off and restarting through them.
- Messages that survive a restart.
- A safe start, and a check of the hardware before AXIOM relies on it.

## Out of scope

- Drivers: 38 (USB), 39 (disks), 42 (screens), 44 (networks), 45 (sound).
- The small programs inside ACPI tables (AML). Spec 43, stage 1.
- PCs without UEFI. Secure Boot: turned off by the person until spec 52.

## Design

**One PC, known well.** The reference PC is the **Lenovo ThinkPad T14 Gen 2 with an Intel
processor** (2021). It is common second hand, business PCs of that kind are repaired and
documented, and Intel publishes manuals for its graphics and chipset. This is what Lenovo's data
sheet says is in it. Other specs point here.

| Part | What it has | Spec |
|---|---|---|
| Processor | 11th generation Core i5 or i7 (Tiger Lake), 4 cores, 8 threads | 41 |
| Graphics | Built into the processor, Intel Iris Xe | 42 |
| Disk | NVMe, M.2 2280, PCIe 4.0 x4 | 39 |
| USB | Two USB4/Thunderbolt 4 sockets, two USB-A | 38 |
| Keyboard, TrackPoint, touchpad | Touchpad by Synaptics, number `06CB:CE68`. **Not confirmed:** which bus it is on | 38 |
| Wired network | Intel I219-LM or I219-V. Some models have none | 44 |
| Wi-Fi and Bluetooth | Intel AX201 or AX210 | 44, 45 |
| Sound | Intel HD Audio with a Realtek ALC3287 | 45 |
| Security chip | TPM 2.0, a separate chip | 52 |
| Sleep | A choice in its setup: Windows (S0 low power idle) or Linux (S3) | 43 |

**Not confirmed, look before building:** whether the disk sits behind Intel's VMD controller by
default. If it does, the first version asks the person to turn that off in the PC's setup.

A desktop PC as reference was turned down: easier, but it proves nothing about batteries, lids and
touchpads, and most people have laptops.

**The same file for CD and stick.** The first 32 KB of a CD are unused, so a partition table fits
there and points at the FAT32 volume that is already inside. A separate stick image was turned
down: two files to test and to explain.

**Messages are kept in memory that isn't cleared.** The loader sets aside a small piece of memory
with a mark and a checksum. After a restart without power loss it is often still there. It is a
chance, not a promise, so a crash also shows its reason on the screen. Writing to a disk while
crashing was turned down: it could damage the files.

## Where it goes

| File | Change |
|---|---|
| `src/iso.rs` | Writes the partition table in front |
| `system/bootinfo.rs` | `acpi`, `kept`, `kept_len`, `flags` (3c), in the order `docs/ROADMAP.md` decision 8 gives |
| `system/loader/src/main.rs` | Finds the ACPI root table in the firmware's list; sets aside the kept memory; the start menu; checks |
| `system/kernel/src/acpi.rs` | **new**. Finds a table by name, checks its sum. No other kernel file reads raw tables |
| `system/kernel/src/arch.rs` | Sets every processor feature it relies on, instead of assuming it |
| `system/kernel/src/main.rs` | `power` through the tables; `panic` writes the kept messages; `safe` (3c) |
| `system/kernel/src/pci.rs` | The larger settings area, through the `MCFG` table |
| `tests/iso.rs` | Starts the ISO as a USB stick |
| `system/kernel/src/clock.rs` | **new**, 3a. The counter against the `HPET` or ACPI timer |
| `system/kept.rs`, `tests/kept.rs` | **new**, 3b. The kept memory's layout and the loader's part, shared by loader and kernel, without either's imports; and its test |
| `build.rs` | `system/kept.rs` in the list of files that cause a rebuild |
| `system/kernel/src/tty.rs`, `desktop.rs` | 3b and 3c. Kept lines, the crash's wait, `Safe start` |
| `system/kernel/src/dev.rs` | 3c. No network in a safe start |
| `tests/acpi_tables.rs` | **new**. Throws damaged tables at the reader, without QEMU |

## Contracts

- **Stick.** A protective old-style partition table (one entry, `0xEE`, from block 1, of the file's blocks less one), a GPT at
  block 1 and a copy at the end of the file. 128 entries of 128 bytes; the first block a partition may have is 34. One entry, attributes 0,
  of kind "EFI system partition" (`C12A7328-F81F-11D2-BA4B-00A0C93EC93B`) covering `AXIOM.IMG`: from its first block to its last, which is the
  first plus the FAT32 volume's own count of sectors, less one. The volume's "hidden sectors" says where the partition starts. The CD structures
  stay where they are. GPT blocks are 512 bytes, the CD's are 2048: the file's length is a multiple of 2048 and the volume starts on such a
  boundary. The second copy takes 9 CD blocks, which the CD's size field counts. The disk's and the partition's numbers are derived from the
  volume, differ from each other, and are the same for the same files: they name a build, not one stick.
- **Writing a stick** means block for block (`dd`, or a tool's "DD mode"), which erases it. Copying the file onto a stick doesn't work. A stick
  is larger than the file, so the second copy of the table isn't in its last block, where UEFI wants it: accepted. The first copy is used.
  Nothing on a stick is verified before spec 52, and spec 39 moves the writer of the table into `system/partitions.rs`.
- **Tables read:** `XSDT` (or `RSDT`), `FACP`, `APIC`, `HPET`, `MCFG`, `DMAR` (its presence only), and the `DSDT`, which `FACP` leads to
  (offset 140, else 40). The root comes from the firmware's list: the ACPI 2.0 entry, else the 1.0 one. No alignment is assumed. The
  root's first 20 bytes sum to zero, and from revision 2 its whole length too. A table is read only if its header, and then all of it, lie in
  memory the kernel never hands out and already maps (not device memory, and not the "reserved" kind, which can be that); its length is at most 1 MB and its sum is checked; a root table has
  at most 128 entries. `acpi::table(name: &[u8; 4])` gives the first of that name. A table that is wrong is treated as missing. What was found
  is logged once. The reader imports nothing from the kernel and gets memory through a function, so that `tests/acpi_tables.rs` can use it.
  A field of `FACP` exists only if the table's length covers it.
- **Kept messages (3b):** 64 KB that the loader reserves before anything else, as its own kind of memory (`0x80004158`), at `0x2000000`,
  else `0x8000000`, else none (`kept_len` 0). `{ mark u64, state u32, early u32, end u64, sum u32, last u32, ring }`. `mark` is `AXIOMK01`; a
  change of the layout changes it. `end` counts all bytes ever written into the ring, so a full ring keeps the last lines; `sum` is the
  wrapping sum of the ring's bytes, kept up as they go in (the byte that goes is taken off). `state`: 1 starting, 2 desktop drawn, 3 stopped
  on purpose, 4 crashed. `last`: the `state` in which the start ended whose text this is; 0 once a kernel has taken the text over.
  - **Whatever is found there may be anything:** check the mark, `state` 1 to 4, `last` at most 4, `early` at most 3, `end` at most 2^40 and
    the sum, before any of it is believed. Not sound: treated as nothing kept, as after a cold start.
  - **Sound doesn't mean true:** whatever ran before can write a sound record. Nothing but the message below and the start menu (3c) may
    depend on it.
  - **The loader** takes the memory first. Once the computer isn't refused, and if the memory is sound, it sets `last` to `state` where `last`
    is 0, `state` to 1, adds 1 to `early`, up to 3, and flushes the header (`clflush`). A start that ends in the loader leaves the text and
    `last` as they were, so the next kernel still reports the crash before it. When it isn't, it writes the header anew, as the kernel does (3c):
    a start that never reaches the kernel has to count, also the first one after the computer was off. It never prints
    the text. **How many starts in a row failed is `early` before the loader adds to it:** the start in progress is counted in what it stores.
  - **The kernel** copies the old text into a static buffer as the first thing it does, before `arch::init`, which already logs. So no line
    of this start is in it, and a crash early on is kept too. Then it empties the ring: ring, `end`, `sum` and `last` to 0. If nothing sound was
    there it writes the header anew (`state` 1, `early` 1, `last` 0), the mark last. `state` 2 comes when the desktop is first drawn. `early`
    goes to 0 once it has been up for a minute (a crash right after the desktop would otherwise go on for ever), or by `power`, which sets
    `state` 3 after the last save.
  - After each write it flushes what it changed out of the processor's caches (`clflush`). Otherwise the computer's reset button would leave
    a ring whose newest bytes are missing, and the sum would be wrong. A reset in the middle of a write still loses the text; that is
    accepted.
  - In the old text anything but printable ASCII and the new line becomes `?`. The text of a full ring begins after its first new line.
  - After saved files are back it writes `/var/log/last-start.txt`, unless no text was kept: a start that ended in the loader said nothing, and
    mustn't replace what an earlier one said. The first line says how that start ended and when this was written. It
    logs `[axiom] last start: state <last>, <n> bytes kept, <early> early`. If `last` is 1, 2 or 4, a desktop also gets a message titled
    `AXIOM stopped unexpectedly`, after its first round, whose windows would cover it: `AXIOM stopped unexpectedly last time. What it said
    last is in /var/log/last-start.txt.` The same if `last` is 3 and `early` more than 1: a start has ended in the loader since. If the file
    isn't written, only the first sentence. It isn't when a folder has its name, when `/var/log` is no folder, or when it would take more than
    an eighth of what is free on the save disk: a full save disk saves nothing more, and a person's files come first.
  - Nothing kept: it logs `[axiom] last start: nothing kept`, writes and says nothing, and an older file stays. Losing power loses all of it.
- **After a crash (3b):** the count of crashes goes up before anything else, then `state` 4, then the reason in the log. The screen, `AXIOM
  had to stop`, shows the reason for 30 seconds or until a key, then AXIOM restarts without writing files: `Something went wrong inside the
  system itself. AXIOM starts again in 30 seconds, or when you press a key.` Before there is a screen it restarts at once. With a script it turns off,
  so that a test's computer doesn't stay on, unless a test asked for the crash. A crash while saving or turning off restarts too: the reason
  would be lost with the power.
  - None of this asks for memory, because having none is a reason to crash: the reason goes through a static buffer (a stack overflow is
    reported on a stack of 16 KB). A second crash on the way goes straight to the reset and logs nothing, since the log may be
    what is broken; a third one halts.
  - For the first 2 seconds keys are read and thrown away, so that someone who was typing sees the reason. After that a key counts if it
    wasn't held already. Letting go of one and the mouse don't count.
  - The reset ways are a function of their own, which `power` and `panic` share and which saves nothing. After a crash, port `0xCF9` with 2,
    then 6, is tried first when the table names that port with bit 3 set (`q35` says `0x0F`): on Intel's chipsets that bit asks for a power
    cycle, which loses the messages. Directly before each reset it tries, after saying which, it flushes the caches (`wbinvd`).
  - A crash at every start restarts every time. 3c is the way out.
- **Never keep** typed text, file contents or programs' output there: only the kernel's own lines. Lines that start `[trace]`, the questions
  AXIOM asks, lines with the name of a file or a program (which is a file's name) and the computer's addresses on a network aren't kept: the
  kernel logs those with a macro of their own, `log_passing!`, because the log arrives in pieces that can't be told apart by how they start.
  This keeps them out of the file and off the save disk. It doesn't wipe them: whatever starts next can still find the ordinary log, and other
  things that were in memory, until something is written over them.
- **The start (3c).** After it has counted the start, and before it reads any file, the loader says `Hold Shift for a safe start, or press
  Escape for choices.` and looks for a key 100 times, 10 ms apart, so that a slow first answer doesn't use up the second. Other keys don't end it.
  When a script is to run there is no message, no wait and no menu, also after failed starts: nobody is there to answer. `opt/axiom/patient`, which
  only a virtual computer can set, makes it 5 seconds, for tests. `shift_gives_a_safe_start` goes without.
  - **Keys** come from `EFI_SIMPLE_TEXT_INPUT_EX_PROTOCOL` on the console's input handle. Shift counts from the key's shift state when the
    firmware calls it valid, also when it says that there is no key: so in edk2. **Not confirmed** for other firmware; stage 4 tries it. Without that
    protocol, or when `CheckEvent` calls its event for keys an invalid parameter (firmware that only pretends to have it may freeze when asked for a
    key): no message and no wait, and after three failed starts the menu opens all the same and takes `Safe start` after its 30 seconds. Escape held
    from power-on may open the firmware's own setup, so it is asked for after the message; one that the firmware kept from before counts.
  - **The menu:** `Start AXIOM`, `Safe start`, `Turn off`; arrows and Enter. Above them `A safe start leaves the network off and the size of the
    screen as it is.`, below them `Choose with the arrow keys, then press Enter.` The chosen line has `> ` in front, not only another colour. Keys
    from before the menu are thrown away once, at most 100, so that an old Enter chooses nothing. Escape does nothing in it, and the arrows stop at
    the ends.
  - Opened with Escape, `Start AXIOM` is chosen at first, and it waits for as long as it takes.
  - **It opens by itself** when three starts in a row failed: when `early` was 3 before the loader added to it, which is what `Kept::starting`
    gives back. There is no message and no second before it. It begins with `AXIOM stopped soon after it started, at least three times in a
    row.`, `Safe start` is chosen at first and is taken after 30 seconds without a key, so that nobody has to be there: `Safe start begins in 30
    seconds if no key is pressed.`, counting down. Each key starts the 30 seconds anew. A key that is stuck holds it up for ever: accepted,
    because such a keyboard is of no use on the desktop either.
  - `Turn off` asks the firmware (`ResetSystem`). If that returns: `You can turn the computer off now.` The start stays counted as one that
    failed; a computer that is off forgets it.
  - Whichever way a safe start was chosen, the loader then says `This is a safe start.`
- **Safe start (3c):** bit 0 of `flags`, a `u64`; the other bits are 0 until 52. One processor, the screen mode left as the firmware has it
  (unless it is smaller than 640 by 480 or its pixel format is neither 0 nor 1, which AXIOM can't draw on: then as in an ordinary start), no
  network, and of the programs that start by themselves only `xserver`, which is part of the desktop; from 63 on AXIOM's own services too;
  the network's finds no card then. Saved files are put back. Today only the screen and the network need code: there is one processor, and nothing else
  starts by itself. Only `dev::network` is left out, so the network card isn't touched at all, and programs here still reach each other. The
  kernel logs `[axiom] safe start: no network`. The desktop says `Safe start` beside the clock, where the bar then keeps 250 dots free, by one
  function for drawing and for clicks, Monitor says `No network: this is a safe start`, and a message titled `Safe start` says `This is a safe
  start. The network is off, and the size of the screen wasn't changed. Restart AXIOM to start it the usual way.`, after the desktop's first
  round and after the message about the last start. It counts as failed or good like any other start, so after a good one the next is an ordinary
  one. One that nobody chose stays until someone restarts AXIOM: accepted while nothing outside can connect to AXIOM. The crash's screen breaks
  its lines where the screen ends, because now it can be a small one.
- **The loader refuses (3a),** with the reason on the screen, when something AXIOM needs is missing: `AXIOM can't start on this computer:
  <what>. It needs <what it needs>.` Needed: NX, SMEP, 4-level paging (`CR4.LA57` off), and 900 MB in the firmware's map that programs may use
  (kinds 3, 4 and 7 above 1 MB), counted before files are read. Checked before anything that depends on them is switched on. A test that
  is about running short of memory sets `opt/axiom/anymemory`, which only a virtual computer can.
- **The processor's state (3a)** is written whole, not patched over what the firmware left: `CR0` `0x80010033`, `CR4` `0x100660` (PAE, MCE,
  OSFXSR, OSXMMEXCPT, SMEP), the page attribute table `0x0007040100070406`, task priority 0. The kernel logs both registers.
- **The clock (3a):** the processor's counter is measured against the `HPET`, else the ACPI timer, for 100 ms at start, and that rate is
  used: the loader's own figure can be 300 parts in a million off. Without the promise of a steady counter ("invariant TSC", CPUID
  `0x80000007`, bit 8 of EDX) AXIOM **warns and goes on**, and compares again about every second; above 200 parts in a million it takes the
  new rate and starting point together, so that the time never goes back (more than a tenth
  away: only when the next comparison agrees that it is that far). A comparison after more than 3 seconds starts over, because a
  24-bit ACPI timer wraps. The `HPET` is written to, so only an address from `0xF0000000` to 4 GB is believed, on a 1 KB boundary, and only
  when it says how long its ticks are. No reference, or one that stands still: log it and go on. **Never refuse for this:** QEMU as the tests start it
  makes no promise.
- **Turn off:** first the sleep registers of `FACP`: PM1a at 64 (or the address at 176 if 172 says port space), PM1b at 68 (188, 184); 0 means
  there is none. If bit 0 (`SCI_EN`) of PM1a is clear and `SMI_CMD` (48) isn't 0, write `ACPI_ENABLE` (52) there and wait for the bit. Then keep
  the other bits, put the sleep value in bits 10 to 12 and set bit 13. Just before that, nothing that happened earlier may be left to wake the
  computer: clear the enables of both `GPE` blocks (80 and 84, lengths 92 and 93, the second half of each block) and wipe their status and
  the `PM1` status registers (56 and 60) by writing back. The values come from `_S5_` in the `DSDT`, until spec 43 reads it
  properly: `08`, optionally `5C`, `_S5_`, `12`, a length of 1 to 4 bytes, a count, then values written `00`, `01` or `0A xx`. Both values are
  below 8. No match, or two that differ: don't write, a wrong value can mean sleep. A PC with reduced hardware (bit 20 of the flags at 112) is
  treated as having none. If that did nothing: say `You can turn the computer off now.`, then ask the firmware (`ResetSystem`), which should
  not return.
- **Restart:** the reset register (at 116, value at 128, only with flag bit 10, port space only), then port `0xCF9` (2, a pause, 6), then a
  triple fault. The firmware isn't asked.
- Each attempt is logged with the way, port and value before it is made, and waited on for a few seconds. The ports are worked out once, at
  the start, so that a crashed kernel can still turn a test's computer off.
- The kernel must not write outside memory the firmware's map calls free, and must leave runtime
  areas alone.

## Stages

1. **A stick that starts.** The partition table; the ISO starts in QEMU as a USB stick with OVMF.
2. **ACPI tables, off and restart.** In QEMU. `bootinfo.rs` gets `acpi` only, the loader finds the root, `acpi.rs`, `power` and the
   turn-off of a scripted crash.
3. **Start-up care,** in three parts, each merged on its own:
   **3a** the loader's refusals, the processor's state and the clock; **3b** kept messages, what the last start came to, and the restart after
   a crash; **3c** the start menu and safe start, which needs 3b's count.
4. **The reference PC.** Go through the list below and write down what happened, good or bad. The setting that makes AXIOM crash on purpose
   exists in QEMU only, so this needs a build made for it.
5. **Hardware report.** The larger PCI settings area (`MCFG`) comes first. `hardware` in AXIOM's terminal prints the processor, memory map, every PCI
   device with its numbers, tables found and which driver took what. No serial numbers. That text
   is what a person sends when their PC doesn't work.

## Done when

- The ISO written to a stick block for block starts the reference PC to the desktop 20 times out of 20.
- Turning off turns it off, and restarting restarts it.
- After a crash made on purpose, the next start shows its reason.

## Tests

- `tests/iso.rs`: the same file as `-cdrom` and as `usb-storage` (`qemu-xhci`, `removable=on`, read-only, so that firmware can't mend it). The
  firmware also reads the CD's start-up list from a stick, so a start with the CD's blocks 16 to 18 zeroed is what shows the partition table works.
  Also one on a copy made 64 MB longer, as on a larger stick. `sfdisk --verify` and `--dump`, or `SKIPPED` without it; it exits 0 on a damaged
  table, so what it says is read. A unit test checks both tables' sums.
- `tests/acpi_tables.rs`: every length and offset wrong in turn; tables that point at each other; a 116-byte `FACP`; `_S5_` missing, twice with
  different values, and with values of 8 or more.
- `tests/axiom.rs`: AXIOM's ports on QEMU `q35` are the ones QEMU's own power-off uses, so the log says which way was taken. Off on `-machine pc`
  (port `0xB004`), restart on `q35` (reset register `0xCF9`, value `0x0F`) with a second start seen, and restart on `pc` (no reset register).
  Asking the firmware to turn off and the triple fault are tried by hand: QEMU's firmware doesn't start without tables.
- 3a, in `tests/axiom.rs`: refusals with `-cpu host,-nx`, `host,-smep` and `-m 900`; the logged registers; a rate made wrong on purpose
  (`opt/axiom/tsc` for the start's figure, `opt/axiom/drift` for later) is put right, with `-machine q35,hpet=off` for the ACPI timer.
- 3b, with `opt/axiom/crash`: `once` crashes only if nothing is kept, and restarts even when a script is to run, so that one run of QEMU has
  the crash and the start after it. `later` does so after the desktop was drawn, `twice` crashes again while reporting, `full` takes all
  memory first. Any other value crashes and turns off, as in stage 2. Only what the second start says counts: both write to one log.
  `a_crash_leaves_its_reason` prints the file in the second start. `a_crash_waits_for_a_key`, with `full` and a desktop: a held key, one
  pressed at once and the mouse don't restart it, a new key does. `a_reset_is_noticed`: QMP `system_reset`. `names_and_traces_are_not_kept`:
  an ordinary restart after a traced program that makes an unknown call, and one that faults. `a_crash_waits_for_a_key` ends with a restart from
  the menu, which isn't called unexpected. `a_crash_doesnt_wait_for_ever`: nobody presses a key, and there is no save disk, so there are two
  messages. `the_last_start_takes_nobodys_place`: a folder with the file's name, and a save disk that is nearly full.
  `tests/kept.rs`, on the computer, throws damaged kept memory at its reader. QEMU can't show whether `clflush` and `wbinvd` are enough.
- 3c, in `tests/axiom.rs`, with keys through QMP. QEMU doesn't repeat a held key as a keyboard does, so Shift is pressed again and again.
  `shift_gives_a_safe_start`, with a saved file, neither a network nor a look for its card in the log, and an ordinary start after it.
  `a_safe_start_leaves_the_screen_alone`: a first screen of 800 by 600 (`-global VGA.xres=800 -global VGA.yres=600`), read from the log, because
  the helpers for pictures expect 1280 by 800. `escape_shows_the_choices`: each of the three. `three_failed_starts_lead_to_a_safe_start`: three
  resets, the first one while the loader of a computer that was off still listens; no menu before the third; and one key in the menu.
  `a_script_is_never_asked`: the same resets with a script.
- **On the reference PC, by hand. Not run yet.** For each: date, commit, firmware version, result.
  1. Start from the stick 20 times, from cold and by restart.
  2. The memory size in Monitor agrees with the PC's setup screen, less what the firmware keeps.
  3. The clock is right after an hour, to one second.
  4. Turn off, restart, hold the power button.
  5. Crash on purpose, restart, read the reason. Then press the reset button, or hold the power button, while AXIOM runs, and see what is kept.
  6. Safe start: hold Shift, then at another start press Escape. Is one second enough, and does this firmware report Shift alone? Does it notice
     a Shift that was held from before, and does a held key slow it down? In QEMU a Shift from before is lost, and one that is pressed again and
     again holds the firmware up by many seconds.

## Open questions

- Which PC, if the owner has another one at hand? Default: the T14 Gen 2. Changing it means
  redoing the table above and checking that public manuals exist for each part.
- Is the kept memory still there after a restart on this PC? Default: try it in stage 4; if not,
  keep the reason in a UEFI variable of at most 4 KB, written by the loader's runtime access.

- Does the reference PC turn off without its `_PTS` program (AML, spec 43)? Default: assume it does; stage 4 tries it.

## Documents to write from

- UEFI Specification 2.10 (start-up from removable disks, GPT, memory map), uefi.org.
- ACPI Specification 6.5 (root table, `FACP`, `APIC`, `MCFG`, reset register), uefi.org.
- Intel 64 and IA-32 Software Developer's Manual, volume 3.
- ECMA-119 (CD layout) and the El Torito specification.
- Lenovo PSREF, ThinkPad T14 Gen 2 (Intel).
