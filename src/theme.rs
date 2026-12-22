use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, BorderType, Borders};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeKind {
    Mocha,
    TokyoNight,
    Nord,
}

impl ThemeKind {
    pub fn next(self) -> Self {
        match self {
            ThemeKind::Mocha => ThemeKind::TokyoNight,
            ThemeKind::TokyoNight => ThemeKind::Nord,
            ThemeKind::Nord => ThemeKind::Mocha,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            ThemeKind::Mocha => "Mocha",
            ThemeKind::TokyoNight => "Tokyo",
            ThemeKind::Nord => "Nord",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ThemeKind::Mocha => "mocha",
            ThemeKind::TokyoNight => "tokyo",
            ThemeKind::Nord => "nord",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "tokyo" | "tokyonight" | "tokyo-night" => ThemeKind::TokyoNight,
            "nord" => ThemeKind::Nord,
            _ => ThemeKind::Mocha,
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            ThemeKind::Mocha => Palette {
                bg: Color::Rgb(24, 24, 37),
                surface: Color::Rgb(30, 30, 46),
                surface_hi: Color::Rgb(49, 50, 68),
                border: Color::Rgb(88, 91, 112),
                border_focus: Color::Rgb(137, 180, 250),
                text: Color::Rgb(205, 214, 244),
                subtext: Color::Rgb(166, 173, 200),
                muted: Color::Rgb(108, 112, 134),
                accent: Color::Rgb(137, 180, 250), // Sapphire/Blue
                accent_alt: Color::Rgb(180, 190, 254), // Lavender
                teal: Color::Rgb(148, 226, 213),
                green: Color::Rgb(166, 227, 161),
                yellow: Color::Rgb(249, 226, 175),
                peach: Color::Rgb(250, 179, 135),
                red: Color::Rgb(243, 139, 168),
                mauve: Color::Rgb(203, 166, 247),
            },
            ThemeKind::TokyoNight => Palette {
                bg: Color::Rgb(22, 22, 30),
                surface: Color::Rgb(26, 27, 38),
                surface_hi: Color::Rgb(41, 46, 66),
                border: Color::Rgb(65, 72, 104),
                border_focus: Color::Rgb(122, 162, 247),
                text: Color::Rgb(192, 202, 245),
                subtext: Color::Rgb(169, 177, 214),
                muted: Color::Rgb(86, 95, 137),
                accent: Color::Rgb(122, 162, 247),
                accent_alt: Color::Rgb(187, 154, 247),
                teal: Color::Rgb(115, 218, 202),
                green: Color::Rgb(158, 206, 106),
                yellow: Color::Rgb(224, 175, 104),
                peach: Color::Rgb(255, 158, 100),
                red: Color::Rgb(247, 118, 142),
                mauve: Color::Rgb(187, 154, 247),
            },
            ThemeKind::Nord => Palette {
                bg: Color::Rgb(36, 41, 51),
                surface: Color::Rgb(46, 52, 64),
                surface_hi: Color::Rgb(67, 76, 94),
                border: Color::Rgb(76, 86, 106),
                border_focus: Color::Rgb(136, 192, 208),
                text: Color::Rgb(236, 239, 244),
                subtext: Color::Rgb(216, 222, 233),
                muted: Color::Rgb(129, 140, 162),
                accent: Color::Rgb(136, 192, 208),
                accent_alt: Color::Rgb(129, 161, 193),
                teal: Color::Rgb(143, 188, 187),
                green: Color::Rgb(163, 190, 140),
                yellow: Color::Rgb(235, 203, 139),
                peach: Color::Rgb(208, 135, 112),
                red: Color::Rgb(191, 97, 106),
                mauve: Color::Rgb(180, 142, 173),
            },
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub surface: Color,
    pub surface_hi: Color,
    pub border: Color,
    pub border_focus: Color,
    pub text: Color,
    pub subtext: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent_alt: Color,
    pub teal: Color,
    pub green: Color,
    pub yellow: Color,
    pub peach: Color,
    pub red: Color,
    pub mauve: Color,
}

impl Palette {
    pub fn panel<'a>(&self, title: impl Into<String>, focused: bool) -> Block<'a> {
        let border_col = if focused {
            self.border_focus
        } else {
            self.border
        };
        let title_col = if focused { self.accent } else { self.subtext };
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(border_col))
            .style(Style::default().bg(self.surface).fg(self.text))
            .title(Span::styled(
                format!(" {} ", title.into()),
                Style::default().fg(title_col).add_modifier(Modifier::BOLD),
            ))
    }

    pub fn keycap<'a>(&self, key: &'a str, label: &'a str) -> Vec<Span<'a>> {
        vec![
            Span::styled(
                format!(" {key} "),
                Style::default()
                    .fg(self.bg)
                    .bg(self.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!(" {label}  "), Style::default().fg(self.subtext)),
        ]
    }
}
