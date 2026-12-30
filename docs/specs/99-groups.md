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
| `system/kernel/src/mem.rs` | `OWNER`, one `u16` for each page; `alloc_user` and `free_frame` count |
| `system/kernel/src/sys.rs` | `0xA025` `GROUP` |
| `system/kernel/src/fs.rs` | `/proc/<n>/group` |
| `system/kernel/src/main.rs` | `marked` asks for the watcher's group |
| `system/userland/src/lib.rs` | `GROUP` and its helpers |
| `system/userland/src/bin/services/main.rs` | Each service gets a group; stopping goes by it |
| `system/userland/src/bin/bunch.rs` | **new**. `/axiom/bunch`: the command |
| `tests/groups.rs` | **new**. The sums, without QEMU |

## Contracts

### A group

`Group { number: u32, up: Option<Rc<Group>>, slot: u16, mark: Cell<Mark>, most: Cell<Limits>, now: Cell<Counts>, held: Cell<bool>, waits: .. }`. `Proc::group: RefCell<Rc<Group>>`.

- Numbers count from 1 and are never used twice. 1 is the group of all that has no other: what the desktop starts and what a script does. It has no limits and can't be stopped or held.
- At most 8 deep and 1,000 in all; 256 inside any one of them, counting all depths. Past that `GROUP` op 0 answers 11.
- **Marks,** set by the kernel or by the one who may: 0 none, 1 service (the watcher's group and all inside it), 2 front (88's family), 3 try (73), 4 app (51). They say what a group is for; every rule about it is in the spec named.
- **It goes** when no process is in it, none of its groups is left, and nobody holds a file for it. Its slot is free when no page is charged to it any more. Until then the pages count for the group above.

### `GROUP(op, a, b, c)` (`0xA025`)

| op | Does | Who |
|---|---|---|
| 0 | The caller's process begins a group inside its own and is in it from now on. Answers the number. Its children so far stay where they were. With other threads in the process: 22 | Anyone |
| 1 | Of process `a` (0: the caller), its group's number | Whoever is in that group or further out. Else 3 |
| 2 | Limits of group `a`: `b` leads to `{ memory u64, programs u32, zero u32 }`, `u64::MAX` and `u32::MAX` for none. Lower than what is in use now is allowed: nobody is closed for that alone, but nothing new is given | Further out |
| 3 | What group `a` has: `b` leads to room for `{ programs u32, groups u32, memory u64, most memory u64, processor time u64, limits as above, held u32, mark u32 }`, `c` its size. Programs and groups inside count | In it or further out |
| 4 | Signal `b` to every process in group `a` and in those inside it. 0 only asks. Answers how many; none: 3 | Further out |
| 5 | Holds (`b` 1) or lets go (0) | Further out |
| 6 | A file that can be read when nobody living is in `a` any more. `poll` and `epoll` work; `read` gives eight bytes, the number of programs that were closed for lack of memory there | Further out |

"Further out" is: the caller's group is a group that `a` lies in, and isn't `a` itself. A number that isn't there, or that the caller mustn't know of, is 3 in both cases, so nobody learns by asking. Other ops, and bits that aren't named: 22.

- **Op 4 reaches all of them in one go.** The list is collected first and signals are sent then, as `AGENTS.md` wants. A child that is being made can't slip through, because nobody else runs meanwhile: `new_proc` copies the group before the child has had a turn. With several processors (41) both take the kernel's lock.
- **A process that has ended and hasn't been asked about** isn't living: it counts for `programs` as long as it has a number, and not for op 4 and 6.

### Held

`run_all` passes over a thread whose group, or one that lies round it, is held. `stopped` isn't touched: 18 doesn't let anybody go on, a parent isn't told, and `/proc` shows `T`. Signal 9 still ends it: `killed` goes first, as with a stopped one. Timers run on and ring afterwards. New processes in a held group are held at once.
What the kernel does for it goes on: sockets fill up, and others wait for it. **A held program can hold a file lock or the X server's attention,** so only what 78 and 79 name is ever held, never a service that others need.

### Memory

- `OWNER[page]` is the slot of the group that asked, 0 for the kernel. `alloc_user` charges the caller's group and every one round it: one number each, at most 8. `free_frame` takes it off again when the last user is gone. A copy after `fork` is charged to whoever wrote.
- Charged is what goes through `alloc_user`: a program's own pages. Not: pages of start-up files (the cache's), what a program writes into files, pipes and sockets. **The kernel holds those on its heap,** so a group can still fill memory with files in `/tmp`; the limits of 20 and 24 are for that. When 40 keeps files in pages, they are charged too.
- **Over the limit:** `alloc_user` says no and notes for whom. In a page fault, and where `task::no_memory` is called today, the program **that has the most pages charged in that group** is closed, not the one that happened to ask: `<name> was closed because <what> was using more than the <n> MB it may have.` `<what>` is
  the service's name, the app's, or `everything it was started with`. If it is another than the caller, the caller tries again. 48, stage 2 has the same rule for the whole computer and uses this function.
- `mmap` doesn't ask the group: much is only reserved. `fork` asks for programs, and answers 11.

### Who uses it

- **Services:** the watcher is in a group of its own with mark 1, made by the kernel in `task::spawn` for it. Between `fork` and `execve` the child calls op 0, which asks for no memory of its own. The watcher then sets the limits: `memory` in a service's file **now holds for all its programs together,** which 63 says it can't yet. Stopping: 15 to the group, 10 seconds, 9 to the group.
  `Proc::service`, which others ask, becomes "is in a group with mark 1".
- **88:** a family is a group with mark 2. `task::spawn` for the desktop makes one, and `PLAY` op 5 is op 0 with that mark. `front_family()` gives the group. If 88 is built first, its field `family` goes when this comes.
- **73, 78, 79:** a try is a group with mark 3; "stands still" is op 5.
- **`bunch`,** for people and scripts: `bunch --memory 500MB --programs 50 -- make` runs a program in a group, passes its exit code on, and ends what is left of it when the program ends, saying so: `2 programs it had started were still running and were ended.` `bunch list` shows those inside one's own.

## Stages

1. **The tree, ops 0, 1, 3, 4 and 6,** `/proc/<n>/group`, `bunch` without limits.
2. **Services go by it.** 63's gap closes, and `check` stops warning about `setsid`.
3. **Memory and number of programs.** Ops 2, `OWNER`, whom to close.
4. **Holding** (op 5), and the marks for 88, 73 and 51 as those are built.

## Done when

- A service that starts a child with `setsid` and `fork` twice, and ends, leaves nothing behind after `services stop`.
- `bunch --memory 200MB` with a program that starts ten children of 50 MB each closes one of them, says why, and the desktop beside it doesn't notice.
- A shell with 100 children made by `fork` that write nothing counts as little more than one.

## Tests

- `tests/groups.rs`: the sums over 100,000 random orders of beginning, copying, charging, freeing and ending; at the end every count is 0.
- `nobody_leaves_a_group`: new program `leaves` in `system/userland/src/bin/`: `setsid`, `setpgid`, a parent that ends, `clone` with every flag AXIOM knows, `vfork`, `execve`; it asks for its group after each.
- `a_group_ends_as_one`: a program that forks as fast as it can while op 4 with 9 comes. Op 6's file is readable after that, and `ps` shows none.
- `a_group_stays_in_its_memory`: shared pages, copies after `fork`, a memory file (319) that goes on being used outside after the group has ended.
- `held_is_not_stopped`: 18, 9, a timer, a new process, a socket of a held program.
- `one_service_takes_not_all_memory`, from 63, with children.
- `attack`: every op with every wrong number, addresses that lie, 1,001 groups, 9 deep, op 5 on one's own, op 2 from inside; a process that ends between op 1 and op 4.

## Open questions

- Show `/sys/fs/cgroup`, read-only, so that programs that size themselves by it (Java, Node, Go) see the limit? Default: no, until one is seen to take too much. Then `memory.max` and `memory.current` and nothing else.
- May a group be left when it is empty but for the caller? Default: no. "Never" is easier to check than "seldom".
- Charge files in `/tmp` to a group before 40? Default: no; they are on the kernel's heap, which has no owners.

## Documents to write from

- Linux's `Documentation/admin-guide/cgroup-v2.rst`: the sections on memory, `pids`, `cgroup.kill` and `cgroup.freeze`, for what goes wrong there. No code of Linux.
- [63, services](63-services.md), "Stopping"; [88, controllers](88-controllers.md), "The family"; [24, stopping programs](24-job-control.md), limits.
