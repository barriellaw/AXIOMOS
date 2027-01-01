#!/usr/bin/env bash
# Gets the file that recipe.toml beside this script names, from where its makers publish it, and checks that it is theirs.
#
#   ./get.sh          from the release
#   ./get.sh FOLDER   from a folder with the same files, for whoever has them already
#
# The list of sums has to be signed with the key beside this script, whose fingerprint is in the recipe. Then the file's sum has to be in that list and in the recipe.
# That key came with the first release we took: it says that later ones are by the same people, and nothing about the first.
set -euo pipefail
umask 022
here=$(cd "$(dirname "$0")" && pwd)
no() { echo "$1" >&2; exit 1; }
[ $# -le 1 ] || no "Name one folder, or none."
of() { sed -n "s/^$1 = \"\(.*\)\"$/\1/p" "$here/recipe.toml"; }
version=$(of version) file=$(of file) sum=$(of sum) signer=$(of signed-by)
address=$(of source)/releases/download/v$version
[[ $signer =~ ^[0-9A-F]{40}$ && $sum =~ ^[0-9a-f]{64}$ && $file =~ ^[A-Za-z0-9][A-Za-z0-9._+-]*$ ]] || no "recipe.toml doesn't say whose file it is."
built=$here/../built new=
# Everything is looked at in a folder that nobody else can write in.
work=$(mktemp -d)
trap 'rm -rf -- "$work"; [ -z "$new" ] || rm -f -- "$new"' EXIT
get() {
    if [ -n "${from:-}" ]; then [ -f "$from/$1" ] && cp -- "$from/$1" "$work/$1" || no "$from/$1 is missing."
    else curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --max-filesize 300000000 --output "$work/$1" -- "$address/$1" || no "$address/$1 couldn't be fetched."; fi
}
from=${1:-}

get SHA256SUMS.txt
get SHA256SUMS.txt.asc
mkdir -m 700 "$work/keys"
mine() { gpg --homedir "$work/keys" --no-options --batch --quiet --no-auto-key-retrieve "$@"; }
mine --import "$here/release-signing-key.asc" 2> "$work/said" || no "The key beside this script can't be read: $(cat "$work/said")"
# That gpg is content isn't enough: it is so with every key it knows. The last word of VALIDSIG is the fingerprint of the main key, whichever of its keys signed.
mine --status-file "$work/status" --verify "$work/SHA256SUMS.txt.asc" "$work/SHA256SUMS.txt" 2> "$work/said" \
    && [ "$(grep -c '^\[GNUPG:\] GOODSIG ' "$work/status")" = 1 ] && [ "$(sed -n 's/^\[GNUPG:\] VALIDSIG .* //p' "$work/status")" = "$signer" ] \
    || no "SHA256SUMS.txt isn't signed with the key that recipe.toml names, so nothing was taken."
listed=$(awk -v f="$file" '$2 == f || $2 == "*" f { print $1 }' "$work/SHA256SUMS.txt")
[[ $listed =~ ^[0-9a-f]{64}$ ]] || no "The signed list doesn't have one line that names it: $file"
[ "$listed" = "$sum" ] || no "The sum in the signed list isn't the one in the recipe: $listed"

get "$file"
[ "$(sha256sum < "$work/$file" | cut -d' ' -f1)" = "$sum" ] || no "What was fetched isn't the file that the signed list names. It may have been changed on the way."

to=$built/$file
there() {
    [ ! -L "$to" ] && [ -f "$to" ] || no "apps/built/$file isn't an ordinary file. It stays as it is."
    [ "$(sha256sum < "$to" | cut -d' ' -f1)" = "$sum" ] || no "apps/built/$file is there already and is another one, so it stays."
    echo "apps/built/$file is there already, and is the right one."
}
if [ -e "$to" ] || [ -L "$to" ]; then there; exit 0; fi
mkdir -p "$built"
new=$(mktemp "$built/.new.XXXXXXXX")
cp -- "$work/$file" "$new"
chmod 644 "$new"
# Under its own name only when it is whole, and never over one that has come meanwhile.
ln -T -- "$new" "$to" 2> /dev/null || { there; exit 0; }
echo "apps/built/$file is there, signed by its makers: $(($(stat -c %s "$to") / 1000000)) MB."
