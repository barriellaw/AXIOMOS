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
- Control+C, Control+Z and jobs, by bash itself and in its words.
- History that is kept. It was stage 4 of 25, and is taken over from there.
- `#!/bin/bash` and `#!/usr/bin/env` scripts run on AXIOM's own disk.
- A file that AXIOM refuses isn't read as a script by bash.

## Out of scope

- A shell language of our own for a disk without bash: 25. Without bash the prompt stays as it is today.
- Nova, and choosing between it and bash: 119.
- Bash's own line editor, prompt (`PS1`), completion rules (`complete`) and `!!`. AXIOM's line editor stays.
- Taking BusyBox's place as `/bin/sh`.
- Windows batch files: 17. Zsh and fish are programs like any other: typed by name, they start.

## Design

**Two terminals, one inside the other.** Bash runs as anywhere, with its own prompt, on a pseudo-terminal (04) that AXIOM's shell holds. The shell has the window's terminal. A person types into the shell's line editor; the finished text goes into bash's prompt, and what bash and its programs print is passed on. So bash's own rules hold for everything: `set -e`, traps, `$_`, jobs. Terminals for programmers do it like that elsewhere, by marks that the prompt prints.

Nothing has two owners: with bash there, AXIOM's shell starts no program of a typed line itself.

Turned down:

- **A loop of ours inside bash,** which reads lines from a pipe and runs them with `eval`. That was the first draft. A reader tried it on 2027-01-01: Control+C at the wrong moment lost an answer or made one too many, `exec 9>file` and `10>` met the loop's own pipes, and `$_`, `PIPESTATUS`, `set -x`, `set -e` and traps showed the loop.
- **A bash of our own.** Very large, and it would differ from bash for years. The owner chose the real one.
- **A new bash for each line.** Variables, functions and `cd` would be lost after each.
- **Bash in the terminal in place of AXIOM's shell.** Then a person has changed shells: the finder, the explanations and later Nova are gone.
- **Lines split between the two,** simple ones here and the rest in bash. `X=1` would be in one and `echo $X` in the other.

**Tried on 2027-01-01,** with bash 5.2.21 and the very text of `start.bash` below, by a small program in the shell's place, on Linux and inside AXIOM: some 40 kinds of line, among them here-documents, `read`, arrays, traps, a text of 300 KB (0.5 s in AXIOM), Control+Z and `fg`, a prompt that was taken away. Control+C at moments chosen at random: 3,560 times in AXIOM and 8,931 times on Linux, no line lost and no answer wrong. Control+C in Python's prompt and in `vim`, which go on after it: no key of ours got into them. What was typed while a program ran came back whole. **Not tried:** how `vim`, `less` and `tmux` look through both terminals, how fast much output passes, and all of it in a window on the desktop.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/bin/shell/main.rs` | **new** place for `system/userland/src/bin/shell.rs`, which goes: two places for one program stop the build. The `#[path]` to `name.rs` gets one `../` more |
| `system/userland/src/bin/shell/bash.rs` | **new**. The inner terminal, bash on it, passing both ways |
| `system/userland/src/bin/shell/answer.rs` | **new**. Finds the marks in what comes, and says whether a text is complete. No system calls; never panics |
| `system/userland/src/bin/shell/start.bash` | **new**. What the kept bash reads first |
| `system/kernel/src/exec.rs` | Another number for refused files, see below |
| `system/kernel/src/sys.rs`, `system/kernel/src/desktop.rs` | When a Terminal counts as waiting, see "What the tests see" |
| `build.rs` | `put` for `axiom/start.bash` and this computer's `/bin/bash`; links `/usr/bin/bash`, and `/usr/bin/env` to BusyBox |
| `save-build.sh` | The source of bash beside that of BusyBox. The website, a repository of its own, publishes both |
| `tests/bash.rs` | **new**. `answer.rs` and `start.bash` with this computer's bash, without QEMU |
| `tests/axiom.rs` | The tests below; a way to leave bash out of a test's disk |
| `docs/ARCHITECTURE.md`, `docs/EXTENDING.md`, `docs/STATUS.md`, `AGENTS.md` | The new folder, and the rules under "Rules for what comes later" |

## Contracts

### Who does what

| Called as | Does |
|---|---|
| At a terminal, with `/bin/bash` on the disk | Each line goes to the kept bash |
| At a terminal, without it | As today |
| `/axiom/shell FILE`, `-c TEXT`, or lines from a pipe | As today, line by line, also when the file begins with `#!`: that line counts when the file itself is started. Every `--script` and most tests stand on it |
| By the name `sh`, with bash on the disk | Becomes `/bin/bash` with the name `sh`, which makes it keep to POSIX. This is `/bin/sh` on a disk without BusyBox |
| `/axiom/shell --run WORD ARGUMENTS...` | For `start.bash` only: finds the program as `find` does and becomes it, or says why not and ends with 127 or 126. Also does what `builtin` does today where no program does it: `ls`, `cat`, `cp` and the like on a disk without BusyBox |

### The kept bash

- Started with the first line that needs it, not with the terminal: `/bin/bash --noprofile --rcfile /axiom/start.bash -i`, in a session of its own, with the inner terminal as its own, as large as the window's. A new size goes on at once.
- The inner terminal has `NOFLSH` set, or Control+C throws away marks that are on their way.
- `AXIOM_LINE` is a folder in `/tmp` for this bash alone, mode 700: `key` (64 bits from `/dev/urandom` in hexadecimal digits, deleted by the shell after the first mark), `in` (a request), `out` (a long answer), `go` (a named pipe, which the shell holds open). `start.bash` takes the name out of the environment. The key is there so that no output looks like a mark by accident or because a file says so. It doesn't stop a program of the same person that means harm: that one can do anything here as it is.
- None of its marks within 10 seconds: it is ended, the prompt works as without bash, and says so: `Bash didn't start, so only simple commands work here.`

`start.bash`:

```bash
PS1='$ ' __ax_n=0 __ax_e=0 __ax_at=$AXIOM_LINE; unset AXIOM_LINE
IFS= read -r __ax_key < "$__ax_at/key"
[ -f ~/.bashrc ] && . ~/.bashrc
unset HISTFILE; set +o history +H; bind 'set enable-bracketed-paste off'
__ax_say() { printf '\e]77;%s;%s;%s;%s;%s\a' "$__ax_key" "$1" "${__ax_n:-0}" "${2:-130}" "${PWD@Q}" > /dev/tty; }
__ax_prompt() { PS1='\e]77;'"$__ax_key"';ready;${__ax_n:-0};$?;${PWD@Q}\a' PS0='\e]77;'"$__ax_key"';begun;${__ax_n:-0};0;\a' PS2=; }
__ax_end() {
  local __ax_c=$? __ax_g=; __ax_prompt; __ax_e=$((__ax_e + 1)); __ax_say "ended;$__ax_e" $__ax_c
  while [ "$__ax_g" != $__ax_e ] && IFS= read -r -t 5 __ax_g < "$__ax_at/go"; do :; done
}
__ax_ask() {
  local __ax_v IFS=$' \t\n'
  { type -t -- "$1" || :; printf '\0'; for __ax_v in $(compgen -e); do printf '%s=%s\0' "$__ax_v" "${!__ax_v}"; done; } > "$__ax_at/out"
}
__ax_do() {
  local __ax_c=$? __ax_k __ax_i __ax_t=
  { read -r __ax_k && read -r __ax_i && IFS= read -r -d '' __ax_t || :; } < "$__ax_at/in"
  case $__ax_k in
    run) __ax_n=$__ax_i READLINE_LINE=$__ax_t READLINE_POINT=${#__ax_t}; return;;
    ask) __ax_ask "$__ax_t";;
    go) builtin cd -- "$__ax_t" 2> /dev/null || :;;
    set) declare -gx "$__ax_t" || :;;
    back) PROMPT_COMMAND=(__ax_end);;
  esac
  __ax_say here $__ax_c
}
bind -x '"\C-x\C-g": __ax_do "$_"'
PROMPT_COMMAND+=(__ax_end); __ax_prompt
```

**Marks** are `ESC ] 77 ; key ; word ; ... BEL`, and are never shown. Each has the number of the line, the exit code and the folder as `${PWD@Q}` writes it:

| Mark | Means | The shell |
|---|---|---|
| `begun` | The text runs. Once for each command in it | Passes keys on from here |
| `ended;E` | It is over, or there was nothing to run | Passes no more keys, takes back what nobody read, then writes E into `go` |
| `ready` | Bash waits for the next | |
| `here` | The answer to a request | |

**To run a text:** write `run`, the number and the text into `in`, three lines or more, and send Control+X, Control+G, Enter. With a zero byte in it a text is refused as today.

**To ask without running anything:** the same file and the first two keys, without Enter. Only after `ready`. None of them changes `$?` or `$_`. Names in `start.bash` all begin with `__ax`, or a person's `readonly c` would stop it.

| Word | Text | |
|---|---|---|
| `ask` | A word | `out` gets what bash would start (`type -t`), then all that it exports as `NAME=value`, each with a zero byte. Tab uses its `PATH`, and 119 the rest |
| `go` | A folder | Bash goes there |
| `set` | `NAME=value` | An exported variable. The value is never read as a command. Only names that the person gave, and none that begins with `__ax`, `PS`, `PROMPT` or `BASH` |
| `sync` | | Only the mark |
| `back` | | Puts the hook back, when a person's line took it away. Then an empty text, which puts the prompt back |

- **Our two keys go out only when bash waits at its prompt,** or they end up in somebody's `vim`. That is so when bash's own group is in front of the inner terminal and `ICANON`, `ECHO` and `ICRNL` are all off there. Tried against `read` with `-p`, `-s`, `-n1` and `-sn1`, `wait`, Python and `vim`: none looks like that. `read -e` does: it is the same editor. So between `begun` and `ended` they go out only after a Control+C, which ends a `read -e`.
- **Keys of the person:** between `begun` and `ended` everything typed goes on as it is, with the window's terminal set to pass all. Before `begun`, Control+C, Control+Z and Control+\ wait. Before one of the three is passed on, what the inner terminal still holds is thrown away (`TCIFLUSH`), as a terminal does: a `y` typed at a program that hung must not become a command.
- **After one of the three was passed on,** the shell asks `sync` as soon as bash waits, whether `ended` came or not, and sends no text before the answer, whose code is the one that counts. Without this the late Control+C hits the next line (seen).
- **`ready` or an answer to `sync` without `ended`** means that a person's line took the hook away: `back`, then an empty text. Without a Control+C and with both prompts changed, the person sees the prompt they made, and Control+C brings AXIOM's back.
- **Each `ended` is answered,** also a second one for the same line, which a late Control+C can cause. A mark whose numbers aren't numbers is no mark.
- **What was typed ahead** is read from the inner terminal between `ended` and `go`, while bash looks away, and becomes the beginning of the next line in the editor. A line end in it counts as Enter. So nothing runs that no one saw.
- The folder in a mark: the shell changes to it, so that its completion and prompt agree. If it can't, it shows the name all the same.
- **`PS0` is never changed in what the keys start,** only in `PROMPT_COMMAND`: bash 5.2 keeps an old pointer to it and prints what lies there by then (seen).
- Passing on output has a limit of 64 KB held; then the program that prints waits. What looks like the beginning of a mark is held until it is clear, for 100 ms at most, and a mark longer than 64 KB isn't one.

### What AXIOM adds to bash

- `command_not_found_handle` is `exec /axiom/shell --run "$@"`. So names without `.exe` or in other capitals are found as today, and what isn't there gets today's sentence.
- Bash doesn't ask it for a name with `/`. When a text is one plain command whose first word has a `/`, isn't there, and is found by `find`, the shell puts the true name in its place.
- **Refused files.** Today `exec` gives 8 for everything that `identify` refuses, and after an 8 bash reads the file as a script: the lines of a PDF were run as commands (tried). From now on: 13 for a file that `identify` refuses by name or contents, 2 when the program behind `#!` is missing, as on Linux, and 8 only for what could be a script without `#!` or is a broken program. Bash then ends with 126, or with 127 for the missing one (tried on Linux; in AXIOM the script's lines ran). The shell adds what `explain` says when the text is one plain command whose file is there.
  The 13 is not Linux's answer, which is 8 for these files too. It is meant, stands in `docs/STATUS.md`, and is a known difference for 100 and 108.
- Functions for the shell's own commands: `programs`, `poweroff`, `restart`, and `help`, which shows AXIOM's list and hands words behind it to bash's own `help`.
- Everything else is said in bash's words: jobs, `fg`, mistakes in the language. Today's sentences for those stay on a disk without bash.

### What the tests see

- `driven.rs` says that a Terminal waits when somebody waits for its keys (`waited_for`). A shell that passes keys on always does, so `until_waits` would end while a command still runs. Therefore: a `poll` that asks for `PRI` beside `IN` doesn't count in `sys.rs`, and the shell asks so while a text runs. In return a Terminal counts as waiting when a pseudo-terminal that its front program holds is waited for.
- Who has the window's terminal (`task::holder`) is the shell, as today, and closing a window goes the same way. In front there is now always the shell too, never the program.
- Whether a paste is marked goes by who is in front and asked for it (`Tty::marks`). That is always the shell now. So it turns marks off before it passes a text on and on again for its own editor; what a program asks for in between reaches the window through it and counts as the shell's. After each text it puts right what a program left: marks, mouse, pointer, the second screen.

### Lines that go on

Before a text goes to the kept bash, a second one is asked whether it is whole, and runs nothing: `/bin/bash -O extglob -n`, with the text as its input and `LC_ALL=C`. This also keeps a pasted text whose end is wrong from running its first half. Without `extglob` a pattern like `!(a)` counts as a mistake, also for somebody who turned that on (tried); where the kept bash has it off, that one says so itself.

**A paste of several lines is one text.** It keeps its line ends, where today `edit` makes spaces of them. All but its last line stand above the editor and can't be changed any more; Enter runs the whole, Control+C drops it. The up key brings a text of several lines back in the same way.

| It says | The shell |
|---|---|
| Nothing | Sends the text. Only if it ends in an odd number of `\`, which `bash -n` doesn't mind, it reads on |
| `unexpected end of file`, `unexpected EOF while looking for matching`, or a here-document `delimited by end-of-file` | Shows `...  ` and reads another line. Control+C drops all of it |
| Anything else | Shows it without bash's own file name and number, and runs nothing |

### When it ends

| | |
|---|---|
| The text was `exit` or `exit N` alone, or Control+D at an empty prompt | The terminal closes with that code; `exit` alone is 0, as today, because the window stays open after any other. With a stopped program bash asks first |
| Anything else ended it: `exec`, `set -e` and a failure, a signal, lack of memory. Noticed by waiting for bash itself: others may still hold the terminal | `Bash ended while it ran that line (code 1). Its variables and functions are gone.` The next line starts a new one in the same folder |
| The shell ends | The inner terminal goes, and bash and its programs hear signal 1, as when a window is closed today |

### History

`/home/.history`, one entry each, the last 1,000. An entry of several lines is kept with `\n` and `\\`. Written after each entry by adding to the file, so that two terminals mix and don't overwrite. An entry that begins with a space isn't kept. Mode 600. Control+R searches back. A file that is longer than 1 MB, or can't be read, is left alone, and the terminal has its own history only.

### On the disk

- `/bin/bash` is this computer's, unchanged, as BusyBox is. `add_libraries` brings what it needs. BusyBox's list may have a `bash` too: ours is a file and stands first.
- Bash is under the GNU General Public License, version 3 or later. So a saved build has its complete source, as `save-build.sh` does for BusyBox, and its licence on the disc. **A build without it isn't published.** If 115 is built: the package is in its list.

### Rules for what comes later

- What a program prints is never believed without the key, and a request goes out only after `ready`.
- The shell never decides what a line means by running it.
- Nothing in `answer.rs` may panic, loop for ever or take memory because bash or a program says so.

## Stages

1. **The kept bash at a terminal:** the folder `shell/`, `bash.rs`, `answer.rs`, `start.bash`. Ends with `vim`, `less` and `tmux` used through both terminals, and with `cat` of 50 MB at no less than half of today's speed. If that can't be had, stop and say so.
2. **What AXIOM adds:** the finder, refused files, its commands, `exit`. All tests from before pass on a disk without bash.
3. **Several lines, and history.**
4. **Scripts and the disc:** `#!`, the name `sh`, the source in `save-build.sh` and on the website.

## Done when

- Each row of the table under "Why" in 25 gives bash's answer at the prompt.
- The install line of a well-known program, copied from its website, runs when it is pasted. Write down which.
- A file of 100 lines with `#!/bin/bash`, a function, an array, a `case` and a here-document prints the same here and in AXIOM.
- Opening a Terminal takes no longer than before. The first line takes at most 100 ms more, each later one at most 20 ms.

## Tests

- `tests/bash.rs`, without QEMU: `start.bash` under this computer's bash, with the kinds of line that were tried on 2027-01-01; 2,000 times Control+C at random moments, then a line whose answer must be right; typing ahead; a program that prints marks without the key, and looks for the key in its environment. Marks that are cut short, too long, or have nonsense for a number, a byte at a time.
- In the same file, `read v` left alone for 5 seconds; Control+C in Python's prompt and in `vim` on a number, which stays; `y`, Enter, Control+C at a `sleep`; `readonly c`, `export n=5`, `IFS=e` before the next request.
- `the_prompt_speaks_bash` in `tests/axiom.rs`, in a Terminal: a variable, an array, a loop over three lines, `$( )`, a function, `cd`; Control+C in `while :; do :; done`, then the variable again; Control+Z, `jobs`, `fg`; `vim`, where this computer has it.
- `bash_finds_what_the_shell_found`: `HELLO-WINDOWS`, a name that isn't there, a program that can't run: word for word as before. With a PNG, a PDF and a `#!` line that names nothing: none of their lines runs.
- `bash_that_ends_is_replaced`: `set -e; false`, `exec true`, `kill -9 $$`; then the message, the folder, and a line that works.
- `history_is_kept`: two terminals, a restart, an entry with two lines, one with a space before it, a file of 2 MB.
- `the_prompt_works_without_bash`: a disk without `/bin/bash`; a pipe, a file, a job, a name that isn't there, as today.
- `refused_files_answer_with_their_number`: 13, 2 and 8, each with a file of its kind. `attack`: nothing, no new way into the kernel.

## Open questions

- Jobs in AXIOM's words or bash's? Default: bash's. Everything that is written about bash then fits, and nothing has to be kept in step.
- Is bash started before the first line, so that this one is quick too? Default: no. Most terminals in the tests never need it, and it holds a few MB.
- Should `~/.bashrc` be read? Default: yes, as everywhere. 51 already counts it among the files that need a question of their own.
- Is `set NAME=value` still a variable? Default: no, with bash it is what bash makes of it. Without bash, and in scripts for `/axiom/shell`, it stays.
- May a person have bash's own line editor? Default: by typing `bash`.

## Documents to write from

- The Bash Reference Manual, 5.2: "Interactive Shells", "Job Control", "Bash Builtins" (`PROMPT_COMMAND`, `PS0`, `bind -x`, `command_not_found_handle`).
- POSIX.1-2024, "General Terminal Interface", for who is in front and for `NOFLSH`.
- GNU General Public License, version 3, section 6.
