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

/// Opens the settings dialog over `parent`.
pub fn present(parent: &gtk4::ApplicationWindow, csd: bool, apply: Rc<dyn Fn()>) {
    let s = settings::get();
    let win = gtk4::Window::builder()
        .title("Ayarlar")
        .modal(true)
        .transient_for(parent)
        .destroy_with_parent(true)
        .default_width(660)
        .default_height(620)
        .css_classes(["shift-dialog", "settings-dialog"])
        .build();

    // ---------------------------------------------------------- tabs
    let stack = gtk4::Stack::builder()
        .transition_type(gtk4::StackTransitionType::SlideLeftRight)
        .transition_duration(240)
        .vexpand(true)
        .build();
    let names = ["appearance", "files", "transfers", "about"];
    let st = stack.clone();
    let tabs = widgets::segmented(&["Görünüm", "Dosyalar", "Aktarımlar", "Hakkında"], 0, move |i| st.set_visible_child_name(names[i]));
    tabs.add_css_class("tabs");
    tabs.set_halign(gtk4::Align::Center);

    // ---------------------------------------------------- appearance
    let p = page();
    let g = group("TEMA");
    let mode = theme::current_mode();
    let seg = widgets::segmented(&THEME_MODES.map(|m| m.1), THEME_MODES.iter().position(|m| m.0 == mode).unwrap_or(0), {
        let parent = parent.clone();
        move |i| {
            let _ = WidgetExt::activate_action(&parent, "app.color-scheme", Some(&THEME_MODES[i].0.to_variant()));
        }
    });
    row(&g, "Görünüm", Some("\"Sistem\" masaüstünün açık/koyu ayarını izler."), &seg);

    // Rounded-square swatches; the chosen one lifts, shows a check and grows
    // an underline in its colour. The colour name is shown next to them.
    let swatches = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    let accent_name = gtk4::Label::builder().css_classes(["caption", "dim", "swatch-name"]).width_chars(9).xalign(1.0).build();
    let mut first: Option<gtk4::ToggleButton> = None;
    let mut all = vec![("system", "Masaüstü")];
    all.extend(theme::ACCENTS.iter().map(|(id, _, label)| (*id, *label)));
    for (id, label) in all {
        let cell = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(5).css_classes(["swatch-cell"]).build();
        let b = gtk4::ToggleButton::builder()
            .css_classes(["swatch", &format!("swatch-{}", id)])
            .tooltip_text(label)
            .build();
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
        let selected = s.accent == id;
        if selected {
            cell.add_css_class("selected");
            accent_name.set_label(label);
        }
        b.set_active(selected);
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
    p.append(&g.root);

    let g = group("PENCERE");
    let ap = Rc::clone(&apply);
    let seg = widgets::segmented(&RADII.map(|r| r.1), RADII.iter().position(|r| r.0 == s.window_radius).unwrap_or(3), move |i| {
        settings::update(|s| s.window_radius = RADII[i].0);
        ap();
    });
    row(&g, "Pencere köşesi (px)", Some("15 px GNOME uygulamalarıyla aynıdır. Yalnızca başlık çubuğunu Shift çizdiğinde geçerlidir."), &seg);
    let ap = Rc::clone(&apply);
    let seg = widgets::segmented(&CARD_RADII.map(|r| r.1), CARD_RADII.iter().position(|r| r.0 == s.card_radius).unwrap_or(3), move |i| {
        settings::update(|s| s.card_radius = CARD_RADII[i].0);
        ap();
    });
    row(&g, "Kart köşesi (px)", Some("Kenar çubuğu, dosya panelleri ve alt panel. Pencere köşesinden 3 px küçük seçmek köşeleri iç içe hizalar."), &seg);
    let ap = Rc::clone(&apply);
    let seg = widgets::segmented(&DENSITIES.map(|d| d.1), DENSITIES.iter().position(|d| d.0 == s.density).unwrap_or(0), move |i| {
        settings::update(|s| s.density = DENSITIES[i].0.into());
        ap();
    });
    row(&g, "Yoğunluk", Some("\"Sıkı\" listelerde daha çok satır gösterir."), &seg);
    let seg = widgets::segmented(&TITLEBARS.map(|t| t.1), TITLEBARS.iter().position(|t| t.0 == s.titlebar).unwrap_or(0), |i| {
        settings::update(|s| s.titlebar = TITLEBARS[i].0.into());
    });
    row(&g, "Başlık çubuğu", Some("Kim çizsin? Yeniden başlatınca uygulanır."), &seg);
    p.append(&g.root);
    stack.add_named(&scroll(&p), Some("appearance"));

    // --------------------------------------------------------- files
    let p = page();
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
    let ap = Rc::clone(&apply);
    row(&g, "Gizli dosyaları göster", Some("Nokta ile başlayan dosya ve klasörler."), &switch(s.local_show_hidden, move |v| {
        settings::update(|s| s.local_show_hidden = v);
        ap();
    }));
    p.append(&g.root);
    let g = group("SİLME");
    row(&g, "Silmeden önce sor", Some("Yerel dosyalar çöp kutusuna taşınır; sunucudaki silme geri alınamaz."), &switch(s.confirm_delete, |v| {
        settings::update(|s| s.confirm_delete = v);
    }));
    p.append(&g.root);
    stack.add_named(&scroll(&p), Some("files"));

    // ----------------------------------------------------- transfers
    let p = page();
    let g = group("AKTARIMLAR");
    row(&g, "Bitince bildir", Some("Pencerenin altında kısa bir bildirim gösterir."), &switch(s.notify_transfers, |v| {
        settings::update(|s| s.notify_transfers = v);
    }));
    let ap = Rc::clone(&apply);
    row(&g, "Tamamlananları kaldır", Some("Biten aktarımlar birkaç saniye sonra listeden silinir."), &switch(s.auto_clear_transfers, move |v| {
        settings::update(|s| s.auto_clear_transfers = v);
        ap();
    }));
    p.append(&g.root);
    let g = group("ALT PANEL");
    let parent_c = parent.clone();
    row(&g, "Günlük ve Aktarımlar paneli", Some("Ctrl+J ile de açılıp kapanır; yüksekliği üst kenarından sürüklenir."), &switch(s.panel_visible, move |v| {
        if settings::get().panel_visible != v {
            let _ = WidgetExt::activate_action(&parent_c, "app.toggle-panel", None);
        }
    }));
    p.append(&g.root);
    stack.add_named(&scroll(&p), Some("transfers"));

    // --------------------------------------------------------- about
    let p = page();
    let hero = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(6).halign(gtk4::Align::Center).margin_top(8).build();
    let logo = gtk4::Image::from_icon_name("com.ensignsoft.Shift");
    logo.set_pixel_size(80);
    hero.append(&logo);
    hero.append(&gtk4::Label::builder().label("Shift").css_classes(["title-1"]).build());
    hero.append(&gtk4::Label::builder().label(&format!("Sürüm {}", env!("CARGO_PKG_VERSION"))).css_classes(["chip"]).halign(gtk4::Align::Center).build());
    hero.append(&gtk4::Label::builder().label("FTP, FTPS ve SFTP dosya aktarım istemcisi").css_classes(["dim"]).build());
    p.append(&hero);
    let g = group("BİLGİ");
    let cfg_btn = gtk4::Button::builder().label("Klasörü aç").css_classes(["soft"]).build();
    cfg_btn.connect_clicked(|_| {
        if let Some(dir) = dirs::config_dir().map(|d| d.join("shift")) {
            let _ = std::fs::create_dir_all(&dir);
            let _ = gio::AppInfo::launch_default_for_uri(&gio::File::for_path(dir).uri(), gio::AppLaunchContext::NONE);
        }
    });
    row(&g, "Yapılandırma klasörü", Some("~/.config/shift: servers.json, settings.json, appearance"), &cfg_btn);
    let web = gtk4::Button::builder().label("ensignsoft.com").css_classes(["soft"]).build();
    web.connect_clicked(|_| {
        let _ = gio::AppInfo::launch_default_for_uri("https://ensignsoft.com", gio::AppLaunchContext::NONE);
    });
    row(&g, "Web sitesi", None, &web);
    row(&g, "Simgeler", Some("Phosphor Icons — MIT Lisansı"), &gtk4::Label::new(None));
    p.append(&g.root);
    stack.add_named(&scroll(&p), Some("about"));

    // -------------------------------------------------------- layout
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

    // Debug aid: SHIFT_SETTINGS_TAB=files|transfers|about
    if let Ok(t) = std::env::var("SHIFT_SETTINGS_TAB") {
        if let Some(i) = names.iter().position(|n| *n == t) {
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
