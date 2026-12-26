# AXIOM build 0001

- Made: 2026-12-26 17:10 UTC
- Commit: 92c50632eb244c459862b1d7473cb16cb3f9879e
- Commit date: 2026-12-26 17:10 UTC
- Branch: dev
- Latest change: feat: save every build as an ISO file that starts, with what changed
- Built with: rustc 1.98.1 (48a229cea 2026-09-01)
- Checked with: QEMU emulator version 8.2.2 (Debian 1:8.2.2+ds-0ubuntu1.20)
- BusyBox: 1:1.36.1-6ubuntu3.1

## The latest change

    feat: save every build as an ISO file that starts, with what changed
    
    save-build.sh builds the last commit in its own copy, starts AXIOM from the disc to check it, and keeps it in builds/ with its details. The newest is the recommended one. Built programs no longer contain the builder's folder names.
    
## Every change so far

This is the first saved build.

    92c5063 2026-12-26 feat: save every build as an ISO file that starts, with what changed
    1d3b390 2026-12-26 feat(kernel): passing open files through sockets, and four fixes
    aa47136 2026-12-26 feat(kernel): shared memory, and a limit on sockets nobody accepted
    5f1ea2a 2026-12-26 docs(specs 22, 31, 32, 34): correct error numbers, path arguments and the registry file
    be895aa 2026-12-26 docs: specs 22 to 36, for what seems to work and doesn't
    d71caa2 2026-12-26 feat(kernel): named pipes, checked against Linux
    3afda88 2026-12-26 feat(kernel): local sockets, checked against Linux
    b339182 2026-12-26 docs(spec 03): correct connect, shared pages, named pipes and passing files
    9b17f8e 2026-12-26 fix(kernel): a closed file no longer hides events from an epoll around its epoll
    59928aa 2026-12-26 docs: waiting for many things is built
    cd8fd47 2026-12-26 feat(kernel): sleeping threads get no turn; run gh as an outside program
    d8b5e16 2026-12-26 feat(kernel): epoll, timerfd and signalfd, checked against Linux
    baf766f 2026-12-26 feat(kernel): alarm, setitimer and getitimer
    bc5e5e9 2026-12-26 docs(spec 02): correct edges, nesting and which waits may be skipped
    7bc0a0f 2026-12-26 fix(save): warn again when the save disk fills up again
    c7e39d2 2026-12-26 docs: files survive power-off
    59bd6e2 2026-12-26 test(save): cut the power after every write
    918ebb8 2026-12-26 fix(save): report a full host disk, and make save files where links don't exist
    408255b 2026-12-26 feat(save): keep files between starts on a save disk
    91c2ea3 2026-12-26 feat(save): the save disk's format, tested against damage and cuts
    ae8ef03 2026-12-26 docs(specs): make the save format safe against cuts, foreign disks and leftovers
    26f1d43 2026-12-26 docs: match the device contracts to the code
    8ac8f3c 2026-12-26 docs: devices and the disk driver are built
    212d5f4 2026-12-26 feat(kernel): read, write and flush virtio disks
    2eb341a 2026-12-26 feat(kernel): list the devices on the PCI bus
    68149ef 2026-12-26 docs(specs): correct the device spec against the kernel and QEMU
    75a1480 2026-12-26 fix(kernel): limit the names kept with refused calls; docs: mark spec 21 built
    b65eb93 2026-12-26 ci: run the tests on GitHub for dev, testing and pull requests
    64cfcef 2026-12-26 feat(kernel,workshop): name the functions in a kernel crash; add --where
    a4caf34 2026-12-26 feat(kernel,test): report the system calls and functions programs miss
    5981174 2026-12-26 test: run outside programs from .expect files; start with bc, jq and ripgrep
    941bcb1 2026-12-26 fix(workshop): keep other files of this computer off AXIOM's disk
    d740000 2026-12-26 feat(workshop): add --log, --script and --add; share the test helpers
    1d699cd 2026-12-26 docs(specs): correct spec 21 against the code before building it
    d460603 2026-12-26 fix(kernel): stop fcntl panicking on file numbers above 32 bits
    56834f7 2026-12-26 docs: add roadmap and 21 build specs for the parts AXIOM lacks
    7710354 2026-12-26 chore: restore Apache-2.0 LICENSE and drop the stale note about it
    6a472b5 2026-12-26 docs: add agent instructions and architecture, build, extension and status guides
    fe90fb4 2026-12-26 added Rust code for first time and changed instruction docs for LLM
    21f1d38 2026-11-12 docs(specs): add stage 2 and 3 specifications, propose DEC-055
    352386e 2026-11-12 docs(conventions): adopt writing rules, propose DEC-051 to DEC-054
    f6d9674 2026-11-12 Add specification layer so agents can build from the decision records
    52f2aff 2026-11-10 added default apps to docs
    4ce945b 2026-11-09 Update README
    a76641a 2026-11-09 Update to reflect the 40 GiB requirements
    6320f56 2026-11-09 Update pipline for LLM coding agent 6
    e3e8d74 2026-11-09 Update pipline for LLM coding agent 5
    c76cf0a 2026-11-07 Update pipline for LLM coding agent 4
    d1666a4 2026-11-07 Update pipline for LLM coding agent 3
    a58029f 2026-11-05 Update pipline for LLM coding agent
    492dff8 2026-11-03 Update pipline for LLM coding agent
    5ce7902 2026-11-03 Update pipline for LLM coding agent
    48e0be2 2026-11-03 changed name to AXIOM OS
    4f6d96f 2026-11-03 changed name to AXIOM OS
    b5288d2 2026-11-03 added vision.md and updated files to include rules
    296e746 2026-11-03 added open questions
    775930a 2026-11-03 first commit

## The file

- Name: axiom-0001-2026-12-26-92c5063.iso
- Size: 34390016 bytes
- SHA-256: 02bc7c99d95c53c7bea6aab1857aac1c17778ac6de16d29570b53243e773546f

AXIOM started from this disc and ran a Linux, a Windows and a DOS program before the build was saved.
