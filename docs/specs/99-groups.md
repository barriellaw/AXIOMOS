# 99. Groups nobody can leave

**Status:** Not built.
**Needs first:** nothing for stages 1 to 3; 88 for controllers' families; 73 for tries; 51 for apps.

## Why

AXIOM can't say "everything this program started". A service, or anything it starts, that calls `setsid` leaves its group, and `stop` doesn't reach it: `docs/STATUS.md`, 24 and 63 each say that only groups nobody can leave would close
that, and that no spec has them. A program's own memory limit counts for that program alone, so ten children may each have as much. Meanwhile three specs are about to bring a grouping each: 63 has `Proc::service`, 73 finds the programs of a try "by number", and 88 has
`Proc::family`. This is the one they can all use.

## In scope

- A mark that children get and nobody gets rid of. Groups inside groups.
- For a group: how many programs, how much memory, stop all, hold all, hear that it is empty.
- Services, and what 73, 78, 79 and 88 need of it.

## Out of scope

- What a group may see or open: 47 and 89 (rooms), 51 (permissions), 73 (tries).
- Turns on the processor: 90. The disk and the network, shared out by group: nobody has asked.
- Linux's own way of doing it, `/sys/fs/cgroup`. See open questions.

## Design

**A process belongs to one group, gets it from its parent, and can only go further in.** There is no call to move to another or to go out. `setsid`, `setpgid`, a parent that ends, `fork` twice: none of them changes it. That is the difference to every group AXIOM has today.

**Anyone may begin a group, but only inside their own.** So it needs no permission: nobody gets anything by it that they didn't have, and a hostile program that begins a hundred is still inside the one it was put in.

**Only from outside.** A group's limits are set, and its programs stopped, by whoever is further out. Being in a group gives no power over it. So a program can't lift its own limit, and needs no list of who may do what.

**Memory is charged by the page, not added up.** Adding up `Space::pages` would count what a `fork` shares twice, and a shell with ten children would be closed for memory it doesn't have. Each page remembers who first asked for it. That costs two bytes for each 4 KB, as `USERS` in `mem.rs` does.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/group.rs` | **new**. Groups: the tree, limits, counts. The sums import nothing from the kernel, so that a test can include them |
| `system/kernel/src/task.rs` | `Proc::group`, copied in `new_proc`; `may_add` asks the group; `Proc::service` goes; `run_all` passes over held ones |
| `system/kernel/src/mem.rs` | `OWNER`, one `u16` for each page; every place that gets a page for a program says for which group; `free_frame` counts back |
| `system/kernel/src/arch.rs`, `system/kernel/src/exec.rs` | What happens at the limit |
| `system/kernel/src/sys.rs` | `0xA025` `GROUP` |
| `system/kernel/src/fs.rs` | `/proc/<n>/group`; a kind of open file for op 6, with a count in `Open::arrivals`; shared pages are charged |
| `system/kernel/src/main.rs` | `marked` asks for the watcher's group |
| `system/userland/src/lib.rs` | `GROUP` and its helpers |
| `system/userland/src/bin/services/main.rs` | Each service gets a group; stopping goes by it |
| `system/userland/src/bin/bunch.rs` | **new**. `/axiom/bunch`: the command |
| `tests/groups.rs` | **new**. The sums, without QEMU |

## Contracts

### A group

`Group { number: u32, up: Option<Rc<Group>>, slot: u16, mark: Cell<Mark>, most: Cell<Limits>, now: Cell<Counts>, held: Cell<bool>, waits: .. }`. `Proc::group: RefCell<Rc<Group>>`.

- Numbers count from 1 and are never used twice. 1 is the group of all that has no other: what the desktop starts and what a script does. It has no limits and can't be stopped or held.
- **The watcher over services has a group of its own beside 1, not inside it** (`up` is none), and every service's lies in that. Otherwise any program of the desktop would be further out than the watcher and could hold it, and turning off waits for it.
- At most 8 deep, and 64 inside any one, counting all depths, but for group 1 and the watcher's. **Three separate numbers, so that nobody can take what another needs:** 600 that programs begin, 256 directly inside the watcher's (63 has at most that many services), 200 that the kernel makes for 73, 88 and 51. The same holds for slots, which can live longer than their group. Past that op 0 answers 11, a try and an app aren't started, with a sentence, and the desktop starts
  a program without a family, which goes on as before 88.
- **Marks:** 0 none, 1 service (the watcher's group), 2 family (88), 3 try (73), 4 app (51). Set only by the kernel's own code for these, each with its own check of who may; no op of `GROUP` does. **What a process counts as is asked of the nearest group round it that has a mark of that kind,** so a service that begins a group stays a service, and a game that does stays in front.
- **On a group with a mark ops 2 and 5 answer 1,** whoever asks. Its limits and its rest go through 73, 79, 88 and 51, each with its own check. Otherwise any program in the Terminal in which a try was started could let it go on or give it more memory: it is further out.
- **It goes** when no process is in it, none of its groups is left, and nobody holds a file for it. Its slot is free when no page is charged to it any more. Until then the pages count for the group above.

### `GROUP(op, a, b, c)` (`0xA025`)

| op | Does | Who |
|---|---|---|
| 0 | The caller's process begins a group inside its own and is in it from now on. `b`: 0, or its first limits, laid out as for op 2: from then on it can't change them. Until stage 3 only 0, else 22. Answers the number. Its children so far stay where they were, and so do the pages it has. With other threads in the process: 22. No memory: 12 | Anyone |
| 1 | Of process `a` (0: the caller), its group's number | Whoever is in that group or further out. Else 3 |
| 2 | Limits of group `a`: `b` leads to `{ memory u64 (bytes), programs u32, zero u32 }`, `u64::MAX` and `u32::MAX` for none. Lower than what is in use now is allowed: nobody is closed for that alone, but nothing new is given | Further out |
| 3 | What group `a` has: `b` leads to room for `{ programs u32, groups u32, memory u64, most memory u64, processor time u64, limits as above, held u32, mark u32, closed u64 }`, `closed` being how many programs lack of memory there has ended, times in nanoseconds; `c` its size, else 22. Until stage 3 memory is 0. Programs and groups inside count | In it or further out |
| 4 | Signal `b` to every process in group `a` and in those inside it. 0 only asks. Answers how many; none: 3 | Further out |
| 5 | Holds (`b` 1) or lets go (0) | Further out |
| 6 | A file that can be read when nobody living is in `a` **or in a group inside it** any more. `poll` and `epoll` work; `read` then gives eight bytes, the number of programs that were closed for lack of memory there; before that it waits, or answers 11 | Further out |

"Further out" is: the caller's group is a group that `a` lies in, and isn't `a` itself. From 50 on, ops 2, 4 and 5 ask besides what `kill` asks: being further out gives nobody power over another person's programs. A number that isn't there, or that the caller mustn't know of, is 3 in both cases. `/proc/<n>/group` follows op 1's rule. Other ops, and bits that aren't named: 22.

- **Op 4 reaches all of them in one go.** The list is collected first and signals are sent then, as `AGENTS.md` wants. A child that is being made can't slip through, because nobody else runs meanwhile: `new_proc` copies the group before the child has had a turn. With several processors (41) both take the kernel's lock.
- **A process that has ended and hasn't been asked about** isn't living: it counts for `programs` as long as it has a number, and not for op 4 and 6. Its processor time is added to the group's when it goes, or the sum would fall.
- **`programs` counts threads,** as `may_add` does today: each has 40 KB of the kernel's memory for its stack. 73's "256 programs" and `bunch --programs` mean that number.

### Held

`run_all` passes over a thread whose group, or one that lies round it, is held. `stopped` isn't touched: 18 doesn't let anybody go on, a parent isn't told, and `/proc` shows `T`. **Signal 9 still ends it:** `run_all` doesn't pass over a held thread that is `dying()`. `send` only puts the 9 into the queue; the thread needs its turn to end. Timers run on and ring afterwards. New processes in a held group are held at once.
What the kernel does for it goes on: sockets fill up, and others wait for it. **A held program can hold a file lock or the X server's attention,** so only what 78 and 79 name is ever held, never a service that others need. 73, 78 and 79 use the function behind op 5 from their own calls, with their own check of who may, since `/axiom/try` in another terminal isn't further out. 78's holding goes by its own list, group 1 included.

### Memory

- `OWNER[page]` is the slot of the group that asked, 0 for the kernel. The group and every one round it are charged: one number each, at most 8. `free_frame` takes it off again when the last user is gone. A copy after `fork` is charged to whoever wrote.
- **Charged:** a program's own pages, in `Space::fault` and where it copies a page (they come from `alloc_frame` and `copy_frame`, **not** from `alloc_user`); its first table in `Space::new` and the tables below it, which with pages far apart are as much as the pages; and shared pages (`Data::Shared` in `fs.rs`: memory files, shared `mmap`), to whoever makes one first. **`mmap` with the shared flag makes the whole file into pages at once** (`share` in `fs.rs`), so it asks the group for all of them first and answers 12. A file without a name (319) is charged to the group that made the file, whoever fills its pages: otherwise somebody could hand a service a large empty one, and it would be closed for it. The group is handed in: `task::spawn` runs
  where there is no current task.
- **Not charged:** pages of start-up files (the cache's), and what a program writes into other files, pipes and sockets. The kernel holds those on its heap, so a group can still fill memory with files in `/tmp`; the limits of 20 and 24 are for that. When 40 keeps files in pages, they are charged too.
- **At the limit** one program of the group is closed: the one with the most pages that **nobody else has**, counted when it is needed by going through each one's tables; of two alike, the younger. **A shared page has no count of its users** (`NOT_OURS`, `USERS` stays 0): it counts for a program when it is charged to this group and no other program has that file open or mapped. After `fork` a child that shares everything has none, and closing it would help nobody. `<name> was closed because <what> was using more than the <n> MB it may have.` `<what>` is
  the app's name for a group with mark 4, else `everything it was started with`: the kernel knows no service's name. The watcher asks op 3 for `closed` each time one of its waits ends, and once a minute while a service with `memory` runs, and writes the line with the service's name and its `memory` into that service's log.
- **Until it has ended nobody else is chosen,** and whoever else in the group asks waits: it gives its memory back only in its own next turn. If the group is still at its limit afterwards, the next one goes. **Nobody is closed for nothing:** when nobody in the group has 1 MB of its own, or when the last end gave back less than half of what was counted for it, no more are closed until the group has been under nine tenths of its limit, and the one that asks is refused.
- **The choice is made after every borrow has ended.** `fault` only says that the limit was reached. `check` and `fork` hold the caller's own space with `borrow_mut` there, and going through everybody's tables would borrow it again and stop the kernel.

  | Who asks | Chosen is another | Chosen is itself, or refused |
  |---|---|---|
  | A page fault (`arch.rs`) | Waits through `rest`, so that a stop works there, then goes back to the program, whose instruction faults again. The address is read from CR2 once, before the wait (98 has the same) | It ends, as `no_memory` does now |
  | A signal's place on the stack (`leave` in `sys.rs`) | Waits and is tried again. Its 12 closes the program today, so a neighbour of the chosen one would go too | It ends |
  | A system call (`check` in `mem.rs`) | The call answers 12 | 12 |
  | `fork`, for its tables; `exec` while the old program is still there | 12 | 12 |
  | `exec`, when the old program is gone already | The new program ends | The same |
  | `write` to a memory file | A short count, or 28 | The same |
  | `task::spawn` | Its sentence of today | The same |

- 48, stage 2 has the same rule for the whole computer and uses this function.
- Other `mmap`s don't ask the group: much is only reserved. `fork` asks for programs, and answers 11.

### Who uses it

- **Services:** the kernel makes the watcher's group in `task::spawn` for it. Between `fork` and `execve` the child calls op 0 with the limits in `b`, laid out before the `fork`: so the program never runs without them, and nothing there asks for memory. **The child writes op 0's answer into the pipe before `execve`,** which then carries two kinds of word, this number and an error. Asking with op 1 afterwards would be too late: the service may have begun a group of its own by then, and `stop` would miss the outer one. `memory` in a service's file **now holds for all its programs together,**
  which 63 says it can't yet; the child's `setrlimit` stays, because 63's message for error 12 rests on it. Stopping: 15 and then 18 to the group, 10 seconds, 9 to the group.
  `Proc::service`, which others ask, becomes "a group with mark 1 lies round it", also through a try or a family inside a service. `main.rs` keeps the number of the watcher's group beside `watcher`: it needs it just after the watcher has ended.
  The sentence `Each of its programs may use {} of memory` in `services check` becomes `It and all it starts may use {} of memory together`; a test has the old one.
- **88:** a family is a group with mark 2. `task::spawn` for the desktop makes one. `PLAY` op 5 makes one for `/axiom/games` alone, as 90 says. `front_family()` gives the group. If 88 is built first, its field `family` goes when this comes.
- **73, 78, 79:** a try is a group with mark 3; "stands still" is the kernel's function behind op 5, called from their own calls. Op 5 itself answers 1 there.
- **`bunch`,** for people and scripts: `bunch --memory 500MB --programs 50 -- make` runs a program in a group, learns the number as the watcher does, passes its exit code on, and ends what is left of it when the program ends, saying so: `2 programs it had started were still running and were ended.` `bunch list` shows those inside one's own.

## Stages

1. **The tree, ops 0, 1, 3, 4 and 6,** `/proc/<n>/group`, `bunch` without limits.
2. **Services go by it.** 63's gap closes; the two places in 63 and the one in `docs/STATUS.md` that name it change.
3. **Memory and number of programs.** Ops 2, `OWNER`, whom to close.
4. **Holding** (op 5), and the marks for 88, 73 and 51 as those are built.

## Done when

- A service that starts a child with `setsid` and `fork` twice, and ends, leaves nothing behind after `services stop`.
- `bunch --memory 200MB` with a program of 20 MB that starts four children of 50 MB each closes exactly one of them, says why, and the desktop beside it doesn't notice.
- A shell with 100 children made by `fork` that write nothing counts as one and less than 100 KB for each child, which are its tables.

## Tests

- `tests/groups.rs`: the sums over 100,000 random orders of beginning, copying, charging, freeing and ending; at the end every count is 0.
- `nobody_leaves_a_group`: new program `leaves` in `system/userland/src/bin/`: `setsid`, `setpgid`, a parent that ends, `clone` with every flag AXIOM knows, `vfork`, `execve`; it asks for its group after each.
- `a_group_ends_as_one`: a program that forks as fast as it can while op 4 with 9 comes. Op 6's file is readable after that, and `ps` shows none.
- `a_group_stays_in_its_memory`: shared pages, copies after `fork`, a memory file (319) that goes on being used outside after the group has ended.
- `the_right_one_is_closed`: 50 children that share 100 MB with their parent, and one that has 60 MB of its own: that one goes. Then one with 150 MB of shared memory of its own beside three with 10 MB: that one goes. One that only looks into a shared file others have: never. A memory file that somebody outside keeps: at most one is closed, and after that only refused. A neighbour that gets a signal meanwhile lives.
- `held_is_not_stopped`: 18, 9, a timer, a new process, a socket of a held program.
- `one_service_takes_not_all_memory`, from 63, with children. A service that forks and begins a group of its own at once: `stop` reaches both, and nothing is started twice. 256 services.
- `attack`: every op with every wrong number, addresses that lie, 601 groups of programs, 65 in one, 9 deep, op 5 on one's own, op 2 from inside, ops 2, 4 and 5 on the watcher's; one program that begins groups until it is refused, and one that keeps their slots with a kept page each, while a service, a try and a program of the desktop start; a program in the same Terminal with ops 2 and 5 on a try; a large empty memory file handed to a service; a process that ends between op 1 and op 4.

## Open questions

- Show `/sys/fs/cgroup`, read-only, so that programs that size themselves by it (Java, Node, Go) see the limit? Default: no, until one is seen to take too much. Then `memory.max` and `memory.current` and nothing else.
- May a group be left when it is empty but for the caller? Default: no. "Never" is easier to check than "seldom".
- Charge files in `/tmp` to a group before 40? Default: no; they are on the kernel's heap, which has no owners.

## Documents to write from

- Linux's `Documentation/admin-guide/cgroup-v2.rst`: the sections on memory, `pids`, `cgroup.kill` and `cgroup.freeze`, for what goes wrong there. No code of Linux.
- [63, services](63-services.md), "Stopping"; [88, controllers](88-controllers.md), "The family"; [24, stopping programs](24-job-control.md), limits.
