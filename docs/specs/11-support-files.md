# 11. Support files on the disk, and a shared folder with this computer

**Status:** Not built.
**Needs first:** nothing for part A. 01 (devices) for part B.

## Why

Two gaps, both about getting things into AXIOM.

**A program's other files do not come along.** `image::add_libraries` (`src/image.rs`) reads
each program's list of needed shared libraries and copies those. It copies nothing else.
`docs/STATUS.md`: "Did not run: python3. The disk gets a program's shared libraries but not
its other support files, such as Python's standard library."

**Nothing can be added while AXIOM runs.** The message in `exec::identify` says "Put the
program in the programs folder before building AXIOM". There is no shared folder and no
network. Trying one more program means closing AXIOM and starting again.

## In scope

- **Part A:** a list of extra files and folders to copy from this computer when the disk is
  built, plus the links some of them need.
- **Part B:** a folder on this computer, `share/`, that appears inside AXIOM as `/share`
  and stays in step both ways while AXIOM runs.

## Out of scope

- Working out by itself what a program needs beyond libraries. The list is written by a
  person, with ready-made entries for a few common programs.
- A live mount, where every read goes to this computer. See Design.
- Installing packages. Spec 19.

## Design

### Part A

**A text file, `programs/support.txt`, read by `make_disk`.** One line per thing to copy.
It is explicit, lives beside the programs it serves, and needs no change to the kernel.

Turned down: copying everything a program's package owns (asking this computer's package
manager). It ties the build to one kind of Linux and copies far too much.

### Part B

**Keep `/share` as ordinary in-memory files and keep them in step with this computer's
folder over the 9P protocol.** Every file in `fs.rs` is a node in memory with its bytes
beside it; `fs::Node` has no notion of a file whose bytes live elsewhere. So the kernel does
not mount the folder. Every two seconds it lists the folder on this computer, pulls in what
is new or changed there, and pushes out what is new or changed in `/share`. A person drops a
program into `share/` and it appears in AXIOM's Files window a moment later.

Turned down: a live mount. It needs `fs.rs` rebuilt around files that can wait on a device.
That is the same rebuild spec 05 stage 4 points to; do them together, later.

## Where it goes

Part A:

| File | Change |
|---|---|
| `src/image.rs` | `pub fn add_support(files: &mut Files, list: &Path) -> io::Result<String>` returning the extra links text |
| `src/lib.rs` | `make_disk` calls it before `add_libraries` (so libraries of copied programs are found too) and stores the links as `/axiom/links.more` |
| `system/kernel/src/fs.rs` | `fs::init` reads `/axiom/links.more` after `/axiom/links`, the same way |
| `programs/support.txt` | **new**, with commented-out examples |

Part B:

| File | Change |
|---|---|
| `system/kernel/src/p9.rs` | **new**. The 9P messages over a virtio queue |
| `system/kernel/src/share.rs` | **new**. The two-way step |
| `system/kernel/src/dev.rs` | `share::init()`, `share::poll()`. Add `dev::poll()`, called in the main loop before `task::run_all()`, if it isn't there yet |
| `system/kernel/src/fs.rs` | `/share` in `fs::init` when the device is present |
| `src/lib.rs` | `-virtfs local,path=<repo>/share,mount_tag=share,security_model=none` when `share/` exists |
| `.gitignore` | `/share/*` except a `README` |

## Contracts

### `programs/support.txt`

```
# comment
/usr/lib/python3.12                      # a folder: copied whole, to the same path
/usr/bin/python3                         # a file
/usr/share/zoneinfo -> /usr/share/zoneinfo   # explicit destination
link /usr/bin/python -> python3          # a link to create inside AXIOM
```

- A path that does not exist on this computer is skipped with a line on the build's error
  output: `support.txt: /usr/lib/python3.12 isn't on this computer, skipped`.
- Links found inside a copied folder are not followed; each becomes a `link` entry when its
  target is inside the copied tree, and is skipped otherwise.
- `image::build` stops when two paths differ only in capital letters, on purpose. For
  support files, keep the first and report the second instead of stopping:
  `support.txt: skipped <path>, same name as <other> apart from capitals`.
- Skip `__pycache__` folders and files ending `.pyc`, `.a` and `.h`.
- Total size above 512 MB stops the build with
  `support.txt asks for <N> MB; AXIOM's memory is 1024 MB and the whole disk is read into it`.
  (The loader reads every file into memory, `read_dir` in `system/loader/src/main.rs`.)

`/axiom/links.more` has the format of `/axiom/links`: one link per line, `where what`.

### The shared folder

The device is virtio kind 9. Its configuration block is `{ tag_len u16, tag [u8] }`; the tag
must be `share`. One queue. A request is the message as a device-readable part and a
device-writable part for the reply.

A 9P message is `size u32, kind u8, tag u16`, then fields. Text is `len u16` then bytes.
Use protocol version `9P2000.L` and a message size of 8192.

| Kind | Message | Used for |
|---|---|---|
| 100 | version | once, at start |
| 104 | attach | once; gives the folder a handle |
| 110 | walk | a handle for a path, one name at a time |
| 12 | open | |
| 14 | create | new file |
| 40 | read folder | list names |
| 24 | get attributes | size, modified time, kind |
| 116, 118 | read, write | file bytes, at most 8192 less the header each |
| 72 | make folder | |
| 76 | remove | |
| 120 | let go of a handle | after every use |
| 7 | error reply | carries a Linux error number |

Check each layout against the 9P2000.L description before coding.

**The step**, every 2 seconds from `share::poll()`, one small piece per call so the desktop
never stops for long:

1. List the folder on this computer, to a depth of 8 folders and 10000 names.
2. For each file there whose size or modified time differs from what was last seen: read it
   and put it at `/share/<path>` (`Data::Own`). Remember its size and time.
3. For each node under `/share` whose version (spec 05's `Node::ver`; add it here if spec 05
   is not built) differs from what was last pushed: write it out. Remember.
4. Names gone from one side since last time are removed from the other.
5. When both sides changed the same file since the last step, this computer's copy wins and
   AXIOM's is kept beside it as `<name>.axiom-copy`.

Limits, because the other side is not trusted to be sensible: a single file above
`mem::usage().0 / 3` is skipped and logged; names containing `/`, a zero byte, or equal to
`.` or `..` are skipped; every length in a reply is checked against the reply's size.

A program placed in `/share` this way may need libraries that are not on the disk. The
existing message in `exec::identify` covers that; change its second sentence to
`Put the program in the programs folder before building AXIOM, or put the library in the
share folder as well.` and add `/share` to the places the loader looks by adding
`LD_LIBRARY_PATH=/share/lib` to the environment in `task::spawn`.

## Stages

1. **Part A.** `support.txt`, the extra links. python3 runs `print("hi")`.
2. **Part B, inwards.** 9P, listing, pulling files in.
3. **Part B, outwards and removals.**

## Done when

- With the python lines in `support.txt`, `python3 -c 'import json, re; print(json.dumps([1]))'`
  prints `[1]` inside AXIOM. Record python3 as run in `docs/STATUS.md`.
- With AXIOM running, a file copied into `share/` on this computer can be listed and read
  inside within five seconds, and a file written to `/share` inside appears on this computer.
- A folder of 2000 small files in `share/` does not stall the pointer on the desktop.

## Tests

- `everyday_linux_programs_agree_with_this_computer`: when `/usr/bin/python3` exists, build
  the disk with a temporary `support.txt` naming python's library folder (ask this
  computer's python for it: `python3 -c 'import sysconfig; print(sysconfig.get_path("stdlib"))'`)
  and compare a short script's output. Print `SKIPPED: python3` otherwise.
- New test `a_folder_is_shared_with_this_computer`: a temporary folder as the share; script
  `cat /share/in.txt; echo out > /share/out.txt; sleep 5`; assert the text was read and
  `out.txt` exists on this computer afterwards. Skip with a printed line when
  `qemu-system-x86_64 -device help` lacks `virtio-9p-pci`.
- A host-side unit test for `add_support`: capital-letter clash, missing path, link inside
  and outside the tree.
- No `attack` step: no new system call.

## Open questions

- **Does every QEMU build have `-virtfs`?** No. Default: when it is missing, `cargo run`
  starts without `/share` and says so once.
- **Should the copy step run in script mode?** Default: only when a share folder was given.
- **Python's library folder name changes with the version.** Default: `support.txt` examples
  are commented out; the test computes the path.

## Documents to write from

- The 9P2000.L protocol description (the Plan 9 manual section 5 pages plus the ".L"
  additions document).
- virtio 1.2, section 5 entry for the 9P transport.
