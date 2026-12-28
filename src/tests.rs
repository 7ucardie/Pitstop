//! The macOS answers are what macOS 26.7.3 gave on a GitHub runner on 20 December 2026, word for
//! word. That runner had nothing outdated in Homebrew, so the Homebrew rows follow its documented
//! format, not a seen answer.

use super::*;

#[test]
fn homebrew_names_what_it_calls_outdated() {
    // As the runner answered.
    assert_eq!(
        brew_outdated("{\n  \"formulae\": [],\n  \"casks\": []\n}\n"),
        Some(Vec::new())
    );
    let json = r#"{"formulae":[
        {"name":"ripgrep","installed_versions":["14.0.3","14.1.0"],"current_version":"15.2.0","pinned":false,"pinned_version":null},
        {"name":"node@22","installed_versions":["22.11.0"],"current_version":"22.12.0","pinned":true,"pinned_version":"22.11.0"}],
      "casks":[{"name":"firefox","installed_versions":["161.0"],"current_version":"162.0"}]}"#;
    let rows = brew_outdated(json).unwrap();
    assert_eq!(rows.len(), 3);
    // Of several installed versions, the newest is the one in use.
    assert_eq!(
        (rows[0].kind, rows[0].installed.as_str()),
        ("formula", "14.1.0")
    );
    assert_eq!(rows[0].newest.as_deref(), Some("15.2.0"));
    assert_eq!(rows[0].update.as_deref(), Some("brew upgrade ripgrep"));
    assert_eq!(
        rows[1].update.as_deref(),
        Some("brew unpin node@22 && brew upgrade node@22")
    );
    assert_eq!(
        rows[2].update.as_deref(),
        Some("brew upgrade --cask firefox")
    );
    assert!(rows.iter().all(|r| r.state == State::Outdated));
    // Not Homebrew's answer: nothing is made of it.
    assert_eq!(brew_outdated("Error: Unknown command: outdated"), None);
    assert_eq!(
        brew_outdated(r#"{"formulae":[{"name":"x"}],"casks":[]}"#),
        None
    );
}

const RECOMMENDED: &str = r#"(
        {
        "Display Name" = "macOS 27.3";
        "Display Version" = "27.3";
        Identifier = "MSU_UPDATE_26C62_patch_27.3_major";
        MobileSoftwareUpdate = 1;
        "Product Key" = "MSU_UPDATE_26C62_patch_27.3_major";
    },
        {
        "Display Name" = Safari;
        "Display Version" = "27.3";
        Identifier = "Safari27.3TahoeAuto";
        "Product Key" = "142-36201";
    },
        {
        "Display Name" = "macOS Tahoe 26.7.4";
        "Display Version" = "26.7.4";
        Identifier = "MSU_UPDATE_25G429_patch_26.7.4_minor";
        MobileSoftwareUpdate = 1;
        "Product Key" = "MSU_UPDATE_25G429_patch_26.7.4_minor";
    }
)
"#;

#[test]
fn macos_says_what_it_is_offering() {
    let found = recommended(RECOMMENDED);
    assert_eq!(
        found,
        [
            ("macOS 27.3".to_string(), "27.3".to_string()),
            ("Safari".to_string(), "27.3".to_string()),
            ("macOS Tahoe 26.7.4".to_string(), "26.7.4".to_string()),
        ]
    );
    let rows = system("26.7.3", &found);
    assert_eq!(rows.len(), 3);
    assert_eq!(
        (rows[2].installed.as_str(), rows[2].newest.as_deref()),
        ("26.7.3", Some("26.7.4"))
    );
    // What Safari's installed version is, this answer does not say.
    assert_eq!(rows[1].installed, "");
    assert!(rows.iter().all(|r| r.state == State::Outdated));
    // Nothing offered, or the key is not there: one row that says so.
    let unset = "The domain/default pair of (/Library/Preferences/com.apple.SoftwareUpdate, RecommendedUpdates) does not exist\n";
    for nothing in ["(\n)\n", unset] {
        let rows = system("26.7.3", &recommended(nothing));
        assert_eq!(rows.len(), 1);
        assert_eq!(
            (rows[0].state, rows[0].newest.as_deref()),
            (State::Current, None)
        );
    }
}

#[test]
fn an_app_says_who_knows_its_newest_version() {
    // Firefox on the runner: no feed in its Info.plist, no receipt.
    let firefox = r#"{"CFBundleIdentifier": "org.mozilla.firefox", "CFBundleName": "Firefox", "CFBundleShortVersionString": "162.0", "CFBundleVersion": "16226.12.2", "LSMinimumSystemVersion": "10.15.0"}"#;
    let row = app(firefox, false).unwrap();
    assert_eq!(
        (row.name.as_str(), row.installed.as_str()),
        ("Firefox", "162.0")
    );
    assert_eq!(row.state, State::NotChecked);
    assert!(row.source.starts_with("nobody Pitstop can ask"));
    // From the App Store.
    let xcode = r#"{"CFBundleIdentifier": "com.apple.dt.Xcode", "CFBundleName": "Xcode", "CFBundleShortVersionString": "26.2", "CFBundleVersion": "24553"}"#;
    let row = app(xcode, true).unwrap();
    assert_eq!(row.source, "the App Store");
    assert_eq!(row.update.as_deref(), Some("App Store › Updates"));
    // With a feed of its own: the host is named, never fetched.
    let own = r#"{"CFBundleName":"Example","CFBundleShortVersionString":"3.1","SUFeedURL":"https://updates.example.com/appcast.xml?beta=1"}"#;
    assert_eq!(
        app(own, false).unwrap().source,
        "its own update feed at updates.example.com"
    );
    // A feed that is no address is not shown as one.
    let odd = r#"{"CFBundleName":"Example","CFBundleShortVersionString":"3.1","SUFeedURL":"javascript:alert(1)"}"#;
    assert!(app(odd, false).unwrap().source.starts_with("nobody"));
    // Without a marketing version, the build number; without a name or any version, no row.
    let build = r#"{"CFBundleExecutable":"tool","CFBundleVersion":"88"}"#;
    assert_eq!(app(build, false).unwrap().installed, "88");
    assert_eq!(app(r#"{"CFBundleName":"Nameless"}"#, false), None);
    assert_eq!(app("not a property list", false), None);
}

#[test]
fn versions_compare_number_by_number() {
    assert!(newer("1.10", "1.9"));
    assert!(newer("27.3", "26.7.4"));
    assert!(newer("159.0.8154.60", "159.0.8154.59"));
    assert!(newer("2.0.1", "2"));
    assert!(!newer("2.0", "2"));
    assert!(!newer("1.9", "1.10"));
    assert!(!newer("26.7.3", "26.7.3"));
    // A build suffix does not make a version older or newer than its number.
    assert!(newer("3.2b1", "3.1"));
    assert!(!newer("beta", "1"));
}

#[test]
fn the_table_puts_what_is_outdated_first() {
    let mut rows = vec![
        app(
            r#"{"CFBundleName":"Firefox","CFBundleShortVersionString":"162.0"}"#,
            false,
        )
        .unwrap(),
    ];
    rows.extend(system("26.7.3", &recommended(RECOMMENDED)));
    let text = table(&rows);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("system") && lines[0].contains("→ 27.3"));
    assert!(lines[3].starts_with("app") && lines[3].ends_with("not checked"));
    let json = serde_json::to_value(&rows).unwrap();
    assert_eq!(json[0]["state"], "not_checked");
    assert_eq!(json[1]["newest"], "27.3");
}

/// Folder names as nvm, fnm, pyenv, uv and Homebrew made them on a GitHub runner, macOS 26.7.3,
/// 22 December 2026.
#[test]
fn runtimes_by_the_folder_their_installer_made() {
    use Installer::*;
    let seen = |by, folder| runtime(by, folder).map(|r| (r.name, r.installed));
    let is = |name: &str, version: &str| Some((name.to_string(), version.to_string()));
    assert_eq!(seen(Nvm, "v26.15.0"), is("Node.js", "26.15.0"));
    assert_eq!(seen(Fnm, "v24.24.0"), is("Node.js", "24.24.0"));
    assert_eq!(seen(Pyenv, "3.13.18"), is("Python", "3.13.18"));
    assert_eq!(
        seen(Uv, "cpython-3.12.1-macos-aarch64-none"),
        is("Python", "3.12.1")
    );
    assert_eq!(seen(Homebrew, "node@24/24.24.0"), is("Node.js", "24.24.0"));
    assert_eq!(seen(Homebrew, "python@3.15/3.15.3"), is("Python", "3.15.3"));
    // Not seen, from Homebrew's documentation: a rebuild of the same version.
    assert_eq!(seen(Homebrew, "node/26.15.1_1"), is("Node.js", "26.15.1"));
    // uv's link to a version, its own files, a pyenv environment, another formula.
    assert_eq!(seen(Uv, "cpython-3.12-macos-aarch64-none"), None);
    assert_eq!(seen(Uv, ".lock"), None);
    assert_eq!(seen(Pyenv, "my-project"), None);
    assert_eq!(seen(Homebrew, "node-build/5.4.0"), None);
    assert_eq!(runtime(Nvm, "v26.15.0").unwrap().state, State::NotChecked);
}

#[test]
fn advisories_hold_only_the_versions_they_name() {
    let json = r#"[
      {"id": "CVE-2026-143945", "affected": [
        {"package": {"name": "node"}, "ranges": [{"type": "SEMVER", "events": [{"introduced": "26.0.0"}, {"fixed": "26.15.1"}]}]},
        {"package": {"name": "node", "ecosystem": "npm"}, "ranges": [{"type": "SEMVER", "events": [{"introduced": "0"}]}]}]},
      {"id": "EX-2", "affected": [{"package": {"name": "CPython"}, "ranges": [
        {"type": "GIT", "events": [{"introduced": "0"}]},
        {"type": "ECOSYSTEM", "events": [{"introduced": "0"}, {"last_affected": "3.12.1"}, {"introduced": "3.13.0"}, {"fixed": "3.13.2"}]}]}]}
    ]"#;
    let known = advisories(json).unwrap();
    // The npm package called node is a library, not Node.js.
    assert_eq!((known.about.len(), known.skipped), (2, 1));
    let mut rows: Vec<Row> = [
        (Installer::Nvm, "v26.15.0"),
        (Installer::Nvm, "v26.15.1"),
        (Installer::Nvm, "v24.24.0"),
        (Installer::Pyenv, "3.12.1"),
        (Installer::Pyenv, "3.12.2"),
        (Installer::Pyenv, "3.13.1"),
        (Installer::Pyenv, "3.13.2"),
    ]
    .into_iter()
    .map(|(by, folder)| runtime(by, folder).unwrap())
    .collect();
    rows.push(
        app(
            r#"{"CFBundleName":"Firefox","CFBundleShortVersionString":"162.0"}"#,
            false,
        )
        .unwrap(),
    );
    assert_eq!(match_advisories(&mut rows, &known.about), 7);
    let hits: Vec<(&str, &str)> = rows
        .iter()
        .flat_map(|r| {
            r.advisories
                .iter()
                .map(|a| (r.installed.as_str(), a.as_str()))
        })
        .collect();
    assert_eq!(
        hits,
        [
            ("26.15.0", "CVE-2026-143945"),
            ("3.12.1", "EX-2"),
            ("3.13.1", "EX-2")
        ]
    );
    let text = table(&rows);
    assert!(
        text.lines()
            .next()
            .unwrap()
            .contains("in range of CVE-2026-143945")
    );
    // One record, OSV's API answer, and what is neither.
    let one = r#"{"id":"X","affected":[{"package":{"name":"node"},"ranges":[{"events":[{"introduced":"0"}]}]}]}"#;
    assert_eq!(advisories(one).unwrap().about.len(), 1);
    assert_eq!(
        advisories(&format!(r#"{{"vulns":[{one}]}}"#))
            .unwrap()
            .about
            .len(),
        1
    );
    assert!(advisories(r#"{"cve":"X"}"#).is_err());
    assert!(advisories("nothing").is_err());
}

/// Two entries in the shape of CISA's file shortened, with ids of our own.
const KEV: &str = r#"{"title": "CISA Catalog of Known Exploited Vulnerabilities", "catalogVersion": "2026.10.16",
  "dateReleased": "2026-10-16T17:00:00.000Z", "count": 2, "vulnerabilities": [
    {"cveID": "CVE-2026-0001", "vendorProject": "Example", "product": "First", "dateAdded": "2026-10-16",
     "dueDate": "2026-10-19", "knownRansomwareCampaignUse": "Unknown", "cwes": ["CWE-290"]},
    {"cveID": "CVE-2026-0002", "vendorProject": "Example", "product": "Second", "cwes": []}]}"#;

#[test]
fn the_kev_list_marks_only_what_is_in_range() {
    let json = r#"[
      {"id": "EX-1", "affected": [{"package": {"name": "node"}, "ranges": [{"events": [{"introduced": "0"}]}]}]},
      {"id": "GHSA-x", "aliases": ["cve-2026-0001"], "affected": [{"package": {"name": "node"},
        "ranges": [{"events": [{"introduced": "26.0.0"}, {"fixed": "26.15.1"}]}]}]}
    ]"#;
    let mut known = advisories(json).unwrap();
    let list = kev(KEV).unwrap();
    assert_eq!(list.version, "2026.10.16");
    mark_exploited(&mut known.about, &list);
    let mut rows: Vec<Row> = ["v24.24.0", "v26.15.0"]
        .into_iter()
        .map(|folder| runtime(Installer::Nvm, folder).unwrap())
        .collect();
    match_advisories(&mut rows, &known.about);
    // The older one is in range of EX-1 only, which the list does not have.
    assert_eq!(rows[0].advisories, ["EX-1"]);
    assert!(rows[0].exploited.is_empty());
    assert_eq!(rows[1].exploited, ["GHSA-x"]);
    // What is exploited comes first, and only that advisory is called so.
    assert!(
        table(&rows)
            .lines()
            .next()
            .unwrap()
            .contains("26.15.0  in range of EX-1, GHSA-x (known exploited); not checked")
    );
}

#[test]
fn a_file_that_is_no_kev_list_is_an_error() {
    for odd in [
        "nothing",
        r#"{"id": "CVE-2026-0002"}"#,
        r#"{"catalogVersion": "2026.10.16", "vulnerabilities": []}"#,
        r#"{"catalogVersion": "2026.10.16", "vulnerabilities": [{"cve": "CVE-2026-0002"}]}"#,
    ] {
        assert!(kev(odd).is_err(), "{odd}");
    }
}
