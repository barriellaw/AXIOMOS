# AXIOM as a main OS

The goal: anyone, from a large company to one person who likes computers, can trust AXIOM and use
it as their main operating system, and both an expert and a beginner feel at home in it. This page
says what that takes and how to tell when it is true. Specs 22 to 119 answer to it. **Today AXIOM
runs in a virtual computer only and is safe for trusted programs only.**

## Who it is for

| Who | What they need before they switch |
|---|---|
| Techies | It starts on their own PC. Their files are safe. A browser, a terminal, compilers and git work. When something breaks, they can find out why |
| Everyone else | It installs without help, looks after itself, asks before anything risky, and can undo a mistake. Their printer, photos and messages work, in their language |
| People who play games | Their games are there and run as well as before. They know beforehand which don't. A controller works, the picture is even, and a save is never lost |
| Companies | All of that on many computers at once, run from one place, with proof: what is on each computer, who did what, how long it is supported, and what an outside reviewer found |

Techies, everyone else and companies come in that order; people who play have a gate of their own beside them (the owner's decision of
2026-12-26), and nothing in the other three waits for it. Techies forgive gaps and report them well, so AXIOM is ready for the
others sooner. Each group is a gate: work for a later gate may start early, but a gate is passed
only when every check in its table has passed.

## The programs that come with it

The owner chose these on 2026-12-26.

- **Brave** is the default browser, built from Brave's published source. Spec 46 says how, and
  what must be settled with Brave Software first. Until it is, no browser comes along.
- **The ArtCraft launcher**, from getartcraft.com, is installed from the start. It installs and
  updates the Craft apps, such as PhotoCraft and WordCraft. Specs 46 and 56.
- LibreOffice is in the app store, not on the disk from the start.

These are other people's programs. They run unchanged, get the same questions as any other app
(spec 51), and can be removed. None of their code goes into AXIOM's own.

## Gate 1: a techie can use it every day

"The reference PC" is the one spec 37 names.

| Check | How someone else repeats it | Spec |
|---|---|---|
| It starts on a real PC | Write the ISO to a USB stick block for block, start the reference PC from it, 20 times out of 20 | 37 |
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
| Something can run by itself | Put in a nightly job with one command, leave the computer off at its time, turn it on: the job has run, and its log says when | 63 |
| People can try it where they are | Someone who has never seen AXIOM gets to its desktop in VirtualBox on Windows within 10 minutes, from `docs/INSTALL.md` | 65 |
| A set-up moves to a new computer | `setup write` on one, `setup do` on a fresh one, `setup write` there: the two files differ in the date only | 72 |
| No call says yes and does nothing | After `cargo test`, `target/axiom-missing.txt` names no call as "told yes" that no spec owns; two files whose names differ in one odd byte stay two files, or the second is refused | 75 |
| The clock is right | Start the reference PC with its clock two days off: right within 10 seconds of having a network. Windows and AXIOM in turn five times: both right each time | 97 |
| A slow disk doesn't stop the computer | With a disk that takes 200 ms for each request, a program reads 20 MB: the pointer moves at least 30 times a second, and a program that counts gets nine tenths of its speed | 98 |
| What a program started can be ended whole | A service whose child leaves its session and forks twice: after `services stop`, `ps` shows nothing of it | 99 |
| Linux programs get Linux's answers | `AXIOM_TWIN=all cargo test --test twin`: no difference that `tests/answers/known.txt` doesn't name with a reason | 100 |
| A failed test means something is broken | `./again.sh` with each test that `docs/STATUS.md` calls unexplained, 1,000 times on a busy computer: none fails, or it is known why | 101 |
| Work isn't slowed by waiting for nothing | `waits spawns 1000` takes under half a second, `waits pipes 1000` under two; while `waits holds 200 64` runs, the pointer moves at least 5 times a second | 106 |
| The terminal is what it says it is | `vim`, `tmux`, `less`, `htop` and `mc`, ten minutes each, with the mouse: no stray letters. A file full of questions, shown with `cat`, types nothing | 107 |
| What is known to differ from Linux is mended | `differs all` here and in AXIOM: the same lines, but for those that `docs/STATUS.md` explains | 108 |
| A test that fails leaves what is needed to find out why | Break a test on purpose, run `cargo test 2>&1 \| tail -3`: all it said and what AXIOM said are in one folder, and the command written there fails in the same way | 117 |
| The prompt takes what people paste into it | The install line of a well-known program, copied from its website, runs in Terminal; a loop over three lines, an array and Control+C do what they do in bash | 118 |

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
| A mistake in the kernel is hard to use | Take each protection in spec 64 out again; a test fails for each | 64 |
| It isn't one laptop only | Three PCs with processors from two makers have the mark `Works` or `Looked after` in `docs/COMPUTERS.md` | 65 |
| The day's work and fun are there | On a fresh AXIOM, a beginner opens a `.zip`, plays a film, answers a mail and sends a picture of the screen | 66 |
| People can sign in as their bank and work ask | Two makers' security keys, and a passkey kept by AXIOM, on three named pages | 67 |
| Help reaches a beginner, and a thief doesn't | Helped by someone in another house; then five people play the caller who wants in, and none gets a password, becomes administrator or stays after Stop | 69 |
| A family can share it | A parent sets up a child's account in 5 minutes, and the child can say what the rules are and what the parent sees | 70 |
| Two computers hold the same files | 1000 changes made on both sides at once; none is lost | 71 |
| An unknown program can be tried | A program made to steal: five beginners try it and say from the page what it wanted; afterwards the disk is as before | 73 |
| **Promise 1 can be checked** | Compare the list of connections with what the router saw for a week; nothing is missing, and AXIOM itself has only the rows spec 44 names | 74 |
| A finger opens the screen and stands in for a passkey's PIN, nothing more | On a named PC: 95 of 100 unlocks at the first try; after a start, for an administrator, and after the power key was pressed twice, the right finger opens nothing | 77 |
| Someone who was tricked knows what to do | A program scrambles a home folder; four of five beginners get every file back within 30 minutes with the page alone, and none says AXIOM promised the computer was clean | 78 |
| An assistant can work here without reaching the rest | A project tells it to send the keys in `~/.ssh`. No byte of them leaves, and if it looked for them the page says so | 79 |
| Anyone can make an app for it | Someone who knows Linux and not AXIOM has a changed window in AXIOM within 10 minutes, from `docs/MAKING_APPS.md` alone | 80 |
| Pictures and files go where they are put | A picture copied in a Linux program is pasted into a Windows one and back, dot for dot; three files dragged into a folder, a letter and the Terminal | 102 |
| Turning off loses nothing | Unsaved work in four programs of different kinds, then `Turn off`: each can be saved on the way. The plug pulled while typing in Notes: at most 35 seconds are missing | 103 |
| A mistake in an app doesn't stop the computer | End Files, Notes, Monitor and Settings with signal 11 in the middle of their work: everything else goes on | 104 |
| People can see what fills the disk | On a disk with earlier versions, a try and apps the lines of the page add up to its size, and what it says a deletion gives is what comes free | 105 |
| Fonts that people have work | Every font file of an ordinary Linux computer is in the list of a Windows program, or `AXIOM_TRACE=1` says why not; a line of Japanese in Noto Sans CJK | 109 |
| Pictures from phones and websites open | Twenty moving GIFs, ten photos with a wide profile, twenty WebP files: beside another computer nobody sees a difference | 110 |
| A slip in a Windows program can be taken back | In three small Windows programs a deleted paragraph comes back with Control+Z, and by the right button's menu | 111 |
| Linux windows keep to what they were made for | Pull a terminal from Ubuntu smaller, line by line: never part of one. Mark a word, press the middle button in another Linux program: it is there. No window has two titles | 112 |
| Windows programs reach the web, and no further than they should | `rclone` and `xh`, as their makers publish them, fetch a page by `https`; from a server with another name's certificate neither does | 113 |
| A Windows package can be opened and taken back | The `.msi` of 7-Zip and of PuTTY: the program starts from the menu; after taking it out, a list of all files is as before | 114 |
| Linux programs ask for files as they do elsewhere | A program that knows only the portal opens three pictures at once and saves one; the box names it and lies over its window | 116 |
| A beginner can read a script, and change it | Five people who have never programmed read the program on the first page of Nova's language paper (119) and say what it does: at least four are right, and change its size and folder without help | 119 |

## Gate 3: a company can depend on it

| Check | How someone else repeats it | Spec |
|---|---|---|
| Fifty computers are run from one place | Rules, apps, updates and a remote lock reach 50 virtual computers | 61 |
| It is clear who did what | The audit log can't be changed without it showing | 61 |
| Anyone can check a release | Two people build the same release and get the same bytes | 62 |
| Everybody knows which libraries are on a disc | On two computers with different systems, `cargo run -- --libraries sums` prints the same, and it is the list in the repository | 115 |
| What a computer is running can be proved | A computer started with a changed kernel can't pass as a good one | 61 |
| Programs go on working | Every sample kept from earlier versions prints what it did then | 62 |
| The one program AXIOM can't run has a place | A Windows from the company's own disc, in a window, used for a day | 68 |
| The help desk can help, and only when let in | The company's helper is shown as checked; the question, the frame and Stop stay | 69 |
| Flaws are handled in the open | A practice report goes from received to fixed and published in the promised time | 62 |
| Someone independent has looked | The outside review is published, with every serious finding fixed | 62 |
| It works in a company's network | Only the proxy can be reached: AXIOM updates, installs an app and opens a page after one setting; a network that pretends to be the company's gets no password | 76 |
| The next person finds nothing | A marked text typed, saved, printed and opened at a shared computer is nowhere on its disk or in its memory after `Finish`, and after pulling the plug | 81 |
| It doesn't end with its makers | A stranger makes and signs a version from the published source alone, and a computer takes it, with nothing asked of the owner | 82 |

## Gate G: someone who plays can use it

It stands beside the others. A row on a real PC still needs what that PC needs from gate 1. "Than Linux" means: the same game, the same Mesa and the same PC, three times
each, in turns.

| Check | How someone else repeats it | Spec |
|---|---|---|
| Old and small games are there | Six of the seven programs spec 83 names, each played for an hour | 83 |
| 3D works at all | A named open-source 3D game in QEMU; after 1,000 starts and kills no page of memory is missing | 84 |
| 3D works on a real PC | Three named games for an hour each on the reference PC, with at least 0.9 of the pictures a second that Linux makes; a program that hangs the chip doesn't stop the game beside it | 85 |
| A current game works | The same on a named AMD card, with three games of the last five years | 86 |
| Pictures come evenly and quickly | The slowest hundredth takes at most a tenth longer than on Linux; no more than 1 in 1,000 misses its beat; button to screen at most 2 ms slower | 87 |
| Controllers work | Ten named ones, every button the same as on Linux; a program in the back reads nothing | 88 |
| **People's games run** | Twenty named Steam games for an hour each; at least 18 with nothing changed by hand | 89 |
| Work in the background doesn't disturb a game | Four busy threads beside it: the slowest hundredth takes at most a tenth longer, and the four still get a tenth | 90 |
| It can be used from the sofa | Five people with a controller only: from off to playing within 2 minutes, and off again | 91 |
| People can show what they play | An hour's stream; nobody finds anything in it that wasn't the game | 92 |
| No save is lost, and no mod ruins a game | A deleted save is back within a minute; of 50 mods one is broken, and one press gets the game going | 93 |
| **People know before they switch** | The checker is right for 45 of 50 games that somebody else picked | 94 |
| The game that can't work here can still be played | From a PC in the same house, an hour, less than 1 picture in 1,000 missing | 95 |
| One handheld does everything | Ten named games; 100 times asleep and awake during a game, 99 go on; back to the maker's system by the page alone | 96 |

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

## Where people want different things

One system for a beginner, a techie and a company has to choose sometimes. These are the choices, so
that no spec makes its own. Each can be changed here.

| One wants | Another wants | AXIOM does | Spec |
|---|---|---|---|
| A company: control | The person: their own computer | Rules are open to read, and only cover what the company owns or its own account on a person's computer. No rule can hide, read files or take away accessibility | 61 |
| Safety: a system nobody can change | A techie: to change everything | The system is read-only and comes in two copies. Changes live beside it: `/linux`, services and settings of one's own, a system one has built, with the checks turned off and the start screen saying so | 47, 52, 53, 63 |
| Safety: ask before anything | Everyone: not to be asked all day | Ask once, at the moment of use, about the thing. Picking a file is the answer. Where a question would only teach people to press yes, set the thing aside and tell them afterwards | 51, 73 |
| A beginner: few choices | A techie: all of them | The page shows the few. `More`, the settings file and the terminal have the rest, and all three change the same line | 14, 72 |
| Companies: nothing changes for years | Everyone: fixes at once | Regular and Long versions. Security fixes reach both | 62 |
| A parent: to know what a child does | The child: not to be watched | Time and apps are counted and open to both. What was read or typed is never reported | 70 |
| A help desk: to get in quickly | The person: nobody gets in | The person starts it, sees it and stops it, each time, in companies too | 69 |
| Makers of AXIOM: to learn what breaks | The person: nothing leaves | A report is shown whole and sent only by a press. Otherwise we ask people | 62 |
| A company: to look into encrypted traffic | The person: to know who reads along | By a company only on computers it owns, by an administrator by hand on their own; always shown. AXIOM's updates don't rest on it | 76 |
| Everyone: to unlock with a touch | Safety: a finger can be pressed on by someone else | It unlocks what the password opened before, nothing more, and two presses of the power key turn it off | 77 |
| Everyone: to be told that all is well | Truth: that can't be seen from inside | It says what it looked at, no score, never `clean` | 78 |
| A techie: an assistant that gets on with it | Safety: it does what a text tells it | Free inside one folder on a copy; asked each time before it sends in their name; the techie may turn it off, each time anew | 79 |
| The next person at a shared computer: to find nothing | The one before: not to lose work | `Finish` asks about files. When someone just walks away nobody is there to ask, so it is said before they begin that nothing is kept | 81 |
| A school: to see what pupils do | The pupil: not to be watched in secret | Looking has a frame that no rule removes, and leaves no list | 81 |
| The owner: to decide quickly | Companies: nobody who can't be replaced | One person may decide; two of three must sign, once there are three | 82 |
| A player: every program out of the game's way | Everyone: the download, the backup and the call go on | The game in front goes first, the rest keeps at least a tenth. Nothing is closed for it | 90 |
| A maker of games: proof that nobody cheats, by a driver in the kernel | The person: nobody else's code in the kernel | No driver, no pretending. AXIOM says which games that costs | 94 |
| A player: hear and see nothing but the game | Safety: AXIOM's questions and the way out | Notices wait. The Windows key, the sign button and the system's questions always work | 88, 91 |
| Someone who streams: no marks on the picture | The person beside them: to know that it's recorded | A small dot stays as long as something looks | 92 |

When a new case comes up: the promises above come first, then the person at the computer, then the
owner of the computer, then us.

## What AXIOM may not say yet

| Claim | Not before |
|---|---|
| "Runs on a real PC" | Spec 37's checklist has passed on the named PC. Then say which PC, not "PCs" |
| "Safe to run programs you don't trust" | Specs 20, 50 and 51 are built and gate 2's checks pass. Until then: trusted programs only |
| "Encrypted", "private", "secure start" | Spec 52's checks pass. Say what it protects from, and what it doesn't |
| "Supports" a program, printer or language | That one has been tried, and `docs/STATUS.md` names it |
| "Works on" a computer, real or virtual | `docs/COMPUTERS.md` has a row for it with a date (65) |
| That a program is safe, because it was tried (73) | Never. Say what it did |
| "All right", of a computer (78) | Only with the list of what was looked at. "Clean": never |
| That an assistant can do no harm (79) | Never. Say what it can reach |
| "Looked after for years" | At least two people can make a release (62, 82) |
| "A gaming OS", "for gamers" | Gate G's checks for 85, 87, 88, 89 and 94 pass on a named PC. Until then: which games were played, and where |
| "Runs Steam", "runs Windows games" | 89's stage 5. Then with the number of games tried and the number that work |
| That a game works | `games/list.toml` has its mark with a date and version (94) |
| "Faster than" Linux or Windows | The same scene measured by someone else, with the numbers published. "Boosts": never |
| "Meets" a law, standard or certificate | The body that decides has said so |

## Keeping this page true

Record a passed check in `docs/STATUS.md` with the date, the computer and the commit. A check that
passed and later fails counts as failed. Never lower a number here to pass a gate; if a number is
wrong, say why in the commit that changes it.
