# Status

Last checked 2027-01-01. Update this file when something new runs or stops running. Every
"ran" line names a program that actually ran inside AXIOM.

## Verified on 2027-01-02

The tests on 2027-01-02, with stage 1 of 08, once plain and once with `AXIOM_READ_ALL=1`: 775 passed, 32 ignored each time, seven of them the days in Brave (`day_...`), by hand. `tests/axiom.rs` ran by itself for that, because in six whole runs of `cargo test` before, one to three of its tests failed (Known gaps). Later the same day a whole run by itself, by `save-build.sh` with `AXIOM_NO_SKIP=1`, passed: 775, for build 0002. Before that stage 769 passed, and with `AXIOM_NO_SKIP=1` earlier: 762 passed, 23 ignored (sixteen run inside AXIOM: `slow_rounds`, `the_sound_device`, `attack`, `attack_memory`, `attack_rooms`, `eats`, `tables`, `many_listings`, `ask`, `traced`, `holds_on`, `falls`, `waiting`, `large`, `registers` and `halves`; the other seven are run by
hand, among them `the_launcher_installs` and `the_real_brave`), on a host with KVM. That is without Brave on the disk; with it 755 passed the same day, before `get-brave` was there, and `tests/axiom.rs` passed with `AXIOM_READ_ALL=1` too. GitHub's runner passed all tests of `81c58a3`, with stage 8 of 46, on 2027-01-01. GitHub's runner passed all tests of `4472d05` on 2026-12-29. So it did of `c2bd8bc`, with font files, of `0a02708`, with packages, of `0290ba6`, with `prctl`, of `93fc600`, with the kit for apps, of `d827e24`, with the launcher's window, and of `78107d9`, with Brave, on 2026-12-30. Of `eea0ef7`, with 101's stage 2, two failed there: `prctl_tells_the_truth` and `keys_and_clicks_keep_their_order`. Both were faults of the tests on a slow computer and are mended (`4cf8060`), and all tests of `9bfff6f`, with the launcher's app, passed there. Of `90217ad`, with LibreOffice, `keys_and_clicks_keep_their_order` failed there again: it sent its keys and clicks more slowly than AXIOM was kept busy. The busy program now measures itself, and that passed there with `80214c8`. In that run `a_jpeg_of_thousands_of_rounds_ends` took 4.3 seconds where 4 were allowed and about 2 are usual there; it now compares with a picture in few rounds, and all tests of `96614c8` passed there. Of `e158e9d`, with Brave's recipe, `an_older_gtk_program_shares_it_too` failed there: it pressed Enter before the program had what it was pasting. It now waits until that is seen; before, 35 of 96 runs on a busy computer failed here, and since then none of 96. GitHub has no LibreOffice, so its two tests check nothing there. The outside-program tests for `windows`,
`dos`, `cxx`, `wasm` and `packages` pass without checking anything until someone adds programs.

## What has run

- On every test run: **AXIOM offers to install Brave** at its first start (`get-brave`, 46), with a small made-up package from a server on this computer: installing and opening it, `Not now`, `Cancel`, a wrong sum, a wrong signature, a cut connection, turning off in the middle, an update, too little room or memory, and no save disk. Nothing is left behind by any that fails.
  By hand on 2027-01-01, with KVM, the real one from Brave's server, 1.101.68: installed 26 to 42 seconds after the desktop was there, from a disk, and from a disc of `save-build.sh` started with the commands in its README. `https://example.com`, GTK's box to save it, `You are adequately sandboxed.`, and there again after another start.
  **A day in it** (46, stage 9), by hand on 2027-01-01, with KVM, 2,560 MB and its sandbox on, each three times or more: ten pages from the Internet, a film of a minute with sound (on a fast core 3 to 113 of 1,800 pictures lost in 53 films, where 180 may be; on a slow core of the same processor 252 to 301, which is too many), a download of 50 MB, 30 tabs, printing into a PDF, and copying to Notes and back. Three faults were found and mended: after the ninth tab the keyboard went to nobody, the shadows of windows took half the time that a film has for a picture, and `/dev/dsp` told in jumps how far the sound had got, by which Brave shows a film.
  In the night to 2027-01-02 Brave ran for eight hours with ten tabs: nothing ended by itself, a click took as long at the end as at the start, and 45 of 48 films passed. The other three fell into times when other programs kept the computer busy. Too much memory went, so the eight hours don't count as passed (Known gaps). On a real PC none of this was tried.

**Linux, 64-bit, terminal**

- Ran: bash, perl, bc, jq, ripgrep, coreutils `timeout`, BusyBox (sh, seq, sort, gzip, md5sum,
  sha256sum, awk), and GitHub's `gh --version` (Go).
- bash, perl, BusyBox, bc, jq, ripgrep, `timeout` and `gh` are compared with this computer's output on every test
  run.
- On every test run: `git`: `init`, `add`, two commits, `log`, `status`, going back to an old commit, `gc` and `fsck`, with the same
  output as here.
- Ran once by hand: `rclone cat`, `rcat`, `copy` and `check` (Go), and `node -e` with a timer and starting other programs
  (`execFileSync` and `spawn`).
- python3 doesn't run by itself: the disk gets a program's shared libraries but not its other support
  files, such as Python's standard library. With those beside it (`PYTHONHOME`) it ran once by hand on 2026-12-28.

**One program as the terminal of another**

- Sound (10): `beep` plays the tones it is told, one after the other and two at once, found again in the file that QEMU 8.2.2 writes. A test program goes through everything `/dev/dsp` can do, with a card, without
  one, and with one that stops at once: a sound takes equally long each time. Beside twenty programs that never rest, and while 200 MB are saved or the disk is slow, the card had enough, except at times when
  this computer was busy itself. The longest time between two looks was 5 ms beside programs and 37 at a save; without refilling in between it was 144. It goes on after all of AXIOM stood still for a second and a half (QEMU stopped; no laptop was put to sleep). The window was not tried with sound.
- Sound of Linux programs that weren't written for AXIOM: `aplay` (also with a buffer of 23 ms, and two at once), `speaker-test` and `ffplay`, the last through SDL2 with ALSA and with `/dev/dsp`. The right tones, each as long as it is.
- Sound of Windows programs: a test program, `sounds.exe`, uses `Beep`, `MessageBeep`, `PlaySound` (files, memory, resources, damaged ones) and `waveOut` (told by a function, a window and an event; held, ended, repeated, louder on
  one side), also with only 46 ms in all, and from a function that takes its time. Of DOS programs: `tones.com` plays with the PC's speaker, waiting by the BIOS and by the clock at `40:6C`, which used to move only once a second. Both beside busy programs, and without a card.
- `/dev/ptmx` and `/dev/pts`: a test program, `terms`, prints the same on this computer and inside AXIOM: opening, reading, writing, closing, full queues, what is typed, epoll, size, signals and whose terminal it is.
- `script` (util-linux 2.39) runs a command in a terminal of its own on every test run and ends with its code. By hand on 2026-12-28: 200,000 lines through it, with the same sum as here.
- Ran once by hand on 2026-12-28: `tmux` 3.4 (a session that nobody looks at, typing into it, reading its screen, a second pane, one shown in a terminal, ending it), an interactive `bash` with a
  program in the background, and Python 3.12's `pty` module. `tmux` needs its description of the terminal: `TERMINFO` has to lead to a copy of `/usr/share/terminfo`. Python needs its library and `PYTHONHOME`.
- Not tried: `ssh`, `sshd`, `expect`, an editor's own terminal, and `tmux` in a window of the desktop.

**Stopping programs and going on (24, stages 1 and 2)**

- A test program, `jobs`, prints the same on this computer and inside AXIOM: stopping and going on, what the parent hears, `waitid`, the time and memory a child used, groups that nobody can bring back,
  Control+Z, reading, printing and changing a terminal from behind, and `setpgid`.
- What a program asks about itself (46, stage 1): a test program, `asks`, prints the same here and inside AXIOM: names of threads and programs, also in `/proc`, the signal when a parent or its thread ends, taking over the children of
  others, and what of it `fork`, threads and `exec` keep. 300 programs in a chain that take over each other's, and one that takes over and never asks. With 5 GB of memory, 3,800 programs that end at once kept everybody else from having a turn for 0.2 s, or 0.5 s when each also
  wanted signal 18 or most of them were stopped (measured by hand on 2026-12-30). Run once by hand on 2026-12-30: `capsh --print`, `setpriv` (`--dump`,
  `--no-new-privs`) and Perl's `$0`. `bwrap` stops at `/proc/sys/kernel/overflowuid`, which isn't there.
- Control+Z, `jobs`, `fg`, `bg` and Control+C in AXIOM's own shell, on the desktop too, on every test run.
- Ran once by hand on 2026-12-28, stopped and brought back: `bash` 5.2 and BusyBox `ash` with programs of their own in front and behind, BusyBox `vi`, `vim.tiny`, `less`, and `tmux` 3.4 with a shell in it.
  What bash and `ash` showed is what they show here, but for one line: bash's word that a job is still stopped, in the moment after it was told to end.

**Waiting for many things**

- Swapping two files, clearing pieces of a file, and listing a folder while deleting from it. A test program, `files`,
  prints the same on this computer and inside AXIOM. BusyBox `rm -r` removed a folder of 10,000 files in one go, and
  this computer's own `fallocate` program (util-linux) punched a hole and cleared a range with the same result as here.
- File times to the nanosecond, link counts, `access`, both kinds of file lock, `sendfile` and `copy_file_range`, compared
  the same way by `files`. After turning off, a time has whole seconds.
- Ran once by hand: two `sqlite3` programs writing to one database. The second is told "database is locked", as here, and
  the database is whole afterwards. The same with a write-ahead log (`journal_mode=wal`), in `/tmp` only.
- epoll, timerfd, signalfd, `alarm` and `setitimer`. A test program, `waits`, prints the same on this
  computer's Linux and inside AXIOM, with and without KVM.
- By outside programs: perl uses `alarm`, `timeout` a timer (222), `gh` and `node` use epoll, and `rclone` watches
  pipes edge-triggered. `script` uses `signalfd`; `timerfd` has only been used by `waits`.
- Limits: every waiting epoll asks all its files each turn, so thousands of files will be slow. A
  An epoll can hold another, but only one level deep.

**Programs talking to each other**

- Local sockets (streams, datagrams, ordered packets), named pipes, shared memory, locks in shared
  memory, and passing open files through a socket. A test program, `locals`, prints the same on this
  computer's Linux and inside AXIOM, with and without KVM.
- By outside programs, on every test run: a server and a client in perl, and `socat`.
- Ran once by hand: `dbus-daemon`, answering `dbus-send`, and `node` as above.
- Did not work: SQLite with a write-ahead log (`journal_mode=wal`) for a database in `/home`. It says "disk I/O error", because
  a file that is kept can't be shared for writing (below). Spec 75, stage 6.
- Limits, sockets: everybody may connect to everybody. The names of sockets and named pipes are gone
  after turning off. Some ways of passing sockets through sockets that Linux allows are refused with
  error 109: a socket that already has sockets waiting in it, a socket to itself, and a socket to one
  that is itself on its way. At most 1024 open files can be on their way in all of AXIOM.
- Limits, memory: a file that is kept between starts, such as one in `/home`, can't be shared for writing
  (error 19). A shared file moved there from `/tmp` is saved, but what programs write to it through memory
  afterwards may not be (both: spec 75, stage 6). A page a program already uses stays readable after its file gets shorter; Linux
  would stop the program.

**The Internet**

- TCP, UDP, `ping` and names for Linux programs, on QEMU's network and through `127.0.0.1`. A test program,
  `nets`, prints the same on this computer's Linux and inside AXIOM, with and without KVM.
- By outside programs, on every test run: BusyBox `wget` fetches 20 MB from this computer with the right
  checksum, and BusyBox and `getent` look up names with a name server inside AXIOM.
- Ran once by hand, on the real Internet: `curl https://example.com/`, `git clone` of a small repository
  from GitHub, BusyBox `nslookup` and `wget`, and `/usr/bin/ping` to QEMU's gateway.
- Windows programs: the official curl 8.24.0 from curl.se, by hand, with http and with https after being
  told where the certificates are (`--cacert C:\etc\ssl\certs\ca-certificates.crt`). It also fetched 20 MB with
  the right checksum. A sample, `sockets.exe`, runs on every test run. No other Windows program has been
  tried, and there was no Windows here to compare with.
- A test plays a network that means harm: forged senders, damaged packets, false answers about where the
  router is, and thousands of connections that are begun and left.
- Limits: no IPv6. Nothing outside AXIOM can connect in. Messages (UDP) of more than 1472 bytes only work inside AXIOM, and
  outside they get error 90. Messages to everybody on the network are sent but not received. At most
  1024 sockets. The address isn't renewed. A router that says "too large" isn't
  heard. Lost packets are made good slowly, which suits QEMU and not a
  real network. `ip` and `ifconfig` don't work.
- Limits, Windows: work that goes on after the call (overlapped) gets error 10045. While one thread waits for a line
  from the keyboard with the C library, others can't print with it. No certificate store. Names in
  other alphabets aren't rewritten for the network.
- AXIOM's own `fetch https://address [file]` gets one file, and only from a website it is sure of. On every test run: 5 MB with the right checksum from a server of OpenSSL on this
  computer, and refusals of an unknown maker, another name, a wrong clock, a file that ends early, and a redirect to an address without `https`.
  Ran once by hand on 2026-12-28, on the real Internet: a page of example.com and of getaxiomos.org, 189 KB from curl.se with the same checksum as here, 6 MB from GitHub.
  It refused `expired`, `wrong.host`, `self-signed`, `untrusted-root` and `tls-v1-1` of badssl.com. It took `revoked`: see "Known gaps".
- Only QEMU's virtio network card has been tried.

**Linux, 64-bit, with windows (X11)**

- On every test run, this computer's own `xeyes`, `xclock` and `xlogo` open on the desktop, draw, and end when they are closed. The pupils of `xeyes` follow
  the mouse. Also AXIOM's own `hello-x`.
- On every test run, four programs made with the usual toolkits are used, not only opened. `kcalc` (Qt 5) adds two numbers typed on the keyboard, and shows the number clicked on its buttons.
  `zenity --entry` (GTK 4) and `yad --entry` (GTK 3) give back the word typed into them, after Enter and after a click on OK. `kdialog --inputbox` (Qt 5) does after Enter. `kcalc` is also ended from outside
  with its menu open, and `zenity` behind it goes on.
- Ran by hand: `xev`, `xmessage` (two programs at once), and `ffplay` (SDL), which played its test picture.
- No program made with Qt or GTK besides these four has been tried. With `kcalc` open, 38 MB less memory is free, and with `zenity` beside it another 26 MB. `kcalc` shows
  itself in less than a second.
- They get error 38 for `rseq` (334) and `clone3` (435), as every program made with this computer's C library does, and go on.
- On every test run where it is installed, the **ArtCraft launcher** 0.21.3 (Rust: egui, winit, wgpu with Vulkan drawn by the processor) shows its list of apps, finds one by what is typed on a German keyboard, and closes.
- The launcher **installs an app** (46, stage 5), by hand on 2026-12-30 over the real Internet: a click on `Install` fetched AniCraft 0.4.0 (39 MB), its SHA-256 was right, and `Open` showed its window, all in 15 seconds. With the network cut at 7 % the launcher said nothing for the 48 seconds in which it was watched,
  its card didn't say that the app was installed, and after a restart no part of it lay there.
- On every test run on a computer with KVM, the launcher and that AppImage: **AniCraft** 0.4.0 (Rust: egui, winit, wgpu) opens at a click on `Open`, and a second time beside the first; it loads a PNG through AXIOM's box and puts it on its stage, saves its picture under a new name, and after a restart
  that file is on the save disk and ImageMagick reads it on this computer. With a full save disk the old picture stays whole, AXIOM says why, and no half one is left.
- On every test run where it is installed and with KVM, **LibreOffice** 24.2.7 (46, stage 6), from this computer's own package: Writer types a text and saves it with the mouse alone from `Save` on, Calc adds two numbers with `=A1+A2`, and a Word file made on Linux is changed and saved as one. After a restart this computer's LibreOffice reads all
  three: the words, the formula and its 42. With a full save disk AXIOM says why, and the old document stays to the byte. By hand on 2026-12-31: the boxes to open and print, Excel's kind of file, a second start beside the first, and getting a document back after LibreOffice was killed.
- Until 2027-01-01, when it was taken out until Brave Software has said yes ("Putting Brave back" in 46), on every test run where `apps/built/` had it: **Brave** 1.101.68 **built from its source** by `apps/brave/build.sh` (46, stage 7; until then its own package), **with its sandbox on** since stage 4b of 46: a page from the disk after about 2 s, its script at a click and at a typed word, a link to a page from a server inside AXIOM, and closing it. Also without KVM.
  By hand on 2026-12-30, over the real Internet: `https://example.com` and `https://getaxiomos.org`.
- **On from the start** (46, stage 8), on every test run where `apps/built/` had both, until Brave was taken out on 2027-01-01; since then the launcher alone is tested so, and links with a small app made for the tests: Brave and the ArtCraft launcher open with one click in AXIOM's menu, where they have their icons. A second click on Brave opens a second window. `xdg-open` in Terminal, a click on GitHub's sign in the launcher, and a double-click on a PDF in Files open Brave; with Brave open already, an address comes as another page in the same window, 0.6 seconds later, from the same one program, and the window comes to the front, also after it was put away.
  After AXIOM was stopped by force with Brave open, Brave opens again and asks whether to restore the pages. What opens such a link isn't touched by Control+C, a closed Terminal or the end of whoever asked.
- By hand on 2027-01-01, with KVM and while Brave was still in it: the **full image**, 945 MB, made with `--iso` and `--apps`, started as a CD and as a USB stick without a network and with an empty save disk. The desktop was there after 6 and 4 seconds, and both apps opened. Of the 945 MB Brave has 607, LLVM, with which the launcher's picture is drawn, 144, and the launcher 55. After that start 6 MB of the save disk were in use.
- What Brave's own page about its sandbox says inside AXIOM, on every test run where `apps/built/` had it, until it was taken out: `You are adequately sandboxed.`, rooms for numbers and the network, the filter, and no to Yama, which AXIOM hasn't. That page only shows what the browser believes, so `/proc` is looked at too:
  each page's process has no rights, a filter, a user and a network room other than the terminal's, and a process room of its own inside the zygote's. When number 1 of the zygote's room is ended, nobody of that room is left.
- Rooms (46, stage 4b), on every test run: a program of AXIOM's takes the steps of Chromium's zygote itself and then tries to reach files, programs, sockets and AXIOM's own calls outside, and the one it aims at watches. With rooms alone nothing gets through, nor with a filter too. Without either, 130 of the same tries do.
  Rooms couldn't be compared with this computer's Linux, which gives a program in a new user room no rights. What is right is taken from the manual pages.
- Filters over a program's own calls (46, stage 4a), on every test run: the program `filters` prints the same inside AXIOM as on this computer's Linux 7.0, and `filter.rs` takes, refuses and answers 4,000 random lists as that Linux does.
- 39 calls are asked with each single bit that a flag can have, and how programs with several threads end is compared, also after `exec`: the same as on Linux 7.0, but for the bits named in spec 46, stage 4a.
- The wheel in `kdialog`, `zenity` and `yad`, on every test run. Memory with seals, numbers of files opened again and the list of threads answer as this computer's Linux does, compared on every test run by the program `seals`. With KVM the list is there in
  0.7 seconds, without in 7. It has no network in that test, and nothing was installed with it.
- Those programs say on their error output what they miss and go on: OpenGL, D-Bus, icons (`yad`). One font, DejaVu Sans, so no letters that
  it lacks, such as Chinese.
- A picture of 1024 by 768 takes 31 ms from the program to the desktop, 49 at most.
- Limits: a person can't resize a window (spec 29). `xeyes` sees the mouse only over its own window. The mouse pointer never changes shape (spec 72).
  One font. A program started from Programs also gets a terminal. One program can take all 64
  connections: then no other X11 program starts until it ends, and it can hold up all X11 windows, too. If the desktop then says that a window isn't
  answering, closing it anyway ends the server and every X11 program. `/axiom/xserver &` in the terminal, or a restart, brings the server back. A menu that
  the desktop moves to keep it on the screen can take a press, drag and release for the wrong line. A button
  under the pointer may stay lit when the pointer goes to the desktop. Programs that look closely find no window manager.

**Windows, 64-bit**

- Console, ran: ripgrep, esbuild (Go), sleigh and decompile (C++, including a caught
  exception), lzfse, a name demangler, and Wine's cmd, findstr, fc, attrib, hostname, whoami.
- Console, help and version only: rustup-init, sqlite3-editor.
- With windows, ran: Wine's Notepad, Clock and Minesweeper; AXIOM's own `clicker.exe`.
- On every test run, with a Windows program of AXIOM's own: text at 14 to 60 high, bold, slanted and of equal width, letter by letter as this computer draws it; a text box in large letters; the box to choose a font, also with keys alone; keys that come while a program is busy.
- By hand on 2026-12-29, with Wine's programs from Proton 11: Notepad set to 36 through its menu, with the caret at the text's end and typing after it; Clock's figures fill its window; an ordinary UTF-8 text opened in Notepad, which showed boxes until that day; Minesweeper's dialogs for times and for a game of one's own, which hung when they were closed until that day.
- Font files, on every test run with the same program and small fonts that the test makes: from `/home/fonts`, a path and the program's memory; what it hears about them against what is drawn; the box to choose one; 2,000 times added and removed in little memory.
  By hand on 2026-12-29: Wine's Notepad with DejaVu Sans chosen in its font box, 9 and bold 36, Greek, Cyrillic and an emoji, with the caret at the text's end; and 1,961 of the 2,051 fonts on the computer that built this were read, all but 90 with PostScript outlines or none.
  No program that wasn't made for AXIOM and brings its own font is known here, so none ran.
- Did not run: signtool (needs MFC), Wine's WordPad (missing window parts), Wine's Task
  Manager (exits with an error), Wine's find (rejects its switch).

**Copying, and the box for files**

- On every test run: a command that wrapped is copied out of Terminal with the mouse and pasted into Notes, and the saved file compared. Terminal, Notes, `clip` and Windows programs share one
  clipboard. A text of several lines runs nothing at AXIOM's prompt and is asked about in programs that don't know of marked pastes. A Windows program and a Linux program let a person choose a file;
  before one is replaced they are asked, and Enter is no.
- Ran by hand on 2026-12-29, with Wine's Notepad (from Proton 11): a word selected in Terminal and pasted into Notepad, saved with "Save as...", another file opened with "Open...", its
  text copied and pasted into `cat` in Terminal. Both files were right.
- Also by hand: this computer's bash takes a marked paste of two lines and runs nothing until Enter, but only when the description of the terminal is on the disk (`terminfo`, `xterm-256color`).
  AXIOM's disk doesn't have it. Without it bash knows no marks, and AXIOM asks.
- X11 programs share that clipboard, on every test run: `zenity` (GTK 4), `yad` (GTK 3), `kcalc` (Qt 5) and `xclip` each paste what was copied elsewhere in AXIOM and copy something that `clip --paste`
  then prints, also after the program has ended. `hello-x` and a Windows program do the same with each other.
- Not in the tests: no memory in the middle of a copy; another thread that starts a program while one waits for a file; a browser or an office program; a real password keeper (a program of the tests
  plays one).

**DOS**

- Ran: AXIOM's own `hello-dos.com` and `colours.com`, and `hello-dos` repacked as an `.exe`.
- No third-party DOS program has been tried.

**Devices**

- The kernel lists the devices on the PCI bus and reads, writes and flushes virtio disks. A test
  checks what it wrote from outside, and again after a restart. Tried with and without KVM.
- Tried once by hand: with a disk that can't be read, and with disks that only have the old virtio
  layout, AXIOM says so, starts, and runs a script. A disk that fails writes or flushes gives an
  error, and one that stops answering is given up after 10 seconds. The kernel carried on.
- Not shown: that a flush survives this computer losing power.

**Files that last**

- `cargo run` keeps new, changed, renamed and deleted files in `axiom-data.img`. Tests cover
  restarts, turning off from the menu, QEMU stopped by force, a power cut at every write, damage,
  a full disk and a disk that isn't AXIOM's. The save disk tests also passed without KVM.
- Tried once by hand: a disk that fails writes, and one that fails flushes. `fsync` answers with
  an error, AXIOM says that saving stopped, and carries on.
- Limits: files must still fit in memory. A changed file is saved whole. Two names for one file
  come back as two files. A start-up file that was changed or deleted stays so after a rebuild.

**Seeing what a program asks for**

- `export AXIOM_TRACE=calls` writes every system call of a program and its children to the kernel's log.
  Ran traced: the test program `traced`, BusyBox `touch` and `dd`, and a Windows sample.
- `dmesg` (BusyBox) prints the kernel's log inside AXIOM.
- The messages of the last window are in `target/axiom-last.log`, and `cargo run` names the functions after a
  crash. Tried by hand with a crash made on purpose, with no screen, and with a log that was already full.
- The kernel's last 64 KB of messages outlive a restart, in memory. The next start puts them in `/var/log/last-start.txt`. See "After a crash".

**An AXIOM that can be asked what is on its screen** (101, stage 2; QEMU only)

- On every test run: windows, what came in, whether AXIOM is through with it, the window in front and memory, on the second serial port. Almost every test of the desktop asks before it goes on. One question takes about a millisecond, or a round of all programs where that is longer.
- The first thing it showed: the Settings window took no press in the first 450 ms after AXIOM started, because "never opened" counted as "just opened". Mended; no test covers it, as a click would have to come within that time.

**Pictures**

- A double-click on a PNG, JPEG, GIF or BMP in Files opens the picture viewer, whatever the file is called. The arrow keys show the others in the folder, `+`, `-`, `0`, `1` and the wheel change the size, the mouse drags, Escape closes.
- By hand on 2026-12-30, inside AXIOM: a photo of 3840 by 2160 (JPEG), a JPEG and a GIF of 8000 by 8000, a PNG of 6000 by 4000, and one that is see-through. Each was on the screen within 0.6 seconds. With 256 MB of memory
  the two of 8000 by 8000 said that there isn't enough, and the others opened.
- On this computer `picture` gives the same dots as ImageMagick for 1,300 files made for the test, and for 816 pictures from this computer's own folders.

**Apps of AXIOM's own outside the kernel**

- The kit for them (35) has text, buttons, boxes to tick, one of several, a text box, lists and pictures, by mouse and by keys. The picture viewer is made with it, and so is the small app that `docs/EXTENDING.md` shows (things to do, kept in a file). The tests use it with keys and mouse, close it and open it again.

**Installer packages (`.deb`, `.rpm`) and AppImages**

- Opening one places its files, starts its program and says how to take it out again (`unpack --remove NAME`). The second time it only starts.
- By hand on 2026-12-27, with packages not made for AXIOM. **rclone** 1.75.0 (91 MB): `rclone version` ran 0.5 seconds after Enter, and at once the second time;
  taken out, all its room was free again. **caca-utils** (zstd): placed; `img2txt` names the library it lacks, `libImlib2.so.1`. **ArtCraft launcher** 0.21.3: placed;
  it lacked `libgcc_s.so.1`. Put on the disk by the workshop, with what it needs, it runs since 2026-12-30 (see "Linux, with windows"). **wkhtmltox** (xz): refused, because its 137 MB don't fit on the save disk.
  **Zoom** (290 MB) and **Docker Desktop** (432 MB): refused with the reason, and what was written after that was still there at the next start.
- `unpack` is a Linux program: on this computer it unpacks 39 of 39 real packages for this processor exactly as `dpkg-deb` does.
- `.rpm`, by hand on 2026-12-29: **bookscraft** 0.1.0 was placed, started and taken out. Its program asks for `libX11.so.6` and ends. Unpacked here it is the same as `rpm2cpio` and `cpio` make it.
  Made by `rpmbuild` with gzip, xz, zstd and unpacked: the same too. Signatures aren't checked, and nothing says they were.
- AppImages, by hand on 2026-12-29: **linuxdeploy** 1-alpha says its version and lists its plugins 0.4 seconds after Enter, its **appimage plugin** answers, and **bookscraft** 0.1.0 starts and asks for `libX11.so.6`. **GitHub Copilot**
  (611 MB) is refused at once: `needs 1387 MB, and AXIOM has memory for 928 MB. It wasn't started.` The first three unpack on this computer exactly as `unsquashfs` does. The first with a window is AniCraft (see "Linux, with windows").
- An AppImage is unpacked into memory at each start and its folder deleted when it ends, also with Ctrl+C. When the terminal's window is closed, or the program goes on after its starter, the folder stays in memory until the next AppImage starts.
  A file in it may take at most half of the memory that is free. An AppImage made to be slow can still take some minutes to open (calculated, not run); Ctrl+C ends that. Not tried: memory running out while the lists are read, and a save disk that fills up while an `.rpm` is placed.
- Limits: a package has to fit on the save disk, which holds 128 MB, with 16 MB left for the person. What a package needs is only named. Without any
  program that uses shared libraries in `/programs` the disk has none, and then most packaged programs can't start.

**The start-up disk**

- Files are read when they are used. A file of 400 MB more on the disk changes neither the free memory (999 MB of 1024) nor the start (0.06 seconds
  from loader to ready). On every test run: a computer with 256 MB of memory reads a 300 MB file correctly and then runs programs.
- By hand on 2026-12-27: a file of 1500 MB has the right `md5sum`, twice. `bash` starts in 2.2 ms the first time, 1.6 when everything was read before.
- A part of the disk that can't be read closes the program that needs it, with the reason. Other files are still saved, and one that was moved isn't lost.

**Checks at start and the clock, in QEMU only**

- The loader refuses a computer without NX or SMEP, or with less than 900 MB, and says which (tried). The refusal of 5-level paging has
  never run.
- The processor's counter is measured against the `HPET`, or the ACPI timer, and compared again every second (both tried, with a wrong
  figure put in on purpose). The loader's own figure was 8% high on a busy computer. How good the clock stays over an hour isn't measured.
- The kernel writes `CR0`, `CR4`, the memory-type table and the task priority whole. Never on a real PC.
- Not in the tests: a memory map of more than 128 pieces, a firmware that leaves an `HPET` timer switched on (the reviewer made both
  happen once, before the fixes), and two readings in a row that are far off.

**The start menu and the safe start, in QEMU only**

- A start with a desktop takes one second longer than before: the loader listens for Shift (a safe start) and Escape (a menu). With a script it
  doesn't.
- After three starts in a row that failed the menu opens by itself and takes the safe start after 30 seconds without a key. Tried with three resets,
  in the tests, and by hand with three crashes and nobody at the keyboard. A start counts as failed until the desktop has been up for a minute.
- A safe start leaves the network off and the screen as the firmware set it. The desktop says so. Tried on a first screen of 800 by 600, and by hand
  on one of 640 by 480, which is the smallest it keeps: the desktop and the reason for a crash can be read there, but windows cover each other.
- **What a safe start can't help with:** a crash that comes from anything else, such as a saved file. Those are put back in a safe start too. The menu
  then still offers to turn the computer off.
- **A safe start that nobody chose leaves the network off until someone restarts AXIOM.** Nothing outside can connect to AXIOM today, so nobody loses a
  way in. That has to be looked at again before AXIOM runs on a server.
- **In QEMU, Shift has to be pressed when the loader asks.** QEMU tells the firmware only once that a key is down, so a Shift that was held before is lost.
  Tried in QEMU's windows of both kinds (GTK and SDL) on a bare X server, not on a full desktop or Wayland. That leaves a person one second. Missed, and the start failed again: the menu comes after the third.
- The desktop's menu has a line for each program on the disk. With many programs its upper lines are out of sight on a small screen; with the 5 that
  come with AXIOM all of them can be read at 640 by 480.
- In a safe start, or without a network card, `/etc/resolv.conf` isn't made. If someone had deleted it and the save disk is made compact in such a
  start, it is there again at the next one. Read in the code, not tried.
- A first screen smaller than 640 by 480, or of a kind AXIOM can't draw on, gets another size in a safe start too (tried with 320 by 240). The desktop
  then still says that the size wasn't changed, which is wrong.
- Never on a real PC. Whether its firmware has the keyboard ready within that one second isn't known, nor whether it reports Shift alone.
- Not in the tests: firmware without the way of asking for keys that this needs, or that only pretends to have it; a first screen of a kind that
  AXIOM can't draw on; an ordinary start after a safe one that was up for a minute; clicks on the bar while a program's menu is open. By hand only: an Enter
  from before the menu, and that programs in AXIOM still reach each other in a safe start.

**After a crash, in QEMU only**

- The kernel shows the reason for 30 seconds or until a key, restarts the computer, and the next start says that AXIOM stopped unexpectedly
  and where its last messages are. Tried on `q35` and `pc`, with crashes made on purpose: at the start, with the desktop up, with no memory
  left, with a second crash on the way, and with nobody there to press a key. A reset from outside is noticed too, and a
  restart that someone asked for isn't called unexpected.
- What a program is called, what it asked for, what AXIOM asked the person and the computer's addresses don't get into the file, which goes to
  the save disk and which every program can read. The kernel's own lines do, with its own addresses in memory and the computer's devices.
- **A restart doesn't wipe memory.** Whatever starts next on the computer can find the ordinary log there, those names and questions included, and
  what a person typed. Seen in QEMU right after a reset.
- The file isn't written if a folder has its name, or if it would take more than an eighth of what is free on the save disk. The message then
  names no file, and what AXIOM said is lost.
- Never on a real PC. QEMU can't show whether a PC's firmware leaves that memory alone, or whether the processor's caches are written back in
  time. Losing power, or a stop without a restart, loses the messages.
- Not in the tests: a crash before there is a screen, a third crash on the way, a start that ends in the loader (by hand: it is counted, and the
  crash before it is still reported), and the minute after which a start counts as a good one (tried by hand).

**Turning off and restarting, in QEMU only**

- Through the firmware's ACPI tables: off on `-machine pc`, restart on `q35` (the reset register) and on `pc` (port `0xCF9`). Tried once by
  hand with the earlier ways switched off: the firmware turns the computer off, and a triple fault restarts it. Never on a real PC, where
  turning off without the tables' own programs (spec 43) may not work. The tests never
  run the switching of ACPI on: QEMU's firmware has done it already (tried once by the reviewer).

**From a USB stick, in QEMU only**

- The ISO, plugged in as a USB stick, starts, runs programs and keeps files on a second disk, also on a stick larger than the file. Never tried: a
  real stick or PC. Nothing from the stick itself is kept, and AXIOM reads all of it at the start.

**From an ISO file**

- Notes opens a file and saves it byte for byte, with its mode, and asks before text is lost: when it is closed, when
  AXIOM is turned off, and when another program has changed the file. By hand: `src/lib.rs` of this project, a file with
  Windows line ends and an empty one came back with the same checksum. Files that aren't UTF-8 or are over 4 MB can be read.
- Alt+F4 and the close button let a program decide. One that doesn't read that within 5 seconds can be ended.
- AXIOM starts from a CD in QEMU with OVMF, shows its desktop, runs the Linux, Windows and DOS samples
  and keeps files on a save disk. Never tried: a real computer, another virtual computer.

**Services and timed jobs** (stages 2 and 3 of spec 63)

- This computer's `dbus-daemon` 1.14.10, unchanged, from a file of four lines: AXIOM holds its socket, `dbus-send` asks and gets its
  answer, and again after `services again bus`. It says that `inotify` is missing and goes on.
- With programs made for the tests: tries after 1, 2, 4, 8 and 16 seconds and then giving up, sockets, logs, every command of `services`, and turning
  off, which waits up to 15 seconds. The watcher, killed from Terminal, is back within 2 seconds with one copy of each service.
- Jobs: `services add "at 03:30" ...` typed in Terminal at 22:00, AXIOM turned off, on again at 09:00: the job ran once, its log says 09:00, and at noon it didn't
  run again. With AXIOM on, one ran at 03:30 by itself. QEMU's clock was set for this; no real night has passed. When the
  power goes just after a job has begun, it doesn't run again at the next start.
- A person's own services, from `/home/.config/axiom/services`, with their state and logs in `/home/.local/state/axiom/services`.

**Local time** (14, stages 1 and 2)

- On every test run, with a zone told to QEMU: the taskbar, `date`, a Windows and a DOS program say the same, before and after clocks go forward in Lisbon while they run. For seven zones a Windows program's answers about times in January and
  July, its yearly rule and the way back are compared with this computer's `date`: Lisbon, Dublin (with both ways its file can say it), Kolkata, Santiago, Cairo, Cape Verde and UTC.
- A zone chosen in the file or by link is there after a restart, and a start in which nothing changed saves nothing. A job runs when clocks in the new zone show its time.
- In the window, `cargo run` tells AXIOM this computer's zone. No disk or ISO made here has it on it.

**Keyboards** (14, stages 3 and 4)

- On every test run, with a German keyboard: Terminal, the box for a file's name, Files and Notes; `zenity` (GTK 4), `yad` (GTK 3), `kdialog` (Qt 5), and in `kcalc` digits and the plus key; a Windows program and a DOS program of AXIOM's own. Letters with dots, `ß`, `€`, and with right Alt `@`, `|` and brackets.
  With a UK one: Terminal, in a safe start. With a Norwegian one: `æ`, `ø` and `å` in Terminal.
- French, Spanish, Portuguese, Italian, Swedish and Finnish, and Danish have only been compared with this computer's own tables, as all ten have; nothing was typed with them in a program.
- Never with a real keyboard of any of these: QEMU sends the keys' numbers, as such a keyboard does.

**The Settings window** (14, stage 4)

- On every test run, with the mouse and with keys alone: time zone, clock and keyboard are chosen, the bar and the window follow at once, and after a restart all three count. Remarks and other lines in the file stay as they were. A folder, a file of 100 KB, a link and a link to nowhere in the file's place stay too, and the window says why nothing changed.
- In a safe start on 640 by 480 the whole menu, the window and what it says are in sight. Without a save disk, or with a full one, it says that the choices last until AXIOM is turned off.
- Not tried: what it says when memory is short, or when the disk fails while the zone is read.

**32-bit programs** (08, stage 1)

- On every test run: `hello-linux32`, a small static Linux program of AXIOM's own, says the same as on this computer's Linux, also on QEMU's emulated processors `max` and `qemu64` (an AMD). It uses fourteen system calls, and AXIOM has no others for it.
- **No 32-bit program from elsewhere has run.** The first will be BusyBox (stage 2), and Windows programs come in stage 4.
- `int 0x80` works for 64-bit programs too, and asks the same filters: `filters` says the same about it here and in AXIOM, but for the upper halves of its words, which AXIOM doesn't show a filter.
- **Two old holes are closed.** Any program could stop AXIOM with one flag (`NT`). Worse, any program could get the kernel's rights: the processor has a second table of descriptors, which the kernel never turned off, and a program could put it into its own memory, with a gate into the kernel. Seen in QEMU on 2027-01-02 with the kernel from before: it went on as the kernel, at the program's address, where SMEP stopped it. An address in the kernel would not have been stopped by that; nobody tried. Everything before this stage has both. A real AMD was never tried.

**Refused with a reason** (by `exec::identify`): 32-bit Windows, 32-bit Linux programs that need shared libraries, 32-bit AppImages, other processors,
.NET, 16-bit Windows, DOS extenders, macOS, Android, Java, WebAssembly, `.msi`
packages, AppImages of the old kind (type 1), Windows scripts.

**Random numbers and sums** (49, stage 1)

- The published examples for SHA-256 (FIPS 180-4) and ChaCha20 (RFC 8439) come out right on this computer, in a program inside AXIOM and in the
  kernel, on every test run. Those are three different ways through the libraries.
- Ran once by hand on 2026-12-28, at `9c5daff`: `dieharder` 3.31.1 on 1 GB from `/dev/urandom`. 45 runs with 75 results: 74 passed, one "weak", none failed. On a second
  gigabyte the weak one passed and another of the same test was weak, which is what chance does. That shows only that nothing is grossly wrong.
- Measured that day with KVM: 100 MB from `/dev/urandom` take 0.18 seconds, before it was 4.6. The start takes as long as before.

**Sealing, signatures and passwords** (49, stage 2)

- The published examples for ChaCha20-Poly1305 (RFC 8439), Ed25519 (RFC 8032), Argon2id (RFC 9106) and XChaCha20-Poly1305 (the IETF draft) come out right on this
  computer and in a program inside AXIOM, on every test run. Inside AXIOM they also passed without KVM, tried by hand on 2026-12-28. A signature and three passwords are
  compared with what OpenSSL 4.1.1 made once.
- Every bit of a sealed text and of a signature changed, one at a time: none is accepted. A signature for one purpose is wrong for the seven others.
- The memory in which a password was worked on is all zeros when it is given back. Copies of a key that the compiler leaves on the stack aren't wiped.
- **Nothing in AXIOM uses them yet.** They wait for 50, 52, 53, 54 and 82. The kernel doesn't have them.

**Names that aren't text** (75, stage 1)

- `files` prints the same inside AXIOM and on Linux for one odd byte in every call that takes a path, for names of 255 and 256 bytes, and for paths of 4095 and 4096.
- BusyBox's `unzip` brings three files of three out of a zip with two names that differ in one odd byte. They stay apart after a restart, and AXIOM's own shell reads, renames and deletes them.
- Names of 300 bytes, which an older AXIOM took, are read, renamed and deleted. New ones are refused.
- 41 ways to give a Windows function half a letter or an odd folder, and 19 for the C library, are all refused (123 and 42) and leave no file. Programs made for Linux start when their own name is odd; those for Windows and DOS are refused with the reason.

**Certificates and secure connections** (49, stage 4)

- 112 roots, the ones Mozilla's report of 2026-12-28 trusts for websites, are in `system/certs` and go to Linux programs. AXIOM's own programs do without four that Mozilla limits.
- Against servers of OpenSSL, on every test run: TLS 1.2 and 1.3 with three kinds of key. One changed byte at 300 places and a line cut at 120 are never taken for the whole.
- Limits (spec 24, stage 3), 2026-12-28. The sample `limits` prints the same here and inside AXIOM: 97, 160 and 302, open files up to 4096, the length of a file with signal 25, memory. `ulimit` in bash and BusyBox gave the same answers
  as here, but for the words "core dumped". 24,000 threads, or one long text 5,000 times in the list for `exec`, stopped the kernel before; both are refused now. With a script that starts others without end (`f() { f | f & }; f`) the
  menu opened within 0.25 s, another terminal still started programs, and closing the first window ended all of them.
- Limits of services (spec 63, part of stage 4), 2026-12-28. Each program of a service may have 512 MB of memory that can be written and 1024 open files, or what `memory` and `files` in its file say. The sample `limits` prints the same here and inside AXIOM for limit 2.
  `gh` 2.108.0 (Go) and Node 22.23.0 started inside AXIOM with 512 MB and with 200 MB. With limit 9, all addresses, at 512 MB neither did.
  A Windows program that asks `VirtualAlloc` for more than its limit hears that there is no memory (error 8).
- Timers and who sent a signal (spec 24, stage 4), 2026-12-28. The sample `rings` prints the same here and inside AXIOM: 222 to 226, 127 to 129, 297, what a handler and a signal file are told for 62, 200, 234,
  a timer, an alarm, a key, a child and fourteen kinds of fault, and a timer of the C library's that calls a function. coreutils `timeout` uses a timer now. 500 programs with 32 timers each, all ringing at every
  turn, cost another program nothing that could be measured (200 short sleeps: 367 ms, and 329 without the timers).
- Memory shared until it is written (spec 26), 2026-12-29. The sample `pages` prints the same here and inside AXIOM: three generations that write, rights that change after the start, what the system writes, threads
  that wait meanwhile, and pages of the program's own file. A program with 128 MB started another with 0.4 MB more, one with 88% of all memory could start another, the second to tenth waiting `bash` took
  0.4 MB each, and 750 starts lost nothing. A program that takes all memory is told so and closed, and Go (`gh`) and Node 22.23.0 still start. Services outlast a program that takes all memory again and again,
  and when there is too little to start one the kernel says so and goes on. A review found that this stopped the kernel; any program could cause it.
  By hand with 3 and 5 GB of memory.
- A kernel that limits its own mistakes (spec 64, stages 1 and 2), 2026-12-29. Asked to by a setting, the kernel wrote to its own code, its constants and its table of functions through `PHYS`: refused each
  time (trap 14, error 3). It damaged free pieces of its heap in six ways and gave back a piece of 16, of 64 and of 8,192 bytes twice: stopped each time with the message that says so. `sgdt`, `sidt`, `sldt` and
  `str` end a program where the processor has UMIP. It starts without it too (QEMU's `qemu64,+smep`). Counted in instructions, no kind of call became more than 1.4% dearer.

## Known gaps

- **What the kernel's own limits miss** (spec 64): they find accidents and don't stop somebody who can already write into the kernel's memory. The kernel can still read and write a program's memory by accident (stage 3), and always lies at
  the same address (stage 4). In the heap a write behind the first 16 bytes of a free piece, or past a piece into one in use, goes unnoticed. The list of free pages has no check. Nobody tried a real processor without UMIP or RDSEED.
- The kernel's heap can fail to begin a piece at a multiple of more than 8,192 when asked to. Nothing in the kernel's own source asks for that.
- A program that starts another and waits for it takes a whole tick of the clock, 1 ms, each time (measured 2026-12-29, cause not looked for).
- **Terminals of programs:** Packet mode is refused. `setsid -c` can't take a terminal from a session that still uses it, also not as administrator. `statfs` of `/dev/pts` says what it says of `/tmp`.
- Two programs that pass much through a pipe get about 64 MB a second: each full pipe, 64 KB, takes 1 ms, as if somebody waited for the clock's tick every time (measured 2026-12-28, cause not looked for).
- A program's file can be written into while the program runs. What it hasn't read yet then comes from the changed file, so it can crash; Linux refuses with error 26. Putting a new
  file in its place, as `mv` and installers do, is safe.
- Control+Z in the instant between a program's first moment and its start would stop it while AXIOM's shell waits for that start, and the shell would wait with it. Read in the code, never seen;
  signal 18 from elsewhere lets both go on.
- Signals from 32 on don't queue: one of each waits, and the next is lost. A record sent with 129 or 297 arrives with its code, its error and the 16 bytes at 16, not all 128. Signal 17 doesn't say how much time the child used.
- Timers (222) don't run on the clocks 3 to 6 and 11, a thread's own time among them (error 95), and a program has 32 at most.
- Typing in line mode knows fewer keys than Linux: Control+W and Control+V do nothing special, Control+H always rubs out, other control letters are shown as they are and not as `^A`, and reading a terminal at a
  place (`pread`) answers 11 instead of 29.
- A program that stores up whatever it reads can use all the memory, and is then closed. `script` does so with input that never ends, here and on Linux.
- **Websites: a certificate that was taken back isn't noticed.** Whoever stole a website's key can use it until the certificate runs out. Browsers mostly notice.
- Changing the rights of a file in `/proc` says yes and does nothing. Linux refuses. Making, writing and deleting something there is refused.
- **Tests of the desktop that wait for fixed times.** Since 101, stage 2, a click, a key and a command in Terminal are waited for by asking AXIOM. With every processor kept busy, on 2026-12-30: `the_desktop_can_be_used_with_a_mouse` failed 0 of 200 times (21 of 200 before), `a_program_is_asked_to_close` 0 of 120
  (13 of 120), `shift_gives_a_safe_start` and `a_shaky_hand_saves_what_is_there` 0 of 200 each, and of the tests that are new or changed most, `settled_tells_the_truth` 0 of 100 and `a_program_that_starts_others_without_end` 0 of 48. The spec asks for 1,000 of each, which nobody has run. Before, 11 of 19 failures of the first were AXIOM's own: a click overtook a key (`5e0fb22`). The rest was the test, which turned AXIOM off before the typed line was carried out.
  145 places in `tests/` still sleep, of 191; most wait for what a Windows or X11 program does. `tests/docs.rs` lets that number only fall.
- `nobody_waits_long_for_another` in `tests/xserver.rs` measures time. Started together with 34 other test files, so not as `cargo test` does it, others waited 2.0 and 2.1 seconds there in two of two runs on 2026-12-30, and 2 are allowed. Alone it is 0.6.
- `timers_ring_as_they_do_on_linux` failed once in a whole run on 2026-12-30, with `AXIOM_READ_ALL=1` while something else was at work, and then passed 12 times. What it said wasn't kept, so the reason isn't known.
- With 1,000 programs calculating, one round of all of them takes a quarter to half a second, and whatever is typed or clicked waits that long. Without KVM the menu then takes about a second.
- A key that is pressed straight after a click can count before it, when a program keeps the kernel busy at that moment: both are found at the same look, and keys are taken first.
- **A program with many threads can keep the desktop from its turn.** Up to 200 threads that each read 64 MB from `/dev/zero` in one call let nothing on the screen move for 12 seconds, on 2026-12-30. No call gives way in the middle, except those that say so. The pointer stands still, and what is typed and clicked arrives afterwards.
- `a_linux_program_opens_a_window` failed in one of six whole runs on 2026-12-28 with QEMU's "VM not running", and then passed 14 times alone. Likely, not shown: "Turn off" begins when the button goes
  down, and the test lets go of it 50 ms later, when AXIOM can be off already. Since 101, stage 2, tests turn AXIOM off with `Remote::last_click`, which sends both at once and doesn't wait for the press. It hasn't been seen since.
- **Any program in AXIOM can change whom AXIOM trusts** by writing `/axiom/roots.pem` or `/etc/ssl/certs`, as it can change every other file, until there are accounts (50) and permissions (51).
  `/axiom` comes back with the next start; what is in `/etc` stays.
- The list of whom to trust gets older until somebody runs `system/certs/renew.py`. Nothing reminds anyone, and a computer gets a new list only with a new build until 53 is built.
- `fetch` refuses the websites that only the four limited roots vouch for: some in Turkey, Spain and India. It also refuses those that can only show DigiCert Trusted Root G4 (`system/certs/README.md`).
- A secure connection of AXIOM's own programs can be recorded today and perhaps read by a quantum computer later (49, "Open questions"). It doesn't matter for `fetch`, whose files are public.
- `fetch` shows no progress, doesn't go on with half a file, and stops only after 60 seconds without a byte: a server that sends one a minute can hold it for ever. Ending it before that leaves the `.part` behind.
- **Cryptography: nobody has reviewed the versions used here,** and for sums and passwords no review of any version was found (49, "A short list").
- A program that asks for a password's key at a cost above the free memory is closed, as with any memory; above all the memory there is, it is refused. Whoever calls `password` has to look first.
- **Random numbers: what isn't known.** That 16 moments are worth one bit is a guess. Nobody from outside has looked at any of it (49, stage 6). That `RDRAND` can
  fail is looked at, but QEMU's never does, so no test has seen it. A device that gives fewer bytes than asked, or lies, was never tried against the driver, only
  against the rules for counting. That finished disk requests and keys hand over their moments isn't tested by itself: the tick alone is enough to be ready.
  Nor is that the kernel mixes in the secret from the last start: the test sees that it is found and replaced, and the generator's own test that it would count at once. A virtual computer continued twice from one saved state is unlikely to repeat itself, but nothing notices it.
- On a computer without the virtio device and without `RDRAND`, programs that ask for numbers (perl does at its start) wait about four seconds after AXIOM starts.
- Every start writes one small save, the secret for the next one. Any program can read it, so it counts for nothing.
- **Services: what is missing.** Every service is the administrator, a person's too. AXIOM has none of its own, so the list
  is empty until somebody adds one. Stage 4 of spec 63.
- A clock that is wrong but shows 2026 or later is believed, by jobs too.
- A service has to stay in the foreground: what it leaves running when it ends is ended too. What leaves the service's group
  (`setsid`, `setpgid`; `timeout` in a script does) isn't reached by `stop`, and `services again` can then make a second copy. That takes groups nobody can leave: spec 99.
- What services print is written down after 30 seconds at most, or 64 KB, or 1 MB from all of them, or when they end. If the watcher itself is killed, or AXIOM crashes, those lines are lost.
- No `inotify`, so a program that waits for changes in a folder doesn't hear of them. Spec 02, stage 4.
- The FAT32 volume's `.` and `..` entries in folders are wrong (`src/image.rs`; `fsck.fat -n` says so). OVMF doesn't mind; a PC's firmware
  may. Check before spec 37's stage 4.
- On a busy computer the tests that wait for a window (and `nobody_waits_long_for_another`) can time out. Seen on 2026-12-27 with a load
  of 10 and more, on `dev` and on the branch of spec 37, stage 1; run alone, the ones tried passed. So did
  `a_linux_program_opens_a_window`, which looked at the window before all of it was drawn, with the other test files running beside it.
- **AXIOM stands still while it waits for a disk.** Programs, the mouse pointer and the screen wait with it, for 10 seconds at most for each
  request. On 2026-12-27 writing back took up to 2.2 seconds, when this computer's own disk was busy. What is typed meanwhile
  arrives afterwards. There is room for 1,000 bytes, and a key takes two or more; the pointer's movements take half of it at most, and what an ordinary
  mouse did is forgotten first.
- Tests that type failed in about one run in four with stage 3b of spec 37. Since keys are read while the kernel waits for a disk, sixteen runs in
  a row were clean. How busy this computer's disk was during them wasn't measured.
- New, changed and saved files are held in memory, and saved files are read whole at every start. Spec 05, stage 4.
- Started from an ISO file, or from any disk that isn't virtio, AXIOM still reads everything at the start, and all of it has to fit in memory. The
  kernel has no driver for other disks yet: specs 38 and 39.
- `a_hostile_program_cannot_reach_the_kernel` ran into its 50 seconds once on 2026-12-27, in a run of all tests, where it usually needs about 31. What it
  printed was lost. 60 runs of it alone and 20 of all tests didn't show it again. Not explained.
- **Typed letters can get lost while AXIOM saves.** The kernel stands still until the save disk has answered, and QEMU holds only 16 bytes of keys. Seen on
  2026-12-27 with 28 virtual computers at once: tests that type a line failed in 7 of 112 runs, before and after spec 27 alike. Pictures of three show missing letters, about when the
  first save is due. That the save is the cause isn't proven. A slow disk would do the same to a person. Not fixed.
- In 1 of the last 9 runs of all tests on 2026-12-27 five tests ran out of time together. One of them uses neither QEMU nor the kernel, so the computer
  itself probably stood still for a while; a later watch saw its disk take half a second for 4 KB.
- A start-up file that can't be read keeps its old name when it is moved, and AXIOM says so. When the save disk then has to be written anew and would lose
  something by it, saving stops with a message. A start-up disk that works at first and fails later has never been tried.
- Packages: install scripts don't run, and what was installed isn't in the menu yet (56). The same version with other contents starts the old program. When a later
  AXIOM brings a file that a package placed before, taking the package out hides AXIOM's own file too.
  `.rpm` files of format 6 are refused by name. Scripts that begin with `#!/usr/bin/env` or `#!/bin/bash` need those programs, which AXIOM's own disk doesn't have. Starters in AppImages can be such scripts; the three tried here are programs.
  An AppImage whose mark was blanked out counts as an ordinary program and says that it needs FUSE: `unpack FILE` starts it. Packages from Fedora name libraries as what they need, which says little to a person.
  Found in review and left: without a save disk, a package with one file larger than a third of the free memory fails with "No space left on device"; a program with two names in one file counts as two after a
  restart; `Pre-Depends` isn't named; a file time before 1970 refuses the package; `statfs` walks all files each time (10 ms with 40,000).
- Notes can take back one cut, paste or typing over a selection, and nothing else. It has no search and no way to start a new file or choose a name, and only types the letters of a US
  keyboard. Files can't rename, copy, move or delete. Spec 28, stages 2 to 4.
- Turning off asks about text in Notes only. Programs with windows aren't asked; what they hadn't saved is lost.
- Names that aren't text: Windows and DOS programs see `?` signs (U+FFFD) in them and can't open such a file; if another really has that sign in its name, Windows programs see only that one, and DOS programs see no such file at all. They don't start when their own name, a word after it, or the folder they
  start in has such bytes; a sentence says so. A variable with such a value reaches Windows programs with U+FFFD in it, and such an entry in PATH is left out. What an older AXIOM made one
  file out of two stays one, with that sign in its name. The workshop still makes one out of two when files from `programs/` or `--add` have such names (`src/image.rs`, `src/main.rs`): only on the
  start-up disk, never among a person's files.
- The converters in Windows' C library (`mbstowcs` and its kin) turn bytes that are no letter into U+FFFD, where Windows says no. File names are refused before that; other text isn't.
- **The kernel's small pieces of memory never become whole pages again.** A program that has enough of them taken, for example by opening long listings until nothing is left, leaves an AXIOM in which
  other programs can't start, also after it ended. Found on 2026-12-28 when the names in a step of `attack` had to get shorter. Older than that. Spec 48, stage 7.
- Writing to a link that leads to nothing (`echo x > link`) puts a file in the link's place; Linux makes the file it leads to. Deleting `f/` deletes the file `f`; Linux says it is no folder. Both seen on 2026-12-28.
- A path that takes over 4096 bytes on the save disk isn't saved, and a byte that is no text takes four there. The desktop says so, once in each start; `sync` still answers that all went well. A file that was saved and is then moved that deep is gone
  after the next start, from its old place too. Tried on 2026-12-28.
- A script whose first line names its interpreter by a path that doesn't begin with `/` doesn't start, and one that names a missing interpreter gives error 8, not 2 as on Linux.
- Calls that say yes and do nothing: `flock` on what isn't a file or folder. Of the limits a program can set, those on open files, threads and programs, the length of a file, memory, and memory that can be written hold; the others are only kept and told.
- What limits don't cover: the limits on memory are for one program, not for its children together nor for files in `/tmp`. The one that services have (2) doesn't count what is shared or was made read-only either: it stops mistakes, not attackers.
  A service with more than about 60 threads, or one that runs `xz -9`, needs a line `memory` in its file. A file with `files` above 4096 was taken until 2026-12-28 and is refused now. When a running service fails because of a limit, only what its program prints says so.
  Nothing limits how many pieces a program's memory may be in, and the list of them is the kernel's memory (spec 20).
  A program that takes all memory and then keeps files with very long paths open uses up the kernel's last megabytes too; until it ends, nobody can open a file (error 12).
  A program that uses all numbers for programs is ended by closing its window; until then other programs can start little. There is no `/proc/self/limits`. `mremap` can't move memory that may not be read, or not be written; Linux can.
- A path that is hundreds of folders deep is slow: 230,000 letters took about 10 ms for each look on 2026-12-28.
- A folder's time doesn't change when something is put into it or taken out. Access and creation times are the time of the
  last change. Spec 75. Two names for one file become two files after turning off: spec 40.
- `LockFile` in Windows programs still says yes and locks nothing. Spec 32.
- Found by the new list in `target/axiom-missing.txt`: 273 (`set_robust_list`),
  which nearly every program calls. When a thread dies holding a lock, nobody waiting for it is told (seen with a small
  program that answers 130 on Linux and waits until its time is over here). Spec 75, which also has the next ones. By reading the
  code, the same goes for 203 (`sched_setaffinity`), harmless with one processor, 221 (`fadvise64`), which is only
  advice, and 115 (`getgroups`), which answers "none" (spec 50). 26 (`msync`) asked to wait for the disk says yes and doesn't;
  `fsync` does.
- **Not explained:** on 2026-12-26 `attack` failed once: `socketpair` answered an error where it should work, and AXIOM
  was still running at the 50-second limit. It passed in more than 40 other runs of the same day, 20 of them short of
  processor time. The task number, 8212 of about 8,256, puts it in a child process of the last part, which checks that
  all memory comes back. A child that fails there never ends, hence the wait. Error 105 (little memory) or 24 (too many
  open files) would fit; the number wasn't kept. The test prints it now.
- On 2026-12-27 `attack` failed once on GitHub: after its last part 4 kB less was free than before. It passed 40 of 40 times on the owner's computer,
  and 560 further rounds of that part lost nothing. The kernel never gives back the pages its small objects once needed, so a rare new peak would
  explain it. That isn't proven. Spec 48, stage 7. The test now fails only when memory is lost five times in a row, and it still notices 16 bytes lost with every file closed.
- AXIOM's own shell has no `if`, `for`, `name=value` or `$( )`. BusyBox's shell has them. Spec 118, and 25 for disks without bash.
- PowerShell 7 for Linux, as Microsoft makes it, doesn't start. Tried by hand on 2027-01-01: `Failed to create CoreCLR, HRESULT: 0x8007FF02`, code 137. It had asked for call 149 (`mlock`), which AXIOM doesn't have,
  and 324 (`membarrier`), which it refuses. Nobody has looked whether these are the reason. Spec 119 says why it waits.
- **When memory runs out, the program that asks next is closed,** and that may be one that did nothing wrong: one that only writes to memory it has had all along, because `fork` promised it twice, or the
  server for Linux programs' windows. Closing the largest instead is spec 48. The watcher over services is spared.
- After memory was short, a program's files can be in memory twice: once with those that had them, once for the next. A `fork` after which both write everything takes about twice as long as before spec 26.
- With little memory left everything is slower: work that takes 4.7 s took 9.8 with 45 MB free and 17.9 with 30. It was so before spec 26 too, by the same amount: a program that maps a file of 40 MB
  again and again takes 0.3 s with much memory free and 1 s with 45 MB. The likely reason is that files are read again and again.
- While there is no room for the watcher over services, it is tried every 5 seconds, and its services don't run.
- All service files together may have 1 MB. Those beyond aren't used, and `services` says so.
- `fork` answers 12 when its page tables don't fit, which takes a program with thousands of pages far apart and little memory left.
- The picture viewer shows the first picture of a GIF only, and takes no notice of colour profiles, so a photo with a wide one looks a little pale. No WebP, SVG, HEIC, AVIF or TIFF. Its window can't be made larger (29), and nothing
  prints, copies or changes a picture. At most 16,384 dots on a side, 67 million in all, and files of 128 MB. Two viewers that open very large pictures at the same moment can both think that there is memory enough; then AXIOM ends one of them.
- A PNG of some 25 million dots or more that was written with zlib's smallest buffers can be cut at the end: at most 500,000 packed blocks are read, or a harmful file would take seconds. The viewer says that it isn't whole.
- An app made with the kit has one window of a fixed size (29), text boxes of one line, and AXIOM's own letters in one size. Files, Notes, Monitor and Settings are still in the kernel.
- Letters AXIOM hasn't drawn show an empty box: Chinese, Japanese, Korean, Arabic, Hebrew, emoji and others. Marks that a program sends after a letter
  (`e` and `´`, as macOS names files) are left out. Of letters outside ASCII only those on the chosen keyboard can be typed (ten to choose from), and none that takes two keys, such as `é` on a German one or `ê` on a French one (59). In Windows
  programs a font file that has them helps (30). Spec 59.
- Windows programs get AXIOM's lettering unless a font file has the name they ask for, and AXIOM has none of its own: a person puts them into `/home/fonts`. The desktop, Terminal and Notes don't use them. A font that a program adds is seen by that program alone.
  No PostScript outlines (most `.otf` files), no hinting, so small letters look softer than on Windows; no kerning, no colour, and of a variable font the standard shape. A program that asks for outlines themselves (`GetGlyphOutline` with 2 or 3) hears no. Text that they turn stands straight. Lines and blocks keep strokes of whole dots, so beside large letters they look thin.
  A dialog takes no notice of the font its template names. Notepad's first font is smaller than before, because it asks for that: 12 high, all of one width.
- Wine's WinHelp crashes at its start. In a dialog the first text box isn't selected,
  so typing adds to what is there, and a frame around a group shows as a button. When a dialog that doesn't hold its program up had the keys and closes, what is typed goes nowhere until a click. What is typed right after the Enter that closes a dialog, before it is gone, is lost. All seen on 2026-12-29, all older than that.
- In a program that reads whole lines (`cat`), Backspace clears one cell too many right after a letter has filled the last column. The line itself stays
  right. In AXIOM's shell the cursor can stand a row too high when the next thing at a row's edge is a mark that AXIOM leaves out. Seen on 2026-12-27.
- Old-style X11 text, drawn by AXIOM's X server and not by the program, still shows `?` for letters outside ASCII. Spec 30.
- BusyBox's own limits, the same on Linux: its `ls` shows `?` for letters past U+02FF (Greek, Cyrillic), and its `vi` takes every byte for a letter. bash and
  GNU `ls` get both right.
- Windows programs find no registry, names of mutexes and shared memory are ignored, `LockFile`
  always says yes, and `CoCreateInstance` and `ShellExecuteW` are missing. Specs 31 to 33.
- Sound only through QEMU's card. **Linux programs that know only PulseAudio or PipeWire are silent** (45), and so are Windows programs that use DirectSound, XAudio2 or WASAPI, which means most games; music in MIDI;
  `mciSendString`; and DOS programs that move the speaker themselves or want a Sound Blaster. No recording. No volume to set, except on this computer: ALSA's mixer finds nothing. A sound that Windows repeats over several pieces is played once.
- A Linux program from a package is heard with ALSA only when `libasound2-data` and `libasound2-plugins` are opened as well. Otherwise ALSA names the file it misses. Only ALSA's standard device plays: a program that is set to `hw:0`, `plughw:0` or `sysdefault`, or shows a list of sound cards, finds none.
- **Nobody has listened to it from inside a program that wasn't written here.** The tests read the file that QEMU writes.
- Sound comes about 60 ms late, a single `Beep` and the first note of the DOS speaker up to 120. `waveOutPause` can lose a few hundredths of a second when a program has very short parts (read, not measured). It may break off for a moment while a file grows past about 200 MB: it is copied in one go then (57 ms for 200 MB). So it does when a program reads 100 MB or more at once.
- Without a card, a program that has only very little sound ahead can take longer than its sound lasts. Windows programs with two or three parts of 23 ms take the right time; shorter parts (4 of 12 ms took 1.7 times as long before the last mends) and programs that write to `/dev/dsp` themselves weren't measured again.
- `PlaySound` plays no WAV files with 24 or 32 bits, and no packed ones. The DOS speaker can stay up to 300 ms late after this computer was busy, until the tune pauses.
- After Control+C a program is still heard for up to half a second, a Windows program for 200 ms.
- **The test `notes_asks_before_it_writes_over` fails on a very busy computer** (seen 2026-12-30, twice of two with 56 busy programs on 28 processors, and with the code of the day before too): Notes doesn't ask about changes after `z` and Alt+F4. The test types right after its clicks without waiting for a window, which may be all;
  whether a person can lose a key that way hasn't been looked for. `prctl_tells_the_truth` failed once in nine runs that day: two processes of `asks children` print without waiting for each other, and this computer's Linux printed them the other way round.
- **The ArtCraft launcher's window** (spec 46): it brings a title bar of its own and gets AXIOM's too, and "maximize" does nothing. Since 2026-12-31 it gets the 712 rows that are free and no longer lies behind the taskbar. Its libraries, Vulkan's and LLVM among
  them, add about 200 MB to the start-up disk of whoever adds it. Installed inside AXIOM from its package it would lack them. It asks for call 144 (`sched_setscheduler`), gets error 38 and goes on.
- **AniCraft** (46, stage 5): playing an animation takes 842 MB, on this computer's Linux too, because it keeps every picture it has drawn. With AXIOM's 1 GB it is closed for lack of memory then, and a window says so; what wasn't saved is lost. Its sound wasn't tried. Without KVM it can't be started from the launcher, which draws about once a second then and takes no press for a click that lasted longer than 0.8 seconds (on this computer's Linux too).
  Of the launcher's other apps none was tried inside AXIOM; PhotoCraft (239 MB) doesn't fit into 1 GB.
- **LibreOffice** (46, stage 6): AXIOM doesn't bring it along, and nothing in the menu starts it (the launcher is there since stage 8); a test's disk has its 350 MB and 142 MB of libraries. Impress, Draw, Base, Math, macros and printing on paper weren't tried. What it asks for and doesn't get, without harm so far: `/proc/self/mountinfo`, word about changed files (`inotify`), an icon theme (folders in its boxes have a stand-in), Java.
  It shows a title above the picture while it starts. What is typed before its window is ready is lost, on this computer's Linux too. Two starts at the same moment without a profile: one may say that it can't start.
- **Windows of X11 programs fit the screen, but only roughly:** steps and proportions that a program names are ignored, so a terminal can get part of a line, and one that says it must be larger than the screen still is. Windows programs aren't made to fit (`winrun` has limits of its own).
  One that is partly off the screen and grows and shrinks in turns comes back a little each time.
- **`a_hostile_program_cannot_reach_the_kernel` failed once** on 2026-12-31 beside busy runs of LibreOffice, and what it said wasn't kept. The same program passed 11 of 11 times right after, and 60 of 60 later with every processor busy. On 2027-01-02 it failed in four of six whole runs, both ways each time, because its 50 seconds were over; `others_go_on_when_many_end` did so in four of the six, twice beside Brave. It takes 32 to 45 seconds even beside little else, with the kernel from before 08, stage 1, as with the one after (`tests/axiom.rs` of both at the same moment passed, in 2,400 and 2,414 seconds for the 275 tests they share). So there is little room, but why some whole runs take 370 to 500 seconds and others 315 isn't known. `prctl_tells_the_truth` failed twice that day too, beside Brave: two of its programs write without waiting for each other, and on this computer's Linux they came in the other order.
- `windows_programs_show_text_in_the_size_they_ask_for` failed once on 2027-01-02 in a whole run beside Brave ("The window doesn't show Ägypt 1"). It passed every time after. The cause wasn't looked for.
- **32-bit programs**, left by stage 1 of 08:
  - A static one from elsewhere used to be refused with a reason. Now it starts and will most likely end at once, without one, because its C library asks for call 243. Stage 2 makes those run.
  - Unknown 32-bit numbers are only written down while a script runs, and the line about a call that a program's own filter ended doesn't say whose number it is.
  - `open` of a file over 2 GB without `O_LARGEFILE` is 75 on Linux (from memory). AXIOM opens it.
  - No test looks at the `i386` mark in traces, at filters kept over `exec` into a 32-bit program, at empty `fs` and `gs`, or at `Space::top` in `fork`, `mmap` and `mremap`, which no 32-bit program reaches yet. Without the comparison of `brk` with the stack no test fails.
  - `a_hostile_32_bit_program_gets_nowhere` expects 139 for `sysenter`. On a computer with an AMD it should be 132 (from memory).
- **Not explained:** with `AXIOM_READ_ALL=1`, five of 20 whole runs of `tests/axiom.rs` with `get-brave` had one failure on 2027-01-01, all within 45 minutes, and none of 15 without it. `a_hostile_program_cannot_leave_its_rooms` and `large_app_images_fit_or_say_so` didn't finish, `an_app_made_with_the_kit` was held up for more than 1.5 seconds (twice), and the sound of `dos_programs_can_do_what_they_like_to_the_speaker` ran dry. The last ten whole runs with it passed. Alone they passed too: the first 150 of 150 times, the second 91 of 91, the third 200 of 200; the last wasn't repeated alone. The computer had other work and 7 GB swapped out. Nothing that changed is known to touch them, and a cause wasn't found.
- **`nobody_waits_long_for_another` has a limit of two seconds that is too short for a busy computer:** with 16 at once and every processor busy beside them, 15 of 48 took 2.0 to 4.4 seconds for one large picture on 2026-12-31, and 14 of 48 with the code of the day before. Alone it takes a fraction of that.
- **Boxes for files that Linux programs ask for** (`file-box`, 46): they show all files, whatever kinds the program named, and begin in the program's working folder, which for an app from the launcher is `/home/Applications`. No folder and not several files can be chosen, and a question (`--question`) is refused with a sentence. Programs that know only D-Bus' portal get no box at all (116).
  An app that replaces a file may ask once more itself: AniCraft does.
- **No browser comes with AXIOM.** Brave was built, tested and taken out on 2027-01-01, until Brave Software has said yes ("Putting Brave back" in 46). The first start offers to fetch it ("Get Brave" there). Until somebody does, `xdg-open` says `Nothing here opens web pages yet.` and names `Get Brave`, and Files opens a page in Notes.
- **`Get Brave`** needs 2.5 GB of memory and a save disk made since 2027-01-01. A new version is found only at a start, not while AXIOM runs, and isn't installed by itself: browsers need their fixes within days. Nothing removes Brave yet but `rm -r /apps/brave` in Terminal (56). An update was tried with the made-up package, and with the real one only by hand for the memory it takes, not from one of Brave's versions to the next. Whether the licences on the public disc and the source beside it are all that is asked for, nobody who knows licences has looked at. Without KVM it wasn't tried.
- **Brave** (46), as it was until then: its *pages* are shut in. The browser itself, what draws with the graphics card, and what fetches from the network are not: they can do what any program in AXIOM can. It has to be started with `/axiom/as-person`, because it refuses to be user 0, which everybody is until 50; the menu, Files and `xdg-open` do that, a person who types its path in Terminal has to. No build of AXIOM that others got ever had it.
- **The full image** (46, stage 8) has only the launcher since Brave was taken out, and wasn't started by hand since. Whether it may be passed on hasn't been settled, and `builds/` refuses it. Not tried with Brave in it either: on a real PC, on a computer without KVM, a start with less than 1.5 GB (then pages stop with "Error code: 5"), and a real page in Brave after a click in the launcher, because the tests have no Internet: Brave came with the right address and said that it couldn't be reached.
  `xdg-open` takes web addresses, `.html` and `.pdf`. Anything else, such as `mailto:`, it refuses; where the program that asked was started from the desktop, its words go to a place that nobody sees. A link in Notes or Terminal can't be clicked.
  Small things the review found and left: `open` says that an app was started also when it was ended before it began, for lack of memory; with a thousand false apps under `/apps` the menu takes some 16 MB for a moment; `get.sh` gives a wrong reason on a file system without hard links.
  Our build has no keys for Brave's services, is of the kind `Static`, without `Release`'s protection against stolen control flow, and nothing renews it: `--apps` says when it is older than two weeks.
  What it contacts by itself, seen on 2026-12-31 in 48 seconds each with `https://example.com` open and after the first start's pages, where nothing was ticked: `go-updater.brave.com` (new versions of its parts), `dict.brave.com` (the English dictionary), `variations.brave.com` (settings that Brave gives out) and `static.ads.bravesoftware.com` (a public key of its ads). None of Brave's addresses for counting users or for its measurements was among them, nor after `Finish` on the last of those pages. Longer was not looked.
  The program of it that draws with the graphics card ends twice at the start, because the library for OpenGL (`libGL.so.1`) isn't on AXIOM's disk; then Brave draws without it.
  With 1 GB of memory and its files read at the start (from a CD, 491 MB) its window opens and its pages stop with "Error code: 5"; with 2 GB they come. It keeps nothing of what it fetched, because a kept file can't be mapped shared for writing (error 19). Its window is higher than the free space, like the launcher's. It fetches lists of what to block, tens of megabytes: on a save disk of 128 MB AXIOM said that it was full.
  30 tabs leave about 200 MB of 2,560 free. Films larger than 1280 by 720, and H.264, weren't tried.
  While a hint is up, such as the name of a picture, Brave's button in the bar loses its light: the desktop takes the hint for the window in front. The keys still go to Brave. An emoji on a page was an empty box (*guessed*: no typeface on the disk has it).
  A film of 1280 by 720 with 30 pictures a second loses about a sixth of them on a slow core (an i7-14700 at 4.2 GHz), measured on 2027-01-01. On a fast one it loses 3 to 113 of 1,800.
  Its sound has a hole now and then: in 5 of some 66 films one of 2 to 30 ms, and once the recording was 0.3 s too long. The card never ran dry, so Brave wrote too late (*guessed*). One of the five was before the place moved evenly. Whether there are more since isn't known: the films are too few to tell.
  A program that waits for its sound by epoll's edges, writes nothing when it is told of room, and lets its sound run out, may wait for ever: time alone makes room by the place, and that isn't told as new. None is known that does so.
  A file that is written bit by bit has room for up to twice its bytes in memory. With Brave's stored pages that was some 30 MB after ten minutes of pages from the Internet. In eight hours of Brave free memory fell from 800 MB in the second hour to 651 in the last, more slowly towards the end. That is 19% less, where a tenth may be, and the owner decided that it waits for 40. 84 of these 149 MB are files; what holds the other 65 isn't known.
  Its libraries for certificates are brought along only when they are on the computer that makes the disk. Each program that a browser starts can draw over the browser's window (not read it).
- **Names of files in the tests.** `temp` in `tests/common/mod.rs` makes a file's name of the process and a word, and several tests in `tests/axiom.rs` use the same word, such as `wait`, `told` and `full`. When two of them run at the same moment, they share a socket or a save disk, and both fail. It happened once, with `whose`, which is mended. The cure is a name for each test in `temp` itself.
- **A number opened only to name a file (`O_PATH`) can be read** in AXIOM; on Linux that is error 9. Found on 2026-12-30, older than that.
- **A Windows program whose first thread leaves with `ExitThread` loses text that C's functions still hold back,** such as `puts` into a file. Found on 2026-12-30, older than that.
- `mincore` (27) isn't there. Brave asks for it hundreds of times.
- `memfd_create` with 4 (large pages) is refused with 22, which is what programs expect where there are none.
- **`XKEYBOARD`, `RANDR`, `Present`:** nothing can be changed through them. Showing a picture with `Present` and waiting for the right moment aren't there (84). `_XKB_RULES_NAMES` isn't on the root window, so `setxkbmap -query` always says `us`. After a click into another window its program first hears of the shift keys as they
  were at the last key, and of the right ones before the next. GTK programs make `É` of `é` with Caps Lock on `fr`, Qt programs and the launcher don't.
- Of Linux programs made with Qt or GTK, only `kcalc`, `kdialog`, `zenity` and `yad` have run, and Brave, which brings its own. Larger ones will ask for more. Specs 46 and 66.
- One processor. No AVX.
- Everybody is user 0. Run inside AXIOM: `setuid(1000)` and `chown` answer 0 and change nothing, and
  a file with mode 000 opens. A service that gives up its rights is told that it has. Spec 50.
- Rooms (46, stage 4b) are what Chromium's sandbox needs and no more. A map has one line for one number. There are no rooms for mounts, names, messages, control groups or times (22), none can be entered from outside (`setns`, 38), and `chroot` leads only into an empty root (1): `bwrap` and containers don't work. Spec 89, stage 2.
  `/proc` shows a program in a process room only what lies in there, but under the outermost numbers. A program in a room that still has a terminal can read what is typed there and say who is in front, as on Linux.
  A program that shut itself in and kept a folder open from before can still go through that folder, as on Linux.
  What goes on outside can be counted from a room, though nobody there can be named or reached: how many programs there are (by its own limit of threads, and by how far the numbers of new files jump), and how many sockets are open. The 1,024 sockets of AXIOM are for all: a page's process that takes them all leaves none for others until it ends.
  `prctl(23)` says of each right that no program can have it, while `CapBnd` in `/proc/N/status` names them all, as a room gives them. Programs that hear a yes go on to give them up for good (24), which is refused.
- The numbers of sockets and pipes that `fstat` gives are pieces of addresses in the kernel. `getpriority` answers 0, of which the C library makes 20, and a clock that doesn't exist (99) is taken for one. `/proc/N/status` has no `Tgid` and no `NSpid`; `/proc/N/task/M/status` has. Run on 2026-12-30, older than that.
- Opening a terminal, a pipe or a socket by its number (`/proc/self/fd/N`) gives the same open file again, so what is asked for then, such as not to wait, is ignored. Linux opens a terminal and a pipe anew. Run on 2026-12-30, older than that.
- Two sockets of different kinds can't have the same name without a file (98); on Linux they can. Run on 2026-12-30, older than that.
  No filter asks another program for its answer (the listener), none is told to a tracer, and there is no strict mode: each is refused. What a filter only wants noted ("log") is let through and not noted.
  A filter written for Linux that names what is forbidden and lets the rest go doesn't cover AXIOM's own calls: with files and signals forbidden, a program could still read and set the clipboard. One that names what is allowed does.
- A child made with `CLONE_SIGHAND`, but not as a thread, has its own handlers. Linux shares them.
- Only the calls that `filters odd` asks were compared with Linux for bits nobody knows. Others may still ignore some.
- Without KVM, 300 programs that end at once keep all others waiting for 100 to 146 ms when they hand on their children, and for about 130 when each has 3,641 filters. `others_go_on_when_many_end` allows 100, so it fails there. Measured on 2026-12-30; the first was the same before stage 4a of spec 46.
- A program that said with `prctl` 4 that it isn't to be looked into still shows its open files and where its memory lies in `/proc`: everybody is user 0. The memory itself nobody gets to see. Spec 50.
- A program without a parent has 0 as its parent's number; on Linux that is 1. One that looks for 1 to find out that its parent has ended doesn't notice.
- `execveat` with an empty path starts the open file with that number (`fexecve`) only while it still has its name: one that was deleted or whose name another file has by now, and one from `memfd_create`, are 2. Linux starts them.
- One thread can't give another a name: writing to `/proc/self/task/N/comm` is refused (13). So is `/proc/N/comm`; Linux takes both.
- No inotify (watching folders) or io_uring.
- What a program used is counted as its own time only: the kernel's time isn't told apart, so `sys` is always 0 in `time` (24).
- **Every program can read and replace what is on the clipboard**, also one in the background, and nobody is told. Spec 51. Don't leave a password there: `clip < /dev/null` empties it.
- The clipboard holds text only, up to 1 MB. A Windows program keeps other formats to itself, and X11 programs give them only to each other.
- X11 programs and the clipboard: what is only selected there (`PRIMARY`) stays among X11 programs, so `xclip` needs `-selection clipboard`, and nothing copied in `xedit` or other programs made with Xaw
  reaches the rest of AXIOM. The middle mouse button never reaches a window, so what is selected can be pasted only with Shift+Insert. `xclip -loops 1` is used up by the server's own question. A program
  that says nothing for 5 seconds has copied nothing. A button "Paste" may stay grey until something happens in an X11 window, because nothing wakes the server when somebody else copies.
- A password keeper that empties the clipboard as it closes a window does so only if it marks its passwords, as KeePassXC is said to do. Otherwise the text stays.
- In AXIOM's prompt a pasted text of several lines becomes one line. A program can print the sign for marked pastes at its own prompt, for example from a file that sets the prompt up, and then nobody
  asks before its lines run. A paste that comes between the moment the shell has read
  Enter and the one in which it says that it reads no more could still reach the next program without a question: found by reading, never seen.
- The box for files shows all files, whatever kind the program asks for, and gives one file. It can't make a folder.
  A program can draw a window that looks like it, which gains nothing until programs may read less than everything (51).
- Text boxes of Windows programs have no Control+Z, and no menu with the right button.
- `__CxxFrameHandler3` and `__CxxFrameHandler4` in `winrun/crt.rs` are stubs, so programs that
  need the Visual C++ runtime DLLs for exceptions fail. Statically linked ones work through
  `seh.rs`.
- **Local time: what is missing.** From an ISO the clock shows UTC until somebody chooses a zone in Settings; nothing asks at the first start. Choosing one there replaces a file of one's own in `/etc/localtime` for good.
  The zone files are those of the computer that made the disk. Windows and DOS programs don't heed `TZ`. A Windows program that works out summer time by itself is wrong for Gaza, Hebron and Morocco, whose changes follow no yearly rule.
- The time in `last-start.txt` and in the logs of services is UTC. The loader ignores the time zone the firmware gives, so on a PC whose clock runs on local time everything would be hours off. Spec 97.
- After a stack overflow in the kernel the reason is shown and kept, but not which functions led there.
- Only QEMU has been tried. A real PC would need drivers for its disk and USB. None exists. The ISO has a partition table that a PC's
  firmware can find on a stick; no PC has tried it. The goal is now a main OS on real PCs (`docs/MAIN_OS.md`), one PC
  family first. Specs 37 to 45.
- The kernel's address checks were hardened after one security review and are tested by
  `attack`. That review did not cover every system call. Run trusted programs only.

## What to build next

In the order the last handoff gave, most valuable first. Each has a spec to build from:

1. 32-bit programs, stage 2: real static Linux ones, such as BusyBox. `docs/specs/08-32-bit.md`
2. `vcruntime140` and `msvcp140` (C++ exceptions through the runtime DLLs).
   `docs/specs/09-vc-runtime.md`
3. Sound for Linux programs that know only PulseAudio, and in real PCs: `docs/specs/45-sound-camera-bluetooth.md`

`docs/specs/23-file-truth.md`, and stage 1 of `docs/specs/28-files-and-notes.md`, which together stop files and text from
being lost, are built.
`docs/ROADMAP.md` gives the full list of 119 parts, what each needs first, and what was put
off and why. Parts 01 (devices), 02 (waiting), 03 (local sockets), 04 (one program as the terminal of another), 05
(files that last), 06 (networking), 07 (Linux programs with windows), 10 (sound), 13 (the clipboard, selecting, boxes for files), 14 (settings: time zone, clock, keyboard), 21 (testing and diagnosis), 22 (call tracing), 23 (file calls), 24 (stopping programs, limits, timers), 26 (memory shared until written), 27 (the start-up disk read as needed), 30 (letters, sizes and font files) and 35 (the picture viewer and the kit for apps) are built, and so is 19 (packages and AppImages).
Of 63 (services) all but users of their own, what else is in stage 4, and stage 5 is built, and of 49 (cryptography) all but the keeper of secrets, registers in the kernel and somebody else's look. The other 100 are not. Parts 37 to 119 are what a main OS needs, in three gates: techies, everyone, companies, and parts 83 to 96 in a gate
beside them for people who play games. **No game has been played in AXIOM yet.** `docs/MAIN_OS.md` has the checks
for each gate. None of the gates has passed. Two checks of gate 1 pass in QEMU: the nightly job (`a_job_runs_after_a_night_off`), and that
secrets can't be guessed (`tests/crypto.rs`, `random_numbers_have_sources`, `waits_for_numbers`), as far as tests can show that.

The owner's goal is every kind of program except, for now, macOS and Android. Most of that is
still ahead.

## Loose ends in the repository

- `craft.json` records the stack as "Rust + egui (eframe)". The code uses neither.
- Cargo doesn't know of `system/dos/com.ld`, as it didn't of the kernel's `link.ld` until 2026-12-29: after a change to it alone, touch `system/dos/src` too. Read in `build.rs`, not tried.
- The owner prefers that decisions are made and stated plainly, so that they can be changed,
  over being asked about each one.
