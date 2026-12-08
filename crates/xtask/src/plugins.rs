//! `plugins-check` and `plugins-fetch`: the community plugin registry.

use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::Path;

/// Every problem in a registry document; empty when it is valid.
pub fn problems(doc: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    if doc["schemaVersion"] != 1 {
        errors.push("schemaVersion must be 1".to_string());
    }
    let date = Regex::new(r"^\d{4}-\d{2}-\d{2}$").unwrap();
    if !doc["updatedAt"].as_str().is_some_and(|d| date.is_match(d)) {
        errors.push("updatedAt must be YYYY-MM-DD".into());
    }
    let empty = Vec::new();
    let plugins = doc["plugins"].as_array().unwrap_or(&empty);
    if plugins.is_empty() {
        errors.push("plugins must be a non-empty array".into());
    }
    let kebab = Regex::new(r"^[a-z0-9][a-z0-9-]*$").unwrap();
    let repo = Regex::new(r"^[\w.-]+/[\w.-]+$").unwrap();
    let tag = Regex::new(r"^[\w./-]+$").unwrap();
    let mut ids = HashSet::new();
    for (i, p) in plugins.iter().enumerate() {
        let label = format!("plugins[{i}]");
        for field in [
            "id",
            "name",
            "author",
            "description",
            "homepage",
            "repo",
            "license",
        ] {
            if !p[field].as_str().is_some_and(|s| !s.trim().is_empty()) {
                errors.push(format!("{label}.{field} must be a non-empty string"));
            }
        }
        if let Some(id) = p["id"].as_str() {
            if !kebab.is_match(id) {
                errors.push(format!("{label}.id must be kebab-case"));
            }
            if !ids.insert(id.to_string()) {
                errors.push(format!("{label}.id is duplicated"));
            }
        }
        if p["repo"].as_str().is_some_and(|r| !repo.is_match(r)) {
            errors.push(format!("{label}.repo must be owner/name"));
        }
        if p["homepage"]
            .as_str()
            .is_some_and(|h| !h.starts_with("https://"))
        {
            errors.push(format!("{label}.homepage must use https"));
        }
        if p["releaseTag"].as_str().is_some_and(|t| !tag.is_match(t)) {
            errors.push(format!(
                "{label}.releaseTag contains unsupported characters"
            ));
        }
        if let Some(pattern) = p.get("assetPattern") {
            if pattern.as_str().map(Regex::new).is_none_or(|r| r.is_err()) {
                errors.push(format!(
                    "{label}.assetPattern is not a valid regular expression"
                ));
            }
        }
        match p["formats"].as_array() {
            Some(f) if !f.is_empty() => {
                for format in f {
                    if !matches!(format.as_str(), Some("vst3" | "clap" | "au")) {
                        errors.push(format!(
                            "{label}.formats contains unsupported format {format}"
                        ));
                    }
                }
            }
            _ => errors.push(format!("{label}.formats must be a non-empty array")),
        }
        if !p["platforms"].as_array().is_some_and(|a| !a.is_empty()) {
            errors.push(format!("{label}.platforms must be a non-empty array"));
        }
        if !p["verified"].is_boolean() {
            errors.push(format!("{label}.verified must be boolean"));
        }
        if let Some(c) = p.get("category") {
            if !c.as_str().is_some_and(|s| !s.trim().is_empty()) {
                errors.push(format!(
                    "{label}.category must be a non-empty string when present"
                ));
            }
        }
    }
    errors
}

pub fn check_file(path: &Path) -> Result<String, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read registry: {e}"))?;
    let doc: Value =
        serde_json::from_str(&text).map_err(|e| format!("cannot parse registry: {e}"))?;
    let errors = problems(&doc);
    if !errors.is_empty() {
        return Err(format!(
            "plugin registry check failed ({}):\n  - {}",
            errors.len(),
            errors.join("\n  - ")
        ));
    }
    let n = doc["plugins"].as_array().map_or(0, Vec::len);
    Ok(format!(
        "Plugin registry OK — {n} plugin(s), {n} unique id(s)."
    ))
}

fn github(endpoint: &str) -> Result<Value, String> {
    let mut cmd = std::process::Command::new("curl");
    cmd.args([
        "-fsSL",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        "User-Agent: Synthra-plugin-registry",
    ]);
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        cmd.args(["-H", &format!("Authorization: Bearer {token}")]);
    }
    let out = cmd
        .arg(endpoint)
        .output()
        .map_err(|_| "curl is not available".to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

/// One lock entry from a GitHub release.
pub fn lock_entry(plugin: &Value, release: &Value) -> Result<Value, String> {
    let pattern = match plugin["assetPattern"].as_str() {
        Some(p) => Some(Regex::new(p).map_err(|e| e.to_string())?),
        None => None,
    };
    let assets: Vec<Value> = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| {
            pattern
                .as_ref()
                .is_none_or(|re| re.is_match(a["name"].as_str().unwrap_or_default()))
        })
        .map(|a| {
            json!({
                "name": a["name"],
                "size": a["size"],
                "downloadUrl": a["browser_download_url"],
            })
        })
        .collect();
    Ok(json!({
        "id": plugin["id"],
        "repo": plugin["repo"],
        "tag": release["tag_name"],
        "name": release["name"],
        "url": release["html_url"],
        "publishedAt": release["published_at"],
        "draft": release["draft"],
        "prerelease": release["prerelease"],
        "assets": assets,
    }))
}

pub fn fetch(root: &Path) -> Result<(), String> {
    let registry: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("plugins/registry.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let repo = Regex::new(r"^[\w.-]+/[\w.-]+$").unwrap();
    let (mut entries, mut failures) = (Vec::new(), Vec::new());
    for plugin in registry["plugins"].as_array().into_iter().flatten() {
        let id = plugin["id"].as_str().unwrap_or("?");
        let Some(r) = plugin["repo"].as_str().filter(|r| repo.is_match(r)) else {
            failures.push(format!("{id}: invalid repo"));
            continue;
        };
        let endpoint = match plugin["releaseTag"].as_str() {
            Some(tag) => format!("https://api.github.com/repos/{r}/releases/tags/{tag}"),
            None => format!("https://api.github.com/repos/{r}/releases/latest"),
        };
        match github(&endpoint).and_then(|release| lock_entry(plugin, &release)) {
            Ok(entry) => {
                println!(
                    "{id}: {} ({} asset(s))",
                    entry["tag"].as_str().unwrap_or("?"),
                    entry["assets"].as_array().map_or(0, Vec::len)
                );
                entries.push(entry);
            }
            Err(e) => failures.push(format!("{id}: {e}")),
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "plugin release fetch failed:\n  - {}",
            failures.join("\n  - ")
        ));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let lock = json!({
        "schemaVersion": 1,
        "fetchedAt": crate::feed::iso8601(now),
        "source": "plugins/registry.json",
        "entries": entries,
    });
    std::fs::write(
        root.join("plugins/registry.lock.json"),
        serde_json::to_string_pretty(&lock).unwrap() + "\n",
    )
    .map_err(|e| e.to_string())?;
    println!("Wrote plugins/registry.lock.json");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_registry_is_valid() {
        let root = crate::workspace_root();
        check_file(&root.join("plugins/registry.json")).unwrap();
    }

    #[test]
    fn reports_each_problem() {
        let doc = json!({
            "schemaVersion": 2,
            "updatedAt": "yesterday",
            "plugins": [
                {"id": "Bad_Id", "name": "x", "author": "x", "description": "x",
                 "homepage": "http://x", "repo": "nope", "license": "MIT",
                 "formats": ["vst2"], "platforms": [], "verified": "yes",
                 "assetPattern": "("},
            ]
        });
        let p = problems(&doc).join("\n");
        for needle in [
            "schemaVersion",
            "updatedAt",
            "kebab-case",
            "owner/name",
            "https",
            "vst2",
            "platforms",
            "verified",
            "assetPattern",
        ] {
            assert!(p.contains(needle), "missing {needle} in:\n{p}");
        }
    }

    #[test]
    fn lock_entries_filter_assets() {
        let plugin = json!({"id": "g", "repo": "o/r", "assetPattern": "linux"});
        let release = json!({"tag_name": "v1", "assets": [
            {"name": "g-linux.tar.gz", "size": 3, "browser_download_url": "u1"},
            {"name": "g-windows.zip", "size": 4, "browser_download_url": "u2"},
        ]});
        let entry = lock_entry(&plugin, &release).unwrap();
        assert_eq!(entry["assets"].as_array().unwrap().len(), 1);
        assert_eq!(entry["assets"][0]["downloadUrl"], "u1");
    }
}
