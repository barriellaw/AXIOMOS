# 56. App store

**Status:** Not built.
**Needs first:** 19, 44, 49, 51; 46 for the recipes; 63 to look for updates.
**Needed by:** 61, 62, 80.

## Why

Spec 19 opens a package someone has found. Finding it is the dangerous part: a beginner types a
name into a search and takes the first answer. And nothing updates what was installed.

## In scope

- One place to find, install, update and remove apps, with a window and a command.
- What comes with AXIOM: Brave and the ArtCraft launcher, updated from here.
- The path from an app's maker or a volunteer to that place.

## Out of scope

- Selling. Programs people download themselves: they still run, with 51's questions.
- Windows installers with a window; `.msi` (114). `Try it` on an app's page: 73. Which everyday app is
  offered first: 66.

## Design

**A signed list of recipes, not a warehouse.** Each app is a recipe (46): where its maker
publishes it, the sum, what it needs, what it asks for. The list is a file everyone gets whole; so
nobody learns what a person looks for or installs.

**Recipes are read by people before they get in,** and the list is made by a program from what was
read. Taking everything and checking later was turned down: other stores show how that goes.

**An app is one folder.** `/apps/<name>/<version>/`. Two versions can be there; updating is a new
folder and a changed name; removing is deleting it. Nothing is unpacked over the system.

**The ArtCraft launcher is a store of its own,** and that is what the owner wants. It gets its own
rule rather than a hole in this one.

## Where it goes

| File | Change |
|---|---|
| `apps/` | From 46: one folder for each recipe |
| `src/app_list.rs` | **new**. Checks recipes, fetches, compares, makes the list to be signed |
| `system/userland/src/bin/apps.rs` | **new**. `/axiom/apps`: the window, the command and the service |
| `system/userland/src/bin/unpack/` | From 19: unpack into one folder |
| `system/kernel/src/desktop.rs` | Apps in the menu, with their own icons and names |
| `docs/ADDING_AN_APP.md` | **new**. For makers and volunteers |
| `.github/workflows/apps.yml` | **new**. Checks each proposed recipe |

## Contracts

- **The list:** one file, under 10 MB packed, signed (49, purpose 2), with a number that only rises
  and a date. When a key that signed it is `gone` (82), its number is forgotten. It lies with
  that number in `/var/lib/axiom/keep/apps/`, which outlives a station's use (81). Older than 14 days:
  `The app list is old. AXIOM will try again when you're online.`
- **An app's page** says: what it does, in its maker's words; who made it; who put it here;
  licence, and whether its source is open; size; what it will ask for; whether it costs or sells
  anything; what was tried in AXIOM, when, by whom: `Works`, `Works, except <what>`, `Doesn't work
  yet`. **Never a mark without a date and a version.**
- **Installing:** check the list's signature, fetch from the maker's address, check size and sum,
  unpack to a new folder as user 0 without running anything, then the menu. `apps install <name>`,
  `apps remove <name>`, `apps update`, `apps back <name> <version>`, `apps list`, `apps search <word>`.
- **A sum that doesn't fit:** `<name> isn't the file it should be, so it wasn't installed. It may
  have been changed on the way.` No way to go on.
- **Updates** come by themselves, on 53's conditions, when the app isn't open. The last version
  stays for 7 days: `Go back to <version>`. A new version that asks for more waits for a yes.
- **Taken out for being harmful:** the list says so; the app no longer starts: `<name> was found
  to be harmful and was stopped. <why>.` `Remove it`, `Start it anyway` for an administrator. This
  is for harm, not for taste, and each use is published.
- **Removing** asks `Also delete <name>'s own files (<size>)?` and by default keeps them 30 days.
- **A recipe gets in when:** the licence allows it; the address is the maker's; a machine built or
  fetched it twice with the same sum; it was started in AXIOM and a picture taken; two people have
  read it, one of them not its author. What a machine can check is one command, `axiom-app test`
  (80), the same for authors and for the store. A maker can prove an address is theirs and then sign
  new versions themselves.

### Brave and the ArtCraft launcher

- Both are ordinary recipes with `comes = true`: in the full image (46), copied to `/apps` on
  the Files partition **once**, when AXIOM is installed (55). They aren't in the system copies,
  which are read-only (39). So they can be removed, and an update of AXIOM never looks at them. A
  list of what was removed, `/apps/removed`, keeps a repair from the image from bringing them
  back.
- **Brave** isn't built twice: nobody has found out whether two builds give the same bytes, and one takes hours. The file that was tested is put at AXIOM's own address, once Brave Software has said yes (46), and the machine fetches that twice.
  46's three days for a new version hold here. If the recipe falls 14 days behind, the
  store says so on its page and in the notices, and names Brave's own download as the other way.
- **The launcher's update button** is replaced by the store: its folder is read-only, as an app's
  always is. It is told with the setting it has for that, if it has one; else its message about
  updating is explained on its page.
- **Apps the launcher installs** arrive as AppImages in its own `Applications` folder. AXIOM
  notices each new one, checks it against the sums the launcher's makers publish when it can, and
  gives it an app number of its own with its own permissions (51): not the launcher's. The first
  start says `<name> was installed by ArtCraft Launcher.` They are in the menu and in `apps list`,
  marked so.

## Stages

1. **Recipes and the list,** made and checked on this computer.
2. **`apps`, the command:** install, update, remove, from a folder that pretends to be the
   network.
3. **The window.** Search that forgives a typing mistake.
4. **From the network;** Brave and the launcher move over.
5. **Apps from the launcher** with numbers of their own.
6. **GitHub checks proposed recipes.** `docs/ADDING_AN_APP.md`.
7. **Fifty apps** that people ask for, each tried by hand.

## Done when

- Gate 2's check: ten apps installed, updated and removed by a beginner, and a tampered one
  refused.
- Nothing of a removed app is left except files the person kept.
- Someone who isn't on the project gets an app in by following the page.

## Tests

- `store_round_trip`; the power cut at every write of an update leaves the old or the new version.
- A pretend server that sends an old list, a list signed for another purpose, a file that never
  ends, a sum of another app.
- Recipes with `../`, with a program for the wrong processor, with a name that looks like
  another's (`Brаve` with a Cyrillic letter): refused by `src/app_list.rs`.
- `attack`: an app that writes in its own folder in `/apps`, in another's, in the list.

## Open questions

- Who are the two readers, while the owner is alone? Default: the owner and one checking run by an
  agent whose report is kept with the recipe; the page says so honestly, and it must be two people
  before gate 2 passes.
- Take in Flathub, with thousands of apps? Default: not now: it needs Flatpak's base systems. Look
  again after stage 7.

## Documents to write from

- The Update Framework (TUF) specification. The Desktop Entry and Icon Theme specifications,
  freedesktop.org.
- `storytold/craft-launcher`, `README.md`, "Where apps are installed".
- `docs/specs/19-packages.md`.
