# Contributing to difftych

The rules for the code are in [AGENTS.md](AGENTS.md). They hold for people and coding agents alike.

A pull request, one from Dependabot too, is not merged on GitHub: the public repository is written only
from the maintainer's copy, so the change is taken over there.

## Setup

- Rust through [rustup](https://rustup.rs), which installs the version `rust-toolchain.toml` pins
- `cargo install cargo-deny --version 0.22.3 --locked` for the licence check
- optional: [OpenSpec](https://github.com/Fission-AI/OpenSpec) to validate the specs,
  `pdflatex` and `mutool` to build new cases, Poppler to look for private words inside PDFs

Then `cargo xtask check` must pass. What is optional and missing is left out, and the last lines name it
as skipped.
After adding a dependency or a crate run `cargo update --workspace --offline` first, so that
`Cargo.lock` fits; otherwise the check stops before it starts.

`THIRD-PARTY-LICENSES.txt` holds the licence texts of all crates and data in the program. After any
change of `Cargo.lock` run `cargo xtask licences` and commit the file. When hayro embeds new data, or a
crate comes without a licence text, the command says where to name it.

| Check | Looks at | Alone |
| --- | --- | --- |
| format | `cargo fmt` | `cargo fmt --all` |
| lints | clippy, with length and complexity of functions | `cargo clippy --workspace --all-targets` |
| limits | length of files, lints for functions in force | `cargo xtask limits` |
| imports | which crate may use what | `cargo xtask imports` |
| licences | licences, banned crates, sources | `cargo deny check licenses bans sources` |
| licence texts | whether `THIRD-PARTY-LICENSES.txt` fits `Cargo.lock` | `cargo xtask licences` makes it anew |
| private words | files, history, commits, branches, tags | `cargo xtask private` |
| specs | form of the specs | `openspec validate --all --strict` |
| tests | all tests, cases included | `cargo test --workspace` |
| speed | time of the processor for comparing 90 pages, in an optimised build; Linux only | `cargo xtask speed` |

`imports` also sees that no type of hayro shows in public. It cannot read what a macro makes, so in
`crates/difftych-hayro` it refuses `include!` and macros with `pub` in them: write public items out.

## Which checks when

- **While working**, after every change: `cargo xtask quick`. It takes the files that differ from
  main, committed or not, and tests the crates they can affect: the crate of a file and all that use
  it; for a PDF or a case the crates whose tests read it; for `README.md` and `docs/` the program.
  Other documents need no build. A file it cannot place, `Cargo.toml` for one, makes it run
  everything. At the end it says what it left out.
- **Before a commit lands**: `cargo xtask check`, once. CI runs the same without the private
  words, and builds everything with the oldest Rust that `Cargo.toml` promises.
  It also runs all tests on each system a release has a program for, and holds what difftych answers and draws for
  every case there against the others: `cargo xtask answers <program> <folder>` writes it into a new folder. `check` itself
  is made for Linux; on macOS and Windows run `cargo test --workspace`.
- **Before a release** maintainers compare further private documents with the last version.

## Private words

Whoever has private places keeps them in `openspec/local.md`, which git ignores. The check reads
the list below the heading `## Private words`:

```markdown
## Private words

- a word or a phrase, found as a whole word in any case
- /a pattern between slashes/

## Public author

- Name <address>

## Public address

- https://example.org/name/repository

## Public licence line

- Copyright (c) 2026 Name
```

It also reads author and committer of every commit. The one name and address below
`## Public author`, if given, may stand there, and only there. The one address below
`## Public address`, if given, is that of the repository. It may stand anywhere, but only as a whole. The one line below `## Public licence line`, if given, may
stand once in `LICENSE`, as a whole line, and in no other file.

In a PDF, earlier versions included, it searches the file, its packed streams and the text Poppler
reads from it. It leaves out the binary data of embedded fonts and images, where a short word turns
up by chance.

Contents without a find are noted in the build folder and not searched again until the list, the
checks or Poppler change.

Without that file nothing is searched. The check then ends without an error, since nobody else has the
list, and says `SKIPPED private words`. It sees a commit message only after the commit, so
run it again before pushing.

## Versions

There are two numbers, and they rise on their own:

- **The program**, `version` in `Cargo.toml`. As long as it begins with 0, the second number rises when
  options, defaults or the result format change in a way that others must follow, or when many answers
  change. The third rises for everything else. Any version may mark a page better than the one before,
  so the same marks are promised only within one version.
- **The result format**, `version` in the JSON, one for `compare` and one for `pictures`. It rises when a
  program that reads the JSON would go wrong, as [result-format.md](docs/result-format.md) says. New
  fields and new codes of notes do not raise it. When it rises, the second number of the program does too,
  and `CHANGELOG.md` says what readers must change.

## A release

A release is a tag, from which `cargo install --git` builds, with a built program for each system
[README.md](README.md#the-built-program) names. Nothing goes to crates.io (`publish = false`).

1. Set `version` in `Cargo.toml`, in `README.md` and in both documents in `docs/` that name it, and run
   `cargo update --workspace --offline`. A test finds a place that was forgotten.
2. Write in `CHANGELOG.md` what changed for users.
3. Compare further private documents with the last version.
4. Run `cargo xtask check` where `openspec/local.md` is. Its last lines must name nothing as skipped.
5. Commit, push, and wait until CI passes on that commit. Then start `release` by hand (`gh workflow run release.yml`).
   It builds and tries everything, also the install commands of `README.md`, and makes no release. What a release would have is its artifact `release`.
6. Tag it `v` and the version, as in `v0.1.0`, and push the tag. `.github/workflows/release.yml` then builds
   the archives, each on its own system, and puts them with `SHA256SUMS` into a draft of a release. It stops when the
   tag is not the version in `Cargo.toml`. When one system fails, or answers otherwise than the rest, there is no
   draft. If it fails for another reason, run it again; delete a draft it left first.
7. Write the part of `CHANGELOG.md` into the draft and publish it. Nobody else sees it before.
8. Start `install` by hand on the tag (`gh workflow run install.yml --ref v0.1.0`). It runs the install commands of
   `README.md` on each system against what was published.

`.github/release/archive.sh` makes the archive for the system it runs on, here as on GitHub. It takes a few minutes and
leaves the archive and its checksum in `target/archive`:

```sh
.github/release/archive.sh
```

It stops when the program needs more than `README.md` says or holds a path of the computer that built it, and tries the
packed program on a case. It needs `jq` everywhere, and

- on Linux Docker or Podman. It builds in a container with an old glibc, since the program runs only with that one or
  a newer one. The image is pinned; a new Rust in `rust-toolchain.toml` needs its own, and the script stops until it has it.
- on macOS nothing more. `MACOSX_DEPLOYMENT_TARGET` in it is the oldest macOS.
- on Windows the Bash that comes with git. The C runtime is built in, so nothing has to be installed beside the program.
  Rust itself sets the oldest Windows.

The programs are made and tried on these computers of GitHub, free for public repositories
([list](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)). When GitHub retires one, take the
next in `check.yml`, `release.yml` and `install.yml`:

| Program | Runner | Until |
| --- | --- | --- |
| `x86_64-linux`, `aarch64-linux` | `ubuntu-24.04`, `ubuntu-24.04-arm` | when two newer ones are out, by GitHub's rule |
| `aarch64-macos` | `macos-26` | the same |
| `x86_64-macos` | `macos-26-intel` | no date yet. macOS 26 is the last for Intel, so without a successor; then the program goes |
| `x86_64-windows` | `windows-2025` | as for Linux |
| `aarch64-windows` | `windows-11-arm` | no date |

There is no program for 32-bit systems, Alpine (musl), FreeBSD or Windows before 10: GitHub has no such computers to
try them on. Nor is one signed: Apple and Microsoft want a paid certificate.

Whoever gives away a **built program** must put these files beside it, since licences ask for it. The archive
has them:

- `LICENSE`
- `THIRD-PARTY-LICENSES.txt`
- `COPYRIGHT-library.html`, the notices of the standard library of Rust. It must come from the Rust that
  built the program: `$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html`. Some packages of
  Linux systems leave it out; the Rust of rustup has it.

## How a change goes through OpenSpec

What difftych does is written in `openspec/specs/`, one folder per capability. A change of that
behaviour is planned in `openspec/changes/<name>/` before it is built: `proposal.md`, `design.md`,
`specs/`, `tasks.md`. When it is built, its requirements move into `openspec/specs/` and its folder
into `openspec/changes/archive/`. Decisions and known limits that last go into
[docs/design.md](docs/design.md). A fix that brings the code back to what a spec says needs a case,
not a change.
