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

    // Appearance / behaviour
    pub colored_icons: bool,
    pub single_click_open: bool,
    pub folders_first: bool,
    /// "short" | "long" | "iso"
    pub date_format: String,
    pub reconnect_last: bool,
    pub last_server_id: String,

    // Transfers
    /// "overwrite" | "skip" | "rename" — default for new servers
    pub default_overwrite: String,
    /// 0 = unlimited
    pub speed_limit_kbps: u32,

    // FTP / FTPS
    pub ftp_passive_default: bool,
    pub ftps_verify_default: bool,
    pub connect_timeout_secs: u32,
    /// 0 = off
    pub ftp_keepalive_secs: u32,

    // SFTP
    pub sftp_default_key: String,
    pub sftp_use_agent: bool,
    pub sftp_keepalive_secs: u32,
    /// Octal permission string for uploads ("644"); empty = server default.
    pub sftp_file_mode: String,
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
            colored_icons: true,
            single_click_open: true,
            folders_first: true,
            date_format: "short".into(),
            reconnect_last: false,
            last_server_id: String::new(),
            default_overwrite: "overwrite".into(),
            speed_limit_kbps: 0,
            ftp_passive_default: true,
            ftps_verify_default: true,
            connect_timeout_secs: 15,
            ftp_keepalive_secs: 25,
            sftp_default_key: String::new(),
            sftp_use_agent: true,
            sftp_keepalive_secs: 25,
            sftp_file_mode: String::new(),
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

/// Pushes the transfer/connection knobs to the engine.
pub fn apply_engine_tuning() {
    use std::sync::atomic::Ordering;
    let s = get();
    crate::engine::tuning::CONNECT_TIMEOUT_SECS.store(s.connect_timeout_secs.clamp(3, 120) as u64, Ordering::Relaxed);
    crate::engine::tuning::SPEED_LIMIT_BPS.store(s.speed_limit_kbps as u64 * 1024, Ordering::Relaxed);
    crate::engine::tuning::SFTP_USE_AGENT.store(s.sftp_use_agent, Ordering::Relaxed);
    crate::engine::tuning::SFTP_FILE_MODE.store(parse_mode(&s.sftp_file_mode).unwrap_or(0), Ordering::Relaxed);
}

/// "644" / "0755" -> permission bits; None if not a valid octal mode.
pub fn parse_mode(s: &str) -> Option<u32> {
    let t = s.trim();
    if t.is_empty() || t.len() > 4 {
        return None;
    }
    u32::from_str_radix(t, 8).ok().filter(|m| *m <= 0o7777)
}

pub fn default_overwrite() -> crate::models::OverwritePolicy {
    use crate::models::OverwritePolicy;
    match get().default_overwrite.as_str() {
        "skip" => OverwritePolicy::Skip,
        "rename" => OverwritePolicy::Rename,
        _ => OverwritePolicy::Overwrite,
    }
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
        assert!(s.single_click_open);
    }

    #[test]
    fn parses_octal_modes() {
        assert_eq!(parse_mode("644"), Some(0o644));
        assert_eq!(parse_mode("0755"), Some(0o755));
        assert_eq!(parse_mode("9"), None);
        assert_eq!(parse_mode(""), None);
    }
}
