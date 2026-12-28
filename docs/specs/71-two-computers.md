# 71. The same files on two computers

**Status:** Not built.
**Needs first:** 40, 44, 63; 02, stage 4 (watching folders); 51 for its rights.
**Needed by:** none.

## Why

54 leaves it out twice: "Keeping two computers the same all the time" and "Photos on two computers?
... A later spec, if people ask." They will: someone with a laptop and a PC, or who tries AXIOM
beside the Windows they still use, has this from other systems by signing in. Without it people
mail files to themselves, and one day the older one wins.

## In scope

- Chosen folders kept the same on two or more computers a person owns, directly between them.
- With Windows, Linux and Android at the other end too, since few people have two AXIOMs.
- Two changes to one file: both kept, and easy to settle.

## Out of scope

- A cloud run by AXIOM's makers. Files on others' clouds: their page in Brave, or their app.
- Backup: 54. **A copy that follows every change follows a mistake too,** and the page says so.
- Several people writing in one document at once. Settings: `setup` files (72) can lie in such a
  folder. Passwords: only as the sealed file of 67.

## Design

**Syncthing, unchanged, with AXIOM's own page in front.** It is made for exactly this, its protocol
is published, and it exists for the other systems a person has. Writing our own was turned down:
both ends would have to be AXIOM, and keeping files the same without ever losing one is hard to get
right. It is an app under decision 11: a recipe, no code of ours inside it.

**But not with its usual settings.** As it comes, it can use servers run by its project to find
computers and pass bytes on. They see addresses, not contents. Promise 1 says nothing leaves by
itself, so AXIOM starts it with those off, and offers them with one sentence about what they see.

**Its own page stays shut.** It has a web page for settings that any program on the computer could
open. AXIOM's page is the only door.

## Where it goes

| File | Change |
|---|---|
| `apps/syncthing/recipe.toml` | **new**. The maker's published program, sum, signature |
| `apps/syncthing/services/syncthing.service` | **new**. As the person, from sign-in (63), with `again = "always"`: otherwise its sixth crash is its last, however far apart they are |
| `system/userland/src/bin/same-files.rs` | **new**. `/axiom/same-files`: pairing, folders, conflicts; talks to Syncthing through a local socket |
| `system/userland/src/conflicts.rs` | **new**. Which files belong together; no system calls |
| `system/kernel/src/desktop.rs` | In Files: a small mark on such folders, `Two versions` on a conflict |
| `tests/same_files.rs` | **new** |

## Contracts

- **Not tried in AXIOM.** It is one program written in Go. It needs watching of folders (inotify);
  without it, it looks through everything every so often, which costs battery.
- **Started with:** finding computers on the same network on; global discovery, relays, opening
  ports in the router, usage reports, crash reports (`crashReportingEnabled`, on unless told
  otherwise) and updating itself off; its page only on a socket in `$XDG_RUNTIME_DIR` with mode
  600, and a key made at first start. **If a new version adds a setting that contacts anyone, the
  recipe isn't raised until it is off.** A test looks at every connection it makes.
- **Pairing:** between two AXIOMs, `Add another computer` shows a square code and eight words here;
  the other one scans or takes them. With Windows, Linux or a phone the other end is plain
  Syncthing, which knows no words: its code is scanned or its whole number pasted here, and this
  computer's is shown to enter there. Between two AXIOMs then on **both**:
  `Keep files the same with <name>?` with the same four words to compare. Nothing is shared by
  pairing alone.
- **Folders:** Documents and Pictures are offered, none is ticked. On the second computer, if the
  folder already has files:
  `<Laptop> has 1,204 files and this computer has 310. They will be put together. Nothing is deleted.`
  Never offered: the whole home, `.apps`, `.ssh`, keys, `~/Systems`.
- **Before the first time and once a day,** a snapshot (40) named `before same-files`. A deletion
  that comes from the other computer goes to the bin (57) with `Deleted on <Laptop>`, for 30 days:
  Syncthing's own keeping of old files is turned on, and `/axiom/same-files` moves what it puts
  aside.
- **More than 100 deletions,** or a quarter of a folder, in ten minutes from elsewhere: stop, and
  ask: `<Laptop> deleted 812 files in Pictures. Do the same here?` `Not yet`, `Yes`. This also
  slows down a program that holds files for ransom.
- **Two versions:** Syncthing keeps one under the old name and the other as
  `<name>.sync-conflict-<date>-<time>-<device>.<ending>`. Files shows one file with the mark
  `Two versions`. Opening it asks:
  `You changed <letter.odt> here on Tuesday at 14:05 and on <Laptop> at 14:20.` `See both`,
  `Keep this one`, `Keep <Laptop>'s`, `Keep both`. The one not kept goes to the bin. A changed file
  against a deleted one: **the change is kept.** Syncthing's own pages from different years
  disagree on what it does there, so a test decides, and `/axiom/same-files` puts it right if
  needed.
- **A place that isn't trusted** (a rented server, a friend's computer) can hold an encrypted copy;
  Syncthing offers it. Behind `More`. Not a backup.
- **Networks:** trusted ones (44) only; not where it costs money; on battery above 30%.
- **What people see:** on the bar nothing while all is well. In Files, on such a folder:
  `Same as on Laptop. Last checked 2 minutes ago.` or
  `Laptop hasn't been seen since Monday. Changes will go over when it is.`
- Names that Windows can't have (`a:b.txt`), or two that differ only in capitals: named in a list
  with `Rename`, never left out silently.
- **Stopping:** `Stop keeping this the same` leaves all files on both sides.

## Stages

1. **Syncthing runs** in AXIOM by hand, against this computer's Linux. Write down what is missing.
2. **The recipe, the service, the settings,** and the test of its connections.
3. **Pairing and folders** in AXIOM's page.
4. **Conflicts, deletions, the bin, the big question.**
5. **By way of the internet,** with the project's servers, for those who say yes.
6. **A month** between the owner's AXIOM and another system, with copies of real files.

## Done when

- 50,000 photos go from a Windows PC to AXIOM and stay the same for a month, sums compared daily.
- Of 1000 changes made on both sides at once by a script, none is lost.
- A beginner pairs two computers and settles a conflict from the page alone.

## Tests

- `tests/same_files.rs`: names that belong together, with dots, spaces and `.sync-conflict-` in the
  real name; choices and what they do to files.
- `both_changes_live`: AXIOM and a Syncthing on this computer (`SKIPPED: syncthing` when absent):
  changed on both sides, changed against deleted, renamed against changed, the line cut in the
  middle of a large file.
- `it_talks_to_nobody_else`: on a network where every other address is watched, an hour, no packet
  but to the paired one.
- `attack`: another app opens its socket or page; a paired computer that sends names with `..`,
  links that lead out, and a million files.

## Open questions

- Is its licence fine to pass on? It is understood to be MPL-2.0. **Not confirmed;** read it before
  the recipe goes in. Default: if it can't be passed on, the store fetches it from its makers.
- If it stops being looked after? Default: files are ordinary files, so nothing is lost; another
  program takes the place behind the same page.

## Documents to write from

- docs.syncthing.net: "Block Exchange Protocol v1", "Understanding Synchronization", the
  configuration page, "Untrusted (Encrypted) Devices".
