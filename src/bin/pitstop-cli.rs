//! `pitstop-cli`: what is out of date, as a table or as JSON with `--json`. It only reads, and
//! only what is already on this Mac.

use pitstop::{Installer, Row};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const HELP: &str = "pitstop-cli: what on this Mac is out of date?
Usage: pitstop-cli [--json] [--ranges FILE [--kev FILE]]
  (nothing)        a table: what is outdated first, then what was not checked
  --json           the same as JSON
  --ranges FILE    also mark what an advisory in FILE is about: OSV-format JSON with the
                   affected versions, from a threat bulletin or your vulnerability tool
  --kev FILE       with --ranges: also say which of those are known to be exploited, by the
                   KEV catalog in FILE: CISA's JSON, which you download yourself
  -h, --help       this help
  -V, --version    the version
It asks what the Mac already knows: Homebrew's own index (never `brew update`), the updates
macOS itself has found, each app's own version, and the Node.js and Python versions that nvm,
fnm, pyenv, uv and Homebrew installed. It reaches no network and updates nothing,
so an app is listed with who would know its newest version, not with that version.";

fn said(tool: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(tool)
        .args(args)
        // Looking must not change Homebrew's index.
        .env("HOMEBREW_NO_AUTO_UPDATE", "1")
        .output()
        .ok()?;
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn apps_in(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "app"))
        .collect();
    found.sort();
    found
}

fn fail(why: &str) -> ExitCode {
    eprintln!("pitstop-cli: {why}\nTry pitstop-cli --help.");
    ExitCode::from(2)
}

/// A file the user gave, read by its parser; an error names the file.
fn read<T>(file: &String, parse: fn(&str) -> Result<T, String>) -> Result<T, String> {
    std::fs::read_to_string(file)
        .map_err(|e| e.to_string())
        .and_then(|text| parse(&text))
        .map_err(|e| format!("{file}: {e}"))
}

/// The names in a folder, sorted; none when it is not there.
fn names_in(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

/// The Node.js and Python versions installed side by side, by the folders their installers made.
fn runtimes(home: Option<&Path>) -> Vec<Row> {
    let mut rows = Vec::new();
    if let Some(home) = home {
        for (by, dir) in [
            (Installer::Nvm, ".nvm/versions/node"),
            (Installer::Fnm, ".local/share/fnm/node-versions"),
            (Installer::Pyenv, ".pyenv/versions"),
            (Installer::Uv, ".local/share/uv/python"),
        ] {
            let folders = names_in(&home.join(dir));
            rows.extend(folders.iter().filter_map(|f| pitstop::runtime(by, f)));
        }
    }
    for cellar in ["/opt/homebrew/Cellar", "/usr/local/Cellar"].map(Path::new) {
        for formula in names_in(cellar) {
            if formula.starts_with("node") || formula.starts_with("python") {
                rows.extend(
                    names_in(&cellar.join(&formula))
                        .iter()
                        .filter_map(|version| {
                            pitstop::runtime(Installer::Homebrew, &format!("{formula}/{version}"))
                        }),
                );
            }
        }
    }
    rows
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut json, mut ranges, mut kev) = (false, None, None);
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--ranges" => match it.next() {
                Some(file) => ranges = Some(file),
                None => return fail("--ranges needs a file"),
            },
            "--kev" => match it.next() {
                Some(file) => kev = Some(file),
                None => return fail("--kev needs a file"),
            },
            "-h" | "--help" => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("pitstop-cli {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            _ => return fail(&format!("unknown argument {arg}")),
        }
    }
    if kev.is_some() && ranges.is_none() {
        return fail(
            "--kev needs --ranges: the KEV list names no versions, so alone it says nothing about this Mac",
        );
    }
    // Before anything is looked up: a list that cannot be read must not look like a clean result.
    let mut known = match ranges
        .map(|file| read(file, pitstop::advisories))
        .transpose()
    {
        Ok(known) => known,
        Err(e) => return fail(&e),
    };
    let kev = match kev.map(|file| read(file, pitstop::kev)).transpose() {
        Ok(kev) => kev,
        Err(e) => return fail(&e),
    };
    if let (Some(known), Some(kev)) = (&mut known, &kev) {
        pitstop::mark_exploited(&mut known.about, kev);
    }
    let mut rows: Vec<Row> = Vec::new();

    let version = said("sw_vers", &["-productVersion"]).unwrap_or_default();
    let offered = said(
        "defaults",
        &[
            "read",
            "/Library/Preferences/com.apple.SoftwareUpdate",
            "RecommendedUpdates",
        ],
    )
    .unwrap_or_default();
    if !version.trim().is_empty() {
        rows.extend(pitstop::system(
            version.trim(),
            &pitstop::recommended(&offered),
        ));
    }

    let brew = ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
        .into_iter()
        .find(|brew| Path::new(brew).is_file());
    if let Some(brew) = brew
        && let Some(found) =
            said(brew, &["outdated", "--json=v2"]).and_then(|j| pitstop::brew_outdated(&j))
    {
        rows.extend(found);
    }

    let mut folders = vec![
        PathBuf::from("/Applications"),
        PathBuf::from("/Applications/Utilities"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        folders.push(Path::new(&home).join("Applications"));
    }
    for app in folders.iter().flat_map(|dir| apps_in(dir)) {
        let info = app.join("Contents/Info.plist");
        let receipt = app.join("Contents/_MASReceipt").is_dir();
        let row = info
            .to_str()
            .and_then(|info| said("plutil", &["-convert", "json", "-o", "-", info]))
            .and_then(|json| pitstop::app(&json, receipt));
        rows.extend(row);
    }

    let home = std::env::var_os("HOME").map(PathBuf::from);
    rows.extend(runtimes(home.as_deref()));
    let about = known
        .as_ref()
        .map(|known| pitstop::match_advisories(&mut rows, &known.about));

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).expect("rows are plain data")
        );
    } else {
        print!("{}", pitstop::table(&rows));
        if let (Some(known), Some(about)) = (&known, about) {
            let hits = rows.iter().filter(|r| !r.advisories.is_empty()).count();
            println!(
                "Advisories about programs: {}; rows they are about: {about}; in range: {hits}.",
                known.about.len()
            );
            if known.skipped > 0 {
                println!(
                    "Skipped, about libraries or without versions: {}.",
                    known.skipped
                );
            }
            if let Some(kev) = &kev {
                let hits = rows.iter().filter(|r| !r.exploited.is_empty()).count();
                println!(
                    "Known to be exploited, by the KEV list of {}: {hits}. What is not on it can be exploited too.",
                    kev.version
                );
            }
            println!(
                "Only what is listed here was compared: not in range is not the same as safe."
            );
        }
    }
    ExitCode::SUCCESS
}
