#!/usr/bin/env bash
# Builds difftych for Linux x86-64 and makes in target/archive what a release carries: the archive and
# SHA256SUMS. Called by .github/workflows/release.yml with the tag, and by hand without GitHub:
#
#   .github/release/archive.sh v1.2.3
set -euo pipefail
cd "$(dirname "$0")/../.."

# The program needs the glibc it was built with or a newer one, so it is built where that is old: Debian 11
# with glibc 2.31. A static program with musl would run anywhere, but took more than twice the time.
glibc=2.31
image=docker.io/library/rust:1.96.0-slim-bullseye@sha256:290a6e49a53e54df34abc66be10c77af6e446b88f23dd62ea5b1793ab04e040c
name="difftych-x86_64-linux"
pair=$PWD/tests/cases/plain-centred-item-flows
out=$PWD/target/archive
built=$PWD/target/archive-build

stop() {
  echo "archive.sh: $*" >&2
  exit 1
}

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)
[ "${1-}" = "v$version" ] || stop "the tag is '${1-}', but Cargo.toml has version $version"
rust=$(sed -n 's/^channel = "\(.*\)"$/\1/p' rust-toolchain.toml)
[[ $image == */rust:$rust-* ]] || stop "rust-toolchain.toml pins Rust $rust: take its image, with its checksum"

engine=docker
"$engine" info > /dev/null 2>&1 || engine=podman
"$engine" info > /dev/null 2>&1 || stop "neither docker nor podman runs here"
mkdir -p "$built"
# The sources can only be read. In the container they stand in /difftych, so no path of this computer gets
# into the program. The notices of the standard library must come from the Rust that builds.
# shellcheck disable=SC2016 # the container fills in the variables
"$engine" run --rm --platform linux/amd64 --volume "$PWD:/difftych:ro" --volume "$built:/built" \
  --workdir /difftych --env "RUSTUP_TOOLCHAIN=$rust" --env CARGO_BUILD_JOBS "$image" sh -euc '
    [ "$(rustc --version | cut -d " " -f 2)" = "$RUSTUP_TOOLCHAIN" ]
    cargo build --release --locked --package difftych-cli --target-dir /built
    cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" /built/'
program=$built/release/difftych

for place in "$HOME/" "$PWD" /home/; do
  ! grep -aqF "$place" "$program" || stop "the program holds the path $place"
done
needs=$(readelf --version-info "$program" | grep -o 'GLIBC_[0-9.]*' | sort -Vu | tail -n 1)
[ "$(printf '%s\n' "$needs" "GLIBC_$glibc" | sort -V | tail -n 1)" = "GLIBC_$glibc" ] ||
  stop "the program needs $needs, README.md promises $glibc"

rm -rf "$out"
mkdir -p "$out/$name"
install -m 755 "$program" "$out/$name/"
install -m 644 README.md LICENSE THIRD-PARTY-LICENSES.txt "$built/COPYRIGHT-library.html" "$out/$name/"
cd "$out"
# The same files give the same bytes.
tar --create --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$(git log -1 --format=%ct)" "$name" |
  gzip -9n > "$name.tar.gz"
rm -r "$name"
sha256sum "$name.tar.gz" > SHA256SUMS

# From here on only what a user gets.
try=$(mktemp -d)
trap 'rm -rf "$try"' EXIT
sha256sum --check SHA256SUMS
tar --extract --gzip --file "$name.tar.gz" --directory "$try"
difftych=$try/$name/difftych
[ "$("$difftych" --version)" = "difftych $version" ] || stop "the program names another version"
"$difftych" compare "$pair/before.pdf" "$pair/after.pdf" > "$try/result.json"
jq --exit-status '[.pages[].status] == ["changed", "shifted"]' "$try/result.json" > /dev/null ||
  stop "the program gives a wrong answer for $pair"
"$difftych" pictures "$pair/before.pdf" "$pair/after.pdf" --to "$try/pictures" > /dev/null
[ -s "$try/pictures/1-1-after.webp" ] || stop "the program drew no picture"
echo "$out holds:"
cat SHA256SUMS
