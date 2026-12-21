//! Pitstop: what on this Mac is out of date? This first version asks only what the Mac already
//! knows: Homebrew's own index, the updates macOS has found, and what each app says about itself.
//! It reaches no network and updates nothing.

use serde::Serialize;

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
    /// "system", "formula", "cask" or "app".
    pub kind: &'static str,
    pub name: String,
    pub installed: String,
    pub newest: Option<String>,
    pub state: State,
    /// Who knows the newest version: Homebrew, macOS, the App Store or the app's own feed.
    pub source: String,
    /// The command or place that updates it. Pitstop runs none of them.
    pub update: Option<String>,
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

/// The rows as a table for a terminal: what is outdated first.
pub fn table(rows: &[Row]) -> String {
    let wide = |f: fn(&Row) -> usize| rows.iter().map(f).max().unwrap_or(0);
    let (name, have) = (
        wide(|r| r.name.chars().count()),
        wide(|r| r.installed.chars().count()),
    );
    let mut order: Vec<&Row> = rows.iter().collect();
    order.sort_by_key(|r| r.state != State::Outdated);
    order
        .iter()
        .map(|r| {
            let what = match (&r.newest, r.state) {
                (Some(newest), _) => format!("→ {newest}"),
                (None, State::NotChecked) => "not checked".to_string(),
                (None, _) => "current".to_string(),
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
