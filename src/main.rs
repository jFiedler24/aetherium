//! aetherium — a MobaXterm-style SSH/SFTP client built on gpui (Zed's UI
//! framework). Entry point: opens the main window with [`ui::RootView`].
//!
//! SVG icons are embedded via [`assets::EmbeddedAssets`].

// GUI-subsystem binary on Windows: no console window next to the UI. stderr
// is unavailable there, so the logger mirrors to a file (see below).
// [impl->feat~windows-parity~1]
// [impl->req~windows-gui-subsystem~1]
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod api;
mod assets;
mod collect;
mod crypto;
mod history;
mod log_highlight;
mod profiles;
mod recents;
mod session;
mod terminal_model;
mod text_field;
mod theme;
mod ui;
#[cfg(windows)]
mod windows_dispatch;
#[cfg(windows)]
mod windows_drag;
mod zip;

use gpui::{point, prelude::*, px, size, App, Bounds, KeyBinding, WindowBounds, WindowOptions};

use crate::ui::{
    CancelDelete, ConfirmDelete, DeleteEntry, RenameEntry, RootView, TreeDown, TreeLeft,
    TreePageDown, TreePageUp, TreeRight, TreeUp,
};

const LOG_TIMESTAMP_FORMAT: &str = "%Y-%m-%dT%H:%M:%S%.3f%:z";

// [impl->req~detailed-log-timestamps~1]
pub(crate) fn detailed_timestamp() -> String {
    jiff::ZonedDateTime::now()
        .strftime(LOG_TIMESTAMP_FORMAT)
        .to_string()
}

// [impl->req~detailed-log-timestamps~1]
fn format_log_lines(timestamp: &str, level: log::Level, message: &str) -> String {
    message
        .split('\n')
        .map(|line| {
            let line = line.strip_suffix('\r').unwrap_or(line);
            format!("{timestamp} [{level}] {line}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Minimal stderr logger so gpui's warnings (font fallback, shaping, asset
/// errors) are visible when running the binary directly. On Windows the
/// binary is a GUI app without a console, so there the lines are appended to
/// `<config dir>/aetherium.log` instead.
struct AppLogger;

impl log::Log for AppLogger {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, record: &log::Record) {
        let line = format_log_lines(
            &detailed_timestamp(),
            record.level(),
            &record.args().to_string(),
        );
        #[cfg(windows)]
        {
            let path = crate::crypto::config_dir().join("aetherium.log");
            use std::io::Write as _;
            if let Ok(mut file) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
            {
                let _ = writeln!(file, "{line}");
            }
        }
        eprintln!("{line}");
    }
    fn flush(&self) {}
}

static LOGGER: AppLogger = AppLogger;

fn main() {
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(log::LevelFilter::Info);
    // Rootcausing crashes on Windows builds needs the panic's location and
    // backtrace in the log file; the default hook only writes to stderr,
    // which a GUI-subsystem binary discards.
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown>".into());
        let message = if let Some(text) = info.payload().downcast_ref::<&str>() {
            (*text).to_string()
        } else if let Some(text) = info.payload().downcast_ref::<String>() {
            text.clone()
        } else {
            "<non-string payload>".to_string()
        };
        let backtrace = std::backtrace::Backtrace::force_capture();
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("<unnamed>").to_string();
        log::error!("PANIC on thread '{name}' at {location}: {message}\n{backtrace}");
    }));
    // Bundled Zed themes + the saved preference, before any rendering.
    theme::init();
    gpui_platform::application()
        .with_assets(assets::EmbeddedAssets)
        .run(|cx: &mut App| {
        // Bundled Lilex guarantees a true monospace for the terminal; user
        // fonts may still override/extend afterwards.
        assets::load_bundled_fonts(cx);
        // Optional user fonts (e.g. Zed Sans/Mono) from the config dir.
        assets::load_user_fonts(cx);
        // Key bindings for the text fields (profile form).
        cx.bind_keys([
            KeyBinding::new("backspace", text_field::Backspace, Some("TextField")),
            KeyBinding::new("delete", text_field::Delete, Some("TextField")),
            KeyBinding::new("left", text_field::Left, Some("TextField")),
            KeyBinding::new("right", text_field::Right, Some("TextField")),
            KeyBinding::new("home", text_field::Home, Some("TextField")),
            KeyBinding::new("end", text_field::End, Some("TextField")),
            KeyBinding::new("ctrl-v", text_field::Paste, Some("TextField")),
            KeyBinding::new("cmd-v", text_field::Paste, Some("TextField")),
            KeyBinding::new("tab", text_field::Tab, Some("TextField")),
            KeyBinding::new("shift-tab", text_field::Backtab, Some("TextField")),
        ]);
        // File-tree shortcuts: Delete/Backspace ask to delete the selected
        // entry; while the confirmation dialog is up, Enter confirms and
        // Escape cancels. F2 renames inline. The arrow keys walk the visible
        // rows (scrolling them into view), Right expands a directory (or
        // steps into it) and Left collapses it (or moves to the parent row);
        // PageUp/PageDown scroll by a viewport, so the tree is fully usable
        // without a mouse wheel.
        cx.bind_keys([
            KeyBinding::new("delete", DeleteEntry, Some("FileTree")),
            KeyBinding::new("backspace", DeleteEntry, Some("FileTree")),
            KeyBinding::new("enter", ConfirmDelete, Some("FileTree")),
            KeyBinding::new("escape", CancelDelete, Some("FileTree")),
            KeyBinding::new("f2", RenameEntry, Some("FileTree")),
            KeyBinding::new("up", TreeUp, Some("FileTree")),
            KeyBinding::new("down", TreeDown, Some("FileTree")),
            KeyBinding::new("pageup", TreePageUp, Some("FileTree")),
            KeyBinding::new("pagedown", TreePageDown, Some("FileTree")),
            KeyBinding::new("left", TreeLeft, Some("FileTree")),
            KeyBinding::new("right", TreeRight, Some("FileTree")),
        ]);

        let bounds = Bounds {
            origin: point(px(60.), px(60.)),
            size: size(px(1200.), px(760.)),
        };
            // The optional local REST API starts only on explicit request.
            // [impl->req~rest-api-disabled-by-default~1]
            // [impl->feat~rest-api-opt-in~1]
        let (api_tx, api_rx) = std::sync::mpsc::channel();
            let api_enabled = api::requested(
                std::env::args_os().any(|arg| arg == "--api"),
                std::env::var("AETHERIUM_API").ok().as_deref(),
                std::env::var("AETHERIUM_API_PORT").ok().as_deref(),
            );
            let api_info = if api_enabled {
                api::start(api_tx)
            } else {
                None
            };
        if let Some(info) = api_info.as_ref() {
            log::info!(
                "REST API listening on {} (bearer token: {})",
                api::url(info),
                info.token_path.display()
            );
            } else if api_enabled {
                log::warn!("REST API requested but no localhost port could be bound");
        }
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(720.), px(480.))),
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some("aetherium".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            move |_, cx| cx.new(|cx| RootView::new(cx, api_rx, api_info)),
        )
        .expect("open main window");
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    // [utest->req~detailed-log-timestamps~1]
    #[test]
    fn every_diagnostic_line_has_the_same_detailed_timestamp() {
        let timestamp = super::detailed_timestamp();
        let timestamp_pattern = regex::Regex::new(
            r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}\.\d{3}[+-]\d{2}:\d{2}$",
        )
        .unwrap();
        assert!(
            timestamp_pattern.is_match(&timestamp),
            "unexpected timestamp: {timestamp}"
        );

        let formatted = super::format_log_lines(
            "2026-11-12T20:23:45.123+01:00",
            log::Level::Error,
            "first line\r\nsecond line",
        );
        assert_eq!(
            formatted,
            "2026-11-12T20:23:45.123+01:00 [ERROR] first line\n\
             2026-11-12T20:23:45.123+01:00 [ERROR] second line"
        );
    }
}
