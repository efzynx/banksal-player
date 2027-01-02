use std::sync::OnceLock;

use gpui::{
    hsla, linear_color_stop, linear_gradient, point, px, rgba, Background, BoxShadow, Hsla, Pixels,
};

static RESOLVED_SANS: OnceLock<&'static str> = OnceLock::new();
static RESOLVED_MONO: OnceLock<&'static str> = OnceLock::new();

pub fn init_font_families(available_names: &[String]) {
    let has = |target: &str| available_names.iter().any(|n| n.eq_ignore_ascii_case(target));
    // Cocokkan persis stack WebKitGTK / tokens.css: Inter → Noto Sans (static Black/Bold/Medium/Regular) → Instrument Sans
    let sans = if has("Inter") {
        "Inter"
    } else if has("Noto Sans") {
        "Noto Sans"
    } else if has("Segoe UI") {
        "Segoe UI"
    } else {
        "Instrument Sans"
    };
    let mono = if has("JetBrains Mono") {
        "JetBrains Mono"
    } else if has("Fira Code") {
        "Fira Code"
    } else {
        "Spline Sans Mono"
    };
    let _ = RESOLVED_SANS.set(sans);
    let _ = RESOLVED_MONO.set(mono);
}

pub fn font_sans() -> &'static str {
    RESOLVED_SANS.get().copied().unwrap_or("Instrument Sans")
}

pub fn font_mono() -> &'static str {
    RESOLVED_MONO.get().copied().unwrap_or("Spline Sans Mono")
}

pub const COLOR_SCHEMES: &[(&str, &str, u32, u32)] = &[
    ("amber", "Amber", 0xe0a75eff, 0xa16622ff),
    ("emerald", "Emerald", 0x56d4a0ff, 0x197a54ff),
    ("cobalt", "Cobalt", 0x6da8ffff, 0x245cb8ff),
    ("rose", "Rose", 0xf08ca8ff, 0xb53f64ff),
    ("monochrome", "Mono", 0xe5e5eaff, 0x2a2b2fff),
];

#[allow(dead_code)]
#[derive(Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    pub canvas: Hsla,
    pub surface: Hsla,
    pub glass_strong: Hsla,
    pub lowest: Hsla,
    pub low: Hsla,
    pub base: Hsla,
    pub high: Hsla,
    pub highest: Hsla,
    pub ink: Hsla,
    pub soft: Hsla,
    pub placeholder: Hsla,
    pub accent: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
    pub accent_soft: Hsla,
    pub accent_border: Hsla,
    pub vault: Hsla,
    pub vault_soft: Hsla,
    pub vault_border: Hsla,
    pub border: Hsla,
    pub border_solid: Hsla,
    pub border_soft: Hsla,
    pub error: Hsla,
    pub error_bg: Hsla,
    pub on_error: Hsla,
    pub destructive_bg: Hsla,
    pub destructive_hover: Hsla,
    pub warning: Hsla,
    pub vinyl_rim: Hsla,
    pub vinyl_disc: Hsla,
    pub vinyl_groove: Hsla,
    pub arm_metal: Hsla,
    pub arm_dark: Hsla,
    pub neu_raise_shadow: Hsla,
    pub neu_raise_hi: Hsla,
    pub neu_recess_shadow: Hsla,
    pub neu_recess_hi: Hsla,
    pub neu_rim: Hsla,
    pub brutal: bool,
}

impl Palette {
    pub fn resolve(is_dark: bool, scheme: &str) -> Self {
        Self::resolve_styled(is_dark, scheme, "default")
    }

    pub fn resolve_styled(is_dark: bool, scheme: &str, ui_style: &str) -> Self {
        let mut p = if is_dark { Self::dark() } else { Self::light() };
        let norm = scheme.trim().to_ascii_lowercase();
        if is_dark {
            match norm.as_str() {
                "emerald" => {
                    p.accent = rgba(0x56d4a0ff).into();
                    p.primary = rgba(0x43c28dff).into();
                    p.accent_soft = rgba(0x56d4a024).into();
                    p.accent_border = rgba(0x56d4a073).into();
                }
                "cobalt" => {
                    p.accent = rgba(0x6da8ffff).into();
                    p.primary = rgba(0x5594f2ff).into();
                    p.accent_soft = rgba(0x6da8ff24).into();
                    p.accent_border = rgba(0x6da8ff73).into();
                }
                "rose" => {
                    p.accent = rgba(0xf08ca8ff).into();
                    p.primary = rgba(0xe07694ff).into();
                    p.accent_soft = rgba(0xf08ca824).into();
                    p.accent_border = rgba(0xf08ca873).into();
                }
                "monochrome" => {
                    p.accent = rgba(0xe5e5eaff).into();
                    p.primary = rgba(0xd4d4dcff).into();
                    p.on_primary = rgba(0x121215ff).into();
                    p.accent_soft = rgba(0xe5e5ea22).into();
                    p.accent_border = rgba(0xe5e5ea6b).into();
                }
                _ => {}
            }
        } else {
            match norm.as_str() {
                "emerald" => {
                    p.accent = rgba(0x197a54ff).into();
                    p.primary = rgba(0x146948ff).into();
                    p.accent_soft = rgba(0x197a5422).into();
                    p.accent_border = rgba(0x197a546b).into();
                }
                "cobalt" => {
                    p.canvas = rgba(0xd9e0eaff).into();
                    p.surface = rgba(0xe1e7f0ff).into();
                    p.accent = rgba(0x245cb8ff).into();
                    p.primary = rgba(0x1d4fa3ff).into();
                    p.accent_soft = rgba(0x245cb822).into();
                    p.accent_border = rgba(0x245cb86b).into();
                }
                "rose" => {
                    p.canvas = rgba(0xe6dcdeff).into();
                    p.surface = rgba(0xede4e6ff).into();
                    p.accent = rgba(0xb53f64ff).into();
                    p.primary = rgba(0x9e3255ff).into();
                    p.accent_soft = rgba(0xb53f6422).into();
                    p.accent_border = rgba(0xb53f646b).into();
                }
                "monochrome" => {
                    p.canvas = rgba(0xe1e2e4ff).into();
                    p.surface = rgba(0xe9eaecff).into();
                    p.accent = rgba(0x2a2b2fff).into();
                    p.primary = rgba(0x1f2024ff).into();
                    p.accent_soft = rgba(0x2a2b2f1f).into();
                    p.accent_border = rgba(0x2a2b2f5c).into();
                }
                _ => {}
            }
        }
        if ui_style.trim().eq_ignore_ascii_case("brutalism") {
            p.brutal = true;
            if is_dark {
                p.border = p.ink.opacity(0.88);
                p.border_solid = p.ink;
                p.border_soft = p.ink.opacity(0.55);
            } else {
                p.border = p.ink;
                p.border_solid = p.ink;
                p.border_soft = p.ink.opacity(0.65);
            }
        }
        p
    }

    pub fn dark() -> Self {
        Self {
            is_dark: true,
            canvas: rgba(0x0c0c0eff).into(),
            surface: rgba(0x131317ff).into(),
            glass_strong: rgba(0x16151be8).into(),
            lowest: rgba(0x0f0f13ff).into(),
            low: rgba(0x15151aff).into(),
            base: rgba(0x1b1a20ff).into(),
            high: rgba(0x23222aff).into(),
            highest: rgba(0x2d2b35ff).into(),
            ink: rgba(0xf6f1eaff).into(),
            soft: rgba(0xa9a196ff).into(),
            placeholder: rgba(0x7a736aff).into(),
            accent: rgba(0xe0a75eff).into(),
            primary: rgba(0xd89b4dff).into(),
            on_primary: rgba(0x141009ff).into(),
            accent_soft: rgba(0xe0a75e24).into(),
            accent_border: rgba(0xe0a75e73).into(),
            vault: rgba(0x7cd4b7ff).into(),
            vault_soft: rgba(0x7cd4b722).into(),
            vault_border: rgba(0x7cd4b758).into(),
            border: rgba(0xfff5e815).into(),
            border_solid: rgba(0x2a2831ff).into(),
            border_soft: rgba(0xfff5e810).into(),
            error: rgba(0xf87171ff).into(),
            error_bg: rgba(0x4b151ed4).into(),
            on_error: rgba(0xfee2e2ff).into(),
            destructive_bg: rgba(0xd93f52ff).into(),
            destructive_hover: rgba(0xe5495cff).into(),
            warning: rgba(0xf5b942ff).into(),
            vinyl_rim: rgba(0x1f1e25ff).into(),
            vinyl_disc: rgba(0x121216ff).into(),
            vinyl_groove: rgba(0x2a2832ff).into(),
            arm_metal: rgba(0xcfc7bcff).into(),
            arm_dark: rgba(0x403c45ff).into(),
            neu_raise_shadow: hsla(0.0, 0.0, 0.0, 0.66),
            neu_raise_hi: hsla(0.10, 0.55, 0.96, 0.075),
            neu_recess_shadow: hsla(0.0, 0.0, 0.0, 0.80),
            neu_recess_hi: hsla(0.10, 0.55, 0.96, 0.085),
            neu_rim: hsla(0.10, 0.65, 0.96, 0.12),
            brutal: false,
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            canvas: rgba(0xd7e0dcff).into(),
            surface: rgba(0xdfe7e3ff).into(),
            glass_strong: rgba(0xe2e9e6ee).into(),
            lowest: rgba(0xcdd7d2ff).into(),
            low: rgba(0xd9e2deff).into(),
            base: rgba(0xe2e9e6ff).into(),
            high: rgba(0xebf1eeff).into(),
            highest: rgba(0xf4f8f6ff).into(),
            ink: rgba(0x242a28ff).into(),
            soft: rgba(0x4f5a56ff).into(),
            placeholder: rgba(0x67736eff).into(),
            accent: rgba(0xa16622ff).into(),
            primary: rgba(0x9a5f1dff).into(),
            on_primary: rgba(0xfcfaf6ff).into(),
            accent_soft: rgba(0xa1662222).into(),
            accent_border: rgba(0xa166226b).into(),
            vault: rgba(0x1d7a5eff).into(),
            vault_soft: rgba(0x1d7a5e22).into(),
            vault_border: rgba(0x1d7a5e56).into(),
            border: rgba(0x242a281c).into(),
            border_solid: rgba(0xbcc8c2ff).into(),
            border_soft: rgba(0x242a2814).into(),
            error: rgba(0xb93848ff).into(),
            error_bg: rgba(0xf1cfd4ff).into(),
            on_error: rgba(0x6c1622ff).into(),
            destructive_bg: rgba(0xd93f52ff).into(),
            destructive_hover: rgba(0xe5495cff).into(),
            warning: rgba(0xb4690eff).into(),
            vinyl_rim: rgba(0xcbd5d0ff).into(),
            vinyl_disc: rgba(0xe7ece9ff).into(),
            vinyl_groove: rgba(0xbac5c0ff).into(),
            arm_metal: rgba(0x4a524eff).into(),
            arm_dark: rgba(0x242a28ff).into(),
            neu_raise_shadow: hsla(0.43, 0.10, 0.38, 0.46),
            neu_raise_hi: hsla(0.0, 0.0, 1.0, 0.90),
            neu_recess_shadow: hsla(0.43, 0.10, 0.36, 0.52),
            neu_recess_hi: hsla(0.0, 0.0, 1.0, 0.88),
            neu_rim: hsla(0.0, 0.0, 1.0, 0.85),
            brutal: false,
        }
    }

    pub fn brutal_shadow(&self, offset: Pixels) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: if self.is_dark {
                self.accent.opacity(0.88)
            } else {
                self.ink
            },
            offset: point(offset, offset),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
            inset: false,
        }]
    }

    /// Gradien permukaan emboss untuk kartu Neumorphism (150° dari terang kiri-atas ke gelap kanan-bawah)
    pub fn neu_card_bg(&self) -> Background {
        linear_gradient(
            150.0,
            linear_color_stop(self.low, 0.0),
            linear_color_stop(self.lowest, 1.0),
        )
    }

    /// Gradien permukaan emboss untuk tombol, chip, pill & kontrol taktil
    pub fn neu_raised_bg(&self) -> Background {
        linear_gradient(
            150.0,
            linear_color_stop(self.high, 0.0),
            linear_color_stop(self.base, 1.0),
        )
    }

    /// Gradien tombol aksi utama (accent → primary)
    pub fn neu_primary_bg(&self) -> Background {
        linear_gradient(
            135.0,
            linear_color_stop(self.accent, 0.0),
            linear_color_stop(self.primary, 1.0),
        )
    }

    /// Gradien tombol destruktif merah
    pub fn neu_danger_bg(&self) -> Background {
        linear_gradient(
            135.0,
            linear_color_stop(rgba(0xde4255ff), 0.0),
            linear_color_stop(rgba(0xb4283aff), 1.0),
        )
    }

    /// Bayangan kartu Neumorphism taktil dengan emboss & bevel rim nyata
    pub fn neu_card(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: self.neu_raise_shadow,
                offset: point(px(7.0), px(9.0)),
                blur_radius: px(22.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: self.neu_raise_hi,
                offset: point(px(-5.0), px(-5.0)),
                blur_radius: px(15.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: self.neu_rim,
                offset: point(px(1.0), px(1.5)),
                blur_radius: px(1.0),
                spread_radius: px(0.0),
                inset: true,
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, if self.is_dark { 0.34 } else { 0.14 }),
                offset: point(px(-1.0), px(-1.5)),
                blur_radius: px(2.0),
                spread_radius: px(0.0),
                inset: true,
            },
        ]
    }

    pub fn neu_float(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: self.neu_raise_shadow,
                offset: point(px(9.0), px(13.0)),
                blur_radius: px(28.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: self.neu_raise_hi,
                offset: point(px(-5.0), px(-5.0)),
                blur_radius: px(16.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: self.neu_rim,
                offset: point(px(1.0), px(1.5)),
                blur_radius: px(1.0),
                spread_radius: px(0.0),
                inset: true,
            },
        ]
    }

    pub fn flat_card(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, if self.is_dark { 0.22 } else { 0.10 }),
            offset: point(px(0.0), px(6.0)),
            blur_radius: px(20.0),
            spread_radius: px(0.0),
            inset: false,
        }]
    }

    pub fn neu_raised(&self, spread: Pixels) -> Vec<BoxShadow> {
        let d = spread;
        vec![
            BoxShadow {
                color: self.neu_raise_shadow,
                offset: point(d * 0.95, d * 1.05),
                blur_radius: d * 2.1,
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: self.neu_raise_hi,
                offset: point(-d * 0.65, -d * 0.65),
                blur_radius: d * 1.5,
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: self.neu_rim,
                offset: point(px(1.0), px(1.0)),
                blur_radius: px(0.8),
                spread_radius: px(0.0),
                inset: true,
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 0.0, if self.is_dark { 0.30 } else { 0.12 }),
                offset: point(px(-1.0), px(-1.0)),
                blur_radius: px(1.5),
                spread_radius: px(0.0),
                inset: true,
            },
        ]
    }

    pub fn neu_recessed(&self, depth: Pixels) -> Vec<BoxShadow> {
        let d = depth;
        vec![
            BoxShadow {
                color: self.neu_recess_shadow,
                offset: point(d * 0.95, d * 1.0),
                blur_radius: d * 2.0,
                spread_radius: px(0.0),
                inset: true,
            },
            BoxShadow {
                color: self.neu_recess_hi,
                offset: point(-d * 0.70, -d * 0.70),
                blur_radius: d * 1.5,
                spread_radius: px(0.0),
                inset: true,
            },
        ]
    }

    pub fn neu_primary(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: self.accent.opacity(if self.is_dark { 0.34 } else { 0.28 }),
                offset: point(px(0.0), px(7.0)),
                blur_radius: px(18.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: self.neu_raise_shadow,
                offset: point(px(4.0), px(4.0)),
                blur_radius: px(10.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: hsla(0.0, 0.0, 1.0, 0.30),
                offset: point(px(1.0), px(1.0)),
                blur_radius: px(0.5),
                spread_radius: px(0.0),
                inset: true,
            },
        ]
    }

    pub fn neu_danger(&self) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: rgba(0xd93f5258).into(),
                offset: point(px(0.0), px(6.0)),
                blur_radius: px(16.0),
                spread_radius: px(0.0),
                inset: false,
            },
            BoxShadow {
                color: self.neu_raise_shadow,
                offset: point(px(4.0), px(4.0)),
                blur_radius: px(10.0),
                spread_radius: px(0.0),
                inset: false,
            },
        ]
    }
}
