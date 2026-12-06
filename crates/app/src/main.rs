//! Vexlore: a fast, search-first file explorer for Windows.
//!
//! Module map (see docs/ARCHITECTURE.md):
//! * `state`       view-model rules (history, selection, stale results)
//! * `explorer`    the main GPUI view, keyboard handling and file actions
//! * `ui`/`theme` shared widgets and design tokens
//! * `assets`      bundled SVG icons
//! * `settings`    TOML settings with safe defaults
//! * `diagnostics` logs, crash reports and the panic hook

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod assets;
mod diagnostics;
mod explorer;
mod metadata;
mod settings;
mod state;
mod theme;
mod ui;

use gpui::{
    App, AppContext, Application, Bounds, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, px, size,
};

use explorer::Explorer;

fn main() {
    let _log_guard = diagnostics::init();
    Application::new().with_assets(assets::Assets).run(launch);
}

fn launch(cx: &mut App) {
    // Optional first argument: a folder to open at startup, so Vexlore can be
    // used from a terminal or wired up as a folder handler.
    let start = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let bounds = Bounds::centered(None, size(px(1200.), px(780.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Vexlore".into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_min_size: Some(size(px(720.), px(480.))),
        window_background: WindowBackgroundAppearance::Transparent,
        app_id: Some("Vexlore".to_owned()),
        ..Default::default()
    };

    let opened = cx.open_window(options, |window, cx| {
        let view = cx.new(|cx| Explorer::new(start, cx));
        let focus = view.read(cx).focus.clone();
        window.focus(&focus);
        view
    });

    match opened {
        Ok(_) => cx.activate(true),
        Err(err) => {
            tracing::error!(error = %err, "could not open the main window");
            show_fatal_error(&format!("{err:#}"));
            cx.quit();
        }
    }
}

/// Shows a native error dialog for failures that happen before the window exists.
fn show_fatal_error(details: &str) {
    let _ = rfd::MessageDialog::new()
        .set_title("Vexlore could not start")
        .set_description(format!(
            "{details}\n\nDetails were written to:\n{}",
            diagnostics::log_dir().display()
        ))
        .set_level(rfd::MessageLevel::Error)
        .show();
}
