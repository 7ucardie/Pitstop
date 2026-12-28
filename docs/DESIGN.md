# Pitstop: design

**What on this Mac is out of date?** Outdated software is the most common way in, and seeing it
usually takes a paid tool. Pitstop lists what is installed, what version it is, and what the newest
version is, in one table.

Crate: `patina-pitstop`. Programs: `pitstop-cli` now, `pitstop` when it has a window.

## What it reads

| Source | Installed version from | Newest version from | Network |
|---|---|---|---|
| Homebrew formulae and casks | `brew outdated --json=v2` | Homebrew's own local index | none: Pitstop never runs `brew update`, and shows how old the index is |
| Apps in /Applications and ~/Applications | `Info.plist` (`CFBundleShortVersionString`) | the app's own update feed (`SUFeedURL`) | one https request to that app's vendor |
| App Store apps | `Info.plist`, known by their receipt | Apple's lookup by bundle id | one https request to Apple |
| macOS itself | `sw_vers` | `softwareupdate --list` | Apple, through macOS |

An app with no feed and no receipt is listed as "unknown", never as "up to date".

Later, not in the first version: developer tools (`rustup`, `cargo install`, `npm -g`, `pipx`), and
the dependencies of a project Hangar knows.

## Rules

- **It looks, it never updates.** A row shows the command that would update it (`brew upgrade <name>`)
  to copy. Whether updating ever becomes a Contain action is an open question below.
- **Nothing leaves the Mac until asked.** Opening Pitstop shows the inventory and what Homebrew already
  knows, offline. The feeds are asked only after the user presses Check, and the sheet lists the hosts
  first: asking a vendor's feed tells that vendor the app is installed here.
- **No daemon, no schedule.** It answers when opened; `pitstop --json` answers and exits.
- A version comparison is a plain function with tests: `1.10` is newer than `1.9`, a build number is
  not a version, and a feed that cannot be parsed is "unknown".

## Links

Out, from a row:

- Inspect in Redline: is it running now.
- Show in Relay: what it connects to.
- Show in Ignition: does it start by itself.
- Inspect in RustDU: its folder.

In:

- Redline, a process: "Is it up to date?"
- Scout, a finding about an app: the same.

In Patina this is one new `Jump` variant (an app's path) with its line in the test. Raised only to a
side that named the protocol revision it arrives with.

## AI mode

One read-only tool, `pitstop --json`, behind its own kind in `ai.share`, off until ticked. It never
triggers the Check: an AI tool sees what the last Check found, with its time.

## Where it is now

`pitstop-cli`, a table or `--json`. It asks only what the Mac already knows, so it
reaches no network: Homebrew's index, the updates macOS itself has found
(`RecommendedUpdates`, which turned out to be on the Mac already), and each app's version with who
would know its newest one. Not yet: asking the feeds and the App Store (the Check), the links, a window.

## Vulnerabilities: connect, do not build

Pitstop knows what is installed and in which version. Which of those versions has a known
vulnerability is knowledge others keep and keep fresh: Microsoft Defender Vulnerability Management,
Dependency-Track, Grype, OSV. Two directions, neither needing a database of Pitstop's own:

- **Out.** `pitstop --cyclonedx`: the inventory as a CycloneDX SBOM, the format the suite's own bills of
  materials already use and that these tools take in. Whoever runs the vulnerability manager decides
  where that file goes; Pitstop sends it nowhere.
- **In.** Read a findings file such a tool exported, and show next to a row that it has findings, how
  severe, and the link into that tool. From there the suite's own links apply: is it running, what
  does it talk to, does it start by itself. That last step is what a vulnerability list alone cannot
  say.

`--ranges` and `--kev` are the first of the second: advisories and CISA's KEV list, as files.

Matching names is the hard part in both directions (a bundle id is not a CPE), and "no findings" must
read as "none reported by that tool on that date", never as safe.

## Not planned

- Updating by itself, or in the background.
- A vulnerability database of its own. See above: hand the inventory to a tool that has one.
- Windows. Patch tools exist there; the suite is for the Mac.

## Open questions

1. Is updating an action for Contain? Contain pauses, quarantines and blocks: it contains. Updating is
   repair. It may fit better as a copied command forever.
2. Does `brew outdated` without `brew update` mislead more than it helps when the index is weeks old?
3. Other apps already do this alone (Latest, Updatest). Pitstop's reason to exist is the links: from an
   outdated app to its processes, connections and startup items. Is that enough?
