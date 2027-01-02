# 118. Bash in AXIOM's shell

**Status:** Not built.
**Needs first:** nothing.
**Needed by:** 119.

## Why

Whoever types a loop, a variable or a command copied from a website at AXIOM's prompt is told that there is no such program. `split` and `builtin` in `system/userland/src/bin/shell.rs` know commands, `|`, `<`, `>`, `&&`, `||`, `;`, `&` and `$NAME`, and nothing else: no `name=value`, `$( )`, `if` or `for` (`docs/STATUS.md`; spec 25 has the list).

The owner decided on 2027-01-01: AXIOM's shell understands bash without anybody changing to another shell, by **the real bash, kept running behind it**. AXIOM's own language, Nova (119), comes second and stands on this.

## In scope

- Bash typed or pasted at the prompt, also over several lines. Variables, functions, arrays, options, the folder and open files last from line to line.
- What AXIOM's shell has and bash doesn't: finding `hello-windows` without `.exe` and without capitals, why a program can't run in plain words, its line editor, its own commands.
- Jobs, Control+C and Control+Z as they are today.
- History that is kept. It was stage 4 of 25, and is taken over from there.
- `#!/bin/bash` and `#!/usr/bin/env` scripts run on AXIOM's own disk.

## Out of scope

- A shell language of our own for a disk without bash: 25. Without bash the prompt stays as it is today.
- Nova, and choosing between it and bash: 119.
- Bash's own line editor, prompt (`PS1`), completion rules (`complete`) and `!!`. AXIOM's line editor stays.
- Taking BusyBox's place as `/bin/sh`.
- Windows batch files: 17. Zsh and fish are programs like any other: typed by name, they start.

## Design

**AXIOM's shell keeps the terminal, and bash does the work.** The shell reads the line, hands it to the bash it keeps, and waits for the answer. Bash starts the programs, so it also has the variables and the jobs. Nothing has two owners: with bash there, AXIOM's shell starts no program of a typed line itself.

Turned down:

- **A bash of our own.** Very large, and it would differ from bash for years. The owner chose the real one.
- **A new bash for each line.** Variables, functions and `cd` would be lost after each.
- **Starting `bash` in the terminal in place of AXIOM's shell.** Then a person has changed shells: the finder, the explanations and later Nova are gone.
- **Lines split between the two,** simple ones here and the rest in bash. `X=1` would be in one and `echo $X` in the other.

**Bash runs a loop of ours from `PROMPT_COMMAND`.** Tried on 2027-01-01 with bash 5.2.21 on Linux, on a terminal: Control+C ends the line that runs, also a loop without programs, and variables stay; bash then comes back to `PROMPT_COMMAND` and so to the loop. Control+Z leaves every loop in bash, ours too, so ours starts itself again. Arrays, `declare`, `$?`, `exec 5>file`, `break` and `continue` at the prompt, `fg` and `jobs` were tried as well. In AXIOM a simpler form without a terminal ran the same day and gave the same answers as on Linux. **Not tried in AXIOM: Control+C and Control+Z with the kept bash.** Stage 1 begins with that.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/shell/main.rs` | **new** place for `system/userland/src/bin/shell.rs`, which goes: two places for one program stop the build. The `#[path]` to `name.rs` gets one `../` more |
| `system/userland/src/bin/shell/bash.rs` | **new**. Starting the kept bash, sending a line, reading the answer |
| `system/userland/src/bin/shell/answer.rs` | **new**. What an answer says and whether a text is complete. No system calls; never panics |
| `system/userland/src/bin/shell/start.bash` | **new**. What the kept bash reads first |
| `build.rs` | `put` for `axiom/start.bash` and this computer's `/bin/bash`; links `/usr/bin/bash`, and `/usr/bin/env` to BusyBox |
| `save-build.sh` | The source of bash beside that of BusyBox. The website, a repository of its own, publishes both |
| `tests/bash.rs` | **new**. `answer.rs` and `start.bash` with this computer's bash, without QEMU |
| `tests/axiom.rs` | The tests below |
| `docs/ARCHITECTURE.md`, `docs/EXTENDING.md`, `docs/STATUS.md`, `AGENTS.md` | The new folder, and the rules under "Rules for what comes later" |

## Contracts

### Who does what

| Called as | Does |
|---|---|
| At a terminal, with `/bin/bash` on the disk | Each line goes to the kept bash |
| At a terminal, without it | As today |
| `/axiom/shell FILE`, when the file begins with `#!` | Starts the program named there with the file, by the kernel's rules, whether or not the file may be run |
| `/axiom/shell FILE`, `-c TEXT`, or lines from a pipe | As today, line by line. Every `--script` and most tests stand on it |
| By the name `sh`, with bash on the disk | Becomes `/bin/bash` with the name `sh`, which makes it keep to POSIX. This is `/bin/sh` on a disk without BusyBox |
| `/axiom/shell --run WORD ARGUMENTS...` | For `start.bash` only: finds the program as `find` does and becomes it, or says why not and ends with 127 or 126. Also does what `builtin` does today where no program does it: `ls`, `cat`, `cp` and the like on a disk without BusyBox |

### The kept bash

- Started with the first line that needs it, not with the terminal: `/bin/bash --noprofile --rcfile /axiom/start.bash -i`.
- It has a group of its own, and **is in front of the terminal before it starts**: an interactive bash that isn't stops itself. Its first answer says that it is ready. None within 10 seconds: it is ended, the prompt works as without bash, and says so: `Bash didn't start, so only simple commands work here.`
- File number 9 is where it reads, 8 where it answers, a pipe each. 0, 1 and 2 are the terminal's. The shell's own ends are closed in every program (`O_CLOEXEC`).
- While a line runs, bash's group is in front. Afterwards the shell takes the terminal back, and puts its modes in order as `wait` does today if the line was ended by a signal or a program stopped.

**What is sent:** the text, then a zero byte. A text with a zero byte in it is refused as today.

**What is answered,** three parts, each with a zero byte behind it:

1. The exit code, in digits. 130 after Control+C, 148 when a program was stopped.
2. The folder, as `$PWD` has it. The shell changes to it, so that its completion and prompt agree. If it can't, it shows the name all the same.
3. What `jobs -n` says: jobs whose state changed. The shell shows from this only jobs that were started with `&` or had been stopped before, in the words it has today. A job that just ended in front is no news.

More than 1 MB in an answer, or an exit code that isn't 0 to 255, counts as an ended bash.

### `start.bash`

The loop, as it was tried:

```bash
PS1= PS2= ; unset HISTFILE
__ax=1 __c=0 __q=0
__r() { return $1; }
__ax_say() { { printf '%s\0%s\0' "$__c" "$PWD"; jobs -n; printf '\0'; } >&8; }
__ax_loop='while { [ $__ax = 0 ] || __ax_say; __ax=0; IFS= read -r -d "" -u 9 __t; }; do __ax=1 __c=0; __r $__q; eval "$__t" 8>&- 9<&-; __c=$? __q=$__c; done; __c=$?; [ $__ax = 0 ] && exit; __q=$__c; eval "$__ax_loop"'
PROMPT_COMMAND='__c=$? __q=$__c; eval "$__ax_loop"'
```

- **`8>&- 9<&-` is what keeps programs from answering in bash's place.** Without it each of them has both pipes.
- The loop is text and not a function: in a function, `declare` would make variables that end with it.
- Before the loop it reads `~/.bashrc`, if there is one. What that prints is shown. It can't change `PROMPT_COMMAND`: the last line comes after it.
- `command_not_found_handle` is `exec /axiom/shell --run "$@"`. So names without `.exe` or in other capitals are found as today, and what isn't there gets today's sentence.
- Functions for the shell's own commands: `programs`, `poweroff`, `restart`, and `help`, which shows AXIOM's list and hands words behind it to bash's own `help`.
- A line that is one plain command and ends with 126: the shell adds what `explain` says about that program.

### Lines that go on

Before a text goes to the kept bash, a second one is asked whether it is whole, and runs nothing: `/bin/bash -n`, with the text as its input and `LC_ALL=C`. This also keeps a pasted text whose end is wrong from running its first half.

| It says | The shell |
|---|---|
| Nothing | Sends the text. Only if it ends in an odd number of `\`, which `bash -n` doesn't mind, it reads on |
| `unexpected end of file`, `unexpected EOF while looking for matching`, or a here-document `delimited by end-of-file` | Shows `...  ` and reads another line. Control+C drops all of it |
| Anything else | Shows it without bash's own file name and number, and runs nothing |

The second bash gets `-O extglob`: without it a pattern like `!(a)` counts as a mistake, also for somebody who turned that on (tried). Where the kept bash has it off, that one says so itself.

### When it ends

| | |
|---|---|
| The line was `exit` or `exit N` alone, or Control+D at an empty prompt | The terminal closes with that code. With a stopped program the question comes first, as today (`keeps`) |
| Anything else ended it: `exec`, `set -e`, a signal, lack of memory | `Bash ended while it ran that line (code 1). Its variables and functions are gone.` The next line starts a new one in the same folder |
| The shell ends | Bash reads the end of 9 and ends. Programs in the background get what they get today |

### History

`/home/.history`, one entry each, the last 1,000. An entry of several lines is kept with `\n` and `\\`. Written after each entry by adding to the file, so that two terminals mix and don't overwrite. An entry that begins with a space isn't kept. Mode 600. Control+R searches back. A file that is longer than 1 MB, or can't be read, is left alone, and the terminal has its own history only.

### On the disk

- `/bin/bash` is this computer's, unchanged, as BusyBox is. `add_libraries` brings what it needs. BusyBox's list may have a `bash` too: ours is a file and stands first.
- Bash is under the GNU General Public License, version 3 or later. So a saved build has its complete source, as `save-build.sh` does for BusyBox, and its licence on the disc. **A build without it isn't published.** If 115 is built: the package is in its list.

### Rules for what comes later

- Nothing but `eval` in the loop runs without `8>&- 9<&-`.
- The shell never decides what a line means by running it.
- Nothing in `answer.rs` may panic, loop for ever or take memory because bash or a program says so.

## Stages

1. **The kept bash at a terminal:** the folder `shell/`, `bash.rs`, `answer.rs`, `start.bash`. First a trial of Control+C and Control+Z in AXIOM.
2. **Everything AXIOM's shell could do before:** the finder, the explanations, its commands, jobs in its words, `exit`. All tests from before pass.
3. **Several lines, and history.**
4. **Scripts and the disc:** `#!`, the name `sh`, the source in `save-build.sh` and `site/`.

## Done when

- Each row of the table under "Why" in 25 gives bash's answer at the prompt.
- The install line of a well-known program, copied from its website, runs when it is pasted. Write down which.
- A file of 100 lines with `#!/bin/bash`, a function, an array, a `case` and a here-document prints the same here and in AXIOM.
- Opening a Terminal takes no longer than before. The first line takes at most 100 ms more, each later one at most 20 ms.

## Tests

- `tests/bash.rs`, without QEMU: `start.bash` under this computer's bash on a pseudo-terminal, with the lines that were tried on 2027-01-01 and a program that looks for the two pipes among its files; answers that are cut short, too long, or have nonsense for a number.
- `the_prompt_speaks_bash` in `tests/axiom.rs`, in a Terminal: a variable, an array, a loop over three lines, `$( )`, a function, `cd`; Control+C in `while :; do :; done`, then the variable again; Control+Z, `jobs`, `fg`.
- `bash_finds_what_the_shell_found`: `HELLO-WINDOWS`, a name that isn't there, a program that can't run: word for word as before.
- `bash_that_ends_is_replaced`: `set -e; false`, `exec true`, `kill -9 $$`; then the message, the folder, and a line that works.
- `history_is_kept`: two terminals, a restart, an entry with two lines, one with a space before it, a file of 2 MB.
- `the_prompt_works_without_bash`: a disk without `/bin/bash`; a pipe, a file, a job, a name that isn't there, as today.
- `attack`: nothing. No call and no rule of the kernel changes.

## Open questions

- Is bash started before the first line, so that this one is quick too? Default: no. Most terminals in the tests never need it, and it holds a few MB.
- Should `~/.bashrc` be read? Default: yes, as everywhere. 51 already counts it among the files that need a question of their own.
- Is `set NAME=value` still a variable? Default: no, with bash it is what bash makes of it. Without bash, and in scripts for `/axiom/shell`, it stays.
- May a person have bash's own line editor? Default: by typing `bash`.

## Documents to write from

- The Bash Reference Manual, 5.2: "Interactive Shells", "Job Control", "Bash Builtins" (`PROMPT_COMMAND`, `command_not_found_handle`).
- POSIX.1-2024, "General Terminal Interface", for who is in front.
- GNU General Public License, version 3, section 6.
