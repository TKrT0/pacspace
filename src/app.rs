use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver};
use std::thread;

use ratatui::layout::Rect;
use ratatui::widgets::{ListState, TableState};

use crate::system::{CacheDirInfo, ParuRepoInfo, SystemReport, scan_system, which};
use crate::theme::ThemeKind;

pub const SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Resumen = 0,
    Pacman = 1,
    Paru = 2,
    Sistema = 3,
    UserCache = 4,
    Auto = 5,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Resumen,
        Tab::Pacman,
        Tab::Paru,
        Tab::Sistema,
        Tab::UserCache,
        Tab::Auto,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Resumen => "1 Resumen",
            Tab::Pacman => "2 Pacman",
            Tab::Paru => "3 Paru",
            Tab::Sistema => "4 Sistema",
            Tab::UserCache => "5 ~/.cache",
            Tab::Auto => "6 Auto",
        }
    }

    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        Self::ALL[(self as usize + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParuSort {
    Size,
    Artifacts,
    Name,
    Status,
}

impl ParuSort {
    pub fn next(self) -> Self {
        match self {
            ParuSort::Size => ParuSort::Artifacts,
            ParuSort::Artifacts => ParuSort::Name,
            ParuSort::Name => ParuSort::Status,
            ParuSort::Status => ParuSort::Size,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ParuSort::Size => "Tamaño ↓",
            ParuSort::Artifacts => "Artefactos ↓",
            ParuSort::Name => "Nombre ↑",
            ParuSort::Status => "Estado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CacheSort {
    Size,
    Name,
}

impl CacheSort {
    pub fn next(self) -> Self {
        match self {
            CacheSort::Size => CacheSort::Name,
            CacheSort::Name => CacheSort::Size,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CacheSort::Size => "Tamaño ↓",
            CacheSort::Name => "Nombre ↑",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Warning,
    Error,
    Info,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub kind: ToastKind,
    pub msg: String,
    pub ttl: u16,
}

#[derive(Debug, Clone)]
pub enum ConfirmAction {
    QuickSafeClean,
    PacmanCmd { label: String, cmd: Vec<String> },
    ParuSafeClean,
    ParuDeleteNamed(Vec<String>),
    ParuWipeAll,
    RemoveOrphans,
    VacuumJournal { label: String, arg: String },
    DeleteUserCacheNamed(Vec<String>),
}

#[derive(Debug, Clone)]
pub struct ConfirmModal {
    pub title: String,
    pub lines: Vec<String>,
    pub danger: bool,
    pub action: ConfirmAction,
}

pub struct App {
    pub report: SystemReport,
    pub tab: Tab,
    pub theme: ThemeKind,

    pub resumen_state: ListState,
    pub pacman_state: ListState,
    pub pacman_pkg_state: TableState,
    pub paru_state: TableState,
    pub paru_marked: HashSet<String>,
    pub paru_sort: ParuSort,

    pub sistema_state: ListState,
    pub orphan_state: TableState,

    pub cache_state: TableState,
    pub cache_marked: HashSet<String>,
    pub cache_sort: CacheSort,

    pub auto_state: ListState,

    pub filter_active: bool,
    pub filter_query: String,

    pub confirm: Option<ConfirmModal>,
    pub show_help: bool,
    pub toast: Option<Toast>,

    pub scanning: bool,
    pub scan_rx: Option<Receiver<SystemReport>>,
    pub tick: usize,

    pub has_ncdu: bool,
    pub tab_rects: Vec<Rect>,
    pub main_list_rect: Rect,
}

impl App {
    pub fn new(theme: ThemeKind) -> Self {
        let mut app = Self {
            report: SystemReport::default(),
            tab: Tab::Resumen,
            theme,
            resumen_state: ListState::default(),
            pacman_state: ListState::default(),
            pacman_pkg_state: TableState::default(),
            paru_state: TableState::default(),
            paru_marked: HashSet::new(),
            paru_sort: ParuSort::Size,
            sistema_state: ListState::default(),
            orphan_state: TableState::default(),
            cache_state: TableState::default(),
            cache_marked: HashSet::new(),
            cache_sort: CacheSort::Size,
            auto_state: ListState::default(),
            filter_active: false,
            filter_query: String::new(),
            confirm: None,
            show_help: false,
            toast: None,
            scanning: false,
            scan_rx: None,
            tick: 0,
            has_ncdu: which("ncdu"),
            tab_rects: Vec::new(),
            main_list_rect: Rect::default(),
        };
        app.resumen_state.select(Some(0));
        app.pacman_state.select(Some(0));
        app.sistema_state.select(Some(0));
        app.auto_state.select(Some(0));
        app.start_async_scan();
        app
    }

    pub fn start_async_scan(&mut self) {
        if self.scanning {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.scanning = true;
        self.scan_rx = Some(rx);
        thread::spawn(move || {
            let rep = scan_system();
            let _ = tx.send(rep);
        });
    }

    pub fn poll_scan(&mut self) -> bool {
        if let Some(rx) = &self.scan_rx
            && let Ok(rep) = rx.try_recv()
        {
            let ms = rep.scan_ms;
            self.report = rep;
            self.scanning = false;
            self.scan_rx = None;
            self.paru_marked
                .retain(|n| self.report.paru_repos.iter().any(|r| &r.name == n));
            self.cache_marked
                .retain(|n| self.report.user_cache_dirs.iter().any(|d| &d.name == n));
            self.clamp_selections();
            if self.toast.is_none() {
                self.notify(ToastKind::Info, format!("Escaneo listo en {ms} ms"));
            }
            return true;
        }
        false
    }

    pub fn on_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if let Some(toast) = &mut self.toast {
            if toast.ttl > 0 {
                toast.ttl -= 1;
            } else {
                self.toast = None;
            }
        }
    }

    pub fn spinner(&self) -> &'static str {
        SPINNER_FRAMES[self.tick % SPINNER_FRAMES.len()]
    }

    pub fn notify(&mut self, kind: ToastKind, msg: impl Into<String>) {
        self.toast = Some(Toast {
            kind,
            msg: msg.into(),
            ttl: 60, // ~5s at 80ms tick
        });
    }

    pub fn visible_paru_repos(&self) -> Vec<&ParuRepoInfo> {
        let q = self.filter_query.trim().to_ascii_lowercase();
        let mut items: Vec<&ParuRepoInfo> = self
            .report
            .paru_repos
            .iter()
            .filter(|r| q.is_empty() || r.name.to_ascii_lowercase().contains(&q))
            .collect();
        match self.paru_sort {
            ParuSort::Size => items.sort_by(|a, b| b.size.cmp(&a.size)),
            ParuSort::Artifacts => items.sort_by(|a, b| b.cleanable_size.cmp(&a.cleanable_size)),
            ParuSort::Name => items.sort_by(|a, b| a.name.cmp(&b.name)),
            ParuSort::Status => items.sort_by(|a, b| a.installed.cmp(&b.installed).then(b.size.cmp(&a.size))),
        }
        items
    }

    pub fn visible_cache_dirs(&self) -> Vec<&CacheDirInfo> {
        let q = self.filter_query.trim().to_ascii_lowercase();
        let mut items: Vec<&CacheDirInfo> = self
            .report
            .user_cache_dirs
            .iter()
            .filter(|d| q.is_empty() || d.name.to_ascii_lowercase().contains(&q))
            .collect();
        match self.cache_sort {
            CacheSort::Size => items.sort_by(|a, b| b.size.cmp(&a.size)),
            CacheSort::Name => items.sort_by(|a, b| a.name.cmp(&b.name)),
        }
        items
    }

    pub fn clamp_selections(&mut self) {
        let paru_len = self.visible_paru_repos().len();
        if paru_len == 0 {
            self.paru_state.select(None);
        } else {
            let cur = self.paru_state.selected().unwrap_or(0);
            self.paru_state.select(Some(cur.min(paru_len - 1)));
        }

        let cache_len = self.visible_cache_dirs().len();
        if cache_len == 0 {
            self.cache_state.select(None);
        } else {
            let cur = self.cache_state.selected().unwrap_or(0);
            self.cache_state.select(Some(cur.min(cache_len - 1)));
        }

        if self.report.pacman_top_pkgs.is_empty() {
            self.pacman_pkg_state.select(None);
        } else {
            let cur = self.pacman_pkg_state.selected().unwrap_or(0);
            self.pacman_pkg_state
                .select(Some(cur.min(self.report.pacman_top_pkgs.len() - 1)));
        }

        if self.report.orphans.is_empty() {
            self.orphan_state.select(None);
        } else {
            let cur = self.orphan_state.selected().unwrap_or(0);
            self.orphan_state
                .select(Some(cur.min(self.report.orphans.len() - 1)));
        }
    }

    pub fn set_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.filter_active = false;
            self.filter_query.clear();
            self.clamp_selections();
        }
    }
}
