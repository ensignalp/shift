//! Application preferences, kept in ~/.config/shift/settings.json.
//!
//! Every field has a serde default so older or partial files keep loading.
//! The light/dark choice stays in ~/.config/shift/appearance (see ui::theme)
//! for compatibility with earlier versions.

use std::cell::RefCell;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// "system" or one of ui::theme::ACCENTS (blue, violet, ...).
    pub accent: String,
    /// Window corner radius in px when Shift draws its own title bar.
    pub window_radius: u32,
    /// Corner radius of the floating cards (sidebar, panes, panel).
    pub card_radius: u32,
    /// "comfortable" | "compact"
    pub density: String,
    /// "auto" | "app" | "desktop": who draws the title bar (applies on restart).
    pub titlebar: String,

    /// Start folder of the local pane; empty = home.
    pub local_start_dir: String,
    pub local_show_hidden: bool,
    pub confirm_delete: bool,

    pub notify_transfers: bool,
    pub auto_clear_transfers: bool,

    pub panel_visible: bool,
    pub sidebar_visible: bool,
    pub panel_height: i32,
    /// "transfers" | "log"
    pub panel_tab: String,

    pub window_width: i32,
    pub window_height: i32,
    pub window_maximized: bool,
    /// Position of the local/remote divider as a fraction of the width.
    pub split_ratio: f64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            accent: "system".into(),
            window_radius: 18,
            card_radius: 15,
            density: "comfortable".into(),
            titlebar: "auto".into(),
            local_start_dir: String::new(),
            local_show_hidden: false,
            confirm_delete: true,
            notify_transfers: true,
            auto_clear_transfers: false,
            panel_visible: true,
            sidebar_visible: true,
            panel_height: 200,
            panel_tab: "log".into(),
            window_width: 1180,
            window_height: 760,
            window_maximized: false,
            split_ratio: 0.5,
        }
    }
}

fn path() -> Option<std::path::PathBuf> {
    dirs::config_dir().map(|d| d.join("shift").join("settings.json"))
}

fn load() -> AppSettings {
    path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(s: &AppSettings) {
    let Some(p) = path() else { return };
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(s) {
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

thread_local! {
    static SETTINGS: RefCell<AppSettings> = RefCell::new(load());
}

/// Snapshot of the current settings.
pub fn get() -> AppSettings {
    SETTINGS.with(|s| s.borrow().clone())
}

/// Change settings and write them to disk.
pub fn update(f: impl FnOnce(&mut AppSettings)) {
    SETTINGS.with(|s| {
        let mut s = s.borrow_mut();
        let before = s.clone();
        f(&mut s);
        if *s != before {
            save(&s);
        }
    });
}

/// Folder the local pane opens at start.
pub fn local_start_dir() -> std::path::PathBuf {
    let s = get();
    let dir = s.local_start_dir.trim();
    if !dir.is_empty() {
        let p = crate::engine::expand_tilde(dir);
        if p.is_dir() {
            return p;
        }
    }
    dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_settings_file_keeps_defaults() {
        let s: AppSettings = serde_json::from_str(r#"{"window_radius": 20, "unknown": 1}"#).unwrap();
        assert_eq!(s.window_radius, 20);
        assert!(s.confirm_delete);
        assert_eq!(s.panel_tab, "log");
    }
}
