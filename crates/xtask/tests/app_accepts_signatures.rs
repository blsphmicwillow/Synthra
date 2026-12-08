//! A package signed by `cargo xtask sign` must pass the app's own updater
//! check, or no update would ever install.

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;

#[test]
fn the_app_updater_accepts_xtask_signatures() {
    // A throwaway key pair; the project's secret key never leaves CI.
    let kp = minisign::KeyPair::generate_encrypted_keypair(Some("pw".into())).unwrap();
    let sk = STANDARD.encode(kp.sk.to_box(None).unwrap().into_string());
    let pk = STANDARD.encode(kp.pk.to_box().unwrap().into_string());
    let signer = xtask::sign::Signer::from_tauri_key(&sk, "pw").unwrap();
    let sig = signer
        .sign(
            b"gzip bytes",
            "synthra-gpui-linux-x86_64.gz",
            1,
            Some("1.2.0+build.3"),
        )
        .unwrap();
    assert!(openbeats_app::updater::verify(b"gzip bytes", &sig, &pk).is_ok());
    assert!(openbeats_app::updater::verify(b"other bytes", &sig, &pk).is_err());
}
