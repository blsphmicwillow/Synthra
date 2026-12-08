//! `cargo xtask <command>`: the repository's tooling, in Rust.
//!
//! Replaces the old Node scripts (scripts/*.mjs), so CI and contributors need
//! only a Rust toolchain. Run `cargo xtask help` for the list.

use std::path::PathBuf;
use std::process::ExitCode;

use xtask::{docs, feed, plugins, sign, wav, workspace_root, Args};

const HELP: &str = "\
cargo xtask <command>

  version                      Print the app version (crates/openbeats-app).
  docs-check                   Version, release links and relative links in
                               README.md, docs/INSTALL.md and CHANGELOG.md.
  sign <file>... [--app-version <v>] [--pubkey <file>]
                               Write <file>.sig for each file with the updater
                               key in TAURI_SIGNING_PRIVATE_KEY (password in
                               TAURI_SIGNING_PRIVATE_KEY_PASSWORD), then check it
                               against packaging/updater.pub.
  keygen <path>                Make a new updater key pair (asks for a password):
                               <path> is the secret key in the secret's format,
                               <path>.pub the public key for packaging/updater.pub.
                               Run it on your own machine; never commit <path>.
  feed --dir <in> --version <x.y.z> --build <n> --out <dir> [--notes <text>]
                               Build latest-gpui.json from synthra-gpui-*.gz
                               packages and their .sig files.
  plugins-check                Validate plugins/registry.json.
  plugins-fetch                Resolve the registry's GitHub releases into
                               plugins/registry.lock.json (uses curl; set
                               GITHUB_TOKEN to avoid the anonymous rate limit).
  wav-rms <file.wav> [threshold]
                               Fail unless the WAV file's RMS reaches the
                               threshold (default 0.001).
";

fn main() -> ExitCode {
    let mut argv = std::env::args().skip(1);
    let command = argv.next().unwrap_or_else(|| "help".into());
    let args = Args::new(argv.collect());
    let root = workspace_root();
    let result = match command.as_str() {
        "version" => docs::app_version(&root).map(|v| println!("{v}")),
        "docs-check" => docs::check(&root).map(|summary| println!("{summary}")),
        "sign" => run_sign(&root, &args),
        "feed" => run_feed(&args),
        "keygen" => run_keygen(&args),
        "plugins-check" => plugins::check_file(&root.join("plugins/registry.json"))
            .map(|summary| println!("{summary}")),
        "plugins-fetch" => plugins::fetch(&root),
        "wav-rms" => run_wav(&args),
        "help" | "--help" | "-h" => {
            print!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown command `{other}`\n\n{HELP}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask {command}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run_sign(root: &std::path::Path, args: &Args) -> Result<(), String> {
    let files = args.positional();
    if files.is_empty() {
        return Err("usage: cargo xtask sign <file>... [--app-version <v>]".into());
    }
    let key = std::env::var("TAURI_SIGNING_PRIVATE_KEY")
        .map_err(|_| "TAURI_SIGNING_PRIVATE_KEY is not set".to_string())?;
    let password = std::env::var("TAURI_SIGNING_PRIVATE_KEY_PASSWORD").unwrap_or_default();
    let pubkey_path = args
        .value("--pubkey")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("packaging/updater.pub"));
    let pubkey = std::fs::read_to_string(&pubkey_path)
        .map_err(|e| format!("{}: {e}", pubkey_path.display()))?;
    let signer = sign::Signer::from_tauri_key(&key, &password)?;
    for file in files {
        let path = PathBuf::from(file);
        let sig = signer.sign_file(&path, args.value("--app-version"))?;
        sign::verify(
            &std::fs::read(&path).map_err(|e| e.to_string())?,
            &sig,
            pubkey.trim(),
        )
        .map_err(|e| format!("{file}: the signature does not match packaging/updater.pub ({e})"))?;
        let out = sign::sig_path(&path);
        std::fs::write(&out, &sig).map_err(|e| format!("{}: {e}", out.display()))?;
        println!("signed {}", path.display());
    }
    Ok(())
}

fn run_feed(args: &Args) -> Result<(), String> {
    let need = |flag: &str| {
        args.value(flag).ok_or_else(|| {
            format!(
                "missing {flag}\nusage: cargo xtask feed --dir <in> --version <x.y.z> --build <n> --out <dir> [--notes <text>]"
            )
        })
    };
    let dir = PathBuf::from(need("--dir")?);
    let out = PathBuf::from(need("--out")?);
    let build: u64 = need("--build")?
        .parse()
        .map_err(|_| "--build must be a number".to_string())?;
    let summary = feed::write(
        &dir,
        &out,
        need("--version")?,
        build,
        args.value("--notes").unwrap_or(""),
    )?;
    println!("{summary}");
    Ok(())
}

fn run_wav(args: &Args) -> Result<(), String> {
    let pos = args.positional();
    let file = pos
        .first()
        .ok_or("usage: cargo xtask wav-rms <file.wav> [threshold]")?;
    let threshold: f64 = match pos.get(1) {
        Some(t) => t.parse().map_err(|_| "threshold must be a number")?,
        None => 0.001,
    };
    let bytes = std::fs::read(file).map_err(|e| format!("{file}: {e}"))?;
    let stats = wav::stats(&bytes)?;
    println!("{}", stats.to_json(file, threshold));
    stats.require(threshold)
}

fn run_keygen(args: &Args) -> Result<(), String> {
    let path = PathBuf::from(
        *args
            .positional()
            .first()
            .ok_or("usage: cargo xtask keygen <path>")?,
    );
    if path.exists() {
        return Err(format!("{} exists; not overwriting a key", path.display()));
    }
    let (secret, public) = sign::generate_interactive()?;
    std::fs::write(&path, secret).map_err(|e| format!("{}: {e}", path.display()))?;
    let pub_path = sign::pub_path(&path);
    std::fs::write(&pub_path, public).map_err(|e| format!("{}: {e}", pub_path.display()))?;
    println!(
        "secret key: {}\npublic key: {}\nPut the secret key and its password in the TAURI_SIGNING_PRIVATE_KEY\nand TAURI_SIGNING_PRIVATE_KEY_PASSWORD repository secrets, and the public key in\npackaging/updater.pub (and updater::PUBLIC_KEY in the app).",
        path.display(),
        pub_path.display()
    );
    Ok(())
}
