//! "Ayarlar" page. Every control writes ~/.config/shift/settings.json
//! immediately and calls `apply` so the change is visible at once (except
//! the title-bar style, which needs a restart).

use std::rc::Rc;
use gtk4::prelude::*;

use crate::settings;
use crate::ui::{icons, theme};

pub struct SettingsPage {
    pub container: gtk4::ScrolledWindow,
    theme_dd: gtk4::DropDown,
}

const THEME_MODES: [(&str, &str); 3] = [("system", "Sistemi izle"), ("light", "Açık"), ("dark", "Koyu")];
const RADII: [(u32, &str); 5] = [(0, "Köşeli"), (12, "12 px"), (15, "15 px · GNOME"), (18, "18 px"), (20, "20 px")];
const DENSITIES: [(&str, &str); 2] = [("comfortable", "Rahat"), ("compact", "Sıkı")];
const TITLEBARS: [(&str, &str); 3] = [("auto", "Masaüstüne göre"), ("app", "Uygulama çizsin"), ("desktop", "Masaüstü çizsin")];

struct Group {
    root: gtk4::Box,
    list: gtk4::Box,
}

fn group(title: &str) -> Group {
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 8);
    root.append(&gtk4::Label::builder().label(title).xalign(0.0).css_classes(["section-title"]).build());
    let list = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).css_classes(["card", "pref-group"]).build();
    root.append(&list);
    Group { root, list }
}

fn row(g: &Group, title: &str, subtitle: Option<&str>, control: &impl IsA<gtk4::Widget>) {
    let r = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(16).css_classes(["pref-row"]).build();
    let text = gtk4::Box::new(gtk4::Orientation::Vertical, 2);
    text.set_hexpand(true);
    text.set_valign(gtk4::Align::Center);
    let t = gtk4::Label::builder().label(title).xalign(0.0).wrap(true).css_classes(["pref-title"]).build();
    text.append(&t);
    if let Some(s) = subtitle {
        text.append(&gtk4::Label::builder().label(s).xalign(0.0).wrap(true).css_classes(["caption", "dim"]).build());
    }
    r.append(&text);
    control.set_valign(gtk4::Align::Center);
    r.append(control);
    g.list.append(&r);
}

fn switch(active: bool) -> gtk4::Switch {
    gtk4::Switch::builder().active(active).valign(gtk4::Align::Center).build()
}

fn choice(labels: &[&str], selected: usize) -> gtk4::DropDown {
    let dd = gtk4::DropDown::from_strings(labels);
    dd.set_selected(selected as u32);
    dd.set_width_request(190);
    dd
}

impl SettingsPage {
    pub fn new(apply: Rc<dyn Fn()>) -> Self {
        let s = settings::get();
        let page = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .spacing(24)
            .margin_top(24).margin_bottom(32).margin_start(28).margin_end(28)
            .build();
        let clamp = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).halign(gtk4::Align::Center).build();
        clamp.set_width_request(560);
        page.append(&gtk4::Label::builder().label("Ayarlar").xalign(0.0).css_classes(["page-title"]).build());

        // ------------------------------------------------------ appearance
        let g = group("GÖRÜNÜM");
        let initial_mode = theme::current_mode();
        let theme_dd = choice(&THEME_MODES.map(|m| m.1), THEME_MODES.iter().position(|m| m.0 == initial_mode).unwrap_or(0));
        theme_dd.connect_selected_notify(|dd| {
            let mode = THEME_MODES[dd.selected() as usize].0;
            let _ = dd.activate_action("app.color-scheme", Some(&mode.to_variant()));
        });
        row(&g, "Tema", Some("Açık/koyu görünüm. \"Sistemi izle\" masaüstü ayarını takip eder."), &theme_dd);

        // Accent swatches
        let swatches = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let mut first: Option<gtk4::ToggleButton> = None;
        let mut all = vec![("system", "Masaüstü vurgu rengi")];
        all.extend(theme::ACCENTS.iter().map(|(id, _, label)| (*id, *label)));
        for (id, label) in all {
            let b = gtk4::ToggleButton::builder()
                .css_classes(["swatch", &format!("swatch-{}", id)])
                .tooltip_text(label)
                .valign(gtk4::Align::Center)
                .build();
            if id == "system" {
                b.set_icon_name(icons::pick(icons::COMPUTER));
            }
            if let Some(f) = &first {
                b.set_group(Some(f));
            } else {
                first = Some(b.clone());
            }
            b.set_active(s.accent == id);
            let apply = Rc::clone(&apply);
            let id = id.to_string();
            b.connect_toggled(move |b| {
                if b.is_active() {
                    settings::update(|s| s.accent = id.clone());
                    apply();
                }
            });
            swatches.append(&b);
        }
        row(&g, "Vurgu rengi", Some("İlk seçenek masaüstünün vurgu rengini kullanır (GNOME 47+, KDE Plasma 6)."), &swatches);

        let radius_dd = choice(&RADII.map(|r| r.1), RADII.iter().position(|r| r.0 == s.window_radius).unwrap_or(3));
        let ap = Rc::clone(&apply);
        radius_dd.connect_selected_notify(move |dd| {
            let r = RADII[dd.selected() as usize].0;
            settings::update(|s| s.window_radius = r);
            ap();
        });
        row(&g, "Pencere köşeleri", Some("Başlık çubuğunu uygulama çizdiğinde geçerlidir. KDE, XFCE gibi masaüstlerinde köşeleri pencere yöneticisi belirler."), &radius_dd);

        let density_dd = choice(&DENSITIES.map(|d| d.1), DENSITIES.iter().position(|d| d.0 == s.density).unwrap_or(0));
        let ap = Rc::clone(&apply);
        density_dd.connect_selected_notify(move |dd| {
            let d = DENSITIES[dd.selected() as usize].0;
            settings::update(|s| s.density = d.into());
            ap();
        });
        row(&g, "Yoğunluk", Some("\"Sıkı\" dosya listelerinde daha çok satır gösterir."), &density_dd);

        let tb_dd = choice(&TITLEBARS.map(|t| t.1), TITLEBARS.iter().position(|t| t.0 == s.titlebar).unwrap_or(0));
        tb_dd.connect_selected_notify(move |dd| {
            let t = TITLEBARS[dd.selected() as usize].0;
            settings::update(|s| s.titlebar = t.into());
        });
        row(&g, "Başlık çubuğu", Some("Uygulama yeniden başlatılınca uygulanır."), &tb_dd);
        page.append(&g.root);

        // ----------------------------------------------------------- files
        let g = group("DOSYALAR");
        let dir_btn = gtk4::Button::builder().css_classes(["soft"]).build();
        let dir_lbl = gtk4::Label::builder()
            .label(settings::local_start_dir().to_string_lossy().as_ref())
            .ellipsize(gtk4::pango::EllipsizeMode::Start)
            .max_width_chars(22)
            .build();
        let dir_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
        dir_box.append(&gtk4::Image::from_icon_name(icons::pick(icons::FOLDER)));
        dir_box.append(&dir_lbl);
        dir_btn.set_child(Some(&dir_box));
        dir_btn.connect_clicked(move |btn| {
            let dialog = gtk4::FileDialog::builder().title("Yerel başlangıç klasörü").modal(true).build();
            dialog.set_initial_folder(Some(&gio::File::for_path(settings::local_start_dir())));
            let lbl = dir_lbl.clone();
            let win = btn.root().and_downcast::<gtk4::Window>();
            dialog.select_folder(win.as_ref(), gio::Cancellable::NONE, move |res| {
                if let Some(path) = res.ok().and_then(|f| f.path()) {
                    let p = path.to_string_lossy().to_string();
                    settings::update(|s| s.local_start_dir = p.clone());
                    lbl.set_label(&p);
                }
            });
        });
        row(&g, "Yerel başlangıç klasörü", Some("Yerel panel açılışta bu klasörü gösterir. Sunucu profilindeki yerel klasör bağlanınca önceliklidir."), &dir_btn);

        let sw = switch(s.local_show_hidden);
        let ap = Rc::clone(&apply);
        sw.connect_active_notify(move |w| {
            let v = w.is_active();
            settings::update(|s| s.local_show_hidden = v);
            ap();
        });
        row(&g, "Yerel gizli dosyaları göster", Some("Nokta ile başlayan dosya ve klasörler."), &sw);

        let sw = switch(s.confirm_delete);
        sw.connect_active_notify(|w| {
            let v = w.is_active();
            settings::update(|s| s.confirm_delete = v);
        });
        row(&g, "Silmeden önce sor", Some("Yerel dosyalar her durumda çöp kutusuna taşınır; sunucudaki silme geri alınamaz."), &sw);
        page.append(&g.root);

        // ------------------------------------------------------- transfers
        let g = group("AKTARIMLAR");
        let sw = switch(s.notify_transfers);
        sw.connect_active_notify(|w| {
            let v = w.is_active();
            settings::update(|s| s.notify_transfers = v);
        });
        row(&g, "Aktarım bitince bildir", Some("Pencerenin altında kısa bir bildirim gösterir."), &sw);

        let sw = switch(s.auto_clear_transfers);
        let ap = Rc::clone(&apply);
        sw.connect_active_notify(move |w| {
            let v = w.is_active();
            settings::update(|s| s.auto_clear_transfers = v);
            ap();
        });
        row(&g, "Tamamlananları listeden kaldır", Some("Biten aktarımlar birkaç saniye sonra Aktarımlar sekmesinden silinir."), &sw);
        page.append(&g.root);

        // ----------------------------------------------------------- panel
        let g = group("ALT PANEL");
        let sw = switch(s.panel_visible);
        sw.connect_active_notify(|w| {
            let v = w.is_active();
            let _ = w.activate_action("app.toggle-panel", Some(&v.to_variant()));
        });
        row(&g, "Günlük ve Aktarımlar paneli", Some("Ctrl+J ile de açılıp kapanır. Yüksekliği kenarından sürükleyerek ayarlanır."), &sw);
        page.append(&g.root);

        // ----------------------------------------------------------- about
        let g = group("HAKKINDA");
        let cfg_btn = gtk4::Button::builder().label("Klasörü aç").css_classes(["soft"]).build();
        cfg_btn.connect_clicked(|_| {
            if let Some(dir) = dirs::config_dir().map(|d| d.join("shift")) {
                let _ = std::fs::create_dir_all(&dir);
                let _ = gio::AppInfo::launch_default_for_uri(&gio::File::for_path(dir).uri(), gio::AppLaunchContext::NONE);
            }
        });
        row(&g, "Yapılandırma klasörü", Some("~/.config/shift: servers.json, settings.json, appearance"), &cfg_btn);
        let about_btn = gtk4::Button::builder().label("Hakkında").css_classes(["soft"]).build();
        about_btn.connect_clicked(|b| {
            let _ = b.activate_action("app.about", None);
        });
        row(&g, &format!("Shift {}", env!("CARGO_PKG_VERSION")), Some("FTP, FTPS ve SFTP istemcisi · Simgeler: Phosphor Icons (MIT)"), &about_btn);
        page.append(&g.root);

        clamp.append(&page);
        let container = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .child(&clamp)
            .build();
        Self { container, theme_dd }
    }

    /// Keeps the theme drop-down in sync when the mode changes elsewhere.
    pub fn sync_mode(&self, mode: &str) {
        if let Some(i) = THEME_MODES.iter().position(|m| m.0 == mode) {
            if self.theme_dd.selected() != i as u32 {
                self.theme_dd.set_selected(i as u32);
            }
        }
    }
}
