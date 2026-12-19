//! Herdr theme loader and palette definitions.
//!
//! Reads `~/.config/herdr/config.toml` (or `$HERDR_CONFIG_PATH`), respects
//! `auto_switch` + terminal light/dark detection (`COLORFGBG` or macOS
//! AppleInterfaceStyle), and applies `[theme.custom.light]` / `[theme.custom.dark]`
//! overrides on top of built-in palettes.

use ratatui::style::Color;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;

/// Resolved color palette for the launcher UI.
#[derive(Clone, Debug)]
pub struct Theme {
    pub panel_bg: Color,
    pub surface0: Color,
    pub surface1: Color,
    pub surface_dim: Color,
    pub overlay0: Color,
    pub overlay1: Color,
    pub text: Color,
    pub subtext0: Color,
    pub accent: Color,
    pub mauve: Color,
    pub green: Color,
    pub yellow: Color,
    pub red: Color,
    pub blue: Color,
    pub teal: Color,
    pub peach: Color,
    pub border: Color,
}

impl Theme {
    /// Load the theme from Herdr's config file, falling back to Catppuccin Mocha / Latte.
    #[must_use]
    pub fn load() -> Self {
        let cfg = load_theme_config();
        let needs_light_detect =
            cfg.auto_switch.unwrap_or(false) || cfg.name.is_none() || !cfg.custom.is_empty();
        let is_light = needs_light_detect && detect_light_mode();

        let name = if cfg.auto_switch.unwrap_or(false) {
            if is_light {
                cfg.light_name.as_deref().unwrap_or("catppuccin-latte")
            } else {
                cfg.dark_name.as_deref().unwrap_or("catppuccin")
            }
        } else {
            cfg.name.as_deref().unwrap_or(if is_light {
                "catppuccin-latte"
            } else {
                "catppuccin"
            })
        };

        let mut theme = Self::from_name(name);

        if is_light {
            if let Some(custom) = cfg.custom.get("light") {
                theme.apply_overrides(custom);
            }
        } else if let Some(custom) = cfg.custom.get("dark") {
            theme.apply_overrides(custom);
        }

        theme
    }

    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "catppuccin-latte" | "latte" | "github-light" => Self::catppuccin_latte(),
            "tokyo-night" | "tokyonight" => Self::tokyo_night(),
            "dracula" => Self::dracula(),
            "nord" => Self::nord(),
            "gruvbox" => Self::gruvbox(),
            _ => Self::catppuccin_mocha(),
        }
    }

    #[must_use]
    pub fn catppuccin_mocha() -> Self {
        Self {
            panel_bg: Color::Rgb(30, 30, 46),
            surface0: Color::Rgb(49, 50, 68),
            surface1: Color::Rgb(69, 71, 90),
            surface_dim: Color::Rgb(24, 24, 37),
            overlay0: Color::Rgb(108, 112, 134),
            overlay1: Color::Rgb(127, 132, 156),
            text: Color::Rgb(205, 214, 244),
            subtext0: Color::Rgb(166, 173, 200),
            accent: Color::Rgb(137, 180, 250),
            mauve: Color::Rgb(203, 166, 247),
            green: Color::Rgb(166, 227, 161),
            yellow: Color::Rgb(249, 226, 175),
            red: Color::Rgb(243, 139, 168),
            blue: Color::Rgb(137, 180, 250),
            teal: Color::Rgb(148, 226, 213),
            peach: Color::Rgb(250, 179, 135),
            border: Color::Rgb(88, 91, 112),
        }
    }

    #[must_use]
    pub fn catppuccin_latte() -> Self {
        Self {
            panel_bg: Color::Rgb(239, 241, 245),
            surface0: Color::Rgb(204, 208, 218),
            surface1: Color::Rgb(188, 192, 204),
            surface_dim: Color::Rgb(230, 233, 239),
            overlay0: Color::Rgb(156, 160, 176),
            overlay1: Color::Rgb(140, 143, 161),
            text: Color::Rgb(76, 79, 105),
            subtext0: Color::Rgb(108, 111, 133),
            accent: Color::Rgb(30, 102, 245),
            mauve: Color::Rgb(136, 57, 239),
            green: Color::Rgb(64, 160, 43),
            yellow: Color::Rgb(223, 142, 29),
            red: Color::Rgb(210, 15, 57),
            blue: Color::Rgb(30, 102, 245),
            teal: Color::Rgb(23, 146, 153),
            peach: Color::Rgb(254, 100, 11),
            border: Color::Rgb(172, 176, 190),
        }
    }

    #[must_use]
    pub fn tokyo_night() -> Self {
        Self {
            panel_bg: Color::Rgb(26, 27, 38),
            surface0: Color::Rgb(41, 46, 66),
            surface1: Color::Rgb(59, 66, 97),
            surface_dim: Color::Rgb(22, 22, 30),
            overlay0: Color::Rgb(86, 95, 137),
            overlay1: Color::Rgb(115, 122, 162),
            text: Color::Rgb(192, 202, 245),
            subtext0: Color::Rgb(169, 177, 214),
            accent: Color::Rgb(122, 162, 247),
            mauve: Color::Rgb(187, 154, 247),
            green: Color::Rgb(158, 206, 106),
            yellow: Color::Rgb(224, 175, 104),
            red: Color::Rgb(247, 118, 142),
            blue: Color::Rgb(122, 162, 247),
            teal: Color::Rgb(115, 218, 202),
            peach: Color::Rgb(255, 158, 100),
            border: Color::Rgb(65, 72, 104),
        }
    }

    #[must_use]
    pub fn dracula() -> Self {
        Self {
            panel_bg: Color::Rgb(40, 42, 54),
            surface0: Color::Rgb(68, 71, 90),
            surface1: Color::Rgb(98, 114, 164),
            surface_dim: Color::Rgb(33, 34, 44),
            overlay0: Color::Rgb(98, 114, 164),
            overlay1: Color::Rgb(139, 233, 253),
            text: Color::Rgb(248, 248, 242),
            subtext0: Color::Rgb(189, 194, 214),
            accent: Color::Rgb(189, 147, 249),
            mauve: Color::Rgb(255, 121, 198),
            green: Color::Rgb(80, 250, 123),
            yellow: Color::Rgb(241, 250, 140),
            red: Color::Rgb(255, 85, 85),
            blue: Color::Rgb(139, 233, 253),
            teal: Color::Rgb(139, 233, 253),
            peach: Color::Rgb(255, 184, 108),
            border: Color::Rgb(68, 71, 90),
        }
    }

    #[must_use]
    pub fn nord() -> Self {
        Self {
            panel_bg: Color::Rgb(46, 52, 64),
            surface0: Color::Rgb(59, 66, 82),
            surface1: Color::Rgb(67, 76, 94),
            surface_dim: Color::Rgb(40, 45, 56),
            overlay0: Color::Rgb(76, 86, 106),
            overlay1: Color::Rgb(108, 120, 144),
            text: Color::Rgb(236, 239, 244),
            subtext0: Color::Rgb(216, 222, 233),
            accent: Color::Rgb(136, 192, 208),
            mauve: Color::Rgb(180, 142, 173),
            green: Color::Rgb(163, 190, 140),
            yellow: Color::Rgb(235, 203, 139),
            red: Color::Rgb(191, 97, 106),
            blue: Color::Rgb(129, 161, 193),
            teal: Color::Rgb(143, 188, 187),
            peach: Color::Rgb(208, 135, 112),
            border: Color::Rgb(76, 86, 106),
        }
    }

    #[must_use]
    pub fn gruvbox() -> Self {
        Self {
            panel_bg: Color::Rgb(40, 40, 40),
            surface0: Color::Rgb(60, 56, 54),
            surface1: Color::Rgb(80, 73, 69),
            surface_dim: Color::Rgb(29, 32, 33),
            overlay0: Color::Rgb(146, 131, 116),
            overlay1: Color::Rgb(168, 153, 132),
            text: Color::Rgb(235, 219, 178),
            subtext0: Color::Rgb(213, 196, 161),
            accent: Color::Rgb(131, 165, 152),
            mauve: Color::Rgb(211, 134, 155),
            green: Color::Rgb(184, 187, 38),
            yellow: Color::Rgb(250, 189, 47),
            red: Color::Rgb(251, 73, 52),
            blue: Color::Rgb(131, 165, 152),
            teal: Color::Rgb(142, 192, 124),
            peach: Color::Rgb(254, 128, 25),
            border: Color::Rgb(80, 73, 69),
        }
    }

    fn apply_overrides(&mut self, map: &HashMap<String, String>) {
        let set = |key: &str, target: &mut Color| {
            if let Some(val) = map.get(key)
                && let Some(c) = parse_color(val)
            {
                *target = c;
            }
        };
        set("panel_bg", &mut self.panel_bg);
        set("surface0", &mut self.surface0);
        set("surface1", &mut self.surface1);
        set("surface_dim", &mut self.surface_dim);
        set("overlay0", &mut self.overlay0);
        set("overlay1", &mut self.overlay1);
        set("text", &mut self.text);
        set("subtext0", &mut self.subtext0);
        set("accent", &mut self.accent);
        set("mauve", &mut self.mauve);
        set("green", &mut self.green);
        set("yellow", &mut self.yellow);
        set("red", &mut self.red);
        set("blue", &mut self.blue);
        set("teal", &mut self.teal);
        set("peach", &mut self.peach);
        set("border", &mut self.border);
    }
}

#[derive(Default, Deserialize)]
struct HerdrConfigPartial {
    #[serde(default)]
    theme: ThemeConfig,
}

#[derive(Default, Deserialize)]
struct ThemeConfig {
    name: Option<String>,
    auto_switch: Option<bool>,
    dark_name: Option<String>,
    light_name: Option<String>,
    #[serde(default)]
    custom: HashMap<String, HashMap<String, String>>,
}

fn herdr_config_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("HERDR_CONFIG_PATH")
        && !p.is_empty()
    {
        return Some(PathBuf::from(p));
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return Some(PathBuf::from(xdg).join("herdr/config.toml"));
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config/herdr/config.toml"))
}

fn load_theme_config() -> ThemeConfig {
    let Some(path) = herdr_config_path() else {
        return ThemeConfig::default();
    };
    let Ok(content) = std::fs::read_to_string(path) else {
        return ThemeConfig::default();
    };
    toml::from_str::<HerdrConfigPartial>(&content)
        .map(|c| c.theme)
        .unwrap_or_default()
}

fn detect_light_mode() -> bool {
    if let Ok(val) = std::env::var("COLORFGBG")
        && let Some(bg) = val.split(';').next_back()
        && let Ok(n) = bg.trim().parse::<u8>()
    {
        return matches!(n, 7 | 15);
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleInterfaceStyle"])
            .output()
        {
            // When AppleInterfaceStyle is missing (non-zero exit), macOS is in Light mode.
            return !output.status.success();
        }
    }
    false
}

#[must_use]
pub fn parse_color(s: &str) -> Option<Color> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("reset") {
        return Some(Color::Reset);
    }
    if let Some(hex) = s.strip_prefix('#')
        && hex.len() == 6
        && hex.is_ascii()
    {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        return Some(Color::Rgb(r, g, b));
    }
    if let Some(inner) = s.strip_prefix("rgb(").and_then(|x| x.strip_suffix(')')) {
        let mut parts = inner.split(',').map(|p| p.trim().parse::<u8>().ok());
        let r = parts.next()??;
        let g = parts.next()??;
        let b = parts.next()??;
        return Some(Color::Rgb(r, g, b));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_rgb_colors() {
        assert_eq!(parse_color("#0969da"), Some(Color::Rgb(9, 105, 218)));
        assert_eq!(parse_color("rgb(31, 35, 40)"), Some(Color::Rgb(31, 35, 40)));
        assert_eq!(parse_color("reset"), Some(Color::Reset));
        assert_eq!(parse_color("invalid"), None);
        // 6-byte non-ASCII strings must not panic on UTF-8 char boundaries.
        assert_eq!(parse_color("#ééé"), None);
        assert_eq!(parse_color("#🎨ab"), None);
    }

    #[test]
    fn built_in_themes_and_overrides_work() {
        let mut theme = Theme::from_name("tokyo-night");
        let orig_border = theme.border;
        let mut overrides = HashMap::new();
        overrides.insert("panel_bg".to_string(), "#ffffff".to_string());
        overrides.insert("text".to_string(), "#1f2328".to_string());
        overrides.insert("surface_dim".to_string(), "#eeeeee".to_string());
        theme.apply_overrides(&overrides);
        assert_eq!(theme.panel_bg, Color::Rgb(255, 255, 255));
        assert_eq!(theme.text, Color::Rgb(31, 35, 40));
        assert_eq!(theme.border, orig_border);

        overrides.insert("border".to_string(), "#112233".to_string());
        theme.apply_overrides(&overrides);
        assert_eq!(theme.border, Color::Rgb(17, 34, 51));
    }
}
