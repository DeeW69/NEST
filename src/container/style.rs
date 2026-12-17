//! Per-container visual style. Pure data, validated, unit-tested.

use std::fmt;

use serde::{Deserialize, Serialize};

/// 24-bit colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const fn from_u32(v: u32) -> Self {
        Self((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    /// `#RRGGBB`
    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.0, self.1, self.2)
    }

    /// Win32 COLORREF value (0x00BBGGRR).
    pub const fn to_colorref(self) -> u32 {
        self.0 as u32 | (self.1 as u32) << 8 | (self.2 as u32) << 16
    }

    pub const fn from_colorref(v: u32) -> Self {
        Self(v as u8, (v >> 8) as u8, (v >> 16) as u8)
    }

    /// Accepts `#RRGGBB`, `RRGGBB`, `#RGB`, `r,g,b`, `r g b`, `rgb(r, g, b)`.
    pub fn parse(input: &str) -> Option<Self> {
        let s = input.trim();
        let lower = s.to_ascii_lowercase();
        let inner = lower
            .strip_prefix("rgb(")
            .and_then(|r| r.strip_suffix(')'))
            .unwrap_or(&lower);
        let parts: Vec<&str> = inner
            .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
            .filter(|p| !p.is_empty())
            .collect();
        if parts.len() == 3 {
            let v: Vec<u8> = parts.iter().filter_map(|p| p.parse::<u8>().ok()).collect();
            return (v.len() == 3).then(|| Self(v[0], v[1], v[2]));
        }
        let hex = s.strip_prefix('#').unwrap_or(s);
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        match hex.len() {
            6 => u32::from_str_radix(hex, 16).ok().map(Self::from_u32),
            3 => {
                let d: Vec<u8> = hex
                    .chars()
                    .map(|c| c.to_digit(16).unwrap() as u8 * 17)
                    .collect();
                Some(Self(d[0], d[1], d[2]))
            }
            _ => None,
        }
    }

    /// Mix toward black (`amount` < 0) or white (`amount` > 0), -1.0..=1.0.
    pub fn shade(self, amount: f32) -> Self {
        let f = |c: u8| -> u8 {
            let c = f32::from(c);
            let v = if amount < 0.0 {
                c * (1.0 + amount)
            } else {
                c + (255.0 - c) * amount
            };
            v.round().clamp(0.0, 255.0) as u8
        };
        Self(f(self.0), f(self.1), f(self.2))
    }

    /// Linear mix toward `other`: 0.0 = self, 1.0 = other.
    pub fn mix(self, other: Rgb, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let f = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Self(f(self.0, other.0), f(self.1, other.1), f(self.2, other.2))
    }

    /// Relative luminance 0..1 (sRGB approximation), used for contrast.
    pub fn luminance(self) -> f32 {
        (0.2126 * f32::from(self.0) + 0.7152 * f32::from(self.1) + 0.0722 * f32::from(self.2))
            / 255.0
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl Serialize for Rgb {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgb::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("invalid colour {s:?}")))
    }
}

pub const MAX_BORDER_WIDTH: u8 = 8;
pub const MAX_CORNER_RADIUS: u8 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub background: Rgb,
    /// Background opacity in percent (0..=100). Text, buttons and icons stay opaque.
    pub background_opacity: u8,
    pub title_color: Rgb,
    pub text_color: Rgb,
    pub border_color: Rgb,
    /// Logical pixels, 0..=8.
    pub border_width: u8,
    /// Logical pixels, 0..=24.
    pub corner_radius: u8,
    pub shadow: bool,
    pub show_title: bool,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            background: Rgb(0x1E, 0x1F, 0x22),
            background_opacity: 85,
            title_color: Rgb(0xF2, 0xF2, 0xF2),
            text_color: Rgb(0xE6, 0xE6, 0xE6),
            border_color: Rgb(0x45, 0x48, 0x50),
            border_width: 1,
            corner_radius: 8,
            shadow: true,
            show_title: true,
        }
    }
}

impl Style {
    /// Clamp every numeric field into its allowed range.
    pub fn sanitized(mut self) -> Self {
        self.background_opacity = self.background_opacity.min(100);
        self.border_width = self.border_width.min(MAX_BORDER_WIDTH);
        self.corner_radius = self.corner_radius.min(MAX_CORNER_RADIUS);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_hex_and_rgb_forms() {
        assert_eq!(Rgb::parse("#2F8FFF"), Some(Rgb(0x2F, 0x8F, 0xFF)));
        assert_eq!(Rgb::parse("2f8fff"), Some(Rgb(0x2F, 0x8F, 0xFF)));
        assert_eq!(Rgb::parse("#fff"), Some(Rgb(255, 255, 255)));
        assert_eq!(Rgb::parse("47, 143, 255"), Some(Rgb(47, 143, 255)));
        assert_eq!(Rgb::parse("rgb(1 2 3)"), Some(Rgb(1, 2, 3)));
        assert_eq!(Rgb::parse(" 10;20;30 "), Some(Rgb(10, 20, 30)));
    }

    #[test]
    fn parse_rejects_invalid_input() {
        for bad in [
            "", "#12", "#GGGGGG", "256,0,0", "1,2", "1,2,3,4", "#1234567",
        ] {
            assert_eq!(Rgb::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn hex_and_colorref_roundtrip() {
        let c = Rgb(0x12, 0xAB, 0xEF);
        assert_eq!(Rgb::parse(&c.to_hex()), Some(c));
        assert_eq!(Rgb::from_colorref(c.to_colorref()), c);
        assert_eq!(c.to_colorref(), 0x00EF_AB12);
    }

    #[test]
    fn shade_and_luminance() {
        assert_eq!(Rgb(100, 100, 100).shade(-1.0), Rgb(0, 0, 0));
        assert_eq!(Rgb(100, 100, 100).shade(1.0), Rgb(255, 255, 255));
        assert!(Rgb(255, 255, 255).luminance() > 0.99);
        assert!(Rgb(0, 0, 0).luminance() < 0.01);
        assert_eq!(Rgb(0, 0, 0).mix(Rgb(200, 100, 50), 0.5), Rgb(100, 50, 25));
        assert_eq!(Rgb(1, 2, 3).mix(Rgb(9, 9, 9), 0.0), Rgb(1, 2, 3));
        assert_eq!(Rgb(1, 2, 3).mix(Rgb(9, 9, 9), 7.0), Rgb(9, 9, 9));
    }

    #[test]
    fn sanitize_clamps_ranges() {
        let s = Style {
            background_opacity: 250,
            border_width: 99,
            corner_radius: 99,
            ..Style::default()
        }
        .sanitized();
        assert_eq!(
            (s.background_opacity, s.border_width, s.corner_radius),
            (100, 8, 24)
        );
    }

    #[test]
    fn style_json_roundtrip_with_defaults() {
        let s = Style::default();
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"background\":\"#1E1F22\""));
        assert_eq!(serde_json::from_str::<Style>(&json).unwrap(), s);
        let partial: Style = serde_json::from_str(r##"{"background":"#FF0000"}"##).unwrap();
        assert_eq!(partial.background, Rgb(255, 0, 0));
        assert_eq!(partial.border_width, Style::default().border_width);
    }
}
