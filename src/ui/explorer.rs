//! One side of the dual-pane file browser. The same widget shows the local
//! computer ("Yerel") and the connected server ("Uzak"); the owner supplies
//! callbacks for listing, transfers and file operations.
//!
//! Drag and drop: rows can be dragged to the other pane (upload/download),
//! onto a folder row (into that folder), and files from the desktop's file
//! manager can be dropped onto the remote pane.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use glib::BoxedAnyObject;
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

pub struct FilePane {
    pub kind: PaneKind,
    pub root: gtk4::Box,
    model: gio::ListStore,
    selection: gtk4::MultiSelection,
    view: gtk4::ColumnView,
    path_box: gtk4::Box,
    toolbar: gtk4::Box,
    date_col: gtk4::ColumnViewColumn,
    crumb_scroll: gtk4::ScrolledWindow,
    search: gtk4::SearchEntry,
    search_rev: gtk4::Revealer,
    btn_back: gtk4::Button,
    btn_fwd: gtk4::Button,
    btn_up: gtk4::Button,
    btn_transfer: gtk4::Button,
    hidden_switch: gtk4::Switch,
    stack: gtk4::Stack,
    pub placeholder_button: gtk4::Button,
    subtitle: gtk4::Label,
    footer: gtk4::Label,
    current: RefCell<String>,
    back: RefCell<Vec<String>>,
    fwd: RefCell<Vec<String>>,
    items: RefCell<Vec<FileItem>>,
    show_hidden: Cell<bool>,
    transfer_enabled: Cell<bool>,
    me: RefCell<Weak<FilePane>>,
    select_mode: Rc<Cell<bool>>,
    check_revealers: Rc<RefCell<Vec<glib::WeakRef<gtk4::Revealer>>>>,
    btn_select: gtk4::ToggleButton,
    selbar_rev: gtk4::Revealer,
    sel_count: gtk4::Label,
    /// Selection before a press in selection mode (restored + toggled on click).
    sel_before: RefCell<Option<gtk4::Bitset>>,
    drop_rev: gtk4::Revealer,
    drop_label: gtk4::Label,
    drop_row: RefCell<Option<gtk4::Widget>>,
    /// When a folder was last opened by a single click.
    last_open: Cell<Option<std::time::Instant>>,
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
        let btn_select = gtk4::ToggleButton::builder()
            .icon_name(icons::pick(icons::SELECT))
            .tooltip_text("Çoklu seçim modu (Esc ile çık) — Ctrl+tık her zaman çalışır")
            .css_classes(["flat"])
            .valign(gtk4::Align::Center)
            .build();
        toolbar.append(&btn_select);

        // "more" menu
        let more = gtk4::MenuButton::builder()
            .icon_name(icons::pick(icons::MORE))
            .tooltip_text("Diğer")
            .css_classes(["flat"])
            .valign(gtk4::Align::Center)
            .build();
        let more_menu = Menu::new();
        more.set_popover(Some(&more_menu.pop));
        let hidden_switch = gtk4::Switch::builder().valign(gtk4::Align::Center).build();
        let more_me: Rc<RefCell<Weak<FilePane>>> = Rc::new(RefCell::new(Weak::new()));
        {
            let me = Rc::clone(&more_me);
            let m = Rc::clone(&me);
            more_menu.item(icons::FOLDER_NEW, "Yeni klasör", None, false, move || with(&m.borrow(), |p| (p.cb.new_folder)(p.current())));
            let m = Rc::clone(&me);
            more_menu.item(icons::REFRESH, "Yenile", Some("F5"), false, move || with(&m.borrow(), |p| p.refresh()));
            if local {
                let m = Rc::clone(&me);
                more_menu.item(icons::OPEN_EXTERNAL, "Dosya yöneticisinde aç", None, false, move || with(&m.borrow(), |p| open_in_file_manager(&p.current())));
            }
            more_menu.separator();
            more_menu.switch_row(icons::SHOW_HIDDEN, "Gizli dosyalar", &hidden_switch);
        }
        toolbar.append(&more);
        root.append(&toolbar);

        let search = gtk4::SearchEntry::builder().placeholder_text("Bu klasörde ara").hexpand(true).build();
        let search_box = gtk4::Box::builder().css_classes(["pane-search"]).build();
        search_box.append(&search);
        let search_rev = gtk4::Revealer::builder().child(&search_box).transition_type(gtk4::RevealerTransitionType::SlideDown).build();
        root.append(&search_rev);

        // Selection-mode bar
        let selbar = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(6).css_classes(["selection-bar"]).build();
        let sel_count = gtk4::Label::builder().label("Seçim yok").xalign(0.0).hexpand(true).css_classes(["heading"]).build();
        selbar.append(&sel_count);
        let sb_all = gtk4::Button::builder().label("Tümü").css_classes(["flat", "small-btn"]).build();
        let sb_transfer = gtk4::Button::builder().label(if local { "Yükle" } else { "İndir" }).css_classes(["soft", "small-btn"]).build();
        let sb_delete = gtk4::Button::builder().label("Sil").css_classes(["danger", "small-btn"]).build();
        let sb_done = gtk4::Button::builder().label("Bitti").css_classes(["accent", "small-btn"]).build();
        for b in [&sb_all, &sb_transfer, &sb_delete, &sb_done] {
            selbar.append(b);
        }
        let selbar_rev = gtk4::Revealer::builder().child(&selbar).transition_type(gtk4::RevealerTransitionType::SlideDown).transition_duration(200).build();
        root.append(&selbar_rev);

        // --- table (GtkColumnView: one widget per row, so rows can be
        // rounded, animated and carry a click-to-select check)
        let model = gio::ListStore::new::<BoxedAnyObject>();
        // Filled in once the pane exists; cell drag handles reach it through this.
        let pane_slot: Rc<RefCell<Weak<FilePane>>> = Rc::new(RefCell::new(Weak::new()));
        let selection = gtk4::MultiSelection::new(Some(model.clone()));
        let view = gtk4::ColumnView::builder()
            .model(&selection)
            .show_row_separators(false)
            .show_column_separators(false)
            .enable_rubberband(true)
            .reorderable(false)
            .css_classes(["file-table"])
            .build();

        // Name column: select-circle + icon + name
        let name_factory = gtk4::SignalListItemFactory::new();
        let sel_c = selection.clone();
        let slot = Rc::clone(&pane_slot);
        let select_mode = Rc::new(Cell::new(false));
        let check_revealers: Rc<RefCell<Vec<glib::WeakRef<gtk4::Revealer>>>> = Rc::new(RefCell::new(Vec::new()));
        let (mode_c, checks_c) = (Rc::clone(&select_mode), Rc::clone(&check_revealers));
        name_factory.connect_setup(move |_, obj| {
            let li = obj.downcast_ref::<gtk4::ListItem>().expect("ListItem");
            let row = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(10).css_classes(["name-cell"]).build();
            let check = gtk4::CheckButton::builder().css_classes(["row-check"]).valign(gtk4::Align::Center).tooltip_text("Seç").build();
            // Shown only in selection mode, sliding in.
            let check_rev = gtk4::Revealer::builder()
                .child(&check)
                .transition_type(gtk4::RevealerTransitionType::SlideRight)
                .transition_duration(180)
                .reveal_child(mode_c.get())
                .valign(gtk4::Align::Center)
                .build();
            checks_c.borrow_mut().push(check_rev.downgrade());
            let img = gtk4::Image::new();
            img.set_pixel_size(18);
            img.add_css_class("file-icon");
            let lbl = gtk4::Label::builder().xalign(0.0).hexpand(true).ellipsize(gtk4::pango::EllipsizeMode::Middle).build();
            row.append(&check_rev);
            row.append(&img);
            row.append(&lbl);
            li.set_child(Some(&row));
            attach_row_drag(&row, li, &slot);
            // Click-to-select: the circle adds/removes this row without
            // touching the rest of the selection.
            let guard = Rc::new(Cell::new(false));
            let (g, liw, sel) = (Rc::clone(&guard), li.downgrade(), sel_c.clone());
            check.connect_toggled(move |c| {
                if g.get() {
                    return;
                }
                if let Some(li) = liw.upgrade() {
                    let pos = li.position();
                    if c.is_active() {
                        sel.select_item(pos, false);
                    } else {
                        sel.unselect_item(pos);
                    }
                }
            });
            let (g, c) = (Rc::clone(&guard), check.clone());
            li.connect_selected_notify(move |li| {
                g.set(true);
                c.set_active(li.is_selected());
                g.set(false);
                if let Some(row) = c.parent().and_then(|r| r.parent()) {
                    if li.is_selected() { row.add_css_class("selected"); } else { row.remove_css_class("selected"); }
                }
            });
        });
        name_factory.connect_bind(|_, obj| {
            let li = obj.downcast_ref::<gtk4::ListItem>().expect("ListItem");
            let Some(it) = li.item().and_downcast::<BoxedAnyObject>() else { return };
            let it = it.borrow::<FileItem>();
            let row = li.child().and_downcast::<gtk4::Box>().expect("row");
            row.set_widget_name(&format!("pos:{}", li.position()));
            let check_rev = row.first_child().and_downcast::<gtk4::Revealer>().expect("check revealer");
            let check = check_rev.child().and_downcast::<gtk4::CheckButton>().expect("check");
            let img = check_rev.next_sibling().and_downcast::<gtk4::Image>().expect("img");
            let lbl = img.next_sibling().and_downcast::<gtk4::Label>().expect("lbl");
            let up = it.name == "..";
            check.set_opacity(if up { 0.0 } else { 1.0 });
            check.set_sensitive(!up);
            check.set_active(li.is_selected());
            if up {
                img.set_icon_name(Some(icons::pick(icons::UP)));
            } else {
                crate::ui::file_icons::apply(&img, &it.name, it.is_dir);
            }
            lbl.set_text(if up { "Üst klasör" } else { &it.name });
            if up { lbl.add_css_class("dim"); } else { lbl.remove_css_class("dim"); }
        });
        let col_name = gtk4::ColumnViewColumn::builder().title("Ad").factory(&name_factory).expand(true).resizable(true).build();
        view.append_column(&col_name);

        let text_col = |title: &str, width: i32, xalign: f32, classes: &'static [&'static str], text: fn(&FileItem) -> String| {
            let f = gtk4::SignalListItemFactory::new();
            let slot = Rc::clone(&pane_slot);
            f.connect_setup(move |_, obj| {
                let li = obj.downcast_ref::<gtk4::ListItem>().expect("ListItem");
                let l = gtk4::Label::builder().xalign(xalign).hexpand(true).css_classes(classes.to_vec()).build();
                attach_row_drag(&l, li, &slot);
                li.set_child(Some(&l));
            });
            f.connect_bind(move |_, obj| {
                let li = obj.downcast_ref::<gtk4::ListItem>().expect("ListItem");
                let Some(it) = li.item().and_downcast::<BoxedAnyObject>() else { return };
                let it = it.borrow::<FileItem>();
                if let Some(l) = li.child().and_downcast::<gtk4::Label>() {
                    l.set_text(&if it.name == ".." { String::new() } else { text(&it) });
                }
            });
            gtk4::ColumnViewColumn::builder().title(title).factory(&f).fixed_width(width).resizable(true).build()
        };
        view.append_column(&text_col("Boyut", 72, 1.0, &["dim", "numeric"], |it| if it.is_dir { "—".into() } else { format_size(it.size) }));
        let date_col = text_col("Değiştirilme", 118, 0.0, &["dim", "numeric"], |it| {
            chrono::DateTime::from_timestamp(it.modified_time, 0)
                .filter(|_| it.modified_time > 0)
                .map(|dt| {
                    let fmt = match crate::settings::get().date_format.as_str() {
                        "long" => "%d.%m.%Y %H:%M",
                        "iso" => "%Y-%m-%d %H:%M",
                        _ => "%d.%m.%y %H:%M",
                    };
                    dt.with_timezone(&chrono::Local).format(fmt).to_string()
                })
                .unwrap_or_default()
        });
        view.append_column(&date_col);
        if !local {
            view.append_column(&text_col("İzinler", 106, 0.0, &["dim", "mono"], |it| it.permissions.clone()));
        }

        let scrolled = gtk4::ScrolledWindow::builder().vexpand(true).hexpand(true).child(&view).build();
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
        let drop_label = gtk4::Label::new(None);
        let drop_hint = gtk4::Box::builder().css_classes(["drop-hint"]).spacing(8).build();
        let drop_icon = gtk4::Image::from_icon_name(icons::pick(if local { icons::DOWNLOAD } else { icons::UPLOAD }));
        drop_hint.append(&drop_icon);
        drop_hint.append(&drop_label);
        let drop_rev = gtk4::Revealer::builder()
            .child(&drop_hint)
            .transition_type(gtk4::RevealerTransitionType::Crossfade)
            .transition_duration(160)
            .halign(gtk4::Align::Center)
            .valign(gtk4::Align::End)
            .margin_bottom(12)
            .can_target(false)
            .build();
        let stack_overlay = gtk4::Overlay::builder().child(&stack).vexpand(true).build();
        stack_overlay.add_overlay(&drop_rev);
        root.append(&stack_overlay);

        let footer = gtk4::Label::builder().xalign(0.0).css_classes(["caption", "dim", "pane-footer"]).build();
        root.append(&footer);

        // Keep the deepest folder of the breadcrumb visible.

        let pane = Rc::new(Self {
            kind,
            root,
            model,
            selection: selection.clone(),
            view: view.clone(),
            path_box,
            toolbar: toolbar.clone(),
            date_col: date_col.clone(),
            crumb_scroll: crumb_scroll.clone(),
            search: search.clone(),
            search_rev: search_rev.clone(),
            btn_back: btn_back.clone(),
            btn_fwd: btn_fwd.clone(),
            btn_up: btn_up.clone(),
            btn_transfer: btn_transfer.clone(),
            hidden_switch: hidden_switch.clone(),
            stack,
            placeholder_button,
            subtitle,
            footer,
            current: RefCell::new(String::new()),
            back: RefCell::new(Vec::new()),
            fwd: RefCell::new(Vec::new()),
            items: RefCell::new(Vec::new()),
            show_hidden: Cell::new(false),
            transfer_enabled: Cell::new(local),
            me: RefCell::new(Weak::new()),
            select_mode,
            check_revealers,
            btn_select: btn_select.clone(),
            selbar_rev,
            sel_count,
            sel_before: RefCell::new(None),
            drop_rev,
            drop_label,
            drop_row: RefCell::new(None),
            last_open: Cell::new(None),
            cb,
        });
        *pane.me.borrow_mut() = Rc::downgrade(&pane);
        *pane_slot.borrow_mut() = Rc::downgrade(&pane);
        *more_me.borrow_mut() = Rc::downgrade(&pane);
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
        btn_select.connect_toggled(move |b| with(&w, |p| p.set_select_mode(b.is_active())));
        let w = Rc::downgrade(&pane);
        sb_all.connect_clicked(move |_| with(&w, |p| {
            p.selection.select_all();
            // ".." is never part of a selection.
            if p.item(0).map(|i| i.name == "..").unwrap_or(false) {
                p.selection.unselect_item(0);
            }
        }));
        let w = Rc::downgrade(&pane);
        sb_transfer.connect_clicked(move |_| with(&w, |p| {
            let sel = p.selected_items();
            if !sel.is_empty() && p.transfer_enabled.get() {
                (p.cb.transfer)(sel);
            }
        }));
        let w = Rc::downgrade(&pane);
        sb_delete.connect_clicked(move |_| with(&w, |p| {
            let sel = p.selected_items();
            if !sel.is_empty() {
                (p.cb.delete)(sel);
            }
        }));
        let w = Rc::downgrade(&pane);
        sb_done.connect_clicked(move |_| with(&w, |p| p.btn_select.set_active(false)));

        let w = Rc::downgrade(&pane);
        hidden_switch.connect_active_notify(move |c| with(&w, |p| {
            p.show_hidden.set(c.is_active());
            p.populate();
        }));

        let w = Rc::downgrade(&pane);
        selection.connect_selection_changed(move |_, _, _| with(&w, |p| p.update_footer()));

        // One click opens folders; Ctrl/Shift+click and the row circle select.
        // Files are selected by a click and opened by a double click.
        // A legacy controller sees raw button events without taking part in
        // gesture claiming, so the rows' own selection and drag-and-drop keep
        // working untouched.
        let raw = gtk4::EventControllerLegacy::new();
        raw.set_propagation_phase(gtk4::PropagationPhase::Capture);
        let press: Rc<Cell<Option<(f64, f64)>>> = Rc::new(Cell::new(None));
        let w = Rc::downgrade(&pane);
        raw.connect_event(move |ctrl, event| {
            let Some(p) = w.upgrade() else { return glib::Propagation::Proceed };
            let Some((x, y)) = event_point(ctrl, event) else { return glib::Propagation::Proceed };
            let primary = event.downcast_ref::<gtk4::gdk::ButtonEvent>().map(|b| b.button() == 1).unwrap_or(false);
            if !primary {
                return glib::Propagation::Proceed;
            }
            match event.event_type() {
                gtk4::gdk::EventType::ButtonPress if p.select_mode.get() => {
                    // Remember the selection; the row's own handler will make it
                    // exclusive, and a click restores it with this row toggled.
                    *p.sel_before.borrow_mut() = Some(p.selection.selection().copy());
                    press.set(Some((x, y)));
                }
                gtk4::gdk::EventType::ButtonRelease if p.select_mode.get() => {
                    if let (Some((px, py)), Some(before)) = (press.take(), p.sel_before.borrow_mut().take()) {
                        if (px - x).abs() < 5.0 && (py - y).abs() < 5.0 && !p.on_row_check(x, y) {
                            if let Some(pos) = p.pos_at(x, y) {
                                let pane = Rc::clone(&p);
                                glib::idle_add_local_once(move || pane.toggle_from(&before, pos));
                            }
                        }
                    }
                }
                gtk4::gdk::EventType::ButtonPress => {
                    let mods = event.modifier_state();
                    let plain = !mods.intersects(gtk4::gdk::ModifierType::CONTROL_MASK | gtk4::gdk::ModifierType::SHIFT_MASK);
                    // Second press of a double click on the folder we just opened: ignore.
                    let recent = p.last_open.get().map(|t| t.elapsed().as_millis() < 500).unwrap_or(false);
                    let single = crate::settings::get().single_click_open;
                    press.set(if single && plain && !recent && !p.on_row_check(x, y) { Some((x, y)) } else { None });
                }
                gtk4::gdk::EventType::ButtonRelease => {
                    if let Some((px, py)) = press.take() {
                        // A real click, not a drag or rubberband.
                        if (px - x).abs() < 5.0 && (py - y).abs() < 5.0 {
                            if let Some(item) = p.pos_at(x, y).and_then(|pos| p.item(pos)) {
                                if item.is_dir {
                                    p.last_open.set(Some(std::time::Instant::now()));
                                    let pane = Rc::clone(&p);
                                    glib::idle_add_local_once(move || pane.activate(item));
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
            glib::Propagation::Proceed
        });
        view.add_controller(raw);

        let w = Rc::downgrade(&pane);
        view.connect_activate(move |_, pos| with(&w, |p| {
            // A double click on a folder was already handled by the first click.
            let recent = p.last_open.get().map(|t| t.elapsed().as_millis() < 600).unwrap_or(false);
            if let Some(item) = p.item(pos) {
                if item.is_dir && recent {
                    return;
                }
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
        self.hidden_switch.set_active(on);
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
            self.model.remove_all();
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
        if compact {
            self.view.add_css_class("compact");
        } else {
            self.view.remove_css_class("compact");
        }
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

    fn item(&self, pos: u32) -> Option<FileItem> {
        self.model.item(pos).and_downcast::<BoxedAnyObject>().map(|b| b.borrow::<FileItem>().clone())
    }

    pub fn items_named(&self, name: &str) -> Vec<FileItem> {
        self.items.borrow().iter().filter(|i| i.name == name).cloned().collect()
    }

    pub fn selected_items(&self) -> Vec<FileItem> {
        let set = self.selection.selection();
        let mut out = Vec::new();
        if let Some((iter, first)) = gtk4::BitsetIter::init_first(&set) {
            for pos in std::iter::once(first).chain(iter) {
                if let Some(it) = self.item(pos) {
                    if it.name != ".." {
                        out.push(it);
                    }
                }
            }
        }
        out
    }

    /// Row position under view coordinates (x, y).
    fn pos_at(&self, x: f64, y: f64) -> Option<u32> {
        let hit = self.view.pick(x, y, gtk4::PickFlags::DEFAULT)?;
        // Climb to the row widget, then find the name cell that carries "pos:N".
        let mut w = Some(hit);
        while let Some(cur) = w {
            if cur.css_name() == "row" {
                return find_pos(&cur);
            }
            if cur == *self.view.upcast_ref::<gtk4::Widget>() {
                return None;
            }
            w = cur.parent();
        }
        None
    }

    pub fn set_select_mode(&self, on: bool) {
        self.select_mode.set(on);
        if self.btn_select.is_active() != on {
            self.btn_select.set_active(on);
        }
        self.check_revealers.borrow_mut().retain(|w| match w.upgrade() {
            Some(r) => {
                r.set_reveal_child(on);
                true
            }
            None => false,
        });
        self.selbar_rev.set_reveal_child(on);
        if on {
            self.view.add_css_class("select-mode");
        } else {
            self.view.remove_css_class("select-mode");
        }
        self.update_footer();
    }

    /// Selection-mode click: `before` with `pos` toggled.
    fn toggle_from(&self, before: &gtk4::Bitset, pos: u32) {
        if self.item(pos).map(|i| i.name == "..").unwrap_or(true) {
            return;
        }
        let next = before.copy();
        if next.contains(pos) {
            next.remove(pos);
        } else {
            next.add(pos);
        }
        let all = gtk4::Bitset::new_range(0, self.model.n_items());
        self.selection.set_selection(&next, &all);
    }

    /// Whether (x, y) is on a row's select circle.
    fn on_row_check(&self, x: f64, y: f64) -> bool {
        let mut w = self.view.pick(x, y, gtk4::PickFlags::DEFAULT);
        while let Some(cur) = w {
            if cur.has_css_class("row-check") {
                return true;
            }
            if cur.css_name() == "row" {
                return false;
            }
            w = cur.parent();
        }
        false
    }

    /// Selects the row under the pointer unless it is already part of the selection.
    fn select_under(&self, x: f64, y: f64) -> Option<u32> {
        let pos = self.pos_at(x, y)?;
        if !self.selection.is_selected(pos) {
            self.selection.select_item(pos, true);
        }
        Some(pos)
    }

    pub fn populate(&self) {
        // Longer date formats need a wider column.
        self.date_col.set_fixed_width(if crate::settings::get().date_format == "short" { 118 } else { 138 });
        let cur = self.current();
        let mut rows: Vec<BoxedAnyObject> = Vec::new();
        if cur != "/" && !cur.is_empty() {
            rows.push(BoxedAnyObject::new(FileItem {
                name: "..".into(),
                is_dir: true,
                size: 0,
                modified_time: 0,
                permissions: String::new(),
                path: parent_path(&cur),
            }));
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
        let folders_first = crate::settings::get().folders_first;
        items.sort_by(|a, b| {
            let by_kind = if folders_first { b.is_dir.cmp(&a.is_dir) } else { std::cmp::Ordering::Equal };
            by_kind.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        rows.extend(items.into_iter().map(BoxedAnyObject::new));
        self.model.remove_all();
        self.model.extend_from_slice(&rows);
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
        self.sel_count.set_text(&match sel.len() {
            0 => "Seçim yok".to_string(),
            n => format!("{} seçili", n),
        });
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
        // Keep the deepest folder visible: the new width is only known after
        // layout, so pin the scroll to the end for a few frames.
        let frames = Cell::new(0);
        self.crumb_scroll.add_tick_callback(move |sc, _| {
            let a = sc.hadjustment();
            a.set_value(a.upper() - a.page_size());
            frames.set(frames.get() + 1);
            if frames.get() < 4 { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
        });
    }

    // ------------------------------------------------------- interaction

    fn install_context_menu(self: &Rc<Self>) {
        let gesture = gtk4::GestureClick::builder().button(3).build();
        let w = Rc::downgrade(self);
        gesture.connect_pressed(move |g, _, x, y| with(&w, |p| {
            g.set_state(gtk4::EventSequenceState::Claimed);
            let on_row = p.select_under(x, y).is_some();
            if !on_row {
                p.selection.unselect_all();
            }
            p.show_menu(x, y);
        }));
        self.view.add_controller(gesture);
    }

    fn show_menu(self: &Rc<Self>, x: f64, y: f64) {
        let local = self.kind == PaneKind::Local;
        let menu = Menu::new();
        menu.pop.set_parent(&self.view);
        menu.pop.set_pointing_to(Some(&gtk4::gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
        menu.pop.connect_closed(|p| {
            let p = p.clone();
            glib::idle_add_local_once(move || p.unparent());
        });

        let sel = self.selected_items();
        if !sel.is_empty() {
            // Header: what the menu acts on.
            let (icon, title, sub) = match sel.as_slice() {
                [one] => (
                    if one.is_dir { icons::FOLDER } else { icons::FILE },
                    one.name.clone(),
                    if one.is_dir { "Klasör".to_string() } else { format_size(one.size) },
                ),
                many => {
                    let bytes: u64 = many.iter().filter(|i| !i.is_dir).map(|i| i.size).sum();
                    (icons::FILE, format!("{} öğe seçili", many.len()), if bytes > 0 { format_size(bytes) } else { String::new() })
                }
            };
            menu.header(icon, &title, &sub);
            if sel.len() == 1 {
                let item = sel[0].clone();
                let w = Rc::downgrade(self);
                let label = if item.is_dir { "Aç" } else if local { "Uygulamayla aç" } else { "Aç (indir)" };
                menu.item(if item.is_dir { icons::FOLDER_OPEN } else { icons::OPEN_EXTERNAL }, label, Some("Enter"), false, move || with(&w, |p| p.activate(item.clone())));
            }
            if self.transfer_enabled.get() {
                let w = Rc::downgrade(self);
                let items = sel.clone();
                let (icon, label) = if local { (icons::UPLOAD, "Sunucuya yükle") } else { (icons::DOWNLOAD, "Yerele indir") };
                menu.item(icon, label, None, false, move || with(&w, |p| (p.cb.transfer)(items.clone())));
            }
            menu.separator();
            if sel.len() == 1 {
                let w = Rc::downgrade(self);
                let item = sel[0].clone();
                menu.item(icons::RENAME, "Yeniden adlandır", Some("F2"), false, move || with(&w, |p| (p.cb.rename)(item.clone())));
            }
            let paths = sel.iter().map(|i| i.path.clone()).collect::<Vec<_>>().join("\n");
            menu.item(icons::COPY, if sel.len() == 1 { "Yolu kopyala" } else { "Yolları kopyala" }, None, false, move || {
                if let Some(d) = gtk4::gdk::Display::default() {
                    d.clipboard().set_text(&paths);
                }
            });
            menu.separator();
            let w = Rc::downgrade(self);
            let items = sel.clone();
            menu.item(icons::DELETE, if local { "Çöp kutusuna taşı" } else { "Sil" }, Some("Del"), true, move || with(&w, |p| (p.cb.delete)(items.clone())));
        } else {
            let w = Rc::downgrade(self);
            menu.item(icons::FOLDER_NEW, "Yeni klasör", None, false, move || with(&w, |p| (p.cb.new_folder)(p.current())));
            let w = Rc::downgrade(self);
            menu.item(icons::REFRESH, "Yenile", Some("F5"), false, move || with(&w, |p| p.refresh()));
            let w = Rc::downgrade(self);
            menu.item(icons::ADD, "Tümünü seç", Some("Ctrl+A"), false, move || with(&w, |p| { p.selection.select_all(); }));
            if local {
                let w = Rc::downgrade(self);
                menu.item(icons::OPEN_EXTERNAL, "Dosya yöneticisinde aç", None, false, move || with(&w, |p| open_in_file_manager(&p.current())));
            }
        }
        menu.pop.popup();
    }

    /// Debug aid (SHIFT_DEBUG_MENU): select the first entry and open the
    /// context menu, or the "more" menu with `more`.
    pub fn debug_menu(self: &Rc<Self>, more: bool) {
        if more {
            if let Some(mb) = find_menubutton(self.toolbar.upcast_ref()) {
                mb.popup();
            }
            return;
        }
        let first = if self.current() == "/" { 0 } else { 1 };
        self.selection.select_item(first, true);
        self.show_menu(120.0, 90.0);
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
            } else if key == Key::Escape && p.select_mode.get() {
                p.set_select_mode(false);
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

    /// Folder a drop at (x, y) would go into, and the row widget to highlight.
    fn drop_dir_at(&self, x: f64, y: f64) -> (String, Option<gtk4::Widget>) {
        if let Some(pos) = self.pos_at(x, y) {
            if let Some(item) = self.item(pos) {
                if item.is_dir && item.name != ".." {
                    let mut w = self.view.pick(x, y, gtk4::PickFlags::DEFAULT);
                    while let Some(cur) = w {
                        if cur.css_name() == "row" {
                            return (item.path, Some(cur));
                        }
                        w = cur.parent();
                    }
                    return (item.path, None);
                }
            }
        }
        (self.current(), None)
    }

    fn update_drop_hint(&self, x: f64, y: f64) {
        let (dir, row) = self.drop_dir_at(x, y);
        let prev = self.drop_row.borrow_mut().take();
        if let Some(prev) = prev {
            prev.remove_css_class("drop-into");
        }
        if let Some(r) = &row {
            r.add_css_class("drop-into");
        }
        *self.drop_row.borrow_mut() = row;
        let verb = if self.kind == PaneKind::Remote { "Yükle" } else { "İndir" };
        self.drop_label.set_text(&format!("{} → {}", verb, dir));
        self.drop_rev.set_reveal_child(true);
    }

    fn clear_drop_hint(&self) {
        self.root.remove_css_class("drop-target");
        if let Some(prev) = self.drop_row.borrow_mut().take() {
            prev.remove_css_class("drop-into");
        }
        self.drop_rev.set_reveal_child(false);
    }

    /// Starts a drag of the row at `pos` (selecting it first unless it is
    /// already part of the selection).
    fn begin_row_drag(&self, pos: u32) -> Option<gtk4::gdk::ContentProvider> {
        if self.item(pos).map(|i| i.name == "..").unwrap_or(true) {
            return None;
        }
        if let Some(before) = self.sel_before.borrow_mut().take() {
            // Selection mode: drag everything picked so far plus this row.
            let next = before.copy();
            next.add(pos);
            self.selection.set_selection(&next, &gtk4::Bitset::new_range(0, self.model.n_items()));
        } else if !self.selection.is_selected(pos) {
            self.selection.select_item(pos, true);
        }
        let items = self.selected_items();
        if items.is_empty() {
            return None;
        }
        dnd_debug(&format!("drag {:?}: {} item(s)", self.kind, items.len()));
        DRAGGED.with(|d| *d.borrow_mut() = Some((self.kind, items)));
        Some(gtk4::gdk::ContentProvider::for_value(&DRAG_MARKER.to_value()))
    }

    fn install_dnd(self: &Rc<Self>) {
        // Rows are dragged from their cells (see attach_row_drag); the list
        // item's click gesture would swallow a drag source on the view.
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
            dnd_debug(&format!("accept? {:?} formats={}", p.kind, drop.formats().to_str()));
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
        target.connect_enter(move |_, x, y| {
            with(&w, |p| {
                p.root.add_css_class("drop-target");
                p.update_drop_hint(x, y);
            });
            gtk4::gdk::DragAction::COPY
        });
        let w = Rc::downgrade(self);
        target.connect_motion(move |_, x, y| {
            with(&w, |p| p.update_drop_hint(x, y));
            gtk4::gdk::DragAction::COPY
        });
        let w = Rc::downgrade(self);
        target.connect_leave(move |_| with(&w, |p| p.clear_drop_hint()));
        let w = Rc::downgrade(self);
        target.connect_drop(move |t, value, x, y| {
            let Some(p) = w.upgrade() else { return false };
            dnd_debug(&format!("drop on {:?} type={}", p.kind, value.type_()));
            p.clear_drop_hint();
            // Dropped on a folder row: into that folder.
            let widget = t.widget();
            let mut dir = p.current();
            if widget.as_ref() == Some(p.view.upcast_ref()) {
                if let Some(item) = p.pos_at(x, y).and_then(|pos| p.item(pos)) {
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
        self.view.add_controller(target);
    }
}

fn with(w: &Weak<FilePane>, f: impl FnOnce(&Rc<FilePane>)) {
    if let Some(p) = w.upgrade() {
        f(&p);
    }
}

/// Event position in the controller's widget coordinates.
fn event_point(ctrl: &gtk4::EventControllerLegacy, event: &gtk4::gdk::Event) -> Option<(f64, f64)> {
    let widget = ctrl.widget()?;
    let native = widget.native()?;
    let (ex, ey) = event.position()?;
    let (tx, ty) = native.surface_transform();
    let pt = native.upcast_ref::<gtk4::Widget>().compute_point(&widget, &gtk4::graphene::Point::new((ex - tx) as f32, (ey - ty) as f32))?;
    Some((pt.x() as f64, pt.y() as f64))
}

/// Makes a cell widget a drag handle for its row.
fn attach_row_drag(widget: &impl IsA<gtk4::Widget>, li: &gtk4::ListItem, pane: &Rc<RefCell<Weak<FilePane>>>) {
    let source = gtk4::DragSource::builder().actions(gtk4::gdk::DragAction::COPY).build();
    let (liw, pw) = (li.downgrade(), Rc::clone(pane));
    source.connect_prepare(move |_, _, _| {
        let li = liw.upgrade()?;
        let p = pw.borrow().upgrade()?;
        p.begin_row_drag(li.position())
    });
    source.connect_drag_begin(|_, drag| {
        let n = DRAGGED.with(|d| d.borrow().as_ref().map(|(_, i)| i.clone()).unwrap_or_default());
        let text = match n.as_slice() {
            [one] => one.name.clone(),
            many => format!("{} öğe", many.len()),
        };
        let chip = gtk4::Box::builder().css_classes(["drag-chip"]).spacing(8).build();
        let img = gtk4::Image::new();
        img.set_pixel_size(18);
        match n.as_slice() {
            [one] => crate::ui::file_icons::apply(&img, &one.name, one.is_dir),
            _ => img.set_icon_name(Some(icons::pick(icons::FILE))),
        }
        chip.append(&img);
        chip.append(&gtk4::Label::new(Some(&text)));
        gtk4::DragIcon::for_drag(drag).set_child(Some(&chip));
    });
    source.connect_drag_end(|_, _, _| {
        // Clear after the drop handler (same main-loop turn) has run.
        glib::idle_add_local_once(|| {
            DRAGGED.with(|d| d.borrow_mut().take());
        });
    });
    widget.add_controller(source);
}

fn dnd_debug(msg: &str) {
    if std::env::var_os("SHIFT_DEBUG").is_some() {
        eprintln!("DND {}", msg);
    }
}

fn find_menubutton(w: &gtk4::Widget) -> Option<gtk4::MenuButton> {
    if let Ok(m) = w.clone().downcast::<gtk4::MenuButton>() {
        return Some(m);
    }
    let mut c = w.first_child();
    while let Some(ch) = c {
        if let Some(m) = find_menubutton(&ch) {
            return Some(m);
        }
        c = ch.next_sibling();
    }
    None
}

fn open_in_file_manager(dir: &str) {
    let uri = gio::File::for_path(dir).uri();
    let _ = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE);
}

/// Finds the "pos:N" marker the name cell sets on bind.
fn find_pos(w: &gtk4::Widget) -> Option<u32> {
    if let Some(n) = w.widget_name().strip_prefix("pos:") {
        return n.parse().ok();
    }
    let mut c = w.first_child();
    while let Some(ch) = c {
        if let Some(p) = find_pos(&ch) {
            return Some(p);
        }
        c = ch.next_sibling();
    }
    None
}

/// Shift's popover menu: icon tiles, shortcut hints, an optional header and
/// switch rows, styled by `.shift-menu` in ui::theme.
pub struct Menu {
    pub pop: gtk4::Popover,
    list: gtk4::Box,
}

impl Menu {
    pub fn new() -> Self {
        let list = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(1).width_request(236).build();
        let pop = gtk4::Popover::builder().has_arrow(false).css_classes(["shift-menu"]).child(&list).build();
        Self { pop, list }
    }

    pub fn header(&self, icon: &[&'static str], title: &str, subtitle: &str) {
        let row = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(10).css_classes(["menu-header"]).build();
        let tile = gtk4::Box::builder().css_classes(["menu-header-icon"]).valign(gtk4::Align::Center).hexpand(false).build();
        let img = gtk4::Image::from_icon_name(icons::pick(icon));
        img.set_hexpand(true);
        img.set_halign(gtk4::Align::Center);
        tile.append(&img);
        row.append(&tile);
        let text = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        text.set_valign(gtk4::Align::Center);
        text.append(&gtk4::Label::builder().label(title).xalign(0.0).max_width_chars(24).ellipsize(gtk4::pango::EllipsizeMode::Middle).css_classes(["heading"]).build());
        if !subtitle.is_empty() {
            text.append(&gtk4::Label::builder().label(subtitle).xalign(0.0).css_classes(["caption", "dim"]).build());
        }
        row.append(&text);
        self.list.append(&row);
        self.separator();
    }

    pub fn item(&self, icon: &[&'static str], label: &str, accel: Option<&str>, destructive: bool, f: impl Fn() + 'static) {
        let b = gtk4::Button::builder().css_classes(["menu-item"]).build();
        if destructive {
            b.add_css_class("destructive");
        }
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 10);
        let img = gtk4::Image::from_icon_name(icons::pick(icon));
        img.add_css_class("menu-icon");
        row.append(&img);
        row.append(&gtk4::Label::builder().label(label).xalign(0.0).hexpand(true).build());
        if let Some(a) = accel {
            row.append(&gtk4::Label::builder().label(a).css_classes(["menu-accel"]).build());
        }
        b.set_child(Some(&row));
        let pop = self.pop.clone();
        b.connect_clicked(move |_| {
            pop.popdown();
            f();
        });
        self.list.append(&b);
    }

    pub fn switch_row(&self, icon: &[&'static str], label: &str, sw: &gtk4::Switch) {
        let row = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(10).css_classes(["menu-switch"]).build();
        let img = gtk4::Image::from_icon_name(icons::pick(icon));
        img.add_css_class("menu-icon");
        row.append(&img);
        row.append(&gtk4::Label::builder().label(label).xalign(0.0).hexpand(true).build());
        row.append(sw);
        // The whole row toggles the switch.
        let click = gtk4::GestureClick::new();
        let s = sw.clone();
        click.connect_released(move |g, _, x, y| {
            if let Some(w) = g.widget() {
                if w.pick(x, y, gtk4::PickFlags::DEFAULT).map(|p| p.is_ancestor(&s) || p == *s.upcast_ref::<gtk4::Widget>()) != Some(true) {
                    s.set_active(!s.is_active());
                }
            }
        });
        row.add_controller(click);
        self.list.append(&row);
    }

    pub fn separator(&self) {
        self.list.append(&gtk4::Separator::builder().css_classes(["menu-sep"]).build());
    }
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
