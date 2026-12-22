use std::fs;
use std::path::PathBuf;

use crate::system::home_dir;
use crate::theme::ThemeKind;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub theme: ThemeKind,
    pub paccache_keep: u8,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeKind::Mocha,
            paccache_keep: 2,
        }
    }
}

impl AppConfig {
    pub fn path() -> PathBuf {
        home_dir()
            .join(".config")
            .join("pacspace")
            .join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::path();
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Self {
        let mut cfg = Self::default();
        for line in text.lines() {
            let code = line.split('#').next().unwrap_or("").trim();
            let Some((key, val)) = code.split_once('=') else {
                continue;
            };
            let k = key.trim();
            let v = val.trim().trim_matches('"').trim_matches('\'');
            match k {
                "theme" => cfg.theme = ThemeKind::parse(v),
                "paccache_keep" => {
                    if let Ok(n) = v.parse::<u8>()
                        && (1..=3).contains(&n)
                    {
                        cfg.paccache_keep = n;
                    }
                }
                _ => {}
            }
        }
        cfg
    }

    pub fn serialize(&self) -> String {
        format!(
            "# Configuración persistente de pacspace\n\
theme = \"{}\"\n\
paccache_keep = {}\n",
            self.theme.key(),
            self.paccache_keep
        )
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, self.serialize())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_roundtrip() {
        let cfg = AppConfig {
            theme: ThemeKind::TokyoNight,
            paccache_keep: 1,
        };
        let raw = cfg.serialize();
        let parsed = AppConfig::parse(&raw);
        assert_eq!(cfg, parsed);
    }

    #[test]
    fn test_config_defaults_and_bounds() {
        let parsed = AppConfig::parse("theme = \"nord\"\npaccache_keep = 99\n");
        assert_eq!(parsed.theme, ThemeKind::Nord);
        assert_eq!(parsed.paccache_keep, 2);
    }
}
