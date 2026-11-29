//! "Aktarımlar" tab of the bottom panel: uploads/downloads of this session.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use gtk4::prelude::*;
use crate::ui::icons;

#[derive(Clone, Debug)]
pub enum TransferState {
    Running {
        transferred: u64,
        total: u64,
        speed_bps: f64,
    },
    Done {
        total: u64,
    },
    Cancelled,
    Failed(String),
}

struct Row {
    sub: gtk4::Label,
    state: gtk4::Label,
    progress: gtk4::ProgressBar,
    cancel_btn: gtk4::Button,
    is_upload: bool,
}

pub struct TransfersPage {
    pub container: gtk4::Box,
    pub actions: gtk4::Box,
    pub auto_clear: std::cell::Cell<bool>,
    list: gtk4::ListBox,
    stack: gtk4::Stack,
    rows: RefCell<HashMap<u64, Row>>,
    cancel_flags: Rc<RefCell<HashMap<u64, Arc<AtomicBool>>>>,
    active_ids: Rc<RefCell<HashSet<u64>>>,
    /// Number of running transfers, shown on the sidebar nav item.
    pub active: Rc<RefCell<u32>>,
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{} B", bytes)
    } else if b < MB {
        format!("{:.1} KB", b / KB)
    } else if b < GB {
        format!("{:.1} MB", b / MB)
    } else {
        format!("{:.2} GB", b / GB)
    }
}

fn format_speed(bps: f64) -> String {
    if bps <= 0.0 {
        return String::new();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bps < KB {
        format!("{:.0} B/s", bps)
    } else if bps < MB {
        format!("{:.1} KB/s", bps / KB)
    } else {
        format!("{:.1} MB/s", bps / MB)
    }
}

impl TransfersPage {
    pub fn new() -> Self {
        let actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
        let btn_clear = gtk4::Button::builder().label("Bitenleri temizle").css_classes(["flat", "small-btn"]).build();
        actions.append(&btn_clear);
        let container = gtk4::Box::new(gtk4::Orientation::Vertical, 0);

        let stack = gtk4::Stack::builder().vexpand(true).build();
        let list = gtk4::ListBox::builder().selection_mode(gtk4::SelectionMode::None).css_classes(["transfer-list"]).valign(gtk4::Align::Start).build();
        list.set_overflow(gtk4::Overflow::Hidden);
        let scroll = gtk4::ScrolledWindow::builder().hscrollbar_policy(gtk4::PolicyType::Never).child(&list).build();
        stack.add_named(&scroll, Some("list"));

        let empty = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(10).valign(gtk4::Align::Center).halign(gtk4::Align::Center).build();
        let icon = gtk4::Image::from_icon_name(icons::pick(icons::TRANSFERS));
        icon.set_pixel_size(28);
        icon.add_css_class("dim");
        empty.append(&icon);
                empty.append(&gtk4::Label::builder().label("Aktarım yok. Dosyaları paneller arasında sürükleyerek yükleyip indirebilirsiniz.").css_classes(["dim"]).build());
        stack.add_named(&empty, Some("empty"));
        stack.set_visible_child_name("empty");
        container.append(&stack);

        let page = Self {
            container,
            actions,
            auto_clear: std::cell::Cell::new(false),
            list,
            stack,
            rows: RefCell::new(HashMap::new()),
            cancel_flags: Rc::new(RefCell::new(HashMap::new())),
            active_ids: Rc::new(RefCell::new(HashSet::new())),
            active: Rc::new(RefCell::new(0)),
        };

        let list = page.list.clone();
        let stack = page.stack.clone();
        btn_clear.connect_clicked(move |_| {
            let mut c = list.first_child();
            while let Some(row) = c {
                c = row.next_sibling();
                if row.widget_name() != "running" {
                    list.remove(&row);
                }
            }
            if list.first_child().is_none() {
                stack.set_visible_child_name("empty");
            }
        });
        page
    }

    pub fn register_cancel(&self, id: u64, flag: Arc<AtomicBool>) {
        self.cancel_flags.borrow_mut().insert(id, flag);
    }

    pub fn cancel_all(&self) {
        for flag in self.cancel_flags.borrow().values() {
            flag.store(true, Ordering::Relaxed);
        }
    }

    pub fn update(&self, id: u64, name: &str, upload: bool, state: TransferState) {
        if !self.rows.borrow().contains_key(&id) {
            let b = gtk4::Box::builder()
                .orientation(gtk4::Orientation::Horizontal)
                .spacing(12)
                .margin_top(10).margin_bottom(10).margin_start(14).margin_end(14)
                .build();
            let tile = gtk4::Box::builder().css_classes(["host-tile"]).valign(gtk4::Align::Center).build();
            let img = gtk4::Image::from_icon_name(icons::pick(if upload { icons::UPLOAD } else { icons::DOWNLOAD }));
            img.set_hexpand(true);
            tile.set_hexpand(false);
            tile.append(&img);
            b.append(&tile);

            let text = gtk4::Box::new(gtk4::Orientation::Vertical, 4);
            text.set_hexpand(true);
            text.set_valign(gtk4::Align::Center);
            text.append(&gtk4::Label::builder().label(name).xalign(0.0).ellipsize(gtk4::pango::EllipsizeMode::Middle).css_classes(["heading"]).build());
            let sub = gtk4::Label::builder()
                .label(if upload { "Yükleme" } else { "İndirme" })
                .xalign(0.0)
                .css_classes(["caption", "dim"])
                .build();
            text.append(&sub);

            let progress = gtk4::ProgressBar::builder()
                .show_text(false)
                .css_classes(["transfer-progress"])
                .build();
            text.append(&progress);
            b.append(&text);

            let state_lbl = gtk4::Label::builder().css_classes(["caption"]).valign(gtk4::Align::Center).build();
            b.append(&state_lbl);

            let cancel_btn = gtk4::Button::from_icon_name(icons::pick(icons::CLOSE));
            cancel_btn.add_css_class("flat");
            cancel_btn.set_tooltip_text(Some("Aktarımı iptal et"));
            cancel_btn.set_valign(gtk4::Align::Center);
            let flags = Rc::clone(&self.cancel_flags);
            let state_c = state_lbl.clone();
            cancel_btn.connect_clicked(move |btn| {
                if let Some(flag) = flags.borrow().get(&id) {
                    flag.store(true, Ordering::Relaxed);
                }
                btn.set_sensitive(false);
                state_c.set_label("İptal ediliyor…");
            });
            b.append(&cancel_btn);

            let row = gtk4::ListBoxRow::builder().child(&b).activatable(false).build();
            self.list.prepend(&row);
            self.rows.borrow_mut().insert(
                id,
                Row {
                    sub,
                    state: state_lbl,
                    progress,
                    cancel_btn,
                    is_upload: upload,
                },
            );
            self.stack.set_visible_child_name("list");
        }

        let rows = self.rows.borrow();
        let r = &rows[&id];
        let row_widget = r.state.ancestor(gtk4::ListBoxRow::static_type());
        for c in ["text-success", "text-danger", "dim"] {
            r.state.remove_css_class(c);
        }
        let kind = if r.is_upload { "Yükleme" } else { "İndirme" };

        match state {
            TransferState::Running { transferred, total, speed_bps } => {
                self.active_ids.borrow_mut().insert(id);
                *self.active.borrow_mut() = self.active_ids.borrow().len() as u32;
                if let Some(w) = row_widget { w.set_widget_name("running"); }

                r.progress.set_visible(true);
                r.cancel_btn.set_visible(true);

                let speed_str = format_speed(speed_bps);
                let mut detail = if total > 0 {
                    format!("{} · {} / {}", kind, format_bytes(transferred), format_bytes(total))
                } else if transferred > 0 {
                    format!("{} · {}", kind, format_bytes(transferred))
                } else {
                    format!("{} · Başlatılıyor…", kind)
                };
                if !speed_str.is_empty() {
                    detail.push_str(&format!(" · {}", speed_str));
                }
                r.sub.set_label(&detail);

                if total > 0 {
                    let frac = (transferred as f64 / total as f64).clamp(0.0, 1.0);
                    r.progress.set_fraction(frac);
                    r.state.set_label(&format!("%{:.0}", frac * 100.0));
                } else {
                    r.progress.pulse();
                    r.state.set_label("Sürüyor…");
                }
                r.state.add_css_class("dim");
            }
            TransferState::Done { total } => {
                self.active_ids.borrow_mut().remove(&id);
                *self.active.borrow_mut() = self.active_ids.borrow().len() as u32;
                self.cancel_flags.borrow_mut().remove(&id);
                if let Some(w) = row_widget { w.set_widget_name("finished"); }

                r.progress.set_fraction(1.0);
                r.progress.set_visible(false);
                r.cancel_btn.set_visible(false);
                if total > 0 {
                    r.sub.set_label(&format!("{} · {}", kind, format_bytes(total)));
                } else {
                    r.sub.set_label(kind);
                }
                r.state.set_label("Tamamlandı");
                r.state.add_css_class("text-success");
                if self.auto_clear.get() {
                    if let Some(w) = r.state.ancestor(gtk4::ListBoxRow::static_type()) {
                        let (list, stack) = (self.list.clone(), self.stack.clone());
                        glib::timeout_add_local_once(std::time::Duration::from_secs(3), move || {
                            if w.parent().is_some() {
                                list.remove(&w);
                            }
                            if list.first_child().is_none() {
                                stack.set_visible_child_name("empty");
                            }
                        });
                    }
                }
            }
            TransferState::Cancelled => {
                self.active_ids.borrow_mut().remove(&id);
                *self.active.borrow_mut() = self.active_ids.borrow().len() as u32;
                self.cancel_flags.borrow_mut().remove(&id);
                if let Some(w) = row_widget { w.set_widget_name("finished"); }

                r.progress.set_visible(false);
                r.cancel_btn.set_visible(false);
                r.sub.set_label(kind);
                r.state.set_label("İptal edildi");
                r.state.add_css_class("dim");
            }
            TransferState::Failed(e) => {
                self.active_ids.borrow_mut().remove(&id);
                *self.active.borrow_mut() = self.active_ids.borrow().len() as u32;
                self.cancel_flags.borrow_mut().remove(&id);
                if let Some(w) = row_widget { w.set_widget_name("finished"); }

                r.progress.set_visible(false);
                r.cancel_btn.set_visible(false);
                r.sub.set_label(kind);
                r.state.set_label("Hata");
                r.state.set_tooltip_text(Some(&e));
                r.state.add_css_class("text-danger");
            }
        }
    }
}
