//! `sign`: minisign signatures for the update packages, in the format the
//! old Tauri signer wrote, so the existing key and secrets keep working.
//!
//! The key arrives in `TAURI_SIGNING_PRIVATE_KEY` as base64 of a minisign
//! secret key file (raw key-file text is accepted too); a `.sig` file is base64
//! of the minisign signature file. Only CI holds the secret key; the app and
//! this repository hold the public key (packaging/updater.pub).

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use std::path::{Path, PathBuf};

pub struct Signer(minisign::SecretKey);

fn decode_box(text: &str) -> Result<String, String> {
    let text = text.trim();
    if text.starts_with("untrusted comment:") {
        return Ok(format!("{text}\n"));
    }
    let bytes = STANDARD
        .decode(text.split_whitespace().collect::<String>())
        .map_err(|_| "the key is neither base64 nor a minisign key file".to_string())?;
    String::from_utf8(bytes).map_err(|_| "the decoded key is not text".to_string())
}

impl Signer {
    /// Decrypts the key with `password` ("" for a key without one). The
    /// password is always passed, so minisign never prompts on a terminal.
    pub fn from_tauri_key(key: &str, password: &str) -> Result<Self, String> {
        let text = decode_box(key)?;
        let sk = minisign::SecretKeyBox::from_string(&text)
            .and_then(|b| b.into_secret_key(Some(password.to_string())))
            .map_err(|e| format!("the signing key could not be opened: {e}"))?;
        Ok(Self(sk))
    }

    /// The `.sig` file contents (base64) for `data` named `file_name`.
    pub fn sign(
        &self,
        data: &[u8],
        file_name: &str,
        timestamp: u64,
        app_version: Option<&str>,
    ) -> Result<String, String> {
        let mut trusted = format!("timestamp:{timestamp}\tfile:{file_name}");
        if let Some(v) = app_version {
            trusted.push_str(&format!("\tversion:{v}"));
        }
        let sig = minisign::sign(
            None,
            &self.0,
            data,
            Some(&trusted),
            Some("signature from tauri secret key"),
        )
        .map_err(|e| format!("signing failed: {e}"))?;
        Ok(STANDARD.encode(sig.into_string()))
    }

    pub fn sign_file(&self, path: &Path, app_version: Option<&str>) -> Result<String, String> {
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.sign(&data, &name, now, app_version)
    }
}

/// A new key pair as (secret, public), both base64 of the minisign key files:
/// the formats of the `TAURI_SIGNING_PRIVATE_KEY` secret and
/// `packaging/updater.pub`. minisign asks for the password on the terminal.
pub fn generate_interactive() -> Result<(String, String), String> {
    let kp = minisign::KeyPair::generate_encrypted_keypair(None)
        .map_err(|e| format!("key generation failed: {e}"))?;
    let secret = kp.sk.to_box(None).map_err(|e| e.to_string())?.into_string();
    let public = kp.pk.to_box().map_err(|e| e.to_string())?.into_string();
    Ok((STANDARD.encode(secret), STANDARD.encode(public)))
}

/// `<file>.pub` beside `<file>`.
pub fn pub_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".pub");
    path.with_file_name(name)
}

/// `<file>.sig` beside `<file>`.
pub fn sig_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".sig");
    path.with_file_name(name)
}

/// Checks a base64 `.sig` against a base64 public key file, exactly as the
/// app's updater does before it installs anything.
pub fn verify(data: &[u8], signature_b64: &str, public_key_b64: &str) -> Result<(), String> {
    let text = |b64: &str| decode_box(b64);
    let key = minisign_verify::PublicKey::decode(&text(public_key_b64)?)
        .map_err(|e| format!("bad public key: {e}"))?;
    let sig = minisign_verify::Signature::decode(&text(signature_b64)?)
        .map_err(|e| format!("bad signature: {e}"))?;
    key.verify(data, &sig, true).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A throwaway key pair made for the test; never the project's key.
    fn test_pair(password: &str) -> (String, String) {
        let kp = minisign::KeyPair::generate_encrypted_keypair(Some(password.to_string())).unwrap();
        let sk = STANDARD.encode(kp.sk.to_box(None).unwrap().into_string());
        let pk = STANDARD.encode(kp.pk.to_box().unwrap().into_string());
        (sk, pk)
    }

    #[test]
    fn signs_like_the_tauri_signer() {
        let (sk, pk) = test_pair("hunter2");
        let signer = Signer::from_tauri_key(&sk, "hunter2").unwrap();
        let sig = signer
            .sign(
                b"package bytes",
                "synthra-gpui-linux-x86_64.gz",
                1_700_000_000,
                Some("1.2.0+build.9"),
            )
            .unwrap();
        let text = String::from_utf8(STANDARD.decode(&sig).unwrap()).unwrap();
        assert!(text.starts_with("untrusted comment: signature from tauri secret key\n"));
        assert!(text.contains(
            "trusted comment: timestamp:1700000000\tfile:synthra-gpui-linux-x86_64.gz\tversion:1.2.0+build.9"
        ));
        assert!(verify(b"package bytes", &sig, &pk).is_ok());
        assert!(verify(b"tampered bytes", &sig, &pk).is_err());
        // The raw key-file text works as well as its base64.
        let raw = String::from_utf8(STANDARD.decode(&sk).unwrap()).unwrap();
        assert!(Signer::from_tauri_key(&raw, "hunter2").is_ok());
    }

    #[test]
    fn a_wrong_password_or_key_fails_loudly() {
        let (sk, _) = test_pair("right");
        assert!(Signer::from_tauri_key(&sk, "wrong").is_err());
        assert!(Signer::from_tauri_key("not a key", "").is_err());
        // Signed by another key than the project's public key.
        let sig = Signer::from_tauri_key(&sk, "right")
            .unwrap()
            .sign(b"x", "x", 0, None)
            .unwrap();
        let project_key = include_str!("../../../packaging/updater.pub").trim();
        assert!(verify(b"x", &sig, project_key).is_err());
    }
}
