mod models;
mod server_store;
mod engine;
mod local_fs;
mod settings;
mod ui;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use gtk4::prelude::*;
use ui::widgets::{self, Field, Toaster};
use models::{FileItem, OverwritePolicy, ServerProfile};
use engine::{BackendEngine, ClientConnection, TransferError};
use ui::explorer::{join_path, parent_path, DropSource, FilePane, PaneCallbacks, PaneKind};
use ui::hosts::HostsPage;
use ui::icons;
use ui::log_page::LogPage;
use ui::theme::{Style, Theme};
use ui::transfers::{TransferState, TransfersPage};

const APP_ID: &str = "com.ensignsoft.Shift";
/// Gap between floating cards and around them (px).
const GAP: i32 = 3;

/// Messages from worker threads to the UI thread.
pub enum AppEvent {
    Log(String, String),
    /// generation, server id, banner, start dir, show hidden, local dir override, items
    Connected(u64, String, String, String, bool, Option<String>, Vec<FileItem>),
    /// Result of navigating the remote pane.
    DirectoryListed(u64, String, Vec<FileItem>),
    /// Fresh listing after an operation; shown only if the pane still shows `path`.
    RemoteRefresh(u64, String, Vec<FileItem>),
    /// Something changed in a local folder.
    LocalChanged(PathBuf),
    Toast(String),
    /// Transfer finished; shown when "Aktarım bitince bildir" is on.
    Notify(String),
    Error(String),
    /// id, display name, is_upload, state
    Transfer(u64, String, bool, TransferState),
}

static NEXT_TRANSFER: AtomicU64 = AtomicU64::new(1);

fn next_transfer_id() -> u64 {
    NEXT_TRANSFER.fetch_add(1, Ordering::Relaxed)
}

thread_local! {
    static THEME: RefCell<Option<Rc<Theme>>> = const { RefCell::new(None) };
}

/// Connection state shared with worker threads.
#[derive(Clone)]
struct Shared {
    conn: Arc<Mutex<Option<ClientConnection>>>,
    profile: Arc<Mutex<Option<ServerProfile>>>,
    gen: Arc<AtomicU64>,
    tx: async_channel::Sender<AppEvent>,
    /// Last time the control connection was known to be alive.
    last_used: Arc<Mutex<std::time::Instant>>,
}

impl Shared {
    fn send(&self, ev: AppEvent) {
        let _ = self.tx.send_blocking(ev);
    }

    fn log(&self, level: &str, msg: impl Into<String>) {
        self.send(AppEvent::Log(level.into(), msg.into()));
    }

    fn policy(&self) -> OverwritePolicy {
        self.profile
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|p| p.overwrite_policy)
            .unwrap_or(OverwritePolicy::Overwrite)
    }

    /// Runs `f` on a worker thread with the live connection, unless the
    /// connection changed since the call was made.
    fn with_conn<F>(&self, f: F)
    where
        F: FnOnce(&Shared, &mut ClientConnection, u64) + Send + 'static,
    {
        let me = self.clone();
        let expected = self.gen.load(Ordering::Relaxed);
        std::thread::spawn(move || {
            let mut lock = me.conn.lock().unwrap_or_else(|e| e.into_inner());
            if me.gen.load(Ordering::Relaxed) != expected {
                return;
            }
            if let Some(c) = lock.as_mut() {
                if let Err(e) = me.revive(c) {
                    me.send(AppEvent::Error(e));
                    return;
                }
                f(&me, c, expected);
                me.touch();
            }
        });
    }

    fn touch(&self) {
        *self.last_used.lock().unwrap_or_else(|e| e.into_inner()) = std::time::Instant::now();
    }

    fn idle_secs(&self) -> u64 {
        self.last_used.lock().unwrap_or_else(|e| e.into_inner()).elapsed().as_secs()
    }

    /// Makes sure `c` is usable before an operation: after a quiet period it
    /// pings the server and, if the server has dropped the session (idle
    /// timeout), reconnects with the saved profile.
    fn revive(&self, c: &mut ClientConnection) -> Result<(), String> {
        if self.idle_secs() >= 10 && BackendEngine::keepalive(c).is_err() {
            let profile = self.profile.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let Some(profile) = profile else { return Err("Bağlantı kapalı.".into()) };
            self.log("status", "Sunucu bağlantıyı kapatmış (boşta kalma süresi). Yeniden bağlanılıyor…");
            match BackendEngine::connect_profile(&profile) {
                Ok(fresh) => {
                    *c = fresh;
                    self.log("response", "Bağlantı yenilendi.");
                }
                Err(e) => {
                    let msg = format!("Yeniden bağlanılamadı: {}", e);
                    self.log("error", msg.clone());
                    return Err(msg);
                }
            }
        }
        self.touch();
        Ok(())
    }

    fn refresh_remote(&self, c: &mut ClientConnection, gen: u64, dir: &str) {
        if let Ok(items) = BackendEngine::list_directory(c, dir) {
            self.send(AppEvent::RemoteRefresh(gen, dir.to_string(), items));
        }
    }
}

/// Throttled progress reporter for one transfer row.
struct Progress {
    shared: Shared,
    id: u64,
    name: String,
    upload: bool,
    total: u64,
    started: std::time::Instant,
    last: std::time::Instant,
}

impl Progress {
    fn new(shared: &Shared, id: u64, name: &str, upload: bool, total: u64) -> Self {
        let now = std::time::Instant::now();
        Self { shared: shared.clone(), id, name: name.into(), upload, total, started: now, last: now - std::time::Duration::from_secs(1) }
    }

    fn report(&mut self, done: u64) {
        let now = std::time::Instant::now();
        if now.duration_since(self.last).as_millis() < 100 && done < self.total {
            return;
        }
        self.last = now;
        let secs = self.started.elapsed().as_secs_f64();
        let speed_bps = if secs > 0.05 { done as f64 / secs } else { 0.0 };
        self.state(TransferState::Running { transferred: done, total: self.total, speed_bps });
    }

    fn state(&self, st: TransferState) {
        self.shared.send(AppEvent::Transfer(self.id, self.name.clone(), self.upload, st));
    }
}

fn main() -> glib::ExitCode {
    // Shift renders its own design on top of GTK's built-in theme. A forced
    // GTK_THEME (e.g. "Breeze:dark") would replace that base, so keep it only
    // as a light/dark hint for ui::theme.
    if let Ok(t) = std::env::var("GTK_THEME") {
        if !t.to_lowercase().starts_with("adwaita") {
            std::env::set_var("SHIFT_HOST_GTK_THEME", &t);
            std::env::remove_var("GTK_THEME");
        }
    }
    let mut flags = gio::ApplicationFlags::empty();
    if std::env::var_os("SHIFT_SNAPSHOT").is_some() {
        // Debug snapshots must not hand over to an already running Shift.
        flags |= gio::ApplicationFlags::NON_UNIQUE;
    }
    let app = gtk4::Application::builder().application_id(APP_ID).flags(flags).build();

    app.connect_startup(|_| {
        let display = gtk4::gdk::Display::default().expect("Could not get default display");
        let icon_theme = gtk4::IconTheme::for_display(&display);
        let gresource_bytes = glib::Bytes::from_static(include_bytes!("../data/resources.gresource"));
        if let Ok(resource) = gio::Resource::from_data(&gresource_bytes) {
            gio::resources_register(&resource);
            icon_theme.add_resource_path("/com/ensignsoft/Shift/icons");
        }
        let css_provider = gtk4::CssProvider::new();
        css_provider.load_from_string(include_str!("../data/style.css"));
        gtk4::style_context_add_provider_for_display(&display, &css_provider, gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION - 1);

        settings::apply_engine_tuning();
        let theme = Theme::install(&display);
        theme.set_style(style_from_settings());
        THEME.with(|t| *t.borrow_mut() = Some(theme));
    });

    app.connect_activate(build_ui);
    app.run()
}

fn style_from_settings() -> Style {
    let s = settings::get();
    Style { accent: s.accent, radius: s.window_radius, card_radius: s.card_radius, compact: s.density == "compact" }
}

fn with_theme(f: impl FnOnce(&Theme)) {
    THEME.with(|t| {
        if let Some(t) = t.borrow().as_ref() {
            f(t);
        }
    });
}

type PaneSlot = Rc<RefCell<Option<Rc<FilePane>>>>;

fn pane_of(slot: &PaneSlot) -> Option<Rc<FilePane>> {
    slot.borrow().clone()
}

fn build_ui(app: &gtk4::Application) {
    if let Some(w) = app.active_window() {
        w.present();
        return;
    }
    let st = settings::get();
    let window = gtk4::ApplicationWindow::builder()
        .application(app)
        .title("Shift")
        .default_width(st.window_width.max(820))
        .default_height(st.window_height.max(560))
        .width_request(820)
        .height_request(560)
        .icon_name("com.ensignsoft.Shift")
        .css_classes(["shift"])
        .build();
    if st.window_maximized {
        window.maximize();
    }

    let toaster = Toaster::new();
    let csd = use_client_side_decorations();
    // Sidebar show/hide toggle (Ctrl+B): in the header bar, or floating over
    // the content when the desktop draws the title bar.
    let sidebar_btn = gtk4::ToggleButton::builder()
        .icon_name(icons::pick(icons::SIDEBAR))
        .tooltip_text("Kenar çubuğu (Ctrl+B)")
        .css_classes(["flat", "sidebar-toggle"])
        .active(st.sidebar_visible)
        .action_name("app.toggle-sidebar")
        .build();
    if csd {
        let header_bar = gtk4::HeaderBar::new();
        header_bar.set_title_widget(Some(&gtk4::Label::builder().label("Shift").css_classes(["heading"]).build()));
        header_bar.pack_start(&sidebar_btn);
        window.set_titlebar(Some(&header_bar));
    }

    let (tx, rx) = async_channel::unbounded::<AppEvent>();
    let shared = Shared {
        conn: Arc::new(Mutex::new(None)),
        profile: Arc::new(Mutex::new(None)),
        gen: Arc::new(AtomicU64::new(0)),
        tx,
        last_used: Arc::new(Mutex::new(std::time::Instant::now())),
    };
    let log_page = Rc::new(LogPage::new());
    let transfers = Rc::new(TransfersPage::new());
    transfers.auto_clear.set(st.auto_clear_transfers);

    let local_slot: PaneSlot = Rc::new(RefCell::new(None));
    let remote_slot: PaneSlot = Rc::new(RefCell::new(None));

    // ------------------------------------------------------ transfers
    let start_upload: Rc<dyn Fn(Vec<PathBuf>, String)> = {
        let shared = shared.clone();
        let transfers = Rc::clone(&transfers);
        Rc::new(move |paths: Vec<PathBuf>, remote_dir: String| {
            for path in paths {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| path.display().to_string());
                let display = if path.is_dir() { format!("{}/", name) } else { name };
                let id = next_transfer_id();
                let cancel = Arc::new(AtomicBool::new(false));
                transfers.register_cancel(id, Arc::clone(&cancel));
                let hint = std::fs::metadata(&path).map(|m| if m.is_dir() { 0 } else { m.len() }).unwrap_or(0);
                shared.send(AppEvent::Transfer(id, display.clone(), true, TransferState::Running { transferred: 0, total: hint, speed_bps: 0.0 }));
                let policy = shared.policy();
                let remote_dir = remote_dir.clone();
                let expected = shared.gen.load(Ordering::Relaxed);
                let sh = shared.clone();
                std::thread::spawn(move || {
                    let mut lock = sh.conn.lock().unwrap_or_else(|e| e.into_inner());
                    let c = match lock.as_mut() {
                        Some(c) if sh.gen.load(Ordering::Relaxed) == expected => c,
                        _ => {
                            sh.send(AppEvent::Transfer(id, display, true, TransferState::Cancelled));
                            return;
                        }
                    };
                    if let Err(e) = sh.revive(c) {
                        sh.send(AppEvent::Transfer(id, display, true, TransferState::Failed(e.clone())));
                        sh.send(AppEvent::Error(e));
                        return;
                    }
                    upload_job(&sh, c, expected, id, &display, &path, &remote_dir, policy, &cancel);
                    sh.touch();
                });
            }
        })
    };

    let start_download: Rc<dyn Fn(Vec<FileItem>, PathBuf)> = {
        let shared = shared.clone();
        let transfers = Rc::clone(&transfers);
        Rc::new(move |items: Vec<FileItem>, local_dir: PathBuf| {
            for item in items {
                let display = if item.is_dir { format!("{}/", item.name) } else { item.name.clone() };
                let id = next_transfer_id();
                let cancel = Arc::new(AtomicBool::new(false));
                transfers.register_cancel(id, Arc::clone(&cancel));
                shared.send(AppEvent::Transfer(id, display.clone(), false, TransferState::Running { transferred: 0, total: item.size, speed_bps: 0.0 }));
                let policy = shared.policy();
                let local_dir = local_dir.clone();
                let expected = shared.gen.load(Ordering::Relaxed);
                let sh = shared.clone();
                std::thread::spawn(move || {
                    let mut lock = sh.conn.lock().unwrap_or_else(|e| e.into_inner());
                    let c = match lock.as_mut() {
                        Some(c) if sh.gen.load(Ordering::Relaxed) == expected => c,
                        _ => {
                            sh.send(AppEvent::Transfer(id, display, false, TransferState::Cancelled));
                            return;
                        }
                    };
                    if let Err(e) = sh.revive(c) {
                        sh.send(AppEvent::Transfer(id, display, false, TransferState::Failed(e.clone())));
                        sh.send(AppEvent::Error(e));
                        return;
                    }
                    download_job(&sh, c, id, &display, &item, &local_dir, policy, &cancel);
                    sh.touch();
                });
            }
        })
    };

    // ------------------------------------------------------ remote pane
    let remote_pane = {
        let sh = shared.clone();
        let navigate: Rc<dyn Fn(String)> = Rc::new(move |path: String| {
            let p = path.clone();
            sh.log("command", format!("CWD {}", path));
            sh.with_conn(move |sh, c, gen| match BackendEngine::list_directory(c, &p) {
                Ok(items) => {
                    sh.log("response", format!("226 Liste tamam ({} öğe)", items.len()));
                    sh.send(AppEvent::DirectoryListed(gen, p, items));
                }
                Err(e) => {
                    sh.log("error", e.clone());
                    sh.send(AppEvent::Error(e));
                }
            });
        });
        let (ls, up) = (Rc::clone(&local_slot), Rc::clone(&start_download));
        let transfer: Rc<dyn Fn(Vec<FileItem>)> = Rc::new(move |items| {
            if let Some(l) = pane_of(&ls) {
                up(items, PathBuf::from(l.current()));
            }
        });
        let up = Rc::clone(&start_upload);
        let dropped: Rc<dyn Fn(DropSource, String)> = Rc::new(move |src, dir| match src {
            DropSource::Pane(PaneKind::Local, items) => up(items.into_iter().map(|i| PathBuf::from(i.path)).collect(), dir),
            DropSource::Files(paths) => up(paths, dir),
            DropSource::Pane(PaneKind::Remote, _) => {}
        });
        let (sh, win) = (shared.clone(), window.clone());
        let new_folder: Rc<dyn Fn(String)> = Rc::new(move |parent: String| {
            let sh = sh.clone();
            widgets::form_dialog(Some(win.upcast_ref()), "Yeni klasör", Some("Sunucuda oluşturulacak klasörün adı."),
                vec![Field::Text("Klasör adı", "Yeni klasör".into())], "_Oluştur", move |vals| {
                let name = vals[0].trim().to_string();
                if name.is_empty() {
                    return;
                }
                let parent = parent.clone();
                sh.log("command", format!("MKD {}", name));
                sh.with_conn(move |sh, c, gen| match BackendEngine::create_directory(c, &parent, &name) {
                    Ok(()) => {
                        sh.log("response", format!("257 \"{}\" oluşturuldu", name));
                        sh.refresh_remote(c, gen, &parent);
                    }
                    Err(e) => {
                        sh.log("error", e.clone());
                        sh.send(AppEvent::Error(e));
                    }
                });
            });
        });
        let (sh, win) = (shared.clone(), window.clone());
        let delete: Rc<dyn Fn(Vec<FileItem>)> = Rc::new(move |items: Vec<FileItem>| {
            let sh = sh.clone();
            let label = items_label_from(&items);
            let run = move || {
                let items = items.clone();
                sh.with_conn(move |sh, c, gen| {
                    let mut parents = Vec::new();
                    for it in &items {
                        sh.log("command", format!("DELE {}", it.path));
                        match delete_remote_recursive(c, &it.path, it.is_dir, 0) {
                            Ok(()) => sh.log("response", format!("250 Silindi: {}", it.name)),
                            Err(e) => {
                                sh.log("error", e.clone());
                                sh.send(AppEvent::Error(e));
                                break;
                            }
                        }
                        let parent = parent_path(&it.path);
                        if !parents.contains(&parent) {
                            parents.push(parent);
                        }
                    }
                    for p in parents {
                        sh.refresh_remote(c, gen, &p);
                    }
                });
            };
            confirm_delete(&win, &label, "Sunucudaki öğeler kalıcı olarak silinecek, geri alınamaz.", run);
        });
        let (sh, win) = (shared.clone(), window.clone());
        let rename: Rc<dyn Fn(FileItem)> = Rc::new(move |item: FileItem| {
            let sh = sh.clone();
            let old_name = item.name.clone();
            widgets::form_dialog(Some(win.upcast_ref()), "Yeniden adlandır", None,
                vec![Field::Text("Yeni ad", old_name.clone())], "_Yeniden adlandır", move |vals| {
                let new_name = vals[0].trim().to_string();
                if new_name.is_empty() || new_name == old_name || new_name.contains('/') {
                    return;
                }
                let old_path = item.path.clone();
                let parent = parent_path(&old_path);
                let new_path = join_path(&parent, &new_name);
                sh.log("command", format!("RNFR {} → RNTO {}", old_path, new_path));
                sh.with_conn(move |sh, c, gen| match BackendEngine::rename_item(c, &old_path, &new_path) {
                    Ok(()) => {
                        sh.log("response", format!("250 Yeniden adlandırıldı: {}", new_name));
                        sh.refresh_remote(c, gen, &parent);
                    }
                    Err(e) => {
                        sh.log("error", e.clone());
                        sh.send(AppEvent::Error(e));
                    }
                });
            });
        });
        let (ls, dl) = (Rc::clone(&local_slot), Rc::clone(&start_download));
        let open: Rc<dyn Fn(FileItem)> = Rc::new(move |item| {
            if let Some(l) = pane_of(&ls) {
                dl(vec![item], PathBuf::from(l.current()));
            }
        });
        FilePane::new(PaneKind::Remote, PaneCallbacks { navigate, transfer, dropped, new_folder, delete, rename, open })
    };
    *remote_slot.borrow_mut() = Some(Rc::clone(&remote_pane));

    // ------------------------------------------------------- local pane
    let local_pane = {
        let (ls, toast) = (Rc::clone(&local_slot), toaster.clone());
        let navigate: Rc<dyn Fn(String)> = Rc::new(move |path: String| match local_fs::list_dir(&path) {
            Ok(items) => {
                if let Some(l) = pane_of(&ls) {
                    l.set_items(&path, items);
                }
            }
            Err(e) => toast.show(&e),
        });
        let (rs, up) = (Rc::clone(&remote_slot), Rc::clone(&start_upload));
        let transfer: Rc<dyn Fn(Vec<FileItem>)> = Rc::new(move |items: Vec<FileItem>| {
            if let Some(r) = pane_of(&rs) {
                let dir = r.current();
                if !dir.is_empty() {
                    up(items.into_iter().map(|i| PathBuf::from(i.path)).collect(), dir);
                }
            }
        });
        let dl = Rc::clone(&start_download);
        let dropped: Rc<dyn Fn(DropSource, String)> = Rc::new(move |src, dir| {
            if let DropSource::Pane(PaneKind::Remote, items) = src {
                dl(items, PathBuf::from(dir));
            }
        });
        let (ls, win, toast) = (Rc::clone(&local_slot), window.clone(), toaster.clone());
        let new_folder: Rc<dyn Fn(String)> = Rc::new(move |parent: String| {
            let (ls, toast) = (Rc::clone(&ls), toast.clone());
            widgets::form_dialog(Some(win.upcast_ref()), "Yeni klasör", Some("Bilgisayarınızda oluşturulacak klasörün adı."),
                vec![Field::Text("Klasör adı", "Yeni klasör".into())], "_Oluştur", move |vals| {
                let name = vals[0].trim();
                if name.is_empty() {
                    return;
                }
                match local_fs::create_dir(&parent, name) {
                    Ok(()) => {
                        if let Some(l) = pane_of(&ls) {
                            l.refresh();
                        }
                    }
                    Err(e) => toast.show(&e),
                }
            });
        });
        let (ls, win, toast) = (Rc::clone(&local_slot), window.clone(), toaster.clone());
        let delete: Rc<dyn Fn(Vec<FileItem>)> = Rc::new(move |items: Vec<FileItem>| {
            let (ls, toast) = (Rc::clone(&ls), toast.clone());
            let label = items_label_from(&items);
            let run = move || {
                let mut failed = None;
                for it in &items {
                    if let Err(e) = local_fs::trash(&it.path) {
                        failed = Some(e);
                        break;
                    }
                }
                match failed {
                    Some(e) => toast.show(&e),
                    None => toast.show(&format!("Çöp kutusuna taşındı: {}", items_label_from(&items))),
                }
                if let Some(l) = pane_of(&ls) {
                    l.refresh();
                }
            };
            confirm_delete(&win, &label, "Öğeler çöp kutusuna taşınacak; oradan geri alabilirsiniz.", run);
        });
        let (ls, win, toast) = (Rc::clone(&local_slot), window.clone(), toaster.clone());
        let rename: Rc<dyn Fn(FileItem)> = Rc::new(move |item: FileItem| {
            let (ls, toast) = (Rc::clone(&ls), toast.clone());
            let old = item.name.clone();
            widgets::form_dialog(Some(win.upcast_ref()), "Yeniden adlandır", None,
                vec![Field::Text("Yeni ad", old.clone())], "_Yeniden adlandır", move |vals| {
                let new_name = vals[0].trim();
                if new_name.is_empty() || new_name == old {
                    return;
                }
                match local_fs::rename(&item.path, new_name) {
                    Ok(_) => {
                        if let Some(l) = pane_of(&ls) {
                            l.refresh();
                        }
                    }
                    Err(e) => toast.show(&e),
                }
            });
        });
        let toast = toaster.clone();
        let open: Rc<dyn Fn(FileItem)> = Rc::new(move |item: FileItem| {
            let uri = gio::File::for_path(&item.path).uri();
            if let Err(e) = gio::AppInfo::launch_default_for_uri(&uri, gio::AppLaunchContext::NONE) {
                toast.show(&format!("Açılamadı: {}", e));
            }
        });
        FilePane::new(PaneKind::Local, PaneCallbacks { navigate, transfer, dropped, new_folder, delete, rename, open })
    };
    *local_slot.borrow_mut() = Some(Rc::clone(&local_pane));
    local_pane.set_transfer_enabled(false);
    local_pane.set_show_hidden(st.local_show_hidden);
    local_pane.set_subtitle(&glib::host_name());
    local_pane.go(settings::local_start_dir().to_string_lossy().to_string());
    let compact = st.density == "compact";
    local_pane.set_compact(compact);
    remote_pane.set_compact(compact);

    // ------------------------------------------------------- connect
    let do_connect = {
        let sh = shared.clone();
        move |srv: ServerProfile| {
            let sh = sh.clone();
            let my_gen = sh.gen.fetch_add(1, Ordering::Relaxed) + 1;
            sh.log("status", format!("Bağlanıyor: {}@{}:{} ({})", srv.user, srv.host, srv.port, srv.proto.as_str().to_uppercase()));
            std::thread::spawn(move || match BackendEngine::connect_profile(&srv) {
                Ok(mut conn) => {
                    if sh.gen.load(Ordering::Relaxed) != my_gen {
                        return;
                    }
                    sh.log("response", "230 Giriş başarılı.");
                    let requested = srv.default_remote_dir.as_deref().unwrap_or("/").trim();
                    let requested = if requested.is_empty() { "/" } else { requested };
                    let (dir, items) = match BackendEngine::list_directory(&mut conn, requested) {
                        Ok(items) => (requested.to_string(), items),
                        Err(e) if requested != "/" => {
                            sh.log("status", format!("Varsayılan dizin '{}' açılamadı ({}), kök dizine geçiliyor.", requested, e));
                            ("/".to_string(), BackendEngine::list_directory(&mut conn, "/").unwrap_or_default())
                        }
                        Err(_) => (requested.to_string(), Vec::new()),
                    };
                    if sh.gen.load(Ordering::Relaxed) != my_gen {
                        return;
                    }
                    let banner = format!("{}@{}:{}", srv.user, srv.host, srv.port);
                    let show_hidden = srv.show_hidden;
                    let local_dir = srv.default_local_dir.clone().filter(|d| !d.trim().is_empty());
                    let server_id = srv.id.clone();
                    *sh.profile.lock().unwrap_or_else(|e| e.into_inner()) = Some(srv);
                    *sh.conn.lock().unwrap_or_else(|e| e.into_inner()) = Some(conn);
                    sh.touch();
                    sh.send(AppEvent::Connected(my_gen, server_id, banner, dir, show_hidden, local_dir, items));
                }
                Err(e) => {
                    if sh.gen.load(Ordering::Relaxed) != my_gen {
                        return;
                    }
                    sh.log("error", e.clone());
                    sh.send(AppEvent::Error(e));
                }
            });
        }
    };

    // ------------------------------------------------------------ pages
    let page_stack = gtk4::Stack::builder()
        .vexpand(true)
        .hexpand(true)
        .transition_type(gtk4::StackTransitionType::Crossfade)
        .transition_duration(220)
        .build();
    let hosts = Rc::new(HostsPage::new(do_connect.clone()));

    // Files: local | remote
    let files_page = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(GAP)
        .margin_top(GAP).margin_bottom(GAP).margin_start(GAP).margin_end(GAP)
        .build();
    let files_head = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(10).css_classes(["files-header"]).build();
    files_head.append(&gtk4::Label::builder().label("Dosyalar").css_classes(["page-title"]).build());
    let chip = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(8).css_classes(["server-chip"]).valign(gtk4::Align::Center).build();
    let files_dot = gtk4::Box::builder().css_classes(["status-dot"]).valign(gtk4::Align::Center).build();
    chip.append(&files_dot);
    let files_server = gtk4::Label::builder().label("Bağlı değil").css_classes(["caption"]).ellipsize(gtk4::pango::EllipsizeMode::Middle).build();
    chip.append(&files_server);
    files_head.append(&chip);
    let spacer = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    files_head.append(&spacer);
    files_head.append(&gtk4::Label::builder().label("İpucu: dosyaları paneller arasında sürükleyin").css_classes(["caption", "dim"]).build());
    let btn_disconnect = gtk4::Button::builder().label("Bağlantıyı kes").css_classes(["danger"]).visible(false).build();
    files_head.append(&btn_disconnect);
    files_page.append(&files_head);

    let split = gtk4::Paned::builder()
        .orientation(gtk4::Orientation::Horizontal)
        .start_child(&local_pane.root)
        .end_child(&remote_pane.root)
        .resize_start_child(true)
        .resize_end_child(true)
        .shrink_start_child(false)
        .shrink_end_child(false)
        .wide_handle(false)
        .vexpand(true)
        .css_classes(["split"])
        .build();
    local_pane.root.set_width_request(300);
    remote_pane.root.set_width_request(300);
    files_page.append(&split);
    // Keep the local/remote ratio across resizes; remember user drags.
    {
        let guard = Rc::new(std::cell::Cell::new(false));
        let g = Rc::clone(&guard);
        split.connect_notify_local(Some("max-position"), move |p, _| {
            let (max, avail) = (p.max_position(), p.width() - 12);
            if max > 0 && avail > 0 {
                g.set(true);
                let pos = (avail as f64 * settings::get().split_ratio.clamp(0.2, 0.8)) as i32;
                p.set_position(pos.clamp(p.min_position(), max));
                g.set(false);
            }
        });
        let g = Rc::clone(&guard);
        split.connect_position_notify(move |p| {
            let avail = p.width() - 12;
            if !g.get() && avail > 0 && p.is_mapped() {
                let r = (p.position() as f64 / avail as f64 * 100.0).round() / 100.0;
                settings::update(|s| s.split_ratio = r.clamp(0.2, 0.8));
            }
        });
    }

    // Settings
    let apply_settings: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let apply_proxy: Rc<dyn Fn()> = {
        let a = Rc::clone(&apply_settings);
        Rc::new(move || {
            if let Some(f) = a.borrow().as_ref() {
                f();
            }
        })
    };

    page_stack.add_named(&hosts.container, Some("hosts"));
    page_stack.add_named(&files_page, Some("files"));

    // ---------------------------------------------------- bottom panel
    let panel = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).css_classes(["bottom-panel"]).build();
    panel.set_overflow(gtk4::Overflow::Hidden);
    let handle = gtk4::Box::builder().css_classes(["panel-handle"]).build();
    handle.set_cursor_from_name(Some("ns-resize"));
    panel.append(&handle);
    let bar = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(4).css_classes(["panel-bar"]).build();
    let tab = |icon: &[&'static str], label: &str| -> (gtk4::Button, gtk4::Box) {
        let b = gtk4::Button::builder().css_classes(["panel-tab"]).build();
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
        let img = gtk4::Image::from_icon_name(icons::pick(icon));
        img.set_pixel_size(14);
        row.append(&img);
        row.append(&gtk4::Label::new(Some(label)));
        b.set_child(Some(&row));
        (b, row)
    };
    let (tab_transfers, tab_transfers_row) = tab(icons::TRANSFERS, "Aktarımlar");
    let badge = gtk4::Label::builder().css_classes(["panel-badge"]).visible(false).valign(gtk4::Align::Center).build();
    tab_transfers_row.append(&badge);
    let (tab_log, _) = tab(icons::TERMINAL, "Günlük");
    bar.append(&tab_log);
    bar.append(&tab_transfers);
    log_page.last_line.set_hexpand(true);
    log_page.last_line.set_margin_start(10);
    bar.append(&log_page.last_line);
    let actions_stack = gtk4::Stack::new();
    actions_stack.add_named(&log_page.actions, Some("log"));
    actions_stack.add_named(&transfers.actions, Some("transfers"));
    bar.append(&actions_stack);
    let btn_panel = widgets::icon_button(icons::COLLAPSE, "Paneli gizle (Ctrl+J)");
    bar.append(&btn_panel);
    panel.append(&bar);
    let body_stack = gtk4::Stack::builder().transition_type(gtk4::StackTransitionType::Crossfade).transition_duration(100).build();
    body_stack.add_named(&log_page.container, Some("log"));
    body_stack.add_named(&transfers.container, Some("transfers"));
    let body = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).css_classes(["panel-body"]).build();
    body.append(&body_stack);
    body.set_height_request(st.panel_height.clamp(90, 600));
    // The panel keeps its own height; the page above takes the rest.
    body.set_vexpand(false);
    panel.set_vexpand(false);
    let body_rev = gtk4::Revealer::builder()
        .child(&body)
        .transition_type(gtk4::RevealerTransitionType::SlideUp)
        .transition_duration(240)
        .reveal_child(st.panel_visible)
        .build();
    panel.append(&body_rev);

    // Panel state: open/closed + tab.
    let set_panel: Rc<dyn Fn(bool, Option<&str>)> = {
        let (body, handle, body_stack, actions_stack, btn_panel) = (body_rev.clone(), handle.clone(), body_stack.clone(), actions_stack.clone(), btn_panel.clone());
        let (tab_log, tab_transfers) = (tab_log.clone(), tab_transfers.clone());
        Rc::new(move |open: bool, tab: Option<&str>| {
            if let Some(t) = tab {
                body_stack.set_visible_child_name(t);
                actions_stack.set_visible_child_name(t);
                settings::update(|s| s.panel_tab = t.into());
            }
            let current = body_stack.visible_child_name().map(|s| s.to_string()).unwrap_or_default();
            for (b, name) in [(&tab_log, "log"), (&tab_transfers, "transfers")] {
                if open && current == name {
                    b.add_css_class("selected");
                } else {
                    b.remove_css_class("selected");
                }
            }
            body.set_reveal_child(open);
            handle.set_visible(open);
            actions_stack.set_visible(open);
            btn_panel.set_icon_name(icons::pick(if open { icons::COLLAPSE } else { icons::EXPAND }));
            btn_panel.set_tooltip_text(Some(if open { "Paneli gizle (Ctrl+J)" } else { "Paneli göster (Ctrl+J)" }));
            settings::update(|s| s.panel_visible = open);
        })
    };
    set_panel(st.panel_visible, Some(if st.panel_tab == "transfers" { "transfers" } else { "log" }));
    for (b, name) in [(&tab_log, "log"), (&tab_transfers, "transfers")] {
        let (sp, body, bs) = (Rc::clone(&set_panel), body_rev.clone(), body_stack.clone());
        b.connect_clicked(move |_| {
            let same = bs.visible_child_name().as_deref() == Some(name);
            // Clicking the open tab closes the panel, like an IDE.
            sp(!(body.reveals_child() && same), Some(name));
        });
    }
    {
        let (sp, body) = (Rc::clone(&set_panel), body_rev.clone());
        btn_panel.connect_clicked(move |_| sp(!body.reveals_child(), None));
    }
    // Resize by dragging the top edge.
    {
        let drag = gtk4::GestureDrag::new();
        let start_h = Rc::new(std::cell::Cell::new(0));
        let (b, sh_) = (body.clone(), Rc::clone(&start_h));
        drag.connect_drag_begin(move |_, _, _| sh_.set(b.height()));
        let (b, sh_, win) = (body.clone(), Rc::clone(&start_h), window.clone());
        drag.connect_drag_update(move |_, _, dy| {
            let max = (win.height() - 260).max(120);
            b.set_height_request((sh_.get() - dy as i32).clamp(90, max));
        });
        let b = body.clone();
        drag.connect_drag_end(move |_, _, _| {
            let h = b.height_request();
            settings::update(|s| s.panel_height = h);
        });
        handle.add_controller(drag);
    }

    // ---------------------------------------------------------- sidebar
    let sidebar = gtk4::Box::builder()
        .orientation(gtk4::Orientation::Vertical)
        .spacing(4)
        .width_request(212)
        .hexpand(false)
        .css_classes(["sidebar"])
        .build();
    let brand = gtk4::Box::builder().orientation(gtk4::Orientation::Horizontal).spacing(10)
        .margin_start(6).margin_top(2).margin_bottom(14).build();
    let logo = gtk4::Image::from_icon_name("com.ensignsoft.Shift");
    logo.set_pixel_size(28);
    brand.append(&logo);
    brand.append(&gtk4::Label::builder().label("Shift").css_classes(["brand"]).build());
    sidebar.append(&brand);

    let nav = |icon: &[&'static str], label: &str, page: &str| -> gtk4::ToggleButton {
        let b = gtk4::ToggleButton::builder().css_classes(["nav-item"]).build();
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        row.append(&gtk4::Image::from_icon_name(icons::pick(icon)));
        row.append(&gtk4::Label::builder().label(label).xalign(0.0).hexpand(true).build());
        b.set_child(Some(&row));
        let stack = page_stack.clone();
        let name = page.to_string();
        b.connect_toggled(move |b| {
            if b.is_active() {
                stack.set_visible_child_name(&name);
            }
        });
        b
    };
    let nav_hosts = nav(icons::SERVER, "Sunucular", "hosts");
    let nav_files = nav(icons::FOLDER, "Dosyalar", "files");
    nav_files.set_group(Some(&nav_hosts));
    // Settings open as a modal dialog, not a page.
    let nav_settings = gtk4::Button::builder().css_classes(["nav-item"]).action_name("app.show-settings").build();
    {
        let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 12);
        row.append(&gtk4::Image::from_icon_name(icons::pick(icons::SLIDERS)));
        row.append(&gtk4::Label::builder().label("Ayarlar").xalign(0.0).hexpand(true).build());
        row.append(&gtk4::Label::builder().label("Ctrl+,").css_classes(["caption", "dim", "kbd"]).build());
        nav_settings.set_child(Some(&row));
    }
    nav_hosts.set_active(true);
    sidebar.append(&nav_hosts);
    sidebar.append(&nav_files);
    let sb_spacer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    sb_spacer.set_vexpand(true);
    sidebar.append(&sb_spacer);

    let conn_card = gtk4::Box::builder().orientation(gtk4::Orientation::Vertical).spacing(4)
        .css_classes(["card", "padded"]).margin_bottom(8).build();
    let conn_row = gtk4::Box::new(gtk4::Orientation::Horizontal, 8);
    let conn_dot = gtk4::Box::builder().css_classes(["status-dot"]).valign(gtk4::Align::Center).build();
    conn_row.append(&conn_dot);
    let conn_title = gtk4::Label::builder().label("Bağlı değil").xalign(0.0).css_classes(["heading"])
        .ellipsize(gtk4::pango::EllipsizeMode::Middle).build();
    conn_row.append(&conn_title);
    conn_card.append(&conn_row);
    let conn_sub = gtk4::Label::builder().label("Sunucular sayfasından bağlanın.").xalign(0.0).wrap(true).max_width_chars(18)
        .css_classes(["caption", "dim"]).build();
    conn_card.append(&conn_sub);
    sidebar.append(&conn_card);
    sidebar.append(&nav_settings);

    {
        let nh = nav_hosts.clone();
        remote_pane.placeholder_button.connect_clicked(move |_| nh.set_active(true));
    }

    // ----------------------------------------------------------- layout
    // Floating cards: sidebar and bottom panel sit inset on the window background.
    // One gap everywhere so card edges line up (same top, same bottom).
    sidebar.set_margin_start(GAP);
    sidebar.set_margin_top(GAP);
    sidebar.set_margin_bottom(GAP);
    panel.set_margin_start(GAP);
    panel.set_margin_end(GAP);
    panel.set_margin_bottom(GAP);
    let main_col = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    main_col.append(&page_stack);
    main_col.append(&panel);
    let main_layer = gtk4::Overlay::builder().child(&main_col).hexpand(true).build();
    main_layer.add_overlay(&hosts.editor);
    {
        // Leaving the Servers page closes its editor sheet.
        let close = Rc::clone(&hosts.close_editor);
        page_stack.connect_visible_child_name_notify(move |st| {
            if st.visible_child_name().as_deref() != Some("hosts") {
                close();
            }
        });
    }
    let sidebar_rev = gtk4::Revealer::builder()
        .child(&sidebar)
        .transition_type(gtk4::RevealerTransitionType::SlideRight)
        .transition_duration(240)
        .reveal_child(st.sidebar_visible)
        .build();
    if !csd {
        sidebar_btn.set_halign(gtk4::Align::Start);
        sidebar_btn.set_valign(gtk4::Align::End);
        sidebar_btn.set_margin_start(10);
        sidebar_btn.set_margin_bottom(10);
        sidebar_btn.add_css_class("osd-toggle");
        main_layer.add_overlay(&sidebar_btn);
    }
    let root = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    root.append(&sidebar_rev);
    root.append(&main_layer);
    toaster.overlay.set_child(Some(&root));
    toaster.overlay.add_css_class("window-content");
    toaster.overlay.set_overflow(gtk4::Overflow::Hidden);
    window.set_child(Some(&toaster.overlay));

    // Settings → live UI
    {
        let (lp, rp, tr) = (Rc::clone(&local_pane), Rc::clone(&remote_pane), Rc::clone(&transfers));
        let last_hidden = Rc::new(std::cell::Cell::new(st.local_show_hidden));
        *apply_settings.borrow_mut() = Some(Rc::new(move || {
            let s = settings::get();
            settings::apply_engine_tuning();
            with_theme(|t| t.set_style(style_from_settings()));
            // Dates, sort order, icon style and click behaviour.
            lp.populate();
            rp.populate();
            let compact = s.density == "compact";
            lp.set_compact(compact);
            rp.set_compact(compact);
            tr.auto_clear.set(s.auto_clear_transfers);
            if last_hidden.get() != s.local_show_hidden {
                last_hidden.set(s.local_show_hidden);
                lp.set_show_hidden(s.local_show_hidden);
            }
        }));
    }

    // ------------------------------------------------------- event pump
    {
        let (log_page, transfers, toaster, win) = (Rc::clone(&log_page), Rc::clone(&transfers), toaster.clone(), window.clone());
        let (lp, rp, gen) = (Rc::clone(&local_pane), Rc::clone(&remote_pane), Arc::clone(&shared.gen));
        let (files_server, files_dot, conn_title, conn_dot, conn_sub, btn_disc) =
            (files_server.clone(), files_dot.clone(), conn_title.clone(), conn_dot.clone(), conn_sub.clone(), btn_disconnect.clone());
        let (nav_files, badge) = (nav_files.clone(), badge.clone());
        let (dbg_up, dbg_down) = (Rc::clone(&start_upload), Rc::clone(&start_download));
        glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
            while let Ok(event) = rx.try_recv() {
                match event {
                    AppEvent::Log(lvl, msg) => log_page.append_log(&lvl, &msg),
                    AppEvent::Connected(ev_gen, server_id, banner, dir, show_hidden, local_dir, items) => {
                        if gen.load(Ordering::Relaxed) != ev_gen {
                            continue;
                        }
                        settings::update(|s| s.last_server_id = server_id.clone());
                        files_server.set_label(&banner);
                        files_dot.add_css_class("online");
                        conn_title.set_label(&banner);
                        conn_dot.add_css_class("online");
                        conn_sub.set_label("Bağlı");
                        btn_disc.set_visible(true);
                        win.set_title(Some(&format!("{} — Shift", banner)));
                        rp.set_connected(true);
                        rp.reset_history();
                        rp.set_show_hidden(show_hidden);
                        rp.set_subtitle(&banner);
                        rp.set_items(&dir, items);
                        lp.set_transfer_enabled(true);
                        if let Some(d) = local_dir {
                            let p = engine::expand_tilde(&d);
                            if p.is_dir() {
                                lp.go(p.to_string_lossy().to_string());
                            }
                        }
                        nav_files.set_active(true);
                        if let Ok(which) = std::env::var("SHIFT_DEBUG_MENU") {
                            let pane = if which.starts_with("remote") { Rc::clone(&rp) } else { Rc::clone(&lp) };
                            let more = which.ends_with("more");
                            glib::timeout_add_local_once(std::time::Duration::from_millis(600), move || pane.debug_menu(more));
                        }
                        // Debug aid: exercise the same transfer paths a drop uses.
                        if let Ok(p) = std::env::var("SHIFT_DEBUG_UPLOAD") {
                            let delay = std::env::var("SHIFT_DEBUG_DELAY_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                            let (up, d) = (Rc::clone(&dbg_up), dir.clone());
                            glib::timeout_add_local_once(std::time::Duration::from_millis(delay), move || up(vec![PathBuf::from(p)], d));
                        }
                        if let Ok(name) = std::env::var("SHIFT_DEBUG_DOWNLOAD") {
                            let items: Vec<FileItem> = rp_items(&rp, &name);
                            dbg_down(items, PathBuf::from(lp.current()));
                        }
                        gtk4::prelude::GtkWindowExt::set_focus(&win, None::<&gtk4::Widget>);
                        toaster.show(&format!("Bağlandı: {}", banner));
                    }
                    AppEvent::DirectoryListed(ev_gen, path, items) => {
                        if gen.load(Ordering::Relaxed) == ev_gen {
                            rp.set_items(&path, items);
                        }
                    }
                    AppEvent::RemoteRefresh(ev_gen, path, items) => {
                        if gen.load(Ordering::Relaxed) == ev_gen && rp.current() == path {
                            rp.set_items(&path, items);
                        }
                    }
                    AppEvent::LocalChanged(dir) => {
                        let cur = PathBuf::from(lp.current());
                        if cur == dir || dir.starts_with(&cur) {
                            lp.refresh();
                        }
                    }
                    AppEvent::Toast(msg) => toaster.show(&msg),
                    AppEvent::Notify(msg) => {
                        if settings::get().notify_transfers {
                            toaster.show(&msg);
                        }
                    }
                    AppEvent::Transfer(id, name, upload, state) => {
                        transfers.update(id, &name, upload, state);
                        let n = *transfers.active.borrow();
                        badge.set_visible(n > 0);
                        badge.set_label(&n.to_string());
                    }
                    AppEvent::Error(err) => {
                        let (err_copy, t) = (err.clone(), toaster.clone());
                        widgets::error(&win, &err, move || {
                            if let Some(display) = gtk4::gdk::Display::default() {
                                display.clipboard().set_text(&err_copy);
                            }
                            t.show("Hata mesajı panoya kopyalandı.");
                        });
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    }

    // Disconnect: UI responds at once, the old connection closes in the background.
    {
        let sh = shared.clone();
        let (win, log_page, transfers, rp, lp) = (window.clone(), Rc::clone(&log_page), Rc::clone(&transfers), Rc::clone(&remote_pane), Rc::clone(&local_pane));
        let (files_server, files_dot, conn_title, conn_dot, conn_sub) = (files_server.clone(), files_dot.clone(), conn_title.clone(), conn_dot.clone(), conn_sub.clone());
        let hosts_reload = Rc::clone(&hosts.reload);
        btn_disconnect.connect_clicked(move |b| {
            transfers.cancel_all();
            sh.gen.fetch_add(1, Ordering::Relaxed);
            *sh.profile.lock().unwrap_or_else(|e| e.into_inner()) = None;
            let conn = Arc::clone(&sh.conn);
            std::thread::spawn(move || drop(conn.lock().unwrap_or_else(|e| e.into_inner()).take()));
            b.set_visible(false);
            files_server.set_label("Bağlı değil");
            files_dot.remove_css_class("online");
            conn_title.set_label("Bağlı değil");
            conn_dot.remove_css_class("online");
            conn_sub.set_label("Sunucular sayfasından bağlanın.");
            win.set_title(Some("Shift"));
            rp.set_connected(false);
            rp.set_subtitle("");
            lp.set_transfer_enabled(false);
            hosts_reload();
            log_page.append_log("status", "Bağlantı sonlandırıldı.");
        });
    }

    // Keep idle sessions open: shared hosts drop the control connection
    // after ~60 s without commands. Skips while a transfer holds the lock.
    {
        let sh = shared.clone();
        glib::timeout_add_seconds_local(5, move || {
            let st = settings::get();
            let sftp = sh.profile.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|p| p.proto == models::Protocol::Sftp).unwrap_or(false);
            let every = if sftp { st.sftp_keepalive_secs } else { st.ftp_keepalive_secs } as u64;
            if every > 0 && sh.idle_secs() >= every {
                let sh = sh.clone();
                std::thread::spawn(move || {
                    if let Ok(mut lock) = sh.conn.try_lock() {
                        if let Some(c) = lock.as_mut() {
                            if BackendEngine::keepalive(c).is_ok() {
                                sh.touch();
                            }
                        }
                    }
                });
            }
            glib::ControlFlow::Continue
        });
    }

    // ---------------------------------------------------------- actions
    let act = gio::SimpleAction::new("site-manager", None);
    let (nh, nav_h) = (Rc::clone(&hosts.new_host), nav_hosts.clone());
    act.connect_activate(move |_, _| {
        nav_h.set_active(true);
        nh();
    });
    app.add_action(&act);
    app.set_accels_for_action("app.site-manager", &["<Control>n"]);

    let act = gio::SimpleAction::new_stateful("toggle-panel", None, &st.panel_visible.to_variant());
    {
        let (sp, body) = (Rc::clone(&set_panel), body_rev.clone());
        act.connect_activate(move |a, _| {
            let open = !body.reveals_child();
            sp(open, None);
            a.set_state(&open.to_variant());
        });
    }
    app.add_action(&act);
    app.set_accels_for_action("app.toggle-panel", &["<Control>j"]);

    let act = gio::SimpleAction::new_stateful("toggle-sidebar", None, &st.sidebar_visible.to_variant());
    {
        let rev = sidebar_rev.clone();
        act.connect_activate(move |a, _| {
            let open = !rev.reveals_child();
            rev.set_reveal_child(open);
            a.set_state(&open.to_variant());
            settings::update(|s| s.sidebar_visible = open);
        });
    }
    app.add_action(&act);
    app.set_accels_for_action("app.toggle-sidebar", &["<Control>b"]);

    let act = gio::SimpleAction::new("toggle-log", None);
    let sp = Rc::clone(&set_panel);
    act.connect_activate(move |_, _| sp(true, Some("log")));
    app.add_action(&act);

    let act = gio::SimpleAction::new("show-transfers", None);
    let sp = Rc::clone(&set_panel);
    act.connect_activate(move |_, _| sp(true, Some("transfers")));
    app.add_action(&act);

    let act = gio::SimpleAction::new("show-settings", None);
    {
        let (win, apply) = (window.clone(), Rc::clone(&apply_proxy));
        act.connect_activate(move |_, _| ui::settings_page::present(&win, csd, Rc::clone(&apply)));
    }
    app.add_action(&act);
    app.set_accels_for_action("app.show-settings", &["<Control>comma"]);
    for (name, nav_btn, accel) in [("show-hosts", &nav_hosts, "<Alt>1"), ("show-files", &nav_files, "<Alt>2")] {
        let act = gio::SimpleAction::new(name, None);
        let b = nav_btn.clone();
        act.connect_activate(move |_, _| b.set_active(true));
        app.add_action(&act);
        app.set_accels_for_action(&format!("app.{}", name), &[accel]);
    }

    let initial_mode = ui::theme::current_mode();
    let act = gio::SimpleAction::new_stateful("color-scheme", Some(glib::VariantTy::STRING), &initial_mode.to_variant());
    act.connect_activate(move |act, param| {
        let mode = param.and_then(|p| p.str()).unwrap_or("system").to_string();
        with_theme(|t| t.set_mode(&mode));
        act.set_state(&mode.to_variant());
    });
    app.add_action(&act);

    let act = gio::SimpleAction::new("about", None);
    let w_about = window.clone();
    act.connect_activate(move |_, _| {
        gtk4::AboutDialog::builder()
            .transient_for(&w_about)
            .modal(true)
            .program_name("Shift")
            .logo_icon_name("com.ensignsoft.Shift")
            .authors(["Ensignsoft Mühendislik Ekibi"])
            .version(env!("CARGO_PKG_VERSION"))
            .comments("FTP, FTPS ve SFTP dosya aktarım istemcisi.")
            .website("https://ensignsoft.com")
            .css_classes(["shift-dialog"])
            .build()
            .present();
    });
    app.add_action(&act);

    // Remember the window size.
    window.connect_close_request(|w| {
        let maximized = w.is_maximized();
        let (width, height) = w.default_size();
        settings::update(|s| {
            s.window_maximized = maximized;
            if !maximized && width > 0 && height > 0 {
                s.window_width = width;
                s.window_height = height;
            }
        });
        glib::Propagation::Proceed
    });

    window.present();

    if let Some(idx) = std::env::var("SHIFT_AUTOCONNECT").ok().and_then(|v| v.parse::<usize>().ok()) {
        if let Some(srv) = server_store::ServerStore::new().get_all().into_iter().nth(idx) {
            do_connect(srv);
        }
    } else if st.reconnect_last && !st.last_server_id.is_empty() {
        if let Some(srv) = server_store::ServerStore::new().get_all().into_iter().find(|s| s.id == st.last_server_id) {
            do_connect(srv);
        }
    }
    if let Ok(path) = std::env::var("SHIFT_SNAPSHOT") {
        debug_snapshot(&window, path);
    }
}

/// Debug helper: a FileItem of the remote pane's current listing by name.
fn rp_items(pane: &FilePane, name: &str) -> Vec<FileItem> {
    pane.items_named(name)
}

fn items_label_from(items: &[FileItem]) -> String {
    match items {
        [one] => format!("'{}'", one.name),
        many => format!("{} öğe", many.len()),
    }
}

fn confirm_delete<F: Fn() + 'static>(win: &gtk4::ApplicationWindow, label: &str, body: &str, run: F) {
    if settings::get().confirm_delete {
        widgets::confirm(win, &format!("{} silinsin mi?", label), body, "Sil", run);
    } else {
        run();
    }
}

fn delete_remote_recursive(c: &mut ClientConnection, path: &str, is_dir: bool, depth: u32) -> Result<(), String> {
    if is_dir && depth < 32 {
        for child in BackendEngine::list_directory(c, path)? {
            if child.name == "." || child.name == ".." {
                continue;
            }
            delete_remote_recursive(c, &child.path, child.is_dir, depth + 1)?;
        }
    }
    BackendEngine::delete_item(c, path, is_dir)
}

#[allow(clippy::too_many_arguments)]
fn upload_job(
    sh: &Shared,
    c: &mut ClientConnection,
    gen: u64,
    id: u64,
    display: &str,
    path: &Path,
    remote_dir: &str,
    policy: OverwritePolicy,
    cancel: &AtomicBool,
) {
    let base = path.parent().unwrap_or(Path::new("/")).to_path_buf();
    let (dirs, files) = if path.is_dir() {
        local_fs::walk(path)
    } else {
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        (Vec::new(), vec![(path.to_path_buf(), size)])
    };
    let total: u64 = files.iter().map(|f| f.1).sum();
    let mut progress = Progress::new(sh, id, display, true, total);
    let rel = |p: &Path| p.strip_prefix(&base).map(|r| r.to_string_lossy().to_string()).unwrap_or_default();

    for d in &dirs {
        let remote = join_path(remote_dir, &rel(d));
        let name = remote.rsplit('/').next().unwrap_or_default().to_string();
        // Already existing folders are fine.
        let _ = BackendEngine::create_directory(c, &parent_path(&remote), &name);
    }

    sh.log("status", format!("Yükleniyor: {} → {}", path.display(), remote_dir));
    let (mut done, mut skipped, mut sent) = (0u64, 0usize, 0usize);
    for (file, size) in &files {
        if cancel.load(Ordering::Relaxed) {
            progress.state(TransferState::Cancelled);
            return;
        }
        let mut remote_path = join_path(remote_dir, &rel(file));
        let rdir = parent_path(&remote_path);
        let fname = remote_path.rsplit('/').next().unwrap_or_default().to_string();
        if policy != OverwritePolicy::Overwrite && BackendEngine::remote_file_exists(c, &rdir, &fname) {
            if policy == OverwritePolicy::Skip {
                skipped += 1;
                done += size;
                sh.log("status", format!("Atlandı (zaten var): {}", remote_path));
                continue;
            }
            remote_path = join_path(&rdir, &unique_remote_name(c, &rdir, &fname));
        }
        let before = done;
        match BackendEngine::upload_file_with_progress(c, file, &remote_path, cancel, |d, _| progress.report(before + d)) {
            Ok(_) => {
                done = before + size;
                sent += 1;
            }
            Err(TransferError::Cancelled) => {
                progress.state(TransferState::Cancelled);
                sh.log("status", format!("Yükleme iptal edildi: {}", display));
                return;
            }
            Err(TransferError::Message(m)) => {
                progress.state(TransferState::Failed(m.clone()));
                sh.log("error", m.clone());
                sh.send(AppEvent::Error(m));
                sh.refresh_remote(c, gen, remote_dir);
                return;
            }
        }
    }
    if sent == 0 && skipped > 0 {
        progress.state(TransferState::Cancelled);
        sh.send(AppEvent::Toast(format!("Zaten var, atlandı: {}", display)));
    } else {
        progress.state(TransferState::Done { total: done });
        sh.log("response", format!("226 Yükleme tamamlandı: {} ({} dosya)", display, sent));
        sh.send(AppEvent::Notify(format!("Yüklendi: {}", display)));
    }
    sh.refresh_remote(c, gen, remote_dir);
}

#[allow(clippy::too_many_arguments)]
fn download_job(
    sh: &Shared,
    c: &mut ClientConnection,
    id: u64,
    display: &str,
    item: &FileItem,
    local_dir: &Path,
    policy: OverwritePolicy,
    cancel: &AtomicBool,
) {
    // (remote path, local path, size)
    let mut files: Vec<(String, PathBuf, u64)> = Vec::new();
    if item.is_dir {
        let mut stack = vec![(item.path.clone(), local_dir.join(&item.name), 0u32)];
        while let Some((rdir, ldir, depth)) = stack.pop() {
            if let Err(e) = std::fs::create_dir_all(&ldir) {
                let m = format!("Klasör oluşturulamadı ({}): {}", ldir.display(), e);
                progress_fail(sh, id, display, &m);
                return;
            }
            match BackendEngine::list_directory(c, &rdir) {
                Ok(children) => {
                    for ch in children {
                        if ch.name == "." || ch.name == ".." {
                            continue;
                        }
                        if ch.is_dir {
                            if depth < 32 {
                                stack.push((ch.path.clone(), ldir.join(&ch.name), depth + 1));
                            }
                        } else {
                            files.push((ch.path.clone(), ldir.join(&ch.name), ch.size));
                        }
                    }
                }
                Err(e) => {
                    progress_fail(sh, id, display, &e);
                    return;
                }
            }
        }
    } else {
        files.push((item.path.clone(), local_dir.join(&item.name), item.size));
    }

    let total: u64 = files.iter().map(|f| f.2).sum();
    let mut progress = Progress::new(sh, id, display, false, total);
    sh.log("status", format!("İndiriliyor: {} → {}", item.path, local_dir.display()));
    let (mut done, mut skipped, mut got) = (0u64, 0usize, 0usize);
    for (remote, local, size) in &files {
        if cancel.load(Ordering::Relaxed) {
            progress.state(TransferState::Cancelled);
            return;
        }
        let mut target = local.clone();
        if target.exists() {
            match policy {
                OverwritePolicy::Skip => {
                    skipped += 1;
                    done += size;
                    sh.log("status", format!("Atlandı (yerelde var): {}", target.display()));
                    continue;
                }
                OverwritePolicy::Rename => {
                    let dir = target.parent().unwrap_or(local_dir).to_path_buf();
                    let name = target.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    target = unique_local_path(&dir, &name);
                }
                OverwritePolicy::Overwrite => {}
            }
        }
        let before = done;
        match BackendEngine::download_file_with_progress(c, remote, &target, *size, cancel, |d, _| progress.report(before + d)) {
            Ok(_) => {
                done = before + size;
                got += 1;
            }
            Err(TransferError::Cancelled) => {
                progress.state(TransferState::Cancelled);
                sh.log("status", format!("İndirme iptal edildi: {}", display));
                sh.send(AppEvent::LocalChanged(local_dir.to_path_buf()));
                return;
            }
            Err(TransferError::Message(m)) => {
                progress.state(TransferState::Failed(m.clone()));
                sh.log("error", m.clone());
                sh.send(AppEvent::Error(m));
                sh.send(AppEvent::LocalChanged(local_dir.to_path_buf()));
                return;
            }
        }
    }
    if got == 0 && skipped > 0 {
        progress.state(TransferState::Cancelled);
        sh.send(AppEvent::Toast(format!("Yerelde zaten var, atlandı: {}", display)));
    } else {
        progress.state(TransferState::Done { total: done });
        sh.log("response", format!("226 İndirme tamamlandı: {} ({} dosya)", display, got));
        sh.send(AppEvent::Notify(format!("İndirildi: {}", display)));
    }
    sh.send(AppEvent::LocalChanged(local_dir.to_path_buf()));
}

fn progress_fail(sh: &Shared, id: u64, display: &str, msg: &str) {
    sh.send(AppEvent::Transfer(id, display.into(), false, TransferState::Failed(msg.into())));
    sh.log("error", msg);
    sh.send(AppEvent::Error(msg.into()));
}

/// Who draws the title bar. Settings → "Başlık çubuğu", overridable with
/// SHIFT_CSD=1/0. "auto": GNOME-family shells (no server-side decorations,
/// header bars expected) get Shift's own; elsewhere the window manager draws it.
fn use_client_side_decorations() -> bool {
    if let Ok(v) = std::env::var("SHIFT_CSD") {
        return v == "1" || v.eq_ignore_ascii_case("true");
    }
    match settings::get().titlebar.as_str() {
        "app" => return true,
        "desktop" => return false,
        _ => {}
    }
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    desktop
        .split(':')
        .any(|d| matches!(d, "gnome" | "gnome-classic" | "gnome-flashback" | "pantheon" | "budgie" | "budgie-desktop" | "unity" | "cosmic" | "phosh"))
}
/// Debug aid: SHIFT_SNAPSHOT=/tmp/x.png renders the window to a PNG and quits.
fn debug_snapshot(window: &gtk4::ApplicationWindow, path: String) {
    let window = window.clone();
    // SHIFT_ACTION=<app action> (e.g. site-manager, about) is triggered first;
    // every visible toplevel is then saved (<path>, <path>.1.png, ...).
    if let Ok(action) = std::env::var("SHIFT_ACTION") {
        let app = window.application();
        glib::timeout_add_local_once(std::time::Duration::from_millis(300), move || {
            if let Some(app) = app {
                app.activate_action(&action, None);
            }
        });
    }
    let delay = std::env::var("SHIFT_SNAPSHOT_DELAY").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
    glib::timeout_add_local_once(std::time::Duration::from_millis(delay), move || {
        if std::env::var("SHIFT_DUMP_TREE").is_ok() {
            fn dump(w: &gtk4::Widget, depth: usize, root: &gtk4::Widget) {
                if let Some(b) = w.compute_bounds(root) {
                    eprintln!("{}{} vis={} x={:.0} y={:.0} h={:.0} w={:.0}", "  ".repeat(depth), w.type_().name(), w.is_visible(), b.x(), b.y(), b.height(), b.width());
                }
                let mut c = w.first_child();
                while let Some(ch) = c { dump(&ch, depth + 1, root); c = ch.next_sibling(); }
            }
            dump(window.upcast_ref(), 0, window.upcast_ref());
        }
        // Open popovers (menus) are rendered too: <path>.menu.png
        fn popovers(w: &gtk4::Widget, out: &mut Vec<gtk4::Popover>) {
            if let Ok(p) = w.clone().downcast::<gtk4::Popover>() {
                if p.is_visible() {
                    out.push(p);
                }
            }
            let mut c = w.first_child();
            while let Some(ch) = c {
                popovers(&ch, out);
                c = ch.next_sibling();
            }
        }
        let mut pops = Vec::new();
        popovers(window.upcast_ref(), &mut pops);
        for (i, p) in pops.iter().enumerate() {
            if std::env::var_os("SHIFT_DUMP_TREE").is_some() {
                fn states(w: &gtk4::Widget, d: usize) {
                    eprintln!("{}{} {:?}", "  ".repeat(d), w.type_().name(), w.state_flags());
                    let mut c = w.first_child();
                    while let Some(ch) = c { states(&ch, d + 1); c = ch.next_sibling(); }
                }
                states(p.upcast_ref(), 0);
            }
            let paintable = gtk4::WidgetPaintable::new(Some(p));
            let snap = gtk4::Snapshot::new();
            paintable.snapshot(&snap, p.width() as f64, p.height() as f64);
            if let (Some(node), Some(renderer)) = (snap.to_node(), p.native().and_then(|n| n.renderer())) {
                let _ = renderer.render_texture(&node, None).save_to_png(format!("{}.menu{}.png", path, i));
            }
        }
        let mut wins: Vec<gtk4::Window> = vec![window.clone().upcast()];
        let tops = gtk4::Window::list_toplevels();
        for t in tops {
            if let Ok(w) = t.downcast::<gtk4::Window>() {
                if w.is_visible() && w != *window.upcast_ref::<gtk4::Window>() {
                    wins.push(w);
                }
            }
        }
        for (i, w) in wins.iter().enumerate() {
            let paintable = gtk4::WidgetPaintable::new(Some(w));
            let snap = gtk4::Snapshot::new();
            paintable.snapshot(&snap, w.width() as f64, w.height() as f64);
            if let (Some(node), Some(renderer)) = (snap.to_node(), w.native().and_then(|n| n.renderer())) {
                let texture = renderer.render_texture(&node, None);
                let out = if i == 0 { path.clone() } else { format!("{}.{}.png", path, i) };
                let _ = texture.save_to_png(&out);
            }
        }
        if let Some(app) = window.application() {
            app.quit();
        }
    });
}

fn split_stem_ext(name: &str) -> (&str, &str) {
    if let Some(dot) = name.rfind('.') {
        if dot > 0 {
            return (&name[..dot], &name[dot..]);
        }
    }
    (name, "")
}

fn unique_local_path(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let (stem, ext) = split_stem_ext(name);
    for idx in 1..10_000 {
        let candidate = dir.join(format!("{} ({}){}", stem, idx, ext));
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(name)
}

fn unique_remote_name(conn: &mut ClientConnection, remote_dir: &str, name: &str) -> String {
    let (stem, ext) = split_stem_ext(name);
    for idx in 1..10_000 {
        let candidate = format!("{}_{}{}", stem, idx, ext);
        if !BackendEngine::remote_file_exists(conn, remote_dir, &candidate) {
            return candidate;
        }
    }
    name.to_string()
}
