# 119. Nova, AXIOM's own language

**Status:** Not built.
**Needs first:** 118; 41 for real work side by side; 28 for `delete` that can be taken back.

## Why

The owner wants AXIOM to have a programming language of its own, which its shell understands beside bash and others. Decided by the owner on 2027-01-01:

| | |
|---|---|
| Name | Nova. Files end in `.nova` |
| What it is | A full programming language, with the good sides of bash, Rust and other popular ones. It may take long to build |
| First use | Scripts that run the computer: files, programs, settings, timed jobs |
| Look | Plain words |
| How it runs | Compiled to machine code, by a generator of our own |
| Which language is it? | The shell finds out, and asks when it can't tell |
| Order | After bash in the shell (118) |

What a person can't do today: write a script for AXIOM without learning bash, whose mistakes are silent. A name with a space in it becomes two, a variable that isn't set is nothing, and after a command that failed the next one runs.

## In scope

- The language, its compiler, and the program `nova` that runs, checks, tests and builds files.
- Nova at the prompt, beside bash.
- Blocks of other languages in a Nova file: bash first, then Python.
- Windows made with AXIOM's kit, as the last stage.

## Out of scope

- Windows batch files: 17 runs them as files. Typing them at the prompt comes after that, in a spec of its own.
- **PowerShell.** Tried on 2027-01-01: PowerShell 7, as Microsoft makes it for Linux, starts in AXIOM and ends with `Failed to create CoreCLR, HRESULT: 0x8007FF02`. Just before, it asked for call 149 (`mlock`), which AXIOM doesn't have, and for 324 (`membarrier`), which it refuses. Whether these are the reason isn't known. It takes 178 MB, so it would be an app to install, not a part of AXIOM.
- A store of packages for Nova, and an editor for it. Nova on other processors than x86-64.
- Code that is made better while it runs, and Rust's speed.

## Design

**Phrases for what scripts do most, ordinary calls for all else.** `move photo to "/home/big"` reads like a sentence, but a language of sentences only is one where nobody can guess the next. So there is a short, fixed list of phrases, and nobody can add to it. Everything else is `name(a, b)` and `thing.part`.

**What is taken from others, and what isn't:**

| From | Taken | Left out |
|---|---|---|
| Bash | Programs, `\|`, `>`, file patterns, one-line use | Words that fall apart at spaces, silence after a failure |
| Rust | Kinds checked before anything runs, no "null", problems that can't be overlooked, `match` that must name every case | Ownership and lifetimes, macros |
| Python | Lists and maps that are easy to write, `{name}` in text | Kinds found out while running, blocks by indentation |
| Go | One program that does all; work side by side in two lines | Passing each error on by hand |
| Swift | Values that are copied, never shared behind one's back | Classes |

**Values, not references.** A list, map or record given to somebody else behaves as a copy; inside, it is copied only when one side changes it. So two names never change the same thing, nothing can point back to itself, and counting who still uses a piece of memory is enough to give it back. No collector, no ownership rules. Turned down: a garbage collector (pauses, and much more to get right).

**Nova is a program of its own, `/axiom/nova`, also at the prompt.** The shell keeps one running behind it as it keeps bash (118), with the same two pipes and the same answers. Machine code that goes wrong, or never ends, then can't take the terminal with it. Turned down: the compiler inside the shell's own process.

**One way through the compiler.** Text, tree, checked tree, simple steps, machine code in memory, run. `nova build` writes the same machine code into a file. There is no second engine that could answer otherwise, but the tests have one: a slow reader of the simple steps, to compare with.

**The machine code is plain at first.** Each value has a place on the stack; registers only within one step. Then the values used most stay in registers. Turned down: Cranelift and LLVM. The owner chose a generator of our own.

## Where it goes

| File | Change |
|---|---|
| `system/userland/src/nova/mod.rs` | **new**. What the parts share: kinds, places in the text, problems |
| `system/userland/src/nova/words.rs` | **new**. Text to words |
| `system/userland/src/nova/tree.rs` | **new**. Words to a tree; also "this could go on" |
| `system/userland/src/nova/check.rs` | **new**. Names and kinds |
| `system/userland/src/nova/steps.rs` | **new**. Tree to simple steps |
| `system/userland/src/nova/x64.rs` | **new**. Steps to machine code, as bytes |
| `system/userland/src/bin/nova/main.rs` | **new**. `run`, `check`, `test`, `build`, and `--keep` for the shell |
| `system/userland/src/bin/nova/memory.rs` | **new**. Memory for code, starting it, Control+C |
| `system/userland/src/bin/nova/support.rs` | **new**. What the machine code calls: texts, lists, files, programs |
| `system/userland/src/bin/nova/others.rs` | **new**. Blocks of other languages |
| `system/userland/src/bin/shell/main.rs`, `system/userland/src/bin/shell/which.rs` | **new** (the first from 118). Which language a line is |
| `system/kernel/src/exec.rs` | `Family::Nova` for files that end in `.nova`, routed to `/axiom/nova` |
| `system/kernel/src/desktop.rs` | `badge` gets an arm |
| `build.rs` | `put` for `axiom/nova`, link `/bin/nova` |
| `tests/nova.rs`, `tests/nova/` | **new**. The compiler without QEMU, and its samples |
| `docs/NOVA.md` | **new**. The language for people who learn it. Every sample in it is run by a test |
| `docs/ARCHITECTURE.md`, `docs/EXTENDING.md`, `AGENTS.md` | The new parts, and the rules below |

## Contracts

### A program

```
# Moves large photos away.
define move_large with place: text, limit: size gives whole
    var moved = 0
    for each photo in files in place where photo.size > limit
        move photo to "/home/big" or else
            print "Couldn't move {photo.name}: {problem}"
            skip
        end
        moved = moved + 1
    end
    give moved
end

let count = move_large("/home/photos", 5 MB)
let newest = output of ls -t /home/big | head -1
print "Moved {count}. Newest: {newest}"
```

### Text of a program

- UTF-8. `#` begins a comment. A statement ends with its line, unless the line ends in `,`, an operator or inside open brackets. Indentation means nothing; `nova check` mentions when it misleads.
- Names: a letter, then letters, digits and `_`. Small and large letters differ. The words of the language can't be names.
- Blocks end with `end`.

### Kinds of value

| Kind | Written | |
|---|---|---|
| `whole` | `42`, `1_000` | 64 bits with a sign. Too large is a problem, never another number |
| `decimal` | `2.5` | 64-bit floating point. `whole` becomes `decimal` only by `decimal(x)` |
| `truth` | `true`, `false` | Nothing else counts as true or false |
| `text` | `"Hi {name}"` | UTF-8. In it `{...}` holds a value; `\{`, `\"`, `\\`, `\n`, `\t` |
| `size` | `5 MB`, `3 KB`, `2 GiB` | Bytes. `MB` is 1,000,000 and `MiB` 1,048,576 |
| `duration` | `3 seconds`, `200 ms`, `2 hours` | |
| `time` | `now()` | Shown in the zone of the computer |
| `file` | `file("a.txt")` | A path, which need not exist. Any bytes, as Linux has them. `.name`, `.path`, `.size`, `.changed`, `.exists`, `.is_folder` |
| `list of T` | `[1, 2, 3]` | From 0. Outside it: a problem |
| `map of K to V` | `["a": 1]`, empty `[:]` | Keeps its order |
| `maybe T` | `nothing`, or a value | The only way not to have a value. It must be looked at before use |
| Records | `record Photo` with lines `name: text`, `end` | Made by `Photo(name: "a")` |
| Choices | `choice Shape` with lines `Circle(radius: decimal)`, `Empty`, `end` | Looked at with `match` |

**Numbers.** `+`, `-`, `*` keep the kind. `/` between two `whole` gives a `decimal`: `7 / 2` is 3.5. `quotient(7, 2)` is 3, `remainder(7, 2)` is 1. A `size` or `duration` times or divided by a number stays one; divided by its own kind it gives a `decimal`.

A `define` can be handed to another by its name, as in `sorted(photos, by: age)`. Its kind is written `define(Photo) gives whole`. There are no functions without a name, and none that remembers what was around it.

Kinds are written for what goes into and comes out of a `define` and in records and choices. Everywhere else the compiler finds them. In a `define`, a single capital letter stands for any kind: `define first with items: list of T gives maybe T`.

### Statements

| | |
|---|---|
| `let x = 1` | A name for good |
| `var x = 1`, then `x = 2` | One that changes. `x.part = 2` and `x[0] = 2` too |
| `if C`, `else if C`, `else`, `end` | `and`, `or`, `not`; `is`, `is not`, `<`, `<=`, `>`, `>=`, `contains`, `is empty` |
| `if x is there as y` | For a `maybe`: inside, `y` is the value |
| `for each x in LIST where C`, `end` | `where` may be left out. Also over `1 to 10`, and `k, v` of a map |
| `while C`, `repeat N times`, `end` | |
| `leave`, `skip` | End the loop; go to its next turn |
| `match V`, `when PATTERN`, `else`, `end` | Every case, or `else`. Otherwise it isn't compiled |
| `define NAME with A: KIND, B: KIND gives KIND`, `end` | `with` and `gives` may be left out. `give V` ends it |
| `stop`, `stop with "why"` | Ends the program: with 0, or with the text on error output and 1 |
| `use "other.nova"` | Its `define`, `record` and `choice`, but not those with `private` before them. Nothing else may stand in such a file, and circles are refused |
| `test "what"`, `check C`, `end` | Run by `nova test` only |

### Phrases

The whole list. None begins with a word that is a command of bash or BusyBox, or a common program of Debian; `no_phrase_is_a_command` holds that. So it is `save` and not `write`, `create` and not `make`, `pause` and not `wait`.

| Phrase | |
|---|---|
| `print V` | And a new line |
| `ask "Question"` | Gives the line that is typed, as `maybe text`: `nothing` at the end of input |
| `files in F` | What lies in the folder, by name, without hidden ones. `files in F and below`; `files like "*.jpg" in F` |
| `move A to B`, `copy A to B` | Into B if that is a folder. **Never over something that is there:** that is a problem, unless `replacing` stands at the end |
| `delete A` | To the bin of 28. Until that is built: for good, files and empty folders only. `delete A and everything in it` for a folder that isn't empty |
| `create folder F` | With those above it. No problem if it is there |
| `save T to F`, `add T to F` | The whole file, by a second file and a change of name; or at its end |
| `text of F` | What is in it. Not UTF-8: a problem. `bytes of F` takes any |
| `pause D` | |
| `run COMMAND`, `output of COMMAND`, `outcome of COMMAND` | See below. Not `code of`: `code` starts a well-known editor |
| `share X` | At the prompt: bash gets it as `$X` |

Everything else is a function or a part: `split(t, ",")`, `join(l, ", ")`, `replace(t, "a", "b")`, `sorted(l)`, `t.length`, `t.lines`, `t.upper`, `t.trimmed`, `l.first`, `number(t)`, `environment("HOME")`, `arguments()`, `fetch(address)`. `docs/NOVA.md` has the list, and a name gets into it with a test.

### Problems

- Whatever can fail either gives its value or has a **problem**: a text, a kind (`missing`, `exists`, `refused`, `full`, `ended`, `other`) and the line.
- `DOES or else VALUE`, or `DOES or else`, a block and `end`: inside, `problem` is there. The block gives a value with `give`, or leaves with `skip`, `leave`, `stop`.
- **Without `or else` the function ends and its caller has the problem.** At the top the program ends with 1. So nothing goes on after a failure by accident.
- `nova check --problems FILE` lists every line that can have one without an `or else`.
- Numbers that are too large, a division by zero, a place outside a list and calls that go too deep are problems too, of the kind `other`.

```
photos.nova, line 4: "/home/big" isn't there, so "a.jpg" wasn't moved.
   4 |     move photo to "/home/big"
Nothing after that line was run.
```

Mistakes in a program are told in the same form before anything runs, at most 10, with what would be right where that is known: `line 7: "cout" isn't known. Did you mean "count"?`

### Commands

- `run`, `output of` and `outcome of` take the rest of the line as a bash command, with its `|`, `>` and patterns. They need bash on the disk (118).
- **`{name}` in it is one word, whatever is in it:** spaces, quotes, `;` and `$( )` do nothing. A list becomes one word for each thing. It is done by giving bash the values as variables of its own and writing `"${__n1}"`, never by writing the value into the command. Inside double quotes it is `${__n1}`; inside single quotes `{name}` stays as it is. `{` belongs to Nova only when a name that Nova knows and `}` follow, and no `$` stands before it. So `{1..3}` and `${x}` stay bash's.
- A value that begins with `-` can still be an option for the program: `nova check` says so and proposes `--`.
- Each is a bash of its own, with `pipefail`, and the code 141 counts as 0: a program whose reader had enough, as in `ls | head -1`, hasn't failed. At the prompt too: bash's functions and variables that aren't exported aren't there.
- `run` shows what the command prints. `output of` gives it without the last line ends, as text. An end with another code than 0 is a problem, `"grep" ended with code 1.` `outcome of` gives the code as a `whole` and has no problem for it.

### Blocks of other languages

```
let totals = output of python with prices
    import statistics
    print(statistics.mean(prices))
end python
```

- `LANGUAGE`, maybe `with` names, lines, `end LANGUAGE` at the start of a line. The lines are taken as they are, without what all of them are indented by.
- The names become variables of that language: texts, numbers, truths, lists and maps of these; files as texts. They go over as JSON by file number 3, for bash as variables and arrays, never as text of the program.
- `bash` and `python` (`/usr/bin/python3`, which 11 makes work; without it: `This needs Python, which isn't on this computer.`). Others get in by a row in a table in `others.rs`: how to start it, and its few lines that read file number 3.

### `nova`

| | |
|---|---|
| `nova FILE ARGUMENTS`, or the file itself | Compiles in memory and runs. `#!/axiom/nova` may be its first line |
| `nova check FILE` | Only says what is wrong |
| `nova test FILE` | Runs its tests, one line each. 0 or 1 |
| `nova build FILE -o NAME` | A program |
| `nova` | Nova at a prompt of its own |

**A built program** is a copy of `/axiom/nova` with the machine code behind it, and at the very end 32 bytes: `NOVACODE`, the version, the code's length and a sum. `nova` looks for them in its own file first. It is an ordinary static Linux program, and runs on Linux too, but for what only AXIOM has.

### At the prompt

The shell keeps a second program, `/axiom/nova --keep`, started with the first Nova line, by the rules of "The kept bash" in 118: pipes, answers, who is in front, what happens when it ends. Names made in one line are there in the next. `define` with a name that is there takes its place. Control+C makes a running line have the problem `You stopped it.`; names stay. It is looked for at the end of each turn of a loop and at each call.

**Folder and environment.** Both answer with their folder, and the shell tells the other before its next line. Before a Nova line that follows a bash line, the shell asks bash for what it exports. Names of Nova reach bash by `share` only.

**Which language.** Nothing is run to find out.

1. `nova: LINE` and `bash: LINE` say it.
2. `tree.rs` reads the line, knowing the names that Nova has by now. A name that isn't known, where it isn't being made, means: not Nova.
3. Not Nova: bash. But when the line begins as a statement or phrase of Nova, and bash would start nothing by that name, Nova's reason is told and nothing runs: `print cout` is a slip in Nova, not a missing program. With an error in both: `This is neither Nova nor bash.`, then the reason of the one that read further.
4. Nova, and the first word is nothing that bash would start (`type -t` in the kept bash, which runs nothing; `$?` stays as it was): Nova.
5. Nova, and bash knows the word: `bash -n` decides. Not whole for bash: Nova. Otherwise the person is asked.
6. Could go on in Nova, in bash, or in both: `...  `, and again with the next line. `if true` is open, `then` decides it.

`let NAME = VALUE` with spaces around `=` is always Nova, though `let` is a command of bash: there this always fails. `let x=5` is always bash.

```
This can be read in two ways:
  1  Nova     shows the value of "sort"
  2  command  starts /usr/bin/sort
Type 1 or 2. Enter alone runs nothing.
```

**Nobody is asked** in a script, after `-c`, in a service or from a pipe. There a file's `#!` or its ending says it, and without either it is for `/axiom/shell`, as today.

### Safety

- Memory for code is written first and then made to run, never both at once.
- Nothing in `words`, `tree`, `check`, `steps` and `x64` may panic, loop for ever, or take memory because a program says so. They make no system calls, and `unsafe` is in `memory.rs` and `support.rs` only.
- Limits, each with a sentence: 16 MB of text, 256 blocks or brackets inside each other, 1,000,000 steps in one function, 64 MB of code, 1,000 files by `use`.
- Letting go of a value walks a list, never itself: a `choice` can hold a million others, each in the last.
- Calls may go as deep as 64 MB of stack allow. The code asks at each call; a page that can't be used lies behind it.
- A Nova program may do what its user may. It is no cage: 51 and 73 are for that.

## Stages

Each ends with programs in `tests/nova/` that run here and in AXIOM.

1. **The smallest whole way:** `whole`, `truth`, `text`, `let`, `var`, `if`, `while`, `repeat`, `define`, `print`, from text to machine code, with the slow reader beside it. `nova FILE`.
2. **Values and problems:** lists, maps, records, choices, `maybe`, `match`, `or else`, `for each`; memory given back.
3. **Scripts:** files, sizes, times, all phrases, `run` and its kin; `.nova` files start by name and by a double-click. **From here on it is what the owner asked for first.**
4. **At the prompt:** `--keep`, `which.rs`, the question.
5. **Larger programs:** `use`, kinds that stand for any, `nova test`, `nova build`, `docs/NOVA.md` whole.
6. **Other languages:** blocks of bash and Python.
7. **Speed:** values in registers, small functions put where they are called.
8. **Side by side:** `do together` with `end`, and `for each ... together, at most 4`. What is changed inside can't be seen outside: that isn't compiled.
9. **Windows,** with the kit of 35. How it looks in Nova is written down before this stage, in this spec.

## Done when

- The program under "A program" does what it says, with photos whose names have spaces, quotes and line ends.
- Three real scripts of AXIOM's owner, written in bash before, are in Nova and in use, one of them as a timed job (63).
- Five people who have never programmed read the program above and say what it does; at least four are right. They then change the size and the folder without help.
- Of 100 ordinary bash lines and 100 Nova lines at the prompt, none goes to the wrong language, and at most 5 lead to a question.
- After stage 1, a loop that adds up a thousand million numbers takes at most 10 times as long as Rust's (`opt-level` 2), after stage 7 at most 3 times.
- From Enter to what a one-line program prints: at most 30 ms, with Nova already kept.

## Tests

- `tests/nova.rs`, without QEMU, on this computer's processor:
  - each file in `tests/nova/` beside what it should print, by machine code and by the slow reader;
  - programs made at random, which both must answer alike;
  - nonsense and cut-off programs for each part of the compiler;
  - every mistake in the lists of messages, word for word;
  - `no_phrase_is_a_command`, against `compgen -b`, BusyBox's `--list` and a list of Debian's common programs kept beside it;
  - `{name}` with `; rm -r x`, `$(x)`, quotes of both kinds, line ends, `*`, and nothing at all;
  - memory: after a program that makes and drops a million lists, all is given back.
- `the_guide_to_nova_is_true`: every sample in `docs/NOVA.md`.
- `which.rs`: the 200 lines, in `tests/nova/lines.txt`.
- In `tests/axiom.rs`: `nova_runs`, a script, a built program, one started by a double-click; `nova_and_bash_share_a_prompt`, with Control+C in a loop without end, the question answered by 1, 2 and Enter, `share`, and `cd` seen by both.
- `attack`: nothing new in the kernel but `identify`. A file `x.nova` full of nonsense, and one of 17 MB, are refused in words.

## Open questions

- May the shell remember an answer to "two ways"? Default: no. The same word can mean the other thing in the next line.
- Does a double-click on a `.nova` file run it or show it? Default: run, in a Terminal that stays open, as for other programs. 51 asks before a program from the Internet starts.
- Names and words in other languages than English? Default: names may have any letter, the words of the language are English.
- Is there a promise that programs go on working? Default: not before stage 5. Until then `nova` may change, and says so in `docs/NOVA.md`. Then 62's rules.
- Does Nova belong into other systems? Default: built programs run on Linux as they are; nothing is published apart from AXIOM until the owner asks.
- The name is also that of several small languages and of an editor. Default: it stays. Nobody has looked at trademarks: **Not confirmed**; to be done before Nova is published by itself.

## Documents to write from

- Intel's "Software Developer's Manual", volume 2, for the instructions. The System V ABI for x86-64, for calls into `support.rs`.
- The Bash Reference Manual, 5.2: "Shell Expansions" and "Quoting".
- For ideas only, no code: The Rust Reference, The Swift Programming Language ("Structures and Classes", "Error Handling"), the Go specification.
- RFC 8259 (JSON).
