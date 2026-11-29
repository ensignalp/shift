//! Shift design system: one consistent look on every desktop.
//!
//! Palette and radii come from our own apps (quick-send `QsPalette`, Kota
//! cards); layout ideas from Termius. Light/dark follows the desktop (or the
//! user's choice), the accent follows the desktop accent when the XDG portal
//! provides one, else Shift blue. Fonts and icons stay the system's.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use gtk4::prelude::*;

pub type Rgb = (f64, f64, f64);

struct Palette {
    bg: &'static str,
    sidebar: &'static str,
    card: &'static str,
    card_hover: &'static str,
    input: &'static str,
    border: &'static str,
    text: &'static str,
    sub: &'static str,
    faint: &'static str,
    chip: &'static str,
    danger: &'static str,
    success: &'static str,
    warning: &'static str,
    accent: &'static str,
}

// quick-send QsPalette.darkPalette / .light, extended for a desktop app.
const DARK: Palette = Palette {
    bg: "#111214",
    sidebar: "#17181b",
    card: "#1b1c20",
    card_hover: "#222328",
    input: "#141518",
    border: "#2a2b30",
    text: "#f2f2f2",
    sub: "#a3a3a3",
    faint: "#26272c",
    chip: "#222327",
    danger: "#ff6b6b",
    success: "#3ccf8e",
    warning: "#f5a524",
    accent: "#3b82f6",
};

const LIGHT: Palette = Palette {
    bg: "#f2f3f7",
    sidebar: "#e9ebf0",
    card: "#ffffff",
    card_hover: "#f7f8fb",
    input: "#ffffff",
    border: "#e1e3ea",
    text: "#17181c",
    sub: "#6e7079",
    faint: "#e3e4ea",
    chip: "#ecedf2",
    danger: "#e5484d",
    success: "#1a9f5b",
    warning: "#c77c02",
    accent: "#3478f6",
};

fn rgb_css((r, g, b): Rgb) -> String {
    format!("rgb({},{},{})", (r * 255.0).round(), (g * 255.0).round(), (b * 255.0).round())
}

/// Accent presets offered in Settings: (id, colour, label).
pub const ACCENTS: [(&str, &str, &str); 7] = [
    ("blue", "#3b82f6", "Mavi"),
    ("teal", "#0fa5a0", "Turkuaz"),
    ("green", "#22a35a", "Yeşil"),
    ("orange", "#ea7a1a", "Turuncu"),
    ("red", "#e5484d", "Kırmızı"),
    ("pink", "#d6409f", "Pembe"),
    ("violet", "#8b5cf6", "Mor"),
];

/// Settings-driven style knobs.
#[derive(Clone, PartialEq)]
pub struct Style {
    pub accent: String,
    pub radius: u32,
    pub card_radius: u32,
    pub compact: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self { accent: "system".into(), radius: 18, card_radius: 15, compact: false }
    }
}

fn css(dark: bool, accent: Option<Rgb>, style: &Style) -> String {
    let p = if dark { &DARK } else { &LIGHT };
    let preset = ACCENTS.iter().find(|a| a.0 == style.accent).map(|a| a.1.to_string());
    let accent = preset.unwrap_or_else(|| accent.map(rgb_css).unwrap_or_else(|| p.accent.to_string()));
    let defs = format!(
        "@define-color shift_bg {};\n@define-color shift_sidebar {};\n@define-color shift_card {};\n\
@define-color shift_card_hover {};\n@define-color shift_input {};\n@define-color shift_border {};\n\
@define-color shift_text {};\n@define-color shift_sub {};\n@define-color shift_faint {};\n\
@define-color shift_chip {};\n@define-color shift_danger {};\n@define-color shift_success {};\n\
@define-color shift_warning {};\n@define-color shift_accent {};\n\
@define-color accent_color {accent};\n@define-color accent_bg_color {accent};\n\
@define-color theme_selected_bg_color {accent};\n",
        p.bg, p.sidebar, p.card, p.card_hover, p.input, p.border, p.text, p.sub, p.faint,
        p.chip, p.danger, p.success, p.warning, accent
    );
    let mut swatches = String::new();
    for (id, colour, _) in ACCENTS {
        swatches.push_str(&format!("button.swatch.swatch-{id}, button.swatch.swatch-{id}:hover, button.swatch.swatch-{id}:checked {{ background-color: {colour}; }}\n.swatch-line.swatch-line-{id} {{ background-color: {colour}; }}\n"));
    }
    let r = style.radius;
    // Window corners (client-side decorations only) and the content clip.
    let radius = format!(
        "window.shift.csd, .shift-dialog.csd {{ border-radius: {r}px; }}\n\
window.shift.csd > .titlebar, window.shift.csd > headerbar, .shift-dialog.csd > headerbar {{ border-top-left-radius: {r}px; border-top-right-radius: {r}px; }}\n\
window.shift.csd .window-content {{ border-bottom-left-radius: {r}px; border-bottom-right-radius: {r}px; }}\n\
window.shift.csd.maximized, window.shift.csd.fullscreen, window.shift.csd.tiled, window.shift.csd.tiled-top, window.shift.csd.tiled-left, window.shift.csd.tiled-right, window.shift.csd.tiled-bottom {{ border-radius: 0; }}\n\
window.shift.csd.maximized > headerbar, window.shift.csd.tiled > headerbar, window.shift.csd.tiled-top > headerbar, window.shift.csd.tiled-left > headerbar, window.shift.csd.tiled-right > headerbar, window.shift.csd.fullscreen > headerbar {{ border-radius: 0; }}\n\
window.shift.csd.maximized .window-content, window.shift.csd.tiled .window-content, window.shift.csd.tiled-top .window-content, window.shift.csd.tiled-left .window-content, window.shift.csd.tiled-right .window-content, window.shift.csd.tiled-bottom .window-content, window.shift.csd.fullscreen .window-content {{ border-radius: 0; }}\n"
    );
    // Floating cards have their own radius (Settings → Kart köşesi).
    let inner = style.card_radius;
    let radius = radius + &format!(
        ".sidebar, .bottom-panel, .files-header, .pane {{ border-radius: {inner}px; }}\n\
paned.split > separator {{ min-width: 3px; min-height: 3px; }}\n"
    );
    let density = if style.compact { COMPACT } else { "" };
    defs + RULES + &swatches + &radius + density
}

const COMPACT: &str = r#"
/* ---- compact density ---- */
button.nav-item, menubutton.nav-item > button { padding: 5px 10px; }
.pane-header { padding: 6px 10px; }
.pane-toolbar { padding: 2px 6px 4px 6px; }
.pref-row { padding: 8px 14px; min-height: 40px; }
.transfer-list > row > box { margin-top: 5px; margin-bottom: 5px; }
"#;

const RULES: &str = r#"
/* ---- base ---- */
window.shift, window.shift.background, .shift-dialog, .shift-dialog.background {
    background-color: @shift_bg;
    color: @shift_text;
}
window.shift headerbar, .shift-dialog headerbar {
    background-color: @shift_bg;
    background-image: none;
    box-shadow: none;
    border-bottom: none;
    min-height: 42px;
    color: @shift_text;
}
.dim, .dim-label { color: @shift_sub; opacity: 1; }
.caption { font-size: 0.88em; }
.heading { font-weight: 700; }
.title-1 { font-size: 1.6em; font-weight: 700; }
.page-title { font-size: 1.45em; font-weight: 700; }
.section-title { font-size: 0.82em; font-weight: 700; color: @shift_sub; letter-spacing: 0.04em; }
.mono { font-family: monospace; }

/* ---- sidebar (Termius / quick-send nav) ---- */
.sidebar {
    background-color: @shift_sidebar;
    border: 1px solid @shift_border;
    border-radius: 16px;
    padding: 14px 10px;
    box-shadow: 0 6px 22px alpha(black, 0.10);
}
.brand { font-size: 1.15em; font-weight: 700; }
button.nav-item {
    background: none;
    border: none;
    box-shadow: none;
    border-radius: 10px;
    padding: 8px 10px;
    color: @shift_sub;
    font-weight: 500;
    transition: background-color 180ms cubic-bezier(0.2, 0.8, 0.2, 1), color 180ms ease, box-shadow 180ms ease;
}
button.nav-item:hover { background-color: @shift_faint; color: @shift_text; }
button.nav-item:checked { background-color: alpha(@shift_accent, 0.16); color: @shift_text; font-weight: 600; }
button.nav-item:checked image { color: @shift_accent; }
button.nav-item:disabled { opacity: 0.4; }
menubutton.nav-item > button {
    background: none;
    border: none;
    box-shadow: none;
    border-radius: 10px;
    padding: 8px 10px;
    color: @shift_sub;
}
menubutton.nav-item > button:hover, menubutton.nav-item > button:checked { background-color: @shift_faint; color: @shift_text; }

/* ---- cards (Kota) ---- */
.card {
    background-color: @shift_card;
    border: 1px solid @shift_border;
    border-radius: 16px;
}
.card.padded { padding: 16px; }
.stat-value { font-size: 1.35em; font-weight: 700; }

flowbox.host-grid > flowboxchild { padding: 0; background: none; border-radius: 16px; outline: none; }
flowbox.host-grid > flowboxchild:focus-visible > .host-card { box-shadow: 0 0 0 1px alpha(@shift_accent, 0.45); }
.host-card {
    padding: 14px;
    transition: background-color 200ms ease, box-shadow 240ms cubic-bezier(0.2, 0.8, 0.2, 1), transform 240ms cubic-bezier(0.2, 0.8, 0.2, 1);
    animation: shift-rise 360ms cubic-bezier(0.2, 0.8, 0.2, 1);
}
.host-card:hover { background-color: @shift_card_hover; transform: translateY(-2px); box-shadow: 0 10px 26px alpha(black, 0.16); }
.host-tile {
    background-color: alpha(@shift_accent, 0.15);
    color: @shift_accent;
    border-radius: 12px;
    min-width: 40px;
    min-height: 40px;
}
.host-tile image { -gtk-icon-size: 18px; }
.host-tile.ftp { background-color: alpha(@shift_warning, 0.15); color: @shift_warning; }
.host-tile.ftps { background-color: alpha(@shift_success, 0.15); color: @shift_success; }

.chip {
    background-color: @shift_chip;
    color: @shift_sub;
    border-radius: 999px;
    padding: 2px 10px;
    font-size: 0.82em;
    font-weight: 600;
}
.status-dot { min-width: 8px; min-height: 8px; border-radius: 999px; background-color: @shift_sub; }
.status-dot.online { background-color: @shift_success; box-shadow: 0 0 0 2px alpha(@shift_success, 0.18); }
.text-success { color: @shift_success; }
.text-danger { color: @shift_danger; }

/* ---- inputs (quick-send) ---- */
window.shift entry, window.shift passwordentry, window.shift searchentry, window.shift spinbutton,
window.shift dropdown > button, .shift-dialog entry, .shift-dialog passwordentry, .shift-dialog dropdown > button {
    background-color: @shift_input;
    background-image: none;
    border: 1px solid @shift_border;
    border-radius: 10px;
    box-shadow: none;
    min-height: 34px;
    color: @shift_text;
    outline: 0 solid transparent;
    transition: border-color 160ms ease, box-shadow 200ms ease, background-color 160ms ease;
}
window.shift entry:focus-within, window.shift passwordentry:focus-within, window.shift searchentry:focus-within,
.shift-dialog entry:focus-within, .shift-dialog passwordentry:focus-within {
    border-color: alpha(@shift_accent, 0.55);
    outline: none;
    box-shadow: 0 0 0 2px alpha(@shift_accent, 0.14);
}
entry.error, passwordentry.error { border-color: @shift_danger; }
.omnibox { min-height: 42px; border-radius: 12px; font-size: 1.02em; }

/* ---- buttons ---- */
window.shift button, .shift-dialog button { border-radius: 10px; }
window.shift button.flat:hover, .shift-dialog button.flat:hover { background-color: @shift_faint; }
button.suggested-action, button.accent {
    background-color: @shift_accent;
    background-image: none;
    color: white;
    border: none;
    box-shadow: none;
    font-weight: 600;
    padding: 6px 16px;
}
button.suggested-action:hover, button.accent:hover { background-color: shade(@shift_accent, 1.08); }
button.suggested-action:active, button.accent:active { background-color: shade(@shift_accent, 0.9); }
button.soft {
    background-color: @shift_chip;
    background-image: none;
    border: none;
    box-shadow: none;
    color: @shift_text;
    font-weight: 600;
    padding: 6px 14px;
}
button.soft:hover { background-color: @shift_faint; }
button.danger {
    background-color: alpha(@shift_danger, 0.12);
    background-image: none;
    color: @shift_danger;
    border: none;
    box-shadow: none;
    font-weight: 600;
    padding: 6px 14px;
}
button.danger:hover { background-color: alpha(@shift_danger, 0.2); }
check:checked, radio:checked { background-color: @shift_accent; background-image: none; border-color: @shift_accent; color: white; }
switch:checked { background-color: @shift_accent; }

/* ---- side editor panel (Termius "Edit host") ---- */
.editor-panel {
    background-color: @shift_sidebar;
    border: 1px solid @shift_border;
    border-radius: 18px;
    box-shadow: 0 18px 48px alpha(black, 0.28), 0 2px 8px alpha(black, 0.10);
}
.form-card { padding: 4px 14px; }
.form-row { padding: 8px 0; border-bottom: 1px solid alpha(@shift_border, 0.7); }
.form-row:last-child { border-bottom: none; }
expander title { color: @shift_sub; font-weight: 700; font-size: 0.85em; }

/* ---- files (Termius SFTP) ---- */
.breadcrumb {
    background-color: @shift_card;
    border: 1px solid @shift_border;
    border-radius: 10px;
    padding: 0 4px;
}
.breadcrumb button { padding: 2px 6px; min-height: 28px; }
treeview.data-table { background-color: @shift_card; color: @shift_text; }
treeview.data-table:hover { background-color: alpha(@shift_text, 0.03); }
treeview.data-table:selected { background-color: alpha(@shift_accent, 0.22); color: @shift_text; }
treeview.data-table header button {
    background: @shift_card;
    border-radius: 0;
    border: none;
    border-bottom: 1px solid @shift_border;
    box-shadow: none;
    color: @shift_sub;
    font-size: 0.82em;
    font-weight: 700;
    padding: 8px 10px;
}
.files-card { border-radius: 16px; }

/* ---- log ---- */
textview.log-view, textview.log-view text { background-color: @shift_card; color: @shift_text; }

/* ---- popovers / notifications ---- */
window.shift popover > contents, .shift-dialog popover > contents {
    background-color: @shift_card;
    border: 1px solid @shift_border;
    border-radius: 12px;
    color: @shift_text;
}
window.shift popover > arrow { background-color: @shift_card; border-color: @shift_border; }
.app-notification {
    background-color: @shift_card_hover;
    color: @shift_text;
    border: 1px solid @shift_border;
    border-radius: 12px;
    padding: 6px 8px 6px 14px;
    box-shadow: 0 6px 20px rgba(0,0,0,0.25);
}
notebook > header { background: none; border: none; }

/* ---- transfers ---- */
progressbar.transfer-progress trough {
    min-height: 4px;
    border-radius: 999px;
    background-color: @shift_faint;
    border: none;
}
progressbar.transfer-progress progress {
    min-height: 4px;
    border-radius: 999px;
    background-color: @shift_accent;
    border: none;
}

/* ---- window content / page chrome ---- */
.window-content { background-color: @shift_bg; }
.files-header .server-chip {
    background-color: @shift_card;
    border: 1px solid @shift_border;
    border-radius: 999px;
    padding: 4px 12px 4px 10px;
}

/* ---- dual pane ---- */
.pane { border-radius: 16px; }
.pane.drop-target { border-color: alpha(@shift_accent, 0.7); box-shadow: 0 0 0 1px alpha(@shift_accent, 0.25); background-color: alpha(@shift_accent, 0.04); }
.pane-header { padding: 10px 12px 8px 12px; }
.pane-toolbar { padding: 2px 8px 8px 8px; border-bottom: 1px solid @shift_border; }
.pane-toolbar button.flat { min-width: 30px; min-height: 30px; padding: 0; }
.pane-search { padding: 8px; border-bottom: 1px solid @shift_border; }
.pane-footer { padding: 6px 14px; border-top: 1px solid @shift_border; }
.host-tile.small { min-width: 32px; min-height: 32px; border-radius: 10px; }
.host-tile.small image { -gtk-icon-size: 16px; }
.host-tile.local { background-color: alpha(@shift_success, 0.15); color: @shift_success; }
scrolledwindow.breadcrumb { min-height: 32px; margin: 0 4px; }
.breadcrumb button.crumb { padding: 2px 6px; min-height: 26px; font-weight: 500; color: @shift_sub; }
.breadcrumb button.crumb.current { color: @shift_text; font-weight: 700; }
button.transfer-btn { padding: 4px 12px; }
paned.split > separator { min-width: 3px; background: none; background-image: none; box-shadow: none; border: none; }
.drag-chip {
    background-color: @shift_accent;
    color: white;
    border-radius: 999px;
    padding: 6px 12px;
    font-weight: 600;
}
button.menu-item { padding: 6px 10px; font-weight: 400; }
button.menu-item.destructive { color: @shift_danger; }

/* ---- bottom panel (log / transfers) ---- */
.bottom-panel {
    background-color: @shift_sidebar;
    border: 1px solid @shift_border;
    border-radius: 16px;
    box-shadow: 0 6px 22px alpha(black, 0.10);
}
.panel-handle { min-height: 6px; background: none; transition: background-color 200ms ease; }
.panel-handle:hover { background-color: alpha(@shift_accent, 0.30); }
.panel-bar { padding: 3px 8px; min-height: 32px; }
button.panel-tab {
    background: none;
    border: none;
    box-shadow: none;
    border-radius: 8px;
    padding: 3px 10px;
    color: @shift_sub;
    font-weight: 600;
    font-size: 0.92em;
}
button.panel-tab:hover { background-color: @shift_faint; color: @shift_text; }
button.panel-tab.selected { background-color: alpha(@shift_accent, 0.16); color: @shift_text; }
.panel-badge {
    background-color: @shift_accent;
    color: white;
    border-radius: 999px;
    padding: 0 6px;
    font-size: 0.78em;
    font-weight: 700;
}
.panel-body { border-top: 1px solid @shift_border; }
.panel-body textview.log-view, .panel-body textview.log-view text { background-color: @shift_sidebar; }
.transfer-list { background: none; }
.transfer-list > row { border-bottom: 1px solid alpha(@shift_border, 0.6); }
button.small-btn { padding: 2px 10px; font-size: 0.9em; }

/* ---- settings ---- */
.pref-group { padding: 0; }
.pref-row { padding: 12px 16px; min-height: 48px; border-bottom: 1px solid alpha(@shift_border, 0.7); }
.pref-row:last-child { border-bottom: none; }
.pref-title { font-weight: 600; }

/* ---- motion ---- */
@keyframes shift-pop {
    from { opacity: 0; transform: scale(0.96) translateY(-4px); }
    to { opacity: 1; transform: none; }
}
@keyframes shift-rise {
    from { opacity: 0; transform: translateY(8px); }
    to { opacity: 1; transform: none; }
}
@keyframes shift-fade { from { opacity: 0; } to { opacity: 1; } }
window.shift popover > contents, .shift-dialog popover > contents {
    animation: shift-pop 170ms cubic-bezier(0.2, 0.8, 0.2, 1);
    box-shadow: 0 14px 36px alpha(black, 0.28), 0 2px 6px alpha(black, 0.10);
    padding: 6px;
}
.settings-dialog .dialog-body { animation: shift-rise 260ms cubic-bezier(0.2, 0.8, 0.2, 1); }
.pref-group, .pane, .files-header { animation: shift-rise 320ms cubic-bezier(0.2, 0.8, 0.2, 1); }
.app-notification { animation: shift-pop 220ms cubic-bezier(0.2, 0.8, 0.2, 1); }
.transfer-list > row { animation: shift-rise 260ms cubic-bezier(0.2, 0.8, 0.2, 1); }
window.shift button, .shift-dialog button {
    transition: background-color 160ms ease, color 160ms ease, box-shadow 200ms ease, transform 120ms ease;
}
window.shift button:active, .shift-dialog button:active { transform: scale(0.97); }
button.nav-item:active, button.swatch:active { transform: scale(0.98); }

/* ---- focus: soft ring, never a hard frame ---- */
window.shift *:focus-visible, .shift-dialog *:focus-visible { outline: none; }
window.shift button:focus-visible, .shift-dialog button:focus-visible,
window.shift switch:focus-visible, .shift-dialog switch:focus-visible {
    box-shadow: 0 0 0 1px alpha(@shift_accent, 0.55);
}
treeview.data-table:focus-visible { box-shadow: none; }
treeview.data-table:selected:focus, treeview.data-table:selected { background-color: alpha(@shift_accent, 0.20); }

/* ---- drop-downs ---- */
window.shift dropdown > button, .shift-dialog dropdown > button {
    padding: 0 10px 0 12px;
    font-weight: 500;
}
window.shift dropdown > button:hover, .shift-dialog dropdown > button:hover {
    background-color: @shift_card_hover;
    border-color: alpha(@shift_text, 0.18);
}
dropdown > button arrow { color: @shift_sub; -gtk-icon-size: 12px; }
dropdown popover > contents { min-width: 160px; }
dropdown popover listview { background: none; }
dropdown popover listview > row {
    border-radius: 8px;
    padding: 7px 10px;
    margin: 1px 0;
    transition: background-color 140ms ease;
}
dropdown popover listview > row:hover { background-color: @shift_faint; }
dropdown popover listview > row:selected { background-color: alpha(@shift_accent, 0.14); color: @shift_text; }
dropdown popover listview > row image { color: @shift_accent; }

/* ---- segmented control ---- */
.segmented {
    background-color: @shift_chip;
    border-radius: 10px;
    padding: 3px;
}
.segmented > button {
    background: none;
    background-image: none;
    border: none;
    box-shadow: none;
    border-radius: 8px;
    padding: 4px 12px;
    min-height: 26px;
    color: @shift_sub;
    font-weight: 600;
    font-size: 0.92em;
}
.segmented > button:hover { color: @shift_text; background-color: alpha(@shift_text, 0.05); }
.segmented > button:checked {
    background-color: @shift_card;
    color: @shift_text;
    box-shadow: 0 1px 3px alpha(black, 0.18), 0 0 0 1px alpha(@shift_border, 0.8);
}
.segmented.tabs > button { padding: 4px 16px; }

/* ---- switches & checks ---- */
/* From Uiverse.io by vinodjangid07 - https://uiverse.io/vinodjangid07/moody-rabbit-65
   MIT License, Copyright (c) vinodjangid07 (Vinod Jangid)
   Adapted to GtkSwitch: `.toggleSwitch` is the `switch` node (50x30 track),
   `::after` is `switch > slider` (10px knob with a 5px white ring, filled
   when checked). GTK moves the knob itself; colours and timing are kept. */
window.shift switch, .shift-dialog switch {
    min-width: 40px;
    min-height: 20px;
    padding: 5px;
    border-radius: 20px;
    border: none;
    outline: none;
    background-color: rgb(82, 82, 82);
    background-image: none;
    box-shadow: none;
    transition: background-color 200ms;
}
window.shift switch:checked, .shift-dialog switch:checked { background-color: rgb(148, 118, 255); }
window.shift switch > slider, .shift-dialog switch > slider {
    min-width: 10px;
    min-height: 10px;
    margin: 0;
    border-radius: 50%;
    border: 5px solid white;
    background-color: transparent;
    background-image: none;
    box-shadow: 5px 2px 7px rgba(8, 8, 8, 0.26);
    transition: background-color 200ms;
}
window.shift switch:checked > slider, .shift-dialog switch:checked > slider { background-color: white; }
window.shift switch image, .shift-dialog switch image { color: transparent; opacity: 0; }
window.shift switch:focus-visible, .shift-dialog switch:focus-visible { box-shadow: 0 0 0 1px alpha(rgb(148, 118, 255), 0.6); }
window.shift check, .shift-dialog check {
    border-radius: 6px;
    border: 1.5px solid alpha(@shift_text, 0.30);
    background-color: transparent;
    background-image: none;
    box-shadow: none;
    transition: background-color 160ms ease, border-color 160ms ease;
}
window.shift check:checked, .shift-dialog check:checked { border-color: @shift_accent; background-color: @shift_accent; color: white; }

/* ---- disclosure ---- */
button.disclosure { background: none; border: none; box-shadow: none; padding: 6px 2px; }
button.disclosure:hover { background: none; }
button.disclosure:hover .section-title { color: @shift_text; }
button.disclosure image.chevron { -gtk-icon-size: 12px; color: @shift_sub; transition: transform 220ms cubic-bezier(0.2, 0.8, 0.2, 1); }
button.disclosure:checked image.chevron { transform: rotate(90deg); }

/* ---- accent swatches ---- */
button.swatch, button.swatch:hover, button.swatch:checked {
    min-width: 26px;
    min-height: 26px;
    padding: 0;
    border-radius: 8px;
    border: none;
    background-image: none;
    box-shadow: inset 0 0 0 1px alpha(black, 0.10);
    transition: transform 220ms cubic-bezier(0.2, 0.8, 0.2, 1), box-shadow 220ms ease;
}
button.swatch:hover { transform: translateY(-1px); }
button.swatch.swatch-system { background-color: @shift_chip; color: @shift_sub; }
button.swatch image.swatch-system-icon { -gtk-icon-size: 14px; }
button.swatch image.swatch-check {
    color: white;
    -gtk-icon-size: 14px;
    opacity: 0;
    transform: scale(0.4);
    transition: opacity 180ms ease, transform 240ms cubic-bezier(0.3, 1.4, 0.5, 1);
}
button.swatch:checked image.swatch-check { opacity: 1; transform: none; }
.swatch-cell.selected button.swatch { transform: translateY(-2px); box-shadow: 0 4px 12px alpha(black, 0.22); }
.swatch-line {
    min-height: 3px;
    margin: 0 6px;
    border-radius: 2px;
    opacity: 0;
    transform: scaleX(0.2);
    transition: transform 280ms cubic-bezier(0.2, 0.8, 0.2, 1), opacity 200ms ease;
}
.swatch-line.swatch-line-system { background-color: @shift_accent; }
.swatch-cell.selected .swatch-line { opacity: 1; transform: none; }
.swatch-name { font-weight: 600; }

/* ---- message dialogs (error / confirm) ---- */
window.message-dialog, window.message-dialog.background { background: none; box-shadow: none; }
.message-body {
    background-color: @shift_card;
    border: 1px solid @shift_border;
    border-radius: 18px;
    padding: 20px 20px 16px 20px;
    margin: 18px;
    box-shadow: 0 18px 48px alpha(black, 0.35);
}
.message-icon { min-width: 40px; min-height: 40px; border-radius: 12px; }
.message-icon image { -gtk-icon-size: 20px; }
.message-icon.error { background-color: alpha(@shift_warning, 0.15); color: @shift_warning; }
.message-icon.danger { background-color: alpha(@shift_danger, 0.14); color: @shift_danger; }
.message-title { font-weight: 700; font-size: 1.08em; }
.message-text { color: @shift_sub; }
button.danger-solid {
    background-color: @shift_danger;
    background-image: none;
    color: white;
    border: none;
    box-shadow: none;
    font-weight: 600;
    padding: 6px 16px;
}
button.danger-solid:hover { background-color: shade(@shift_danger, 1.08); }

/* ---- selection mode / drop hint ---- */
.selection-bar {
    padding: 6px 8px 6px 14px;
    background-color: alpha(@shift_accent, 0.10);
    border-bottom: 1px solid @shift_border;
}
.drop-hint {
    background-color: @shift_accent;
    color: white;
    border-radius: 999px;
    padding: 6px 14px;
    font-weight: 600;
    box-shadow: 0 6px 18px alpha(black, 0.25);
}
columnview.file-table > listview > row.drop-into {
    background-color: alpha(@shift_accent, 0.22);
    box-shadow: inset 0 0 0 1px alpha(@shift_accent, 0.6);
}
columnview.file-table.select-mode > listview > row:hover { background-color: alpha(@shift_accent, 0.08); }

/* ---- sidebar toggle ---- */
button.sidebar-toggle:checked { background-color: alpha(@shift_accent, 0.14); color: @shift_accent; }

/* ---- spin buttons / about ---- */
window.shift spinbutton, .shift-dialog spinbutton {
    background-color: @shift_input;
    border: 1px solid @shift_border;
    border-radius: 10px;
    box-shadow: none;
}
.shift-dialog spinbutton > button { border: none; background: none; box-shadow: none; border-radius: 8px; min-width: 26px; }
.shift-dialog spinbutton > button:hover { background-color: @shift_faint; }
image.about-check { color: @shift_success; }
image.about-logo { -gtk-icon-shadow: 0 8px 24px alpha(black, 0.25); }
.segmented.tabs > button { padding: 4px 13px; }

/* ---- settings dialog ---- */
.settings-dialog headerbar { min-height: 46px; }
.kbd { font-size: 0.78em; opacity: 0.7; }

/* ---- page header (floating bar) ---- */
.files-header {
    background-color: @shift_sidebar;
    border: 1px solid @shift_border;
    border-radius: 16px;
    padding: 8px 8px 8px 16px;
    box-shadow: 0 6px 22px alpha(black, 0.10);
}
.files-header .page-title { font-size: 1.2em; }

/* ---- menus (context + more) ---- */
popover.shift-menu > contents { padding: 6px; border-radius: 14px; min-width: 236px; }
.shift-menu button.menu-item {
    background: none;
    border: none;
    box-shadow: none;
    border-radius: 9px;
    padding: 7px 10px;
    min-height: 22px;
    font-weight: 500;
    color: @shift_text;
}
.shift-menu button.menu-item:hover { background-color: alpha(@shift_accent, 0.12); }
popover.shift-menu button.menu-item:focus-visible, popover.shift-menu button.menu-item:focus { box-shadow: none; outline: 0 solid transparent; background-color: alpha(@shift_accent, 0.10); }
.shift-menu button.menu-item:hover .menu-icon { color: @shift_accent; }
.shift-menu .menu-icon { color: @shift_sub; -gtk-icon-size: 16px; transition: color 140ms ease; }
.shift-menu .menu-accel {
    font-size: 0.78em;
    font-weight: 600;
    color: @shift_sub;
    background-color: @shift_chip;
    border-radius: 6px;
    padding: 1px 6px;
}
.shift-menu button.menu-item.destructive, .shift-menu button.menu-item.destructive .menu-icon { color: @shift_danger; }
.shift-menu button.menu-item.destructive:hover { background-color: alpha(@shift_danger, 0.12); }
.shift-menu .menu-header { padding: 6px 8px 8px 6px; }
.shift-menu .menu-header-icon {
    min-width: 32px;
    min-height: 32px;
    border-radius: 9px;
    background-color: alpha(@shift_accent, 0.14);
    color: @shift_accent;
}
.shift-menu .menu-switch { padding: 6px 6px 6px 10px; border-radius: 9px; }
.shift-menu button.menu-item:not(:hover):not(:focus-visible), .shift-menu .menu-switch:not(:hover) { background-color: transparent; background-image: none; }
.shift-menu .menu-switch:hover { background-color: alpha(@shift_text, 0.04); }
.shift-menu separator.menu-sep { margin: 5px 8px; min-height: 1px; background-color: @shift_border; }

/* ---- file table (GtkColumnView) ---- */
columnview.file-table { background: none; color: @shift_text; }
columnview.file-table > header { padding: 0 8px; border-bottom: 1px solid @shift_border; }
columnview.file-table > header > button {
    background: none;
    border: none;
    box-shadow: none;
    border-radius: 0;
    padding: 9px 8px;
    color: @shift_sub;
    font-size: 0.8em;
    font-weight: 700;
    letter-spacing: 0.03em;
}
columnview.file-table > header > button:hover { color: @shift_text; }
columnview.file-table > listview { background: none; padding: 6px 8px; }
columnview.file-table > listview > row {
    border-radius: 10px;
    margin: 1px 0;
    padding: 0;
    background-color: transparent;
    transition: background-color 140ms ease, box-shadow 160ms ease;
    animation: shift-fade 180ms ease-out;
}
columnview.file-table > listview > row:hover { background-color: alpha(@shift_text, 0.045); }
columnview.file-table > listview > row:selected {
    background-color: alpha(@shift_accent, 0.16);
    color: @shift_text;
}
columnview.file-table > listview > row:selected:hover { background-color: alpha(@shift_accent, 0.22); }
columnview.file-table > listview > row:focus-visible { box-shadow: inset 0 0 0 1px alpha(@shift_accent, 0.35); outline: none; }
columnview.file-table > listview > row > cell { padding: 7px 8px; }
columnview.file-table.compact > listview > row > cell { padding: 3px 8px; }
columnview.file-table > listview > rubberband {
    background-color: alpha(@shift_accent, 0.14);
    border: 1px solid alpha(@shift_accent, 0.55);
    border-radius: 6px;
}
columnview.file-table .numeric { font-feature-settings: "tnum"; font-size: 0.92em; }
columnview.file-table .mono { font-family: monospace; font-size: 0.88em; }
columnview.file-table image.file-icon { color: @shift_sub; }
columnview.file-table image.file-icon.folder { color: @shift_accent; }
/* click-to-select circle: faint until hover, filled when selected */
columnview.file-table check.row-check, columnview.file-table checkbutton.row-check check {
    min-width: 14px;
    min-height: 14px;
    border-radius: 999px;
    border: 1.5px solid alpha(@shift_text, 0.25);
    background-color: transparent;
    background-image: none;
    box-shadow: none;
    opacity: 0.55;
    transition: opacity 160ms ease, background-color 160ms ease, border-color 160ms ease;
}
columnview.file-table checkbutton.row-check { padding: 0; min-height: 0; }
columnview.file-table > listview > row:hover checkbutton.row-check check { opacity: 1; border-color: alpha(@shift_accent, 0.7); }
columnview.file-table checkbutton.row-check check:checked {
    opacity: 1;
    background-color: @shift_accent;
    border-color: @shift_accent;
    color: white;
    -gtk-icon-size: 10px;
}
"#;

/// Reads the desktop's dark preference and re-renders the stylesheet.
pub struct Theme {
    provider: gtk4::CssProvider,
    settings: gtk4::Settings,
    mode: RefCell<String>,
    accent: Cell<Option<Rgb>>,
    style: RefCell<Style>,
    system_theme: RefCell<String>,
    system_prefer_dark: bool,
}

/// Appearance choice is kept in ~/.config/shift/appearance (system|light|dark).
fn mode_path() -> Option<std::path::PathBuf> {
    dirs::config_dir().map(|d| d.join("shift").join("appearance"))
}

fn load_mode() -> String {
    mode_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|s| s.trim().to_string())
        .filter(|m| matches!(m.as_str(), "system" | "light" | "dark"))
        .unwrap_or_else(|| "system".into())
}

/// Light/dark choice as saved on disk (system|light|dark).
pub fn current_mode() -> String {
    load_mode()
}

fn save_mode(mode: &str) {
    if let Some(p) = mode_path() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, mode);
    }
}

fn enum_nick(obj: &impl IsA<glib::Object>, prop: &str) -> Option<String> {
    obj.find_property(prop)?;
    let value = obj.property_value(prop);
    glib::EnumValue::from_value(&value).map(|(_, v)| v.nick().to_string())
}

impl Theme {
    pub fn install(display: &gtk4::gdk::Display) -> Rc<Theme> {
        let settings = gtk4::Settings::for_display(display);
        let system_theme = std::env::var("SHIFT_HOST_GTK_THEME")
            .ok()
            .or_else(|| settings.gtk_theme_name().map(|s| s.to_string()))
            .unwrap_or_default();
        let theme = Rc::new(Theme {
            provider: gtk4::CssProvider::new(),
            settings: settings.clone(),
            mode: RefCell::new(load_mode()),
            accent: Cell::new(None),
            style: RefCell::new(Style::default()),
            system_theme: RefCell::new(system_theme),
            system_prefer_dark: settings.is_gtk_application_prefer_dark_theme(),
        });
        if std::env::var_os("SHIFT_DEBUG").is_some() {
            theme.provider.connect_parsing_error(|_, section, err| {
                eprintln!("CSS {}: {}", section.to_str(), err);
            });
        }
        // Above the GTK theme and settings, below ~/.config/gtk-4.0/gtk.css.
        gtk4::style_context_add_provider_for_display(display, &theme.provider, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION);

        let t = Rc::clone(&theme);
        settings.connect_notify_local(Some("gtk-interface-color-scheme"), move |_, _| t.reload());
        let t = Rc::clone(&theme);
        settings.connect_gtk_theme_name_notify(move |s| {
            // The desktop changed its theme (e.g. KDE Breeze -> Breeze-Dark):
            // remember it for dark detection, keep our base theme.
            let name = s.gtk_theme_name().map(|n| n.to_string()).unwrap_or_default();
            if name != "Adwaita" {
                *t.system_theme.borrow_mut() = name;
                t.reload();
            }
        });

        let t = Rc::clone(&theme);
        crate::ui::accent::watch(move |rgb| {
            t.accent.set(rgb);
            t.reload();
        });

        theme.reload();
        theme
    }

    fn system_dark(&self) -> bool {
        match enum_nick(&self.settings, "gtk-interface-color-scheme").as_deref() {
            Some("dark") => true,
            Some("light") => false,
            _ => self.system_prefer_dark || self.system_theme.borrow().to_lowercase().contains("dark"),
        }
    }

    pub fn is_dark(&self) -> bool {
        match self.mode.borrow().as_str() {
            "dark" => true,
            "light" => false,
            _ => self.system_dark(),
        }
    }

    pub fn set_mode(&self, mode: &str) {
        *self.mode.borrow_mut() = mode.to_string();
        save_mode(mode);
        self.reload();
    }

    pub fn set_style(&self, style: Style) {
        if *self.style.borrow() != style {
            *self.style.borrow_mut() = style;
            self.reload();
        }
    }

    fn reload(&self) {
        let dark = self.is_dark();
        // GTK's built-in theme is the neutral base we style on top of, so the
        // design is identical on GNOME, KDE, XFCE...; native dialogs (file
        // chooser) still use the matching light/dark variant.
        if self.settings.gtk_theme_name().as_deref() != Some("Adwaita") {
            self.settings.set_gtk_theme_name(Some("Adwaita"));
        }
        self.settings.set_gtk_application_prefer_dark_theme(dark);
        self.provider.load_from_string(&css(dark, self.accent.get(), &self.style.borrow()));
    }
}
