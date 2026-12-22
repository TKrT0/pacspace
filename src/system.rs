use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::thread;

use regex::Regex;
use walkdir::WalkDir;

pub const PACMAN_CACHE: &str = "/var/cache/pacman/pkg";
pub const SYS_PARU_CONF: &str = "/etc/paru.conf";
pub const PARU_TIMER_NAME: &str = "pacspace-paru-clean.timer";
pub const PARU_SERVICE_NAME: &str = "pacspace-paru-clean.service";
pub const PACMAN_HOOK_PATH: &str = "/etc/pacman.d/hooks/paccache-clean.hook";
pub const PACMAN_CONTRIB_CONF: &str = "/etc/conf.d/pacman-contrib";

pub fn home_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/home/jonathan"))
}

pub fn user_cache_dir() -> PathBuf {
    home_dir().join(".cache")
}

pub fn paru_cache_dir() -> PathBuf {
    user_cache_dir().join("paru")
}

pub fn paru_clone_dir() -> PathBuf {
    paru_cache_dir().join("clone")
}

pub fn user_paru_conf() -> PathBuf {
    home_dir().join(".config").join("paru").join("paru.conf")
}

pub fn user_systemd_dir() -> PathBuf {
    home_dir().join(".config").join("systemd").join("user")
}

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut val = bytes as f64;
    for (idx, unit) in UNITS.iter().enumerate() {
        if val < 1024.0 || idx == UNITS.len() - 1 {
            return if idx == 0 {
                format!("{bytes} B")
            } else {
                format!("{val:.1} {unit}")
            };
        }
        val /= 1024.0;
    }
    format!("{val:.1} TiB")
}

pub fn parse_size_str(text: &str) -> u64 {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)([0-9]+(?:[.,][0-9]+)?)\s*([KMGTPE]?i?B|[KMGTPE])\b").unwrap()
    });
    let Some(caps) = re.captures(text) else {
        return 0;
    };
    let num: f64 = caps[1].replace(',', ".").parse().unwrap_or(0.0);
    let unit = caps[2].to_uppercase();
    let mult: f64 = match unit.as_str() {
        "B" => 1.0,
        "K" | "KIB" => 1024.0,
        "KB" => 1000.0,
        "M" | "MIB" => 1024.0_f64.powi(2),
        "MB" => 1000.0_f64.powi(2),
        "G" | "GIB" => 1024.0_f64.powi(3),
        "GB" => 1000.0_f64.powi(3),
        "T" | "TIB" => 1024.0_f64.powi(4),
        "TB" => 1000.0_f64.powi(4),
        _ => 1.0,
    };
    (num * mult).max(0.0) as u64
}

pub fn dir_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return meta.len();
    }
    WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter_map(|e| e.metadata().ok())
        .filter(|m| !m.is_dir())
        .map(|m| m.len())
        .sum()
}

pub fn top_children(path: &Path, limit: usize) -> Vec<ChildEntry> {
    let Ok(entries) = fs::read_dir(path) else {
        return Vec::new();
    };
    let mut list: Vec<ChildEntry> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if name == ".git" {
                return None;
            }
            let p = e.path();
            let is_dir = p.is_dir() && !p.is_symlink();
            let size = dir_size(&p);
            Some(ChildEntry { name, size, is_dir })
        })
        .collect();
    list.sort_by(|a, b| b.size.cmp(&a.size));
    list.truncate(limit);
    list
}

pub fn which(bin: &str) -> bool {
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            if dir.join(bin).is_file() {
                return true;
            }
        }
    }
    false
}

pub fn run_capture(program: &str, args: &[&str]) -> (i32, String, String) {
    let output = Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output();
    match output {
        Ok(out) => (
            out.status.code().unwrap_or(1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        ),
        Err(e) => (1, String::new(), e.to_string()),
    }
}

#[derive(Debug, Clone)]
pub struct ChildEntry {
    pub name: String,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
pub struct DiskMount {
    pub label: String,
    pub total: u64,
    pub used: u64,
    pub free: u64,
}

impl DiskMount {
    pub fn pct(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            (self.used as f64 / self.total as f64) * 100.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct PacmanPkgInfo {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct ParuRepoInfo {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub installed: bool,
    pub cleanable_size: u64,
    pub is_git: bool,
    pub top_files: Vec<ChildEntry>,
}

#[derive(Debug, Clone)]
pub struct OrphanInfo {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct CacheDirInfo {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub top_children: Vec<ChildEntry>,
}

#[derive(Debug, Clone, Default)]
pub struct AutoStatus {
    pub paru_clean_after: bool,
    pub paru_user_timer: bool,
    pub paccache_timer: bool,
    pub paccache_args: String,
    pub pacman_hook: bool,
    pub pacman_hook_file: String,
}

impl AutoStatus {
    pub fn active_count(&self) -> usize {
        [
            self.paru_clean_after,
            self.paru_user_timer,
            self.paccache_timer,
            self.pacman_hook,
        ]
        .into_iter()
        .filter(|&b| b)
        .count()
    }
}

#[derive(Debug, Clone, Default)]
pub struct SystemReport {
    pub mounts: Vec<DiskMount>,
    pub pacman_total: u64,
    pub pacman_pkgs: usize,
    pub pacman_top_pkgs: Vec<PacmanPkgInfo>,
    pub pacman_k2_save: u64,
    pub pacman_k2_count: usize,
    pub pacman_k1_save: u64,
    pub pacman_k1_count: usize,
    pub pacman_u_save: u64,
    pub pacman_u_count: usize,
    pub paru_total: u64,
    pub paru_repos: Vec<ParuRepoInfo>,
    pub orphans: Vec<OrphanInfo>,
    pub journal_size: u64,
    pub user_cache_total: u64,
    pub user_cache_dirs: Vec<CacheDirInfo>,
    pub auto: AutoStatus,
    pub scan_ms: u128,
}

impl SystemReport {
    pub fn paru_cleanable_total(&self) -> u64 {
        self.paru_repos
            .iter()
            .map(|r| if !r.installed { r.size } else { r.cleanable_size })
            .sum()
    }

    pub fn paru_uninstalled_count(&self) -> usize {
        self.paru_repos.iter().filter(|r| !r.installed).count()
    }

    pub fn orphans_total_size(&self) -> u64 {
        self.orphans.iter().map(|o| o.size).sum()
    }

    pub fn safe_reclaimable_total(&self) -> u64 {
        self.pacman_k2_save + self.pacman_u_save + self.paru_cleanable_total()
    }

    pub fn other_user_cache_total(&self) -> u64 {
        self.user_cache_total.saturating_sub(self.paru_total)
    }

    pub fn primary_mount(&self) -> Option<&DiskMount> {
        self.mounts.iter().max_by_key(|m| m.total)
    }
}

fn statvfs_disk(label: &str, path: &Path) -> Option<DiskMount> {
    let c_path = CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statvfs(c_path.as_ptr(), &mut st) };
    if rc != 0 {
        return None;
    }
    let frsize = if st.f_frsize > 0 { st.f_frsize } else { st.f_bsize } as u64;
    let total = (st.f_blocks as u64).saturating_mul(frsize);
    let free_all = (st.f_bfree as u64).saturating_mul(frsize);
    let avail = (st.f_bavail as u64).saturating_mul(frsize);
    let used = total.saturating_sub(free_all);
    Some(DiskMount {
        label: label.to_string(),
        total,
        used,
        free: avail,
    })
}

pub fn get_installed_packages() -> HashSet<String> {
    let (rc, out, _) = run_capture("pacman", &["-Qq"]);
    if rc != 0 {
        return HashSet::new();
    }
    out.lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect()
}

fn parse_paccache_dry(args: &[&str]) -> (usize, u64) {
    static RE: OnceLock<Regex> = OnceLock::new();
    if !which("paccache") {
        return (0, 0);
    }
    let (_, out, err) = run_capture("paccache", args);
    let combined = format!("{out}\n{err}");
    let re = RE.get_or_init(|| {
        Regex::new(r"(?i)(\d+)\s+candidates?\s+\(disk space saved:\s*([^)]+)\)").unwrap()
    });
    let Some(caps) = re.captures(&combined) else {
        return (0, 0);
    };
    let count = caps[1].parse::<usize>().unwrap_or(0);
    let bytes = parse_size_str(&caps[2]);
    (count, bytes)
}

fn estimate_paru_repo_cleanable(repo_dir: &Path, is_git: bool) -> u64 {
    let mut cleanable = 0u64;
    let mut counted: HashSet<PathBuf> = HashSet::new();

    for build_dir in ["src", "pkg"] {
        let p = repo_dir.join(build_dir);
        if let Ok(meta) = fs::symlink_metadata(&p)
            && !meta.file_type().is_symlink()
        {
            cleanable += dir_size(&p);
            counted.insert(p);
        }
    }

    if is_git {
        let dir_str = repo_dir.to_string_lossy();
        let (rc, out, _) = run_capture(
            "git",
            &["-c", "core.quotepath=false", "-C", &dir_str, "clean", "-fnx"],
        );
        if rc == 0 {
            for line in out.lines() {
                if let Some(rel) = line.strip_prefix("Would remove ") {
                    let target = repo_dir.join(rel.trim());
                    if counted.contains(&target) {
                        continue;
                    }
                    if let Ok(meta) = fs::symlink_metadata(&target)
                        && !meta.is_dir()
                    {
                        cleanable += meta.len();
                    }
                }
            }
        }
    }
    cleanable
}

pub fn check_paru_clean_after() -> bool {
    let mut files = Vec::new();
    let user_conf = user_paru_conf();
    let sys_conf = PathBuf::from(SYS_PARU_CONF);

    if user_conf.exists() {
        files.push(user_conf.clone());
        if let Ok(text) = fs::read_to_string(&user_conf) {
            for line in text.lines() {
                let s = line.trim();
                if s.to_ascii_lowercase().starts_with("include")
                    && let Some((_, rhs)) = s.split_once('=')
                {
                    let inc = PathBuf::from(rhs.trim());
                    if inc.exists() {
                        files.push(inc);
                    }
                }
            }
        }
    } else if sys_conf.exists() {
        files.push(sys_conf);
    }

    for conf in files {
        if let Ok(text) = fs::read_to_string(&conf) {
            for line in text.lines() {
                let code = line.split('#').next().unwrap_or("").trim();
                if code == "CleanAfter" {
                    return true;
                }
            }
        }
    }
    false
}

pub fn check_automation_status() -> AutoStatus {
    let mut status = AutoStatus {
        paru_clean_after: check_paru_clean_after(),
        ..Default::default()
    };

    let (rc, out, _) = run_capture("systemctl", &["--user", "is-enabled", PARU_TIMER_NAME]);
    if rc == 0 && matches!(out.trim(), "enabled" | "static") {
        status.paru_user_timer = true;
    } else {
        let link = user_systemd_dir()
            .join("timers.target.wants")
            .join(PARU_TIMER_NAME);
        status.paru_user_timer = link.exists() || fs::symlink_metadata(&link).is_ok();
    }

    let (rc, out, _) = run_capture("systemctl", &["is-enabled", "paccache.timer"]);
    status.paccache_timer = rc == 0 && out.trim() == "enabled";

    if let Ok(text) = fs::read_to_string(PACMAN_CONTRIB_CONF) {
        for line in text.lines() {
            if let Some(val) = line.trim().strip_prefix("PACCACHE_ARGS=") {
                status.paccache_args = val.trim().trim_matches('"').trim_matches('\'').to_string();
            }
        }
    }

    let hooks_dir = Path::new("/etc/pacman.d/hooks");
    if let Ok(entries) = fs::read_dir(hooks_dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().and_then(|s| s.to_str()) == Some("hook")
                && let Ok(content) = fs::read_to_string(&p)
                && content.contains("paccache")
            {
                status.pacman_hook = true;
                status.pacman_hook_file = p.to_string_lossy().into_owned();
                break;
            }
        }
    }

    status
}

fn scan_mounts() -> Vec<DiskMount> {
    let mut mounts: Vec<DiskMount> = Vec::new();
    let mut seen_devs = HashSet::new();
    let home = home_dir();

    for (label, path) in [("/", Path::new("/")), ("/home", home.as_path())] {
        if let Ok(meta) = fs::metadata(path)
            && seen_devs.insert(meta.dev())
            && let Some(mount) = statvfs_disk(label, path)
        {
            // Deduplicar subvolúmenes Btrfs que comparten el mismo pool (mismo total y libre)
            if let Some(existing) = mounts
                .iter_mut()
                .find(|m| m.total == mount.total && m.free.abs_diff(mount.free) < 8 * 1024 * 1024)
            {
                existing.label = "/ + /home".to_string();
            } else {
                mounts.push(mount);
            }
        }
    }
    mounts
}

fn scan_pacman() -> (u64, usize, Vec<PacmanPkgInfo>, (usize, u64), (usize, u64), (usize, u64)) {
    let mut total = 0u64;
    let mut pkgs = 0usize;
    let mut top: Vec<PacmanPkgInfo> = Vec::new();

    if let Ok(entries) = fs::read_dir(PACMAN_CACHE) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata()
                && meta.is_file()
            {
                let sz = meta.len();
                total += sz;
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.ends_with(".sig") {
                    pkgs += 1;
                    let clean_name = name
                        .trim_end_matches(".zst")
                        .trim_end_matches(".xz")
                        .trim_end_matches(".pkg.tar")
                        .to_string();
                    top.push(PacmanPkgInfo {
                        name: clean_name,
                        size: sz,
                    });
                }
            }
        }
    }
    top.sort_by(|a, b| b.size.cmp(&a.size));
    top.truncate(20);

    let (k2, k1, ku) = thread::scope(|s| {
        let h2 = s.spawn(|| parse_paccache_dry(&["-dk2"]));
        let h1 = s.spawn(|| parse_paccache_dry(&["-dk1"]));
        let hu = s.spawn(|| parse_paccache_dry(&["-duk0"]));
        (
            h2.join().unwrap_or((0, 0)),
            h1.join().unwrap_or((0, 0)),
            hu.join().unwrap_or((0, 0)),
        )
    });

    (total, pkgs, top, k2, k1, ku)
}

fn scan_paru() -> (u64, Vec<ParuRepoInfo>) {
    let installed = get_installed_packages();
    let paru_cache = paru_cache_dir();
    let paru_clone = paru_clone_dir();
    let total = if paru_cache.is_dir() {
        dir_size(&paru_cache)
    } else {
        0
    };

    let mut repos = Vec::new();
    if let Ok(entries) = fs::read_dir(&paru_clone) {
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let size = dir_size(&p);
            let is_inst = installed.contains(&name);
            let is_git = p.join(".git").exists();
            let cleanable_size = if !is_inst {
                size
            } else {
                estimate_paru_repo_cleanable(&p, is_git)
            };
            let top_files = top_children(&p, 8);
            repos.push(ParuRepoInfo {
                name,
                path: p,
                size,
                installed: is_inst,
                cleanable_size,
                is_git,
                top_files,
            });
        }
        repos.sort_by(|a, b| b.size.cmp(&a.size));
    }
    (total, repos)
}

fn scan_orphans() -> Vec<OrphanInfo> {
    let (rc, out, _) = run_capture("pacman", &["-Qtdq"]);
    if rc != 0 || out.trim().is_empty() {
        return Vec::new();
    }
    let names: Vec<String> = out
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    let mut sizes: HashMap<String, u64> = HashMap::new();
    let mut qi_args: Vec<&str> = vec!["-Qi"];
    for n in &names {
        qi_args.push(n.as_str());
    }
    let (rc2, info_out, _) = run_capture("pacman", &qi_args);
    if rc2 == 0 {
        let mut cur_name = String::new();
        for line in info_out.lines() {
            if let Some(val) = line.strip_prefix("Name")
                && let Some((_, v)) = val.split_once(':')
            {
                cur_name = v.trim().to_string();
            } else if let Some(val) = line.strip_prefix("Installed Size")
                && let Some((_, v)) = val.split_once(':')
                && !cur_name.is_empty()
            {
                sizes.insert(cur_name.clone(), parse_size_str(v.trim()));
            }
        }
    }
    let mut orphans: Vec<OrphanInfo> = names
        .into_iter()
        .map(|n| {
            let sz = sizes.get(&n).copied().unwrap_or(0);
            OrphanInfo { name: n, size: sz }
        })
        .collect();
    orphans.sort_by(|a, b| b.size.cmp(&a.size));
    orphans
}

fn scan_user_cache() -> (u64, Vec<CacheDirInfo>) {
    let ucache = user_cache_dir();
    let mut total = 0u64;
    let mut dirs_vec = Vec::new();
    if let Ok(entries) = fs::read_dir(&ucache) {
        for entry in entries.flatten() {
            let p = entry.path();
            let sz = dir_size(&p);
            total += sz;
            dirs_vec.push(CacheDirInfo {
                name: entry.file_name().to_string_lossy().into_owned(),
                path: p,
                size: sz,
                top_children: Vec::new(),
            });
        }
        dirs_vec.sort_by(|a, b| b.size.cmp(&a.size));
        // Precalcula los hijos más pesados de los 15 directorios principales para el inspector
        for item in dirs_vec.iter_mut().take(15) {
            if item.path.is_dir() && !item.path.is_symlink() {
                item.top_children = top_children(&item.path, 8);
            }
        }
    }
    (total, dirs_vec)
}

/// Escanea todo el sistema en paralelo usando hilos nativos de Rust.
pub fn scan_system() -> SystemReport {
    let started = std::time::Instant::now();

    let (mounts, pacman, paru, orphans, journal, ucache, auto) = thread::scope(|s| {
        let h_mounts = s.spawn(scan_mounts);
        let h_pacman = s.spawn(scan_pacman);
        let h_paru = s.spawn(scan_paru);
        let h_orphans = s.spawn(scan_orphans);
        let h_journal = s.spawn(|| {
            let (rc, out, _) = run_capture("journalctl", &["--disk-usage"]);
            if rc == 0 { parse_size_str(&out) } else { 0 }
        });
        let h_ucache = s.spawn(scan_user_cache);
        let h_auto = s.spawn(check_automation_status);

        (
            h_mounts.join().unwrap_or_default(),
            h_pacman
                .join()
                .unwrap_or((0, 0, Vec::new(), (0, 0), (0, 0), (0, 0))),
            h_paru.join().unwrap_or((0, Vec::new())),
            h_orphans.join().unwrap_or_default(),
            h_journal.join().unwrap_or(0),
            h_ucache.join().unwrap_or((0, Vec::new())),
            h_auto.join().unwrap_or_default(),
        )
    });

    SystemReport {
        mounts,
        pacman_total: pacman.0,
        pacman_pkgs: pacman.1,
        pacman_top_pkgs: pacman.2,
        pacman_k2_count: pacman.3.0,
        pacman_k2_save: pacman.3.1,
        pacman_k1_count: pacman.4.0,
        pacman_k1_save: pacman.4.1,
        pacman_u_count: pacman.5.0,
        pacman_u_save: pacman.5.1,
        paru_total: paru.0,
        paru_repos: paru.1,
        orphans,
        journal_size: journal,
        user_cache_total: ucache.0,
        user_cache_dirs: ucache.1,
        auto,
        scan_ms: started.elapsed().as_millis(),
    }
}

pub fn clean_paru_repo_artifacts(repo: &ParuRepoInfo, dry_run: bool) -> (u64, Vec<String>) {
    if dry_run {
        return (
            repo.cleanable_size,
            vec![format!(
                "[dry-run] {}: ~{}",
                repo.name,
                human_size(repo.cleanable_size)
            )],
        );
    }
    let before = dir_size(&repo.path);
    let mut notes = Vec::new();
    for build_dir in ["src", "pkg"] {
        let p = repo.path.join(build_dir);
        if let Ok(meta) = fs::symlink_metadata(&p)
            && !meta.file_type().is_symlink()
        {
            let _ = fs::remove_dir_all(&p);
            notes.push(format!("Eliminado {}/{}/", repo.name, build_dir));
        }
    }
    if repo.is_git {
        let dir_str = repo.path.to_string_lossy();
        let _ = run_capture("git", &["-C", &dir_str, "clean", "-fx"]);
    }
    let after = dir_size(&repo.path);
    let freed = before.saturating_sub(after);
    if freed > 0 {
        notes.push(format!("{}: liberados {}", repo.name, human_size(freed)));
    }
    (freed, notes)
}

pub fn clean_paru_safe(remove_uninstalled: bool, dry_run: bool) -> (u64, Vec<String>) {
    let clone_dir = paru_clone_dir();
    if !clone_dir.is_dir() {
        return (0, vec!["No existe ~/.cache/paru/clone".to_string()]);
    }
    let installed = get_installed_packages();
    let mut entries: Vec<_> = fs::read_dir(&clone_dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .collect();
    entries.sort_by_key(|e| e.file_name());

    let mut total_freed = 0u64;
    let mut logs = Vec::new();

    for entry in entries {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_inst = installed.contains(&name);

        if !is_inst && remove_uninstalled {
            let sz = dir_size(&p);
            total_freed += sz;
            if dry_run {
                logs.push(format!(
                    "[dry-run] Eliminar repo desinstalado: {} ({})",
                    name,
                    human_size(sz)
                ));
            } else {
                let _ = fs::remove_dir_all(&p);
                logs.push(format!(
                    "Eliminado repo desinstalado: {} ({})",
                    name,
                    human_size(sz)
                ));
            }
        } else {
            let is_git = p.join(".git").exists();
            let cleanable = estimate_paru_repo_cleanable(&p, is_git);
            let repo = ParuRepoInfo {
                name,
                path: p.clone(),
                size: dir_size(&p),
                installed: is_inst,
                cleanable_size: cleanable,
                is_git,
                top_files: Vec::new(),
            };
            let (freed, notes) = clean_paru_repo_artifacts(&repo, dry_run);
            total_freed += freed;
            logs.extend(notes);
        }
    }

    (total_freed, logs)
}

pub fn toggle_paru_clean_after(enable: bool) -> String {
    let conf = user_paru_conf();
    if let Some(parent) = conf.parent() {
        let _ = fs::create_dir_all(parent);
    }

    if !conf.exists() {
        if enable {
            let content = "# Extiende la configuración del sistema (/etc/paru.conf)\n\
Include = /etc/paru.conf\n\n\
[options]\n\
CleanAfter\n";
            if let Err(e) = fs::write(&conf, content) {
                return format!("Error escribiendo paru.conf: {e}");
            }
            return "CleanAfter activado en ~/.config/paru/paru.conf".to_string();
        }
        return "CleanAfter ya estaba desactivado.".to_string();
    }

    let text = fs::read_to_string(&conf).unwrap_or_default();
    let mut out_lines: Vec<String> = Vec::new();
    let mut found = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed == "CleanAfter" || trimmed == "#CleanAfter" {
            found = true;
            out_lines.push(if enable { "CleanAfter" } else { "#CleanAfter" }.to_string());
        } else {
            out_lines.push(line.to_string());
        }
    }
    if enable && !found {
        if let Some(pos) = out_lines.iter().position(|l| l.trim() == "[options]") {
            out_lines.insert(pos + 1, "CleanAfter".to_string());
        } else {
            out_lines.push(String::new());
            out_lines.push("[options]".to_string());
            out_lines.push("CleanAfter".to_string());
        }
    }
    let final_text = format!("{}\n", out_lines.join("\n"));
    match fs::write(&conf, final_text) {
        Ok(()) => format!(
            "CleanAfter {} en ~/.config/paru/paru.conf",
            if enable { "activado" } else { "desactivado" }
        ),
        Err(e) => format!("Error actualizando paru.conf: {e}"),
    }
}

pub fn ensure_paru_user_units() -> std::io::Result<()> {
    let dir = user_systemd_dir();
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join(PARU_SERVICE_NAME),
        "[Unit]\n\
Description=Clean stale Paru AUR cache artifacts (pacspace)\n\n\
[Service]\n\
Type=oneshot\n\
ExecStart=%h/.local/bin/pacspace --auto-paru\n\
Nice=19\n\
IOSchedulingClass=idle\n",
    )?;
    fs::write(
        dir.join(PARU_TIMER_NAME),
        "[Unit]\n\
Description=Weekly cleanup of Paru AUR build cache (pacspace)\n\n\
[Timer]\n\
OnCalendar=weekly\n\
AccuracySec=1h\n\
Persistent=true\n\n\
[Install]\n\
WantedBy=timers.target\n",
    )?;
    Ok(())
}

pub fn toggle_paru_user_timer(enable: bool) -> String {
    if let Err(e) = ensure_paru_user_units() {
        return format!("Error creando units systemd de usuario: {e}");
    }
    let _ = run_capture("systemctl", &["--user", "daemon-reload"]);
    let action = if enable { "enable" } else { "disable" };
    let (rc, _, err) = run_capture("systemctl", &["--user", action, "--now", PARU_TIMER_NAME]);
    if rc == 0 {
        return format!(
            "Timer de usuario {PARU_TIMER_NAME} {}.",
            if enable { "activado" } else { "desactivado" }
        );
    }

    let wants = user_systemd_dir().join("timers.target.wants");
    let link = wants.join(PARU_TIMER_NAME);
    if enable {
        let _ = fs::create_dir_all(&wants);
        if fs::symlink_metadata(&link).is_err() {
            let _ = std::os::unix::fs::symlink(format!("../{PARU_TIMER_NAME}"), &link);
        }
        format!(
            "Enlace del timer creado en {} (activo en sesión systemd).",
            link.display()
        )
    } else {
        let _ = fs::remove_file(&link);
        format!("Timer desactivado ({}).", err.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_human_size() {
        assert_eq!(human_size(0), "0 B");
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(1024), "1.0 KiB");
        assert_eq!(human_size(1536), "1.5 KiB");
        assert_eq!(human_size(1024 * 1024 * 2), "2.0 MiB");
        assert_eq!(human_size(1024 * 1024 * 1024), "1.0 GiB");
    }

    #[test]
    fn test_parse_size_str() {
        assert_eq!(parse_size_str("384.21 MiB"), (384.21 * 1024.0 * 1024.0) as u64);
        assert_eq!(parse_size_str("1.8 GiB"), (1.8 * 1024.0 * 1024.0 * 1024.0) as u64);
        assert_eq!(parse_size_str("Archived journals take up 42.9M."), (42.9 * 1024.0 * 1024.0) as u64);
        assert_eq!(parse_size_str("no numbers here"), 0);
    }
}
