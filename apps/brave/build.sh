#!/usr/bin/env bash
# Builds Brave from its source in a container, as recipe.toml beside this file says. Takes hours, 60 GB of disk and 16 GB of memory or more.
#
#   ./build.sh FOLDER image     makes the container's image
#   ./build.sh FOLDER fetch     gets the sources: tens of gigabytes
#   ./build.sh FOLDER compile   compiles, without a network
#   ./build.sh FOLDER pack      puts what is needed to run into apps/built/, and says its sum for the recipe
#
# FOLDER is a new one, outside this repository, for the sources and what is built from them. Each step can be started again and goes on where it was.
# CPUS (such as 0-7) and MEMORY (such as 24g) say how much of this computer it may take: all processors and three quarters of the memory otherwise.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
[ $# = 2 ] || { sed -n '2,11s/^# \{0,1\}//p' "$0"; exit 2; }
no() { echo "$1" >&2; exit 1; }
work=$(realpath -m -- "$1") step=$2 repository=$(realpath "$here/../..")
case $work in *:*) no "The folder's name can't have a colon in it." ;; esac
case $work/ in "$repository"/*) no "The folder has to be outside this repository." ;; esac
of() { sed -n "s/^$1 = \"\(.*\)\"$/\1/p" "$here/recipe.toml"; }
version=$(of version) tag=$(of tag) commit=$(of commit) source=$(of source) chromium=$(of chromium) tools=$(of depot-tools)
file=$(of file) file=${file:-brave-$version.tar.zst}
image=axiom-brave-build:$version
memory=${MEMORY:-$(($(awk '/^MemTotal/{print $2}' /proc/meminfo) * 3 / 4))k}
settings="--gn dcheck_always_on:false --gn symbol_level:0 --gn blink_symbol_level:0 --gn v8_symbol_level:0 --gn use_vaapi:false --gn concurrent_links:2"
# What the browser is made of. A compile that came to its end leaves this, and nothing else is packed.
made="$commit $(cat "$here/unofficial.patch" <(echo "$settings") | sha256sum | cut -d' ' -f1)"

# What is run there is other people's and may write in all of FOLDER/build, and a step deletes in it: so FOLDER is one that `fetch` has made, never one with anything else in it.
# What this script itself writes and believes lies beside that, where nothing in the container gets to: a link in its place would lead to any file of whoever builds.
mark=$work/.axiom-brave build=$work/build
ours() { [ -f "$mark" ] || no "$work isn't a folder that the step fetch has made."; }

# Runs a script in the container. Sources lie at /build there, whatever FOLDER is called here, so that no name from this computer gets into the browser.
inside() {
    docker run --rm --init --name "axiom-brave-$step" --hostname axiom --network "$1" --cap-drop ALL --security-opt no-new-privileges --pids-limit 16384 \
        --cpuset-cpus "${CPUS:-0-$(($(nproc) - 1))}" --cpu-shares 128 --memory "$memory" --memory-swap "$memory" \
        -v "$build:/build" -v "$here:/recipe:ro" -e HOME=/build/home -e "TAG=$tag" -e "COMMIT=$commit" -e "SOURCE=$source" -e "CHROMIUM=$chromium" -e "TOOLS=$tools" -e "VERSION=$version" -e "FILE=$file" -e "SETTINGS=$settings" \
        -e GIT_TERMINAL_PROMPT=0 -e DEPOT_TOOLS_METRICS=0 "$image" bash -euo pipefail -c "$2"
}

case $step in
image)
    docker build --progress=plain -t "$image" --build-arg "CHROMIUM=$chromium" --build-arg "CHROMIUM_DEPS_SUM=$(of chromium-deps-sum)" --build-arg "USER_ID=$(id -u)" - < "$here/Containerfile" ;;
fetch)
    [ -f "$mark" ] || [ ! -e "$work" ] || { [ -d "$work" ] && [ -z "$(ls -A "$work")" ]; } || no "$work has something in it already. Name a new folder."
    mkdir -p "$build"; touch "$mark"
    inside bridge '
        mkdir -p src home
        # Under its own name only when it is whole.
        [ -d src/brave ] || { rm -rf brave.new; git clone --quiet --depth 1 --branch "$TAG" "$SOURCE" brave.new; mv brave.new src/brave; }
        cd src/brave
        # A tag can be moved, a commit cannot.
        [ "$(git rev-parse HEAD)" = "$COMMIT" ] || { echo "The source there is not the commit that the recipe names. For another version take a new folder. In a new one, somebody has moved the tag $TAG."; exit 1; }
        # Brave gives builds by others the version x.y.0 unless told not to, and always takes the newest tools for fetching.
        printf "%s\n" ignore_patch_version_number=false "projects_depot_tools_revision=$TOOLS" > .env
        pnpm run init --no-history
        [ "$(git -C vendor/depot_tools rev-parse HEAD)" = "$TOOLS" ] || { echo "The tools for fetching are not those that the recipe names."; exit 1; }
        [ "$(git -C .. describe --tags --exact-match 2>/dev/null || git -C .. show HEAD:chrome/VERSION | sed "s/.*=//" | paste -sd.)" = "$CHROMIUM" ] || { echo "This is not the Chromium that the recipe names."; exit 1; }
        echo "The sources are there."' ;;
compile)
    ours; rm -f "$work/.made"
    inside none '
        cd src/brave
        [ "$(git rev-parse HEAD)" = "$COMMIT" ] || { echo "The source there is not the commit that the recipe names."; exit 1; }
        # Once, however often this step is started. Another patch than the last time starts from the untouched source.
        git apply --check --reverse /recipe/unofficial.patch 2>/dev/null || { git checkout --quiet -- .; git apply /recipe/unofficial.patch; }
        # wasm-pack asks cargo for a list without saying that the libraries are in the source, and cargo would look for them on the network.
        mkdir -p "$HOME/.cargo"
        printf "%s\n" "[source.crates-io]" "replace-with = \"vendored-sources\"" "[source.vendored-sources]" "directory = \"/build/src/brave/third_party/wasm/vendor\"" > "$HOME/.cargo/config.toml"
        # Goes on after a step that failed, to name all that fail, and fails at the end.
        pnpm run build Static --target_arch x64 $SETTINGS --ninja k:0
        echo "Brave is compiled."'
    echo "$made" > "$work/.made" ;;
pack)
    ours
    [ "$(cat "$work/.made" 2>/dev/null)" = "$made" ] || no "What lies in $work isn't compiled from what the recipe, the patch and the settings say now. Start the step compile first."
    inside none '
        out=src/out/Static; rm -rf packed "$FILE"; mkdir packed
        cd "$out"
        cp -r --parents brave ./*.pak locales resources icudtl.dat v8_context_snapshot.bin chrome_crashpad_handler libvk_swiftshader.so vk_swiftshader_icd.json libvulkan.so.1 /build/packed/
        cd /build/packed
        find . -name "*.info" -delete
        strip brave chrome_crashpad_handler ./*.so ./*.so.1
        cp ../src/brave/LICENSE LICENSE
        cp ../src/brave/app/theme/brave/product_logo_64.png icon.png
        { printf "%s\n" "Brave $VERSION, unofficial build for AXIOM. Brave Software has nothing to do with it." "Its source: $SOURCE, commit $COMMIT, under the Mozilla Public License 2.0, which is in LICENSE." "Others whose work is in it: its page brave://credits." ""; cat /recipe/unofficial.patch; } > SOURCE.txt
        [ -z "$(find . ! -type f ! -type d)" ] || { echo "There is something in it that is neither a file nor a folder."; exit 1; }
        [ -z "$(find . -perm /6000)" ] || { echo "There is a program in it that takes the rights of its owner."; exit 1; }
        find . -type f -printf "%P\n" | LC_ALL=C sort | tar --format=ustar --owner=0 --group=0 --numeric-owner --mode=u=rwX,go=rX --mtime=@0 --no-recursion -cf - -T - | zstd -q -19 -T0 -f -o "/build/$FILE"'
    for it in "$build/$file" "$build/packed"; do [ ! -L "$it" ] && { [ -f "$it" ] || [ "$it" = "$build/packed" ]; } || no "$it isn't an ordinary file or folder. It isn't used."; done
    # A second look: nothing in there may tell who built it, also not in names of files or in letters of two bytes. Text in packed files isn't found by this.
    for name in "$work" "$HOME" "$(id -un)" "$(uname -n)"; do
        [ ${#name} -ge 6 ] || continue
        wide=$(sed -E 's/[^a-zA-Z0-9]/\\&@@/g; s/[a-zA-Z0-9]/&@@/g; s/@@/\\x00/g' <<< "$name")
        for how in F P; do
            found=0; LC_ALL=C grep -rqa"$how" -e "$([ $how = F ] && echo "$name" || echo "$wide")" "$build/packed" || found=$?
            [ $found = 1 ] || no "The name \"$name\" is in what was built, or it couldn't be looked for. The file isn't used."
        done
        ! grep -qF -- "$name" <<< "$(find "$build/packed" -printf '%P\n')" || no "A file in what was built is called \"$name\". It isn't used."
    done
    sum=$(sha256sum "$build/$file" | cut -d' ' -f1) to=$here/../built/$file
    mkdir -p "$here/../built"
    # The one that is there may be the only one that was tested.
    if [ -e "$to" ] && [ "$(sha256sum "$to" | cut -d' ' -f1)" != "$sum" ]; then no "apps/built/$file is there already and is another one, so it stays. The new one is $build/$file, with the sum $sum"; fi
    # Under its own name only when it is whole.
    cp "$build/$file" "$to.new"; mv "$to.new" "$to"
    echo "$(($(stat -c %s "$to") / 1000000)) MB"; echo "file = \"$file\""; echo "sum = \"$sum\"" ;;
*) no "There is no step called $step." ;;
esac
