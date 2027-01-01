#!/usr/bin/env bash
# Makes a new AXIOM disc (an ISO file) from the last commit, once every test passes and it starts,
# and saves it in builds/ with a description of what changed. The newest build is the recommended one.
# Older builds are never touched, and nothing is committed or pushed.
set -euo pipefail

help='./save-build.sh                 run every test, then make, check and save a new build in builds/
./save-build.sh --note "TEXT"   the same, with a remark in its details
./save-build.sh --to FOLDER     save it in another folder'
stop() { echo "No build was saved: $*" >&2; exit 1; }
say() { echo "== $*"; }

root=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
to=$root/builds note=''
while [ $# -gt 0 ]; do
    case $1 in
        --note) note=${2:?--note needs a text after it}; shift 2 ;;
        --to) to=${2:?--to needs a folder after it}; shift 2 ;;
        --help) echo "$help"; exit 0 ;;
        *) echo "There's no flag called $1."; echo; echo "$help"; exit 2 ;;
    esac >&2
done
for p in git cargo qemu-system-x86_64 sha256sum curl flock timeout; do command -v $p > /dev/null || stop "$p isn't installed."; done
mkdir -p "$to" "$root/target"
to=$(cd "$to" && pwd)
exec 9> "$root/target/save-build.lock"
flock -n 9 || stop "another save-build.sh is running."

work=$(mktemp -d "$to/.new-XXXXXX")
trap 'rm -rf "$work"' EXIT
trap 'exit 130' INT TERM

commit=$(git -C "$root" rev-parse HEAD)
short=${commit:0:7}
branch=$(git -C "$root" symbolic-ref -q --short HEAD || echo "none")
left=$(git -C "$root" status --porcelain -- . ':!builds')
if [ -n "$left" ]; then say "These changes aren't in a commit, so they are NOT in this build:"; echo "$left"; fi

# The build gets its own copy of the code, so that it holds what the commit holds and nothing else.
# The copy stays: next time only what changed is compiled again.
say "Building commit $short"
src=$root/target/iso-source
[ -d "$src/.git" ] || git clone -q --no-checkout "$root" "$src"
git -C "$src" fetch -q "$root" "$commit"
git -C "$src" checkout -q --force --detach "$commit"
git -C "$src" clean -ffdxq -e /target
touch "$src/build.rs" # copies BusyBox again, in case this computer has a newer one
unset CARGO_TARGET_DIR
(cd "$src" && cargo build -q) || stop "commit $short doesn't compile."
axiom=$src/target/debug/axiom-os

# A package's source as Ubuntu publishes it, in a new folder: its list, and every file that the list names, checked against it.
source_of() {
    local name=$1 version=$2 to=$3 dsc=${1}_${2#*:}.dsc f
    mkdir -p "$to"
    get() { curl -sSfL --retry 3 --proto '=https' "https://launchpad.net/ubuntu/+archive/primary/+sourcefiles/$name/$version/$1" -o "$to/$1" || stop "$1, part of the source of $name, couldn't be downloaded."; }
    get "$dsc"
    awk '/^[^ ]/ { on = $1 == "Checksums-Sha256:"; next } on && NF == 3 { print $1 "  " $3 }' "$to/$dsc" > "$to/.sums"
    [ -s "$to/.sums" ] || stop "$dsc doesn't list any files."
    while read -r _ f; do
        [[ $f =~ ^[A-Za-z0-9._+~-]+$ && $f != .* ]] || stop "$dsc names a strange file."
        get "$f"
    done < "$to/.sums"
    (cd "$to" && sha256sum --quiet -c .sums) || stop "the source of $name arrived damaged."
    rm "$to/.sums"
}

# The libraries that Brave needs come from this computer too. Without them nobody could install it, and nobody would notice before they try.
packages=$work/packages
"$axiom" --packages > "$packages" || stop "the libraries that Brave needs aren't all here."
say "Getting the source of $(cut -d' ' -f3,4 "$packages" | sort -u | wc -l) packages that libraries on the disc come from"
kept=$root/target/iso-packages
mkdir -p "$kept"
while read -r name version; do
    at=$kept/${name}_${version#*:}
    [ -d "$at" ] || { rm -rf "$at.new"; source_of "$name" "$version" "$at.new"; mv -T "$at.new" "$at"; }
done < <(cut -d' ' -f3,4 "$packages" | sort -u)

# A test that can't check anything counts as failed here.
say "Running every test"
tests=$root/target/save-build-tests.txt
(cd "$src" && AXIOM_NO_SKIP=1 cargo test) > "$tests" 2>&1 < /dev/null 9>&- || { tail -n 60 "$tests" >&2; stop "a test failed on commit $short. Everything the tests printed is in $tests."; }
passed=$(awk '/^test result: ok/ { n += $4 } END { print n + 0 }' "$tests")
[ "$passed" -gt 0 ] || stop "no tests ran."

# BusyBox comes from this computer. Its licence asks for its source to be offered along with it.
busybox='' box='' version=''
for p in /usr/bin/busybox /bin/busybox; do if [ -e $p ]; then busybox=$p; break; fi; done
if [ -n "$busybox" ]; then
    owner=$(dpkg-query -S "$busybox" 2> /dev/null | cut -d: -f1) || stop "$busybox isn't from an Ubuntu package, so its source can't be found."
    read -r name version <<< "$(dpkg-query -W -f '${source:Package} ${source:Version}' "$owner")"
    libc=$(dpkg-query -W -f '${Built-Using}' "$owner")
    box=busybox-${version#*:}
    if [ ! -d "$to/sources/$box" ]; then
        say "Getting the source of BusyBox $version"
        source_of "$name" "$version" "$work/source"
        cat > "$work/source/README.md" <<END
# Source of the BusyBox on AXIOM's discs

The discs hold an unmodified copy of BusyBox $version, the program in Ubuntu's package \`$owner\`.
BusyBox is under the GNU General Public License, version 2. This folder holds its complete source as
Ubuntu publishes it; the licence is the file \`LICENSE\` inside \`${name}_*.orig.tar.bz2\`.

That program, and AXIOM's own Linux programs, also contain parts of the GNU C Library, which is under
the GNU Lesser General Public License, version 2.1 or later. Its source isn't stored here. BusyBox was
built with ${libc:-an unknown version}: https://launchpad.net/ubuntu/+source/glibc
END
    fi
fi

# ---- What this build is ----
last=$(find "$to" -mindepth 1 -maxdepth 1 -type d -name '[0-9][0-9][0-9][0-9]-*' -printf '%f\n' | sort | tail -1)
number=0001
[ -z "$last" ] || number=$(printf '%04d' $((10#${last:0:4} + 1)))
build=$number-$(date -u +%F)-$short
iso=axiom-$build.iso
files=axiom-$build-files.start
sources=axiom-$build-sources.tar
before=
[ -z "$last" ] || before=$(sed -n 's/^- Commit: //p' "$to/$last/details.md" | head -1)
log() { git -C "$root" --no-pager "$@"; }
code() { sed 's/^/    /'; } # four spaces make Markdown show it as it is
{
    echo "# AXIOM build $number"
    echo
    echo "- Made: $(date -u '+%F %H:%M') UTC"
    echo "- Commit: $commit"
    echo "- Commit date: $(TZ=UTC log show -s --format=%cd --date=format-local:'%F %H:%M' "$commit") UTC"
    echo "- Branch: $branch"
    echo "- Latest change: $(log show -s --format=%s "$commit")"
    [ -z "$note" ] || echo "- Note: ${note//$'\n'/ }"
    echo "- Built with: $(cd "$src" && rustc --version)"
    echo "- Checked with: $(qemu-system-x86_64 --version | head -1)"
    echo "- BusyBox: ${version:-not included}"
    echo "- Brave: not on this disc. AXIOM gets it from brave.com when somebody asks for it"
    echo
    echo "## The latest change"
    echo
    # Lines such as Co-Authored-By hold e-mail addresses.
    log show -s --format=%B "$commit" | { grep -viE '^[a-z-]+-by:' || true; } | code
    if [ -z "$last" ]; then
        echo "## Every change so far"
        echo
        echo "This is the first saved build."
        echo
        log log --format='%h %cs %s' "$commit" | code
    elif [ "$before" = "$commit" ]; then
        echo "## Changes since build ${last:0:4}"
        echo
        echo "None: both were made from the same commit."
    elif ! git -C "$root" merge-base --is-ancestor "$before" "$commit" 2> /dev/null; then
        echo "## Changes since build ${last:0:4}"
        echo
        echo "Build ${last:0:4} was made from commit ${before:0:7}, which isn't part of this one's history. The last 20 changes:"
        echo
        log log -20 --format='%h %cs %s' "$commit" | code
    else
        echo "## Changes since build ${last:0:4}"
        echo
        log log --format='%h %cs %s' "$before..$commit" -- . ':!builds' | code
        echo
        echo "Files:"
        echo
        log diff --stat=100 "$before" "$commit" -- . ':!builds' | code
    fi
    echo
    echo "## Libraries from Ubuntu"
    echo
    echo "Brave needs these libraries of a system, so they are on the disc, unmodified. Each package is named with its version. Their licences are on the disc, in \`/usr/share/doc\` and \`/usr/share/common-licenses\`."
    echo "Their source, as Ubuntu publishes it, is the file \`$sources\` of the release \`build-$number\`: https://github.com/barriellaw/AXIOMOS/releases/tag/build-$number"
    echo
    cut -d' ' -f1,2 "$packages" | code
} > "$work/about.md"

# ---- Making and checking it ----
mkdir "$work/build"
"$axiom" --iso "$work/build/$iso" --about "$work/about.md" > /dev/null || stop "the disc couldn't be made."
size=$(stat -c %s "$work/build/$iso")
[ "$size" -lt $((100 << 20)) ] || stop "the disc is $((size >> 20)) MB, and GitHub refuses files over 100 MB."
for p in "$HOME" "$root"; do if [ ${#p} -gt 1 ] && grep -qaF "$p" "$work/build/$iso"; then stop "the disc has the folder name $p in it, which would be published."; fi; done
# The disc has a list of its files. AXIOM itself replaces the other two that could tell, so only the disc can say; the workshop refuses all three.
if grep -qaF /usr/share/zoneinfo/localtime "$work/build/$iso"; then stop "the disc has the time zone of this computer, which would be published."; fi
# Brave Software hasn't said that anybody may pass Brave on.
if grep -qaF -e brave_100_percent.pak -e chrome_crashpad_handler "$work/build/$iso"; then stop "the disc has Brave itself on it, which mustn't be published."; fi
if ! grep -qaF https://brave-browser-apt-release.s3.brave.com/ "$work/build/$iso"; then stop "the disc doesn't offer to install Brave."; fi
# Where AXIOM keeps its files is long, but only its start isn't empty.
"$axiom" --new-data "$work/files" || stop "a file for AXIOM's files couldn't be made."
head -c 4096 "$work/files" > "$work/build/$files"
long=$(stat -c %s "$work/files")
cmp -s <(tail -c +4097 "$work/files" | head -c 65536) <(head -c 65536 /dev/zero) || stop "the start of a file for AXIOM's files is longer than 4 KB."
rm "$work/files"

say "Starting AXIOM from the disc"
cp "$work/build/$files" "$work/files"
truncate -s "$long" "$work/files"
cat > "$work/check.sh" <<'END'
cat /axiom/build.txt
/programs/hello-linux
/programs/hello-windows.exe
echo Ada | /programs/hello-dos.com
END
[ -z "$busybox" ] || echo "busybox echo BusyBox runs too" >> "$work/check.sh"
timeout 600 "$axiom" --cd "$work/build/$iso" --data "$work/files" --script "$work/check.sh" > "$work/said" 2>&1 < /dev/null || { cat "$work/said" >&2; stop "AXIOM didn't start from the disc, or the check failed in it."; }
for w in "- Commit: $commit" "Hello from a Linux program!" "Hello from a Windows program!" "Nice to meet you, Ada." ${busybox:+"BusyBox runs too"} "script finished with 0"; do
    grep -qF -- "$w" "$work/said" || { cat "$work/said" >&2; stop "AXIOM started from the disc but didn't print: $w"; }
done

# ---- Saving it ----
# Too large for the repository, so it goes with a release.
tar -C "$kept" --sort=name --owner=0 --group=0 --numeric-owner -cf "$root/target/$sources" $(cut -d' ' -f3,4 "$packages" | sort -u | sed 's/ [0-9]*:/ /; s/ /_/')
sum=$(sha256sum "$work/build/$iso" | cut -d' ' -f1)
echo "$sum  $iso" > "$work/build/$iso.sha256"
{
    cat "$work/about.md"
    echo
    echo "## The file"
    echo
    echo "- Name: $iso"
    echo "- Size: $size bytes"
    echo "- SHA-256: $sum"
    echo "- SHA-256 of $sources: $(sha256sum "$root/target/$sources" | cut -d' ' -f1)"
    echo
    echo "All $passed tests passed on this commit. AXIOM started from this disc and ran a Linux, a Windows and a DOS program before the build was saved."
} > "$work/build/details.md"
if [ -d "$work/source" ]; then mkdir -p "$to/sources"; mv -T "$work/source" "$to/sources/$box"; fi
mv -nT "$work/build" "$to/$build"
[ ! -e "$work/build" ] || stop "$to/$build is already there."

# The list is made from the folders each time, so it can't disagree with them.
{
    echo "# Saved builds of AXIOM"
    echo
    echo "Written by \`save-build.sh\`; changes made here by hand are lost."
    echo
    echo "## Recommended: build $number"
    echo
    echo "**[$iso]($build/$iso)** ([details]($build/details.md)). \`latest\` always leads to the newest build."
    echo
    echo "AXIOM keeps its files in a file on your computer. Make that once, from the small one beside the disc. It can grow to 2.5 GB, and takes up only what is used:"
    echo
    echo "    install -m 600 $files axiom-files.img"
    echo "    truncate -s $((long >> 20))M axiom-files.img"
    echo
    echo "Then start AXIOM with QEMU and its OVMF firmware:"
    echo
    echo "    qemu-system-x86_64 -machine q35 -accel kvm -accel tcg -cpu max -m 2560 -vga std -bios /usr/share/ovmf/OVMF.fd -nic user,model=virtio-net-pci -device virtio-rng-pci -cdrom $iso -drive file=axiom-files.img,format=raw,if=virtio,werror=report"
    echo
    echo "At the first start AXIOM offers to install the web browser Brave, which it gets from brave.com. That is what the 2,560 MB of memory are for; without Brave, 1,024 are enough."
    echo
    echo "Programs in AXIOM can reach the Internet, your home network and services on this computer. With \`-nic none\` instead, they can't. Without \`-drive\` and what follows it, new files are lost when AXIOM is turned off."
    echo
    echo "With this repository and Rust, \`cargo run -- --cd builds/$build/$iso\` does all of that."
    echo
    echo "## All builds"
    echo
    echo "| Build | Made | Commit | Latest change |"
    echo "|---|---|---|---|"
    find "$to" -mindepth 1 -maxdepth 1 -type d -name '[0-9][0-9][0-9][0-9]-*' -printf '%f\n' | sort -r | while read -r b; do
        field() { sed -n "s/^- $1: //p" "$to/$b/details.md" | head -1; }
        change=$(field "Latest change" | sed 's/[][\\|<>`*_]/\\&/g')
        mark=; [ "$b" != "$build" ] || mark=" **recommended**"
        made=$(field Made) hash=$(field Commit)
        echo "| [${b:0:4}]($b/details.md)$mark | $made | ${hash:0:7} | $change |"
    done
    [ ! -d "$to/sources" ] || { echo; echo "\`sources\` holds the source code of BusyBox, which is on the discs. The source of the other packages on a disc is with its release on GitHub: its details say where."; }
} > "$work/README.md"
mv "$work/README.md" "$to/README.md"
ln -s "$build" "$work/latest"
mv -T "$work/latest" "$to/latest"

say "Saved $to/$build/$iso ($((size >> 20)) MB)"
echo "The licences of the libraries on it ask for their source to be offered as well. It is in"
echo "  target/$sources ($(($(stat -c %s "$root/target/$sources") >> 20)) MB)"
echo "**Publish it before the disc**, as a file of a release named build-$number on GitHub, where the details say that it is:"
echo "  gh release create build-$number target/$sources --title 'Source for AXIOM build $number' --notes 'The source of the libraries on the disc.'"
if [ "$to" = "$root/builds" ]; then
    paths="builds/$build builds/README.md builds/latest${box:+ builds/sources/$box}"
    echo "Nothing has been committed. To keep it in the repository:"
    echo "  git add $paths"
    echo "  git commit -m 'build: save AXIOM build $number' -- $paths"
fi
