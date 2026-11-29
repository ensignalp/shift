//! One side of the dual-pane file browser. The same widget shows the local
//! computer ("Yerel") and the connected server ("Uzak"); the owner supplies
//! callbacks for listing, transfers and file operations.
//!
//! Drag and drop: rows can be dragged to the other pane (upload/download),
//! onto a folder row (into that folder), and files from the desktop's file
//! manager can be dropped onto the remote pane.
#![allow(deprecated)] // GtkTreeView: still the fastest plain-GTK table for this.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use gtk4::prelude::*;

use crate::models::FileItem;
use crate::ui::{icons, widgets};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PaneKind {
    Local,
    Remote,
}

/// What was dropped onto a pane.
pub enum DropSource {
    /// Rows dragged from a Shift pane.
    Pane(PaneKind, Vec<FileItem>),
    /// Files dragged from another application.
    Files(Vec<PathBuf>),
}

pub struct PaneCallbacks {
    /// List a folder; the owner answers with `FilePane::set_items`.
    pub navigate: Rc<dyn Fn(String)>,
    /// Send items to the other side (upload from local, download from remote).
    pub transfer: Rc<dyn Fn(Vec<FileItem>)>,
    /// Items dropped onto this pane, with the target folder.
    pub dropped: Rc<dyn Fn(DropSource, String)>,
    pub new_folder: Rc<dyn Fn(String)>,
    pub delete: Rc<dyn Fn(Vec<FileItem>)>,
    pub rename: Rc<dyn Fn(FileItem)>,
    /// A file row was activated (local: open with default app; remote: download).
    pub open: Rc<dyn Fn(FileItem)>,
}

// Rows being dragged; GTK only carries a marker string.
const DRAG_MARKER: &str = "shift-pane-items";
thread_local! {
    static DRAGGED: RefCell<Option<(PaneKind, Vec<FileItem>)>> = const { RefCell::new(None) };
}

// ListStore columns
const C_NAME: u32 = 0;
const C_SIZE: u32 = 1;
const C_PERMS: u32 = 2;
const C_DATE: u32 = 3;
const C_ICON: u32 = 4;
const C_DIR: u32 = 5;
const C_PATH: u32 = 6;
const C_RAW: u32 = 7;
const C_MTIME: u32 = 8;

pub struct FilePane {
    pub kind: PaneKind,
    pub root: gtk4::Box,
    store: gtk4::ListStore,
    tree: gtk4::TreeView,
    path_box: gtk4::Box,
    toolbar: gtk4::Box,
    search: gtk4::SearchEntry,
    search_rev: gtk4::Revealer,
    btn_back: gtk4::Button,
    btn_fwd: gtk4::Button,
    btn_up: gtk4::Button,
    btn_transfer: gtk4::Button,
    hidden_check: gtk4::CheckButton,
    stack: gtk4::Stack,
    pub placeholder_button: gtk4::Button,
    subtitle: gtk4::Label,
    footer: gtk4::Label,
    cells: Vec<gtk4::CellRenderer>,
    current: RefCell<String>,
    back: RefCell<Vec<String>>,
    fwd: RefCell<Vec<String>>,
    items: RefCell<Vec<FileItem>>,
    show_hidden: Cell<bool>,
    transfer_enabled: Cell<bool>,
    me: RefCell<Weak<FilePane>>,
    cb: PaneCallbacks,
}

pub fn format_size(size: u64) -> String {
    let b = size as f64;
    if size < 1024 {
        format!("{} B", size)
    } else if b < 1024.0 * 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else if b < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", b / (1024.0 * 1024.0 * 1024.0))
    }
}

fn file_icon(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "zip" | "tar" | "gz" | "tgz" | "xz" | "bz2" | "7z" | "rar" | "zst" => icons::pick(icons::ARCHIVE),
        "png" | "jpg" | "jpeg" | "svg" | "webp" | "gif" | "bmp" | "ico" | "avif" => icons::pick(icons::IMAGE),
        _ => icons::pick(icons::FILE),
    }
}

pub fn parent_path(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(idx) => trimmed[..idx].to_string(),
    }
}

pub fn join_path(dir: &str, name: &str) -> String {
    if dir == "/" || dir.is_empty() {
        format!("/{}", name)
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), name)
    }
}

impl FilePane {
    pub fn new(kind: PaneKind, cb: PaneCallbacks) -> Rc<Self> {
        let local = kind == PaneKind::Local;
        let root = gtk4::Box::builder()
            .orientation(gtk4::Orientation::Vertical)
            .css_classes(["card", "pane"])
            .hexpand(true)
            .vexpand(true)
            .build();
        root.set_overflow(gtk4::Overflow::Hidden);

        // --- header: side name + transfer action
        let header = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(10).css_classes(["pane-header"]).build();
        let tile = gtk4::Box::builder()
            .css_classes(if local { vec!["host-tile", "small", "local"] } else { vec!["host-tile", "small"] })
            .valign(gtk4::Align::Center)
            .build();
        let tile_img = gtk4::Image::from_icon_name(icons::pick(if local { icons::COMPUTER } else { icons::SERVER }));
        tile_img.set_hexpand(true);
        tile.set_hexpand(false);
        tile.append(&tile_img);
        header.append(&tile);
        let titles = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        titles.set_hexpand(true);
        titles.set_valign(gtk4::Align::Center);
        titles.append(&gtk4::Label::builder().label(if local { "Yerel" } else { "Uzak" }).xalign(0.0).css_classes(["heading"]).build());
        let subtitle = gtk4::Label::builder()
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::Middle)
            .css_classes(["caption", "dim"])
            .build();
        titles.append(&subtitle);
        header.append(&titles);

        let btn_transfer = gtk4::Button::builder().css_classes(["soft", "transfer-btn"]).valign(gtk4::Align::Center).sensitive(false).build();
        let tb = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        if local {
            tb.append(&gtk4::Label::new(Some("Yükle")));
            tb.append(&gtk4::Image::from_icon_name(icons::pick(icons::SEND_RIGHT)));
            btn_transfer.set_tooltip_text(Some("Seçili öğeleri sunucuya yükle"));
        } else {
            tb.append(&gtk4::Image::from_icon_name(icons::pick(icons::SEND_LEFT)));
            tb.append(&gtk4::Label::new(Some("İndir")));
            btn_transfer.set_tooltip_text(Some("Seçili öğeleri yerel klasöre indir"));
        }
        btn_transfer.set_child(Some(&tb));
        header.append(&btn_transfer);
        root.append(&header);

        // --- toolbar: history, breadcrumb, tools
        let toolbar = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(2).css_classes(["pane-toolbar"]).build();
        let btn_back = widgets::icon_button(icons::BACK, "Geri");
        let btn_fwd = widgets::icon_button(icons::FORWARD, "İleri");
        let btn_up = widgets::icon_button(icons::UP, "Üst klasör (Alt+Yukarı)");
        for b in [&btn_back, &btn_fwd, &btn_up] {
            b.set_sensitive(false);
            toolbar.append(b);
        }
        let path_box = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(0).valign(gtk4::Align::Center).build();
        let crumb_scroll = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::External)
            .vscrollbar_policy(gtk4::PolicyType::Never)
            .propagate_natural_height(true)
            .hexpand(true)
            .valign(gtk4::Align::Center)
            .child(&path_box)
            .css_classes(["breadcrumb"])
            .build();
        toolbar.append(&crumb_scroll);
        let btn_refresh = widgets::icon_button(icons::REFRESH, "Yenile (F5)");
        toolbar.append(&btn_refresh);
        let btn_search = gtk4::ToggleButton::builder()
            .icon_name(icons::pick(icons::SEARCH))
            .tooltip_text("Bu klasörde ara (Ctrl+F)")
            .css_classes(["flat"])
            .valign(gtk4::Align::Center)
            .build();
        toolbar.append(&btn_search);

        // "more" menu
        let more = gtk4::MenuButton::builder()
            .icon_name(icons::pick(icons::MORE))
            .tooltip_text("Diğer")
            .css_classes(["flat"])
            .valign(gtk4::Align::Center)
            .build();
        let more_box = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(2)
            .margin_top(6).margin_bottom(6).margin_start(6).margin_end(6).build();
        let more_pop = gtk4::Popover::builder().child(&more_box).has_arrow(false).build();
        more.set_popover(Some(&more_pop));
        let mi_new = menu_button(icons::FOLDER_NEW, "Yeni klasör", false);
        more_box.append(&mi_new);
        let mi_open_fm = menu_button(icons::OPEN_EXTERNAL, "Dosya yöneticisinde aç", false);
        if local {
            more_box.append(&mi_open_fm);
        }
        more_box.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
        let hidden_check = gtk4::CheckButton::builder().label("Gizli dosyaları göster").margin_start(6).margin_end(6).build();
        more_box.append(&hidden_check);
        toolbar.append(&more);
        root.append(&toolbar);

        let search = gtk4::SearchEntry::builder().placeholder_text("Bu klasörde ara").hexpand(true).build();
        let search_box = gtk4::Box::builder().css_classes(["pane-search"]).build();
        search_box.append(&search);
        let search_rev = gtk4::Revealer::builder().child(&search_box).transition_type(gtk4::RevealerTransitionType::SlideDown).build();
        root.append(&search_rev);

        // --- table
        let store = gtk4::ListStore::new(&[
            glib::Type::STRING, glib::Type::STRING, glib::Type::STRING, glib::Type::STRING,
            glib::Type::STRING, glib::Type::BOOL, glib::Type::STRING, glib::Type::U64, glib::Type::I64,
        ]);
        let tree = gtk4::TreeView::builder()
            .model(&store)
            .headers_visible(true)
            .enable_search(false)
            .css_classes(["data-table"])
            .build();
        tree.selection().set_mode(gtk4::SelectionMode::Multiple);
        let mut cells: Vec<gtk4::CellRenderer> = Vec::new();

        let col_name = gtk4::TreeViewColumn::builder().title("Ad").expand(true).resizable(true).build();
        let pix = gtk4::CellRendererPixbuf::new();
        col_name.pack_start(&pix, false);
        col_name.add_attribute(&pix, "icon-name", C_ICON as i32);
        let name_cell = gtk4::CellRendererText::builder().ellipsize(gtk4::pango::EllipsizeMode::Middle).build();
        col_name.pack_start(&name_cell, true);
        col_name.add_attribute(&name_cell, "text", C_NAME as i32);
        tree.append_column(&col_name);
        cells.push(pix.upcast());
        cells.push(name_cell.upcast());

        let text_col = |title: &str, col: u32, width: i32, xalign: f32, mono: bool| {
            let c = gtk4::TreeViewColumn::builder().title(title).fixed_width(width).resizable(true).build();
            let cell = gtk4::CellRendererText::builder().xalign(xalign).build();
            if mono {
                cell.set_family(Some("monospace"));
            }
            c.pack_start(&cell, true);
            c.add_attribute(&cell, "text", col as i32);
            (c, cell)
        };
        let (col_size, size_cell) = text_col("Boyut", C_SIZE, 84, 1.0, false);
        tree.append_column(&col_size);
        cells.push(size_cell.upcast());
        let (col_date, date_cell) = text_col("Değiştirilme", C_DATE, 128, 0.0, false);
        tree.append_column(&col_date);
        cells.push(date_cell.upcast());
        if !local {
            let (col_perms, perms_cell) = text_col("İzinler", C_PERMS, 96, 0.0, true);
            tree.append_column(&col_perms);
            cells.push(perms_cell.upcast());
        }

        let scrolled = gtk4::ScrolledWindow::builder().vexpand(true).hexpand(true).child(&tree).build();
        let stack = gtk4::Stack::builder().vexpand(true).transition_type(gtk4::StackTransitionType::Crossfade).build();
        stack.add_named(&scrolled, Some("list"));

        let ph = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(8)
            .valign(gtk4::Align::Center).halign(gtk4::Align::Center).margin_start(24).margin_end(24).build();
        let ph_icon = gtk4::Image::from_icon_name(icons::pick(icons::SERVER));
        ph_icon.set_pixel_size(40);
        ph_icon.add_css_class("dim");
        ph.append(&ph_icon);
        ph.append(&gtk4::Label::builder().label("Bağlı değil").css_classes(["heading"]).build());
        ph.append(&gtk4::Label::builder().label("Bir sunucuya bağlanınca dosyaları burada görünür.\nYerel dosyaları buraya sürükleyerek yükleyebilirsiniz.")
            .justify(gtk4::Justification::Center).wrap(true).css_classes(["dim"]).build());
        let placeholder_button = gtk4::Button::builder().label("Sunucu seç").css_classes(["accent"]).halign(gtk4::Align::Center).margin_top(6).build();
        ph.append(&placeholder_button);
        stack.add_named(&ph, Some("placeholder"));
        root.append(&stack);

        let footer = gtk4::Label::builder().xalign(0.0).css_classes(["caption", "dim", "pane-footer"]).build();
        root.append(&footer);

        // Keep the deepest folder of the breadcrumb visible.
        crumb_scroll.hadjustment().connect_changed(|adj| adj.set_value(adj.upper() - adj.page_size()));

        let pane = Rc::new(Self {
            kind,
            root,
            store,
            tree: tree.clone(),
            path_box,
            toolbar: toolbar.clone(),
            search: search.clone(),
            search_rev: search_rev.clone(),
            btn_back: btn_back.clone(),
            btn_fwd: btn_fwd.clone(),
            btn_up: btn_up.clone(),
            btn_transfer: btn_transfer.clone(),
            hidden_check: hidden_check.clone(),
            stack,
            placeholder_button,
            subtitle,
            footer,
            cells,
            current: RefCell::new(String::new()),
            back: RefCell::new(Vec::new()),
            fwd: RefCell::new(Vec::new()),
            items: RefCell::new(Vec::new()),
            show_hidden: Cell::new(false),
            transfer_enabled: Cell::new(local),
            me: RefCell::new(Weak::new()),
            cb,
        });
        *pane.me.borrow_mut() = Rc::downgrade(&pane);
        if !local {
            pane.stack.set_visible_child_name("placeholder");
            pane.toolbar.set_sensitive(false);
        }

        // --- wiring
        let w = Rc::downgrade(&pane);
        btn_back.connect_clicked(move |_| with(&w, |p| p.go_back()));
        let w = Rc::downgrade(&pane);
        btn_fwd.connect_clicked(move |_| with(&w, |p| p.go_forward()));
        let w = Rc::downgrade(&pane);
        btn_up.connect_clicked(move |_| with(&w, |p| p.go_up()));
        let w = Rc::downgrade(&pane);
        btn_refresh.connect_clicked(move |_| with(&w, |p| p.refresh()));
        let w = Rc::downgrade(&pane);
        btn_transfer.connect_clicked(move |_| with(&w, |p| {
            let sel = p.selected_items();
            if !sel.is_empty() {
                (p.cb.transfer)(sel);
            }
        }));

        let (sr, se) = (search_rev.clone(), search.clone());
        btn_search.connect_toggled(move |b| {
            sr.set_reveal_child(b.is_active());
            if b.is_active() {
                se.grab_focus();
            } else {
                se.set_text("");
            }
        });
        let bs = btn_search.clone();
        search.connect_stop_search(move |_| bs.set_active(false));
        let w = Rc::downgrade(&pane);
        search.connect_search_changed(move |_| with(&w, |p| p.populate()));

        let w = Rc::downgrade(&pane);
        hidden_check.connect_toggled(move |c| with(&w, |p| {
            p.show_hidden.set(c.is_active());
            p.populate();
        }));
        let (w, mp) = (Rc::downgrade(&pane), more_pop.clone());
        mi_new.connect_clicked(move |_| {
            mp.popdown();
            with(&w, |p| (p.cb.new_folder)(p.current()));
        });
        let (w, mp) = (Rc::downgrade(&pane), more_pop.clone());
        mi_open_fm.connect_clicked(move |_| {
            mp.popdown();
            with(&w, |p| {
                let uri = gio::File::for_path(p.current()).uri();
                let _ = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE);
            });
        });

        let w = Rc::downgrade(&pane);
        tree.selection().connect_changed(move |_| with(&w, |p| p.update_footer()));

        let w = Rc::downgrade(&pane);
        tree.connect_row_activated(move |_, path, _| with(&w, |p| {
            if let Some(item) = p.item_at(path) {
                p.activate(item);
            }
        }));

        pane.install_context_menu();
        pane.install_keys();
        pane.install_dnd();
        pane
    }

    // ------------------------------------------------------------ state

    pub fn current(&self) -> String {
        self.current.borrow().clone()
    }

    pub fn set_subtitle(&self, text: &str) {
        self.subtitle.set_text(text);
        self.subtitle.set_tooltip_text(Some(text));
    }

    pub fn set_show_hidden(&self, on: bool) {
        self.hidden_check.set_active(on);
    }

    /// Remote pane: whether a server is connected. Local pane: whether
    /// uploads are possible.
    pub fn set_transfer_enabled(&self, on: bool) {
        self.transfer_enabled.set(on);
        self.update_footer();
    }

    pub fn set_connected(&self, connected: bool) {
        self.stack.set_visible_child_name(if connected { "list" } else { "placeholder" });
        self.toolbar.set_sensitive(connected);
        if !connected {
            self.store.clear();
            self.items.borrow_mut().clear();
            self.current.borrow_mut().clear();
            self.reset_history();
            while let Some(c) = self.path_box.first_child() {
                self.path_box.remove(&c);
            }
            self.btn_up.set_sensitive(false);
        }
        self.set_transfer_enabled(connected);
    }

    pub fn reset_history(&self) {
        self.back.borrow_mut().clear();
        self.fwd.borrow_mut().clear();
        self.search.set_text("");
    }

    pub fn set_compact(&self, compact: bool) {
        let pad = if compact { 1 } else { 5 };
        for c in &self.cells {
            c.set_padding(4, pad);
        }
        self.tree.columns_autosize();
    }

    pub fn set_items(&self, path: &str, items: Vec<FileItem>) {
        let changed_dir = *self.current.borrow() != path;
        *self.current.borrow_mut() = path.to_string();
        *self.items.borrow_mut() = items;
        self.btn_back.set_sensitive(!self.back.borrow().is_empty());
        self.btn_fwd.set_sensitive(!self.fwd.borrow().is_empty());
        self.btn_up.set_sensitive(path != "/" && !path.is_empty());
        if changed_dir {
            self.search.set_text("");
        }
        self.update_breadcrumbs(path);
        self.populate();
    }

    // ------------------------------------------------------- navigation

    pub fn go(&self, path: String) {
        let cur = self.current();
        if cur != path && !cur.is_empty() {
            self.back.borrow_mut().push(cur);
            self.fwd.borrow_mut().clear();
        }
        (self.cb.navigate)(path);
    }

    fn go_back(&self) {
        let prev = self.back.borrow_mut().pop();
        if let Some(prev) = prev {
            self.fwd.borrow_mut().push(self.current());
            (self.cb.navigate)(prev);
        }
    }

    fn go_forward(&self) {
        let next = self.fwd.borrow_mut().pop();
        if let Some(next) = next {
            self.back.borrow_mut().push(self.current());
            (self.cb.navigate)(next);
        }
    }

    fn go_up(&self) {
        let cur = self.current();
        if cur != "/" && !cur.is_empty() {
            self.go(parent_path(&cur));
        }
    }

    pub fn refresh(&self) {
        let cur = self.current();
        if !cur.is_empty() {
            (self.cb.navigate)(cur);
        }
    }

    fn activate(&self, item: FileItem) {
        if item.name == ".." {
            self.go_up();
        } else if item.is_dir {
            self.go(item.path);
        } else {
            (self.cb.open)(item);
        }
    }

    // ------------------------------------------------------------ table

    fn item_at(&self, path: &gtk4::TreePath) -> Option<FileItem> {
        let iter = self.store.iter(path)?;
        Some(FileItem {
            name: self.store.get(&iter, C_NAME as i32),
            is_dir: self.store.get(&iter, C_DIR as i32),
            size: self.store.get(&iter, C_RAW as i32),
            modified_time: self.store.get(&iter, C_MTIME as i32),
            permissions: self.store.get(&iter, C_PERMS as i32),
            path: self.store.get(&iter, C_PATH as i32),
        })
    }

    pub fn items_named(&self, name: &str) -> Vec<FileItem> {
        self.items.borrow().iter().filter(|i| i.name == name).cloned().collect()
    }

    pub fn selected_items(&self) -> Vec<FileItem> {
        let (paths, _) = self.tree.selection().selected_rows();
        paths.iter().filter_map(|p| self.item_at(p)).filter(|i| i.name != "..").collect()
    }

    /// Tree path under widget coordinates (x, y).
    fn path_at(&self, x: f64, y: f64) -> Option<gtk4::TreePath> {
        let (bx, by) = self.tree.convert_widget_to_bin_window_coords(x as i32, y as i32);
        self.tree.path_at_pos(bx, by).and_then(|(p, _, _, _)| p)
    }

    /// Selects the row under the pointer unless it is already part of the selection.
    fn select_under(&self, x: f64, y: f64) -> Option<gtk4::TreePath> {
        let path = self.path_at(x, y)?;
        let sel = self.tree.selection();
        if !sel.path_is_selected(&path) {
            sel.unselect_all();
            sel.select_path(&path);
        }
        Some(path)
    }

    pub fn populate(&self) {
        self.store.clear();
        let cur = self.current();
        if cur != "/" && !cur.is_empty() {
            self.store.insert_with_values(None, &[
                (C_NAME, &".."), (C_SIZE, &""), (C_PERMS, &""), (C_DATE, &""),
                (C_ICON, &icons::pick(icons::UP)), (C_DIR, &true), (C_PATH, &parent_path(&cur)),
                (C_RAW, &0u64), (C_MTIME, &0i64),
            ]);
        }
        let query = self.search.text().to_lowercase();
        let show_hidden = self.show_hidden.get();
        let mut items: Vec<FileItem> = self
            .items
            .borrow()
            .iter()
            .filter(|it| show_hidden || !it.name.starts_with('.'))
            .filter(|it| query.is_empty() || it.name.to_lowercase().contains(&query))
            .cloned()
            .collect();
        items.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        for it in &items {
            let size = if it.is_dir { "—".to_string() } else { format_size(it.size) };
            let icon = if it.is_dir { icons::pick(icons::FOLDER) } else { file_icon(&it.name) };
            let date = chrono::DateTime::from_timestamp(it.modified_time, 0)
                .filter(|_| it.modified_time > 0)
                .map(|dt| dt.with_timezone(&chrono::Local).format("%d.%m.%Y %H:%M").to_string())
                .unwrap_or_default();
            self.store.insert_with_values(None, &[
                (C_NAME, &it.name), (C_SIZE, &size), (C_PERMS, &it.permissions), (C_DATE, &date),
                (C_ICON, &icon), (C_DIR, &it.is_dir), (C_PATH, &it.path), (C_RAW, &it.size), (C_MTIME, &it.modified_time),
            ]);
        }
        self.update_footer();
    }

    fn update_footer(&self) {
        let total = self.items.borrow().iter().filter(|i| self.show_hidden.get() || !i.name.starts_with('.')).count();
        let sel = self.selected_items();
        let mut text = format!("{} öğe", total);
        if !sel.is_empty() {
            let bytes: u64 = sel.iter().filter(|i| !i.is_dir).map(|i| i.size).sum();
            text.push_str(&format!(" · {} seçili", sel.len()));
            if bytes > 0 {
                text.push_str(&format!(" ({})", format_size(bytes)));
            }
        }
        if self.current().is_empty() {
            text.clear();
        }
        self.footer.set_text(&text);
        self.btn_transfer.set_sensitive(self.transfer_enabled.get() && !sel.is_empty());
    }

    fn update_breadcrumbs(&self, path: &str) {
        while let Some(c) = self.path_box.first_child() {
            self.path_box.remove(&c);
        }
        let home = if self.kind == PaneKind::Local {
            dirs::home_dir().map(|h| h.to_string_lossy().to_string())
        } else {
            None
        };
        // Local paths under $HOME start at a "home" crumb.
        let (root_path, root_icon, root_label, rest) = match &home {
            Some(h) if path == h || path.starts_with(&format!("{}/", h)) => {
                (h.clone(), icons::HOME, "Ev", path[h.len()..].trim_matches('/').to_string())
            }
            _ => ("/".to_string(), if self.kind == PaneKind::Local { icons::COMPUTER } else { icons::SERVER }, "/", path.trim_matches('/').to_string()),
        };

        let crumb = |label_widget: gtk4::Widget, target: String, last: bool| {
            let b = gtk4::Button::builder().css_classes(["flat", "crumb"]).child(&label_widget).build();
            if last {
                b.add_css_class("current");
            }
            let me = self.me.borrow().clone();
            let cur = path.to_string();
            b.connect_clicked(move |_| {
                if target != cur {
                    with(&me, |p| p.go(target.clone()));
                }
            });
            b
        };

        let root_content = widgets::icon_label(root_icon, root_label);
        self.path_box.append(&crumb(root_content.upcast(), root_path.clone(), rest.is_empty()));
        let mut acc = root_path.trim_end_matches('/').to_string();
        let parts: Vec<&str> = if rest.is_empty() { Vec::new() } else { rest.split('/').collect() };
        for (i, part) in parts.iter().enumerate() {
            acc.push('/');
            acc.push_str(part);
            let sep = gtk4::Image::from_icon_name(icons::pick(icons::SEPARATOR));
            sep.set_pixel_size(10);
            sep.add_css_class("dim");
            self.path_box.append(&sep);
            let lbl = gtk4::Label::new(Some(part));
            self.path_box.append(&crumb(lbl.upcast(), acc.clone(), i + 1 == parts.len()));
        }
    }

    // ------------------------------------------------------- interaction

    fn install_context_menu(self: &Rc<Self>) {
        let gesture = gtk4::GestureClick::builder().button(3).build();
        let w = Rc::downgrade(self);
        gesture.connect_pressed(move |g, _, x, y| with(&w, |p| {
            g.set_state(gtk4::EventSequenceState::Claimed);
            let on_row = p.select_under(x, y).is_some();
            if !on_row {
                p.tree.selection().unselect_all();
            }
            p.show_menu(x, y);
        }));
        self.tree.add_controller(gesture);
    }

    fn show_menu(self: &Rc<Self>, x: f64, y: f64) {
        let local = self.kind == PaneKind::Local;
        let pop = gtk4::Popover::builder().has_arrow(false).build();
        pop.set_parent(&self.tree);
        pop.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        let menu = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(2)
            .margin_top(6).margin_bottom(6).margin_start(6).margin_end(6).width_request(210).build();
        pop.set_child(Some(&menu));
        pop.connect_closed(|p| {
            let p = p.clone();
            glib::idle_add_local_once(move || p.unparent());
        });

        let add = |icon: &[&'static str], label: &str, destructive: bool, f: Box<dyn Fn()>| {
            let b = menu_button(icon, label, destructive);
            let pc = pop.clone();
            b.connect_clicked(move |_| {
                pc.popdown();
                f();
            });
            menu.append(&b);
        };

        let sel = self.selected_items();
        if !sel.is_empty() {
            if sel.len() == 1 {
                let item = sel[0].clone();
                let w = Rc::downgrade(self);
                let label = if item.is_dir { "Aç" } else if local { "Varsayılan uygulamayla aç" } else { "Aç (indir)" };
                add(if item.is_dir { icons::FOLDER_OPEN } else { icons::OPEN_EXTERNAL }, label, false, Box::new(move || with(&w, |p| p.activate(item.clone()))));
            }
            if self.transfer_enabled.get() {
                let w = Rc::downgrade(self);
                let items = sel.clone();
                let (icon, label) = if local { (icons::UPLOAD, "Sunucuya yükle") } else { (icons::DOWNLOAD, "Yerel klasöre indir") };
                add(icon, label, false, Box::new(move || with(&w, |p| (p.cb.transfer)(items.clone()))));
            }
            if sel.len() == 1 {
                let w = Rc::downgrade(self);
                let item = sel[0].clone();
                add(icons::RENAME, "Yeniden adlandır  (F2)", false, Box::new(move || with(&w, |p| (p.cb.rename)(item.clone()))));
            }
            if local && sel.len() == 1 {
                let path = sel[0].path.clone();
                add(icons::COPY, "Yolu kopyala", false, Box::new(move || {
                    if let Some(d) = gtk4::gdk::Display::default() {
                        d.clipboard().set_text(&path);
                    }
                }));
            }
            menu.append(&gtk4::Separator::new(gtk4::Orientation::Horizontal));
            let w = Rc::downgrade(self);
            let items = sel.clone();
            add(icons::DELETE, if local { "Çöp kutusuna taşı" } else { "Sil" }, true, Box::new(move || with(&w, |p| (p.cb.delete)(items.clone()))));
        } else {
            let w = Rc::downgrade(self);
            add(icons::FOLDER_NEW, "Yeni klasör", false, Box::new(move || with(&w, |p| (p.cb.new_folder)(p.current()))));
            let w = Rc::downgrade(self);
            add(icons::REFRESH, "Yenile", false, Box::new(move || with(&w, |p| p.refresh())));
            if local {
                let w = Rc::downgrade(self);
                add(icons::OPEN_EXTERNAL, "Dosya yöneticisinde aç", false, Box::new(move || with(&w, |p| {
                    let uri = gio::File::for_path(p.current()).uri();
                    let _ = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE);
                })));
            }
        }
        pop.popup();
    }

    fn install_keys(self: &Rc<Self>) {
        let keys = gtk4::EventControllerKey::new();
        let w = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, mods| {
            let Some(p) = w.upgrade() else { return glib::Propagation::Proceed };
            use gtk4::gdk::Key;
            let ctrl = mods.contains(gtk4::gdk::ModifierType::CONTROL_MASK);
            let alt = mods.contains(gtk4::gdk::ModifierType::ALT_MASK);
            let in_search = p.search.has_focus() || p.search.focus_child().is_some();
            if key == Key::F5 || (ctrl && key == Key::r) {
                p.refresh();
            } else if ctrl && key == Key::f {
                p.search_rev.set_reveal_child(true);
                p.search.grab_focus();
            } else if (alt && key == Key::Up) || (key == Key::BackSpace && !in_search) {
                p.go_up();
            } else if alt && key == Key::Left {
                p.go_back();
            } else if alt && key == Key::Right {
                p.go_forward();
            } else if key == Key::Delete && !in_search {
                let sel = p.selected_items();
                if sel.is_empty() {
                    return glib::Propagation::Proceed;
                }
                (p.cb.delete)(sel);
            } else if key == Key::F2 {
                let sel = p.selected_items();
                if sel.len() != 1 {
                    return glib::Propagation::Proceed;
                }
                (p.cb.rename)(sel[0].clone());
            } else {
                return glib::Propagation::Proceed;
            }
            glib::Propagation::Stop
        });
        self.root.add_controller(keys);
    }

    fn install_dnd(self: &Rc<Self>) {
        // Drag rows out.
        let source = gtk4::DragSource::builder().actions(gtk4::gdk::DragAction::COPY).build();
        let w = Rc::downgrade(self);
        source.connect_prepare(move |_, x, y| {
            let p = w.upgrade()?;
            p.select_under(x, y)?;
            let items = p.selected_items();
            if items.is_empty() {
                return None;
            }
            DRAGGED.with(|d| *d.borrow_mut() = Some((p.kind, items)));
            Some(gtk4::gdk::ContentProvider::for_value(&DRAG_MARKER.to_value()))
        });
        source.connect_drag_begin(|_, drag| {
            let n = DRAGGED.with(|d| d.borrow().as_ref().map(|(_, i)| i.clone()).unwrap_or_default());
            let text = match n.as_slice() {
                [one] => one.name.clone(),
                many => format!("{} öğe", many.len()),
            };
            let chip = gtk4::Box::builder().css_classes(["drag-chip"]).spacing(6).build();
            let icon = if n.len() == 1 && n[0].is_dir { icons::FOLDER } else { icons::FILE };
            chip.append(&gtk4::Image::from_icon_name(icons::pick(icon)));
            chip.append(&gtk4::Label::new(Some(&text)));
            gtk4::DragIcon::for_drag(drag).set_child(Some(&chip));
        });
        source.connect_drag_end(|_, _, _| {
            // Clear after the drop handler (same main-loop turn) has run.
            glib::idle_add_local_once(|| DRAGGED.with(|d| d.borrow_mut().take()).map(|_| ()).unwrap_or(()));
        });
        self.tree.add_controller(source);

        // Accept drops.
        let target = gtk4::DropTarget::new(glib::Type::INVALID, gtk4::gdk::DragAction::COPY);
        let mut types = vec![String::static_type()];
        if self.kind == PaneKind::Remote {
            types.push(gtk4::gdk::FileList::static_type());
        }
        target.set_types(&types);
        let w = Rc::downgrade(self);
        target.connect_accept(move |_, drop| {
            let Some(p) = w.upgrade() else { return false };
            if p.current().is_empty() && p.stack.visible_child_name().as_deref() != Some("list") {
                return false;
            }
            let formats = drop.formats();
            if formats.contains_type(gtk4::gdk::FileList::static_type()) {
                return p.kind == PaneKind::Remote;
            }
            // Only rows from the *other* pane.
            DRAGGED.with(|d| d.borrow().as_ref().map(|(k, _)| *k != p.kind).unwrap_or(false))
        });
        let w = Rc::downgrade(self);
        target.connect_enter(move |_, _, _| {
            with(&w, |p| p.root.add_css_class("drop-target"));
            gtk4::gdk::DragAction::COPY
        });
        let w = Rc::downgrade(self);
        target.connect_leave(move |_| with(&w, |p| p.root.remove_css_class("drop-target")));
        let w = Rc::downgrade(self);
        target.connect_drop(move |t, value, x, y| {
            let Some(p) = w.upgrade() else { return false };
            p.root.remove_css_class("drop-target");
            // Dropped on a folder row: into that folder.
            let widget = t.widget();
            let mut dir = p.current();
            if widget.as_ref() == Some(p.tree.upcast_ref()) {
                if let Some(item) = p.path_at(x, y).and_then(|tp| p.item_at(&tp)) {
                    if item.is_dir && item.name != ".." {
                        dir = item.path;
                    }
                }
            }
            if dir.is_empty() {
                return false;
            }
            if let Ok(files) = value.get::<gtk4::gdk::FileList>() {
                let paths: Vec<PathBuf> = files.files().iter().filter_map(|f| f.path()).collect();
                if paths.is_empty() {
                    return false;
                }
                (p.cb.dropped)(DropSource::Files(paths), dir);
                return true;
            }
            if value.get::<String>().ok().as_deref() != Some(DRAG_MARKER) {
                return false;
            }
            let Some((kind, items)) = DRAGGED.with(|d| d.borrow_mut().take()) else { return false };
            if kind == p.kind {
                return false;
            }
            (p.cb.dropped)(DropSource::Pane(kind, items), dir);
            true
        });
        self.tree.add_controller(target);
    }
}

fn with(w: &Weak<FilePane>, f: impl FnOnce(&Rc<FilePane>)) {
    if let Some(p) = w.upgrade() {
        f(&p);
    }
}

fn menu_button(icon: &[&'static str], label: &str, destructive: bool) -> gtk4::Button {
    let b = gtk4::Button::builder().css_classes(["flat", "menu-item"]).build();
    if destructive {
        b.add_css_class("destructive");
    }
    let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
    row.append(&gtk4::Image::from_icon_name(icons::pick(icon)));
    row.append(&gtk4::Label::builder().label(label).xalign(0.0).hexpand(true).build());
    b.set_child(Some(&row));
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_helpers() {
        assert_eq!(parent_path("/var/www/"), "/var");
        assert_eq!(parent_path("/var"), "/");
        assert_eq!(join_path("/", "a"), "/a");
        assert_eq!(join_path("/srv/", "a"), "/srv/a");
    }
}
