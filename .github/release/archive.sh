#!/usr/bin/env bash
# Builds difftych for the system it runs on and makes in target/archive what a release carries of it: the
# archive and SHA256SUMS. Called by .github/workflows/release.yml, and by hand without GitHub:
#
#   .github/release/archive.sh            # to try it
#   .github/release/archive.sh v1.2.3     # stops when this is not the version in Cargo.toml
#
# On Windows it runs in the Bash that comes with git.
set -euo pipefail
cd "$(dirname "$0")/../.."

# On Linux the program needs the glibc it was built with or a newer one, so it is built where that is old:
# Debian 11 with glibc 2.31. A static program with musl would run anywhere, but took more than twice the time.
glibc=2.31
image=docker.io/library/rust:1.96.0-slim-bullseye@sha256:290a6e49a53e54df34abc66be10c77af6e446b88f23dd62ea5b1793ab04e040c
macos=11.0
pair=tests/cases/plain-centred-item-flows
out=$PWD/target/archive
built=$PWD/target/archive-build
# The packed program, unpacked again.
try=$PWD/target/archive-try

stop() {
  echo "archive.sh: $*" >&2
  exit 1
}

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
[ -z "${1-}" ] || [ "$1" = "v$version" ] || stop "the tag is '$1', but Cargo.toml has version $version"
rust=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)

# These names are promised in docs/from-another-program.md. The processor is the one Rust builds for: on
# Windows this Bash may be made for another one.
processor=$(uname -m)
[ "$(uname -s)" = Linux ] || processor=$(rustc -vV | sed -n 's/^host: \([^-]*\)-.*/\1/p')
case $processor in
  x86_64 | aarch64) ;;
  *) stop "no release has a program for $processor" ;;
esac
case $(uname -s) in
  Linux) system=linux file=difftych archive=tar.gz ;;
  Darwin) system=macos file=difftych archive=tar.gz ;;
  MINGW* | MSYS*) system=windows file=difftych.exe archive=zip ;;
  *) stop "no release has a program for $(uname -s)" ;;
esac
name=difftych-$processor-$system
# The tar of Windows itself also knows zip files, that of git does not.
[ "$system" != windows ] || windows_tar=$(cygpath -u "$SYSTEMROOT")/System32/tar.exe

# The sources can only be read. In the container they stand in /difftych, so no path of this computer gets
# into the program.
build_in_container() {
  [[ $image == */rust:$rust-* ]] || stop "rust-toolchain.toml pins Rust $rust: take its image, with its checksum"
  local engine=docker platform=linux/amd64
  "$engine" info > /dev/null 2>&1 || engine=podman
  "$engine" info > /dev/null 2>&1 || stop "neither docker nor podman runs here"
  [ "$processor" = x86_64 ] || platform=linux/arm64
  # shellcheck disable=SC2016 # the container fills in the variables
  "$engine" run --rm --platform "$platform" --volume "$PWD:/difftych:ro" --volume "$built:/built" \
    --workdir /difftych --env "RUSTUP_TOOLCHAIN=$rust" --env CARGO_BUILD_JOBS "$image" sh -euc '
      [ "$(rustc --version | cut -d " " -f 2)" = "$RUSTUP_TOOLCHAIN" ]
      cargo build --release --locked --package difftych-cli --target-dir /built
      cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" /built/'
}

# Names the folders of this computer otherwise, since the program holds the paths of its sources.
build_here() {
  [ "$(rustc --version | cut -d ' ' -f 2)" = "$rust" ] || stop "rust-toolchain.toml pins Rust $rust"
  local cargo=${CARGO_HOME:-$HOME/.cargo} sources=$PWD to=$built sysroot
  local flags=()
  if [ "$system" = windows ]; then
    cargo=$(cygpath -w "$cargo") sources=$(cygpath -w "$PWD") to=$(cygpath -w "$built")
    # Otherwise it needs the Visual C++ runtime, which not every Windows has.
    flags+=(-Ctarget-feature=+crt-static)
    # As in .cargo/config.toml, which these flags replace.
    [ "$processor" != aarch64 ] || flags+=(-Ctarget-feature=+rdm)
  else
    export MACOSX_DEPLOYMENT_TARGET=$macos
  fi
  flags+=("--remap-path-prefix=$cargo=/cargo" "--remap-path-prefix=$sources=/difftych")
  local IFS=$'\x1f'
  CARGO_ENCODED_RUSTFLAGS="${flags[*]}" \
    cargo build --release --locked --package difftych-cli --target-dir "$to"
  sysroot=$(rustc --print sysroot)
  cp "$sysroot/share/doc/rust/COPYRIGHT-library.html" "$built/"
}

# Whether the program runs on the oldest system README.md names.
check_needs() {
  local needs
  case $system in
    linux)
      needs=$(readelf --version-info "$program" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n 1)
      [ "$(printf '%s\n' "$needs" "GLIBC_$glibc" | sort -V | tail -n 1)" = "GLIBC_$glibc" ] ||
        stop "the program needs $needs, README.md promises $glibc"
      ;;
    macos)
      needs=$(otool -l "$program" | awk '$1 == "minos" { print $2 }')
      [ "$needs" = "$macos" ] || stop "the program needs macOS '$needs', README.md promises $macos"
      ! otool -L "$program" | tail -n +2 | grep -vE '^\s+(/usr/lib/|/System/)' ||
        stop "the program needs a library that macOS does not have"
      ;;
    windows)
      ! grep -aqiE 'vcruntime[0-9]+|api-ms-win-crt' "$program" || stop "the program needs the Visual C++ runtime"
      ;;
  esac
}

pack() {
  case $system in
    # The same files give the same bytes.
    linux)
      tar --create --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$(git log -1 --format=%ct)" "$name" |
        gzip -9n > "$name.tar.gz"
      ;;
    macos) COPYFILE_DISABLE=1 tar -c --uid 0 --gid 0 --uname '' --gname '' "$name" | gzip -9n > "$name.tar.gz" ;;
    windows) "$windows_tar" -a -cf "$name.zip" "$name" ;;
  esac
}

checksum() {
  if command -v sha256sum > /dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi
}

rm -rf "$out" "$try"
mkdir -p "$built" "$out/$name" "$try"
if [ "$system" = linux ]; then build_in_container; else build_here; fi
program=$built/release/$file

places=("$HOME" "$PWD" /home/ /Users/)
[ "$system" != windows ] ||
  places=("$(cygpath -w "$HOME")" "$(cygpath -m "$HOME")" "$(cygpath -w "$PWD")" "$(cygpath -m "$PWD")")
for place in "${places[@]}"; do
  ! grep -aqF "$place" "$program" || stop "the program holds the path $place"
done
check_needs

# The notices of the standard library come from the Rust that built the program.
install -m 755 "$program" "$out/$name/"
install -m 644 README.md LICENSE THIRD-PARTY-LICENSES.txt "$built/COPYRIGHT-library.html" "$out/$name/"
cd "$out"
pack
rm -r "$name"
# On Windows there is a star before the name.
checksum "$name.$archive" | sed 's/ \*/  /' > SHA256SUMS

# From here on only what a user gets.
checksum -c SHA256SUMS
if [ "$system" = windows ]; then
  "$windows_tar" -xf "$name.zip" -C "$(cygpath -w "$try")"
else
  tar -xzf "$name.tar.gz" -C "$try"
fi
cd "$try/../.."
difftych=$try/$name/$file
[ "$("$difftych" --version)" = "difftych $version" ] || stop "the program names another version"
"$difftych" compare "$pair/before.pdf" "$pair/after.pdf" > "$try/result.json"
jq --exit-status '[.pages[].status] == ["changed", "shifted"]' "$try/result.json" > /dev/null ||
  stop "the program gives a wrong answer for $pair"
"$difftych" pictures "$pair/before.pdf" "$pair/after.pdf" --to "$try/pictures" > /dev/null
[ -s "$try/pictures/1-1-after.webp" ] || stop "the program drew no picture"
echo "$out holds:"
cat "$out/SHA256SUMS"
