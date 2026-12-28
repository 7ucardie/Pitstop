# Pitstop

What on this Mac is out of date? Outdated software is the most common way in, and seeing it usually
takes a paid tool. Pitstop lists what is installed, in which version, and what is known to be newer.

Part of the [Patina](https://github.com/7ucardie/Patina) suite. Rust, for macOS. For now a command line
that asks only what the Mac already knows; asking the network, the window and the place in Patina come
later ([docs/DESIGN.md](docs/DESIGN.md)).

```
$ pitstop-cli
system   macOS 27.3                 26.7.3         → 27.3
system   Safari                                    → 27.3
system   macOS Tahoe 26.7.4         26.7.3         → 26.7.4
app      Firefox                    162.0          not checked
app      Chrome                     159.0.8154.59  not checked
app      Edge                       159.0.4402.55  not checked
app      Safari                     27.2           not checked
app      Xcode                      26.6           not checked
```

That is a GitHub Actions runner, shortened: it has a dozen copies of Xcode. `pitstop-cli --json` gives the same as JSON: each row with its `kind`, `name`, `installed`, `newest`,
`state` (`outdated`, `current` or `not_checked`), the `source` that knows the newest version, and the
command or place that would `update` it, the `advisories` it is in range of, and which of those are
known to be `exploited`.

## Install

```sh
cargo install --git https://github.com/7ucardie/Pitstop
```

## What it asks

| Rows | From | Network |
| --- | --- | --- |
| macOS and what macOS is offering | `sw_vers`, and `RecommendedUpdates` in `/Library/Preferences/com.apple.SoftwareUpdate`: what macOS's own last search found | none |
| Homebrew formulae and casks | `brew outdated --json=v2`, with `HOMEBREW_NO_AUTO_UPDATE` set: Homebrew's index as it is on this Mac, never `brew update` | none |
| Apps in /Applications, its Utilities and ~/Applications | each `Info.plist`, through `plutil`: the version, and whether an App Store receipt or an update feed says who knows the newest one | none |
| Node.js and Python, each version installed side by side | the folders nvm, fnm, pyenv, uv and Homebrew make for them. Not yet: python.org's own installer, and folders moved with `NVM_DIR` or `PYENV_ROOT` | none |


## Am I in range of this advisory?

A threat bulletin says which versions are affected. Write that down as [OSV](https://ossf.github.io/osv-schema/)
JSON, or take it from a tool that speaks it, and Pitstop marks what you have:

```
$ cat node.json
{"id": "CVE-2026-143945", "affected": [{"package": {"name": "node"},
  "ranges": [{"type": "SEMVER", "events": [{"introduced": "26.0.0"}, {"fixed": "26.15.1"}]}]}]}
$ pitstop-cli --ranges node.json
runtime  Node.js  26.15.0  in range of CVE-2026-143945; not checked
runtime  Node.js  24.24.0  not checked
```

One record, a list, or OSV's own `{"vulns": [...]}`. The file is yours: Pitstop fetches none and keeps
none. An entry with an ecosystem such as npm or PyPI is about a library, and is skipped and counted, since
the npm package `node` is not Node.js. Names are compared as written (`firefox` with Firefox); a name that
matches nothing marks nothing, so the last lines say how many rows the file was about. Not in range is not
the same as safe.

## Is it being exploited?

Most vulnerabilities never are. CISA, the American cyber security agency, keeps a public list of those that
are: [KEV](https://www.cisa.gov/known-exploited-vulnerabilities-catalog). Download it, and `--kev` says
which of the advisories you are in range of are on it, and puts those first:

```
$ curl -fsSLO https://raw.githubusercontent.com/cisagov/kev-data/main/known_exploited_vulnerabilities.json
$ cat firefox.json
{"id": "CVE-2024-9680", "affected": [{"package": {"name": "Firefox"},
  "ranges": [{"type": "ECOSYSTEM", "events": [{"introduced": "0"}, {"fixed": "131.0.2"}]}]}]}
$ pitstop-cli --ranges firefox.json --kev known_exploited_vulnerabilities.json
app      Firefox  131.0  in range of CVE-2024-9680 (known exploited); not checked
```

The list names products and no versions, so alone it says nothing about this Mac: `--kev` needs `--ranges`.
An advisory is found by its id or its `aliases`. The last lines give the day of the list, since an old one
misses what came after it, and what is not on it can be exploited too. `curl` makes the request, not
Pitstop; the list is the same for everyone and says nothing about you.

## What "not checked" means

An app's newest version is known to its vendor's update feed or to the App Store, and asking them tells
them the app is installed here. This version asks nobody, so an app is listed with its version and with
who would know. It is never listed as up to date.

## What it never does

- Update anything. A row names the command (`brew upgrade ripgrep`) or the place; running it is yours.
- Change Homebrew's index, or leave anything running.
- Keep a vulnerability database. Which version has a known vulnerability is what tools such as
  Microsoft Defender Vulnerability Management, Dependency-Track and Grype know; the plan is to hand them
  the inventory and read their findings back (docs/DESIGN.md).

## Not yet

The Check (asking the feeds and the App Store, after showing which hosts); the inventory as CycloneDX;
the links to Redline, Relay and Ignition; a window; a release.

## License

MIT.
