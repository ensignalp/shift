//! Settings dialog (modal). Every control writes ~/.config/shift/settings.json
//! immediately and calls `apply` so the change is visible at once (except
//! the title-bar style, which needs a restart).

use std::rc::Rc;
use gtk4::prelude::*;

use crate::settings;
use crate::ui::{icons, theme, widgets};

const THEME_MODES: [(&str, &str); 3] = [("system", "Sistem"), ("light", "Açık"), ("dark", "Koyu")];
const RADII: [(u32, &str); 5] = [(0, "Yok"), (12, "12"), (15, "15"), (18, "18"), (20, "20")];
const CARD_RADII: [(u32, &str); 5] = [(6, "6"), (10, "10"), (12, "12"), (15, "15"), (18, "18")];
const DENSITIES: [(&str, &str); 2] = [("comfortable", "Rahat"), ("compact", "Sıkı")];
const TITLEBARS: [(&str, &str); 3] = [("auto", "Otomatik"), ("app", "Uygulama"), ("desktop", "Masaüstü")];
const DATE_FORMATS: [(&str, &str); 3] = [("short", "29.11.26"), ("long", "29.11.2026"), ("iso", "2026-11-29")];
const OVERWRITE: [(&str, &str); 3] = [("overwrite", "Üzerine yaz"), ("skip", "Atla"), ("rename", "Yeniden adlandır")];
const TABS: [(&str, &str); 6] = [
    ("appearance", "Görünüm"),
    ("behaviour", "Davranış"),
    ("transfers", "Aktarımlar"),
    ("ftp", "FTP"),
    ("sftp", "SFTP"),
    ("about", "Hakkında"),
];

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
    text.append(&gtk4::Label::builder().label(title).xalign(0.0).wrap(true).css_classes(["pref-title"]).build());
    if let Some(s) = subtitle {
        text.append(&gtk4::Label::builder().label(s).xalign(0.0).wrap(true).css_classes(["caption", "dim"]).build());
    }
    r.append(&text);
    control.set_valign(gtk4::Align::Center);
    r.append(control);
    g.list.append(&r);
}

fn switch(active: bool, on: impl Fn(bool) + 'static) -> gtk4::Switch {
    let sw = gtk4::Switch::builder().active(active).valign(gtk4::Align::Center).build();
    sw.connect_active_notify(move |w| on(w.is_active()));
    sw
}

/// Number field with a unit label ("sn", "KB/s").
fn number(value: u32, min: f64, max: f64, step: f64, unit: &str, on: impl Fn(u32) + 'static) -> gtk4::Box {
    let spin = gtk4::SpinButton::with_range(min, max, step);
    spin.set_value(value as f64);
    spin.set_width_chars(5);
    spin.connect_value_changed(move |s| on(s.value() as u32));
    let b = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    b.append(&spin);
    b.append(&gtk4::Label::builder().label(unit).css_classes(["dim"]).build());
    b
}

fn text_field(value: &str, placeholder: &str, width: i32, on: impl Fn(String) + 'static) -> gtk4::Entry {
    let e = gtk4::Entry::builder().text(value).placeholder_text(placeholder).width_request(width).build();
    e.connect_changed(move |e| on(e.text().to_string()));
    e
}

fn page() -> gtk4::Box {
    gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(22)
        .margin_top(20).margin_bottom(24).margin_start(24).margin_end(24)
        .build()
}

fn scroll(child: &gtk4::Box) -> gtk4::ScrolledWindow {
    gtk4::ScrolledWindow::builder().hscrollbar_policy(gtk4::PolicyType::Never).vexpand(true).child(child).build()
}

fn seg<F: Fn(usize) + 'static>(labels: &[&str], selected: usize, on: F) -> gtk4::Box {
    widgets::segmented(labels, selected, on)
}

fn os_name() -> String {
    std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|s| s.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())))
        .unwrap_or_else(|| "Linux".into())
}

/// Text for bug reports (no server data).
fn diagnostics() -> String {
    format!(
        "Shift {}\nGTK {}.{}.{}\nSistem: {}\nMasaüstü: {}\nOturum: {}\nTema: {}",
        env!("CARGO_PKG_VERSION"),
        gtk4::major_version(),
        gtk4::minor_version(),
        gtk4::micro_version(),
        os_name(),
        std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "?".into()),
        std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "?".into()),
        theme::current_mode(),
    )
}

/// Opens the settings dialog over `parent`.
pub fn present(parent: &gtk4::ApplicationWindow, csd: bool, apply: Rc<dyn Fn()>) {
    let s = settings::get();
    let win = gtk4::Window::builder()
        .title("Ayarlar")
        .modal(true)
        .transient_for(parent)
        .destroy_with_parent(true)
        .default_width(740)
        .default_height(660)
        .css_classes(["shift-dialog", "settings-dialog"])
        .build();

    let stack = gtk4::Stack::builder()
        .transition_type(gtk4::StackTransitionType::SlideLeftRight)
        .transition_duration(240)
        .vexpand(true)
        .build();
    let st = stack.clone();
    let tabs = widgets::segmented(&TABS.map(|t| t.1), 0, move |i| st.set_visible_child_name(TABS[i].0));
    tabs.add_css_class("tabs");
    tabs.set_halign(gtk4::Align::Center);

    // ====================================================== Görünüm
    let p = page();
    let g = group("TEMA");
    let mode = theme::current_mode();
    let parent_c = parent.clone();
    row(&g, "Görünüm", Some("\"Sistem\" masaüstünün açık/koyu ayarını izler."),
        &seg(&THEME_MODES.map(|m| m.1), THEME_MODES.iter().position(|m| m.0 == mode).unwrap_or(0), move |i| {
            let _ = WidgetExt::activate_action(&parent_c, "app.color-scheme", Some(&THEME_MODES[i].0.to_variant()));
        }));

    // Rounded-square swatches; the chosen one lifts, shows a check and grows
    // an underline in its colour. The colour name is shown next to them.
    let swatches = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let accent_name = gtk4::Label::builder().css_classes(["caption", "dim", "swatch-name"]).width_chars(9).xalign(1.0).build();
    let mut first: Option<gtk4::ToggleButton> = None;
    let mut all = vec![("system", "Masaüstü")];
    all.extend(theme::ACCENTS.iter().map(|(id, _, label)| (*id, *label)));
    for (id, label) in all {
        let cell = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(5).css_classes(["swatch-cell"]).build();
        let b = gtk4::ToggleButton::builder().css_classes(["swatch", &format!("swatch-{}", id)]).tooltip_text(label).build();
        let img = gtk4::Image::from_icon_name(icons::pick(if id == "system" { icons::COMPUTER } else { icons::CHECK }));
        img.add_css_class(if id == "system" { "swatch-system-icon" } else { "swatch-check" });
        b.set_child(Some(&img));
        let line = gtk4::Box::builder().css_classes(["swatch-line", &format!("swatch-line-{}", id)]).build();
        cell.append(&b);
        cell.append(&line);
        if let Some(f) = &first {
            b.set_group(Some(f));
        } else {
            first = Some(b.clone());
        }
        if s.accent == id {
            cell.add_css_class("selected");
            accent_name.set_label(label);
        }
        b.set_active(s.accent == id);
        let apply = Rc::clone(&apply);
        let (id, label, name_lbl) = (id.to_string(), label.to_string(), accent_name.clone());
        b.connect_toggled(move |b| {
            let Some(cell) = b.parent() else { return };
            if b.is_active() {
                cell.add_css_class("selected");
                name_lbl.set_label(&label);
                settings::update(|s| s.accent = id.clone());
                apply();
            } else {
                cell.remove_css_class("selected");
            }
        });
        swatches.append(&cell);
    }
    let accent_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
    accent_box.append(&accent_name);
    accent_box.append(&swatches);
    row(&g, "Vurgu rengi", Some("İlki masaüstünün rengini kullanır (GNOME 47+, KDE Plasma 6)."), &accent_box);
    let ap = Rc::clone(&apply);
    row(&g, "Renkli dosya simgeleri", Some("Kapalıyken tüm dosya ve klasörler sade, tek renkli simgeyle gösterilir."), &switch(s.colored_icons, move |v| {
        settings::update(|s| s.colored_icons = v);
        ap();
    }));
    p.append(&g.root);

    let g = group("PENCERE VE KARTLAR");
    let ap = Rc::clone(&apply);
    row(&g, "Pencere köşesi (px)", Some("15 px GNOME uygulamalarıyla aynıdır. Yalnızca başlık çubuğunu Shift çizdiğinde geçerlidir."),
        &seg(&RADII.map(|r| r.1), RADII.iter().position(|r| r.0 == s.window_radius).unwrap_or(3), move |i| {
            settings::update(|s| s.window_radius = RADII[i].0);
            ap();
        }));
    let ap = Rc::clone(&apply);
    row(&g, "Kart köşesi (px)", Some("Kenar çubuğu, dosya panelleri ve alt panel. Pencere köşesinden 3 px küçük seçmek köşeleri iç içe hizalar."),
        &seg(&CARD_RADII.map(|r| r.1), CARD_RADII.iter().position(|r| r.0 == s.card_radius).unwrap_or(3), move |i| {
            settings::update(|s| s.card_radius = CARD_RADII[i].0);
            ap();
        }));
    let ap = Rc::clone(&apply);
    row(&g, "Yoğunluk", Some("\"Sıkı\" listelerde daha çok satır gösterir."),
        &seg(&DENSITIES.map(|d| d.1), DENSITIES.iter().position(|d| d.0 == s.density).unwrap_or(0), move |i| {
            settings::update(|s| s.density = DENSITIES[i].0.into());
            ap();
        }));
    row(&g, "Başlık çubuğu", Some("Kim çizsin? Yeniden başlatınca uygulanır."),
        &seg(&TITLEBARS.map(|t| t.1), TITLEBARS.iter().position(|t| t.0 == s.titlebar).unwrap_or(0), |i| {
            settings::update(|s| s.titlebar = TITLEBARS[i].0.into());
        }));
    p.append(&g.root);

    let g = group("YERLEŞİM");
    let parent_c = parent.clone();
    row(&g, "Kenar çubuğu", Some("Ctrl+B ile de gizlenip gösterilir."), &switch(s.sidebar_visible, move |v| {
        if settings::get().sidebar_visible != v {
            let _ = WidgetExt::activate_action(&parent_c, "app.toggle-sidebar", None);
        }
    }));
    let parent_c = parent.clone();
    row(&g, "Günlük ve Aktarımlar paneli", Some("Ctrl+J ile de açılıp kapanır; yüksekliği üst kenarından sürüklenir."), &switch(s.panel_visible, move |v| {
        if settings::get().panel_visible != v {
            let _ = WidgetExt::activate_action(&parent_c, "app.toggle-panel", None);
        }
    }));
    p.append(&g.root);
    stack.add_named(&scroll(&p), Some("appearance"));

    // ===================================================== Davranış
    let p = page();
    let g = group("DOSYA LİSTESİ");
    row(&g, "Klasörleri tek tıkla aç", Some("Kapalıyken klasörler çift tıkla açılır, tek tık seçer."), &switch(s.single_click_open, |v| {
        settings::update(|s| s.single_click_open = v);
    }));
    let ap = Rc::clone(&apply);
    row(&g, "Klasörler önce", Some("Listede klasörleri dosyaların üstünde toplar."), &switch(s.folders_first, move |v| {
        settings::update(|s| s.folders_first = v);
        ap();
    }));
    let ap = Rc::clone(&apply);
    row(&g, "Tarih biçimi", None,
        &seg(&DATE_FORMATS.map(|d| d.1), DATE_FORMATS.iter().position(|d| d.0 == s.date_format).unwrap_or(0), move |i| {
            settings::update(|s| s.date_format = DATE_FORMATS[i].0.into());
            ap();
        }));
    let ap = Rc::clone(&apply);
    row(&g, "Yerel gizli dosyaları göster", Some("Nokta ile başlayan dosya ve klasörler."), &switch(s.local_show_hidden, move |v| {
        settings::update(|s| s.local_show_hidden = v);
        ap();
    }));
    p.append(&g.root);

    let g = group("YEREL PANEL");
    let dir_btn = gtk4::Button::builder().css_classes(["soft"]).build();
    let dir_lbl = gtk4::Label::builder()
        .label(settings::local_start_dir().to_string_lossy().as_ref())
        .ellipsize(gtk4::pango::EllipsizeMode::Start)
        .max_width_chars(20)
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
    row(&g, "Başlangıç klasörü", Some("Sunucu profilindeki yerel klasör bağlanınca önceliklidir."), &dir_btn);
    p.append(&g.root);

    let g = group("GÜVENLİK VE AÇILIŞ");
    row(&g, "Silmeden önce sor", Some("Yerel dosyalar çöp kutusuna taşınır; sunucudaki silme geri alınamaz."), &switch(s.confirm_delete, |v| {
        settings::update(|s| s.confirm_delete = v);
    }));
    row(&g, "Açılışta son sunucuya bağlan", Some("En son bağlanılan kayıtlı sunucuya otomatik bağlanır."), &switch(s.reconnect_last, |v| {
        settings::update(|s| s.reconnect_last = v);
    }));
    p.append(&g.root);
    stack.add_named(&scroll(&p), Some("behaviour"));

    // =================================================== Aktarımlar
    let p = page();
    let g = group("AKTARIM");
    row(&g, "Hız sınırı", Some("Yükleme ve indirme için üst sınır. 0 = sınırsız."),
        &number(s.speed_limit_kbps, 0.0, 1_000_000.0, 64.0, "KB/s", |v| {
            settings::update(|s| s.speed_limit_kbps = v);
            settings::apply_engine_tuning();
        }));
    row(&g, "Yeni sunucularda çakışma", Some("Hedefte aynı adlı dosya varsa. Her sunucunun kendi ayarı düzenleyicide değiştirilebilir."),
        &seg(&OVERWRITE.map(|o| o.1), OVERWRITE.iter().position(|o| o.0 == s.default_overwrite).unwrap_or(0), |i| {
            settings::update(|s| s.default_overwrite = OVERWRITE[i].0.into());
        }));
    p.append(&g.root);
    let g = group("BİLDİRİMLER");
    row(&g, "Bitince bildir", Some("Pencerenin altında kısa bir bildirim gösterir."), &switch(s.notify_transfers, |v| {
        settings::update(|s| s.notify_transfers = v);
    }));
    let ap = Rc::clone(&apply);
    row(&g, "Tamamlananları kaldır", Some("Biten aktarımlar birkaç saniye sonra listeden silinir."), &switch(s.auto_clear_transfers, move |v| {
        settings::update(|s| s.auto_clear_transfers = v);
        ap();
    }));
    p.append(&g.root);
    stack.add_named(&scroll(&p), Some("transfers"));

    // ========================================================== FTP
    let p = page();
    let g = group("BAĞLANTI");
    row(&g, "Bağlantı zaman aşımı", Some("Sunucu bu sürede yanıt vermezse bağlantı iptal edilir (FTP, FTPS ve SFTP)."),
        &number(s.connect_timeout_secs, 3.0, 120.0, 1.0, "sn", |v| {
            settings::update(|s| s.connect_timeout_secs = v);
            settings::apply_engine_tuning();
        }));
    row(&g, "Canlı tutma aralığı", Some("Boştaki bağlantıya bu aralıkla NOOP gönderilir; paylaşımlı hostingler ~60 sn sonra bağlantıyı keser. 0 = kapalı."),
        &number(s.ftp_keepalive_secs, 0.0, 300.0, 5.0, "sn", |v| settings::update(|s| s.ftp_keepalive_secs = v)));
    p.append(&g.root);
    let g = group("YENİ SUNUCU VARSAYILANLARI");
    row(&g, "Pasif mod", Some("Güvenlik duvarı/NAT arkasında genellikle gereklidir. Kapalıysa aktif mod kullanılır."), &switch(s.ftp_passive_default, |v| {
        settings::update(|s| s.ftp_passive_default = v);
    }));
    row(&g, "FTPS sertifikasını doğrula", Some("Kendinden imzalı sertifika kullanan sunucular için sunucu bazında kapatılabilir."), &switch(s.ftps_verify_default, |v| {
        settings::update(|s| s.ftps_verify_default = v);
    }));
    p.append(&g.root);
    stack.add_named(&scroll(&p), Some("ftp"));

    // ========================================================= SFTP
    let p = page();
    let g = group("KİMLİK DOĞRULAMA");
    let key_entry = text_field(&s.sftp_default_key, "~/.ssh/id_ed25519", 220, |v| settings::update(|s| s.sftp_default_key = v));
    let key_box = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    key_box.append(&key_entry);
    let key_pick = widgets::icon_button(icons::FOLDER_OPEN, "Anahtar dosyası seç");
    let ke = key_entry.clone();
    key_pick.connect_clicked(move |btn| {
        let dialog = gtk4::FileDialog::builder().title("SSH özel anahtarı").modal(true).build();
        if let Some(home) = dirs::home_dir() {
            dialog.set_initial_folder(Some(&gio::File::for_path(home.join(".ssh"))));
        }
        let e = ke.clone();
        let win = btn.root().and_downcast::<gtk4::Window>();
        dialog.open(win.as_ref(), gio::Cancellable::NONE, move |res| {
            if let Some(path) = res.ok().and_then(|f| f.path()) {
                e.set_text(&path.to_string_lossy());
            }
        });
    });
    key_box.append(&key_pick);
    row(&g, "Varsayılan SSH anahtarı", Some("Yeni SFTP sunucularına ve hızlı bağlantıya otomatik yazılır."), &key_box);
    row(&g, "ssh-agent kullan", Some("Parola ve anahtar girilmemişse sistemdeki ssh-agent denenir."), &switch(s.sftp_use_agent, |v| {
        settings::update(|s| s.sftp_use_agent = v);
        settings::apply_engine_tuning();
    }));
    p.append(&g.root);
    let g = group("BAĞLANTI VE DOSYALAR");
    row(&g, "Canlı tutma aralığı", Some("Boştaki SFTP oturumu bu aralıkla yoklanır. 0 = kapalı."),
        &number(s.sftp_keepalive_secs, 0.0, 300.0, 5.0, "sn", |v| settings::update(|s| s.sftp_keepalive_secs = v)));
    let mode_entry = text_field(&s.sftp_file_mode, "sunucu varsayılanı", 150, |v| {
        settings::update(|s| s.sftp_file_mode = v.clone());
        settings::apply_engine_tuning();
    });
    let me = mode_entry.clone();
    mode_entry.connect_changed(move |_| {
        let t = me.text();
        if t.trim().is_empty() || settings::parse_mode(&t).is_some() {
            me.remove_css_class("error");
        } else {
            me.add_css_class("error");
        }
    });
    row(&g, "Yüklenen dosya izinleri", Some("Sekizlik izin, ör. 644 (rw-r--r--) veya 600. Boş bırakılırsa sunucu karar verir."), &mode_entry);
    p.append(&g.root);
    stack.add_named(&scroll(&p), Some("sftp"));

    // ===================================================== Hakkında
    let p = page();
    let hero = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(8).halign(gtk4::Align::Center).margin_top(6).build();
    let logo = gtk4::Image::from_icon_name("com.ensignsoft.Shift");
    logo.set_pixel_size(88);
    logo.add_css_class("about-logo");
    hero.append(&logo);
    hero.append(&gtk4::Label::builder().label("Shift").css_classes(["title-1"]).build());
    hero.append(&gtk4::Label::builder().label("FTP, FTPS ve SFTP için modern, hafif dosya aktarım istemcisi").css_classes(["dim"]).build());
    let chips = gtk4::Box::builder().spacing(6).halign(gtk4::Align::Center).margin_top(4).build();
    for c in [format!("Sürüm {}", env!("CARGO_PKG_VERSION")), "Rust".into(), "GTK 4".into(), "FTP · FTPS · SFTP".into()] {
        chips.append(&gtk4::Label::builder().label(&c).css_classes(["chip"]).build());
    }
    hero.append(&chips);
    let links = gtk4::Box::builder().spacing(8).halign(gtk4::Align::Center).margin_top(6).build();
    for (label, url) in [("GitHub", "https://github.com/ensignalp/shift"), ("ensignsoft.com", "https://ensignsoft.com")] {
        let b = gtk4::Button::builder().css_classes(["soft"]).build();
        b.set_child(Some(&widgets::icon_label(icons::OPEN_EXTERNAL, label)));
        b.connect_clicked(move |_| {
            let _ = gio::AppInfo::launch_default_for_uri(url, gio::AppLaunchContext::NONE);
        });
        links.append(&b);
    }
    hero.append(&links);
    p.append(&hero);

    let g = group("ÖZELLİKLER");
    for (title, sub) in [
        ("Yerel ve uzak iki panel", "Sürükle-bırak ile yükleme/indirme, klasörler içerikleriyle birlikte"),
        ("Kopmayan bağlantı", "Canlı tutma ve boşta kalma sonrası otomatik yeniden bağlanma"),
        ("Güvenli aktarım", "FTPS sertifika doğrulaması, SFTP anahtar ve ssh-agent desteği"),
        ("Aktarım yönetimi", "Canlı ilerleme, hız, iptal, hız sınırı ve çakışma politikası"),
        ("Masaüstüne uyum", "Açık/koyu tema, masaüstü vurgu rengi; GNOME, KDE, XFCE"),
    ] {
        let check = gtk4::Image::from_icon_name(icons::pick(icons::CHECK));
        check.add_css_class("about-check");
        row(&g, title, Some(sub), &check);
    }
    p.append(&g.root);

    let g = group("SİSTEM");
    row(&g, "GTK", None, &gtk4::Label::builder().label(&format!("{}.{}.{}", gtk4::major_version(), gtk4::minor_version(), gtk4::micro_version())).css_classes(["dim"]).build());
    row(&g, "İşletim sistemi", None, &gtk4::Label::builder().label(&os_name()).css_classes(["dim"]).build());
    row(&g, "Masaüstü / oturum", None, &gtk4::Label::builder()
        .label(&format!("{} · {}", std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "?".into()), std::env::var("XDG_SESSION_TYPE").unwrap_or_else(|_| "?".into())))
        .css_classes(["dim"]).build());
    let copy_btn = gtk4::Button::builder().label("Kopyala").css_classes(["soft"]).build();
    copy_btn.connect_clicked(|b| {
        b.display().clipboard().set_text(&diagnostics());
        b.set_label("Kopyalandı");
    });
    row(&g, "Hata raporu bilgileri", Some("Sürüm, GTK ve masaüstü bilgisini panoya kopyalar (sunucu bilgisi içermez)."), &copy_btn);
    let cfg_btn = gtk4::Button::builder().label("Klasörü aç").css_classes(["soft"]).build();
    cfg_btn.connect_clicked(|_| {
        if let Some(dir) = dirs::config_dir().map(|d| d.join("shift")) {
            let _ = std::fs::create_dir_all(&dir);
            let _ = gio::AppInfo::launch_default_for_uri(&gio::File::for_path(dir).uri(), gio::AppLaunchContext::NONE);
        }
    });
    row(&g, "Yapılandırma klasörü", Some("~/.config/shift: servers.json, settings.json, appearance"), &cfg_btn);
    p.append(&g.root);

    let g = group("LİSANSLAR VE TEŞEKKÜRLER");
    for (title, sub, url) in [
        ("Phosphor Icons", "Arayüz simgeleri — MIT Lisansı", "https://phosphoricons.com"),
        ("Material Icon Theme", "Dosya ve klasör simgeleri — MIT Lisansı", "https://github.com/material-extensions/vscode-material-icon-theme"),
        ("Uiverse.io — vinodjangid07", "Anahtar (switch) tasarımı — MIT Lisansı", "https://uiverse.io/vinodjangid07/moody-rabbit-65"),
        ("suppaftp · ssh2 · gtk4-rs", "FTP/FTPS, SFTP ve arayüz kütüphaneleri", "https://crates.io"),
    ] {
        let b = widgets::icon_button(icons::OPEN_EXTERNAL, "Aç");
        b.connect_clicked(move |_| {
            let _ = gio::AppInfo::launch_default_for_uri(url, gio::AppLaunchContext::NONE);
        });
        row(&g, title, Some(sub), &b);
    }
    p.append(&g.root);
    p.append(&gtk4::Label::builder().label("© Ensignsoft · Shift'in kendi lisansı henüz belirlenmedi.").css_classes(["caption", "dim"]).halign(gtk4::Align::Center).build());
    stack.add_named(&scroll(&p), Some("about"));

    // ======================================================= layout
    let body = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).css_classes(["dialog-body"]).build();
    if csd {
        let hb = gtk4::HeaderBar::new();
        hb.set_title_widget(Some(&gtk4::Label::builder().label("Ayarlar").css_classes(["heading"]).build()));
        win.set_titlebar(Some(&hb));
    }
    tabs.set_margin_top(4);
    tabs.set_margin_bottom(4);
    body.append(&tabs);
    body.append(&stack);
    win.set_child(Some(&body));

    // Debug aid: SHIFT_SETTINGS_TAB=behaviour|transfers|ftp|sftp|about
    if let Ok(t) = std::env::var("SHIFT_SETTINGS_TAB") {
        if let Some(i) = TABS.iter().position(|n| n.0 == t) {
            if let Some(b) = tabs.observe_children().item(i as u32).and_downcast::<gtk4::ToggleButton>() {
                b.set_active(true);
            }
        }
    }

    let esc = gtk4::EventControllerKey::new();
    let w = win.clone();
    esc.connect_key_pressed(move |_, key, _, _| {
        if key == gtk4::gdk::Key::Escape {
            w.close();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    win.add_controller(esc);
    win.present();
}
