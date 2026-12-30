#!/usr/bin/env bash
# Runs the install commands of README.md for this system, taken from there, as if a reader pasted them:
#
#   .github/release/install.sh           # against the newest published release
#   .github/release/install.sh FOLDER    # against the files of a release in this folder, before it is one
#
# With a folder only the address is another one. Where README.md shows the file for the other processor, its
# name is replaced, as README.md tells the reader to. On Windows this installs into the home folder.
set -euo pipefail
folder=${1:+$(cd "$1" && pwd)}
cd "$(dirname "$0")/../.."

stop() {
  echo "install.sh: $1" >&2
  exit 1
}

address=https://github.com/hutzelmann/difftych/releases/latest/download
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
processor=$(rustc -vV | sed -n 's/^host: \([^-]*\)-.*/\1/p')
case $(uname -s) in
  Linux) system=linux archive=tar.gz ;;
  Darwin) system=macos archive=tar.gz ;;
  MINGW* | MSYS*) system=windows archive=zip ;;
  *) stop "no release has a program for $(uname -s)" ;;
esac
name=difftych-$processor-$system

# The block of code in README.md that fetches the file for this system.
commands=$(awk -v fetches="$address/difftych-" -v ending="-$system." '
  /^```./ { block = ""; inside = 1; next }
  /^```$/ { if (inside && index(block, fetches) && index(block, ending)) printf "%s", block; inside = 0; next }
  inside { block = block $0 "\n" }' README.md)
shown=$(grep -o "difftych-[a-z0-9_]*-$system" <<< "$commands" | sort -u)
[ "$(wc -w <<< "$shown")" -eq 1 ] || stop "README.md has not one file for $system in its commands: '$shown'"
commands=${commands//"$shown"/$name}
if [ -n "$folder" ]; then
  place=file://$folder
  [ "$system" != windows ] || place=file:///$(cygpath -m "$folder")
  commands=${commands//"$address"/$place}
fi
printf 'These commands run:\n%s\n' "$commands"

# Runs them in a new folder with the shell given; what they say is in $said.
said=$(mktemp)
run() {
  echo "== $*"
  cd "$(mktemp -d)"
  "$@" <<< "$commands" > "$said" 2>&1 || { cat "$said"; stop "the commands fail"; }
  tr -d '\r' < "$said" > "$said.plain"
  cat "$said.plain"
}

if [ "$system" = windows ]; then
  # First as on a new Windows, which lets no scripts run, then over what is there, as for a new version.
  for shell in "powershell.exe -ExecutionPolicy Restricted" pwsh.exe; do
    # shellcheck disable=SC2086 # the options are words of their own
    run $shell -NoProfile -Command -
    grep -qx True "$said.plain" || stop "the checksum was not found right"
    grep -qx "difftych $version" "$said.plain" || stop "difftych $version does not answer"
    ! grep -qi 'FullyQualifiedErrorId\|cannot\|exception' "$said.plain" || stop "a command failed"
  done
else
  HOME=$(mktemp -d)
  export HOME
  shell=bash
  [ "$system" != macos ] || shell=zsh
  run "$shell" -e
  grep -qx "$name.$archive: OK" "$said.plain" || stop "the checksum was not found right"
  [ "$("$HOME/.local/bin/difftych" --version)" = "difftych $version" ] || stop "difftych $version does not answer"
fi
echo "The commands of README.md installed difftych $version from $name.$archive."
