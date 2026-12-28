//! Pitstop: what on this Mac is out of date? This first version asks only what the Mac already
//! knows: Homebrew's own index, the updates macOS has found, and what each app says about itself.
//! It reaches no network and updates nothing.

use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// A newer version is known.
    Outdated,
    /// Nothing newer is known to whoever was asked.
    Current,
    /// Installed, and nobody was asked whether there is a newer one: that takes the network.
    NotChecked,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    /// "system", "formula", "cask", "app" or "runtime".
    pub kind: &'static str,
    pub name: String,
    pub installed: String,
    pub newest: Option<String>,
    pub state: State,
    /// Who knows the newest version: Homebrew, macOS, the App Store or the app's own feed.
    pub source: String,
    /// The command or place that updates it. Pitstop runs none of them.
    pub update: Option<String>,
    /// The ids of the advisories the user gave whose version range holds this version.
    pub advisories: Vec<String>,
    /// Those of them that the user's KEV list says are being exploited.
    pub exploited: Vec<String>,
}

/// `brew outdated --json=v2`: `{"formulae":[{"name","installed_versions":[…],"current_version"}],
/// "casks":[…]}`. Homebrew only lists what it calls outdated, so every row is.
pub fn brew_outdated(json: &str) -> Option<Vec<Row>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let mut rows = Vec::new();
    for (key, kind) in [("formulae", "formula"), ("casks", "cask")] {
        for item in v.get(key)?.as_array()? {
            let name = item.get("name")?.as_str()?.to_string();
            let installed = item
                .get("installed_versions")
                .and_then(|i| i.as_array())
                .and_then(|i| i.last())
                .and_then(|i| i.as_str())
                .unwrap_or("")
                .to_string();
            let newest = item.get("current_version").and_then(|n| n.as_str())?;
            let pinned = item.get("pinned").and_then(|p| p.as_bool()) == Some(true);
            let flag = if kind == "cask" { " --cask" } else { "" };
            rows.push(Row {
                kind,
                update: Some(if pinned {
                    format!("brew unpin {name} && brew upgrade{flag} {name}")
                } else {
                    format!("brew upgrade{flag} {name}")
                }),
                name,
                installed,
                newest: Some(newest.to_string()),
                state: State::Outdated,
                source: "Homebrew's index on this Mac".to_string(),
                advisories: Vec::new(),
                exploited: Vec::new(),
            });
        }
    }
    Some(rows)
}

/// What macOS's own search found and is offering, from `defaults read
/// /Library/Preferences/com.apple.SoftwareUpdate RecommendedUpdates`: pairs of
/// `"Display Name" = …;` and `"Display Version" = …;` in an old-style property list.
pub fn recommended(text: &str) -> Vec<(String, String)> {
    let value = |line: &str, key: &str| {
        let rest = line
            .trim()
            .strip_prefix(key)?
            .trim_start()
            .strip_prefix('=')?;
        Some(
            rest.trim()
                .trim_end_matches(';')
                .trim()
                .trim_matches('"')
                .to_string(),
        )
    };
    let mut found = Vec::new();
    let mut name: Option<String> = None;
    for line in text.lines() {
        if let Some(n) = value(line, "\"Display Name\"") {
            name = Some(n);
        } else if let Some(version) = value(line, "\"Display Version\"")
            && let Some(name) = name.take()
        {
            found.push((name, version));
        }
    }
    found
}

/// The rows for macOS itself: one per update macOS is offering, or one that says none is.
pub fn system(installed: &str, recommended: &[(String, String)]) -> Vec<Row> {
    let place = Some("System Settings › General › Software Update".to_string());
    if recommended.is_empty() {
        return vec![Row {
            kind: "system",
            name: "macOS".to_string(),
            installed: installed.to_string(),
            newest: None,
            state: State::Current,
            source: "macOS's last own search for updates".to_string(),
            advisories: Vec::new(),
            exploited: Vec::new(),
            update: None,
        }];
    }
    recommended
        .iter()
        .map(|(name, version)| Row {
            kind: "system",
            name: name.clone(),
            // Only for macOS itself is the installed version known from here.
            installed: if name.starts_with("macOS") {
                installed.to_string()
            } else {
                String::new()
            },
            newest: Some(version.clone()),
            state: State::Outdated,
            source: "macOS's last own search for updates".to_string(),
            advisories: Vec::new(),
            exploited: Vec::new(),
            update: place.clone(),
        })
        .collect()
}

/// An app, from its Info.plist as `plutil -convert json` prints it. `receipt`: it holds an
/// App Store receipt. Whether a newer version exists takes the network, which this version
/// does not use: the row says who would know.
pub fn app(info_json: &str, receipt: bool) -> Option<Row> {
    let v: serde_json::Value = serde_json::from_str(info_json).ok()?;
    let text = |key: &str| {
        v.get(key)
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
    };
    let name = text("CFBundleName")
        .or(text("CFBundleDisplayName"))
        .or(text("CFBundleExecutable"))?;
    let installed = text("CFBundleShortVersionString").or(text("CFBundleVersion"))?;
    let feed = text("SUFeedURL").and_then(host);
    let (source, update) = if receipt {
        (
            "the App Store".to_string(),
            Some("App Store › Updates".to_string()),
        )
    } else if let Some(host) = feed {
        (format!("its own update feed at {host}"), None)
    } else {
        (
            "nobody Pitstop can ask: it has no update feed and no App Store receipt".to_string(),
            None,
        )
    };
    Some(Row {
        kind: "app",
        name: name.to_string(),
        installed: installed.to_string(),
        newest: None,
        state: State::NotChecked,
        source,
        update,
        advisories: Vec::new(),
        exploited: Vec::new(),
    })
}

/// The host of an https or http address, for saying where a feed lives without the whole address.
fn host(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    let plain = |c: char| c.is_ascii_alphanumeric() || ".-:".contains(c);
    (!host.is_empty() && host.chars().all(plain)).then(|| host.to_string())
}

/// Who installs language runtimes side by side, and how it names a version's folder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Installer {
    /// `~/.nvm/versions/node/v26.15.0`
    Nvm,
    /// `~/.local/share/fnm/node-versions/v24.24.0`
    Fnm,
    /// `~/.pyenv/versions/3.13.18`
    Pyenv,
    /// `~/.local/share/uv/python/cpython-3.12.1-macos-aarch64-none`
    Uv,
    /// `/opt/homebrew/Cellar/node@24/24.24.0`, given as `node@24/24.24.0`
    Homebrew,
}

/// A runtime from the name of its version's folder. None for a folder that is no whole version:
/// uv's `cpython-3.12-…` is a link to one, and pyenv also holds environments and other Pythons.
pub fn runtime(by: Installer, folder: &str) -> Option<Row> {
    let (name, version, who) = match by {
        Installer::Nvm => ("Node.js", folder.strip_prefix('v')?, "nvm"),
        Installer::Fnm => ("Node.js", folder.strip_prefix('v')?, "fnm"),
        Installer::Pyenv => ("Python", folder, "pyenv"),
        Installer::Uv => {
            let rest = folder.strip_prefix("cpython-")?;
            ("Python", rest.split('-').next()?, "uv")
        }
        Installer::Homebrew => {
            let (formula, version) = folder.split_once('/')?;
            let name = match formula.split('@').next()? {
                "node" => "Node.js",
                "python" => "Python",
                _ => return None,
            };
            // Homebrew's own rebuilds of a version end in _1, _2.
            (name, version.split('_').next()?, "Homebrew")
        }
    };
    let whole = version.split('.').count() == 3
        && version
            .split('.')
            .all(|part| part.starts_with(|c: char| c.is_ascii_digit()));
    whole.then(|| Row {
        kind: "runtime",
        name: name.to_string(),
        installed: version.to_string(),
        newest: None,
        state: State::NotChecked,
        source: format!("nobody was asked; installed by {who}"),
        update: None,
        advisories: Vec::new(),
        exploited: Vec::new(),
    })
}

/// One stretch of versions an advisory is about.
#[derive(Clone, Debug, Default, PartialEq)]
struct Range {
    introduced: String,
    /// The first version without the problem.
    fixed: Option<String>,
    /// The last version with it, when no fixed one is named.
    last: Option<String>,
}

impl Range {
    fn holds(&self, version: &str) -> bool {
        !newer(&self.introduced, version)
            && self
                .fixed
                .as_ref()
                .is_none_or(|fixed| newer(fixed, version))
            && self.last.as_ref().is_none_or(|last| !newer(version, last))
    }
}

/// An advisory, as far as its versions go.
#[derive(Clone, Debug, PartialEq)]
pub struct Advisory {
    pub id: String,
    /// Its other names: an advisory with an id of its own often says here which CVE it is.
    aliases: Vec<String>,
    /// Whether the KEV list has it.
    exploited: bool,
    /// The product, as `product` spells it.
    product: String,
    ranges: Vec<Range>,
}

/// The advisories in a file, and how many entries in it are not about a program Pitstop lists.
#[derive(Debug, Default, PartialEq)]
pub struct Advisories {
    pub about: Vec<Advisory>,
    pub skipped: usize,
}

/// Reads the OSV format (ossf.github.io/osv-schema): one record, a list of them, or
/// `{"vulns": […]}`. An entry for a package registry (npm, PyPI, crates.io…) is about a library,
/// not a program of the same name, so only one without an ecosystem or for Homebrew counts.
pub fn advisories(json: &str) -> Result<Advisories, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("not JSON: {e}"))?;
    let records = match (&v, v.get("vulns")) {
        (serde_json::Value::Array(list), _) => list.clone(),
        (_, Some(serde_json::Value::Array(list))) => list.clone(),
        _ => vec![v],
    };
    let mut out = Advisories::default();
    for record in &records {
        let id = record.get("id").and_then(|x| x.as_str());
        let affected = record.get("affected").and_then(|x| x.as_array());
        let (Some(id), Some(affected)) = (id, affected) else {
            return Err("not in the OSV format: a record needs an id and a list affected".into());
        };
        let aliases: Vec<String> = record
            .get("aliases")
            .and_then(|x| x.as_array())
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect();
        for entry in affected {
            let text = |key: &str| {
                entry
                    .get("package")
                    .and_then(|p| p.get(key))
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
            };
            let ranges: Vec<Range> = entry
                .get("ranges")
                .and_then(|r| r.as_array())
                .into_iter()
                .flatten()
                // Commits say nothing about an installed version.
                .filter(|r| r.get("type").and_then(|t| t.as_str()) != Some("GIT"))
                .flat_map(events)
                .collect();
            let program = matches!(text("ecosystem"), "" | "Homebrew");
            if !program || text("name").is_empty() || ranges.is_empty() {
                out.skipped += 1;
                continue;
            }
            out.about.push(Advisory {
                id: id.to_string(),
                aliases: aliases.clone(),
                exploited: false,
                product: product(text("name")),
                ranges,
            });
        }
    }
    Ok(out)
}

/// CISA's list of vulnerabilities that are known to be exploited (KEV).
#[derive(Debug, PartialEq)]
pub struct Kev {
    /// The day of the list, as it says itself: an old list misses what came after it.
    pub version: String,
    cves: BTreeSet<String>,
}

/// Reads the KEV catalog as CISA publishes it in JSON. It names products and no versions, so it says
/// nothing about this Mac by itself: only whether an advisory that is in range is being exploited.
pub fn kev(json: &str) -> Result<Kev, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("not JSON: {e}"))?;
    let odd = || "not CISA's KEV catalog: it needs a catalogVersion and vulnerabilities, each with a cveID";
    let version = v.get("catalogVersion").and_then(|x| x.as_str());
    let list = v.get("vulnerabilities").and_then(|x| x.as_array());
    let (Some(version), Some(list)) = (version, list) else {
        return Err(odd().into());
    };
    let cves: BTreeSet<String> = list
        .iter()
        .map(|entry| entry.get("cveID")?.as_str().map(str::to_uppercase))
        .collect::<Option<_>>()
        .ok_or_else(odd)?;
    if cves.is_empty() {
        return Err("a KEV catalog without vulnerabilities".into());
    }
    Ok(Kev {
        version: version.to_string(),
        cves,
    })
}

/// Marks the advisories the KEV list has, by their id or one of their aliases.
pub fn mark_exploited(known: &mut [Advisory], kev: &Kev) {
    for advisory in known {
        advisory.exploited = std::iter::once(&advisory.id)
            .chain(&advisory.aliases)
            .any(|id| kev.cves.contains(&id.to_uppercase()));
    }
}

/// OSV's `events`: each `introduced` opens a stretch, `fixed` or `last_affected` ends it.
fn events(range: &serde_json::Value) -> Vec<Range> {
    let mut out: Vec<Range> = Vec::new();
    for event in range
        .get("events")
        .and_then(|e| e.as_array())
        .into_iter()
        .flatten()
    {
        let at = |key: &str| event.get(key).and_then(|x| x.as_str()).map(str::to_string);
        if let Some(introduced) = at("introduced") {
            out.push(Range {
                introduced,
                ..Range::default()
            });
        } else if let Some(open) = out.last_mut() {
            open.fixed = at("fixed").or(open.fixed.take());
            open.last = at("last_affected").or(open.last.take());
        }
    }
    out
}

/// One spelling per product: names are compared without case, and Node.js has several.
fn product(name: &str) -> String {
    let name = name.trim().to_lowercase();
    match name.split('@').next().unwrap_or("") {
        "node" | "nodejs" | "node.js" => "node.js".to_string(),
        "python" | "cpython" => "python".to_string(),
        _ => name,
    }
}

/// Writes on each row which advisories hold its installed version, and says how many rows have
/// a product some advisory is about at all.
pub fn match_advisories(rows: &mut [Row], known: &[Advisory]) -> usize {
    let mut about = 0;
    for row in rows {
        // An offered update's row is named for the new version, not for what is installed.
        if row.kind == "system" || row.installed.is_empty() {
            continue;
        }
        let name = product(&row.name);
        let mut same = known.iter().filter(|a| a.product == name).peekable();
        if same.peek().is_some() {
            about += 1;
        }
        for advisory in same {
            let hit = advisory.ranges.iter().any(|r| r.holds(&row.installed));
            if hit && !row.advisories.contains(&advisory.id) {
                row.advisories.push(advisory.id.clone());
                if advisory.exploited {
                    row.exploited.push(advisory.id.clone());
                }
            }
        }
    }
    about
}

/// `latest` is a higher version than `current`: compared number by number, so 1.10 is newer than
/// 1.9. A part that is not a number counts as 0, and a missing part too: 2.0 is not newer than 2.
pub fn newer(latest: &str, current: &str) -> bool {
    let parts = |s: &str| -> Vec<u64> {
        let mut parts: Vec<u64> = s
            .split('.')
            .map(|p| {
                let digits: String = p.chars().take_while(char::is_ascii_digit).collect();
                digits.parse().unwrap_or(0)
            })
            .collect();
        while parts.last() == Some(&0) {
            parts.pop();
        }
        parts
    };
    parts(latest) > parts(current)
}

/// The rows as a table for a terminal: what is being exploited first, then what an
/// advisory is about, then what is outdated.
pub fn table(rows: &[Row]) -> String {
    let wide = |f: fn(&Row) -> usize| rows.iter().map(f).max().unwrap_or(0);
    let (name, have) = (
        wide(|r| r.name.chars().count()),
        wide(|r| r.installed.chars().count()),
    );
    let mut order: Vec<&Row> = rows.iter().collect();
    order.sort_by_key(|r| {
        (
            r.exploited.is_empty(),
            r.advisories.is_empty(),
            r.state != State::Outdated,
        )
    });
    order
        .iter()
        .map(|r| {
            let what = match (&r.newest, r.state) {
                (Some(newest), _) => format!("→ {newest}"),
                (None, State::NotChecked) => "not checked".to_string(),
                (None, _) => "current".to_string(),
            };
            let what = if r.advisories.is_empty() {
                what
            } else {
                let ids: Vec<String> = r
                    .advisories
                    .iter()
                    .map(|id| match r.exploited.contains(id) {
                        true => format!("{id} (known exploited)"),
                        false => id.clone(),
                    })
                    .collect();
                format!("in range of {}; {what}", ids.join(", "))
            };
            format!(
                "{:7}  {:name$}  {:have$}  {what}\n",
                r.kind, r.name, r.installed
            )
        })
        .collect()
}

#[cfg(test)]
mod tests;
