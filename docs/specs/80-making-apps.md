# 80. Making apps for AXIOM

**Status:** Not built.
**Needs first:** 35, 56; 62 for the promise; 51 for `ask`.
**Needed by:** none.

## Why

A system is used for its programs. AXIOM runs those made for others, and 35 gives its own authors a
kit. But 35 leaves out "a kit in C or for programs written elsewhere", and 56 covers handing in an
app that is finished. **Someone with an idea and a Linux laptop has no page that tells them how to
begin, no way to see their app in AXIOM without learning to build AXIOM, and no list of what will
still be there next year.**

## In scope

- From nothing to a window in AXIOM in ten minutes, on a computer with Linux.
- One command that runs an app in AXIOM, and one that tests it as the store will.
- What an app may rely on.

## Out of scope

- The store and who gets in: 56. The recipe's lines: 46. The kit itself: 35.
- Making apps inside AXIOM: 47 brings the compilers; the same commands then work there.
- An editor or a way to draw windows by dragging. Selling apps.
- A kit for C, Python or others. See open questions.

## Design

**An ordinary Linux program is the first-class way.** It runs elsewhere too, its author knows how,
and AXIOM needs no favours. Asking for a program written for AXIOM only would get few of them. What
AXIOM adds (permissions, notices, the file box) is reached by the ways Linux programs already use.

**The kit is for small apps that want to look at home here.** It is Rust, and AXIOM's own apps are its
test.

**Running it must not need AXIOM's source.** The author downloads one program and one image. The
"workshop" (`src/`) already packs disks and starts QEMU, so the tool is that, with fewer words.

**A list of promises that is short.** It says what to build on. 62 promises more, that what ran goes
on running, but nobody can test what nobody has written down: what isn't on the list may break
unnoticed, and is then mended as a flaw. A long list would tie AXIOM's hands; none would make every
app a gamble.

## Where it goes

| File | Change |
|---|---|
| `docs/MAKING_APPS.md` | **new**. The page. Each command on it is run by a test |
| `docs/APP_PROMISES.md` | **new**. What an app may rely on |
| `tools/axiom-app/` | **new**. `axiom-app`: `new`, `run`, `test`, `pack`. A crate of its own, outside the workspace: the host crate's `build.rs` builds all of AXIOM, and `src/lib.rs` looks for it in a build folder |
| `src/image.rs` | Made usable by both: it takes no path of the build. `tools/axiom-app` includes the file |
| `system/kernel/src/dev.rs` | Developer mode: what QEMU hands over, below |
| `system/userland/src/bin/apps.rs` | From 56. Takes an app from the second disk in developer mode only |
| `apps/templates/linux/` | **new**. A small window in C with X11 |
| `apps/templates/kit/` | **new**. 30 lines with the kit |
| `apps/templates/terminal/` | **new**. A program for the terminal, in Rust |
| `system/userland/src/kit/` | From 35. Made into a crate of its own that others can name |
| `tests/making_apps.rs` | **new**. |

## Contracts

### `axiom-app`

| Command | Does |
|---|---|
| `axiom-app new NAME [--kit, --terminal]` | A folder with a program that runs, `recipe.toml` and a test |
| `axiom-app run [PATH]` | Builds it if there is a `Cargo.toml` or `Makefile`, starts AXIOM in a window with it **installed as an app**, and opens it. What it prints comes to this terminal |
| `axiom-app run --again` | The same AXIOM, still open: puts the new build in, in under 3 seconds. In developer mode `apps` fetches it from this computer over QEMU's own network, from the address and with the one-time word that QEMU handed over |
| `axiom-app test` | Without a window: 56's checks and the app's own `test.expect` (`docs/BUILD_AND_TEST.md`) |
| `axiom-app pack` | What `apps/` wants: the packed file, its sum, the recipe with it filled in |

- It fetches the newest `axiom.iso` once, checks its signature (49, purpose 1), and keeps it in
  `~/.cache/axiom`. `--image FILE` for one's own. Until 53 signs releases: the sum on the website,
  and it says so.
- **How an app gets in without the store.** The image is signed and isn't changed. `axiom-app` makes
  a second, small disk (FAT32) with the packed app, its recipe and `allow`, the answers of
  `--allow`.
- **Developer mode** is on only if QEMU hands over `opt/org.getaxiomos/developer` (its `fw_cfg`
  device), which only whoever starts the virtual computer can do. No disk, file or program can turn
  it on, and on a real PC it doesn't exist. Then `apps` treats the recipe on that disk as if it were
  in the signed list, the app's number comes from the **recipe's name** and not from the file's sum,
  so a new build keeps its home and its answers, and `allow` is read. The taskbar shows `Developer
  mode`.
- `run` keeps the app's files from one time to the next in `.axiom/` beside the source; `--fresh` starts
  without. It never touches `axiom-data.img`.
- **As the person will have it:** a home of its own and no permissions, with 51's questions. So the
  author sees them first. `--allow camera,files` answers them beforehand, and `test` doesn't have
  it.
- Libraries an app needs and doesn't bring are named, not silently copied from this computer: `Your
  app needs libfoo.so.3, which AXIOM doesn't have. Put it in the app, in lib/.` An app is started
  with `LD_LIBRARY_PATH` on its own `lib/`. `glibc` and the X11 libraries come with AXIOM's image,
  one named version for each release: today `build.rs` copies them from whatever computer builds it,
  so stage 3 pins them first.
- Calls the app asked for and didn't get, and those that were told yes and did nothing, are listed
  at the end (21). `Your app asked for 3 things AXIOM doesn't have. It may still work.`
- Needs `qemu-system-x86_64` and its firmware, and says how to get them on Debian, Fedora and Arch. On
  Windows and macOS: not yet.
- Every message says what to do next.

### What `test` checks

1. The recipe can be read, and nothing in it is missing.
2. It starts, and a window or its text is there within 10 seconds. A picture is kept.
3. When the window's cross is pressed it ends, or opens a new window, within 5 seconds.
4. With every permission refused it says so in words and doesn't crash.
5. It writes only in its home.
6. Text at 200% (58) and in "strong contrast": a picture of each, to be looked at. An ordinary X11
   program needn't follow 58 and doesn't fail here.
7. `test.expect`, if there is one.

Answer 0 or 1, one line each, `ok` or what is wrong. The store runs the same command (56), **so what
fails there fails here first.** 56 asks for more than a machine can say: licence, the maker's
address, two people who have read it. The two that need eyes are marked `look:`.

### `docs/APP_PROMISES.md`

| Promised (62's rules hold) | Not promised |
|---|---|
| Linux system calls listed as working, with the errors they give | Calling numbers from `0xA000` up yourself. They stay as they are (62), but the kit is the way to them |
| `glibc` of at least the version named, X11, and the X extensions named there | Where AXIOM keeps its own files; what is under `/axiom` |
| `$HOME`, `$XDG_*`, `$LANG`, `/tmp`, and that `$HOME` is the app's own | That other apps or their files can be seen |
| The file box and light or dark through the "desktop portal", notices through `org.freedesktop.Notifications` (57), both on D-Bus | Its look, the place of windows |
| Lines of a recipe | How the store works inside |
| The kit's functions, by the version in `Cargo.toml` | Its pictures dot by dot |

- Each row has the version it is true from and the test that keeps it. **A row without a test isn't
  allowed in.** A test reads the page and looks for each name.
- The page is written from what has run (`docs/STATUS.md`), so at first it is short.

### The page

`docs/MAKING_APPS.md`, in this order: a window in ten minutes; what a person sees of an app; asking
for things; saving files; words (short, plain, 59's sentences); working for everyone (58); testing;
handing it in; when it doesn't work. Each part ends with a command that shows it. No part supposes
that another was read.

## Stages

1. **`axiom-app run`** for a program that exists, from the image and a second disk, in developer mode.
2. **`new` with the Linux and terminal templates,** and the page's first half.
3. **`APP_PROMISES.md` with its test.**
4. **`test` and `pack`,** and the store using them.
5. **The kit as a crate,** with its template.
6. **Three people** who never worked on AXIOM make an app each, from the page alone. What they had
   to ask goes into the page.

## Done when

- Someone who knows Linux and not AXIOM has a changed window in AXIOM within 10 minutes of opening the
  page, from an empty folder.
- An app made in stage 6 is in the store with the mark `Works`, handed in by its author.
- An app built against one version runs unchanged on the next Regular one (`tests/kept/`, 62).

## Tests

- `the_page_is_true`: takes every command between ``` marks in `docs/MAKING_APPS.md`, runs them in
  an empty folder in order, and looks for the lines the page shows.
- `every_promise_has_a_test`: names in `docs/APP_PROMISES.md` against the test files.
- `each_template_starts`: `new`, `test`, for all three.
- `tests/making_apps.rs`: a recipe with each line missing or wrong; an app that never opens a
  window, one that doesn't close, one that writes outside its home. Each gives its own message.
- An image with a wrong signature isn't started.
- `attack`: the second disk without developer mode: nothing is taken from it. A program that asks
  for `--again`'s address with another word.

## Open questions

- Kits for other languages? Default: no. GTK, Qt and Electron already are, once 07 and 46 run them. Ask
  again if ten people ask for the same one.
- Where does `axiom-app` come from? Default: a release on GitHub, and `cargo install` from the
  repository. Publishing the kit on crates.io is the owner's decision; until then by address in
  `Cargo.toml`.
- Which licence have the templates? Default: "do what you like" (0BSD), so that nobody's app carries
  ours. AXIOM itself is Apache-2.0.
- Making Windows programs for AXIOM? Default: no page of its own; one paragraph: make it for
  Windows, and try it with `axiom-app run PROGRAM.exe`.

## Documents to write from

- `docs/BUILD_AND_TEST.md`, `docs/EXTENDING.md`, and specs 35, 46, 51 and 56.
- The XDG Desktop Portal documentation, flatpak.github.io. The XDG Base Directory specification.
- The Diátaxis pages (diataxis.fr) on the difference between a lesson and a reference.
