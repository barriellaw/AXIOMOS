# 115. The same Linux libraries on every disc

**Status:** Not built.
**Needs first:** nothing.
**Needed by:** 62.

## Why

Linux programs need shared libraries, and AXIOM takes them from whichever computer builds the disc: `add_libraries` in `src/image.rs` reads `/lib/x86_64-linux-gnu` and its like there. So do the time zones (`add_zones`), what C libraries know of letters, the font, the files for GTK (`add_gtk`), and BusyBox (`build.rs`).

- **Two people who build the same commit get different discs.** Gate 3 asks for the same bytes ([62](62-releases.md), stage 2), and 62 doesn't mention libraries.
- Nobody decided which versions go out. A flaw in `libexpat` is mended on a disc when the builder happened to update their computer, and nobody can say of an older disc what is in it but by its `details.md`.
- On a computer that isn't a Debian or Ubuntu, `cargo run -- --packages` can't answer, so `save-build.sh` doesn't run there.

## In scope

- A list in the repository: each package with its version and sum. Getting them, taking the libraries out of them, and a disc whose files from other people all come from it. A way to renew the list, and to hear of known flaws.

## Out of scope

- Building libraries from their source. It would take hours and a compiler for each. The source goes along as today (`save-build.sh`).
- The same bytes for AXIOM's own programs, and dates in the image: 62, stage 2. **These programs hold parts of the builder's C library** (`+crt-static` in `build.rs`). Until 62 fixes its version, `details.md` names it and where its source is, beside BusyBox's.
- Updating libraries on a computer that runs AXIOM: 53. Packages that a person installs there: 19, 56.
- Programs in `/programs` from this computer, and the tests that use them. They need the libraries they were made with, so those go on coming from here, and `--add` with a disc from the list can only bring what the list has libraries for.
- Support files of 11: whoever builds 11 takes them through `From`, or leaves them out of a disc from the list.
- Brave and LibreOffice themselves: 46.

## Design

**Ubuntu's own packages, unchanged, by version and sum.** It is what the discs have today, from the one release for which they were tried (24.04). Turned down: keeping the libraries in this repository, because they are some 100 MB, are other people's under the LGPL and others, and grow for good; and a container with a fixed system, because every builder would need the same tool and the trust in whoever made it.

**One disc, one source.** Either every library is from the list or every one is from this computer. A mixture starts and then fails in odd ways: a program of a newer system needs that system's C library, and the plugins of GTK must fit GTK to the version.

**The list for what is passed on, this computer for what is tried.** `--iso` takes the list, all else this computer, unless somebody says otherwise. So an agent without a network builds and tests as before.

**Getting is a step of its own.** `build.rs` and `cargo test` never use the network. What was got is kept, and checked again each time it is used.

## Where it goes

| File | Change |
|---|---|
| `system/libraries/packages.tsv` | **new**. The list |
| `system/libraries/files.tsv` | **new**. Every file that the list gives a disc, with its sum |
| `system/libraries/renew.py` | **new**. Makes both anew, beside `system/certs/renew.py` in kind |
| `system/libraries/ubuntu.gpg` | **new**. The public keys with which Ubuntu signs its lists, and in a comment file beside it where they come from |
| `src/libraries.rs` | **new**. Reads the list, gets packages, unpacks them |
| `src/image.rs` | `From`; `add_libraries`, `add_zones`, `add_gtk`, `add_licences`, `browser_libraries` and `packages` take it; `busybox_of`, for BusyBox from the list |
| `src/main.rs`, `src/lib.rs` | `--libraries`; `gather`, `make_disk_with`, `make_iso_with` and `browser` take `From`; `make_disk` and `make_iso` stay with `Here` |
| `tests/apps.rs`, `tests/axiom.rs`, `tests/axiom/get_brave.rs` | Their calls of those functions say `Here`. `the_flag_says_what_it_cannot_do` and `a_normal_disk_offers_brave` start the workshop with `--iso`: they get `--libraries here`, or an offline `cargo test` fails |
| `.github/workflows/test.yml` | Gets the packages before the tests and keeps them |
| `save-build.sh` | Uses the list; asks the workshop for the packages as today |
| `system/userland/src/squeeze.rs`, `system/userland/src/bin/unpack/boxes.rs` | Nothing. `src/libraries.rs` compiles them in by `#[path]`, as `tests/squeeze.rs` does |
| `tests/libraries.rs` | **new** |
| `docs/BUILD_AND_TEST.md`, `AGENTS.md` | How to get and renew them; the new files. The sentence "Libraries that an app's programs need come from this computer" gets "but for a disc from the list" |

## Contracts

### `packages.tsv`

One line for each package, sorted by name, with tabs: name, version, `amd64` or `all`, source package, source version, bytes of the `.deb`, its SHA-256. Lines that begin with `#` say what the list is for and when it was made.

```
libexpat1	2.6.1-2build1	amd64	expat	2.6.1-2build1	86992	<64 digits>
```

- **Names:** `[a-z0-9][a-z0-9+.-]*`. Versions: `[0-9][A-Za-z0-9.+~:-]*`. They become parts of an address and of a file's name, so anything else ends the build with the line's number. Everything in a version up to and including the `:` is left out of the file's name, as Ubuntu does and as `source_of` in `save-build.sh` does.
- At most 400 lines, 300 MB for one package, 2 GB for all.
- What is in it: whatever `browser_libraries` and the programs of `apps/` ask for (`needed`), what those load by name (the rules in `add_libraries`), `libc-bin`, `tzdata`, `busybox-static`, `fonts-dejavu-core`, `base-files` for the common licences, `gcc-14-base`, to which the licence of `libgcc-s1` is a link, and for the three tools below `shared-mime-info`, `libglib2.0-0t64`, `libgdk-pixbuf-2.0-0` and what those need (`libxml2`, `libicu74`, `liblzma5`, `libstdc++6`), and `librsvg2-common` with its needs, for SVG. `tzdata-legacy` isn't: names such as `US/Eastern` are missing on a disc from the list, and `docs/STATUS.md` says so. On 2026-12-31 a public disc had libraries of 93 packages (46).

### Getting them

`cargo run -- --libraries get` gets what is missing into `target/libraries/debs/`, four at a time, from `https://launchpad.net/ubuntu/+archive/primary/+files/<name>_<version>_<kind>.deb`. Launchpad keeps old versions; `archive.ubuntu.com` takes them away (both tried on 2027-01-01). It uses `curl` with `--proto '=https' --proto-redir '=https'`, as `save-build.sh` does.

- A file is written as `<sum>.new` and gets its name `<sum>.deb` only when size and sum are right. A wrong one is deleted: `libexpat1 2.6.1-2build1 arrived damaged, or isn't what the list says. Nothing of it was used.`
- No option skips the sum, and no variable names another address.
- Each package is checked against its sum **every time it is read,** not only when it arrives.

### Unpacking

Into memory, not onto the disk: `src/libraries.rs` opens each `.deb` with `boxes` and `squeeze` and keeps one table from path to contents, kind and package. **Nothing in a package is run or obeyed:** its scripts aren't read. A path with `..`, a device, or a file that two packages have with different contents is an error that names both.

`From` in `src/image.rs` says where files come from:

```rust
/// Where a disc's files of other people come from.
pub enum From { /** this computer */ Here, /** the list */ List(Tree) }
impl From {
    fn read(&self, at: &str) -> Option<Vec<u8>>
    /// Follows links, in the table as on a disk: at most 40, and never out of it.
    fn real(&self, at: &str) -> Option<String>
    fn names(&self, dir: &str) -> Vec<String>
    fn package(&self, at: &str) -> Option<Package>
}
```

Whatever in `src/image.rs` reads a file of this computer's system with `fs::read`, `canonicalize`, `read_dir` or `read_link` asks that instead. Not so what belongs to the builder: `add_tree` and `add_folder` (the repository, `--add`) and the folder in which `made` works. `/lib`, `/lib64`, `/bin` and `/sbin` are links to their like under `/usr` in the table, as in every Ubuntu of today. `base-files` brings these links. Another package may have a *folder* of that name, as `busybox-static` has `/bin`: what is in it goes under `/usr`. A link that leads elsewhere, or a file with that name, is an error. **Under `List` nothing is read from this computer's folders at all.** `add_libraries` returns an `io::Result`. A library that a program or another library names itself (`DT_NEEDED`), or a program's loader, and that neither the list nor the app's own folder has, is an error, never a file from here. What is only looked for stays as it is today, left out without a word: the two names in `DRIVER`, and the rules for what is loaded by name. `browser` in `src/main.rs` makes a sentence of an error and goes on without Brave's part; under `List` it ends the run instead.

```
These libraries aren't in system/libraries/packages.tsv: libfoo.so.2 (for /programs/foo).
A disc for others takes none from this computer. To try it here: --libraries here
```

### The three tools

`mime.cache`, `gschemas.compiled` and the list of picture readers are made by programs, and a newer one may write other bytes. So those of the list are used: their packages' files and what they need are laid out in a folder of the run's own under `target/libraries/`, and each is started as

```
<folder>/lib64/ld-linux-x86-64.so.2 --library-path <folder>/usr/lib/x86_64-linux-gnu <folder>/usr/bin/update-mime-database <input>
```

with `--inhibit-cache` before `--library-path`, and no variables but `LC_ALL=C`, `HOME` and `XDG_DATA_DIRS`, both the folder, and `PKGSYSTEM_ENABLE_FSYNC=0`. **The loader takes a library that the folder lacks from this computer, without a word, with that option too:** it goes on to look in the folders built into it (tried). So before a tool starts, all that it, and the SVG reader, name as needed, and what those need, has to be in the folder, or the run ends with the missing name. Without `--inhibit-cache` it looks in one more place; without the last one `update-mime-database` needs seconds for what takes none. `gdk-pixbuf-query-loaders` gets each reader's path as its argument: without one it lists this computer's. That works on any Linux for this processor, whatever its C library. Tried with this computer's own on 2027-01-01: two runs in two folders gave the same bytes for `mime.cache` (157,560) and `gschemas.compiled` (4,712). `gdk-pixbuf-query-loaders` writes the folder's path in front of each reader's, which has to be taken off; `svg_lines` in `src/image.rs` reads the rest as today.

Besides these three only BusyBox from the list runs on the builder's computer, with `--list`.

### BusyBox

`build.rs` goes on putting this computer's on the disk, so nothing changes for the tests and for `here`. Under `List`, `busybox_of` puts that of `busybox-static` in its place, and for the links the names that it gives itself. First every line of `/axiom/links` that leads to `/bin/busybox` is taken out: `build.rs` wrote those of the builder's own, which may know other names. **The new lines come before all others,** whether the builder has a BusyBox or not: `system/kernel/src/fs.rs` keeps the first line for a name, and behind AXIOM's own `/bin/sh` would become another program.

It has the C library in it, which is under the LGPL. `save-build.sh` says today from what source, by asking `dpkg` for `Built-Using`. Under `List` that field is read from the package's own `control`, by a few lines in `src/libraries.rs`; `boxes::control` doesn't give it. The script gets it from `--packages --libraries list`, whose last line is then `busybox-static`, with `Built-Using` as a fifth field. Every place in `save-build.sh` that looks for the builder's BusyBox goes by that line: the source to store, the line in `details.md`, and the check that it runs. Otherwise a disc goes out with the list's BusyBox and the source of another, or none.

### `--libraries`

| | Does |
|---|---|
| `--libraries get` | Gets what is missing, says how much it is first, and ends |
| `--libraries list`, `--libraries here` | Where this disc's come from. Without it: `list` with `--iso`, otherwise `here` |
| `--libraries sums` | Prints `files.tsv` as it would be now, and ends |

`--iso` without the packages ends with: `The libraries for a disc aren't here yet: 93 packages, 61 MB. Get them with: cargo run -- --libraries get` (with the numbers from the list). `--libraries get` and `sums` take `--list FILE`, for a list that isn't in its place yet; `--iso` and `--disk` refuse that. `--packages` answers for the same source as the disc: `save-build.sh` calls it with `--libraries list`.

`/axiom/build.txt` and `BUILD.TXT` on the disc, and `details.md` of a saved build, say `Libraries: from the list of <date>` or `Libraries: from the computer that made this disc`. `src/main.rs` adds the line to what it hands `make_iso_with`, which stays as it is: `tests/iso.rs` compares that text. `save-build.sh` refuses the second. It builds in `target/iso-source`, which has a `target` of its own, so right after its `cargo build`, before it asks for `--packages`, it links `target/libraries/debs` there and runs `--libraries get` with that commit's own list.

### `files.tsv`

Path, SHA-256 or `-> <where a link leads>`, package, sorted by path. What a disc gets follows from the programs on it, and the launcher isn't in git, so this is a disc of its own, always the same: all that `browser_libraries`, `add_zones`, `add_gtk`, `add_licences` and BusyBox bring, made files too; `C.utf8`, which today comes only when `/axiom/shell` is on the disk; and the libraries for a fixed list of names in `src/libraries.rs` (`LAUNCHER`), which are what the launcher's program asks for, with what the rules for loading by name add for it, Vulkan's driver and its `.json` among them. **Nothing that the builder compiles is in it,** such as `/axiom/get-brave`, which `browser(true)` brings too. A made file names the package it was made from. A test compares `LAUNCHER` with the real program when it is there. It is the proof: whoever runs `--libraries sums` gets the same bytes or a line that differs. `tests/libraries.rs` compares them when the packages are there.

### Renewing

`system/libraries/renew.py` with no argument: reads `InRelease` of `noble`, `noble-updates` and `noble-security`, checks the signature with `gpgv` and only the keys in `ubuntu.gpg`, then `Packages.xz` by the sum in it, and writes the newest version of each package of the list. **Date, suite and sums are read only from what `gpgv --output -` gives back,** and `Suite` has to be the one that was asked for: `gpgv` calls a file good that has other text in front of the signed part (tried with a false sum there). `universe` is read too, for `libasound2-plugins`. It compares versions by Debian's rules, `~` included, in a function of its own, because `dpkg` isn't everywhere. What a package newly needs (`Depends`) isn't added by itself: the script names it, and whoever runs it decides.

- It shows the difference (`libexpat1 2.6.1-2build1 -> 2.6.1-2ubuntu0.3`) and writes both files only with `--write`: it puts the new list into `target/libraries/new.tsv`, runs `cargo run -- --libraries get --list` and `sums --list` with it, and moves both into place when that went well. (In stage 1 there is no `files.tsv` yet, and it leaves `sums` out.)
- **An old answer is refused:** the head of `packages.tsv` has the date of each of the three `InRelease`, and none may lie before its own of last time. That of `noble` itself never changes again.
- `renew.py --flaws` prints each package for which `noble-security` has a newer version, and ends with 1 if there are any. A release asks that (62); tests don't, or they would turn red by themselves one morning.

After a renewal the whole `cargo test` runs, and the checks by hand of 46 on a disc with `--libraries list`. The commit says what changed.

## Stages

1. **The list and the getting.** `packages.tsv`, for which a disc of today gives only the names, and Ubuntu's signed lists versions and sums; `renew.py`, `--libraries get`, and the reading of packages, compared with what this computer has installed in the same version.
2. **A disc from it.** `From`, the three tools, BusyBox (`busybox_of`), `--iso`, `files.tsv`.
3. **Saved builds.** `save-build.sh`, with the source of the list's BusyBox, and the sentences in `details.md`.

## Done when

- On two computers, one of which isn't a Debian or Ubuntu, `cargo run -- --libraries sums` prints the same, and it is `files.tsv`.
- A disc made there starts, Brave is installed on it with `Get Brave` and opens a page, and the launcher starts.
- `strace -f -e trace=file` of the workshop during `--iso` shows no file opened under `/usr/lib`, `/usr/share` or `/etc` but by the workshop's own loader, by `curl` and by `sha256sum`, with which `src/apps.rs` already makes its sums and `src/libraries.rs` does too; and `/etc/ld.so.preload`, for which every loader looks.

## Tests

`tests/libraries.rs`, without QEMU and without a network:

- Lies in `packages.tsv`: a name with `/`, `..`, a space; two lines for one package; a sum of 63 digits; a size that is wrong; a `#` in the middle; 401 lines.
- With small packages made by the test (`tar_of` in `tests/common/mod.rs` and its like for `.deb`): links in a circle, out of the tree, over `/lib`; two packages with one path, the same and different contents; a file cut short; one byte changed after it was got, which is noticed when it is read again. Nothing is left behind in `target/libraries`. A tool's folder without one of its libraries ends the run with that name, also on a computer that has it.
- `renew.py`, with a signed file of the test's own and its key: text before and after the signed part counts for nothing, and another `Suite` is refused.
- `List` never reads from here: a tree that lacks a library which this computer has gives the sentence, with the right name.
- With the packages there: `files.tsv` is what comes out. Otherwise `SKIPPED`; GitHub gets them in a step before the tests and keeps them by the sum of `packages.tsv`.
- In QEMU, `a_disc_from_the_list`, with the packages there: AXIOM starts from a disc made with `list`, and `update-mime-database` of the list itself runs in it, which needs the C library, GLib and libxml2. `/bin/sh` is BusyBox. It never falls back to `here`: without the packages it says `SKIPPED`.
- No `attack` step: the kernel doesn't change.

## Open questions

- Which Ubuntu? Default: 24.04, which gets fixes until 2029. Moving to the next one is a renewal with more to check.
- Should tests take the list too? Default: no. Their programs are this computer's.
- Should `cargo run`, the window, take the list when the packages are there? Default: no. What a person sees there should be what the tests see.
- A place of our own for the packages, in case Launchpad goes away? Default: not yet. Each release keeps the source, and 82 asks for what a stranger needs; it can add the `.deb` files to that.

## Documents to write from

- `deb(5)`; "Debian Policy Manual", chapter 5, for names and versions; `gpgv(1)`.
- The Debian wiki, "DebianRepository/Format", for `InRelease` and `Packages`.
- `ld.so(8)`, "--library-path". [19, packages](19-packages.md), for what `boxes` reads and refuses.
- [46](46-browser-and-office.md), "Get Brave" and stages 6 and 8, for which libraries and files go along and why.
- **Not confirmed:** whether Launchpad keeps every version for good, and limits how much one computer may fetch. Look at its help pages before GitHub's runs use it each time.
