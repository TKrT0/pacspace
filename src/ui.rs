use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Margin, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Bar, BarChart, BarGroup, Block, BorderType, Borders, Cell, Clear, LineGauge, List, ListItem,
    Paragraph, Row, Scrollbar, ScrollbarOrientation, ScrollbarState, Table, Wrap,
};

use crate::app::{App, ConfirmModal, Tab, ToastKind};
use crate::system::human_size;
use crate::theme::Palette;

pub fn draw(frame: &mut Frame, app: &mut App) {
    let p = app.theme.palette();
    let area = frame.area();

    // Fondo base uniforme
    frame.render_widget(Block::default().style(Style::default().bg(p.bg)), area);

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // Top header + tabs
            Constraint::Min(12),   // Body
            Constraint::Length(2), // Toast + Keycap bar
        ])
        .split(area);

    draw_top_bar(frame, app, &p, root[0]);

    match app.tab {
        Tab::Resumen => draw_resumen(frame, app, &p, root[1]),
        Tab::Pacman => draw_pacman(frame, app, &p, root[1]),
        Tab::Paru => draw_paru(frame, app, &p, root[1]),
        Tab::Sistema => draw_sistema(frame, app, &p, root[1]),
        Tab::UserCache => draw_user_cache(frame, app, &p, root[1]),
        Tab::Auto => draw_auto(frame, app, &p, root[1]),
    }

    draw_footer(frame, app, &p, root[2]);

    if let Some(modal) = app.confirm.clone() {
        draw_confirm_modal(frame, &modal, &p, area);
    } else if app.show_help {
        draw_help_modal(frame, &p, area);
    }
}

fn draw_top_bar(frame: &mut Frame, app: &mut App, p: &Palette, area: Rect) {
    let block = Block::default()
        .borders(Borders::BOTTOM)
        .border_style(Style::default().fg(p.border))
        .style(Style::default().bg(p.surface));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(22), // Brand
            Constraint::Min(30),    // Tabs
            Constraint::Length(22), // Theme / Status badge
        ])
        .split(inner);

    // Brand badge
    let brand_y = cols[0].y + cols[0].height / 2;
    let brand_rect = Rect::new(cols[0].x, brand_y, cols[0].width, 1);
    let brand = Paragraph::new(Line::from(vec![
        Span::styled(
            " ◆ pacspace ",
            Style::default()
                .fg(p.bg)
                .bg(p.accent)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(" v{}", env!("CARGO_PKG_VERSION")),
            Style::default().fg(p.muted),
        ),
    ]));
    frame.render_widget(brand, brand_rect);

    // Interactive pill tabs (guardando Rects para clicks de ratón)
    let tab_y = cols[1].y + cols[1].height / 2;
    let mut x = cols[1].x + 1;
    app.tab_rects.clear();
    let mut spans = Vec::new();
    for tab in Tab::ALL {
        let text = format!(" {} ", tab.label());
        let w = text.chars().count() as u16;
        let rect = Rect::new(x, tab_y, w, 1);
        app.tab_rects.push(rect);
        x = x.saturating_add(w + 1);

        if app.tab == tab {
            spans.push(Span::styled(
                text,
                Style::default()
                    .fg(p.bg)
                    .bg(p.teal)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(
                text,
                Style::default().fg(p.subtext).bg(p.surface_hi),
            ));
        }
        spans.push(Span::raw(" "));
    }
    let tabs_rect = Rect::new(cols[1].x + 1, tab_y, cols[1].width.saturating_sub(1), 1);
    frame.render_widget(Paragraph::new(Line::from(spans)), tabs_rect);

    // Right status pill (spinner o tema)
    let right_rect = Rect::new(cols[2].x, tab_y, cols[2].width, 1);
    let right_line = if app.scanning {
        Line::from(vec![
            Span::styled(
                format!("{} Escaneando... ", app.spinner()),
                Style::default()
                    .fg(p.yellow)
                    .add_modifier(Modifier::BOLD),
            ),
        ])
    } else {
        Line::from(vec![
            Span::styled("Tema:", Style::default().fg(p.muted)),
            Span::styled(
                format!(" {} ", app.theme.name()),
                Style::default()
                    .fg(p.accent_alt)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("[?]", Style::default().fg(p.teal)),
            Span::raw(" "),
        ])
    };
    frame.render_widget(
        Paragraph::new(right_line).alignment(Alignment::Right),
        right_rect,
    );
}

// ---------------------------------------------------------------------------
// Tab 1: Resumen (Dashboard)
// ---------------------------------------------------------------------------

fn draw_resumen(frame: &mut Frame, app: &mut App, p: &Palette, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(9), // Top visual cards (Disk breakdown + KPI/Auto)
            Constraint::Min(10),   // Bottom split (Categories + BarChart)
        ])
        .margin(1)
        .split(area);

    // Top row: 60% Disco + Desglose | 40% Recuperable + Auto
    let top = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .split(rows[0]);

    draw_disk_breakdown_card(frame, app, p, top[0]);
    draw_kpi_auto_card(frame, app, p, top[1]);

    // Bottom row: 56% Categorías | 44% BarChart
    let bottom = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(56), Constraint::Percentage(44)])
        .split(rows[1]);

    draw_resumen_categories(frame, app, p, bottom[0]);
    draw_cache_barchart(frame, app, p, bottom[1]);
}

fn draw_disk_breakdown_card(frame: &mut Frame, app: &App, p: &Palette, area: Rect) {
    let block = p.panel("Almacenamiento y Desglose de Cachés", true);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let r = &app.report;
    let Some(m) = r.primary_mount() else {
        frame.render_widget(
            Paragraph::new("Calculando espacio en disco...").style(Style::default().fg(p.muted)),
            inner,
        );
        return;
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Mount summary text
            Constraint::Length(2), // LineGauge
            Constraint::Length(1), // Stacked cache breakdown title
            Constraint::Length(1), // Stacked bar
            Constraint::Length(1), // Legend
        ])
        .margin(1)
        .split(inner);

    let pct = m.pct().clamp(0.0, 100.0);
    let gauge_col = if pct >= 85.0 {
        p.red
    } else if pct >= 70.0 {
        p.yellow
    } else {
        p.green
    };

    let summary = Line::from(vec![
        Span::styled(
            format!("Disco {}  ", m.label),
            Style::default().fg(p.text).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{} usado", human_size(m.used)),
            Style::default().fg(gauge_col).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" / {}  ·  ", human_size(m.total)), Style::default().fg(p.subtext)),
        Span::styled(
            format!("{} libre", human_size(m.free)),
            Style::default().fg(p.teal).add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(Paragraph::new(summary), chunks[0]);

    let gauge = LineGauge::default()
        .filled_style(Style::default().fg(gauge_col).add_modifier(Modifier::BOLD))
        .unfilled_style(Style::default().fg(p.surface_hi))
        .filled_symbol(symbols::line::THICK.horizontal).unfilled_symbol(symbols::line::THICK.horizontal)
        .ratio((pct / 100.0).clamp(0.0, 1.0))
        .label(Span::styled(
            format!("{pct:4.1}%"),
            Style::default().fg(p.text).add_modifier(Modifier::BOLD),
        ));
    frame.render_widget(gauge, chunks[1]);

    // Barra apilada de distribución de cachés
    let total_caches = r.pacman_total + r.paru_total + r.other_user_cache_total() + r.journal_size;
    let cache_pct_of_disk = if m.total > 0 {
        (total_caches as f64 / m.total as f64) * 100.0
    } else {
        0.0
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Total en cachés: ", Style::default().fg(p.subtext)),
            Span::styled(
                human_size(total_caches),
                Style::default().fg(p.peach).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" ({cache_pct_of_disk:.1}% del disco)"),
                Style::default().fg(p.muted),
            ),
        ])),
        chunks[2],
    );

    let bar_w = chunks[3].width.max(10) as usize;
    let denom = total_caches.max(1) as f64;
    let seg = |bytes: u64| -> usize {
        if bytes == 0 {
            0
        } else {
            ((bytes as f64 / denom) * bar_w as f64).round().max(1.0) as usize
        }
    };
    let w_pac = seg(r.pacman_total).min(bar_w);
    let w_paru = seg(r.paru_total).min(bar_w.saturating_sub(w_pac));
    let w_oth = seg(r.other_user_cache_total()).min(bar_w.saturating_sub(w_pac + w_paru));
    let w_rem = bar_w.saturating_sub(w_pac + w_paru + w_oth);

    let stacked = Line::from(vec![
        Span::styled("█".repeat(w_pac), Style::default().fg(p.accent)),
        Span::styled("█".repeat(w_paru), Style::default().fg(p.peach)),
        Span::styled("█".repeat(w_oth), Style::default().fg(p.mauve)),
        Span::styled("█".repeat(w_rem), Style::default().fg(p.teal)),
    ]);
    frame.render_widget(Paragraph::new(stacked), chunks[3]);

    let legend = Line::from(vec![
        Span::styled("■ ", Style::default().fg(p.accent)),
        Span::styled(format!("Pacman {}  ", human_size(r.pacman_total)), Style::default().fg(p.subtext)),
        Span::styled("■ ", Style::default().fg(p.peach)),
        Span::styled(format!("Paru {}  ", human_size(r.paru_total)), Style::default().fg(p.subtext)),
        Span::styled("■ ", Style::default().fg(p.mauve)),
        Span::styled(format!("~/.cache {}  ", human_size(r.other_user_cache_total())), Style::default().fg(p.subtext)),
        Span::styled("■ ", Style::default().fg(p.teal)),
        Span::styled(format!("Journal {}", human_size(r.journal_size)), Style::default().fg(p.subtext)),
    ]);
    frame.render_widget(Paragraph::new(legend), chunks[4]);
}

fn draw_kpi_auto_card(frame: &mut Frame, app: &App, p: &Palette, area: Rect) {
    let r = &app.report;
    let a = &r.auto;
    let block = p.panel(format!("Recuperable & Automatización ({}/4)", a.active_count()), false);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let pill = |name: &str, on: bool| -> Vec<Span<'static>> {
        if on {
            vec![
                Span::styled("● ", Style::default().fg(p.green)),
                Span::styled(format!("{name:<14} "), Style::default().fg(p.text)),
            ]
        } else {
            vec![
                Span::styled("○ ", Style::default().fg(p.yellow)),
                Span::styled(format!("{name:<14} "), Style::default().fg(p.muted)),
            ]
        }
    };

    let mut auto1 = vec![Span::raw(" ")];
    auto1.extend(pill("CleanAfter", a.paru_clean_after));
    auto1.extend(pill("paru.timer", a.paru_user_timer));

    let mut auto2 = vec![Span::raw(" ")];
    auto2.extend(pill("paccache.timer", a.paccache_timer));
    auto2.extend(pill("pacman-hook", a.pacman_hook));

    let lines = vec![
        Line::from(vec![
            Span::styled(" Limpieza segura: ", Style::default().fg(p.subtext)),
            Span::styled(
                format!("~{}", human_size(r.safe_reclaimable_total())),
                Style::default().fg(p.yellow).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("  Paru: ", Style::default().fg(p.muted)),
            Span::styled(human_size(r.paru_cleanable_total()), Style::default().fg(p.peach)),
            Span::styled("  ·  Pacman k=2: ", Style::default().fg(p.muted)),
            Span::styled(
                human_size(r.pacman_k2_save + r.pacman_u_save),
                Style::default().fg(p.accent),
            ),
        ]),
        Line::from(vec![
            Span::styled("  Pulsa ", Style::default().fg(p.muted)),
            Span::styled(
                " c ",
                Style::default()
                    .fg(p.bg)
                    .bg(p.green)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(" para limpiar ahora", Style::default().fg(p.green)),
        ]),
        Line::from(""),
        Line::from(auto1),
        Line::from(auto2),
    ];

    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_resumen_categories(frame: &mut Frame, app: &mut App, p: &Palette, area: Rect) {
    app.main_list_rect = area;
    let r = &app.report;

    let top_cache = r
        .user_cache_dirs
        .first()
        .map(|d| format!("mayor: {} ({})", d.name, human_size(d.size)))
        .unwrap_or_else(|| "vacío".to_string());

    let entries = [
        (
            "◆",
            p.accent,
            "Caché de Pacman",
            human_size(r.pacman_total),
            format!(
                "{} pkgs · k=2 ahorra {} · k=1 ahorra {}",
                r.pacman_pkgs,
                human_size(r.pacman_k2_save),
                human_size(r.pacman_k1_save)
            ),
        ),
        (
            "◆",
            p.peach,
            "Caché de Paru (AUR)",
            human_size(r.paru_total),
            format!(
                "{} repos ({} sin instalar) · recuperable ~{}",
                r.paru_repos.len(),
                r.paru_uninstalled_count(),
                human_size(r.paru_cleanable_total())
            ),
        ),
        (
            "◆",
            p.teal,
            "Huérfanos & Journal",
            human_size(r.orphans_total_size() + r.journal_size),
            format!(
                "{} huérfanos · Journal {}",
                r.orphans.len(),
                human_size(r.journal_size)
            ),
        ),
        (
            "◆",
            p.mauve,
            "Caché de usuario (~/.cache)",
            human_size(r.user_cache_total),
            format!("{} carpetas · {}", r.user_cache_dirs.len(), top_cache),
        ),
        (
            "⚙",
            p.green,
            "Automatización",
            format!("{}/4 ON", r.auto.active_count()),
            "Configurar paru.conf, timers systemd y hooks de pacman".to_string(),
        ),
    ];

    let items: Vec<ListItem> = entries
        .iter()
        .map(|(icon, col, title, size, desc)| {
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(format!(" {icon} "), Style::default().fg(*col)),
                    Span::styled(
                        format!("{:<30}", title),
                        Style::default().fg(p.text).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!("{:>11}", size),
                        Style::default().fg(*col).add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(Span::styled(
                    format!("    {desc}"),
                    Style::default().fg(p.muted),
                )),
            ])
        })
        .collect();

    let list = List::new(items)
        .block(p.panel("Categorías (Enter o 1–6 para abrir)", true))
        .highlight_style(
            Style::default()
                .bg(p.surface_hi)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▸");
    frame.render_stateful_widget(list, area, &mut app.resumen_state);
}

fn draw_cache_barchart(frame: &mut Frame, app: &App, p: &Palette, area: Rect) {
    let r = &app.report;
    let to_mb = |b: u64| (b / (1024 * 1024)).max(if b > 0 { 1 } else { 0 });

    let bars = vec![
        Bar::default()
            .label(Line::from("Pacman"))
            .value(to_mb(r.pacman_total))
            .text_value(human_size(r.pacman_total))
            .style(Style::default().fg(p.accent))
            .value_style(Style::default().fg(p.bg).bg(p.accent).add_modifier(Modifier::BOLD)),
        Bar::default()
            .label(Line::from("Paru"))
            .value(to_mb(r.paru_total))
            .text_value(human_size(r.paru_total))
            .style(Style::default().fg(p.peach))
            .value_style(Style::default().fg(p.bg).bg(p.peach).add_modifier(Modifier::BOLD)),
        Bar::default()
            .label(Line::from("Otros"))
            .value(to_mb(r.other_user_cache_total()))
            .text_value(human_size(r.other_user_cache_total()))
            .style(Style::default().fg(p.mauve))
            .value_style(Style::default().fg(p.bg).bg(p.mauve).add_modifier(Modifier::BOLD)),
        Bar::default()
            .label(Line::from("Journal"))
            .value(to_mb(r.journal_size))
            .text_value(human_size(r.journal_size))
            .style(Style::default().fg(p.teal))
            .value_style(Style::default().fg(p.bg).bg(p.teal).add_modifier(Modifier::BOLD)),
        Bar::default()
            .label(Line::from("Huérf."))
            .value(to_mb(r.orphans_total_size()))
            .text_value(human_size(r.orphans_total_size()))
            .style(Style::default().fg(p.red))
            .value_style(Style::default().fg(p.bg).bg(p.red).add_modifier(Modifier::BOLD)),
    ];

    let chart = BarChart::default()
        .block(p.panel("Distribución de Espacio (MiB)", false))
        .direction(Direction::Horizontal)
        .bar_width(1)
        .bar_gap(1)
        .data(BarGroup::default().bars(&bars))
        .label_style(Style::default().fg(p.subtext));

    frame.render_widget(chart, area);
}

// ---------------------------------------------------------------------------
// Tab 2: Pacman
// ---------------------------------------------------------------------------

fn draw_pacman(frame: &mut Frame, app: &mut App, p: &Palette, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(54), Constraint::Percentage(46)])
        .margin(1)
        .split(area);

    let left = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(11), Constraint::Length(9)])
        .split(cols[0]);

    let r = &app.report;
    let actions = [
        (
            "Conservar últimas 2 versiones + borrar desinstalados",
            "Recomendado — permite downgrade rápido si algo falla",
            format!(
                "Ahorra ~{} ({} pkgs)",
                human_size(r.pacman_k2_save + r.pacman_u_save),
                r.pacman_k2_count + r.pacman_u_count
            ),
            p.green,
        ),
        (
            "Conservar última 1 versión + borrar desinstalados",
            "Equilibrado — mantiene solo la versión actual instalada",
            format!(
                "Ahorra ~{} ({} pkgs)",
                human_size(r.pacman_k1_save + r.pacman_u_save),
                r.pacman_k1_count + r.pacman_u_count
            ),
            p.yellow,
        ),
        (
            "Vaciar TODA la caché de Pacman (paccache -rk0)",
            "Agresivo — borra todos los archivos de /var/cache/pacman/pkg",
            format!("Ahorra ~{}", human_size(r.pacman_total)),
            p.red,
        ),
        (
            "Vista previa dry-run (paccache -dv -k1)",
            "Inspecciona en terminal qué archivos se borrarían sin tocar nada",
            "Solo lectura".to_string(),
            p.teal,
        ),
    ];

    let items: Vec<ListItem> = actions
        .iter()
        .map(|(title, desc, badge, col)| {
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(
                        format!(" {title}"),
                        Style::default().fg(*col).add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::styled(format!("   {desc}  ·  "), Style::default().fg(p.muted)),
                    Span::styled(badge.clone(), Style::default().fg(p.text).add_modifier(Modifier::BOLD)),
                ]),
            ])
        })
        .collect();

    let list = List::new(items)
        .block(p.panel(
            format!("Políticas paccache ({} pkgs · {})", r.pacman_pkgs, human_size(r.pacman_total)),
            true,
        ))
        .highlight_style(Style::default().bg(p.surface_hi).add_modifier(Modifier::BOLD))
        .highlight_symbol("▸");
    frame.render_stateful_widget(list, left[0], &mut app.pacman_state);

    // Comparativa visual de ahorro
    let to_mb = |b: u64| (b / (1024 * 1024)).max(if b > 0 { 1 } else { 0 });
    let bars = vec![
        Bar::default()
            .label(Line::from("k=2"))
            .value(to_mb(r.pacman_k2_save + r.pacman_u_save))
            .text_value(human_size(r.pacman_k2_save + r.pacman_u_save))
            .style(Style::default().fg(p.green))
            .value_style(Style::default().fg(p.bg).bg(p.green).add_modifier(Modifier::BOLD)),
        Bar::default()
            .label(Line::from("k=1"))
            .value(to_mb(r.pacman_k1_save + r.pacman_u_save))
            .text_value(human_size(r.pacman_k1_save + r.pacman_u_save))
            .style(Style::default().fg(p.yellow))
            .value_style(Style::default().fg(p.bg).bg(p.yellow).add_modifier(Modifier::BOLD)),
        Bar::default()
            .label(Line::from("k=0"))
            .value(to_mb(r.pacman_total))
            .text_value(human_size(r.pacman_total))
            .style(Style::default().fg(p.red))
            .value_style(Style::default().fg(p.bg).bg(p.red).add_modifier(Modifier::BOLD)),
    ];
    let chart = BarChart::default()
        .block(p.panel("Ahorro Estimado por Política", false))
        .direction(Direction::Horizontal)
        .bar_width(1)
        .bar_gap(1)
        .data(BarGroup::default().bars(&bars))
        .label_style(Style::default().fg(p.subtext));
    frame.render_widget(chart, left[1]);

    // Panel derecho: Top 20 paquetes más grandes en caché
    let header = Row::new(vec!["Paquete en caché", "Tamaño"])
        .style(Style::default().fg(p.accent).add_modifier(Modifier::BOLD))
        .bottom_margin(1);
    let rows: Vec<Row> = r
        .pacman_top_pkgs
        .iter()
        .map(|pkg| {
            let col = if pkg.size >= 100 * 1024 * 1024 {
                p.peach
            } else {
                p.text
            };
            Row::new(vec![
                Cell::from(pkg.name.clone()).style(Style::default().fg(p.subtext)),
                Cell::from(human_size(pkg.size)).style(Style::default().fg(col).add_modifier(Modifier::BOLD)),
            ])
        })
        .collect();
    let table = Table::new(rows, [Constraint::Min(20), Constraint::Length(11)])
        .header(header)
        .block(p.panel("Top Paquetes Más Pesados (/var/cache/pacman/pkg)", false));
    frame.render_widget(table, cols[1]);
}

// ---------------------------------------------------------------------------
// Tab 3: Paru (AUR) con Master/Detail Inspector + Filtro + Orden
// ---------------------------------------------------------------------------

fn draw_paru(frame: &mut Frame, app: &mut App, p: &Palette, area: Rect) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(10)])
        .margin(1)
        .split(area);

    // Barra de filtro + estadísticas de selección
    let marked_bytes: u64 = app
        .report
        .paru_repos
        .iter()
        .filter(|r| app.paru_marked.contains(&r.name))
        .map(|r| r.size)
        .sum();
    let filter_line = Line::from(vec![
        Span::styled(" Buscar (/): ", Style::default().fg(p.muted)),
        if app.filter_active {
            Span::styled(
                format!("{}▏", app.filter_query),
                Style::default()
                    .fg(p.bg)
                    .bg(p.yellow)
                    .add_modifier(Modifier::BOLD),
            )
        } else if !app.filter_query.is_empty() {
            Span::styled(
                format!(" {} ", app.filter_query),
                Style::default().fg(p.yellow).add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled("(todos)", Style::default().fg(p.muted))
        },
        Span::styled("   │   Orden (s): ", Style::default().fg(p.muted)),
        Span::styled(
            app.paru_sort.label(),
            Style::default().fg(p.teal).add_modifier(Modifier::BOLD),
        ),
        Span::styled("   │   Recuperable: ", Style::default().fg(p.muted)),
        Span::styled(
            format!("~{}", human_size(app.report.paru_cleanable_total())),
            Style::default().fg(p.peach).add_modifier(Modifier::BOLD),
        ),
        if !app.paru_marked.is_empty() {
            Span::styled(
                format!(
                    "   │   Marcados: {} ({})",
                    app.paru_marked.len(),
                    human_size(marked_bytes)
                ),
                Style::default().fg(p.green).add_modifier(Modifier::BOLD),
            )
        } else {
            Span::raw("")
        },
    ]);
    frame.render_widget(
        Paragraph::new(filter_line).block(p.panel("Paru AUR Inspector", app.filter_active)),
        outer[0],
    );

    // Master / Detail
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(64), Constraint::Percentage(36)])
        .split(outer[1]);

    app.main_list_rect = cols[0];

    let visible = app.visible_paru_repos();
    let max_sz = visible.iter().map(|r| r.size).max().unwrap_or(1).max(1);
    let vis_len = visible.len();

    let selected_repo_clone = app
        .paru_state
        .selected()
        .and_then(|i| visible.get(i))
        .map(|&r| r.clone());

    let header = Row::new(vec!["", "Paquete AUR", "Estado", "Tamaño", "Artefactos", "Peso"])
        .style(Style::default().fg(p.accent).add_modifier(Modifier::BOLD))
        .bottom_margin(1);

    let rows: Vec<Row> = visible
        .iter()
        .map(|repo| {
            let is_marked = app.paru_marked.contains(&repo.name);
            let mark = if is_marked { "✓" } else { "○" };
            let mark_col = if is_marked { p.green } else { p.muted };

            let (estado, st_col) = if repo.installed {
                ("INSTALADO", p.green)
            } else {
                ("SIN INST.", p.yellow)
            };

            let bars = ((repo.size as f64 / max_sz as f64) * 8.0).round() as usize;
            let mini_bar = format!("{}{}", "█".repeat(bars), "░".repeat(8 - bars));

            let art_col = if repo.cleanable_size > 0 {
                p.peach
            } else {
                p.muted
            };

            Row::new(vec![
                Cell::from(mark).style(Style::default().fg(mark_col).add_modifier(Modifier::BOLD)),
                Cell::from(repo.name.clone()).style(Style::default().fg(p.text)),
                Cell::from(estado).style(Style::default().fg(st_col)),
                Cell::from(human_size(repo.size)).style(Style::default().fg(p.subtext)),
                Cell::from(human_size(repo.cleanable_size))
                    .style(Style::default().fg(art_col).add_modifier(Modifier::BOLD)),
                Cell::from(mini_bar).style(Style::default().fg(p.accent_alt)),
            ])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(2),
            Constraint::Min(22),
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(10),
            Constraint::Length(9),
        ],
    )
    .header(header)
    .block(p.panel(
        format!(
            "Repositorios ({vis_len}) — Total: {}",
            human_size(app.report.paru_total)
        ),
        !app.filter_active,
    ))
    .row_highlight_style(Style::default().bg(p.surface_hi).add_modifier(Modifier::BOLD))
    .highlight_symbol("▸");

    frame.render_stateful_widget(table, cols[0], &mut app.paru_state);

    // Scrollbar
    if vis_len > 0 {
        let mut sb_state = ScrollbarState::new(vis_len)
            .position(app.paru_state.selected().unwrap_or(0));
        let sb = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .thumb_style(Style::default().fg(p.accent))
            .track_style(Style::default().fg(p.surface_hi));
        frame.render_stateful_widget(
            sb,
            cols[0].inner(Margin {
                vertical: 1,
                horizontal: 0,
            }),
            &mut sb_state,
        );
    }

    // Detail inspector derecho
    let detail_block = p.panel("Detalle del Repositorio", false);
    let inner = detail_block.inner(cols[1]);
    frame.render_widget(detail_block, cols[1]);

    if let Some(repo) = selected_repo_clone {
        let mut lines = vec![
            Line::from(Span::styled(
                repo.name.clone(),
                Style::default().fg(p.accent).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                repo.path.to_string_lossy().into_owned(),
                Style::default().fg(p.muted),
            )),
            Line::from(""),
            Line::from(vec![
                Span::styled("Estado:      ", Style::default().fg(p.subtext)),
                Span::styled(
                    if repo.installed {
                        "● Instalado"
                    } else {
                        "○ Desinstalado (borrable)"
                    },
                    Style::default().fg(if repo.installed { p.green } else { p.yellow }),
                ),
            ]),
            Line::from(vec![
                Span::styled("Tamaño:      ", Style::default().fg(p.subtext)),
                Span::styled(
                    human_size(repo.size),
                    Style::default().fg(p.text).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(vec![
                Span::styled("Recuperable: ", Style::default().fg(p.subtext)),
                Span::styled(
                    human_size(repo.cleanable_size),
                    Style::default().fg(p.peach).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                "Archivos principales:",
                Style::default().fg(p.teal).add_modifier(Modifier::BOLD),
            )),
        ];
        if repo.top_files.is_empty() {
            lines.push(Line::from(Span::styled("  (sin archivos grandes)", Style::default().fg(p.muted))));
        } else {
            for f in &repo.top_files {
                let icon = if f.is_dir { "▸" } else { "·" };
                let max_name = inner.width.saturating_sub(14) as usize;
                let short = truncate_str(&f.name, max_name.max(8));
                lines.push(Line::from(vec![
                    Span::styled(format!(" {icon} {short:<w$} ", w = max_name.max(8)), Style::default().fg(p.subtext)),
                    Span::styled(human_size(f.size), Style::default().fg(p.yellow)),
                ]));
            }
        }
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
    } else {
        frame.render_widget(
            Paragraph::new("Sin repositorios que coincidan.").style(Style::default().fg(p.muted)),
            inner,
        );
    }
}

// ---------------------------------------------------------------------------
// Tab 4: Sistema (Huérfanos & Journal)
// ---------------------------------------------------------------------------

fn draw_sistema(frame: &mut Frame, app: &mut App, p: &Palette, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .margin(1)
        .split(area);

    let r = &app.report;

    // Izquierda: Huérfanos
    if r.orphans.is_empty() {
        let block = p.panel("Paquetes Huérfanos (0)", false);
        let inner = block.inner(cols[0]);
        frame.render_widget(block, cols[0]);
        let msg = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                "✓ Sistema limpio",
                Style::default().fg(p.green).add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "No se encontraron dependencias huérfanas (pacman -Qtdq).",
                Style::default().fg(p.subtext),
            )),
        ])
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
        frame.render_widget(msg, inner);
    } else {
        let header = Row::new(vec!["Paquete huérfano", "Tamaño instalado"])
            .style(Style::default().fg(p.yellow).add_modifier(Modifier::BOLD))
            .bottom_margin(1);
        let rows: Vec<Row> = r
            .orphans
            .iter()
            .map(|o| {
                Row::new(vec![
                    Cell::from(o.name.clone()).style(Style::default().fg(p.text)),
                    Cell::from(human_size(o.size)).style(Style::default().fg(p.peach)),
                ])
            })
            .collect();
        let table = Table::new(rows, [Constraint::Min(20), Constraint::Length(14)])
            .header(header)
            .block(p.panel(
                format!("Paquetes Huérfanos ({} · {})", r.orphans.len(), human_size(r.orphans_total_size())),
                false,
            ));
        frame.render_stateful_widget(table, cols[0], &mut app.orphan_state);
    }

    // Derecha: Journal gauge + Acciones
    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(6), Constraint::Min(10)])
        .split(cols[1]);

    let j_block = p.panel("Systemd Journal (/var/log/journal)", false);
    let j_inner = j_block.inner(right[0]);
    frame.render_widget(j_block, right[0]);

    let j_ratio = (r.journal_size as f64 / (500.0 * 1024.0 * 1024.0)).clamp(0.0, 1.0);
    let j_col = if r.journal_size > 300 * 1024 * 1024 {
        p.red
    } else if r.journal_size > 100 * 1024 * 1024 {
        p.yellow
    } else {
        p.green
    };
    let j_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(2)])
        .margin(1)
        .split(j_inner);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Uso actual: ", Style::default().fg(p.subtext)),
            Span::styled(
                human_size(r.journal_size),
                Style::default().fg(j_col).add_modifier(Modifier::BOLD),
            ),
            Span::styled("  (referencia: 500 MiB)", Style::default().fg(p.muted)),
        ])),
        j_chunks[0],
    );
    frame.render_widget(
        LineGauge::default()
            .filled_style(Style::default().fg(j_col))
            .unfilled_style(Style::default().fg(p.surface_hi))
            .filled_symbol(symbols::line::THICK.horizontal).unfilled_symbol(symbols::line::THICK.horizontal)
            .ratio(j_ratio),
        j_chunks[1],
    );

    let actions = [
        (
            format!("Eliminar paquetes huérfanos ({})", r.orphans.len()),
            "sudo pacman -Rns $(pacman -Qtdq)",
            if r.orphans.is_empty() { p.muted } else { p.red },
        ),
        (
            "Journal: limitar a 100 MiB".to_string(),
            "sudo journalctl --vacuum-size=100M",
            p.teal,
        ),
        (
            "Journal: limitar a 50 MiB".to_string(),
            "sudo journalctl --vacuum-size=50M",
            p.yellow,
        ),
        (
            "Journal: conservar últimos 7 días".to_string(),
            "sudo journalctl --vacuum-time=7d",
            p.accent,
        ),
    ];
    let items: Vec<ListItem> = actions
        .iter()
        .map(|(t, cmd, col)| {
            ListItem::new(vec![
                Line::from(Span::styled(
                    format!(" {t}"),
                    Style::default().fg(*col).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(format!("   {cmd}"), Style::default().fg(p.muted))),
            ])
        })
        .collect();
    let list = List::new(items)
        .block(p.panel("Acciones de Mantenimiento (Enter)", true))
        .highlight_style(Style::default().bg(p.surface_hi).add_modifier(Modifier::BOLD))
        .highlight_symbol("▸");
    frame.render_stateful_widget(list, right[1], &mut app.sistema_state);
}

// ---------------------------------------------------------------------------
// Tab 5: ~/.cache con Master/Detail Inspector + Filtro + Orden
// ---------------------------------------------------------------------------

fn draw_user_cache(frame: &mut Frame, app: &mut App, p: &Palette, area: Rect) {
    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(10)])
        .margin(1)
        .split(area);

    let marked_bytes: u64 = app
        .report
        .user_cache_dirs
        .iter()
        .filter(|d| app.cache_marked.contains(&d.name))
        .map(|d| d.size)
        .sum();

    let bar = Line::from(vec![
        Span::styled(" Buscar (/): ", Style::default().fg(p.muted)),
        if app.filter_active {
            Span::styled(
                format!("{}▏", app.filter_query),
                Style::default()
                    .fg(p.bg)
                    .bg(p.yellow)
                    .add_modifier(Modifier::BOLD),
            )
        } else if !app.filter_query.is_empty() {
            Span::styled(
                format!(" {} ", app.filter_query),
                Style::default().fg(p.yellow).add_modifier(Modifier::BOLD),
            )
        } else {
            Span::styled("(todos)", Style::default().fg(p.muted))
        },
        Span::styled("   │   Orden (s): ", Style::default().fg(p.muted)),
        Span::styled(
            app.cache_sort.label(),
            Style::default().fg(p.teal).add_modifier(Modifier::BOLD),
        ),
        Span::styled("   │   Total ~/.cache: ", Style::default().fg(p.muted)),
        Span::styled(
            human_size(app.report.user_cache_total),
            Style::default().fg(p.mauve).add_modifier(Modifier::BOLD),
        ),
        if !app.cache_marked.is_empty() {
            Span::styled(
                format!(
                    "   │   Marcados: {} ({})",
                    app.cache_marked.len(),
                    human_size(marked_bytes)
                ),
                Style::default().fg(p.green).add_modifier(Modifier::BOLD),
            )
        } else {
            Span::raw("")
        },
    ]);
    frame.render_widget(
        Paragraph::new(bar).block(p.panel("Explorador de ~/.cache", app.filter_active)),
        outer[0],
    );

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(64), Constraint::Percentage(36)])
        .split(outer[1]);

    app.main_list_rect = cols[0];

    let visible = app.visible_cache_dirs();
    let vis_len = visible.len();
    let max_sz = visible.iter().map(|d| d.size).max().unwrap_or(1).max(1);
    let selected_clone = app
        .cache_state
        .selected()
        .and_then(|i| visible.get(i))
        .map(|&d| d.clone());

    let header = Row::new(vec!["", "Directorio", "Tamaño", "Proporción", "Nota"])
        .style(Style::default().fg(p.accent).add_modifier(Modifier::BOLD))
        .bottom_margin(1);

    let rows: Vec<Row> = visible
        .iter()
        .map(|entry| {
            let is_marked = app.cache_marked.contains(&entry.name);
            let mark = if is_marked { "✓" } else { "○" };
            let mark_col = if is_marked { p.green } else { p.muted };

            let bars = ((entry.size as f64 / max_sz as f64) * 12.0).round() as usize;
            let bar_str = format!("{}{}", "█".repeat(bars), "░".repeat(12 - bars));

            let sz_col = if entry.size >= 1024 * 1024 * 1024 {
                p.red
            } else if entry.size >= 300 * 1024 * 1024 {
                p.peach
            } else {
                p.subtext
            };
            let note = if entry.name == "paru" {
                "pestaña Paru"
            } else {
                ""
            };

            Row::new(vec![
                Cell::from(mark).style(Style::default().fg(mark_col).add_modifier(Modifier::BOLD)),
                Cell::from(entry.name.clone()).style(Style::default().fg(p.text)),
                Cell::from(human_size(entry.size)).style(Style::default().fg(sz_col).add_modifier(Modifier::BOLD)),
                Cell::from(bar_str).style(Style::default().fg(p.mauve)),
                Cell::from(note).style(Style::default().fg(p.muted)),
            ])
        })
        .collect();

    let table = Table::new(
        rows,
        [
            Constraint::Length(2),
            Constraint::Min(22),
            Constraint::Length(11),
            Constraint::Length(13),
            Constraint::Length(13),
        ],
    )
    .header(header)
    .block(p.panel(format!("Elementos ({vis_len})"), !app.filter_active))
    .row_highlight_style(Style::default().bg(p.surface_hi).add_modifier(Modifier::BOLD))
    .highlight_symbol("▸");
    frame.render_stateful_widget(table, cols[0], &mut app.cache_state);

    if vis_len > 0 {
        let mut sb_state = ScrollbarState::new(vis_len)
            .position(app.cache_state.selected().unwrap_or(0));
        let sb = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .thumb_style(Style::default().fg(p.mauve))
            .track_style(Style::default().fg(p.surface_hi));
        frame.render_stateful_widget(
            sb,
            cols[0].inner(Margin {
                vertical: 1,
                horizontal: 0,
            }),
            &mut sb_state,
        );
    }

    // Inspector derecho
    let detail_block = p.panel("Contenido Principal", false);
    let inner = detail_block.inner(cols[1]);
    frame.render_widget(detail_block, cols[1]);

    if let Some(dir) = selected_clone {
        let mut lines = vec![
            Line::from(Span::styled(
                dir.name.clone(),
                Style::default().fg(p.mauve).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                dir.path.to_string_lossy().into_owned(),
                Style::default().fg(p.muted),
            )),
            Line::from(""),
            Line::from(vec![
                Span::styled("Tamaño total: ", Style::default().fg(p.subtext)),
                Span::styled(
                    human_size(dir.size),
                    Style::default().fg(p.text).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(""),
            Line::from(Span::styled(
                "Subdirectorios / archivos:",
                Style::default().fg(p.teal).add_modifier(Modifier::BOLD),
            )),
        ];
        if dir.top_children.is_empty() {
            lines.push(Line::from(Span::styled(
                "  (archivo o subcarpetas pequeñas)",
                Style::default().fg(p.muted),
            )));
        } else {
            for ch in &dir.top_children {
                let icon = if ch.is_dir { "▸" } else { "·" };
                let max_name = inner.width.saturating_sub(14) as usize;
                let short = truncate_str(&ch.name, max_name.max(8));
                lines.push(Line::from(vec![
                    Span::styled(format!(" {icon} {short:<w$} ", w = max_name.max(8)), Style::default().fg(p.subtext)),
                    Span::styled(human_size(ch.size), Style::default().fg(p.yellow)),
                ]));
            }
        }
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), inner);
    } else {
        frame.render_widget(
            Paragraph::new("Sin elementos que coincidan.").style(Style::default().fg(p.muted)),
            inner,
        );
    }
}

// ---------------------------------------------------------------------------
// Tab 6: Automatización
// ---------------------------------------------------------------------------

fn draw_auto(frame: &mut Frame, app: &mut App, p: &Palette, area: Rect) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .margin(1)
        .split(area);

    let a = &app.report.auto;
    let paccache_badge = if a.paccache_timer {
        format!(
            "ON ({})",
            if a.paccache_args.is_empty() {
                "-k 3"
            } else {
                &a.paccache_args
            }
        )
    } else {
        "OFF".to_string()
    };

    let rows = [
        (
            "Paru CleanAfter",
            if a.paru_clean_after { "ON" } else { "OFF" }.to_string(),
            a.paru_clean_after,
            "sin sudo",
            "Elimina .deb, tarballs y .pkg.tar.zst al terminar cada build AUR.",
        ),
        (
            "Timer semanal de Paru",
            if a.paru_user_timer { "ON" } else { "OFF" }.to_string(),
            a.paru_user_timer,
            "sin sudo",
            "Ejecuta 'pacspace --auto-paru' cada semana vía systemd --user.",
        ),
        (
            "Timer semanal de Pacman (paccache.timer)",
            paccache_badge,
            a.paccache_timer,
            "sudo",
            "Limpia /var/cache/pacman/pkg semanalmente con PACCACHE_ARGS=\"-k 2\".",
        ),
        (
            "Hook post-transacción de Pacman",
            if a.pacman_hook { "ON" } else { "OFF" }.to_string(),
            a.pacman_hook,
            "sudo",
            "Ejecuta paccache -rk2 y -ruk0 tras cada upgrade/install/remove.",
        ),
    ];

    let items: Vec<ListItem> = rows
        .iter()
        .map(|(title, state, on, perm, desc)| {
            let (dot, st_col) = if *on {
                ("●", p.green)
            } else {
                ("○", p.yellow)
            };
            let perm_col = if *perm == "sudo" { p.peach } else { p.teal };
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(format!(" {dot} "), Style::default().fg(st_col)),
                    Span::styled(
                        format!("{:<42} ", title),
                        Style::default().fg(p.text).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(" {state} "),
                        Style::default()
                            .fg(p.bg)
                            .bg(st_col)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(" "),
                    Span::styled(format!("[{perm}]"), Style::default().fg(perm_col)),
                ]),
                Line::from(Span::styled(
                    format!("    {desc}"),
                    Style::default().fg(p.muted),
                )),
            ])
        })
        .collect();

    let list = List::new(items)
        .block(p.panel(
            format!("Automatización ({}/4 activas — Enter para alternar)", a.active_count()),
            true,
        ))
        .highlight_style(Style::default().bg(p.surface_hi).add_modifier(Modifier::BOLD))
        .highlight_symbol("▸");
    frame.render_stateful_widget(list, cols[0], &mut app.auto_state);

    // Guía lateral
    let guide_block = p.panel("Rutas Gestionadas", false);
    let inner = guide_block.inner(cols[1]);
    frame.render_widget(guide_block, cols[1]);
    let guide = vec![
        Line::from(Span::styled("Paru usuario:", Style::default().fg(p.teal).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled("  ~/.config/paru/paru.conf", Style::default().fg(p.subtext))),
        Line::from(""),
        Line::from(Span::styled("Systemd usuario:", Style::default().fg(p.teal).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled("  ~/.config/systemd/user/", Style::default().fg(p.subtext))),
        Line::from(Span::styled("    pacspace-paru-clean.timer", Style::default().fg(p.muted))),
        Line::from(""),
        Line::from(Span::styled("Pacman sistema (sudo):", Style::default().fg(p.peach).add_modifier(Modifier::BOLD))),
        Line::from(Span::styled("  /etc/conf.d/pacman-contrib", Style::default().fg(p.subtext))),
        Line::from(Span::styled("  /etc/pacman.d/hooks/", Style::default().fg(p.subtext))),
        Line::from(Span::styled("    paccache-clean.hook", Style::default().fg(p.muted))),
        Line::from(""),
        Line::from(Span::styled(
            "Consejo: Con CleanAfter + paccache.timer (o hook) tu caché nunca volverá a crecer sin control.",
            Style::default().fg(p.yellow),
        )),
    ];
    frame.render_widget(Paragraph::new(guide).wrap(Wrap { trim: true }), inner);
}

// ---------------------------------------------------------------------------
// Footer + Modales
// ---------------------------------------------------------------------------

fn draw_footer(frame: &mut Frame, app: &App, p: &Palette, area: Rect) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    // Línea 1: Toast o estado
    if let Some(toast) = &app.toast {
        let (icon, col) = match toast.kind {
            ToastKind::Success => ("✓", p.green),
            ToastKind::Warning => ("!", p.yellow),
            ToastKind::Error => ("✗", p.red),
            ToastKind::Info => ("ℹ", p.teal),
        };
        let line = Line::from(vec![
            Span::styled(
                format!(" {icon} "),
                Style::default().fg(p.bg).bg(col).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" {}", toast.msg), Style::default().fg(col).add_modifier(Modifier::BOLD)),
        ]);
        frame.render_widget(Paragraph::new(line), rows[0]);
    } else if app.scanning {
        let line = Line::from(Span::styled(
            format!(" {} Escaneando cachés en paralelo...", app.spinner()),
            Style::default().fg(p.yellow),
        ));
        frame.render_widget(Paragraph::new(line), rows[0]);
    }

    // Línea 2: Keycaps contextuales
    let mut keys: Vec<Span> = vec![Span::raw(" ")];
    if app.filter_active {
        keys.extend(p.keycap("Enter", "Aplicar"));
        keys.extend(p.keycap("Esc", "Limpiar filtro"));
    } else {
        keys.extend(p.keycap("1-6/Tab", "Pestañas"));
        match app.tab {
            Tab::Resumen => {
                keys.extend(p.keycap("Enter", "Abrir"));
                keys.extend(p.keycap("c", "Limpieza rápida"));
            }
            Tab::Pacman | Tab::Sistema => {
                keys.extend(p.keycap("Enter", "Ejecutar"));
            }
            Tab::Paru => {
                keys.extend(p.keycap("a", "Limpiar seguro"));
                keys.extend(p.keycap("Space", "Marcar"));
                keys.extend(p.keycap("d", "Borrar"));
                keys.extend(p.keycap("/", "Buscar"));
                keys.extend(p.keycap("s", "Orden"));
            }
            Tab::UserCache => {
                keys.extend(p.keycap("Space", "Marcar"));
                keys.extend(p.keycap("d", "Borrar"));
                if app.has_ncdu {
                    keys.extend(p.keycap("n", "ncdu"));
                }
                keys.extend(p.keycap("/", "Buscar"));
                keys.extend(p.keycap("s", "Orden"));
            }
            Tab::Auto => {
                keys.extend(p.keycap("Enter", "Activar/Desactivar"));
            }
        }
        keys.extend(p.keycap("t", "Tema"));
        keys.extend(p.keycap("r", "Recargar"));
        keys.extend(p.keycap("?", "Ayuda"));
        keys.extend(p.keycap("q", "Salir"));
    }

    frame.render_widget(
        Paragraph::new(Line::from(keys)).style(Style::default().bg(p.surface)),
        rows[1],
    );
}

fn draw_confirm_modal(frame: &mut Frame, modal: &ConfirmModal, p: &Palette, area: Rect) {
    let w = area.width.min(72).max(44);
    let h = (modal.lines.len() as u16 + 7).min(area.height.saturating_sub(2));
    let popup = Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w,
        height: h,
    };

    frame.render_widget(Clear, popup);

    let border_col = if modal.danger { p.red } else { p.yellow };
    let icon = if modal.danger { "⚠" } else { "◆" };

    let mut content: Vec<Line> = vec![Line::from("")];
    for l in &modal.lines {
        content.push(Line::from(Span::styled(
            format!("  {l}"),
            Style::default().fg(p.text),
        )));
    }
    content.push(Line::from(""));
    content.push(Line::from(vec![
        Span::raw("  "),
        Span::styled(
            " s / Enter ",
            Style::default()
                .fg(p.bg)
                .bg(p.green)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Confirmar    ", Style::default().fg(p.text)),
        Span::styled(
            " n / Esc ",
            Style::default()
                .fg(p.bg)
                .bg(p.red)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Cancelar", Style::default().fg(p.text)),
    ]));

    let widget = Paragraph::new(content)
        .wrap(Wrap { trim: false })
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Double)
                .border_style(Style::default().fg(border_col).add_modifier(Modifier::BOLD))
                .style(Style::default().bg(p.surface).fg(p.text))
                .title(Span::styled(
                    format!(" {icon} {} ", modal.title),
                    Style::default().fg(border_col).add_modifier(Modifier::BOLD),
                )),
        );
    frame.render_widget(widget, popup);
}

fn draw_help_modal(frame: &mut Frame, p: &Palette, area: Rect) {
    let w = area.width.min(68).max(46);
    let h = area.height.min(20).max(14);
    let popup = Rect {
        x: area.x + area.width.saturating_sub(w) / 2,
        y: area.y + area.height.saturating_sub(h) / 2,
        width: w,
        height: h,
    };

    frame.render_widget(Clear, popup);

    let row = |k: &'static str, d: &'static str| -> Line<'static> {
        Line::from(vec![
            Span::styled(
                format!("  {k:<14}"),
                Style::default().fg(p.accent).add_modifier(Modifier::BOLD),
            ),
            Span::styled(d, Style::default().fg(p.text)),
        ])
    };

    let lines = vec![
        Line::from(""),
        row("1–6 / Tab", "Cambiar de pestaña (también con clic de ratón)"),
        row("↑/↓  j/k", "Navegar elementos (también rueda del ratón)"),
        row("Enter", "Abrir sección / ejecutar acción / alternar auto"),
        row("c", "Limpieza rápida segura desde Resumen"),
        row("a", "En Paru: limpiar artefactos + desinstalados"),
        row("Space / d", "Marcar elementos y eliminar los marcados"),
        row("x", "En Paru: vaciar toda ~/.cache/paru/clone"),
        row("/  ·  s", "Buscar en vivo y cambiar orden (Paru / ~/.cache)"),
        row("n", "En ~/.cache: abrir ncdu interactivo"),
        row("t", "Cambiar tema de color (Mocha / Tokyo / Nord)"),
        row("r", "Re-escanear cachés en paralelo"),
        row("?  ·  q", "Mostrar/cerrar ayuda · Salir"),
        Line::from(""),
        Line::from(Span::styled(
            "  Pulsa Esc, ? o Enter para cerrar",
            Style::default().fg(p.muted),
        )),
    ];

    let widget = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(p.accent).add_modifier(Modifier::BOLD))
            .style(Style::default().bg(p.surface).fg(p.text))
            .title(Span::styled(
                " ◆ Atajos de pacspace ",
                Style::default().fg(p.accent).add_modifier(Modifier::BOLD),
            )),
    );
    frame.render_widget(widget, popup);
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else if max_chars > 1 {
        let mut out: String = s.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    } else {
        "…".to_string()
    }
}
