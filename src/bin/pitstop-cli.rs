//! `pitstop-cli`: what is out of date, as a table or as JSON with `--json`. It only reads, and
//! only what is already on this Mac.

use pitstop::Row;
use std::path::{Path, PathBuf};
use std::process::Command;

const HELP: &str = "pitstop-cli: what on this Mac is out of date?
Usage: pitstop-cli [--json]
  (nothing)        a table: what is outdated first, then what was not checked
  --json           the same as JSON
  -h, --help       this help
  -V, --version    the version
It asks what the Mac already knows: Homebrew's own index (never `brew update`), the updates
macOS itself has found, and each app's own version. It reaches no network and updates nothing,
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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => false,
        ["--json"] => true,
        ["-h" | "--help"] => return println!("{HELP}"),
        ["-V" | "--version"] => return println!("pitstop-cli {}", env!("CARGO_PKG_VERSION")),
        _ => {
            eprintln!("{HELP}");
            std::process::exit(2);
        }
    };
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

    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).expect("rows are plain data")
        );
    } else {
        print!("{}", pitstop::table(&rows));
    }
}
