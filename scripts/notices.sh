#!/usr/bin/env bash
# Prints the libraries that are built into a program, each with its version
# and licence, and under them the licence texts and notices they come with:
#
#   bash scripts/notices.sh app/Cargo.toml x86_64-unknown-linux-gnu
#
# The program has to be built first, because the texts are read from cargo's
# own copy of each library. Whatever runs only during the build (macros,
# build scripts) is not in the program and not in the list.
set -euo pipefail

manifest="${1:?usage: notices.sh <Cargo.toml of the program> <target>}"
target="${2:?usage: notices.sh <Cargo.toml of the program> <target>}"

home="${CARGO_HOME:-$HOME/.cargo}"
if command -v cygpath > /dev/null; then
  home="$(cygpath --unix "$home")"
fi

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

# One line for each library: name, version, licence and where it is from. A
# package with a path beside its version is offhand's own.
cargo tree --locked --manifest-path "$manifest" --target "$target" \
  --edges normal,no-proc-macro --prefix none --format '{p}|{l}|{r}' > "$work/tree"
sed 's/ (\*)$//' "$work/tree" | tr -d '\r' | grep '^[^| ]' | grep -v '^[^|]* (' | LC_ALL=C sort -u > "$work/libraries"

failed=0
echo "The libraries in this program, each under its own licence:"
echo
while IFS='|' read -r package licence repository; do
  echo "  $package: ${licence:-no licence named}${repository:+, $repository}"
  folder=""
  for found in "$home"/registry/src/*/"${package/ v/-}"; do
    [[ -d "$found" ]] && folder="$found"
  done
  if [[ -z "$folder" ]]; then
    echo "error: cargo has no copy of $package, so its notices are not known" >&2
    failed=1
    continue
  fi
  # The licence files at the top of the package and in the folder LICENSES,
  # where some keep them.
  find -L "$folder" -maxdepth 2 -type f \
    \( -iname 'licen[cs]e*' -o -iname 'copying*' -o -iname 'copyright*' \
    -o -iname 'notice*' -o -iname 'unlicense*' -o -path '*/LICENSES/*' \) \
    ! -name '*.rs' \( -path "$folder/LICENSES/*" -o ! -path "$folder/*/*" \) > "$work/files"
  if [[ ! -s "$work/files" ]]; then
    if [[ -z "$licence" ]]; then
      echo "error: $package names no licence and has no licence file" >&2
      failed=1
    fi
    echo "$package" >> "$work/bare"
  fi
  while IFS= read -r file; do
    printf '%s\t%s\n' "$package" "$file" >> "$work/all"
  done < "$work/files"
done < "$work/libraries"

if [[ -s "$work/bare" ]]; then
  echo
  echo "These come without a licence file of their own. The licence is the one"
  echo "named above, and the authors are those their repository names:"
  echo
  sed 's/^/  /' "$work/bare"
fi

# Most texts are the same in many libraries, so each is printed once, under
# all it came with.
touch "$work/all"
cut -f 2 "$work/all" | tr '\n' '\0' | xargs -0 -r sha256sum > "$work/sums"
paste <(sed 's/^\\\{0,1\}\([0-9a-f]*\).*/\1/' "$work/sums") "$work/all" | LC_ALL=C sort > "$work/texts"
last=""
while IFS=$'\t' read -r sum _ file; do
  [[ "$sum" == "$last" ]] && continue
  last="$sum"
  echo
  echo "------------------------------------------------------------------------"
  awk -F '\t' -v sum="$sum" '$1 == sum { print $2 }' "$work/texts" | LC_ALL=C sort -u
  echo
  tr -d '\r' < "$file"
  echo
done < "$work/texts"

exit "$failed"
