# Pitstop

What on this Mac is out of date: Rust (edition 2024), for macOS, part of the
[Patina](https://github.com/7ucardie/Patina) suite. A library and `pitstop-cli`; no window yet.
The design and what comes next are in docs/DESIGN.md.

## Checks

Run all three before saying a change works, and quote their result:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

The library builds and its tests pass on Linux too; there the command line lists nothing. CI runs the
checks on macOS and Linux and runs the command line once on each.

## Rules

- Code by [ponytail](https://github.com/DietrichGebert/ponytail): the smallest change that fully solves the task.
  In this order: leave it out, reuse what is here, std or macOS itself, a crate already in Cargo.toml, and only
  then new code. No new dependency for a few lines, no option or abstraction nobody asked for; deleting beats
  adding. Never cut checks on input from outside, errors that would lose data, security, accessibility or tests.
- Pitstop only reads and never updates anything. A row names the command or the place that would.
- It reaches no network today. When the Check comes: only after the user asks, with the hosts shown
  first, over https, one request per feed, in one module. Asking a vendor's feed tells that vendor the
  app is installed here.
- It never changes Homebrew's state: `brew outdated` runs with `HOMEBREW_NO_AUTO_UPDATE`, and
  `brew update` is never run.
- "Up to date" is only said when someone who knows was asked. An app nobody was asked about is
  `NotChecked`; an answer that could not be parsed makes no row.
- Every answer has a parser that is a plain function over `&str`, tested on what a Mac really answered
  (src/tests.rs says which answers were seen and which follow a documented format). A new source is a
  parser and a fixture from a real Mac.
- A feed address from an `Info.plist` is another program's text: only its host is shown, and only when
  it is an http(s) address made of host characters.
- Versions are compared by `newer`, number by number; a build number is not a version.
- The `kind` and `state` values are what other tools read from `--json`: add, never rename.
- `--kev` says which advisories in range are on CISA's KEV list, from a file the user gives. The list has no
  versions: never mark a row on it alone, and always print the list's own date.
- No vulnerability database of its own: see docs/DESIGN.md. `--ranges` compares with advisories in a file the
  user gives, in the OSV format, and nothing else. An entry for a package registry is about a library and
  never matches a program of the same name. A file that cannot be read is an error, never an empty result.
- A runtime is known by the folder its installer made (`runtime`); Pitstop never runs `node` or `python` to
  ask. A new installer is a variant with a folder name seen on a real Mac.
- Not on crates.io yet (`publish = false`): the name `patina-pitstop` cannot be taken back, so it
  waits for the first release. Don't merge, tag or release unless asked.
- Comment only the why. Update README.md when a source, a flag or the JSON changes.
