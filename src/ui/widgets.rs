//! Small plain-GTK4 building blocks that replace the libadwaita widgets.
//! They only use stock GTK widgets and style classes every GTK4 theme
//! (Default/Adwaita, Breeze, Greybird, Yaru, ...) knows about.

use std::cell::RefCell;
use std::rc::Rc;
use gtk4::prelude::*;

use crate::ui::icons;

/// Flat icon-only button with a tooltip.
pub fn icon_button(icon: &[&'static str], tooltip: &str) -> gtk4::Button {
    let btn = gtk4::Button::from_icon_name(icons::pick(icon));
    btn.add_css_class("flat");
    btn.set_tooltip_text(Some(tooltip));
    btn.set_valign(gtk4::Align::Center);
    btn
}

/// Button content with an icon followed by a label.
pub fn icon_label(icon: &[&'static str], label: &str) -> gtk4::Box {
    let b = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
    b.append(&gtk4::Image::from_icon_name(icons::pick(icon)));
    b.append(&gtk4::Label::with_mnemonic(label));
    b
}

pub fn icon_label_button(icon: &[&'static str], label: &str) -> gtk4::Button {
    let btn = gtk4::Button::new();
    btn.set_child(Some(&icon_label(icon, label)));
    btn
}

pub fn dropdown(items: &[&str]) -> gtk4::DropDown {
    let dd = gtk4::DropDown::from_strings(items);
    dd.set_hexpand(true);
    dd
}

pub fn entry(text: &str) -> gtk4::Entry {
    gtk4::Entry::builder().text(text).hexpand(true).build()
}

pub fn password_entry() -> gtk4::PasswordEntry {
    gtk4::PasswordEntry::builder().show_peek_icon(true).hexpand(true).build()
}

/// A titled block of "label : widget" rows laid out in a grid — the native
/// form pattern on KDE, XFCE and GNOME alike.
pub struct FormSection {
    pub root: gtk4::Box,
    grid: gtk4::Grid,
    rows: RefCell<i32>,
    labels: RefCell<Vec<gtk4::Label>>,
}

impl FormSection {
    pub fn new(title: Option<&str>, description: Option<&str>) -> Self {
        let root = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
        if let Some(t) = title {
            root.append(&gtk4::Label::builder().label(t).xalign(0.0).css_classes(["form-section-title"]).build());
        }
        if let Some(d) = description {
            root.append(&gtk4::Label::builder().label(d).xalign(0.0).wrap(true).css_classes(["dim-label", "caption"]).build());
        }
        let grid = gtk4::Grid::builder().row_spacing(8).column_spacing(12).margin_top(4).build();
        root.append(&grid);
        Self { root, grid, rows: RefCell::new(0), labels: RefCell::new(Vec::new()) }
    }

    pub fn row(&self, label: &str, widget: &impl IsA<gtk4::Widget>) {
        let r = *self.rows.borrow();
        let lbl = gtk4::Label::builder().label(label).xalign(1.0).css_classes(["dim-label"]).build();
        lbl.set_mnemonic_widget(Some(widget));
        self.grid.attach(&lbl, 0, r, 1, 1);
        self.grid.attach(widget, 1, r, 1, 1);
        self.labels.borrow_mut().push(lbl);
        *self.rows.borrow_mut() = r + 1;
    }

    /// A full-width row (check boxes, button rows).
    pub fn wide(&self, widget: &impl IsA<gtk4::Widget>) {
        let r = *self.rows.borrow();
        self.grid.attach(widget, 1, r, 1, 1);
        *self.rows.borrow_mut() = r + 1;
    }
}

/// Check box with an optional dim hint line underneath.
pub fn check(label: &str, hint: Option<&str>, active: bool) -> (gtk4::Box, gtk4::CheckButton) {
    let b = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    let cb = gtk4::CheckButton::builder().label(label).active(active).build();
    b.append(&cb);
    if let Some(h) = hint {
        b.append(&gtk4::Label::builder().label(h).xalign(0.0).wrap(true).margin_start(28).css_classes(["dim-label", "caption"]).build());
    }
    (b, cb)
}

/// In-window transient notification, styled with GTK's stock
/// `.app-notification` class (supported by Default/Adwaita and Breeze).
#[derive(Clone)]
pub struct Toaster {
    pub overlay: gtk4::Overlay,
    revealer: gtk4::Revealer,
    label: gtk4::Label,
    hide_src: Rc<RefCell<Option<glib::SourceId>>>,
}

impl Toaster {
    pub fn new() -> Self {
        let overlay = gtk4::Overlay::new();
        let label = gtk4::Label::builder().wrap(true).max_width_chars(60).build();
        let close = gtk4::Button::from_icon_name(crate::ui::icons::pick(crate::ui::icons::CLOSE));
        close.add_css_class("flat");
        let b = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        b.add_css_class("app-notification");
        b.append(&label);
        b.append(&close);
        let revealer = gtk4::Revealer::builder()
            .child(&b)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::End)
            .margin_bottom(48)
            .transition_type(gtk4::RevealerTransitionType::SlideUp)
            .transition_duration(260)
            .build();
        overlay.add_overlay(&revealer);
        let r = revealer.clone();
        close.connect_clicked(move |_| r.set_reveal_child(false));
        Self { overlay, revealer, label, hide_src: Rc::new(RefCell::new(None)) }
    }

    pub fn show(&self, msg: &str) {
        self.label.set_text(msg);
        self.revealer.set_reveal_child(true);
        if let Some(id) = self.hide_src.borrow_mut().take() {
            id.remove();
        }
        let r = self.revealer.clone();
        let src = Rc::clone(&self.hide_src);
        let id = glib::timeout_add_local_once(std::time::Duration::from_secs(4), move || {
            r.set_reveal_child(false);
            src.borrow_mut().take();
        });
        *self.hide_src.borrow_mut() = Some(id);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Danger,
    Error,
}

/// Shift-styled modal message: icon tile, title, text and a button row.
/// `buttons` are (label, css class); `on_choice` gets the clicked index.
/// Escape / closing the window counts as `cancel`.
pub fn message<F: Fn(usize) + 'static>(
    parent: &impl IsA<gtk4::Window>,
    tone: Tone,
    title: &str,
    body: &str,
    buttons: &[(&str, &str)],
    default: usize,
    cancel: Option<usize>,
    on_choice: F,
) {
    let win = gtk4::Window::builder()
        .modal(true)
        .transient_for(parent)
        .resizable(false)
        .default_width(400)
        .css_classes(["shift-dialog", "message-dialog"])
        .build();
    // No title bar: the card is the whole window.
    win.set_decorated(false);

    let body_box = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(14)
        .css_classes(["dialog-body", "message-body"])
        .build();
    let head = gtk4::Box::new(gtk4::Orientation::Horizontal, 14);
    let tile = gtk4::Box::builder().css_classes(["message-icon", if tone == Tone::Danger { "danger" } else { "error" }]).valign(gtk4::Align::Start).build();
    let img = gtk4::Image::from_icon_name(icons::pick(if tone == Tone::Danger { icons::DELETE } else { icons::WARNING }));
    img.set_hexpand(true);
    img.set_halign(gtk4::Align::Center);
    tile.append(&img);
    head.append(&tile);
    let text = gtk4::Box::new(gtk4::Orientation::Vertical, 6);
    text.set_hexpand(true);
    text.append(&gtk4::Label::builder().label(title).xalign(0.0).wrap(true).css_classes(["message-title"]).build());
    text.append(&gtk4::Label::builder().label(body).xalign(0.0).wrap(true).max_width_chars(48).css_classes(["message-text"]).build());
    head.append(&text);
    body_box.append(&head);

    let row = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(8).halign(gtk4::Align::End).margin_top(4).build();
    let on_choice = Rc::new(on_choice);
    let done = Rc::new(std::cell::Cell::new(false));
    let mut default_btn = None;
    for (i, (label, class)) in buttons.iter().enumerate() {
        let b = gtk4::Button::builder().label(*label).css_classes([*class]).build();
        let (w, cb, d) = (win.clone(), Rc::clone(&on_choice), Rc::clone(&done));
        b.connect_clicked(move |_| {
            d.set(true);
            w.close();
            cb(i);
        });
        if i == default {
            default_btn = Some(b.clone());
        }
        row.append(&b);
    }
    body_box.append(&row);
    win.set_child(Some(&body_box));
    if let Some(b) = &default_btn {
        win.set_default_widget(Some(b));
    }

    let keys = gtk4::EventControllerKey::new();
    let w = win.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gtk4::gdk::Key::Escape {
            w.close();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    win.add_controller(keys);
    let (cb, d) = (Rc::clone(&on_choice), Rc::clone(&done));
    win.connect_close_request(move |_| {
        if !d.get() {
            d.set(true);
            if let Some(c) = cancel {
                cb(c);
            }
        }
        glib::Propagation::Proceed
    });
    win.present();
    if let Some(b) = default_btn {
        b.grab_focus();
    }
}

/// Destructive confirmation (delete).
pub fn confirm<F: Fn() + 'static>(parent: &impl IsA<gtk4::Window>, heading: &str, body: &str, accept: &str, on_accept: F) {
    message(parent, Tone::Danger, heading, body, &[("Vazgeç", "soft"), (accept, "danger-solid")], 0, Some(0), move |i| {
        if i == 1 {
            on_accept();
        }
    });
}

/// Error message with a "copy" action.
pub fn error<F: Fn() + 'static>(parent: &impl IsA<gtk4::Window>, body: &str, on_copy: F) {
    let lower = body.to_lowercase();
    let connection = ["bağlantı", "bağlan", "ssh", "tls", "giriş", "kimlik", "timed out", "banner", "refused"]
        .iter()
        .any(|k| lower.contains(k));
    let title = if connection { "Bağlantı sorunu" } else { "İşlem tamamlanamadı" };
    let timed_out = ["timed out", "banner", "session(-43)", "zaman aşımı", "would block"].iter().any(|k| lower.contains(k));
    let text = if timed_out {
        format!("Sunucu zamanında yanıt vermedi. Adres ve portu kontrol edin; gerekirse Ayarlar → FTP'den zaman aşımını artırın.\n\n{}", body)
    } else {
        body.to_string()
    };
    message(parent, Tone::Error, title, &text, &[("Kopyala", "soft"), ("Tamam", "accent")], 1, Some(1), move |i| {
        if i == 0 {
            on_copy();
        }
    });
}

pub enum Field {
    Text(&'static str, String),
    Password(&'static str, String),
    /// Check box; its value is "1" or "0".
    Check(&'static str, bool),
}

/// Small modal form dialog. Calls `on_accept` with the field values in order.
pub fn form_dialog<F>(parent: Option<&gtk4::Window>, title: &str, body: Option<&str>, fields: Vec<Field>, accept: &str, on_accept: F)
where
    F: Fn(Vec<String>) + 'static,
{
    let win = gtk4::Window::builder()
        .title(title)
        .css_classes(["shift-dialog"])
        .modal(true)
        .resizable(false)
        .default_width(380)
        .build();
    if let Some(p) = parent {
        win.set_transient_for(Some(p));
    }

    let root = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(12)
        .margin_top(16).margin_bottom(16).margin_start(16).margin_end(16)
        .build();
    let form = FormSection::new(None, body);
    let mut getters: Vec<Box<dyn Fn() -> String>> = Vec::new();
    let mut first: Option<gtk4::Widget> = None;
    for f in fields {
        match f {
            Field::Text(label, value) => {
                let e = entry(&value);
                e.set_activates_default(true);
                form.row(label, &e);
                first.get_or_insert_with(|| e.clone().upcast());
                getters.push(Box::new(move || e.text().to_string()));
            }
            Field::Check(label, active) => {
                let (b, cb) = check(label, None, active);
                form.wide(&b);
                getters.push(Box::new(move || if cb.is_active() { "1".into() } else { "0".into() }));
            }
            Field::Password(label, value) => {
                let e = password_entry();
                e.set_text(&value);
                e.set_activates_default(true);
                form.row(label, &e);
                first.get_or_insert_with(|| e.clone().upcast());
                getters.push(Box::new(move || e.text().to_string()));
            }
        }
    }
    root.append(&form.root);

    let buttons = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    buttons.set_halign(gtk4::Align::End);
    let cancel = gtk4::Button::with_mnemonic("_İptal");
    let ok = gtk4::Button::with_mnemonic(accept);
    ok.add_css_class("suggested-action");
    buttons.append(&cancel);
    buttons.append(&ok);
    root.append(&buttons);
    win.set_child(Some(&root));
    win.set_default_widget(Some(&ok));

    let w = win.clone();
    cancel.connect_clicked(move |_| w.close());
    let w = win.clone();
    ok.connect_clicked(move |_| {
        on_accept(getters.iter().map(|g| g()).collect());
        w.close();
    });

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
    if let Some(f) = first {
        f.grab_focus();
    }
}

/// Segmented control (pill group): a modern replacement for a drop-down
/// when there are only a few choices. Calls `on_change` with the index.
pub fn segmented<F: Fn(usize) + 'static>(labels: &[&str], selected: usize, on_change: F) -> gtk4::Box {
    let bx = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .css_classes(["segmented"])
        .valign(gtk4::Align::Center)
        .homogeneous(true)
        .build();
    let on_change = Rc::new(on_change);
    let mut first: Option<gtk4::ToggleButton> = None;
    for (i, label) in labels.iter().enumerate() {
        let b = gtk4::ToggleButton::builder().label(*label).build();
        if let Some(f) = &first {
            b.set_group(Some(f));
        } else {
            first = Some(b.clone());
        }
        b.set_active(i == selected);
        let cb = Rc::clone(&on_change);
        b.connect_toggled(move |b| {
            if b.is_active() {
                cb(i);
            }
        });
        bx.append(&b);
    }
    bx
}
