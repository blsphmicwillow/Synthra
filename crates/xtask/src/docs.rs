//! `docs-check`: keeps the public repository page honest.
//!
//! - every crate in `crates/` (but xtask), packaging/Packager.toml and
//!   CHANGELOG.md agree on the version
//! - release tag/download links and asset names in the docs name that version
//! - relative links and images in README.md and docs/INSTALL.md resolve

use regex::Regex;
use std::path::Path;

pub const DOCS: [&str; 2] = ["README.md", "docs/INSTALL.md"];

fn read(root: &Path, rel: &str) -> Result<String, String> {
    std::fs::read_to_string(root.join(rel)).map_err(|e| format!("{rel}: {e}"))
}

fn crate_version(root: &Path, rel: &str) -> Result<String, String> {
    let doc: toml::Value = read(root, rel)?
        .parse()
        .map_err(|e| format!("{rel}: {e}"))?;
    doc.get("package")
        .and_then(|p| p.get("version"))
        .and_then(|v| v.as_str())
        .map(String::from)
        .ok_or_else(|| format!("{rel} has no package.version"))
}

/// The version the app (and every release asset) carries.
pub fn app_version(root: &Path) -> Result<String, String> {
    crate_version(root, "crates/openbeats-app/Cargo.toml")
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Problems in one Markdown file, for `version`.
pub fn doc_problems(root: &Path, file: &str, text: &str, version: &str) -> Vec<String> {
    let mut errors = Vec::new();
    let release = Regex::new(r"releases/(?:tag|download)/v(\d+\.\d+\.\d+)").unwrap();
    for m in release.captures_iter(text) {
        if &m[1] != version {
            errors.push(format!(
                "{file} links to release v{}, expected v{version}",
                &m[1]
            ));
        }
    }
    let asset = Regex::new(r"(?:OpenBeats|Synthra)[_-](\d+\.\d+\.\d+)").unwrap();
    for m in asset.captures_iter(text) {
        if &m[1] != version {
            errors.push(format!(
                "{file} names a Synthra {} asset, expected {version}",
                &m[1]
            ));
        }
    }
    let link = Regex::new(r"!?\[[^\]]*\]\(([^)]+)\)").unwrap();
    let dir = Path::new(file).parent().unwrap_or(Path::new(""));
    for m in link.captures_iter(text) {
        let target = m[1].trim();
        let lower = target.to_ascii_lowercase();
        if lower.starts_with("http:")
            || lower.starts_with("https:")
            || lower.starts_with("mailto:")
            || target.starts_with('#')
        {
            continue;
        }
        let path = target
            .split('#')
            .next()
            .unwrap_or("")
            .trim_start_matches('<')
            .trim_end_matches('>');
        if path.is_empty() {
            continue;
        }
        if !root.join(dir).join(percent_decode(path)).exists() {
            errors.push(format!("{file} links to missing path: {target}"));
        }
    }
    errors
}

pub fn check(root: &Path) -> Result<String, String> {
    let version = app_version(root)?;
    let mut errors = Vec::new();
    let semver = Regex::new(r"^\d+\.\d+\.\d+$").unwrap();
    if !semver.is_match(&version) {
        errors.push(format!(
            "crates/openbeats-app has no valid version (got {version})"
        ));
    }
    let crates = std::fs::read_dir(root.join("crates")).map_err(|e| e.to_string())?;
    for entry in crates.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "xtask" || !entry.path().join("Cargo.toml").is_file() {
            continue;
        }
        let rel = format!("crates/{name}/Cargo.toml");
        let v = crate_version(root, &rel)?;
        if v != version {
            errors.push(format!(
                "{rel} is {v}, but crates/openbeats-app is {version}"
            ));
        }
    }
    // The installers carry their own copy of the version.
    let packager: toml::Value = read(root, "packaging/Packager.toml")?
        .parse()
        .map_err(|e| format!("packaging/Packager.toml: {e}"))?;
    let packaged = packager
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if packaged != version {
        errors.push(format!(
            "packaging/Packager.toml is {packaged}, but crates/openbeats-app is {version}"
        ));
    }
    if !read(root, "CHANGELOG.md")?.contains(&format!("## {version}")) {
        errors.push(format!("CHANGELOG.md has no \"## {version}\" section"));
    }
    for file in DOCS {
        errors.extend(doc_problems(root, file, &read(root, file)?, &version));
    }
    if !read(root, "README.md")?.contains(&format!("Install Synthra {version}")) {
        errors.push(format!(
            "README.md has no \"Install Synthra {version}\" heading"
        ));
    }
    if !read(root, "docs/INSTALL.md")?.contains(&format!("Installing Synthra {version}")) {
        errors.push(format!(
            "docs/INSTALL.md has no \"Installing Synthra {version}\" heading"
        ));
    }
    if !errors.is_empty() {
        return Err(format!(
            "failed ({}):\n - {}",
            errors.len(),
            errors.join("\n - ")
        ));
    }
    Ok(format!(
        "docs-check passed — version {version}, {} files, relative links resolve.",
        DOCS.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_repository_passes() {
        check(&crate::workspace_root()).unwrap();
    }

    #[test]
    fn flags_stale_versions_and_broken_links() {
        let root = crate::workspace_root();
        let text = "[old](https://github.com/o/r/releases/tag/v1.0.0) \
                    Synthra_1.0.0_amd64.deb [gone](docs/nope.md) \
                    [ok](CHANGELOG.md) [web](https://x.y) [anchor](#top) \
                    ![img](docs/screenshots/studio-default.png)";
        let p = doc_problems(&root, "README.md", text, "1.2.0");
        assert_eq!(p.len(), 3, "{p:?}");
        assert!(
            p[0].contains("v1.0.0") && p[1].contains("1.0.0 asset") && p[2].contains("nope.md")
        );
    }

    #[test]
    fn decodes_escaped_paths() {
        assert_eq!(percent_decode("a%20b.md"), "a b.md");
        assert_eq!(percent_decode("100%"), "100%");
    }
}
