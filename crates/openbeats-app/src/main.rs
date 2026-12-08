//! Synthra on GPUI. See docs/GPUI_PORT.md for what is ported so far.

mod ui;

use gpui::{
    px, size, App, AppContext, Application, Bounds, KeyBinding, WindowBounds, WindowOptions,
};
use ui::app::*;

fn main() {
    // `synthra info song.synthra` and friends run without opening a window.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if openbeats_app::cli::is_command(&args) {
        let code = openbeats_app::cli::run(&args, &mut std::io::stdout(), &mut std::io::stderr());
        std::process::exit(code);
    }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    openbeats_app::updater::clean_up();
    // A file double-clicked on Linux or Windows arrives as an argument;
    // macOS sends it as an "open URLs" event instead.
    let from_args = openbeats_app::files::from_args(std::env::args_os());
    let (opened_tx, mut opened_rx) = futures::channel::mpsc::unbounded::<std::path::PathBuf>();
    let app = Application::new().with_assets(ui::style::Assets);
    app.on_open_urls(move |urls| {
        for url in urls {
            let path = url.strip_prefix("file://").unwrap_or(&url);
            let path = std::path::PathBuf::from(percent_decode(path));
            if openbeats_app::files::is_project(&path) {
                let _ = opened_tx.unbounded_send(path);
            }
        }
    });
    app.run(move |cx: &mut App| {
        cx.bind_keys([
            KeyBinding::new("space", TogglePlay, Some("!editing")),
            KeyBinding::new("f11", OpenSettings, Some("!editing")),
            KeyBinding::new("secondary-k", CommandPalette, None),
            KeyBinding::new("f6", AddMarker, Some("!editing")),
            KeyBinding::new("alt-right", NextMarker, Some("!editing")),
            KeyBinding::new("alt-left", PreviousMarker, Some("!editing")),
            KeyBinding::new("secondary-s", SaveProject, Some("!editing")),
            KeyBinding::new("secondary-shift-s", SaveProjectAs, Some("!editing")),
            KeyBinding::new("secondary-o", OpenProject, Some("!editing")),
            KeyBinding::new("secondary-shift-o", ShowProjects, Some("!editing")),
            KeyBinding::new("secondary-n", NewProject, Some("!editing")),
            KeyBinding::new("secondary-z", Undo, Some("!editing")),
            KeyBinding::new("secondary-shift-z", Redo, Some("!editing")),
            KeyBinding::new("secondary-y", Redo, Some("!editing")),
            KeyBinding::new("up", TempoUp, Some("!editing")),
            KeyBinding::new("down", TempoDown, Some("!editing")),
            KeyBinding::new("l", ToggleSongMode, Some("!editing")),
            KeyBinding::new("secondary-r", ExportAudio, Some("!editing")),
            KeyBinding::new("f5", ShowPlaylist, Some("!editing")),
            KeyBinding::new("f7", ShowPianoRoll, Some("!editing")),
            KeyBinding::new("f9", ShowMixer, Some("!editing")),
            KeyBinding::new("secondary-a", SelectAllNotes, Some("!editing")),
            KeyBinding::new("secondary-d", DuplicateNotes, Some("!editing")),
            KeyBinding::new("secondary-c", CopyNotes, Some("!editing")),
            KeyBinding::new("secondary-v", PasteNotes, Some("!editing")),
            KeyBinding::new("delete", DeleteNotes, Some("!editing")),
            KeyBinding::new("backspace", DeleteNotes, Some("!editing")),
            KeyBinding::new("escape", ClearSelection, Some("!editing")),
            KeyBinding::new("r", ToggleRecord, Some("!editing")),
            KeyBinding::new("c", ToggleMetronome, Some("!editing")),
            KeyBinding::new("f10", ToggleBrowserPanel, Some("!editing")),
            KeyBinding::new("pagedown", NextPattern, Some("!editing")),
            KeyBinding::new("pageup", PrevPattern, Some("!editing")),
            KeyBinding::new("f1", ShowHelp, None),
        ]);
        let bounds = Bounds::centered(None, size(px(1280.), px(780.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(960.), px(560.))),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(Studio::new);
                window.focus(&view.read(cx).focus.clone());
                view.update(cx, |studio, cx| {
                    studio.start_recovery(cx);
                    studio.rescan_browser(cx);
                    studio.launch_checks(cx);
                    studio.import_old_projects(cx);
                    if let Some(path) = from_args.clone() {
                        studio.open_path(path, cx);
                    }
                    cx.spawn(async move |this, cx| {
                        use futures::StreamExt;
                        while let Some(path) = opened_rx.next().await {
                            if this.update(cx, |s, cx| s.open_path(path, cx)).is_err() {
                                break;
                            }
                        }
                    })
                    .detach();
                });
                view
            },
        )
        .expect("window opens");
        cx.activate(true);
    });
}

/// `%20` and friends in a `file://` URL.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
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
