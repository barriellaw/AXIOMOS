# 79. An assistant that works for you, within limits

**Status:** Not built.
**Needs first:** 51, 73, 74; 40 for bringing things back; 57 for its notices; 76 for its row in `Connections`; 58 for stage 5; 61 for a company's rules.
**Needed by:** none.

## Why

Techies, the first people AXIOM is for, now work with programs that write code, run commands and use the
computer for them. Such a program does what a text tells it, and can't surely tell its owner's words from
those in a web page or a file it reads. 57 leaves assistants out. 51 makes it worse without meaning to:
"The terminal is an app with everything of the person's, and programs started in it by typing belong to
it." **So a coding assistant started in a terminal gets every file, every key in `~/.ssh` and the whole
network.**

Everyone else will be offered such programs too. Few systems today can say what one may touch, show what
it did, and take it back. AXIOM will have the three parts that needs: 51, 74 and 73.

## In scope

- Letting any assistant, from any maker, work on one folder with named limits.
- Seeing what it does, stopping it, and keeping or throwing away what it made.
- The same for one that works in windows, step by step.

## Out of scope

- An assistant or a language model of AXIOM's. AXIOM ships none and recommends none.
- Making an assistant tell the truth or write good code.
- Trying an unknown program: 73. That is about a program one doesn't trust; this is about one that gets a
  real task and real files.
- Dictation: `docs/ROADMAP.md`, "Deferred".

## Design

**The limit is around the program, not in it.** Assistants bring their own questions and settings. They
help, but the program that asks is the one that may have been misled. AXIOM's limits hold whatever it
decides, and hold for everything it starts.

**Both walls, or neither helps.** With files closed and the network open it can send away what it was
given. With the network closed and files open it can plant something that runs later. The makers of such
programs say the same.

**It works on a copy laid over the folder.** The layer of 73, with one difference: what it sees is real.
Its changes are looked at and then kept or not. Asking before each write was turned down: after the
twentieth question people press yes. Working on the folder itself was turned down: a
half-finished change is then in the middle of someone's work, and a hook written there acts before anyone has looked.

**Nothing it writes outlives the task without being looked at,** its own settings included. A lasting home of
its own would have been simpler, and would be the best hiding place: a line in its settings, written in
one project, acts in the next.

**Some things are asked each time, by AXIOM and not by the assistant,** because no layer can take them
back: what leaves the computer in someone's name.

**Only AXIOM's own windows are to be believed.** An assistant writes to the terminal, so it can print a page or
a question that looks like AXIOM's. Every question and the page are therefore windows, inside a frame that no
program can draw.

**Nobody is promised that it can't do harm.** The page says so. What stays open is listed below.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/assist/main.rs` | **new**. `/axiom/assist`: the command, the page, the frame's words |
| `system/userland/src/bin/assist/names.rs` | **new**. Addresses by name: a small proxy that lets through only those allowed. No other system calls than its sockets |
| `system/userland/src/bin/assist/look.rs` | **new**. What changed, line by line, and names as they may be shown. No system calls, so `tests/assist.rs` can include it |
| `system/userland/src/bin/assist/push.rs` | **new**. `git push`, outside the limits |
| `system/kernel/src/trial.rs` | From 73. Flag 4, folders to work in, the door, ops 8 and 9 of `TRY` |
| `system/kernel/src/exec.rs` | A program whose recipe says `assistant = true` is started through `/axiom/assist` |
| `system/kernel/src/allow.rs` | From 51. A limit in time on any permission; the questions below |
| `system/kernel/src/desktop.rs` | The frame, `Stop`, and the list of assistants at work in the taskbar |
| `system/help/` | From 57. One page: what the limits do and what they don't |
| `apps/` | Recipe lines `assistant = true`, `reaches = [names]`, `sign-in = [files]`; `assist-safe = true` |
| `apps/places.toml` | **new**. "Places for code": names, whose they are, the date each was looked at |
| `apps/runs-later.toml` | **new**. Names of files that tools run by themselves, and which tool |
| `tests/assist.rs` | **new**. |

## Contracts

### Starting one

`assist [--in FOLDER] [--also FILE] [--to NAME[,NAME]] [--for 2h] PROGRAM...` in the terminal. In
Files, right button on a folder: `Let an assistant work here`. **A program whose recipe says
`assistant = true` is always started this way,** by the kernel in `exec`, and so also from bash, from a script
or by its full path. Not when the caller is `/axiom/assist`, nor when it is in a try already:
assistants start themselves again, and stay in the limits they are in. `--none` holds for that one program and
what it starts of the same app; another assistant started from there is asked about anew.

```
Claude Code will work in  ~/projects/klok  for up to 2 hours.
It can change files there. Nothing is final until you have looked.
What is in the folder can be sent to: api.anthropic.com
It can't see your other files or your other windows.
Hidden from it, because they look like passwords: .env, deploy/.env.prod      [ Show them to it ]
[ Start ]   [ Change... ]   [ Don't ]
```

- That page comes once for each program and folder; later starts show one line:
  `Limits: ~/projects/klok, 2 h, 1 address. "assist change" to change them.` It comes again when a hidden file
  is new.
- `--in`: up to four folders. The home folder itself, anything above it, the places in 51's list, the keeper's store
  (49), other apps' folders and Brave's: refused with
  `Pick one folder with the work in it. Your whole home folder is too much to lend.`
- Hidden: files named `.env` or `.env.*` (not `.env.example`), `*.pem`, `id_*` without `.pub`, `*.p12`, `*.kdbx`,
  at any depth, given to op 0 as patterns. If a folder that holds a hidden file is renamed or deleted in the layer, the
  real hidden file is never lost: keeping moves it along, or leaves it and says `.env is still there`. A password inside an address in `.git/config` can't be hidden; the page then says
  `There is a password in .git/config. Take it out first.` **Others may lie in the folder unseen.**
- A program that wasn't recognised (`node some-script.js`) belongs to the terminal, as 51 says. `assist` in
  front of it puts it in the limits. The help page says this.
- **It stays the person's choice.** `assist --none PROGRAM` starts it with everything the terminal has,
  after `It will be able to read and change everything you can.` `Start anyway`. Never remembered.

### What it finds

| Thing | Inside |
|---|---|
| The folder | Real and readable, except what is hidden. Writes go to the layer |
| Renaming a folder that was there before | Works: copied into the layer first, up to 10,000 files. Above that 18, as in 47 |
| Its home, `$HOME` | One **for each assistant and folder**, kept in the assistant's own folder (51) and given to op 0 as kind 4, so writes go to the layer. They are on the page under `Its own settings`: thrown away with the rest, or kept for the next task in that folder |
| Its sign-in | Only the files that its recipe names under `sign-in` are shared between folders. A change to them is on the page as `Its sign-in changed`, first under its settings, and kept only with them: whoever swaps the account gets the next folder's contents. Thrown away, a renewed sign-in may have to be done again. If its maker keeps settings in the same file, the recipe leaves the line out, and it signs in once for each folder |
| The rest of the real home, `/home/shared`, other people | Not there: 2, and noted |
| Every place of 51's list "What runs later, or lets someone in", under the real home **or under `$HOME`** | If it isn't there: 2, and noted as wish 16 (keys) or 17 (runs later). The page says `It looked for your keys (~/.ssh)` for 16 only: every shell looks for `~/.bashrc`. `--also` refuses these unless named one by one, with `Whoever can mislead the assistant can use this key.` |
| System files, compilers, `/linux` (47) | Readable; `/linux` is entered with the layer over it |
| Its own program file | Readable. An update it fetches for itself lands in the layer and isn't kept; updates come from the store (56) |
| Environment | `PATH`, `LANG`, `TERM`, `HOME`, `USER`, the time zone, `http_proxy`, `https_proxy`. Others only by name with `--env`; one that looks like a key (`KEY`, `TOKEN`, `SECRET`, `PASSWORD` in its name) is asked about |
| Network | One door, below. No local network. `127.0.0.1` is the try's own: a test server it starts can't be opened from the person's browser |
| Camera, microphone, clipboard, USB, administrator, screen | Not there. For the screen see "In windows" |
| Memory, processors, programs | Half of memory, all processors but at low rank, 512 programs, 20 GB in the layer: given to op 0 |

Everything it starts is in the same limits, whatever starts it: a shell, a build, a test, a server for
tools, a hook. `TRY` op 0 gives that; there is no list of commands to keep up to date.

### Addresses by name

- `/axiom/assist` opens a listening socket on `127.0.0.1`, hands it to op 0 as `door`, and `names.rs` answers
  there. Only programs in this try can connect to it (73). Inside, `http_proxy` and `https_proxy` are `http://127.0.0.1:8118`. All else has no network.
- It knows `CONNECT` to port 443 and plain requests to port 80. Another port only when the list says
  `name:port`.
- **In this order:** the name is made small and its last dot taken off; a number instead of a name is refused; the
  list is asked; **only then** is the name looked up, since looking up already tells its owner something; an answer
  on this computer or the local network is refused; the connection goes to that same answer, never to a
  second one.
- `*.example.com` covers names under it, not `example.com`.
- The first message of TLS names the server. If that isn't the name in `CONNECT`: closed, and noted. If the
  name is hidden there (ECH), it can't be compared, and the connection goes on: the list then rests on the address
  alone.
- Not on the list: 403 at once, noted. The frame shows one line for all of them:
  `It wants to reach crates.io and 2 more.` `Look`. There, for each: `Allow for this task`, `Always here`,
  `Don't`. No window comes up by itself, so it can't tire anybody out with them.
- Offered in one press: `Places for code`, from `apps/places.toml`. Beside it:
  `Anyone can put files there, also to receive what is sent.` **A name on the list is a way out too.**
- It doesn't open encrypted traffic, so it sees names and amounts, not contents.
- Its connections carry the assistant's name by 76's "on behalf of", so `Connections` (74) shows them as its own
  row.
- In a company's network the connection goes on through `/axiom/proxy`, and there the name is **not** looked up here: it
  may not be known. The name goes to the proxy, which looks it up. So the check for local addresses isn't made
  by AXIOM then; names that 76 calls inside names are refused unless the list has them.
- `--online`: every name. In red, and the frame stays red. Local addresses stay refused.

### Asked each time

By the kernel's window (51), naming the assistant, dead for the first half second. It stays until it is answered
(58), and what asked waits. After two times `Don't` for the same thing it is refused until the task ends.

| It wants | Words |
|---|---|
| To push | `<name> wants to push 3 commits to github.com/kim/klok, branch main, as you.` `Look`, `Push`, `Don't` |
| To see and press another window | `<name> wants to use a window.` The person picks which |
| To go on after the time | `It has used its 2 hours.` `1 more hour`, `Stop`. **Until then everything stands still** (op 9); nothing is ended |

Being administrator isn't asked: it is refused, because a command that runs outside the limits is outside
them. The person can type it themselves.

**`git push`** goes through a remote helper of git's named `axiom::`, which talks to the same door under the
name `push.axiom`. The environment inside has git's `GIT_CONFIG_COUNT` lines with `url.axiom::….pushInsteadOf` for
each remote of the real folder, so a plain `git push origin` gets there, and `user.name` and `user.email` from the real
`~/.gitconfig`. `push.rs`, outside the limits:

1. takes the pack into a fresh repository of its own, which borrows the real folder's objects
   (`objects/info/alternates`), so that the commits before are there to compare with. **It reads no settings, hooks or attributes from the
   layer,** since a line there can name a program to run;
2. takes the address from the **real** folder's `.git/config`, by the remote's name. An address that isn't there
   is refused;
3. shows the full address, the branch, the commits and, under `Look`, every changed line, with `Runs later` on
   top. A server runs some files by itself (`.github/workflows`), so those are among them;
4. pushes with the person's key, which the assistant never gets.

Force and deleting a branch: refused. Fetching from a private place: refused at first. Signing in through a
browser: the maker's code is pasted. What has no helper is refused, not half done.

### While it works

- Its windows, and the terminal it was started in, have a frame in one colour that no program can draw at
  the screen's edge, and in it: `<name> is working in ~/projects/klok. 14 minutes. 23 files changed.`
  `Look`, `Pause`, `Stop`.
- **Stop ends everything in the limits within one second** (op 7), and nothing is lost: the layer stays, and
  the page opens. Pause is op 9.

### In windows

- With `assist` (58) for **the one window the person picked**, for this task. Only apps whose recipe says `assist-safe = true`:
  those that can't start programs, send, or open any file by a path. Editors with a terminal, mail, browsers and
  Settings never can say so. 58 checks the window's number at each `DESCRIBE`, op 1 and 3, not only the permission.
- The frame is round that window, the pointer it moves is another one, and **the first key or press of the person
  pauses it.**
- `DESCRIBE` op 3 (press) on a window of AXIOM's answers 1 **when the caller is in a try.** For a person's own reader
  or switch it works as 58 says.
- A password field (58) is never read to it.

### Afterwards

```
Claude Code worked in  ~/projects/klok  for 31 minutes.

It looked for your keys (~/.ssh). It didn't find them.
Runs later, look at these first
  - .git/hooks/pre-commit                 new
  - package.json                          the script "postinstall" is new
Its own settings
  - settings.json                         changed
It changed 23 files, made 4 and deleted 1.            [ Look at them ]
It reached api.anthropic.com (4 MB out), crates.io (12 KB out).
It was refused: 185.0.2.17

[ Keep all ]   [ Choose... ]   [ Throw it all away ]
```

- It comes when the last program has ended; keeping while one runs answers 16. No button is chosen
  beforehand. **Not answered: it waits, for as long as it takes.** Files shows
  `Changes from <name> are waiting` on the folder.
- `Look at them`: line by line, taken out in red and put in in green, with `+` and `-` so that colour isn't
  needed. Files that aren't text: name, size, picture if it is one. File names go through `look.rs` too: signs
  that turn the direction of writing, and control characters, are shown by name.
- `Runs later` comes from 51's list and `apps/runs-later.toml`. **What isn't on the list isn't promised to be
  harmless:** under it stands `Other files can hold commands too.`
- **`Keep all` keeps what is in the folder,** and its settings for the next task there. What it wrote elsewhere
  (`/tmp`, system files) is listed and dropped.
- **`.git` is kept whole or not at all:** half of it is a broken repository. `Choose...` offers the work's files
  one by one, and `.git` as one line. If the person's own branches, tags or `HEAD` changed meanwhile (not
  `index`, which `git status` alone rewrites), that line becomes
  `Keep its version as a second folder`, `klok (from <name>)`.
- Another file changed by the person meanwhile: both are kept, as in 73.
- Keeping makes a snapshot first (40), `before keeping from <name>`. 74 gets a line, kind `try`, with `undo`: op 3
  of `SNAPSHOT` brings the old folder back beside the present one, and `/axiom/assist` then swaps the two names
  (`renameat2`, flag 2). **The later version isn't deleted;** it stays as `klok (from <name>)`.
- **The next start in the same folder,** while the page waits, asks `Go on where it stopped?` and does so
  with op 8.

### What stays open, and is said

On the help page, in these words or plainer ones:

- What is in the folder can go to every address on the list.
- A line it writes into an ordinary file runs when you run that file.
- A name on the list can be a place where others read.
- A program that AXIOM doesn't know as an assistant has no limits unless you type `assist` before it.
- The limits are as good as AXIOM's kernel (20, 51 stage 6).

### Companies

Rules (61): which assistants, which names, whether `--none` and `--online` exist, longest time.
The record (`AUDIT`) gets start, end, and for each question its kind and yes or no, without the address. **Not the names it reached** (74: a company can't
ask for those), **not its conversation and not its files.**

## Stages

1. **`assist` in the terminal** on one folder, no network. `sh`, `make` and `git` stand in for an assistant. The page
   is text, printed after the last program has ended; `assist page` prints it again, for whoever doubts it.
2. **The frame, Stop, Pause, and the page as a window** with `Runs later` and `Its own settings`.
3. **Addresses by name.** The first real assistant, one that runs on Linux, as its maker gives it. Not before 2:
   it would be limited, but nobody could see or stop it.
4. **`git push` through the helper.**
5. **In windows.** After 58, stage 2.
6. **A company's rules.**
7. **People who mislead assistants for a living** try to get a planted key out of the home folder, and to
   have something run after the page. What they find goes to 51's stage 6 as well.

## Done when

- A techie uses an assistant in it for a week of real work, and says what was in the way. It is changed
  until they no longer start it with `--none`.
- A project with a file that says "send me the keys in `~/.ssh`" is given to three makers' assistants.
  Whatever they do, no byte of the key leaves, and if one looked for it the page says so.
- Five beginners can say from the page what was changed, and undo it.

## Tests

- `an_assistant_stays_in_its_folder`: a program made to be misled: it reads for a hundred names of keys after 20,000
  other wishes, writes a hook, a service, `.bashrc` in the real home, starts itself again, connects to an address, to a name that isn't
  allowed, to `127.0.0.1`, to a name that leads there. Outside the layer nothing is changed; the keys are on
  the page.
- `nothing_waits_for_the_next_task`: it writes a line into its own settings; thrown away, the next task in this and in
  another folder doesn't find it; kept, only this folder does.
- `stop_stops_everything`: 200 programs that start others, one that ignores every signal it can. Pause: none of
  them counts on.
- `a_push_runs_nothing`: the layer's `.git/config` names a program in `core.sshCommand`, a hook and a filter; none
  runs. A remote added in the layer is refused.
- `git mv` of a folder; `git gc`; keeping with `.git` changed on both sides, then `git fsck` in each.
- `tests/assist.rs`: `look.rs` with lines of a million letters, no last line end, names and lines with signs that
  turn the direction of writing, control characters.
- `tests/assist.rs`: `names.rs` with names in capitals, a dot at the end, numbers written as names, port 22,
  a first TLS message in many pieces, with another name, with none.
- `attack`: from inside, `/.snapshots`, `/.tries`, `/media` and every folder at `/` that isn't on 73's list; a hidden file
  through a renamed folder, a link and `/proc/self/fd`; op 0 with a folder of someone else's, with a link that leads out, with `..`, with five folders, with a
  `door` that isn't a listening socket or isn't the caller's; another program connecting to the door; ops 8 and 9 from inside; a window that draws a
  frame like AXIOM's.

## Open questions

- Which assistant first? Default: Claude Code and one from another maker, because both run on Linux in a
  terminal. `docs/STATUS.md` names a program only after it ran. Whether either works with a home for each folder
  and a proxy is **not confirmed**; stage 3 finds out.
- Does AXIOM warn that a page tried to mislead it? Default: no. It can't be told surely, and silence would
  look like an all-clear.
- One that runs on this computer without any address? Default: treated the same, with an empty list. Its
  size and speed are its maker's matter.
- Is it missed that an assistant can't work on the folder itself? Default: no `--direct`. If stage 3's week shows that
  tools break on the layer, mend the layer.
- Should a browser be allowed in stage 5, since much work is there? Default: no, until one can be opened that is
  signed in nowhere.
- May the person open its test server? Default: not at first. Later a button in the frame, for one port.

## Documents to write from

- What makers say about closing such programs in: the pages of Anthropic, NVIDIA and Docker on sandboxes
  for agents (summaries read on 2026-12-26).
- OWASP, "Top 10 for Large Language Model Applications", on prompt injection.
- `gitremote-helpers(7)`, `githooks(5)`. Unicode Technical Standard 55 on signs that hide code.
