# AXIOM as a main OS

The goal: anyone, from a large company to one person who likes computers, can trust AXIOM and use
it as their main operating system, and both an expert and a beginner feel at home in it. This page
says what that takes and how to tell when it is true. Specs 22 to 62 answer to it. **Today AXIOM
runs in a virtual computer only and is safe for trusted programs only.**

## Who it is for

| Who | What they need before they switch |
|---|---|
| Techies | It starts on their own PC. Their files are safe. A browser, a terminal, compilers and git work. When something breaks, they can find out why |
| Everyone else | It installs without help, looks after itself, asks before anything risky, and can undo a mistake. Their printer, photos and messages work, in their language |
| Companies | All of that on many computers at once, run from one place, with proof: what is on each computer, who did what, how long it is supported, and what an outside reviewer found |

They come in that order. Techies forgive gaps and report them well, so AXIOM is ready for the
others sooner. Each group is a gate: work for a later gate may start early, but a gate is passed
only when every check in its table has passed.

## The programs that come with it

The owner chose these on 2026-12-26.

- **Brave** is the default browser, built from Brave's published source. Spec 46 says how, and
  what must be settled with Brave Software first.
- **The ArtCraft launcher**, from getartcraft.com, is installed from the start. It installs and
  updates the Craft apps, such as PhotoCraft and WordCraft. Specs 46 and 56.
- LibreOffice is in the app store, not on the disk from the start.

These are other people's programs. They run unchanged, get the same questions as any other app
(spec 51), and can be removed. None of their code goes into AXIOM's own.

## Gate 1: a techie can use it every day

"The reference PC" is the one spec 37 names.

| Check | How someone else repeats it | Spec |
|---|---|---|
| It starts on a real PC | Copy the ISO to a USB stick, start the reference PC from it, 20 times out of 20 | 37 |
| Keyboard, mouse and touchpad work | The checklist in spec 38, on the reference PC | 38 |
| It lives on the computer's own disk | Install, take the stick out, start | 39 |
| No file is lost | Cut the power 100 times while files are being written; every file that was reported saved is whole | 40 |
| It uses the whole processor | A build with 8 jobs is at least 3 times as fast as with 1, on 4 cores | 41 |
| Text is sharp, and a second screen works | The checklist in spec 42 | 42 |
| A laptop lasts and sleeps | At least 6 hours of reading with the reference PC's battery; sleep and wake 50 times | 43 |
| It is online without another computer | Wired, by a USB adapter, and by sharing a phone's connection | 44 |
| Sound and video calls work | A one-hour call in the browser with camera and microphone | 45 |
| The web and documents work | Brave with its sandbox on; the launcher installs an app; LibreOffice opens and saves | 46 |
| AXIOM can be built inside AXIOM | `git clone`, `cargo build`, and the image it made starts | 47 |
| It stays up | **30 days of daily use on the reference PC, no lost file, no restart that wasn't asked for** | 48 |
| Secrets can't be guessed | The random-number and known-answer checks in spec 49 | 49 |

## Gate 2: everyone can use it, and trust it

| Check | How someone else repeats it | Spec |
|---|---|---|
| People on one computer can't read each other's files | Two accounts; the `attack` steps in spec 50 | 50 |
| An app can't reach what nobody allowed | The hostile test app in spec 51 gets nothing | 51 |
| A stolen computer gives nothing away | Read the disk in another computer; change the system on it; both are noticed or useless | 52 |
| A bad update undoes itself | Install the broken update from spec 53; the old version is back without help | 53 |
| Everything can be brought back | Wipe the computer, restore from a backup, compare every file | 54 |
| **Someone who has never installed an OS can do it** | Five people who have not, with no help; at least four finish within 30 minutes | 55 |
| Apps come from one safe place | Install, update and remove ten apps, with a tampered one refused | 56 |
| Beginners find their way | The same five people do the ten tasks in spec 57; at least eight each | 57 |
| It works without seeing the screen, and without a mouse | The tasks in spec 58, by people who work that way every day | 58 |
| It speaks the person's language | Setup and the ten tasks in Spanish, Arabic and Japanese | 59 |
| Paper, sticks and phones work | Print, scan, open a USB stick, copy photos from a phone | 60 |

## Gate 3: a company can depend on it

| Check | How someone else repeats it | Spec |
|---|---|---|
| Fifty computers are run from one place | Rules, apps, updates and a remote lock reach 50 virtual computers | 61 |
| It is clear who did what | The audit log can't be changed without it showing | 61 |
| Anyone can check a release | Two people build the same release and get the same bytes | 62 |
| Flaws are handled in the open | A practice report goes from received to fixed and published in the promised time | 62 |
| Someone independent has looked | The outside review is published, with every serious finding fixed | 62 |

## Promises to the person using it

Every spec keeps these. A design that breaks one is wrong, even if it is easier.

1. **Nothing about you leaves the computer unless you send it.** No tracking and no counting. A
   crash report is shown in full and sent only if you say so.
2. **Nothing is lost without a question.** Deleting goes to a place it can come back from. Updates
   can be undone.
3. **It says what happened and why, in plain words,** and what you can do about it.
4. **Easy first, nothing hidden.** The simple way is what people see. The full way is one step
   further, for those who want it, never taken away.
5. **Your files are yours.** Common formats, a documented disk layout, and a way out to another
   system.
6. **It never says it did something it didn't.** That holds for programs' calls too (spec 23).

## What AXIOM may not say yet

| Claim | Not before |
|---|---|
| "Runs on a real PC" | Spec 37's checklist has passed on the named PC. Then say which PC, not "PCs" |
| "Safe to run programs you don't trust" | Specs 20, 50 and 51 are built and gate 2's checks pass. Until then: trusted programs only |
| "Encrypted", "private", "secure start" | Spec 52's checks pass. Say what it protects from, and what it doesn't |
| "Supports" a program, printer or language | That one has been tried, and `docs/STATUS.md` names it |
| "Meets" a law, standard or certificate | The body that decides has said so |

## Keeping this page true

Record a passed check in `docs/STATUS.md` with the date, the computer and the commit. A check that
passed and later fails counts as failed. Never lower a number here to pass a gate; if a number is
wrong, say why in the commit that changes it.
