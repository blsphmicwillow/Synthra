//! `feed`: builds `latest-gpui.json`, the in-app updater's feed.
//!
//! One gzip-compressed executable per `{os}-{arch}` (`synthra-gpui-<key>.gz`)
//! plus its `.sig`. The feed is all-or-nothing: if any platform is missing,
//! nothing is written. Packages are copied to the output under build-unique
//! names (`b<build>-<file>`) so a new feed never points at an older file.

use serde_json::{json, Map, Value};
use std::path::Path;

pub const BASE_URL: &str = "https://github.com/blsphmicwillow/Synthra/releases/download/updates";

/// Every platform the app publishes; matches `updater::platform_key` in the app.
pub const TARGETS: [&str; 4] = [
    "linux-x86_64",
    "windows-x86_64",
    "darwin-aarch64",
    "darwin-x86_64",
];

pub fn package_name(target: &str) -> String {
    format!("synthra-gpui-{target}.gz")
}

pub fn asset_name(file: &str, build: u64) -> String {
    format!("b{build}-{file}")
}

pub struct Package {
    pub target: String,
    pub file: String,
    pub signature: String,
}

fn valid_version(v: &str) -> bool {
    let parts: Vec<&str> = v.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// The feed document.
pub fn build(
    version: &str,
    build: u64,
    notes: &str,
    pub_date: &str,
    packages: &[Package],
) -> Result<Value, String> {
    if !valid_version(version) {
        return Err(format!("invalid version: {version}"));
    }
    if build < 1 {
        return Err(format!(
            "invalid build number: {build} (local builds must not publish)"
        ));
    }
    let missing: Vec<&str> = TARGETS
        .iter()
        .copied()
        .filter(|t| !packages.iter().any(|p| p.target == *t))
        .collect();
    if !missing.is_empty() {
        return Err(format!("incomplete feed, missing: {}", missing.join(", ")));
    }
    let mut platforms = Map::new();
    for target in TARGETS {
        let pkg = packages.iter().find(|p| p.target == target).unwrap();
        let signature = pkg.signature.trim();
        if signature.is_empty() {
            return Err(format!("empty signature for {target}"));
        }
        platforms.insert(
            target.to_string(),
            json!({
                "url": format!("{BASE_URL}/{}", asset_name(&pkg.file, build)),
                "signature": signature,
            }),
        );
    }
    Ok(json!({
        "version": format!("{version}+build.{build}"),
        "notes": notes,
        "pub_date": pub_date,
        "platforms": platforms,
    }))
}

/// The packages present in `dir`; a package without its `.sig` is an error.
pub fn scan(dir: &Path) -> Result<Vec<Package>, String> {
    let mut out = Vec::new();
    for target in TARGETS {
        let file = package_name(target);
        if !dir.join(&file).is_file() {
            continue;
        }
        let sig = dir.join(format!("{file}.sig"));
        let signature =
            std::fs::read_to_string(&sig).map_err(|_| format!("no signature file for {file}"))?;
        out.push(Package {
            target: target.to_string(),
            file,
            signature,
        });
    }
    Ok(out)
}

/// `2026-12-08T17:04:05Z` for a Unix time (UTC, proleptic Gregorian).
pub fn iso8601(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem / 60 % 60,
        rem % 60
    )
}

/// Scans `dir`, writes `latest-gpui.json` and the renamed packages to `out`.
pub fn write(
    dir: &Path,
    out: &Path,
    version: &str,
    build_no: u64,
    notes: &str,
) -> Result<String, String> {
    let packages = scan(dir)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let feed = build(version, build_no, notes, &iso8601(now), &packages)?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for p in &packages {
        std::fs::copy(dir.join(&p.file), out.join(asset_name(&p.file, build_no)))
            .map_err(|e| format!("{}: {e}", p.file))?;
    }
    let text = serde_json::to_string_pretty(&feed).unwrap() + "\n";
    std::fs::write(out.join("latest-gpui.json"), text).map_err(|e| e.to_string())?;
    Ok(format!(
        "update feed {}: {} packages → {}",
        feed["version"].as_str().unwrap_or_default(),
        packages.len(),
        out.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Package> {
        TARGETS
            .iter()
            .map(|t| Package {
                target: t.to_string(),
                file: package_name(t),
                signature: format!("sig-{t}\n"),
            })
            .collect()
    }

    #[test]
    fn builds_the_feed_the_app_reads() {
        let feed = build("1.2.0", 57, "notes", "2026-12-08T00:00:00Z", &all()).unwrap();
        assert_eq!(feed["version"], "1.2.0+build.57");
        let linux = &feed["platforms"]["linux-x86_64"];
        assert_eq!(
            linux["url"],
            format!("{BASE_URL}/b57-synthra-gpui-linux-x86_64.gz")
        );
        assert_eq!(linux["signature"], "sig-linux-x86_64");
        assert_eq!(feed["platforms"].as_object().unwrap().len(), 4);
    }

    #[test]
    fn refuses_partial_or_local_feeds() {
        let mut some = all();
        some.pop();
        assert!(build("1.2.0", 57, "", "", &some)
            .unwrap_err()
            .contains("darwin-x86_64"));
        assert!(build("1.2.0", 0, "", "", &all()).is_err());
        assert!(build("1.2", 5, "", "", &all()).is_err());
        let mut blank = all();
        blank[0].signature = " \n".into();
        assert!(build("1.2.0", 5, "", "", &blank).is_err());
    }

    #[test]
    fn writes_packages_under_build_unique_names() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out");
        for t in TARGETS {
            std::fs::write(dir.path().join(package_name(t)), t).unwrap();
            std::fs::write(dir.path().join(package_name(t) + ".sig"), "c2ln").unwrap();
        }
        write(dir.path(), &out, "1.2.0", 9, "n").unwrap();
        assert!(out.join("b9-synthra-gpui-windows-x86_64.gz").is_file());
        let feed: Value =
            serde_json::from_str(&std::fs::read_to_string(out.join("latest-gpui.json")).unwrap())
                .unwrap();
        assert_eq!(feed["version"], "1.2.0+build.9");
        // A package without its signature is an error, not a silent skip.
        std::fs::remove_file(dir.path().join("synthra-gpui-linux-x86_64.gz.sig")).unwrap();
        assert!(scan(dir.path()).is_err());
    }

    #[test]
    fn formats_utc_dates() {
        assert_eq!(iso8601(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso8601(1_796_688_245), "2026-12-08T00:04:05Z");
    }
}
