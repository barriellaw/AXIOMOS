#!/usr/bin/env bash
# Runs one test many times and counts how often it fails:
#   ./again.sh NAME [TIMES] [AT ONCE] [busy]
# Each run is a process of its own with a folder of its own, because the tests name their files after the process. `busy` keeps every processor of
# this computer at work beside it. Everything runs behind this computer's other programs (`nice`). Ends with 0 when all passed, 1 when one failed,
# 2 when it couldn't be run.
set -uo pipefail
cd "$(dirname "$0")" || exit 2
name=${1:-} times=${2:-50} once=${3:-8} busy=${4:-}
no() { echo "again.sh: $1" >&2; exit 2; }
[ -n "$name" ] || no "say which test: ./again.sh NAME [TIMES] [AT ONCE] [busy]"
[[ $times =~ ^[1-9][0-9]{0,5}$ && $once =~ ^[1-9][0-9]{0,2}$ ]] || no "how often and how many at once are numbers from 1 on"
[ -z "$busy" ] || [ "$busy" = busy ] || no "the fourth word can only be: busy"
mkdir -p target && exec 9>target/again.lock
flock -n 9 || no "it is running already, and a second one could build other tests under it"

# Nothing that is started gets the lock: a compiler's cache server stays after the build, and would hold it.
built=$(cargo test --no-run 2>&1 9>&-) || { echo "$built" >&2; no "the tests don't build"; }
# Which file has the test. A whole name counts more than a part of one. Two files can have tests of one name: then `crypto:name` says which.
files=() found=() part=()
while read -r file; do
    [[ $file == /* ]] || file=$PWD/$file
    of=${file##*/} of=${of%-*}
    while read -r test; do
        files+=("$file")
        for it in "$test" "$of:$test"; do [ "$it" = "$name" ] && found+=("$((${#files[@]} - 1)) $of:$test"); done
        [[ $of:$test == *"$name"* ]] && part+=("$((${#files[@]} - 1)) $of:$test")
    done < <("$file" --list 2>/dev/null | sed -n 's/: test$//p')
done < <(sed -n 's/^ *Executable .*(\(.*\))$/\1/p' <<<"$built")
[ ${#found[@]} -gt 0 ] || found=("${part[@]}")
[ ${#found[@]} -gt 0 ] || no "there is no test \"$name\""
[ ${#found[@]} -eq 1 ] || { printf '%s\n' "${found[@]#* }" | head -20 >&2; no "\"$name\" fits more than one test"; }
file=${files[${found[0]%% *}]} test=${found[0]#*:}
# Not `grep -q`: it ends early, and then the other side fails.
"$file" --list --ignored 2>/dev/null | grep -xF "$test: test" >/dev/null && no "$test is only run by hand or inside AXIOM"

where=$(mktemp -d /tmp/axiom-again-XXXXXX) || exit 2
# With this every job is a group of its own, and can be ended with all that it started.
set -m
jobs=()
stop() { { for j in "${jobs[@]}"; do kill -- "-$j"; done; wait "${jobs[@]}"; } 2>/dev/null; jobs=(); }
trap stop EXIT
trap 'stop; sleep 1; rm -f "$where"/[0-9]*/*.img; echo "Stopped. What there was is in $where" >&2; exit 2' INT TERM
export AXIOM_NO_SKIP=1
if [ "$busy" ]; then
    export AXIOM_BUSY=1 # the tests' time limits are four times as long then
    for _ in $(seq "$(nproc)"); do nice -n 10 bash -c 'while kill -0 $PPID 2>/dev/null; do for ((i = 0; i < 1000000; i++)); do :; done; done' 9>&- & jobs+=($!); done
fi
one() {
    local to=$where/$1
    mkdir "$to" && TMPDIR=$to nice -n 10 "$file" --exact "$test" >"$to/output.txt" 2>&1
    # Zero tests passed is no pass.
    if grep -q "^test result: ok. 1 passed" "$to/output.txt"; then rm -rf "$to"; echo passed; else echo failed; fi
}
export -f one; export where file test
seq "$times" | xargs -P "$once" -I{} bash -c 'one {}' >"$where/all" 9>&- &
jobs+=($!)
# Waited for this way, a signal is heard at once.
wait $! 2>/dev/null
stop
passed=$(grep -cx passed "$where/all") failed=$(grep -cx failed "$where/all")
echo "$test: $((passed + failed)) runs: $passed passed, $failed failed"
if [ "$passed" -eq "$times" ]; then rm -rf "$where"; exit 0; fi
# What follows "panicked at" says what was wrong; for a text that is missing that can be the next line.
for f in "$where"/[0-9]*/output.txt; do sed -n "/^thread '.* panicked at /,\$p" "$f" | sed 1d | grep -v '^$' | head -2 | tr '\n' ' ' | cut -c1-200; echo; done | sort | uniq -c | sort -rn | head -20
echo "All that they said is in $where"
if grep -qs "is missing and AXIOM_NO_SKIP is set" "$where"/[0-9]*/output.txt; then exit 2; fi
exit 1
