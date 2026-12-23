use crate::settings::ThemeMode;
use iced::Color;

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub bg_alt: Color,
    pub bg_hover: Color,
    pub bg_selected: Color,
    pub fg: Color,
    pub fg_dim: Color,
    pub accent: Color,
    pub accent_fg: Color,
    pub border: Color,
    pub danger: Color,
    pub unread: Color,
}

pub fn palette(settings: &crate::settings::AppSettings, system_dark: bool) -> Palette {
    let dark = match settings.theme {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => system_dark,
    };
    let accent = parse_hex(&settings.accent).unwrap_or(Color::from_rgb8(0x2f, 0x6f, 0xed));
    if dark {
        Palette {
            bg: Color::from_rgb8(0x1e, 0x1f, 0x24),
            bg_alt: Color::from_rgb8(0x26, 0x28, 0x2e),
            bg_hover: Color::from_rgb8(0x30, 0x33, 0x3a),
            bg_selected: Color::from_rgb8(0x35, 0x3d, 0x4d),
            fg: Color::from_rgb8(0xf2, 0xf2, 0xf5),
            fg_dim: Color::from_rgb8(0x9c, 0xa3, 0xaf),
            accent,
            accent_fg: Color::WHITE,
            border: Color::from_rgb8(0x3a, 0x3d, 0x44),
            danger: Color::from_rgb8(0xe5, 0x53, 0x4b),
            unread: Color::from_rgb8(0x5b, 0x9d, 0xff),
        }
    } else {
        Palette {
            bg: Color::from_rgb8(0xf7, 0xf7, 0xf9),
            bg_alt: Color::from_rgb8(0xff, 0xff, 0xff),
            bg_hover: Color::from_rgb8(0xec, 0xec, 0xf1),
            bg_selected: Color::from_rgb8(0xe2, 0xe8, 0xf5),
            fg: Color::from_rgb8(0x1c, 0x1c, 0x1e),
            fg_dim: Color::from_rgb8(0x6b, 0x6f, 0x76),
            accent,
            accent_fg: Color::WHITE,
            border: Color::from_rgb8(0xdd, 0xdd, 0xe3),
            danger: Color::from_rgb8(0xd3, 0x2f, 0x2f),
            unread: Color::from_rgb8(0x2f, 0x6f, 0xed),
        }
    }
}

pub fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color::from_rgb8(r, g, b))
}

pub fn pad(top: f32, right: f32, bottom: f32, left: f32) -> iced::Padding {
    iced::Padding {
        top,
        right,
        bottom,
        left,
    }
}
