//! "Günlük" tab of the bottom panel: protocol command/response log.

use gtk4::prelude::*;
use crate::ui::{icons, widgets};

pub struct LogPage {
    pub container: gtk4::Box,
    pub actions: gtk4::Box,
    buffer: gtk4::TextBuffer,
    view: gtk4::TextView,
    /// Last log line, shown in the sidebar status card.
    pub last_line: gtk4::Label,
}

impl LogPage {
    pub fn new() -> Self {
        // Bottom-panel content: the panel header shows `actions`.
        let actions = gtk4::Box::new(gtk4::Orientation::Horizontal, 2);
        let btn_copy = widgets::icon_button(icons::COPY, "Günlüğü kopyala");
        actions.append(&btn_copy);
        let btn_clear = widgets::icon_button(icons::CLEAR, "Temizle");
        actions.append(&btn_clear);

        let view = gtk4::TextView::builder()
            .editable(false)
            .cursor_visible(false)
            .monospace(true)
            .wrap_mode(gtk4::WrapMode::WordChar)
            .left_margin(16).right_margin(16).top_margin(8).bottom_margin(8)
            .css_classes(["log-view"])
            .build();
        let buffer = view.buffer();
        // Mid-tone colours that read on both light and dark backgrounds.
        for (name, colour) in [("time", "#8a8d96"), ("command", "#4f8cf7"), ("response", "#22a06b"), ("error", "#e5484d")] {
            let tag = gtk4::TextTag::builder().name(name).foreground(colour).build();
            buffer.tag_table().add(&tag);
        }
        let scroll = gtk4::ScrolledWindow::builder().vexpand(true).child(&view).build();
        let container = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        container.append(&scroll);

        let last_line = gtk4::Label::builder()
            .label("Hazır.")
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::End)
            .css_classes(["caption", "dim"])
            .build();

        let b = buffer.clone();
        let l = last_line.clone();
        btn_clear.connect_clicked(move |_| {
            b.set_text("");
            l.set_text("Günlük temizlendi.");
        });
        let b = buffer.clone();
        btn_copy.connect_clicked(move |btn| {
            let (start, end) = b.bounds();
            btn.display().clipboard().set_text(&b.text(&start, &end, true));
        });

        Self { container, actions, buffer, view, last_line }
    }

    pub fn append_log(&self, level: &str, msg: &str) {
        let prefix = match level {
            "command" => "Komut: ",
            "response" => "Yanıt:  ",
            "error" => "Hata:   ",
            "transfer" => "Aktarım: ",
            _ => "Durum:  ",
        };
        let time = chrono::Local::now().format("%H:%M:%S").to_string();
        let tag = match level {
            "command" => "command",
            "response" => "response",
            "error" => "error",
            _ => "",
        };
        let mut end = self.buffer.end_iter();
        self.buffer.insert_with_tags_by_name(&mut end, &format!("{}  ", time), &["time"]);
        let line = format!("{}{}\n", prefix, msg);
        if tag.is_empty() {
            self.buffer.insert(&mut end, &line);
        } else {
            self.buffer.insert_with_tags_by_name(&mut end, &line, &[tag]);
        }
        // Keep the log bounded.
        let lines = self.buffer.line_count();
        if lines > 5000 {
            let mut a = self.buffer.start_iter();
            let mut b = self.buffer.iter_at_line(lines - 4000).unwrap_or_else(|| self.buffer.start_iter());
            self.buffer.delete(&mut a, &mut b);
        }
        let mark = self.buffer.create_mark(None, &self.buffer.end_iter(), false);
        self.view.scroll_mark_onscreen(&mark);
        self.buffer.delete_mark(&mark);
        self.last_line.set_text(msg);
    }
}
