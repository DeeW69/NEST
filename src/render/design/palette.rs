//! Colour roles of the NEST interface. A theme ([`crate::render::theme`])
//! provides one [`Palette`]; components never hard-code colours.
//!
//! Container colours are *not* part of the palette: they belong to each
//! container's own style and are never overwritten by the theme.

use crate::container::style::Rgb;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Window background (sidebar, title bar).
    pub background: Rgb,
    /// Cards, popups, content panes.
    pub surface: Rgb,
    /// Resting fill of interactive controls (inputs, buttons, cells).
    pub interactive: Rgb,
    /// Hovered fill.
    pub hover: Rgb,
    pub border: Rgb,
    pub text: Rgb,
    pub text_secondary: Rgb,
    pub accent: Rgb,
    /// Text and glyphs drawn on the accent colour.
    pub on_accent: Rgb,
    pub danger: Rgb,
    pub success: Rgb,
}

impl Palette {
    /// Pressed fill: one step beyond hover, toward the text colour.
    pub fn pressed(&self) -> Rgb {
        self.hover.mix(self.text, 0.10)
    }

    /// Accent under the pointer: slightly toward the text colour.
    pub fn accent_hover(&self) -> Rgb {
        self.accent.mix(self.text, 0.12)
    }

    pub fn accent_pressed(&self) -> Rgb {
        self.accent.mix(self.text, 0.24)
    }

    /// Disabled foreground.
    pub fn disabled(&self) -> Rgb {
        self.text_secondary.mix(self.surface, 0.45)
    }
}

#[cfg(test)]
mod tests {
    use crate::render::theme::{DARK, LIGHT};

    /// WCAG contrast ratio between two colours.
    fn contrast(a: crate::container::style::Rgb, b: crate::container::style::Rgb) -> f32 {
        fn lin(c: u8) -> f32 {
            let c = f32::from(c) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        let l = |c: crate::container::style::Rgb| {
            0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2)
        };
        let (x, y) = (l(a), l(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn text_contrast_meets_wcag_aa() {
        for p in [DARK, LIGHT] {
            assert!(contrast(p.text, p.background) >= 7.0);
            assert!(contrast(p.text, p.surface) >= 7.0);
            assert!(contrast(p.text_secondary, p.surface) >= 4.5);
            assert!(contrast(p.on_accent, p.accent) >= 3.0);
        }
    }

    #[test]
    fn interactive_states_are_distinct() {
        for p in [DARK, LIGHT] {
            assert_ne!(p.interactive, p.hover);
            assert_ne!(p.hover, p.pressed());
            assert_ne!(p.accent, p.accent_hover());
        }
    }
}
