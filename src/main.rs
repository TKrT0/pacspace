mod app;
mod config;
mod system;
mod theme;
mod ui;

use std::fs;
use std::io::{self, IsTerminal, Write};
use std::process::Command;
use std::time::Duration;

use anyhow::Result;
use clap::Parser;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    MouseButton, MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::app::{App, ConfirmAction, ConfirmModal, Tab, ToastKind};
use crate::system::{
    DevCacheKind, JOURNAL_LIMIT_CONF, PACMAN_HOOK_PATH, clean_dev_cache_non_interactive,
    clean_paru_safe, human_size, paru_clone_dir, scan_system, toggle_paru_clean_after,
    toggle_paru_user_timer, user_cache_dir,
};
use crate::theme::ThemeKind;

#[derive(Parser, Debug)]
#[command(
    name = "pacspace",
    version,
    about = "TUI moderna en Rust para gestionar caché y espacio de pacman, paru (AUR), huérfanos, journal, dev/flatpak y ~/.cache"
)]
struct Cli {
    /// Mostrar resumen de espacio y automatización en consola sin abrir la TUI
    #[arg(long)]
    status: bool,

    /// Limpieza segura no interactiva de ~/.cache/paru/clone (ideal para timer systemd)
    #[arg(long)]
    auto_paru: bool,

    /// Simular la limpieza automática de Paru sin borrar archivos
    #[arg(long)]
    dry_run: bool,

    /// Sobrescribir tema inicial de color: mocha, tokyo, nord
    #[arg(long)]
    theme: Option<String>,
}

fn print_status() {
    let r = scan_system();
    let tty = io::stdout().is_terminal();
    let (cyan, green, yellow, peach, dim, bold, reset) = if tty {
        (
            "\x1b[36m",
            "\x1b[32m",
            "\x1b[33m",
            "\x1b[38;5;216m",
            "\x1b[2m",
            "\x1b[1m",
            "\x1b[0m",
        )
    } else {
        ("", "", "", "", "", "", "")
    };

    println!(
        "{bold}{cyan}◆ pacspace v{}{reset} {dim}({} ms){reset}",
        env!("CARGO_PKG_VERSION"),
        r.scan_ms
    );
    for m in &r.mounts {
        println!(
            "  Disco {:<9}: {bold}{}{reset} / {} ({:.1}%) — Libre: {green}{}{reset}",
            m.label,
            human_size(m.used),
            human_size(m.total),
            m.pct(),
            human_size(m.free)
        );
    }
    println!();
    println!(
        "  {cyan}Caché Pacman{reset} : {bold}{:>9}{reset} ({} pkgs) │ k=2 ahorra {} │ k=1 ahorra {}",
        human_size(r.pacman_total),
        r.pacman_pkgs,
        human_size(r.pacman_k2_save),
        human_size(r.pacman_k1_save)
    );
    println!(
        "  {peach}Caché Paru{reset}   : {bold}{:>9}{reset} ({} repos, {} sin inst.) │ recuperable: {yellow}~{}{reset}",
        human_size(r.paru_total),
        r.paru_repos.len(),
        r.paru_uninstalled_count(),
        human_size(r.paru_cleanable_total())
    );
    println!(
        "  Cachés Dev   : {:>9} ({} ecosistemas)",
        human_size(r.dev_caches_total()),
        r.dev_caches.len()
    );
    println!(
        "  Huérfanos    : {:>9} ({} pkgs)",
        human_size(r.orphans_total_size()),
        r.orphans.len()
    );
    println!("  Journal      : {:>9}", human_size(r.journal_size));
    println!("  ~/.cache     : {:>9}", human_size(r.user_cache_total));
    println!();
    println!(
        "  {bold}Automatización ({}/5):{reset}",
        r.auto.active_count()
    );
    let flag = |on: bool| -> String {
        if on {
            format!("{green}● ON{reset}")
        } else {
            format!("{yellow}○ OFF{reset}")
        }
    };
    println!("    paru CleanAfter : {}", flag(r.auto.paru_clean_after));
    println!("    paru user timer : {}", flag(r.auto.paru_user_timer));
    println!("    paccache.timer  : {}", flag(r.auto.paccache_timer));
    println!(
        "    pacman hook     : {}{}",
        flag(r.auto.pacman_hook),
        if r.auto.pacman_hook {
            format!(" ({})", r.auto.pacman_hook_file)
        } else {
            String::new()
        }
    );
    println!(
        "    journal limit   : {}{}",
        flag(r.auto.journal_limit),
        if r.auto.journal_limit {
            format!(" ({})", r.auto.journal_max_use)
        } else {
            String::new()
        }
    );
}

fn restore_terminal() {
    let _ = disable_raw_mode();
    let mut out = io::stdout();
    let _ = execute!(out, DisableMouseCapture, LeaveAlternateScreen);
}

fn run_interactive_cmd(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    title: &str,
    program: &str,
    args: &[&str],
) -> Result<i32> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        DisableMouseCapture,
        LeaveAlternateScreen
    )?;
    terminal.show_cursor()?;

    println!("\n=== {title} ===");
    println!("$ {} {}\n", program, args.join(" "));
    let status = Command::new(program).args(args).status();
    let code = match status {
        Ok(s) => s.code().unwrap_or(0),
        Err(e) => {
            eprintln!("Error ejecutando comando: {e}");
            1
        }
    };

    print!("\n[Finalizado con código {code}] Pulsa Enter para volver a pacspace...");
    let _ = io::stdout().flush();
    let mut dummy = String::new();
    let _ = io::stdin().read_line(&mut dummy);

    enable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        EnterAlternateScreen,
        EnableMouseCapture
    )?;
    terminal.hide_cursor()?;
    terminal.clear()?;
    Ok(code)
}

fn move_index(cur: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let idx = cur.unwrap_or(0) as isize;
    Some((idx + delta).rem_euclid(len as isize) as usize)
}

fn move_active_list(app: &mut App, delta: isize) {
    match app.tab {
        Tab::Resumen => {
            let s = move_index(app.resumen_state.selected(), 5, delta);
            app.resumen_state.select(s);
        }
        Tab::Pacman => {
            let s = move_index(app.pacman_state.selected(), 4, delta);
            app.pacman_state.select(s);
        }
        Tab::Paru => {
            let len = app.visible_paru_repos().len();
            let s = move_index(app.paru_state.selected(), len, delta);
            app.paru_state.select(s);
        }
        Tab::Sistema => {
            let len = app.sistema_action_count();
            let s = move_index(app.sistema_state.selected(), len, delta);
            app.sistema_state.select(s);
        }
        Tab::UserCache => {
            let len = app.visible_cache_dirs().len();
            let s = move_index(app.cache_state.selected(), len, delta);
            app.cache_state.select(s);
        }
        Tab::Auto => {
            let s = move_index(app.auto_state.selected(), 6, delta);
            app.auto_state.select(s);
        }
    }
}

fn handle_row_click(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    col: u16,
    row: u16,
) -> Result<()> {
    let hb = app.list_hitbox;
    if hb.item_height == 0
        || col < hb.inner.x
        || col >= hb.inner.x + hb.inner.width
        || row < hb.inner.y + hb.header_rows
        || row >= hb.inner.y + hb.inner.height
    {
        return Ok(());
    }
    let rel_row = (row - (hb.inner.y + hb.header_rows)) / hb.item_height;

    match app.tab {
        Tab::Resumen => {
            let idx = app.resumen_state.offset() + rel_row as usize;
            if idx < 5 {
                let was_selected = app.resumen_state.selected() == Some(idx);
                app.resumen_state.select(Some(idx));
                if was_selected {
                    handle_enter(terminal, app)?;
                }
            }
        }
        Tab::Pacman => {
            let idx = app.pacman_state.offset() + rel_row as usize;
            if idx < 4 {
                app.pacman_state.select(Some(idx));
            }
        }
        Tab::Paru => {
            let len = app.visible_paru_repos().len();
            let idx = app.paru_state.offset() + rel_row as usize;
            if idx < len {
                app.paru_state.select(Some(idx));
            }
        }
        Tab::Sistema => {
            let len = app.sistema_action_count();
            let idx = app.sistema_state.offset() + rel_row as usize;
            if idx < len {
                app.sistema_state.select(Some(idx));
            }
        }
        Tab::UserCache => {
            let len = app.visible_cache_dirs().len();
            let idx = app.cache_state.offset() + rel_row as usize;
            if idx < len {
                app.cache_state.select(Some(idx));
            }
        }
        Tab::Auto => {
            let idx = app.auto_state.offset() + rel_row as usize;
            if idx < 6 {
                app.auto_state.select(Some(idx));
            }
        }
    }
    Ok(())
}

fn execute_confirm(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
    action: ConfirmAction,
) -> Result<()> {
    match action {
        ConfirmAction::QuickSafeClean => {
            let keep = app.config.paccache_keep;
            let (freed_paru, _) = clean_paru_safe(true, false);
            let pac_needed = if keep <= 1 {
                app.report.pacman_k1_count > 0 || app.report.pacman_u_count > 0
            } else {
                app.report.pacman_k2_count > 0 || app.report.pacman_u_count > 0
            };
            if pac_needed {
                let cmd = format!("sudo paccache -rk{keep} && sudo paccache -ruk0");
                let _ = run_interactive_cmd(
                    terminal,
                    &format!("Limpieza segura de caché de Pacman (k={keep})"),
                    "bash",
                    &["-c", &cmd],
                )?;
            }
            app.notify(
                ToastKind::Success,
                format!(
                    "Limpieza completada (Paru liberó {}).",
                    human_size(freed_paru)
                ),
            );
            app.start_async_scan();
        }
        ConfirmAction::PacmanCmd { label, cmd } => {
            let args: Vec<&str> = cmd.iter().skip(1).map(String::as_str).collect();
            let rc = run_interactive_cmd(terminal, &label, &cmd[0], &args)?;
            if rc == 0 {
                app.notify(ToastKind::Success, "Caché de Pacman actualizada.");
            } else if rc == 130 {
                app.notify(ToastKind::Warning, "Operación interrumpida por el usuario.");
            } else {
                app.notify(
                    ToastKind::Error,
                    format!("Comando finalizó con código {rc}."),
                );
            }
            app.start_async_scan();
        }
        ConfirmAction::ParuSafeClean => {
            app.spawn_async_op("Limpiando caché de Paru", || {
                let (freed, _) = clean_paru_safe(true, false);
                (
                    ToastKind::Success,
                    format!("Paru limpiado: {} liberados.", human_size(freed)),
                )
            });
        }
        ConfirmAction::ParuDeleteNamed(names) => {
            let targets: Vec<(std::path::PathBuf, u64)> = app
                .report
                .paru_repos
                .iter()
                .filter(|r| names.contains(&r.name))
                .map(|r| (r.path.clone(), r.size))
                .collect();
            app.paru_marked.clear();
            app.spawn_async_op("Eliminando repos de Paru", move || {
                let mut freed = 0u64;
                let count = targets.len();
                for (path, sz) in targets {
                    freed += sz;
                    let _ = fs::remove_dir_all(&path);
                }
                (
                    ToastKind::Success,
                    format!(
                        "Eliminadas {count} carpeta(s) de Paru ({}).",
                        human_size(freed)
                    ),
                )
            });
        }
        ConfirmAction::ParuWipeAll => {
            app.paru_marked.clear();
            app.spawn_async_op("Vaciando caché de Paru", || {
                let clone_dir = paru_clone_dir();
                let _ = fs::remove_dir_all(&clone_dir);
                let _ = fs::create_dir_all(&clone_dir);
                (ToastKind::Success, "Caché completa de Paru vaciada.".into())
            });
        }
        ConfirmAction::RemoveOrphans => {
            let mut args: Vec<String> = vec!["pacman".into(), "-Rns".into()];
            args.extend(app.report.orphans.iter().map(|o| o.name.clone()));
            let refs: Vec<&str> = args.iter().map(String::as_str).collect();
            let _ = run_interactive_cmd(terminal, "Eliminar paquetes huérfanos", "sudo", &refs)?;
            app.notify(ToastKind::Success, "Paquetes huérfanos actualizados.");
            app.start_async_scan();
        }
        ConfirmAction::VacuumJournal { label, arg } => {
            let _ = run_interactive_cmd(terminal, &label, "sudo", &["journalctl", &arg])?;
            app.notify(ToastKind::Success, "Journal limpiado.");
            app.start_async_scan();
        }
        ConfirmAction::CleanDevCache(dev) => {
            if dev.kind == DevCacheKind::Flatpak {
                let _ = run_interactive_cmd(
                    terminal,
                    "Limpiar runtimes Flatpak sin uso",
                    "flatpak",
                    &["uninstall", "--unused"],
                )?;
                app.notify(ToastKind::Success, "Limpieza de Flatpak finalizada.");
                app.start_async_scan();
            } else {
                let label = format!("Limpiando {}", dev.label);
                app.spawn_async_op(label, move || {
                    let (_, msg) = clean_dev_cache_non_interactive(&dev);
                    (ToastKind::Success, msg)
                });
            }
        }
        ConfirmAction::DeleteUserCacheNamed(names) => {
            let targets: Vec<(std::path::PathBuf, u64)> = app
                .report
                .user_cache_dirs
                .iter()
                .filter(|d| names.contains(&d.name))
                .map(|d| (d.path.clone(), d.size))
                .collect();
            app.cache_marked.clear();
            app.spawn_async_op("Eliminando cachés de usuario", move || {
                let mut freed = 0u64;
                let count = targets.len();
                for (path, sz) in targets {
                    freed += sz;
                    if let Ok(meta) = fs::symlink_metadata(&path) {
                        if meta.is_dir() && !meta.file_type().is_symlink() {
                            let _ = fs::remove_dir_all(&path);
                        } else {
                            let _ = fs::remove_file(&path);
                        }
                    }
                }
                (
                    ToastKind::Success,
                    format!(
                        "Eliminados {count} elemento(s) de ~/.cache ({}).",
                        human_size(freed)
                    ),
                )
            });
        }
    }
    Ok(())
}

fn handle_enter(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> Result<()> {
    if app.is_busy() {
        app.notify(
            ToastKind::Info,
            "Espera a que termine la limpieza en curso...",
        );
        return Ok(());
    }

    match app.tab {
        Tab::Resumen => {
            let target = match app.resumen_state.selected().unwrap_or(0) {
                0 => Tab::Pacman,
                1 => Tab::Paru,
                2 => Tab::Sistema,
                3 => Tab::UserCache,
                _ => Tab::Auto,
            };
            app.set_tab(target);
        }
        Tab::Pacman => {
            let r = &app.report;
            match app.pacman_state.selected().unwrap_or(0) {
                0 => {
                    app.confirm = Some(ConfirmModal {
                        title: "Confirmar Pacman (k=2)".into(),
                        lines: vec![
                            "Conservar últimas 2 versiones y borrar paquetes desinstalados.".into(),
                            format!(
                                "Ahorro estimado: ~{}",
                                human_size(r.pacman_k2_save + r.pacman_u_save)
                            ),
                        ],
                        danger: false,
                        action: ConfirmAction::PacmanCmd {
                            label: "paccache -rk2 && -ruk0".into(),
                            cmd: vec![
                                "bash".into(),
                                "-c".into(),
                                "sudo paccache -rk2 && sudo paccache -ruk0".into(),
                            ],
                        },
                    });
                }
                1 => {
                    app.confirm = Some(ConfirmModal {
                        title: "Confirmar Pacman (k=1)".into(),
                        lines: vec![
                            "Conservar última 1 versión y borrar paquetes desinstalados.".into(),
                            format!(
                                "Ahorro estimado: ~{}",
                                human_size(r.pacman_k1_save + r.pacman_u_save)
                            ),
                        ],
                        danger: false,
                        action: ConfirmAction::PacmanCmd {
                            label: "paccache -rk1 && -ruk0".into(),
                            cmd: vec![
                                "bash".into(),
                                "-c".into(),
                                "sudo paccache -rk1 && sudo paccache -ruk0".into(),
                            ],
                        },
                    });
                }
                2 => {
                    app.confirm = Some(ConfirmModal {
                        title: "Vaciar TODA la caché de Pacman".into(),
                        lines: vec![
                            format!(
                                "Se eliminarán ~{} de /var/cache/pacman/pkg.",
                                human_size(r.pacman_total)
                            ),
                            "No podrás hacer downgrade local sin conexión.".into(),
                        ],
                        danger: true,
                        action: ConfirmAction::PacmanCmd {
                            label: "Vaciar caché de Pacman (paccache -rk0)".into(),
                            cmd: vec!["sudo".into(), "paccache".into(), "-rk0".into()],
                        },
                    });
                }
                3 => {
                    let _ = run_interactive_cmd(
                        terminal,
                        "Vista previa dry-run (paccache -dv -k1)",
                        "paccache",
                        &["-dv", "-k1"],
                    )?;
                }
                _ => {}
            }
        }
        Tab::Paru => {
            app.confirm = Some(ConfirmModal {
                title: "Limpieza segura de Paru".into(),
                lines: vec![
                    "Borrará repos desinstalados y limpiará artefactos (git clean -fx + src/pkg)."
                        .into(),
                    format!(
                        "Espacio estimado a liberar: ~{}",
                        human_size(app.report.paru_cleanable_total())
                    ),
                ],
                danger: false,
                action: ConfirmAction::ParuSafeClean,
            });
        }
        Tab::Sistema => match app.sistema_state.selected().unwrap_or(0) {
            0 => {
                if app.report.orphans.is_empty() {
                    app.notify(ToastKind::Info, "No hay paquetes huérfanos para eliminar.");
                } else {
                    app.confirm = Some(ConfirmModal {
                        title: "Eliminar paquetes huérfanos".into(),
                        lines: vec![
                            format!(
                                "Se eliminarán {} paquete(s) con sudo pacman -Rns.",
                                app.report.orphans.len()
                            ),
                            format!(
                                "Espacio instalado: {}",
                                human_size(app.report.orphans_total_size())
                            ),
                        ],
                        danger: true,
                        action: ConfirmAction::RemoveOrphans,
                    });
                }
            }
            1 => {
                let _ = run_interactive_cmd(
                    terminal,
                    "Errores del arranque actual (journalctl -p err -b)",
                    "journalctl",
                    &["-p", "err", "-b", "--no-pager"],
                )?;
            }
            2 => {
                app.confirm = Some(ConfirmModal {
                    title: "Limpiar Journal (100 MiB)".into(),
                    lines: vec!["Ejecutará: sudo journalctl --vacuum-size=100M".into()],
                    danger: false,
                    action: ConfirmAction::VacuumJournal {
                        label: "Journal vacuum 100M".into(),
                        arg: "--vacuum-size=100M".into(),
                    },
                });
            }
            3 => {
                app.confirm = Some(ConfirmModal {
                    title: "Limpiar Journal (50 MiB)".into(),
                    lines: vec!["Ejecutará: sudo journalctl --vacuum-size=50M".into()],
                    danger: false,
                    action: ConfirmAction::VacuumJournal {
                        label: "Journal vacuum 50M".into(),
                        arg: "--vacuum-size=50M".into(),
                    },
                });
            }
            4 => {
                app.confirm = Some(ConfirmModal {
                    title: "Limpiar Journal (7 días)".into(),
                    lines: vec!["Ejecutará: sudo journalctl --vacuum-time=7d".into()],
                    danger: false,
                    action: ConfirmAction::VacuumJournal {
                        label: "Journal vacuum 7d".into(),
                        arg: "--vacuum-time=7d".into(),
                    },
                });
            }
            idx => {
                let dev_idx = idx - 5;
                if let Some(dev) = app.report.dev_caches.get(dev_idx).cloned() {
                    app.confirm = Some(ConfirmModal {
                        title: format!("Limpiar {}", dev.label),
                        lines: vec![
                            format!("Acción: {}", dev.detail),
                            format!("Tamaño actual detectado: {}", human_size(dev.size)),
                            "(Solo se limpia caché descargada/compilada; tus proyectos no se tocan.)"
                                .into(),
                        ],
                        danger: false,
                        action: ConfirmAction::CleanDevCache(dev),
                    });
                }
            }
        },
        Tab::UserCache => {}
        Tab::Auto => {
            let a = app.report.auto.clone();
            let keep = app.config.paccache_keep;
            match app.auto_state.selected().unwrap_or(0) {
                0 => {
                    let msg = toggle_paru_clean_after(!a.paru_clean_after);
                    app.notify(ToastKind::Success, msg);
                    app.start_async_scan();
                }
                1 => {
                    let msg = toggle_paru_user_timer(!a.paru_user_timer);
                    app.notify(ToastKind::Success, msg);
                    app.start_async_scan();
                }
                2 => {
                    if a.paccache_timer {
                        let _ = run_interactive_cmd(
                            terminal,
                            "Desactivar paccache.timer",
                            "sudo",
                            &["systemctl", "disable", "--now", "paccache.timer"],
                        )?;
                    } else {
                        let script = format!(
                            "sudo sed -i 's/^PACCACHE_ARGS=.*/PACCACHE_ARGS=\"-k {keep}\"/' /etc/conf.d/pacman-contrib && sudo systemctl enable --now paccache.timer"
                        );
                        let _ = run_interactive_cmd(
                            terminal,
                            &format!("Activar paccache.timer (-k {keep})"),
                            "bash",
                            &["-c", &script],
                        )?;
                    }
                    app.start_async_scan();
                }
                3 => {
                    if a.pacman_hook {
                        let target = if a.pacman_hook_file.is_empty() {
                            PACMAN_HOOK_PATH
                        } else {
                            a.pacman_hook_file.as_str()
                        };
                        let _ = run_interactive_cmd(
                            terminal,
                            "Eliminar hook de pacman",
                            "sudo",
                            &["rm", "-f", target],
                        )?;
                    } else {
                        let script = format!(
                            "mkdir -p /etc/pacman.d/hooks && cat <<'EOF' > {PACMAN_HOOK_PATH}\n\
[Trigger]\n\
Operation = Upgrade\n\
Operation = Install\n\
Operation = Remove\n\
Type = Package\n\
Target = *\n\n\
[Action]\n\
Description = Limpiando caché antigua de pacman (manteniendo últimas {keep} versiones)...\n\
When = PostTransaction\n\
Exec = /bin/sh -c '/usr/bin/paccache -rk{keep}; /usr/bin/paccache -ruk0'\n\
EOF"
                        );
                        let _ = run_interactive_cmd(
                            terminal,
                            &format!("Instalar hook de limpieza de pacman (-k {keep})"),
                            "sudo",
                            &["bash", "-c", &script],
                        )?;
                    }
                    app.start_async_scan();
                }
                4 => {
                    if a.journal_limit {
                        let _ = run_interactive_cmd(
                            terminal,
                            "Quitar límite permanente de Journal",
                            "sudo",
                            &[
                                "bash",
                                "-c",
                                &format!(
                                    "rm -f {JOURNAL_LIMIT_CONF} && systemctl restart systemd-journald"
                                ),
                            ],
                        )?;
                    } else {
                        let script = format!(
                            "mkdir -p /etc/systemd/journald.conf.d && printf '[Journal]\\nSystemMaxUse=100M\\n' > {JOURNAL_LIMIT_CONF} && systemctl restart systemd-journald"
                        );
                        let _ = run_interactive_cmd(
                            terminal,
                            "Activar límite permanente de Journal (100M)",
                            "sudo",
                            &["bash", "-c", &script],
                        )?;
                    }
                    app.start_async_scan();
                }
                5 => {
                    app.config.paccache_keep = if app.config.paccache_keep == 2 { 1 } else { 2 };
                    app.save_config_silent();
                    app.notify(
                        ToastKind::Success,
                        format!(
                            "Preferencia guardada: paccache_keep = {} en ~/.config/pacspace/config.toml",
                            app.config.paccache_keep
                        ),
                    );
                }
                _ => {}
            }
        }
    }
    Ok(())
}

fn run_tui(theme_override: Option<ThemeKind>) -> Result<()> {
    let orig_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        orig_hook(info);
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.hide_cursor()?;

    let res = run_event_loop(&mut terminal, theme_override);

    restore_terminal();
    terminal.show_cursor()?;
    res
}

fn run_event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    theme_override: Option<ThemeKind>,
) -> Result<()> {
    let mut app = App::new(theme_override);

    loop {
        app.poll_background();
        terminal.draw(|f| ui::draw(f, &mut app))?;

        if !event::poll(Duration::from_millis(80))? {
            app.on_tick();
            continue;
        }

        match event::read()? {
            Event::Mouse(mouse) => {
                if app.confirm.is_some() || app.show_help {
                    continue;
                }
                match mouse.kind {
                    MouseEventKind::Down(MouseButton::Left) => {
                        let mut hit_tab = false;
                        for (idx, rect) in app.tab_rects.iter().enumerate() {
                            if mouse.column >= rect.x
                                && mouse.column < rect.x + rect.width
                                && mouse.row == rect.y
                            {
                                app.set_tab(Tab::ALL[idx]);
                                hit_tab = true;
                                break;
                            }
                        }
                        if !hit_tab {
                            handle_row_click(terminal, &mut app, mouse.column, mouse.row)?;
                        }
                    }
                    MouseEventKind::ScrollDown => move_active_list(&mut app, 1),
                    MouseEventKind::ScrollUp => move_active_list(&mut app, -1),
                    _ => {}
                }
            }
            Event::Key(key) => {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
                    break;
                }

                if let Some(modal) = app.confirm.clone() {
                    match key.code {
                        KeyCode::Char('s')
                        | KeyCode::Char('S')
                        | KeyCode::Char('y')
                        | KeyCode::Char('Y')
                        | KeyCode::Enter => {
                            app.confirm = None;
                            execute_confirm(terminal, &mut app, modal.action)?;
                        }
                        KeyCode::Char('n')
                        | KeyCode::Char('N')
                        | KeyCode::Esc
                        | KeyCode::Char('q') => {
                            app.confirm = None;
                            app.notify(ToastKind::Info, "Acción cancelada.");
                        }
                        _ => {}
                    }
                    continue;
                }

                if app.show_help {
                    if matches!(
                        key.code,
                        KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q') | KeyCode::Enter
                    ) {
                        app.show_help = false;
                    }
                    continue;
                }

                if app.filter_active {
                    match key.code {
                        KeyCode::Enter => {
                            app.filter_active = false;
                            app.clamp_selections();
                        }
                        KeyCode::Esc => {
                            app.filter_active = false;
                            app.filter_query.clear();
                            app.clamp_selections();
                        }
                        KeyCode::Backspace => {
                            app.filter_query.pop();
                            app.clamp_selections();
                        }
                        KeyCode::Char(c) => {
                            app.filter_query.push(c);
                            app.clamp_selections();
                        }
                        _ => {}
                    }
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') | KeyCode::Char('Q') => break,
                    KeyCode::Char('?') => app.show_help = true,
                    KeyCode::Tab => app.set_tab(app.tab.next()),
                    KeyCode::BackTab => app.set_tab(app.tab.prev()),
                    KeyCode::Char('1') => app.set_tab(Tab::Resumen),
                    KeyCode::Char('2') => app.set_tab(Tab::Pacman),
                    KeyCode::Char('3') => app.set_tab(Tab::Paru),
                    KeyCode::Char('4') => app.set_tab(Tab::Sistema),
                    KeyCode::Char('5') => app.set_tab(Tab::UserCache),
                    KeyCode::Char('6') => app.set_tab(Tab::Auto),
                    KeyCode::Char('t') | KeyCode::Char('T') => {
                        app.theme = app.theme.next();
                        app.save_config_silent();
                        app.notify(
                            ToastKind::Info,
                            format!("Tema guardado: {}", app.theme.name()),
                        );
                    }
                    KeyCode::Char('r') | KeyCode::Char('R') => {
                        app.toast = None;
                        app.start_async_scan();
                    }
                    KeyCode::Up | KeyCode::Char('k') => move_active_list(&mut app, -1),
                    KeyCode::Down | KeyCode::Char('j') => move_active_list(&mut app, 1),
                    KeyCode::Enter => handle_enter(terminal, &mut app)?,
                    KeyCode::Char('/') if matches!(app.tab, Tab::Paru | Tab::UserCache) => {
                        app.filter_active = true;
                    }
                    KeyCode::Char('s') | KeyCode::Char('S') if app.tab == Tab::Paru => {
                        app.paru_sort = app.paru_sort.next();
                        app.clamp_selections();
                        app.notify(
                            ToastKind::Info,
                            format!("Orden Paru: {}", app.paru_sort.label()),
                        );
                    }
                    KeyCode::Char('s') | KeyCode::Char('S') if app.tab == Tab::UserCache => {
                        app.cache_sort = app.cache_sort.next();
                        app.clamp_selections();
                        app.notify(
                            ToastKind::Info,
                            format!("Orden ~/.cache: {}", app.cache_sort.label()),
                        );
                    }
                    KeyCode::Char('c') | KeyCode::Char('C') if app.tab == Tab::Resumen => {
                        let keep = app.config.paccache_keep;
                        let pac_save = if keep <= 1 {
                            app.report.pacman_k1_save + app.report.pacman_u_save
                        } else {
                            app.report.pacman_k2_save + app.report.pacman_u_save
                        };
                        app.confirm = Some(ConfirmModal {
                            title: format!("Limpieza rápida segura (k={keep})"),
                            lines: vec![
                                format!(
                                    "1. Paru: borrar sin instalar + artefactos (~{})",
                                    human_size(app.report.paru_cleanable_total())
                                ),
                                format!(
                                    "2. Pacman: conservar {keep} versión(es) y borrar sin instalar (~{})",
                                    human_size(pac_save)
                                ),
                                "".into(),
                                "paccache pedirá contraseña de sudo si es necesario.".into(),
                            ],
                            danger: false,
                            action: ConfirmAction::QuickSafeClean,
                        });
                    }
                    KeyCode::Char(' ') if app.tab == Tab::Paru => {
                        let selected_name = app
                            .paru_state
                            .selected()
                            .and_then(|i| app.visible_paru_repos().get(i).map(|r| r.name.clone()));
                        if let Some(name) = selected_name
                            && !app.paru_marked.remove(&name)
                        {
                            app.paru_marked.insert(name);
                        }
                    }
                    KeyCode::Char('a') | KeyCode::Char('A') if app.tab == Tab::Paru => {
                        app.confirm = Some(ConfirmModal {
                            title: "Limpieza segura de Paru".into(),
                            lines: vec![
                                "Elimina repos desinstalados y limpia artefactos (.deb, .pkg.tar.zst, src/pkg)."
                                    .into(),
                                format!(
                                    "Espacio estimado a liberar: ~{}",
                                    human_size(app.report.paru_cleanable_total())
                                ),
                            ],
                            danger: false,
                            action: ConfirmAction::ParuSafeClean,
                        });
                    }
                    KeyCode::Char('d') | KeyCode::Char('D') if app.tab == Tab::Paru => {
                        let targets: Vec<(String, u64)> = if app.paru_marked.is_empty() {
                            app.paru_state
                                .selected()
                                .and_then(|i| {
                                    app.visible_paru_repos()
                                        .get(i)
                                        .map(|r| (r.name.clone(), r.size))
                                })
                                .into_iter()
                                .collect()
                        } else {
                            app.report
                                .paru_repos
                                .iter()
                                .filter(|r| app.paru_marked.contains(&r.name))
                                .map(|r| (r.name.clone(), r.size))
                                .collect()
                        };
                        if !targets.is_empty() {
                            let total: u64 = targets.iter().map(|(_, s)| *s).sum();
                            let names: Vec<String> =
                                targets.iter().map(|(n, _)| n.clone()).collect();
                            let preview =
                                names.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
                            let suffix = if names.len() > 5 { "..." } else { "" };
                            app.confirm = Some(ConfirmModal {
                                title: "Eliminar repositorios de Paru".into(),
                                lines: vec![
                                    format!(
                                        "Se borrarán {} carpeta(s) ({}):",
                                        names.len(),
                                        human_size(total)
                                    ),
                                    format!("  {preview}{suffix}"),
                                    "(Solo se borra la caché, no se desinstala ningún paquete.)"
                                        .into(),
                                ],
                                danger: true,
                                action: ConfirmAction::ParuDeleteNamed(names),
                            });
                        }
                    }
                    KeyCode::Char('x') | KeyCode::Char('X') if app.tab == Tab::Paru => {
                        if !app.report.paru_repos.is_empty() {
                            app.confirm = Some(ConfirmModal {
                                title: "Vaciar toda la caché de Paru".into(),
                                lines: vec![
                                    format!(
                                        "Se borrará todo ~/.cache/paru/clone ({}).",
                                        human_size(app.report.paru_total)
                                    ),
                                    "Paru volverá a clonar el PKGBUILD al actualizar un paquete AUR."
                                        .into(),
                                ],
                                danger: true,
                                action: ConfirmAction::ParuWipeAll,
                            });
                        }
                    }
                    KeyCode::Char(' ') if app.tab == Tab::UserCache => {
                        let selected_name = app
                            .cache_state
                            .selected()
                            .and_then(|i| app.visible_cache_dirs().get(i).map(|d| d.name.clone()));
                        if let Some(name) = selected_name
                            && !app.cache_marked.remove(&name)
                        {
                            app.cache_marked.insert(name);
                        }
                    }
                    KeyCode::Char('d') | KeyCode::Char('D') if app.tab == Tab::UserCache => {
                        let targets: Vec<(String, u64)> = if app.cache_marked.is_empty() {
                            app.cache_state
                                .selected()
                                .and_then(|i| {
                                    app.visible_cache_dirs()
                                        .get(i)
                                        .map(|d| (d.name.clone(), d.size))
                                })
                                .into_iter()
                                .collect()
                        } else {
                            app.report
                                .user_cache_dirs
                                .iter()
                                .filter(|d| app.cache_marked.contains(&d.name))
                                .map(|d| (d.name.clone(), d.size))
                                .collect()
                        };
                        if !targets.is_empty() {
                            let total: u64 = targets.iter().map(|(_, s)| *s).sum();
                            let names: Vec<String> =
                                targets.iter().map(|(n, _)| n.clone()).collect();
                            let preview =
                                names.iter().take(5).cloned().collect::<Vec<_>>().join(", ");
                            let suffix = if names.len() > 5 { "..." } else { "" };
                            app.confirm = Some(ConfirmModal {
                                title: "Eliminar elementos de ~/.cache".into(),
                                lines: vec![
                                    format!(
                                        "Se eliminarán {} elemento(s) ({}):",
                                        names.len(),
                                        human_size(total)
                                    ),
                                    format!("  {preview}{suffix}"),
                                ],
                                danger: true,
                                action: ConfirmAction::DeleteUserCacheNamed(names),
                            });
                        }
                    }
                    KeyCode::Char('n') | KeyCode::Char('N')
                        if app.tab == Tab::UserCache && app.has_ncdu =>
                    {
                        let dir = user_cache_dir();
                        let dir_str = dir.to_string_lossy().into_owned();
                        let _ = run_interactive_cmd(
                            terminal,
                            "Explorador ncdu ~/.cache",
                            "ncdu",
                            &[&dir_str],
                        )?;
                        app.start_async_scan();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.status {
        print_status();
        return Ok(());
    }

    if cli.auto_paru || cli.dry_run {
        let (freed, logs) = clean_paru_safe(true, cli.dry_run);
        for line in logs {
            println!("{line}");
        }
        if cli.dry_run {
            println!(
                "[dry-run] Espacio estimable a liberar en Paru: {}",
                human_size(freed)
            );
        } else {
            println!("Espacio liberado en Paru: {}", human_size(freed));
        }
        return Ok(());
    }

    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        print_status();
        return Ok(());
    }

    let theme_override = cli.theme.as_deref().map(ThemeKind::parse);
    run_tui(theme_override)
}
