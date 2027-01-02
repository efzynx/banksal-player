use std::f32::consts::PI;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::Instant;

use banksal_core::audio::format_hz_khz;
use banksal_core::{AlbumSummary, PlayerTrack};
use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, deferred, div, fill, font, img, linear_color_stop, linear_gradient, point, px, rgba,
    size, AnyElement, Bounds, BoxShadow, Context, Div, FontWeight, Hsla, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ObjectFit, ParentElement, PathBuilder, SharedString,
    StatefulInteractiveElement, Styled, StyledImage, TextAlign, TextRun, WindowControlArea,
};

use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{
    char_to_byte, format_bytes, format_ms, ActiveInput, BanksalApp, DownloadStatus, Route,
};
use crate::theme::{font_mono, font_sans, Palette, COLOR_SCHEMES};

// ─── Figcraft v2 Tactile Surface & Control Primitives ───────────────────────────

pub fn surface_card(p: &Palette, neu: bool) -> Div {
    if p.brutal {
        return div()
            .bg(p.surface)
            .border_2()
            .border_color(p.border_solid)
            .rounded(px(3.0))
            .shadow(p.brutal_shadow(px(4.0)));
    }
    let mut d = div()
        .border_1()
        .border_color(p.border)
        .rounded(px(22.0));
    if neu {
        d = d.bg(p.neu_card_bg()).shadow(p.neu_card());
    } else {
        d = d.bg(p.surface).shadow(p.flat_card());
    }
    d
}

pub fn recessed_box(p: &Palette, neu: bool) -> Div {
    if p.brutal {
        return div()
            .bg(p.lowest)
            .border_2()
            .border_color(p.border_solid)
            .rounded(px(2.0));
    }
    let mut d = div()
        .bg(p.lowest)
        .border_1()
        .border_color(p.border_soft)
        .rounded(px(14.0));
    if neu {
        d = d.shadow(p.neu_recessed(px(5.0)));
    }
    d
}

pub fn hairline(p: &Palette) -> Div {
    div().w_full().h(px(1.0)).bg(p.border_soft)
}

pub fn hairline_strong(p: &Palette) -> Div {
    div().w_full().h(px(1.0)).bg(p.border_solid)
}

/// Figcraft v2 `.chip` (h=30, rounded=10, raised neu inactive / recessed neu active)
pub fn neu_pill(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let mut d = div()
        .id(id)
        .h(px(30.0))
        .px(px(11.0))
        .rounded(px(10.0))
        .text_size(px(12.0))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .child(label.into());

    if p.brutal {
        let b = d.rounded(px(3.0)).border_2().border_color(p.border_solid);
        return if active {
            b.bg(p.accent).text_color(p.on_primary)
        } else {
            b.bg(p.surface)
                .text_color(p.ink)
                .shadow(p.brutal_shadow(px(2.5)))
                .hover(|s| s.bg(p.high))
        };
    }
    if active {
        d = d
            .bg(if neu { p.lowest } else { p.high })
            .border_color(p.accent_border)
            .text_color(p.accent);
        if neu {
            d = d.shadow(p.neu_recessed(px(4.5)));
        }
    } else {
        d = d
            .border_color(p.border)
            .text_color(p.soft)
            .hover(|s| s.text_color(p.ink).bg(p.high));
        if neu {
            d = d.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(5.0)));
        } else {
            d = d.bg(p.base);
        }
    }
    d
}

/// Figcraft v2 `.btn-secondary` (h=38, rounded=12)
pub fn secondary_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let mut d = div()
        .id(id)
        .h(px(38.0))
        .px(px(14.0))
        .rounded(px(12.0))
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .child(label.into());
    if p.brutal {
        let b = d.rounded(px(3.0)).border_2().border_color(p.border_solid);
        return if active {
            b.bg(p.accent).text_color(p.on_primary)
        } else {
            b.bg(p.surface)
                .text_color(p.ink)
                .shadow(p.brutal_shadow(px(3.0)))
                .hover(|s| s.bg(p.high))
        };
    }
    if active {
        d = d
            .bg(if neu { p.lowest } else { p.high })
            .border_color(p.accent_border)
            .text_color(p.accent);
        if neu {
            d = d.shadow(p.neu_recessed(px(5.0)));
        }
    } else {
        d = d
            .border_color(p.border)
            .text_color(p.ink)
            .hover(|s| s.bg(p.high).border_color(p.border_solid));
        if neu {
            d = d.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(5.5)));
        } else {
            d = d.bg(p.base);
        }
    }
    d
}

/// Figcraft v2 `.hard-key` untuk Settings Console (h=30, rounded=9)
/// Figcraft v2 `.hard-key` — exact 1:1 SettingsView.svelte (h=30, r=6, mono 11px, crisp ink)
pub fn hard_key(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let mut d = div()
        .id(id)
        .h(px(30.0))
        .px(px(11.0))
        .rounded(px(6.0))
        .font_family(font_mono())
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .flex_shrink_0()
        .child(label.into());
    if p.brutal {
        let b = d.rounded(px(2.0)).border_2().border_color(p.border_solid);
        return if active {
            b.bg(p.accent).text_color(p.on_primary)
        } else {
            b.bg(p.surface)
                .text_color(p.ink)
                .shadow(p.brutal_shadow(px(2.0)))
                .hover(|s| s.bg(p.high))
        };
    }
    if active {
        d = d
            .bg(if neu { p.low } else { p.high })
            .border_color(p.accent_border)
            .text_color(p.accent);
        if neu {
            d = d.shadow(p.neu_recessed(px(3.5)));
        }
    } else {
        d = d
            .border_color(p.border)
            .text_color(p.ink)
            .hover(|s| s.bg(p.high).border_color(p.border_solid));
        if neu {
            d = d.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(4.0)));
        } else {
            d = d.bg(p.base);
        }
    }
    d
}

/// Figcraft v2 `.hard-key.destructive` — tombol merah taktil untuk Settings & Download Queue
pub fn hard_key_destructive(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let mut d = div()
        .id(id)
        .h(px(30.0))
        .px(px(11.0))
        .rounded(px(6.0))
        .font_family(font_mono())
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .bg(p.neu_danger_bg())
        .border_1()
        .border_color(rgba(0xff829166))
        .text_color(rgba(0xffffffff))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .flex_shrink_0()
        .hover(|s| s.bg(p.destructive_hover))
        .child(label.into());
    if neu {
        d = d.shadow(p.neu_danger());
    }
    d
}

/// Figcraft v2 `.btn-primary` (h=40, rounded=14)
pub fn primary_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let mut d = div()
        .id(id)
        .h(px(40.0))
        .px(px(18.0))
        .rounded(px(14.0))
        .bg(p.neu_primary_bg())
        .text_color(p.on_primary)
        .text_size(px(13.0))
        .font_weight(FontWeight::BOLD)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .hover(|s| s.bg(p.primary))
        .child(label.into());
    if p.brutal {
        return d
            .rounded(px(3.0))
            .bg(p.accent)
            .border_2()
            .border_color(p.border_solid)
            .shadow(p.brutal_shadow(px(3.0)));
    }
    if neu {
        d = d.shadow(p.neu_primary());
    }
    d
}

/// Figcraft v2 `.btn-secondary.destructive` (merah penuh)
pub fn danger_btn(
    id: impl Into<gpui::ElementId>,
    label: impl Into<SharedString>,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let mut d = div()
        .id(id)
        .h(px(36.0))
        .px(px(14.0))
        .rounded(px(12.0))
        .bg(p.neu_danger_bg())
        .border_1()
        .border_color(rgba(0xff829159))
        .text_color(rgba(0xffffffff))
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .hover(|s| s.bg(p.destructive_hover))
        .child(label.into());
    if neu {
        d = d.shadow(p.neu_danger());
    }
    d
}

/// Figcraft v2 `.pill` (h=24, rounded=7, 10.5px bold)
pub fn badge_pill(label: impl Into<SharedString>, tone: &str, p: &Palette) -> Div {
    let (bg, border, fg) = match tone {
        "accent" => (p.accent_soft, p.accent_border, p.accent),
        "vault" => (p.vault_soft, p.vault_border, p.vault),
        _ => (p.high, p.border, p.soft),
    };
    div()
        .h(px(24.0))
        .px(px(9.0))
        .rounded(px(7.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(fg)
        .child(label.into())
}

/// Figcraft v2 `.tactile-round`
pub fn icon_btn(
    id: impl Into<gpui::ElementId>,
    ic: &'static str,
    size: f32,
    active: bool,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let color = if active { p.accent } else { p.soft };
    let mut d = div()
        .id(id)
        .size(px(size))
        .rounded(px(999.0))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .border_1()
        .flex_shrink_0()
        .child(icon(ic, px((size * 0.48).clamp(14.0, 22.0)), color));
    if active {
        d = d
            .bg(if neu { p.lowest } else { p.accent_soft })
            .border_color(p.accent_border);
        if neu {
            d = d.shadow(p.neu_recessed(px(4.5)));
        }
    } else {
        d = d
            .border_color(p.border)
            .hover(|s| s.bg(p.high));
        if neu {
            d = d.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(5.0)));
        } else {
            d = d.bg(p.base);
        }
    }
    d
}

/// Figcraft v2 `ConsoleToggle.svelte` — exact 62×28px saklar Hi-Fi dengan rel tengah & grip ganda `||`
pub fn console_toggle(
    id: impl Into<gpui::ElementId>,
    checked: bool,
    vault_tone: bool,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let active_col = if vault_tone { p.vault } else { p.accent };
    let mut track = div()
        .id(id)
        .relative()
        .w(px(62.0))
        .h(px(28.0))
        .rounded(px(8.0))
        .bg(p.lowest)
        .border_1()
        .border_color(p.border)
        .hover(|s| s.border_color(p.border_solid))
        .flex_shrink_0()
        .cursor_pointer();
    if neu {
        track = track.shadow(p.neu_recessed(px(3.5)));
    }
    let groove = div()
        .absolute()
        .left(px(8.0))
        .right(px(8.0))
        .top(px(12.0))
        .h(px(2.0))
        .rounded(px(1.0))
        .bg(p.border_solid);

    let ridge_col = p.lowest.opacity(0.45);
    let mut knob = div()
        .absolute()
        .top(px(3.0))
        .left(px(if checked { 34.0 } else { 4.0 }))
        .w(px(22.0))
        .h(px(20.0))
        .rounded(px(5.0))
        .bg(if checked { active_col } else { p.soft })
        .flex()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .child(div().w(px(2.0)).h(px(11.0)).rounded(px(1.0)).bg(ridge_col))
        .child(div().w(px(2.0)).h(px(11.0)).rounded(px(1.0)).bg(ridge_col));
    if neu {
        knob = knob.shadow(p.neu_raised(px(2.0)));
    }
    track.child(groove).child(knob)
}

/// Figcraft v2 `EqualizerBars.svelte` — 3 batang animasi langsung mengikuti tick pemutaran
pub fn equalizer_bars(playing: bool, tick: u64, color: Hsla) -> Div {
    let phase = (tick as f32) * 0.28;
    let h1 = if playing {
        4.0 + ((phase.sin() * 0.5 + 0.5) * 9.0)
    } else {
        5.0
    };
    let h2 = if playing {
        4.0 + (((phase + 1.9).sin() * 0.5 + 0.5) * 10.0)
    } else {
        9.0
    };
    let h3 = if playing {
        4.0 + (((phase + 3.7).sin() * 0.5 + 0.5) * 8.0)
    } else {
        6.0
    };
    div()
        .h(px(14.0))
        .flex()
        .items_end()
        .gap(px(2.0))
        .child(div().w(px(2.5)).h(px(h1)).rounded(px(2.0)).bg(color))
        .child(div().w(px(2.5)).h(px(h2)).rounded(px(2.0)).bg(color))
        .child(div().w(px(2.5)).h(px(h3)).rounded(px(2.0)).bg(color))
}

/// Sudut rotasi spinner loading (radians) berbasis jam monotonik agar mulus di semua FPS.
pub fn spinner_angle_rad() -> f32 {
    static START: OnceLock<Instant> = OnceLock::new();
    let elapsed = START.get_or_init(Instant::now).elapsed().as_secs_f32();
    (elapsed * std::f32::consts::TAU * 1.15) % std::f32::consts::TAU
}

/// Indikator loading melingkar berputar halus (GPU path arc) untuk Mini Player & Main Player.
pub fn loading_spinner(size: f32, stroke: f32, color: Hsla) -> impl IntoElement {
    let start_angle = spinner_angle_rad();
    let r_f = (size - stroke) * 0.5;
    let arc_span = std::f32::consts::PI * 1.48;
    canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let cx_pt = bounds.origin.x + bounds.size.width * 0.5;
            let cy_pt = bounds.origin.y + bounds.size.height * 0.5;
            let r = px(r_f);
            paint_ring_arc(
                window,
                cx_pt,
                cy_pt,
                r,
                0.0,
                std::f32::consts::TAU,
                px(stroke),
                color.opacity(0.24),
            );
            paint_ring_arc(
                window,
                cx_pt,
                cy_pt,
                r,
                start_angle,
                start_angle + arc_span,
                px(stroke),
                color,
            );
        },
    )
    .size(px(size))
}

static SHEEN_REDUCE_MOTION: AtomicBool = AtomicBool::new(false);

pub fn set_reduce_motion(enabled: bool) {
    SHEEN_REDUCE_MOTION.store(enabled, Ordering::Relaxed);
}

/// Kemajuan animasi kilau slide (sheen) berkala pada lencana TIER dan emblem Hi-Res (siklus 5.5s, sweep 1.76s).
pub fn tier_sheen_phase() -> Option<f32> {
    if SHEEN_REDUCE_MOTION.load(Ordering::Relaxed) {
        return None;
    }
    static START: OnceLock<Instant> = OnceLock::new();
    let elapsed = START.get_or_init(Instant::now).elapsed().as_secs_f32();
    let phase = (elapsed % 5.5) / 5.5;
    if phase >= 0.68 {
        Some(((phase - 0.68) / 0.32).clamp(0.0, 1.0))
    } else {
        None
    }
}

/// Lencana kualitas audio premium: hanya menampilkan `Hi-Res Lossless` atau `Lossless`
/// untuk codec lossless sejati (FLAC, ALAC, WAV, AIFF, DSD, PCM); codec lossy tampil netral.
pub fn quality_badge(track: &PlayerTrack, sm: bool, p: &Palette) -> Div {
    let is_hires = track.is_hi_res();
    let is_lossless = track.is_lossless();
    let label = if is_hires {
        "Hi-Res".to_string()
    } else {
        track.quality_label()
    };
    let h = if sm { 19.0 } else { 22.0 };
    let px_l = if sm { 6.0 } else { 7.5 };
    let px_r = if sm { 6.5 } else { 8.5 };
    let fs = if sm { 9.0 } else { 9.8 };
    let ic_sz = if sm { 10.5 } else { 11.5 };

    if is_hires {
        // Metallic embossed gold Hi-Res emblem with sliding sheen (pill shape preserved)
        let bg = linear_gradient(
            135.0,
            linear_color_stop(rgba(0xfce39cff), 0.0),
            linear_color_stop(rgba(0xc8821eff), 1.0),
        );
        let fg: Hsla = rgba(0x1b1103ff).into();
        let bd: Hsla = if p.is_dark {
            rgba(0xffebb0aa).into()
        } else {
            rgba(0x8e560dff).into()
        };
        let mut el = div()
            .relative()
            .overflow_hidden()
            .h(px(h))
            .pl(px(px_l))
            .pr(px(px_r))
            .rounded(px(999.0))
            .bg(bg)
            .border_1()
            .border_color(bd)
            .shadow(vec![
                BoxShadow {
                    color: rgba(0xfff6d199).into(),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(0.0),
                    inset: true,
                },
                BoxShadow {
                    color: rgba(0x61380455).into(),
                    offset: point(px(0.0), px(-1.0)),
                    blur_radius: px(0.0),
                    spread_radius: px(0.0),
                    inset: true,
                },
                BoxShadow {
                    color: rgba(0xe3a93e38).into(),
                    offset: point(px(0.0), px(1.0)),
                    blur_radius: px(4.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ])
            .flex()
            .items_center()
            .gap(px(if sm { 3.5 } else { 4.5 }))
            .flex_shrink_0()
            .child(icon("lossless_wave", px(ic_sz), fg))
            .child(
                div()
                    .text_size(px(fs))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(fg)
                    .child(label),
            );
        if let Some(raw_p) = tier_sheen_phase() {
            let eased = if raw_p < 0.5 {
                2.0 * raw_p * raw_p
            } else {
                1.0 - (-2.0 * raw_p + 2.0).powi(2) / 2.0
            };
            let sheen_canvas = canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let w = f32::from(bounds.size.width).max(1.0);
                    let bh = f32::from(bounds.size.height).max(1.0);
                    let skew = bh * 0.45;
                    let center_x = -w * 0.55 + (w * 2.15) * eased;
                    let paint_band = |cx_off: f32, half_w: f32, alpha: f32, win: &mut gpui::Window| {
                        let mut pb = PathBuilder::fill();
                        let lx = f32::from(bounds.left()) + cx_off;
                        let ty = f32::from(bounds.top()) - 2.0;
                        let by = f32::from(bounds.top()) + bh + 2.0;
                        pb.move_to(point(px(lx - half_w + skew), px(ty)));
                        pb.line_to(point(px(lx + half_w + skew), px(ty)));
                        pb.line_to(point(px(lx + half_w - skew), px(by)));
                        pb.line_to(point(px(lx - half_w - skew), px(by)));
                        pb.close();
                        if let Ok(path) = pb.build() {
                            win.paint_path(
                                path,
                                Hsla {
                                    h: 0.12,
                                    s: 0.9,
                                    l: 0.95,
                                    a: alpha,
                                },
                            );
                        }
                    };
                    paint_band(center_x, (w * 0.2).max(10.0), 0.22, window);
                    paint_band(center_x, (w * 0.08).max(4.5), 0.52, window);
                },
            )
            .absolute()
            .inset_0();
            el = el.child(sheen_canvas);
        }
        el
    } else if is_lossless {
        let bg = if p.is_dark {
            linear_gradient(
                135.0,
                linear_color_stop(rgba(0x7cd4b722), 0.0),
                linear_color_stop(rgba(0x4ba58b18), 1.0),
            )
        } else {
            linear_gradient(
                135.0,
                linear_color_stop(rgba(0x7cd4b738), 0.0),
                linear_color_stop(rgba(0x1d7a5e22), 1.0),
            )
        };
        let fg: Hsla = p.vault;
        let bd: Hsla = p.vault.opacity(0.42);
        div()
            .h(px(h))
            .pl(px(px_l))
            .pr(px(px_r))
            .rounded(px(999.0))
            .bg(bg)
            .border_1()
            .border_color(bd)
            .shadow(vec![BoxShadow {
                color: rgba(0xffffff18).into(),
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(0.0),
                spread_radius: px(0.0),
                inset: true,
            }])
            .flex()
            .items_center()
            .gap(px(if sm { 3.5 } else { 4.5 }))
            .flex_shrink_0()
            .child(icon("lossless_wave", px(ic_sz), fg))
            .child(
                div()
                    .text_size(px(fs))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(fg)
                    .child(label),
            )
    } else {
        div()
            .h(px(h))
            .px(px(if sm { 6.0 } else { 7.5 }))
            .rounded(px(999.0))
            .bg(p.low)
            .border_1()
            .border_color(p.border_soft)
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .child(
                div()
                    .font_family(font_mono())
                    .text_size(px(fs))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.soft)
                    .child(label),
            )
    }
}

pub fn tier_badge(tier: &str, p: &Palette) -> Div {
    render_tier_badge_impl(tier, "", "", false, p)
}

pub fn tier_badge_sm(tier: &str, p: &Palette) -> Div {
    render_tier_badge_impl(tier, "", "", true, p)
}

pub fn tier_badge_styled(slug: &str, name: &str, color: &str, p: &Palette) -> Div {
    render_tier_badge_impl(slug, name, color, false, p)
}

fn render_tier_badge_impl(tier: &str, custom_name: &str, custom_color: &str, sm: bool, p: &Palette) -> Div {
    let norm = tier.trim().to_ascii_uppercase();
    let col = custom_color.trim().to_ascii_lowercase();
    let kind = match col.as_str() {
        "gold" => "premium",
        "blue" => "pro",
        "emerald" => "emerald",
        "violet" => "violet",
        "rose" => "rose",
        "neutral" => "free",
        _ => match norm.as_str() {
            "OWNER" | "ADMIN" => "owner",
            "PREMIUM" | "VVIP" | "ULTRA" | "AUDIOPHILE" => "premium",
            "PRO" | "PLUS" | "VIP" => "pro",
            _ => "free",
        },
    };
    let display = if !custom_name.trim().is_empty() {
        custom_name.trim().to_ascii_uppercase()
    } else if norm.is_empty() {
        "FREE".to_string()
    } else if kind == "owner" {
        "OWNER".to_string()
    } else {
        norm.clone()
    };

    let (emblem, bg, border, fg, glow): (&'static str, gpui::Background, Hsla, Hsla, Option<Hsla>) =
        match kind {
            "premium" => (
                "crown",
                linear_gradient(
                    135.0,
                    linear_color_stop(rgba(0xf7d996ff), 0.0),
                    linear_color_stop(rgba(0xad6f1eff), 1.0),
                ),
                rgba(0xffecb3b8).into(),
                rgba(0x1c1205ff).into(),
                Some(rgba(0xe0a75e58).into()),
            ),
            "pro" => (
                "diamond",
                linear_gradient(
                    135.0,
                    linear_color_stop(rgba(0x2b5be8ff), 0.0),
                    linear_color_stop(rgba(0x1d3fb8ff), 1.0),
                ),
                rgba(0x93c5fd8c).into(),
                rgba(0xeff6ffff).into(),
                Some(rgba(0x3b82f652).into()),
            ),
            "emerald" => (
                "diamond",
                linear_gradient(
                    135.0,
                    linear_color_stop(rgba(0x10b981ff), 0.0),
                    linear_color_stop(rgba(0x059669ff), 1.0),
                ),
                rgba(0x6ee7b788).into(),
                rgba(0xecfdf5ff).into(),
                Some(rgba(0x10b98152).into()),
            ),
            "violet" => (
                "crown",
                linear_gradient(
                    135.0,
                    linear_color_stop(rgba(0x8b5cf6ff), 0.0),
                    linear_color_stop(rgba(0x6d28d9ff), 1.0),
                ),
                rgba(0xc4b5fd88).into(),
                rgba(0xf5f3ffff).into(),
                Some(rgba(0x8b5cf652).into()),
            ),
            "rose" => (
                "diamond",
                linear_gradient(
                    135.0,
                    linear_color_stop(rgba(0xf43f5eff), 0.0),
                    linear_color_stop(rgba(0xbe123cff), 1.0),
                ),
                rgba(0xfda4af88).into(),
                rgba(0xfff1f2ff).into(),
                Some(rgba(0xf43f5e52).into()),
            ),
            "owner" => (
                "shield_star",
                linear_gradient(
                    135.0,
                    linear_color_stop(rgba(0x165e4aff), 0.0),
                    linear_color_stop(rgba(0x104537ff), 1.0),
                ),
                rgba(0x86efca85).into(),
                rgba(0xd4fce9ff).into(),
                Some(rgba(0x1d91704d).into()),
            ),
            _ => (
                "vinyl_ring",
                if p.is_dark {
                    linear_gradient(
                        145.0,
                        linear_color_stop(rgba(0xa4aeba33), 0.0),
                        linear_color_stop(rgba(0x70788424), 1.0),
                    )
                } else {
                    linear_gradient(
                        145.0,
                        linear_color_stop(rgba(0xedf2f0ff), 0.0),
                        linear_color_stop(rgba(0xd8e1ddff), 1.0),
                    )
                },
                if p.is_dark {
                    rgba(0xbcc6d252).into()
                } else {
                    rgba(0x4f5a5647).into()
                },
                if p.is_dark {
                    p.soft
                } else {
                    rgba(0x42504cff).into()
                },
                None,
            ),
        };

    let h = if sm { 20.0 } else { 24.0 };
    let pl = if sm { 6.0 } else { 8.0 };
    let pr = if sm { 7.0 } else { 10.0 };
    let ic_sz = if sm {
        if kind == "free" { 10.0 } else { 11.0 }
    } else if kind == "free" {
        12.0
    } else {
        13.0
    };
    let fs = if sm { 9.0 } else { 10.0 };

    let sheen_alpha = match kind {
        "premium" => 0.42_f32,
        "pro" => 0.34,
        "owner" => 0.22,
        _ => 0.0,
    };
    let sheen_prog = if sheen_alpha > 0.0 {
        tier_sheen_phase()
    } else {
        None
    };

    let mut el = div()
        .relative()
        .overflow_hidden()
        .h(px(h))
        .pl(px(pl))
        .pr(px(pr))
        .rounded(px(999.0))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .gap(px(if sm { 4.0 } else { 5.0 }))
        .flex_shrink_0()
        .child(icon(emblem, px(ic_sz), fg))
        .child(
            div()
                .text_size(px(fs))
                .font_weight(FontWeight::EXTRA_BOLD)
                .text_color(fg)
                .child(display),
        );

    if let Some(raw_p) = sheen_prog {
        // Ease-in-out sweep mirrored from TierBadge.svelte (112° tilted metallic foil glint)
        let eased = if raw_p < 0.5 {
            2.0 * raw_p * raw_p
        } else {
            1.0 - (-2.0 * raw_p + 2.0).powi(2) / 2.0
        };
        let a_outer = sheen_alpha * 0.35;
        let a_core = sheen_alpha;
        let sheen_canvas = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let w = f32::from(bounds.size.width).max(1.0);
                let bh = f32::from(bounds.size.height).max(1.0);
                let skew = bh * 0.42;
                let center_x = -w * 0.55 + (w * 2.15) * eased;

                let paint_band = |cx_off: f32, half_w: f32, alpha: f32, win: &mut gpui::Window| {
                    let mut pb = PathBuilder::fill();
                    let lx = f32::from(bounds.left()) + cx_off;
                    let ty = f32::from(bounds.top()) - 2.0;
                    let by = f32::from(bounds.top()) + bh + 2.0;
                    pb.move_to(point(px(lx - half_w + skew), px(ty)));
                    pb.line_to(point(px(lx + half_w + skew), px(ty)));
                    pb.line_to(point(px(lx + half_w - skew), px(by)));
                    pb.line_to(point(px(lx - half_w - skew), px(by)));
                    pb.close();
                    if let Ok(path) = pb.build() {
                        win.paint_path(path, Hsla { h: 0.0, s: 0.0, l: 1.0, a: alpha });
                    }
                };
                paint_band(center_x, (w * 0.22).max(12.0), a_outer, window);
                paint_band(center_x, (w * 0.09).max(5.0), a_core, window);
            },
        )
        .absolute()
        .inset_0();
        el = el.child(sheen_canvas);
    }

    let mut shadows = vec![BoxShadow {
        color: rgba(0xffffff38).into(),
        offset: point(px(0.0), px(1.0)),
        blur_radius: px(0.0),
        spread_radius: px(0.0),
        inset: true,
    }];
    if let Some(gc) = glow {
        shadows.push(BoxShadow {
            color: gc,
            offset: point(px(0.0), px(3.0)),
            blur_radius: px(10.0),
            spread_radius: px(0.0),
            inset: false,
        });
    }
    el = el.shadow(shadows);
    el
}

pub fn cover_box(path: Option<PathBuf>, size: f32, radius: f32, p: &Palette) -> Div {
    let base = div()
        .size(px(size))
        .rounded(px(radius))
        .overflow_hidden()
        .bg(p.base)
        .border_1()
        .border_color(p.border_soft)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0();
    if let Some(path) = path {
        base.child(
            img(path)
                .size(px(size))
                .object_fit(ObjectFit::Cover)
                .rounded(px(radius)),
        )
    } else {
        base.child(icon(
            "album",
            px((size * 0.42).clamp(16.0, 46.0)),
            p.accent.opacity(0.75),
        ))
    }
}

/// Kartu album tipis & bersih dengan efek hover taktil (lift halus, kilau sleeve,
/// scrim gradasi bawah, badge info mikro, dan tombol Quick-Play melayang).
pub fn render_album_card(
    app: &mut BanksalApp,
    id_prefix: &str,
    index: usize,
    album: &AlbumSummary,
    art_sz: f32,
    sub_text: String,
    sub_color: Hsla,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let cov = app.request_cover(&album.cover_hash);
    let is_playing_alb = app.is_current_album(&album.album, &album.artist);
    let playing = app.is_playing();
    let tick = app.tick_counter;

    let hover_key = format!("{id_prefix}-{index}-{}", album.album);
    let raw_t = app.album_hover_t.get(&hover_key).copied().unwrap_or(0.0);
    let t = 1.0 - (1.0 - raw_t).powi(3); // cubic ease-out

    let alb_click = album.clone();
    let alb_play = album.clone();
    let hk_hover = hover_key.clone();

    let idle_border: Hsla = if is_playing_alb {
        p.accent_border
    } else if p.is_dark {
        rgba(0xfff5e80b).into()
    } else {
        rgba(0x242a2812).into()
    };
    let mut border_col = idle_border;
    if t > 0.01 && !is_playing_alb {
        let mut rim = p.accent;
        rim.a = (0.06 + 0.40 * t).min(0.46);
        border_col = rim;
    } else if t > 0.01 && is_playing_alb {
        let mut rim = p.accent;
        rim.a = (0.45 + 0.30 * t).min(0.75);
        border_col = rim;
    }

    let micro_label = if album.track_count > 0 {
        if en {
            format!("{} trk", album.track_count)
        } else {
            format!("{} lagu", album.track_count)
        }
    } else if album.year > 0 {
        album.year.to_string()
    } else {
        String::new()
    };

    let mut card = div()
        .id(SharedString::from(format!("{id_prefix}-{index}")))
        .relative()
        .top(px(-4.0 * t))
        .w_full()
        .min_w_0()
        .rounded(px(14.0))
        .p(px(7.0))
        .border_1()
        .border_color(border_col)
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap(px(7.0))
        .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
            if *hovered {
                if this.hovered_album_key.as_deref() != Some(hk_hover.as_str()) {
                    this.hovered_album_key = Some(hk_hover.clone());
                    cx.notify();
                }
            } else if this.hovered_album_key.as_deref() == Some(hk_hover.as_str()) {
                this.hovered_album_key = None;
                cx.notify();
            }
        }))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.open_album_detail(alb_click.clone());
            cx.notify();
        }));

    if neu {
        card = card.bg(if t > 0.25 {
            linear_gradient(
                150.0,
                linear_color_stop(p.high, 0.0),
                linear_color_stop(p.low, 1.0),
            )
        } else {
            p.neu_card_bg()
        });
        let mut shadows = if t > 0.01 {
            vec![
                BoxShadow {
                    color: p.neu_raise_shadow,
                    offset: point(px(6.0), px(8.0 + 6.0 * t)),
                    blur_radius: px(16.0 + 12.0 * t),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: p.neu_raise_hi,
                    offset: point(px(-4.0), px(-4.0)),
                    blur_radius: px(12.0 + 4.0 * t),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: p.accent.opacity(0.16 * t),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(16.0 * t),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: p.neu_rim,
                    offset: point(px(1.0), px(1.0)),
                    blur_radius: px(1.0),
                    spread_radius: px(0.0),
                    inset: true,
                },
            ]
        } else {
            vec![
                BoxShadow {
                    color: p.neu_raise_shadow.opacity(0.75),
                    offset: point(px(4.0), px(5.0)),
                    blur_radius: px(14.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: p.neu_raise_hi.opacity(0.7),
                    offset: point(px(-3.0), px(-3.0)),
                    blur_radius: px(10.0),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]
        };
        if is_playing_alb && t <= 0.01 {
            shadows.push(BoxShadow {
                color: p.accent.opacity(0.14),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(12.0),
                spread_radius: px(0.0),
                inset: false,
            });
        }
        card = card.shadow(shadows);
    } else {
        card = card.bg(if t > 0.25 { p.high } else { p.surface });
        if t > 0.01 {
            card = card.shadow(vec![
                BoxShadow {
                    color: rgba(0x00000066).into(),
                    offset: point(px(0.0), px(6.0 + 6.0 * t)),
                    blur_radius: px(14.0 + 10.0 * t),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: p.accent.opacity(0.14 * t),
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(14.0 * t),
                    spread_radius: px(0.0),
                    inset: false,
                },
            ]);
        }
    }

    let art_wrap = div()
        .relative()
        .size(px(art_sz))
        .rounded(px(9.0))
        .overflow_hidden()
        .flex_shrink_0()
        .child(cover_box(cov, art_sz, 9.0, p))
        // Diagonal glossy sleeve sheen on hover
        .when(t > 0.01, |el| {
            el.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(9.0))
                    .opacity(t * 0.85)
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(rgba(0xffffff2c), 0.0),
                        linear_color_stop(rgba(0xffffff00), 0.50),
                    )),
            )
            // Warm dark bottom scrim for crisp floating button contrast
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(9.0))
                    .opacity(t)
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(rgba(0x08070c00), 0.36),
                        linear_color_stop(rgba(0x08070cc8), 1.0),
                    )),
            )
        })
        // Micro track count / year badge bottom-left on hover
        .when(t > 0.05 && !micro_label.is_empty(), |el| {
            el.child(
                div()
                    .absolute()
                    .left(px(8.0))
                    .bottom(px(6.0 + 4.0 * t))
                    .opacity(t)
                    .px(px(6.0))
                    .py(px(2.5))
                    .rounded(px(6.0))
                    .bg(rgba(0x0d0c11b8))
                    .text_size(px(10.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(0xf6f1eaff))
                    .child(micro_label),
            )
        })
        // Equalizer badge when playing (cross-fades neatly into Play/Pause pill on hover)
        .when(is_playing_alb && t < 0.85, |el| {
            el.child(
                div()
                    .absolute()
                    .right(px(7.0))
                    .bottom(px(7.0))
                    .opacity(1.0 - t)
                    .px(px(6.0))
                    .py(px(4.0))
                    .rounded(px(8.0))
                    .bg(p.accent)
                    .child(equalizer_bars(playing, tick, p.on_primary)),
            )
        })
        // Floating Quick-Play / Pause button bottom-right on hover
        .when(t > 0.02, |el| {
            el.child(
                div()
                    .id(SharedString::from(format!("{id_prefix}-{index}-play")))
                    .absolute()
                    .right(px(7.0))
                    .bottom(px(2.0 + 6.0 * t))
                    .size(px(34.0))
                    .rounded(px(999.0))
                    .opacity(t)
                    .bg(p.neu_primary_bg())
                    .border_1()
                    .border_color(rgba(0xffffff2e))
                    .shadow(vec![BoxShadow {
                        color: rgba(0x00000080).into(),
                        offset: point(px(0.0), px(4.0)),
                        blur_radius: px(12.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.play_album_direct(alb_play.clone());
                        cx.notify();
                    }))
                    .child(icon(
                        if is_playing_alb && playing {
                            "pause"
                        } else {
                            "play"
                        },
                        px(16.0),
                        p.on_primary,
                    )),
            )
        });

    div()
        .relative()
        .min_w_0()
        .w_full()
        .child(
            card.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(art_wrap),
            )
            .child(
                div()
                    .w_full()
                    .px(px(2.0))
                    .pb(px(1.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if is_playing_alb || t > 0.25 {
                                p.accent
                            } else {
                                p.ink
                            })
                            .truncate()
                            .child(album.album.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(sub_color)
                            .truncate()
                            .child(sub_text),
                    ),
            ),
        )
}

pub fn text_input_box(
    app: &BanksalApp,
    id: impl Into<gpui::ElementId>,
    field: ActiveInput,
    placeholder: &str,
    masked: bool,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> gpui::Stateful<Div> {
    text_input_box_validated(app, id, field, placeholder, masked, false, p, neu, cx)
}

pub fn text_input_box_validated(
    app: &BanksalApp,
    id: impl Into<gpui::ElementId>,
    field: ActiveInput,
    placeholder: &str,
    masked: bool,
    has_error: bool,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> gpui::Stateful<Div> {
    let focused = app.active_input == Some(field);
    let is_secret = masked;
    let effectively_masked = is_secret && !app.revealed_inputs.contains(&field);
    let raw = app.input_value(field);
    let display: String = if effectively_masked {
        "•".repeat(raw.chars().count())
    } else {
        raw.to_string()
    };
    let is_empty = display.is_empty();
    let paint_text = if is_empty {
        placeholder.to_string()
    } else {
        display.clone()
    };
    let char_len = display.chars().count();
    let cursor = if focused {
        app.input_cursor.min(char_len)
    } else {
        0
    };
    let sel_range = if focused {
        app.active_selection_range().map(|(a, b)| (a.min(char_len), b.min(char_len)))
    } else {
        None
    };

    let bounds_map = app.input_text_bounds.clone();
    let scroll_x_cell = app.input_scroll_x.clone();
    let fg_col = if is_empty { p.placeholder } else { p.ink };
    let caret_col = p.accent;
    let sel_bg = p.accent.opacity(0.28);
    let text_for_paint = SharedString::from(paint_text);
    let display_for_metrics = display;

    let text_canvas = canvas(
        move |bounds, _window, _cx| {
            bounds_map.borrow_mut().insert(field, bounds);
        },
        move |bounds, _, window, cx| {
            let vw = f32::from(bounds.size.width).max(1.0);
            let run = TextRun {
                len: text_for_paint.len(),
                font: font(font_sans()),
                color: fg_col,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shaped = window.text_system().shape_line(
                text_for_paint.clone(),
                px(13.0),
                &[run],
                None,
            );

            let (scroll_x, caret_x_opt) = if focused {
                let caret_x = if display_for_metrics.is_empty() {
                    px(0.0)
                } else {
                    shaped.x_for_index(char_to_byte(&display_for_metrics, cursor))
                };
                let cx_f = f32::from(caret_x);
                let mut sx = scroll_x_cell.get().max(0.0);
                if cx_f < sx + 2.0 {
                    sx = (cx_f - 4.0).max(0.0);
                } else if cx_f > sx + vw - 6.0 {
                    sx = (cx_f - vw + 8.0).max(0.0);
                }
                let max_sx = (f32::from(shaped.width) - vw + 8.0).max(0.0);
                sx = sx.min(max_sx);
                scroll_x_cell.set(sx);
                (sx, Some(caret_x))
            } else {
                (0.0, None)
            };

            let line_h = px(18.0);
            let text_y = bounds.top() + (bounds.size.height - line_h) * 0.5;
            let origin = point(bounds.left() - px(scroll_x), text_y);

            if let Some((lo, hi)) = sel_range {
                if lo < hi && !display_for_metrics.is_empty() {
                    let x0 = shaped.x_for_index(char_to_byte(&display_for_metrics, lo));
                    let x1 = shaped.x_for_index(char_to_byte(&display_for_metrics, hi));
                    let sel_l = (bounds.left() + x0 - px(scroll_x)).max(bounds.left());
                    let sel_r = (bounds.left() + x1 - px(scroll_x)).min(bounds.right());
                    if sel_r > sel_l {
                        window.paint_quad(fill(
                            Bounds {
                                origin: point(
                                    sel_l,
                                    bounds.top() + (bounds.size.height - px(20.0)) * 0.5,
                                ),
                                size: size(sel_r - sel_l, px(20.0)),
                            },
                            sel_bg,
                        ));
                    }
                }
            }

            let _ = shaped.paint(origin, line_h, TextAlign::Left, None, window, cx);

            if let Some(caret_x) = caret_x_opt {
                let draw_x = bounds.left() + caret_x - px(scroll_x);
                if draw_x >= bounds.left() - px(1.0) && draw_x <= bounds.right() + px(1.0) {
                    window.paint_quad(fill(
                        Bounds {
                            origin: point(
                                draw_x,
                                bounds.top() + (bounds.size.height - px(18.0)) * 0.5,
                            ),
                            size: size(px(1.5), px(18.0)),
                        },
                        caret_col,
                    ));
                }
            }
        },
    )
    .size_full();

    let mut d = div()
        .id(id)
        .h(px(40.0))
        .px(px(12.0))
        .rounded(px(12.0))
        .bg(p.lowest)
        .border_1()
        .border_color(if has_error {
            p.error
        } else if focused {
            p.accent_border
        } else {
            p.border_soft
        })
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_text()
        .overflow_hidden()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                let cur_masked = is_secret && !this.revealed_inputs.contains(&field);
                this.update_input_pointer(field, ev.position.x, cur_masked, window, ev.modifiers.shift);
                this.input_dragging = true;
                cx.notify();
            }),
        );
    if neu {
        d = d.shadow(p.neu_recessed(px(4.5)));
    }
    let d = d.child(div().flex_1().h_full().overflow_hidden().child(text_canvas));
    if is_secret {
        let eye_icon = if effectively_masked { "eye" } else { "eye_off" };
        let eye_col = if effectively_masked { p.soft } else { p.accent };
        d.child(
            div()
                .id(SharedString::from(format!("eye-{field:?}")))
                .size(px(26.0))
                .rounded(px(8.0))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .cursor_pointer()
                .hover(|s| s.bg(p.high))
                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_input_reveal(field);
                    cx.notify();
                }))
                .child(icon(eye_icon, px(15.0), eye_col)),
        )
    } else {
        d
    }
}

/// Membungkus teks multi-baris sesuai lebar viewport (shared antara paint & hit-test klik).
pub fn wrap_multiline_lines(
    text_src: &str,
    vw: f32,
    fg_col: gpui::Hsla,
    window: &mut gpui::Window,
) -> Vec<(usize, usize, String)> {
    let mut lines: Vec<(usize, usize, String)> = Vec::new();
    let chars: Vec<char> = text_src.chars().collect();
    let mut start = 0usize;
    while start < chars.len() {
        let mut end = start;
        let mut last_space: Option<usize> = None;
        while end < chars.len() {
            let ch = chars[end];
            if ch == '\n' {
                break;
            }
            let next_end = end + 1;
            let candidate: String = chars[start..next_end].iter().collect();
            let run = TextRun {
                len: candidate.len(),
                font: font(font_sans()),
                color: fg_col,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let shaped = window.text_system().shape_line(
                SharedString::from(candidate),
                px(13.0),
                &[run],
                None,
            );
            if f32::from(shaped.width) > vw - 2.0 && end > start {
                if let Some(sp) = last_space.filter(|&s| s > start) {
                    end = sp + 1;
                }
                break;
            }
            if ch.is_whitespace() {
                last_space = Some(end);
            }
            end = next_end;
        }
        let slice: String = chars[start..end].iter().collect();
        lines.push((start, end, slice));
        if end < chars.len() && chars[end] == '\n' {
            start = end + 1;
            if start == chars.len() {
                lines.push((start, start, String::new()));
            }
        } else {
            start = end;
        }
    }
    if lines.is_empty() {
        lines.push((0, 0, String::new()));
    }
    lines
}

/// Kotak input multi-baris (wrap otomatis, scroll vertikal mengikuti kursor, klik & drag-select)
/// untuk field teks panjang seperti Bio profil.
pub fn multiline_input_box(
    app: &BanksalApp,
    id: impl Into<gpui::ElementId>,
    field: ActiveInput,
    placeholder: &str,
    height_px: f32,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> gpui::Stateful<Div> {
    let focused = app.active_input == Some(field);
    let raw = app.input_value(field).to_string();
    let is_empty = raw.is_empty();
    let char_len = raw.chars().count();
    let cursor = if focused {
        app.input_cursor.min(char_len)
    } else {
        char_len
    };
    let sel_range = if focused {
        app.active_selection_range()
            .map(|(a, b)| (a.min(char_len), b.min(char_len)))
    } else {
        None
    };

    let fg_col = if is_empty { p.placeholder } else { p.ink };
    let caret_col = p.accent;
    let sel_bg = p.accent.opacity(0.28);
    let placeholder_owned = placeholder.to_string();
    let bounds_rc = app.bio_input_bounds.clone();
    let scroll_rc = app.bio_scroll_y.clone();
    let scroll_wheel_rc = app.bio_scroll_y.clone();

    let text_canvas = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, cx| {
            bounds_rc.set(bounds);
            let vw = f32::from(bounds.size.width).max(40.0);
            let vh = f32::from(bounds.size.height).max(18.0);
            let line_h_f = 18.0_f32;
            let line_h = px(line_h_f);
            let text_src = if is_empty {
                &placeholder_owned
            } else {
                &raw
            };
            let lines = wrap_multiline_lines(text_src, vw, fg_col, window);

            let caret_row = if is_empty {
                0usize
            } else {
                lines
                    .iter()
                    .enumerate()
                    .find(|(idx, (ls, le, _))| {
                        if *idx + 1 == lines.len() {
                            cursor >= *ls && cursor <= *le
                        } else {
                            cursor >= *ls && cursor < *le
                        }
                    })
                    .map(|(i, _)| i)
                    .unwrap_or(lines.len().saturating_sub(1))
            };

            let total_h = (lines.len() as f32) * line_h_f;
            let max_scroll = (total_h - vh).max(0.0);
            let mut scroll_y = scroll_rc.get().clamp(0.0, max_scroll);
            if focused {
                let top_c = (caret_row as f32) * line_h_f;
                let bot_c = top_c + line_h_f;
                if top_c < scroll_y {
                    scroll_y = top_c;
                } else if bot_c > scroll_y + vh {
                    scroll_y = (bot_c - vh).clamp(0.0, max_scroll);
                }
                scroll_rc.set(scroll_y);
            }

            let mut caret_drawn = false;
            for (row_idx, (lstart, lend, line_str)) in lines.iter().enumerate() {
                let y = bounds.top() + px((row_idx as f32) * line_h_f - scroll_y);
                if y + line_h < bounds.top() {
                    continue;
                }
                if y > bounds.bottom() {
                    break;
                }
                let run = TextRun {
                    len: line_str.len(),
                    font: font(font_sans()),
                    color: fg_col,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let shaped = window.text_system().shape_line(
                    SharedString::from(line_str.clone()),
                    px(13.0),
                    &[run],
                    None,
                );
                if !is_empty {
                    if let Some((lo, hi)) = sel_range {
                        let s_lo = lo.max(*lstart);
                        let s_hi = hi.min(*lend);
                        if s_lo < s_hi {
                            let x0 = shaped.x_for_index(char_to_byte(line_str, s_lo - lstart));
                            let x1 = shaped.x_for_index(char_to_byte(line_str, s_hi - lstart));
                            window.paint_quad(fill(
                                Bounds {
                                    origin: point(bounds.left() + x0, y),
                                    size: size((x1 - x0).max(px(2.0)), line_h),
                                },
                                sel_bg,
                            ));
                        }
                    }
                }
                let _ = shaped.paint(point(bounds.left(), y), line_h, TextAlign::Left, None, window, cx);
                if focused && !caret_drawn && row_idx == caret_row {
                    let cx_off = if is_empty || line_str.is_empty() {
                        px(0.0)
                    } else {
                        let local_c = cursor.saturating_sub(*lstart).min(line_str.chars().count());
                        shaped.x_for_index(char_to_byte(line_str, local_c))
                    };
                    window.paint_quad(fill(
                        Bounds {
                            origin: point(bounds.left() + cx_off, y),
                            size: size(px(1.5), line_h),
                        },
                        caret_col,
                    ));
                    caret_drawn = true;
                }
            }
        },
    )
    .size_full();

    let mut d = div()
        .id(id)
        .h(px(height_px))
        .px(px(12.0))
        .py(px(10.0))
        .rounded(px(12.0))
        .bg(p.lowest)
        .border_1()
        .border_color(if focused { p.accent_border } else { p.border_soft })
        .cursor_text()
        .overflow_hidden()
        .on_scroll(cx.listener(move |_, ev: &gpui::ScrollEvent, _, cx| {
            let dy = f32::from(ev.delta.pixel_delta(px(18.0)).y);
            scroll_wheel_rc.set((scroll_wheel_rc.get() - dy).max(0.0));
            cx.notify();
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                cx.stop_propagation();
                this.update_multiline_pointer(
                    field,
                    ev.position.x,
                    ev.position.y,
                    window,
                    ev.modifiers.shift,
                );
                this.input_dragging = true;
                cx.notify();
            }),
        );
    if neu {
        d = d.shadow(p.neu_recessed(px(4.5)));
    }
    d.child(div().size_full().overflow_hidden().child(text_canvas))
}

/// Anchored Dropdown (muncul tepat di bawah tombol pemicu, bukan click-to-cycle!)
pub fn dropdown_button(
    app: &BanksalApp,
    key: &'static str,
    label: String,
    options: Vec<(String, String)>,
    selected: &str,
    p: &Palette,
    neu: bool,
    on_pick: impl Fn(&mut BanksalApp, String) + Copy + 'static,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let open = app.active_dropdown == Some(key);
    let mut wrap = div().relative();

    let trigger = div()
        .id(SharedString::from(format!("dd-trig-{key}")))
        .h(px(32.0))
        .px(px(11.0))
        .rounded(px(10.0))
        .bg(if open && neu { p.lowest } else { p.base })
        .border_1()
        .border_color(if open { p.accent_border } else { p.border })
        .when(neu && !open, |el| el.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(4.5))))
        .when(neu && open, |el| el.shadow(p.neu_recessed(px(4.5))))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|s| s.bg(p.high))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _, _, cx| {
            let next = if this.active_dropdown == Some(key) {
                None
            } else {
                Some(key)
            };
            this.close_overlays();
            this.active_dropdown = next;
            cx.notify();
        }))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if open { p.accent } else { p.ink })
                .truncate()
                .child(label),
        )
        .child(icon(
            if open { "chevron_up" } else { "chevron_down" },
            px(14.0),
            p.soft,
        ));

    wrap = wrap.child(trigger);

    if open {
        let mut list = div()
            .id(SharedString::from(format!("dd-scroll-{key}")))
            .w_full()
            .max_h(px(252.0))
            .overflow_y_scroll()
            .p(px(5.0))
            .flex()
            .flex_col()
            .gap(px(2.0));
        for (idx, (val, lbl)) in options.into_iter().enumerate() {
            let is_sel = val.eq_ignore_ascii_case(selected);
            let val_c = val.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("dd-opt-{key}-{idx}")))
                    .flex_shrink_0()
                    .w_full()
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(9.0))
                    .bg(if is_sel { p.accent_soft } else { rgba(0x00000000).into() })
                    .border_1()
                    .border_color(if is_sel {
                        p.accent_border
                    } else {
                        rgba(0x00000000).into()
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.high))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_dropdown = None;
                        on_pick(this, val_c.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.0))
                            .font_weight(if is_sel {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_sel { p.accent } else { p.ink })
                            .truncate()
                            .child(lbl),
                    )
                    .when(is_sel, |el| el.child(icon("check", px(13.0), p.accent))),
            );
        }
        let menu = surface_card(p, neu)
            .absolute()
            .top(px(36.0))
            .right_0()
            .min_w(px(210.0))
            .rounded(px(14.0))
            .bg(p.low)
            .border_color(p.border)
            .shadow(p.neu_float())
            .overflow_hidden()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(list);
        wrap = wrap.child(deferred(menu).with_priority(100));
    }

    wrap
}

/// Borderless Inline Pill Dropdown (1:1 Detent Boxes di SettingsView: `Album v`, `64 ms v`, `Auto v`)
#[allow(clippy::too_many_arguments)]
pub fn dropdown_inline_pill(
    app: &BanksalApp,
    key: &'static str,
    label: String,
    options: Vec<(String, String)>,
    selected: &str,
    vault_tone: bool,
    p: &Palette,
    neu: bool,
    on_pick: impl Fn(&mut BanksalApp, String) + Copy + 'static,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let open = app.active_dropdown == Some(key);
    let fg = if vault_tone { p.vault } else { p.accent };
    let mut wrap = div().relative();

    let trigger = div()
        .id(SharedString::from(format!("ddp-trig-{key}")))
        .px(px(4.0))
        .py(px(2.0))
        .rounded(px(6.0))
        .flex()
        .items_center()
        .gap(px(4.0))
        .cursor_pointer()
        .hover(|s| s.bg(p.high))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _, _, cx| {
            let next = if this.active_dropdown == Some(key) {
                None
            } else {
                Some(key)
            };
            this.close_overlays();
            this.active_dropdown = next;
            cx.notify();
        }))
        .child(
            div()
                .font_family(font_mono())
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(label),
        )
        .child(icon(
            if open { "chevron_up" } else { "chevron_down" },
            px(13.0),
            fg,
        ));

    wrap = wrap.child(trigger);

    if open {
        let mut list = div()
            .id(SharedString::from(format!("ddp-scroll-{key}")))
            .w_full()
            .max_h(px(240.0))
            .overflow_y_scroll()
            .p(px(5.0))
            .flex()
            .flex_col()
            .gap(px(2.0));
        for (idx, (val, lbl)) in options.into_iter().enumerate() {
            let is_sel = val.eq_ignore_ascii_case(selected);
            let val_c = val.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("ddp-opt-{key}-{idx}")))
                    .flex_shrink_0()
                    .w_full()
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(9.0))
                    .bg(if is_sel {
                        if vault_tone { p.vault_soft } else { p.accent_soft }
                    } else {
                        rgba(0x00000000).into()
                    })
                    .border_1()
                    .border_color(if is_sel {
                        if vault_tone { p.vault_border } else { p.accent_border }
                    } else {
                        rgba(0x00000000).into()
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.high))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_dropdown = None;
                        on_pick(this, val_c.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.0))
                            .font_weight(if is_sel {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_sel { fg } else { p.ink })
                            .truncate()
                            .child(lbl),
                    )
                    .when(is_sel, |el| el.child(icon("check", px(13.0), fg))),
            );
        }
        let menu = surface_card(p, neu)
            .absolute()
            .top(px(28.0))
            .right_0()
            .min_w(px(200.0))
            .rounded(px(14.0))
            .bg(p.low)
            .border_color(p.border_solid)
            .shadow(p.neu_float())
            .overflow_hidden()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(list);
        wrap = wrap.child(deferred(menu).with_priority(100));
    }

    wrap
}

/// Full-width Dropdown Bar (1:1 DropdownSelect default di SettingsView 01 Audio)
pub fn dropdown_bar(
    app: &BanksalApp,
    key: &'static str,
    leading_icon: &'static str,
    label: String,
    options: Vec<(String, String)>,
    selected: &str,
    p: &Palette,
    neu: bool,
    on_pick: impl Fn(&mut BanksalApp, String) + Copy + 'static,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let open = app.active_dropdown == Some(key);
    let mut wrap = div().w_full().relative();

    let trigger = div()
        .id(SharedString::from(format!("ddb-trig-{key}")))
        .w_full()
        .h(px(40.0))
        .px(px(14.0))
        .rounded(px(12.0))
        .bg(if open && neu { p.lowest } else { p.base })
        .border_1()
        .border_color(if open { p.accent_border } else { p.border })
        .when(neu && !open, |el| el.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(5.0))))
        .when(neu && open, |el| el.shadow(p.neu_recessed(px(4.5))))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .cursor_pointer()
        .hover(|s| s.bg(p.high))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _, _, cx| {
            let next = if this.active_dropdown == Some(key) {
                None
            } else {
                Some(key)
            };
            this.close_overlays();
            this.active_dropdown = next;
            cx.notify();
        }))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(icon(leading_icon, px(15.0), p.soft))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if open { p.accent } else { p.ink })
                        .truncate()
                        .child(label),
                ),
        )
        .child(icon(
            if open { "chevron_up" } else { "chevron_down" },
            px(15.0),
            p.soft,
        ));

    wrap = wrap.child(trigger);

    if open {
        let mut list = div()
            .id(SharedString::from(format!("ddb-scroll-{key}")))
            .w_full()
            .max_h(px(252.0))
            .overflow_y_scroll()
            .p(px(5.0))
            .flex()
            .flex_col()
            .gap(px(2.0));
        for (idx, (val, lbl)) in options.into_iter().enumerate() {
            let is_sel = val.eq_ignore_ascii_case(selected);
            let val_c = val.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("ddb-opt-{key}-{idx}")))
                    .flex_shrink_0()
                    .w_full()
                    .px(px(11.0))
                    .py(px(7.0))
                    .rounded(px(9.0))
                    .bg(if is_sel {
                        p.accent_soft
                    } else {
                        rgba(0x00000000).into()
                    })
                    .border_1()
                    .border_color(if is_sel {
                        p.accent_border
                    } else {
                        rgba(0x00000000).into()
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.high))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.active_dropdown = None;
                        on_pick(this, val_c.clone());
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.0))
                            .font_weight(if is_sel {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_sel { p.accent } else { p.ink })
                            .truncate()
                            .child(lbl),
                    )
                    .when(is_sel, |el| el.child(icon("check", px(13.0), p.accent))),
            );
        }
        let menu = surface_card(p, neu)
            .absolute()
            .top(px(44.0))
            .left_0()
            .right_0()
            .rounded(px(14.0))
            .bg(p.low)
            .border_color(p.border)
            .shadow(p.neu_float())
            .overflow_hidden()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(list);
        wrap = wrap.child(deferred(menu).with_priority(100));
    }

    wrap
}

pub fn pagination_bar(
    id_prefix: &'static str,
    page: usize,
    total_pages: usize,
    total_items: usize,
    en: bool,
    p: &Palette,
    neu: bool,
    on_prev: impl Fn(&mut BanksalApp, &mut Context<BanksalApp>) + 'static,
    on_next: impl Fn(&mut BanksalApp, &mut Context<BanksalApp>) + 'static,
    cx: &mut Context<BanksalApp>,
) -> Div {
    if total_pages <= 1 {
        return div();
    }
    div()
        .w_full()
        .py(px(12.0))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(12.0))
                .text_color(p.soft)
                .child(format!(
                    "{} {} / {} · {} {}",
                    tr("page_label", en),
                    page + 1,
                    total_pages,
                    total_items,
                    tr("items_label", en)
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    neu_pill(
                        SharedString::from(format!("{id_prefix}-prev")),
                        tr("prev_page", en),
                        false,
                        p,
                        neu,
                    )
                    .when(page > 0, |el| {
                        el.on_click(cx.listener(move |this, _, _, cx| {
                            on_prev(this, cx);
                            cx.notify();
                        }))
                    })
                    .when(page == 0, |el| el.opacity(0.42)),
                )
                .child(
                    neu_pill(
                        SharedString::from(format!("{id_prefix}-next")),
                        tr("next_page", en),
                        false,
                        p,
                        neu,
                    )
                    .when(page + 1 < total_pages, |el| {
                        el.on_click(cx.listener(move |this, _, _, cx| {
                            on_next(this, cx);
                            cx.notify();
                        }))
                    })
                    .when(page + 1 >= total_pages, |el| el.opacity(0.42)),
                ),
        )
}

// ─── NativeTitleBar (1:1 NativeTitleBar.svelte: 38px, centered BrandLogo) ────────

pub fn render_title_bar(
    app: &BanksalApp,
    p: &Palette,
    _neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let quality = app
        .current_track()
        .map(|t| t.quality_label())
        .unwrap_or_else(|| "Lossless".into());
    let right_text = if app.route != Route::Login {
        format!("{quality} · {}", app.snap.short_output_label())
    } else {
        tr("not_connected", en).into()
    };

    div()
        .w_full()
        .h(px(38.0))
        .px(px(16.0))
        .bg(p.surface)
        .border_b_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_between()
        .flex_shrink_0()
        // Kiri: 3 tombol macOS + area seret
        .child(
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(
                            div()
                                .id("win-close")
                                .size(px(11.0))
                                .rounded(px(999.0))
                                .bg(rgba(0xf87171ff))
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.8))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.persist_playback_session();
                                    if this.settings.background_playback {
                                        // Tetap putar audio di latar belakang (tray); cukup tutup jendela saja
                                        window.remove_window();
                                    } else {
                                        this.should_quit = true;
                                        this.audio.stop_and_release_sync();
                                        window.remove_window();
                                        cx.quit();
                                    }
                                })),
                        )
                        .child(
                            div()
                                .id("win-min")
                                .size(px(11.0))
                                .rounded(px(999.0))
                                .bg(rgba(0xf5b942ff))
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.8))
                                .on_click(|_, window, _| {
                                    window.minimize_window();
                                }),
                        )
                        .child(
                            div()
                                .id("win-max")
                                .size(px(11.0))
                                .rounded(px(999.0))
                                .bg(rgba(0x4ade80ff))
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.8))
                                .on_click(|_, window, _| {
                                    window.zoom_window();
                                }),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .window_control_area(WindowControlArea::Drag),
                ),
        )
        // Tengah: Logo BANKSAL + judul (1:1 NativeTitleBar.svelte)
        .child(
            div()
                .h_full()
                .px(px(12.0))
                .flex()
                .items_center()
                .gap(px(7.0))
                .window_control_area(WindowControlArea::Drag)
                .child(icon("brand_logo", px(18.0), p.accent))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child("BANKSAL"),
                ),
        )
        // Kanan: Status kualitas · Output (klik buka Pipeline) + Refresh 24px
        .child(
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_center()
                .justify_end()
                .gap(px(10.0))
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .window_control_area(WindowControlArea::Drag),
                )
                .child(
                    div()
                        .id("titlebar-pipeline-btn")
                        .max_w(px(260.0))
                        .truncate()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.soft)
                        .cursor_pointer()
                        .hover(|s| s.text_color(p.accent))
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.route != Route::Login {
                                this.pipeline_modal_open = true;
                                cx.notify();
                            }
                        }))
                        .child(right_text),
                )
                .when(app.route != Route::Login, |el| {
                    el.child(
                        div()
                            .id("titlebar-guide")
                            .size(px(24.0))
                            .rounded(px(7.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(p.high))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_current_page_guide(cx);
                            }))
                            .child(icon("help", px(14.0), p.soft)),
                    )
                    .child(
                        div()
                            .id("titlebar-announcements")
                            .relative()
                            .size(px(24.0))
                            .rounded(px(7.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(p.high))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_announcements(cx);
                            }))
                            .child(icon("bell", px(14.0), if app.announcement_unread > 0 { p.accent } else { p.soft }))
                            .when(app.announcement_unread > 0, |bell| {
                                bell.child(
                                    div()
                                        .absolute()
                                        .top(px(2.0))
                                        .right(px(2.0))
                                        .size(px(7.0))
                                        .rounded(px(999.0))
                                        .bg(p.error),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id("titlebar-refresh")
                            .size(px(24.0))
                            .rounded(px(7.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(p.high))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.refresh_current_account();
                                cx.notify();
                            }))
                            .child(icon("refresh", px(14.0), p.soft)),
                    )
                }),
        )
}

// ─── SpatialRail (1:1 SpatialRail.svelte: 72px ↔ 228px, Ring Kuota & Download) ───

pub fn render_sidebar(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let expanded = app.sidebar_expanded;
    let en = app.is_english();
    let active_downloads = app
        .download_jobs
        .iter()
        .filter(|j| matches!(j.status, DownloadStatus::Queued | DownloadStatus::Downloading))
        .count();
    let dl_failed = app
        .download_jobs
        .iter()
        .filter(|j| j.status == DownloadStatus::Failed)
        .count();
    let dl_ratio: f32 = if app.download_jobs.is_empty() {
        0.0
    } else {
        let sum: f32 = app
            .download_jobs
            .iter()
            .map(|j| {
                if j.status == DownloadStatus::Done {
                    1.0
                } else if j.status == DownloadStatus::Queued {
                    0.0
                } else {
                    (j.progress_pct as f32) / 100.0
                }
            })
            .sum();
        (sum / app.download_jobs.len() as f32).clamp(0.0, 1.0)
    };
    let dl_pct = (dl_ratio * 100.0).round() as u32;

    let nav_items: Vec<(Route, &'static str)> = vec![
        (Route::Home, "home"),
        (Route::Browse, "library_music"),
        (Route::Collections, "favorite"),
        (Route::Vault, "cloud"),
        (Route::Offline, "offline_pin"),
        (Route::Settings, "tune"),
    ];

    let is_unlimited = app.is_owner() || app.vault_quota.quota_unlimited;
    let quota_ratio = if !is_unlimited && app.vault_quota.quota_bytes > 0 {
        (app.vault_quota.used_bytes as f32 / app.vault_quota.quota_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let quota_pct = (quota_ratio * 100.0).round() as u32;

    let display_name = app
        .profile
        .as_ref()
        .map(|u| {
            if !u.display.trim().is_empty() {
                u.display.clone()
            } else {
                u.username.clone()
            }
        })
        .unwrap_or_else(|| "BANKSAL".into());
    let handle = app
        .profile
        .as_ref()
        .map(|u| u.username.clone())
        .unwrap_or_else(|| "owner".into());
    let initials: String = handle.chars().take(2).collect::<String>().to_uppercase();

    let mut rail = div()
        .w(px(if expanded { 228.0 } else { 72.0 }))
        .h_full()
        .bg(p.surface)
        .border_r_1()
        .border_color(p.border)
        .px(px(if expanded { 12.0 } else { 8.0 }))
        .py(px(12.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .flex_shrink_0();

    // ─── TOP: BrandLogo (42px) + Expand/Collapse + Nav ───
    let mut top = div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.0));

    let brand_mark = div()
        .size(px(42.0))
        .rounded(px(11.0))
        .bg(p.base)
        .border_1()
        .border_color(p.border)
        .when(neu, |el| el.shadow(p.neu_raised(px(4.5))))
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(icon("brand_logo", px(26.0), p.accent));

    if expanded {
        top = top.child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .id("rail-brand-home")
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(Route::Home);
                            cx.notify();
                        }))
                        .child(brand_mark)
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .child("BANKSAL"),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(p.soft)
                                        .child("Private Music Library"),
                                ),
                        ),
                )
                .child(
                    icon_btn("rail-collapse", "chevron_left", 30.0, false, p, neu).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.sidebar_expanded = false;
                            cx.notify();
                        }),
                    ),
                ),
        );
    } else {
        top = top
            .child(
                div()
                    .id("rail-brand-home")
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.navigate(Route::Home);
                        cx.notify();
                    }))
                    .child(brand_mark),
            )
            .child(
                div()
                    .id("rail-expand-pill")
                    .w(px(36.0))
                    .h(px(22.0))
                    .rounded(px(8.0))
                    .bg(p.base)
                    .border_1()
                    .border_color(p.border)
                    .when(neu, |el| el.shadow(p.neu_raised(px(3.5))))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.border_color(p.accent_border))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sidebar_expanded = true;
                        cx.notify();
                    }))
                    .child(icon("chevron_right", px(14.0), p.soft)),
            );
    }

    // Nav items: 44x44 rounded(14) tactile box + caption (collapsed) / full row (expanded)
    let mut nav = div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(5.0));

    for (route, ic_name) in nav_items {
        let is_active =
            app.route == route || (route == Route::Browse && app.route == Route::AlbumDetail);

        let mut rail_box = div()
            .size(px(if expanded { 34.0 } else { 44.0 }))
            .rounded(px(if expanded { 10.0 } else { 14.0 }))
            .bg(if is_active {
                if neu { p.lowest } else { p.high }
            } else {
                p.base
            })
            .border_1()
            .border_color(if is_active { p.accent_border } else { p.border })
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .child(icon(
                ic_name,
                px(19.0),
                if is_active { p.accent } else { p.soft },
            ));
        if neu {
            rail_box = rail_box.shadow(if is_active {
                p.neu_recessed(px(4.0))
            } else {
                p.neu_raised(px(4.5))
            });
        }

        if expanded {
            let row = div()
                .id(SharedString::from(format!("nav-{route:?}")))
                .w_full()
                .p(px(6.0))
                .pr(px(10.0))
                .rounded(px(14.0))
                .border_1()
                .border_color(if is_active {
                    p.accent_border
                } else {
                    rgba(0x00000000).into()
                })
                .bg(if is_active {
                    p.low
                } else {
                    rgba(0x00000000).into()
                })
                .when(is_active && neu, |el| el.shadow(p.neu_recessed(px(4.0))))
                .hover(|s| s.bg(p.low))
                .flex()
                .items_center()
                .gap(px(11.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.route == route {
                        this.refresh_current_view();
                    } else {
                        this.navigate(route);
                    }
                    cx.notify();
                }))
                .child(rail_box)
                .child(
                    div()
                        .flex_1()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if is_active { p.accent } else { p.soft })
                        .child(route.label(en)),
                );
            nav = nav.child(row);
        } else {
            nav = nav.child(
                div()
                    .id(SharedString::from(format!("nav-{route:?}")))
                    .w(px(56.0))
                    .py(px(2.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.route == route {
                            this.refresh_current_view();
                        } else {
                            this.navigate(route);
                        }
                        cx.notify();
                    }))
                    .child(rail_box)
                    .child(
                        div()
                            .max_w(px(56.0))
                            .truncate()
                            .text_size(px(10.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if is_active { p.ink } else { p.soft })
                            .child(route.label(en)),
                    ),
            );
        }
    }
    top = top.child(nav);

    // ─── BOTTOM: Download Ring/Card, Vault Quota Ring/Card, Theme, Profile ───
    let mut bottom = div()
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(10.0));

    if expanded {
        // Download Queue Card (jika ada)
        if !app.download_jobs.is_empty() {
            let has_err = dl_failed > 0 && active_downloads == 0;
            bottom = bottom.child(
                div()
                    .id("sidebar-downloads-btn")
                    .w_full()
                    .p(px(10.0))
                    .rounded(px(14.0))
                    .bg(if app.download_popover_open && neu {
                        p.lowest
                    } else {
                        p.base
                    })
                    .border_1()
                    .border_color(if has_err {
                        p.error.opacity(0.6)
                    } else {
                        p.accent_border
                    })
                    .when(neu && !app.download_popover_open, |el| {
                        el.shadow(p.neu_raised(px(4.0)))
                    })
                    .when(neu && app.download_popover_open, |el| {
                        el.shadow(p.neu_recessed(px(4.0)))
                    })
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = !this.download_popover_open;
                        this.close_overlays();
                        this.download_popover_open = next;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .child(
                                div()
                                    .text_color(p.ink)
                                    .child(format!("Unduhan ({})", app.download_jobs.len())),
                            )
                            .child(
                                div()
                                    .text_color(if has_err { p.error } else { p.accent })
                                    .child(format!("{dl_pct}%")),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(5.0))
                            .rounded(px(999.0))
                            .bg(p.lowest)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(dl_ratio))
                                    .bg(if has_err { p.error } else { p.accent }),
                            ),
                    ),
            );
        }

        // Vault Quota Card (recessed)
        bottom = bottom.child(
            recessed_box(p, neu)
                .id("sidebar-vault-card")
                .w_full()
                .p(px(10.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(Route::Vault);
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .child(div().text_color(p.soft).child("Vault"))
                        .child(div().text_color(p.vault).child(if is_unlimited {
                            if en { "Unlimited" } else { "Tanpa batas" }.to_string()
                        } else {
                            format!("{quota_pct}%")
                        })),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(5.0))
                        .rounded(px(999.0))
                        .bg(p.high)
                        .overflow_hidden()
                        .child(div().h_full().w(gpui::relative(quota_ratio)).bg(p.vault)),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(p.soft)
                        .child(if is_unlimited {
                            format!(
                                "{} / {}",
                                format_bytes(app.vault_quota.used_bytes),
                                if en { "Unlimited" } else { "Tanpa batas" }
                            )
                        } else {
                            format!(
                                "{} / {}",
                                format_bytes(app.vault_quota.used_bytes),
                                format_bytes(app.vault_quota.quota_bytes)
                            )
                        }),
                ),
        );

        // Theme Footer Row (klik kanan skema warna)
        bottom = bottom.child(
            div()
                .id("sidebar-theme-btn")
                .w_full()
                .h(px(38.0))
                .px(px(10.0))
                .rounded(px(12.0))
                .bg(p.base)
                .border_1()
                .border_color(if app.scheme_popover_open {
                    p.accent_border
                } else {
                    p.border
                })
                .when(neu, |el| el.shadow(p.neu_raised(px(4.0))))
                .flex()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .hover(|s| s.bg(p.high))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.toggle_theme();
                    cx.notify();
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _ev: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        let next = !(this.scheme_popover_open && !this.scheme_popover_from_player);
                        this.close_overlays();
                        this.scheme_popover_open = next;
                        this.scheme_popover_from_player = false;
                        cx.notify();
                    }),
                )
                .child(icon(
                    if app.is_dark() { "sun" } else { "moon" },
                    px(16.0),
                    p.soft,
                ))
                .child(
                    div()
                        .flex_1()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(if app.is_dark() {
                            "Hi-Fi Dark"
                        } else {
                            "Retro Sage"
                        }),
                )
                .child(div().size(px(9.0)).rounded(px(999.0)).bg(p.accent)),
        );

        // Profile Row (expanded)
        let prof_active = app.account_popover_open || app.route == Route::Profile;
        bottom = bottom.child(
            div()
                .id("sidebar-profile-btn")
                .w_full()
                .p(px(7.0))
                .rounded(px(14.0))
                .bg(if prof_active && neu { p.lowest } else { p.base })
                .border_1()
                .border_color(if prof_active {
                    p.accent_border
                } else {
                    p.border
                })
                .when(neu && !prof_active, |el| el.shadow(p.neu_raised(px(4.5))))
                .when(neu && prof_active, |el| el.shadow(p.neu_recessed(px(4.0))))
                .flex()
                .items_center()
                .gap(px(9.0))
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _, _, cx| {
                    let next = !this.account_popover_open;
                    this.close_overlays();
                    this.account_popover_open = next;
                    cx.notify();
                }))
                .child(avatar_square(
                    app.avatar_path.clone(),
                    &initials,
                    34.0,
                    11.0,
                    p.accent_border,
                    p,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .truncate()
                                .child(display_name),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(p.soft)
                                .truncate()
                                .child(format!("@{handle}")),
                        ),
                )
                .child(icon(
                    if app.account_popover_open {
                        "chevron_down"
                    } else {
                        "chevron_right"
                    },
                    px(15.0),
                    p.soft,
                )),
        );
    } else {
        // Collapsed Bottom: Circular Download Ring + Circular Vault Quota Ring + Theme + Avatar
        if !app.download_jobs.is_empty() {
            let ring_col = if dl_failed > 0 && active_downloads == 0 {
                p.error
            } else {
                p.accent
            };
            let label = if active_downloads > 0 {
                format!("{dl_pct}%")
            } else if dl_failed > 0 {
                "!".into()
            } else {
                "✓".into()
            };
            bottom = bottom.child(
                div()
                    .id("sidebar-downloads-btn")
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        let next = !this.download_popover_open;
                        this.close_overlays();
                        this.download_popover_open = next;
                        cx.notify();
                    }))
                    .child(circular_ring(dl_ratio, label, ring_col, p)),
            );
        }

        // Circular Vault Quota Ring (42px, persis SpatialRail.svelte!)
        bottom = bottom.child(
            div()
                .id("sidebar-vault-ring")
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(Route::Vault);
                    cx.notify();
                }))
                .child(circular_ring(
                    quota_ratio,
                    format!("{quota_pct}%"),
                    p.vault,
                    p,
                )),
        );

        // Theme circular button (38px, right-click opens Color Scheme popover)
        bottom = bottom.child(
            icon_btn(
                "sidebar-theme-btn",
                if app.is_dark() { "sun" } else { "moon" },
                38.0,
                app.scheme_popover_open && !app.scheme_popover_from_player,
                p,
                neu,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.toggle_theme();
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _ev: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    let next = !(this.scheme_popover_open && !this.scheme_popover_from_player);
                    this.close_overlays();
                    this.scheme_popover_open = next;
                    this.scheme_popover_from_player = false;
                    cx.notify();
                }),
            ),
        );

        // Avatar button (40x40 rounded(13px) — persis SpatialRail.svelte!)
        let prof_active = app.account_popover_open || app.route == Route::Profile;
        bottom = bottom.child(
            div()
                .id("sidebar-profile-btn")
                .size(px(40.0))
                .rounded(px(13.0))
                .border_1()
                .border_color(if prof_active {
                    p.accent_border
                } else {
                    p.border
                })
                .when(neu, |el| el.shadow(p.neu_raised(px(4.0))))
                .overflow_hidden()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _, _, cx| {
                    let next = !this.account_popover_open;
                    this.close_overlays();
                    this.account_popover_open = next;
                    cx.notify();
                }))
                .child(avatar_square(
                    app.avatar_path.clone(),
                    &initials,
                    38.0,
                    12.0,
                    rgba(0x00000000).into(),
                    p,
                )),
        );
    }

    rail = rail.child(top).child(bottom);
    rail
}

pub fn avatar_square(
    path: Option<PathBuf>,
    initials: &str,
    size: f32,
    radius: f32,
    border_col: Hsla,
    p: &Palette,
) -> Div {
    let base = div()
        .size(px(size))
        .rounded(px(radius))
        .overflow_hidden()
        .bg(p.accent_soft)
        .border_1()
        .border_color(border_col)
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0();
    if let Some(ap) = path {
        base.child(
            img(ap)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .rounded(px((radius - 1.0).max(0.0))),
        )
    } else {
        base.child(
            div()
                .font_family(font_mono())
                .text_size(px((size * 0.30).clamp(10.0, 14.0)))
                .font_weight(FontWeight::BOLD)
                .text_color(p.accent)
                .child(initials.to_string()),
        )
    }
}

fn circular_ring(ratio: f32, label: String, color: Hsla, p: &Palette) -> Div {
    let track_col = p.border_solid;
    let r_clamped = ratio.clamp(0.0, 1.0);
    let ring = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let cx_pt = bounds.origin.x + bounds.size.width * 0.5;
            let cy_pt = bounds.origin.y + bounds.size.height * 0.5;
            let r = px(17.0);
            paint_ring_arc(window, cx_pt, cy_pt, r, 0.0, std::f32::consts::TAU, px(3.0), track_col);
            if r_clamped > 0.005 {
                paint_ring_arc(
                    window,
                    cx_pt,
                    cy_pt,
                    r,
                    -PI * 0.5,
                    -PI * 0.5 + r_clamped * std::f32::consts::TAU,
                    px(3.0),
                    color,
                );
            }
        },
    )
    .size(px(42.0));

    div()
        .relative()
        .size(px(42.0))
        .flex()
        .items_center()
        .justify_center()
        .child(ring)
        .child(
            div()
                .absolute()
                .text_size(px(9.0))
                .font_weight(FontWeight::BOLD)
                .text_color(color)
                .child(label),
        )
}

fn paint_ring_arc(
    window: &mut gpui::Window,
    cx: gpui::Pixels,
    cy: gpui::Pixels,
    r: gpui::Pixels,
    start: f32,
    end: f32,
    width: gpui::Pixels,
    color: Hsla,
) {
    let mut pb = PathBuilder::stroke(width);
    let segs = 32;
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let a = start + (end - start) * t;
        let pt = point(cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            pb.move_to(pt);
        } else {
            pb.line_to(pt);
        }
    }
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

// ─── CapsuleBar Floating Mini Player (1:1 CapsuleBar.svelte) ─────────────────────

pub fn render_capsule_bar(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let cur = app.current_track().cloned();
    let Some(track) = cur else {
        return div();
    };
    let cover = app.request_cover(&track.cover_hash);
    let dur = app.effective_duration_ms();
    let pos = app.smooth_pos_ms.max(0.0) as u64;
    let playing = app.is_playing();
    let buffering = app.is_buffering();
    let subtitle = if track.album.is_empty() {
        track.artist.clone()
    } else {
        format!("{} · {}", track.artist, track.album)
    };

    let mut bar = div()
        .w_full()
        .max_w(px(860.0))
        .h(px(68.0))
        .pl(px(12.0))
        .pr(px(14.0))
        .rounded(px(22.0))
        .bg(if neu { p.surface } else { p.glass_strong })
        .border_1()
        .border_color(if neu { p.border } else { p.border_solid })
        .flex()
        .items_center()
        .gap(px(14.0))
        // Blokir hit-test & klik agar track/konten di bawah mini player tidak ikut terklik!
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_scroll(|_, _, cx| cx.stop_propagation());

    if neu {
        bar = bar.shadow(p.neu_float());
    } else {
        bar = bar.shadow(p.flat_card());
    }

    bar.child(
        // Kiri: Art 44px + Title + Artist · Album (klik buka Main Player)
        div()
            .id("capsule-open-player")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(12.0))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.navigate(Route::Player);
                cx.notify();
            }))
            .child(cover_box(cover, 44.0, 11.0, p))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .truncate()
                            .child(track.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.soft)
                            .truncate()
                            .child(subtitle),
                    ),
            ),
    )
    .child(
        // Tengah: Prev (34) + Play (42 primary) + Next (34)
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                icon_btn("capsule-prev", "skip_previous", 34.0, false, p, neu).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.step_track(-1);
                        cx.notify();
                    }),
                ),
            )
            .child(
                div()
                    .id("capsule-play")
                    .size(px(42.0))
                    .rounded(px(999.0))
                    .bg(p.accent)
                    .when(neu, |el| el.shadow(p.neu_primary()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(p.primary))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.toggle_play();
                        cx.notify();
                    }))
                    .child(if buffering {
                        loading_spinner(20.0, 2.4, p.on_primary).into_any_element()
                    } else {
                        icon(
                            if playing { "pause" } else { "play" },
                            px(20.0),
                            p.on_primary,
                        )
                        .into_any_element()
                    }),
            )
            .child(
                icon_btn("capsule-next", "skip_next", 34.0, false, p, neu).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.step_track(1);
                        cx.notify();
                    },
                )),
            ),
    )
    .child(
        // Kanan: Time + Queue toggle (34px)
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(11.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.soft)
                    .child(format!("{} / {}", format_ms(pos), format_ms(dur))),
            )
            .child(
                icon_btn(
                    "capsule-queue-toggle",
                    "queue_music",
                    34.0,
                    app.queue_drawer_open,
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.queue_drawer_open = !this.queue_drawer_open;
                    cx.notify();
                })),
            ),
    )
}

// ─── QueueDrawer (320px right panel, tersedia di semua rute) ─────────────────────

pub fn render_queue_drawer(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let cur_idx = app.queue_index;
    let total = app.queue.len();
    let playing = app.is_playing();
    let tick = app.tick_counter;
    let queue_snapshot = app.queue.clone();

    let mut list = div()
        .id("queue-drawer-scroll")
        .flex_1()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(5.0));

    let start_idx = cur_idx.unwrap_or(0).saturating_sub(2);
    let end_idx = (start_idx + 40).min(total);

    if start_idx > 0 {
        list = list.child(
            div()
                .px(px(8.0))
                .py(px(4.0))
                .text_size(px(11.0))
                .text_color(p.placeholder)
                .child(format!("↑ {start_idx} {}", tr("prev_tracks", en))),
        );
    }

    for idx in start_idx..end_idx {
        let trk = &queue_snapshot[idx];
        let is_cur = cur_idx == Some(idx);
        let cover = app.request_cover(&trk.cover_hash);
        let row = div()
            .id(SharedString::from(format!("qrow-{idx}")))
            .w_full()
            .p(px(7.0))
            .rounded(px(12.0))
            .bg(if is_cur {
                if neu { p.lowest } else { p.accent_soft }
            } else {
                rgba(0x00000000).into()
            })
            .border_1()
            .border_color(if is_cur {
                p.accent_border
            } else {
                rgba(0x00000000).into()
            })
            .when(is_cur && neu, |el| el.shadow(p.neu_recessed(px(3.5))))
            .hover(|s| s.bg(p.high))
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .id(SharedString::from(format!("qplay-{idx}")))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.queue_index = Some(idx);
                        this.play_current_track(0);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(20.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(if is_cur {
                                equalizer_bars(playing, tick, p.accent).into_any_element()
                            } else {
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.placeholder)
                                    .child(format!("{}.", idx + 1))
                                    .into_any_element()
                            }),
                    )
                    .child(cover_box(cover, 34.0, 8.0, p))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(if is_cur {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if is_cur { p.accent } else { p.ink })
                                    .truncate()
                                    .child(trk.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.soft)
                                    .truncate()
                                    .child(trk.artist.clone()),
                            ),
                    ),
            )
            .when(!is_cur, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.0))
                        .when(idx > 0, |e| {
                            e.child(
                                div()
                                    .id(SharedString::from(format!("qup-{idx}")))
                                    .size(px(22.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.highest))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.queue_move(idx, idx - 1);
                                        cx.notify();
                                    }))
                                    .child(icon("chevron_up", px(14.0), p.soft)),
                            )
                        })
                        .when(idx + 1 < total, |e| {
                            e.child(
                                div()
                                    .id(SharedString::from(format!("qdn-{idx}")))
                                    .size(px(22.0))
                                    .rounded(px(6.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.highest))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.queue_move(idx, idx + 1);
                                        cx.notify();
                                    }))
                                    .child(icon("chevron_down", px(14.0), p.soft)),
                            )
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("qdel-{idx}")))
                                .size(px(22.0))
                                .rounded(px(6.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(p.error_bg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.queue_remove(idx);
                                    cx.notify();
                                }))
                                .child(icon("close", px(13.0), p.soft)),
                        ),
                )
            });
        list = list.child(row);
    }

    if end_idx < total {
        list = list.child(
            div()
                .px(px(8.0))
                .py(px(6.0))
                .text_size(px(11.0))
                .text_color(p.placeholder)
                .child(format!("↓ +{} {}", total - end_idx, tr("next_tracks", en))),
        );
    }

    div()
        .w(px(320.0))
        .h_full()
        .bg(p.surface)
        .border_l_1()
        .border_color(p.border)
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(tr("queue", en)),
                        )
                        .child(badge_pill(format!("{total}"), "default", p)),
                )
                .child(
                    icon_btn("q-close", "close", 30.0, false, p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.queue_drawer_open = false;
                            cx.notify();
                        },
                    )),
                ),
        )
        .child(hairline(p))
        .child(list)
        .child(hairline(p))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div().flex_1().child(text_input_box(
                                app,
                                "q-save-pl-input",
                                ActiveInput::QueuePlaylistName,
                                tr("save_queue_ph", en),
                                false,
                                p,
                                neu,
                                cx,
                            )),
                        )
                        .child(
                            secondary_btn("q-save-pl-btn", tr("save", en), false, p, neu).on_click(
                                cx.listener(|this, _, _, cx| {
                                    let name = std::mem::take(&mut this.queue_playlist_name);
                                    let ids: Vec<String> =
                                        this.queue.iter().map(|t| t.id.clone()).collect();
                                    this.create_playlist(name, ids);
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            icon_btn("q-clear-up", "trash", 36.0, false, p, neu).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.queue_clear_upcoming();
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.soft)
                        .truncate()
                        .child(format!("Output · {}", app.snap.short_output_label())),
                ),
        )
}

// ─── Reusable TrackRow (recessed active + EqualizerBars) ─────────────────────────

pub fn render_track_row(
    app: &mut BanksalApp,
    id: SharedString,
    index: usize,
    track: &PlayerTrack,
    play_list: Vec<PlayerTrack>,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> gpui::Stateful<Div> {
    let is_cur = app
        .current_track()
        .map(|c| c.id == track.id)
        .unwrap_or(false);
    let playing = app.is_playing();
    let tick = app.tick_counter;
    let is_fav = app.favorite_ids.contains(&track.id);
    let is_cached = app.cached_ids.contains(&track.id);
    let dl_denial = app.download_denial(track);
    let can_dl = dl_denial == crate::state::DownloadDenial::Allowed;
    let is_tier_locked = dl_denial == crate::state::DownloadDenial::TierUpgradeRequired;
    let cover = app.request_cover(&track.cover_hash);

    let trk_fav = track.clone();
    let trk_dl = track.clone();
    let trk_menu = track.clone();
    let trk_menu_id = track.id.clone();
    let menu_open_for_row = app
        .track_menu_track
        .as_ref()
        .map(|t| t.id == trk_menu_id)
        .unwrap_or(false);

    let mut row = div()
        .id(SharedString::from(format!("{id}-row")))
        .flex_shrink_0()
        .w_full()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(if is_cur {
            p.accent_border
        } else {
            rgba(0x00000000).into()
        })
        .bg(if is_cur {
            if neu { p.lowest } else { p.accent_soft }
        } else {
            rgba(0x00000000).into()
        })
        .hover(|s| s.bg(p.high).border_color(p.border_solid))
        .flex()
        .items_center()
        .gap(px(10.0));

    if is_cur && neu {
        row = row.shadow(p.neu_recessed(px(4.5)));
    }

    row.child(
        div()
            .id(id.clone())
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(10.0))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.play_queue(play_list.clone(), index);
                cx.notify();
            }))
            .child(
                div()
                    .w(px(24.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(if is_cur {
                        equalizer_bars(playing, tick, p.accent).into_any_element()
                    } else {
                        div()
                            .text_size(px(11.5))
                            .text_color(p.placeholder)
                            .child(format!("{}", index + 1))
                            .into_any_element()
                    }),
            )
            .child(cover_box(cover, 38.0, 9.0, p))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(if is_cur {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_cur { p.accent } else { p.ink })
                            .truncate()
                            .child(track.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.soft)
                            .truncate()
                            .child(format!("{} · {}", track.artist, track.album)),
                    ),
            ),
    )
    .child(quality_badge(track, false, p))
    .child(
        div()
            .w(px(42.0))
            .text_size(px(11.5))
            .text_color(p.soft)
            .child(format_ms(track.duration_ms.max(0) as u64)),
    )
    .child(
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(
                div()
                    .id(SharedString::from(format!("{id}-fav")))
                    .size(px(28.0))
                    .rounded(px(999.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(p.highest))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_favorite(trk_fav.clone());
                        cx.notify();
                    }))
                    .child(icon(
                        if is_fav { "favorite" } else { "favorite_border" },
                        px(15.0),
                        if is_fav { p.accent } else { p.soft },
                    )),
            )
            .when(track.scope != "local", |el| {
                el.child(
                    div()
                        .id(SharedString::from(format!("{id}-dl")))
                        .size(px(28.0))
                        .rounded(px(999.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .when(can_dl || is_cached, |b| b.hover(|s| s.bg(p.highest)))
                        .when(!can_dl && !is_cached, |b| {
                            b.opacity(if is_tier_locked { 0.72 } else { 0.42 })
                                .hover(|s| s.bg(p.highest).opacity(1.0))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !is_cached {
                                this.enqueue_download(trk_dl.clone());
                                cx.notify();
                            }
                        }))
                        .child(icon(
                            if is_cached {
                                "offline_pin"
                            } else if can_dl {
                                "download"
                            } else if is_tier_locked {
                                "crown"
                            } else {
                                "lock"
                            },
                            px(15.0),
                            if is_cached {
                                p.vault
                            } else if is_tier_locked {
                                p.accent
                            } else {
                                p.soft
                            },
                        )),
                )
            })
            .child(
                div()
                    .id(SharedString::from(format!("{id}-more")))
                    .size(px(28.0))
                    .rounded(px(999.0))
                    .bg(if menu_open_for_row {
                        p.accent_soft
                    } else {
                        rgba(0x00000000).into()
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|s| s.bg(p.highest))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            let same = this
                                .track_menu_track
                                .as_ref()
                                .map(|t| t.id == trk_menu.id)
                                .unwrap_or(false);
                            this.close_overlays();
                            if !same {
                                this.track_menu_track = Some(trk_menu.clone());
                                this.track_menu_pos =
                                    Some((f32::from(ev.position.x), f32::from(ev.position.y)));
                                this.track_menu_playlist_open = false;
                            }
                            cx.notify();
                        }),
                    )
                    .child(icon(
                        "more_vert",
                        px(16.0),
                        if menu_open_for_row { p.accent } else { p.soft },
                    )),
            ),
    )
}

// ─── Overlays, Popovers & Modals ─────────────────────────────────────────────────

pub fn render_overlays(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Vec<AnyElement> {
    let en = app.is_english();
    let mut out: Vec<AnyElement> = Vec::new();
    let sidebar_w = if app.sidebar_expanded { 236.0 } else { 80.0 };

    // 1. Account Switcher Popover (1:1 SpatialRail.svelte Gambar 1)
    if app.account_popover_open {
        let mut pop = surface_card(p, neu)
            .absolute()
            .left(px(sidebar_w))
            .bottom(px(16.0))
            .w(px(272.0))
            .p(px(14.0))
            .rounded(px(18.0))
            .border_color(p.border_solid)
            .shadow(p.neu_float())
            .flex()
            .flex_col()
            .gap(px(10.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(if en { "Accounts" } else { "Kelola Akun" }),
                    )
                    .child(
                        div()
                            .id("pop-acct-close")
                            .size(px(24.0))
                            .rounded(px(999.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(p.high))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.account_popover_open = false;
                                cx.notify();
                            }))
                            .child(icon("close", px(13.0), p.soft)),
                    ),
            );

        let mut acct_list = div()
            .id("pop-acct-scroll")
            .w_full()
            .max_h(px(228.0))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(6.0));

        for acct in &app.accounts {
            let is_cur = acct.id == app.account_id;
            let acct_id = acct.id.clone();
            let av = app.account_avatar_paths.get(&acct.id).cloned();
            let init: String = acct.username.chars().take(2).collect::<String>().to_uppercase();
            acct_list = acct_list.child(
                div()
                    .id(SharedString::from(format!("pop-acct-{}", acct.id)))
                    .flex_shrink_0()
                    .w_full()
                    .px(px(10.0))
                    .py(px(8.0))
                    .rounded(px(12.0))
                    .bg(if is_cur { p.lowest } else { p.low })
                    .border_1()
                    .border_color(if is_cur {
                        p.accent_border
                    } else {
                        p.border_soft
                    })
                    .cursor_pointer()
                    .hover(|s| s.border_color(p.accent_border))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !is_cur {
                            this.switch_account(&acct_id, cx);
                        } else {
                            this.account_popover_open = false;
                            this.navigate(Route::Profile);
                        }
                        cx.notify();
                    }))
                    .child(avatar_square(
                        av,
                        &init,
                        34.0,
                        10.0,
                        if is_cur {
                            p.accent_border
                        } else {
                            p.border
                        },
                        p,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.ink)
                                    .truncate()
                                    .child(acct.username.clone()),
                            )
                            .child(tier_badge_sm(&acct.tier, p)),
                    )
                    .when(is_cur, |el| {
                        el.child(
                            div()
                                .size(px(8.0))
                                .rounded(px(999.0))
                                .bg(p.vault)
                                .shadow(vec![BoxShadow {
                                    color: p.vault.opacity(0.65),
                                    offset: point(px(0.0), px(0.0)),
                                    blur_radius: px(8.0),
                                    spread_radius: px(0.0),
                                    inset: false,
                                }])
                                .flex_shrink_0(),
                        )
                    }),
            );
        }

        pop = pop.child(acct_list).child(
            div()
                .pt(px(8.0))
                .border_t_1()
                .border_color(p.border)
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .id("pop-add-acct")
                        .w_full()
                        .h(px(36.0))
                        .rounded(px(12.0))
                        .bg(p.neu_primary_bg())
                        .when(neu, |el| el.shadow(p.neu_primary()))
                        .hover(|s| s.bg(p.primary))
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(7.0))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_add_account();
                            cx.notify();
                        }))
                        .child(icon("plus", px(15.0), p.on_primary))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.on_primary)
                                .child(if en {
                                    "Add account"
                                } else {
                                    "Tambah akun baru"
                                }),
                        ),
                )
                .child({
                    let logout_acct_id = app.account_id.clone();
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .id("pop-open-profile")
                                .flex_1()
                                .min_w_0()
                                .h(px(36.0))
                                .rounded(px(12.0))
                                .border_1()
                                .border_color(p.border)
                                .when(neu, |el| el.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(4.0))))
                                .when(!neu, |el| el.bg(p.base))
                                .hover(|s| s.bg(p.high).border_color(p.border_solid))
                                .flex()
                                .items_center()
                                .justify_center()
                                .gap(px(7.0))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.navigate(Route::Profile);
                                    cx.notify();
                                }))
                                .child(icon("person", px(14.0), p.ink))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.ink)
                                        .child(if en { "Open profile" } else { "Buka profil" }),
                                ),
                        )
                        .when(!logout_acct_id.is_empty(), |row| {
                            row.child(
                                div()
                                    .id("pop-logout-acct")
                                    .size(px(36.0))
                                    .flex_shrink_0()
                                    .rounded(px(12.0))
                                    .border_1()
                                    .border_color(p.border)
                                    .when(neu, |el| {
                                        el.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(4.0)))
                                    })
                                    .when(!neu, |el| el.bg(p.base))
                                    .hover(|s| s.bg(p.error_bg).border_color(p.error))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.close_overlays();
                                        this.remove_account(&logout_acct_id, cx);
                                        cx.notify();
                                    }))
                                    .child(icon("logout", px(15.0), p.error)),
                            )
                        })
                }),
        );
        out.push(pop.into_any_element());
    }

    // 2. Color Scheme Popover (Klik kanan tombol Theme di Sidebar atau Main Player)
    if app.scheme_popover_open {
        let mut pop = surface_card(p, neu)
            .absolute()
            .when(app.scheme_popover_from_player, |el| {
                el.right(px(26.0)).top(px(88.0))
            })
            .when(!app.scheme_popover_from_player, |el| {
                el.left(px(sidebar_w)).bottom(px(64.0))
            })
            .w(px(220.0))
            .p(px(12.0))
            .rounded(px(16.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(px(10.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.soft)
                    .child(tr("color_scheme_upper", en)),
            );
        if neu {
            pop = pop.shadow(p.neu_float());
        }
        pop = pop
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation());
        for &(id, name, dark_hex, light_hex) in COLOR_SCHEMES {
            let active = app.settings.color_scheme.eq_ignore_ascii_case(id);
            let swatch: Hsla = rgba(if app.is_dark() { dark_hex } else { light_hex }).into();
            pop = pop.child(
                div()
                    .id(SharedString::from(format!("pop-scheme-{id}")))
                    .w_full()
                    .px(px(10.0))
                    .py(px(7.0))
                    .rounded(px(10.0))
                    .bg(if active { p.accent_soft } else { p.low })
                    .border_1()
                    .border_color(if active {
                        p.accent_border
                    } else {
                        p.border_soft
                    })
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.high))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_color_scheme(id);
                        this.scheme_popover_open = false;
                        cx.notify();
                    }))
                    .child(div().size(px(13.0)).rounded(px(999.0)).bg(swatch))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if active { p.accent } else { p.ink })
                            .child(name),
                    )
                    .when(active, |el| el.child(icon("check", px(14.0), p.accent))),
            );
        }
        out.push(pop.into_any_element());
    }

    // 2b. Track Row Overflow Menu (`⋮` action menu)
    if let Some(trk) = app.track_menu_track.clone() {
        let (mx, my) = app.track_menu_pos.unwrap_or((320.0, 220.0));
        let menu_w = 240.0f32;
        let max_h = (app.viewport_h - 64.0).max(200.0);
        let est_h = (if app.track_menu_playlist_open { 490.0f32 } else { 320.0f32 }).min(max_h);
        let left_px = (mx - menu_w + 14.0).clamp(12.0, (app.viewport_w - menu_w - 12.0).max(12.0));
        let max_top = (app.viewport_h - est_h - 12.0).max(48.0);
        let top_px = if my + est_h > app.viewport_h - 16.0 {
            (my - est_h - 8.0).clamp(48.0, max_top)
        } else {
            (my + 10.0).clamp(48.0, max_top)
        };
        let menu_max_h = (app.viewport_h - top_px - 12.0).clamp(160.0, max_h);

        let is_fav = app.favorite_ids.contains(&trk.id);
        let is_cached = app.cached_ids.contains(&trk.id);
        let dl_denial = app.download_denial(&trk);
        let can_dl = dl_denial == crate::state::DownloadDenial::Allowed;
        let alb_match = app
            .albums
            .iter()
            .chain(app.local_albums.iter())
            .find(|a| a.album == trk.album && a.artist == trk.artist)
            .cloned();

        let trk_next = trk.clone();
        let trk_end = trk.clone();
        let trk_fav = trk.clone();
        let trk_dl = trk.clone();
        let trk_info = trk.clone();
        let trk_share = trk.clone();
        let artist_q = trk.artist.clone();
        let tid_rm = trk.id.clone();

        let row_item = |item_id: &'static str,
                        ic: &'static str,
                        label: String,
                        col: Hsla| {
            div()
                .id(item_id)
                .w_full()
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(9.0))
                .flex()
                .items_center()
                .gap(px(9.0))
                .cursor_pointer()
                .hover(|s| s.bg(p.high))
                .child(icon(ic, px(15.0), col))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .truncate()
                        .child(label),
                )
        };

        let mut pop = surface_card(p, neu)
            .id("track-action-menu")
            .absolute()
            .left(px(left_px))
            .top(px(top_px))
            .w(px(menu_w))
            .max_h(px(menu_max_h))
            .overflow_y_scroll()
            .p(px(6.0))
            .rounded(px(15.0))
            .bg(p.glass_strong)
            .border_color(p.border_solid)
            .shadow(p.neu_float())
            .flex()
            .flex_col()
            .gap(px(2.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                row_item(
                    "tm-play-next",
                    "skip_next",
                    if en { "Play Next".into() } else { "Putar Berikutnya".into() },
                    p.ink,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.close_overlays();
                    this.enqueue_next(trk_next.clone());
                    cx.notify();
                })),
            )
            .child(
                row_item(
                    "tm-add-queue",
                    "queue_music",
                    if en { "Add to Queue".into() } else { "Tambah ke Antrean".into() },
                    p.ink,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.close_overlays();
                    this.enqueue_end(trk_end.clone());
                    cx.notify();
                })),
            );

        if trk.scope != "local" && !app.playlists.is_empty() {
            let pl_open = app.track_menu_playlist_open;
            pop = pop.child(
                row_item(
                    "tm-add-pl-toggle",
                    "playlist",
                    if en { "Add to Playlist".into() } else { "Tambah ke Playlist".into() },
                    p.ink,
                )
                .child(icon(
                    if pl_open { "chevron_up" } else { "chevron_down" },
                    px(13.0),
                    p.soft,
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.track_menu_playlist_open = !this.track_menu_playlist_open;
                    cx.notify();
                })),
            );
            if pl_open {
                let mut pl_list = div()
                    .id("tm-pl-scroll")
                    .w_full()
                    .max_h(px(132.0))
                    .overflow_y_scroll()
                    .pl(px(14.0))
                    .pr(px(4.0))
                    .py(px(2.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0));
                for (pidx, pl) in app.playlists.iter().enumerate() {
                    let pid = pl.id.clone();
                    let pname = pl.name.clone();
                    let pname_btn = pl.name.clone();
                    let tid_pl = trk.id.clone();
                    pl_list = pl_list.child(
                        div()
                            .id(SharedString::from(format!("tm-pl-opt-{pidx}")))
                            .w_full()
                            .px(px(8.0))
                            .py(px(5.0))
                            .rounded(px(8.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(p.high))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.close_overlays();
                                this.add_existing_track_to_playlist(
                                    pid.clone(),
                                    pname.clone(),
                                    tid_pl.clone(),
                                );
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.soft)
                                    .truncate()
                                    .child(pname_btn),
                            ),
                    );
                }
                pop = pop.child(pl_list);
            }
        }

        pop = pop
            .child(div().h(px(1.0)).mx(px(6.0)).my(px(3.0)).bg(p.border))
            .child(
                row_item(
                    "tm-fav",
                    if is_fav { "favorite" } else { "favorite_border" },
                    if is_fav {
                        if en { "Remove Favorite".into() } else { "Hapus Favorit".into() }
                    } else if en {
                        "Add to Favorites".into()
                    } else {
                        "Tambah ke Favorit".into()
                    },
                    if is_fav { p.accent } else { p.ink },
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.close_overlays();
                    this.toggle_favorite(trk_fav.clone());
                    cx.notify();
                })),
            );

        if trk.scope != "local" {
            let is_tier = dl_denial == crate::state::DownloadDenial::TierUpgradeRequired;
            let dl_lbl = if is_cached {
                if en { "Remove Offline".into() } else { "Hapus Offline".into() }
            } else if can_dl {
                if en { "Download Offline".into() } else { "Unduh Offline".into() }
            } else if is_tier {
                tr("dl_tier_upgrade_short", en).to_string()
            } else {
                tr("dl_owner_stream_only_short", en).to_string()
            };
            pop = pop.child(
                row_item(
                    "tm-dl",
                    if is_cached {
                        "offline_pin"
                    } else if can_dl {
                        "download"
                    } else if is_tier {
                        "crown"
                    } else {
                        "lock"
                    },
                    dl_lbl,
                    if is_cached {
                        p.vault
                    } else if is_tier {
                        p.accent
                    } else {
                        p.ink
                    },
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.close_overlays();
                    if is_cached {
                        this.delete_offline_tracks(std::slice::from_ref(&tid_rm));
                    } else {
                        this.enqueue_download(trk_dl.clone());
                    }
                    cx.notify();
                })),
            );
        }

        pop = pop
            .child(
                row_item(
                    "tm-info",
                    "info",
                    if en { "Song Info".into() } else { "Info Lagu".into() },
                    p.ink,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.close_overlays();
                    this.inspector_track = Some(trk_info.clone());
                    cx.notify();
                })),
            )
            .child(
                row_item(
                    "tm-share",
                    "share",
                    if en { "Share Track".into() } else { "Bagikan Lagu".into() },
                    p.ink,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.close_overlays();
                    this.copy_share_text(&trk_share, cx);
                    cx.notify();
                })),
            )
            .child(div().h(px(1.0)).mx(px(6.0)).my(px(3.0)).bg(p.border))
            .when_some(alb_match, |el, alb| {
                el.child(
                    row_item(
                        "tm-alb",
                        "album",
                        if en { "Go to Album".into() } else { "Buka Album".into() },
                        p.ink,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.close_overlays();
                        this.open_album_detail(alb.clone());
                        cx.notify();
                    })),
                )
            })
            .child(
                row_item(
                    "tm-artist",
                    "person",
                    if en { "Go to Artist".into() } else { "Lihat Artis".into() },
                    p.ink,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.close_overlays();
                    this.browse_search = artist_q.clone();
                    this.browse_scope = "all".into();
                    this.browse_lossless_filter = false;
                    this.browse_hi_res_only = false;
                    this.browse_page = 0;
                    this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                    this.browse_tab = "tracks".into();
                    this.navigate(Route::Browse);
                    cx.notify();
                })),
            );

        out.push(pop.into_any_element());
    }
    if app.download_popover_open {
        let active_count = app
            .download_jobs
            .iter()
            .filter(|j| matches!(j.status, DownloadStatus::Queued | DownloadStatus::Downloading))
            .count();
        let finished_count = app
            .download_jobs
            .iter()
            .filter(|j| {
                matches!(
                    j.status,
                    DownloadStatus::Done | DownloadStatus::Failed | DownloadStatus::Cancelled
                )
            })
            .count();
        let paused = app.downloads_paused;

        let mut pop = surface_card(p, neu)
            .absolute()
            .left(px(sidebar_w))
            .bottom(px(110.0))
            .w(px(396.0))
            .max_h(px(460.0))
            .p(px(14.0))
            .rounded(px(18.0))
            .bg(p.glass_strong)
            .border_color(p.border_solid)
            .shadow(p.neu_float())
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .child(icon("download", px(16.0), p.vault))
                            .child(
                                div()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.ink)
                                    .child(if en { "Downloads" } else { "Antrean Unduhan" }),
                            )
                            .child(badge_pill(app.download_jobs.len().to_string(), "vault", p)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .when(active_count > 0, |el| {
                                el.child(
                                    hard_key(
                                        "dl-toggle-pause",
                                        if paused {
                                            if en { "Resume" } else { "Lanjut" }
                                        } else if en {
                                            "Pause"
                                        } else {
                                            "Jeda"
                                        },
                                        paused,
                                        p,
                                        neu,
                                    )
                                    .h(px(26.0))
                                    .px(px(8.0))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_pause_downloads();
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    hard_key_destructive(
                                        "dl-cancel-all",
                                        if en { "Cancel all" } else { "Batal semua" },
                                        p,
                                        neu,
                                    )
                                    .h(px(26.0))
                                    .px(px(8.0))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cancel_all_downloads();
                                        cx.notify();
                                    })),
                                )
                            })
                            .when(finished_count > 0, |el| {
                                el.child(
                                    hard_key("dl-clear-done", tr("clear", en), false, p, neu)
                                        .h(px(26.0))
                                        .px(px(8.0))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.clear_finished_downloads();
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                icon_btn("dl-pop-close", "close", 26.0, false, p, neu).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.download_popover_open = false;
                                        cx.notify();
                                    }),
                                ),
                            ),
                    ),
            )
            .child(hairline(p));

        pop = pop
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation());

        let mut list = div()
            .id("dl-pop-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(7.0));

        if app.download_jobs.is_empty() {
            list = list.child(
                div()
                    .py(px(18.0))
                    .flex()
                    .justify_center()
                    .text_size(px(12.0))
                    .text_color(p.soft)
                    .child(if en {
                        "No active downloads."
                    } else {
                        "Tidak ada antrean unduhan."
                    }),
            );
        } else {
            let jobs_snap = app.download_jobs.clone();
            for job in &jobs_snap {
                let tid = job.track.id.clone();
                let tid_retry = tid.clone();
                let tid_rm = tid.clone();
                let cov = app.cover_paths.get(&job.track.cover_hash).cloned();
                let fill = if job.status == DownloadStatus::Downloading {
                    (job.progress_pct as f32 / 100.0).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let sub_text = match job.status {
                    DownloadStatus::Downloading => {
                        format!(
                            "{} · {}%",
                            if en { "Downloading" } else { "Mengunduh" },
                            job.progress_pct
                        )
                    }
                    DownloadStatus::Queued => {
                        if paused {
                            format!("{} · {}", job.track.artist, if en { "Paused" } else { "Dijeda" })
                        } else {
                            format!("{} · {}", job.track.artist, if en { "Queued" } else { "Menunggu" })
                        }
                    }
                    DownloadStatus::Done => {
                        format!(
                            "{} · {}",
                            job.track.artist,
                            if en { "Saved offline" } else { "Tersimpan offline" }
                        )
                    }
                    DownloadStatus::Cancelled => {
                        format!(
                            "{} · {}",
                            job.track.artist,
                            if en { "Cancelled" } else { "Dibatalkan" }
                        )
                    }
                    DownloadStatus::Failed => job.message.clone(),
                };
                let border_col = if job.status == DownloadStatus::Downloading {
                    p.vault_border
                } else if job.status == DownloadStatus::Failed {
                    rgba(0xf8717173).into()
                } else {
                    p.border_soft
                };

                list = list.child(
                    div()
                        .flex_shrink_0()
                        .p(px(9.0))
                        .rounded(px(12.0))
                        .bg(p.low)
                        .border_1()
                        .border_color(border_col)
                        .flex()
                        .flex_col()
                        .gap(px(7.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(9.0))
                                .child(cover_box(cov, 34.0, 9.0, p))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(1.0))
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.ink)
                                                .truncate()
                                                .child(job.track.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(if job.status == DownloadStatus::Failed {
                                                    p.error
                                                } else if job.status == DownloadStatus::Queued && paused {
                                                    p.accent
                                                } else {
                                                    p.soft
                                                })
                                                .truncate()
                                                .child(sub_text),
                                        ),
                                )
                                .child(match job.status {
                                    DownloadStatus::Queued | DownloadStatus::Downloading => div()
                                        .id(SharedString::from(format!("dl-cancel-{tid}")))
                                        .size(px(26.0))
                                        .rounded(px(8.0))
                                        .bg(p.base)
                                        .border_1()
                                        .border_color(p.border)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(|s| {
                                            s.bg(p.destructive_hover).border_color(p.destructive_hover)
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.cancel_download(&tid);
                                            cx.notify();
                                        }))
                                        .child(icon("close", px(13.5), p.error))
                                        .into_any_element(),
                                    DownloadStatus::Failed | DownloadStatus::Cancelled => div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("dl-retry-{tid_retry}")))
                                                .size(px(26.0))
                                                .rounded(px(8.0))
                                                .bg(p.base)
                                                .border_1()
                                                .border_color(p.accent_border)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(p.accent_soft))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.retry_download(&tid_retry);
                                                    cx.notify();
                                                }))
                                                .child(icon("refresh", px(13.5), p.accent)),
                                        )
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("dl-rm-{tid_rm}")))
                                                .size(px(26.0))
                                                .rounded(px(8.0))
                                                .bg(p.base)
                                                .border_1()
                                                .border_color(p.border)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(p.high))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.remove_download_item(&tid_rm);
                                                    cx.notify();
                                                }))
                                                .child(icon("trash", px(13.0), p.soft)),
                                        )
                                        .into_any_element(),
                                    DownloadStatus::Done => div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .child(icon("check", px(15.0), p.vault))
                                        .child(
                                            div()
                                                .id(SharedString::from(format!("dl-rmd-{tid_rm}")))
                                                .size(px(24.0))
                                                .rounded(px(7.0))
                                                .bg(p.base)
                                                .border_1()
                                                .border_color(p.border)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .cursor_pointer()
                                                .hover(|s| s.bg(p.high))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.remove_download_item(&tid_rm);
                                                    cx.notify();
                                                }))
                                                .child(icon("close", px(12.0), p.soft)),
                                        )
                                        .into_any_element(),
                                }),
                        )
                        .when(
                            matches!(
                                job.status,
                                DownloadStatus::Downloading | DownloadStatus::Queued
                            ),
                            |el| {
                                el.child(
                                    div()
                                        .w_full()
                                        .h(px(4.0))
                                        .rounded(px(999.0))
                                        .bg(p.lowest)
                                        .overflow_hidden()
                                        .when(fill > 0.0, |b| {
                                            b.child(
                                                div()
                                                    .h_full()
                                                    .w(gpui::relative(fill))
                                                    .bg(p.vault),
                                            )
                                        }),
                                )
                            },
                        ),
                );
            }
        }
        pop = pop.child(list);
        out.push(pop.into_any_element());
    }

    // 4. Audio Pipeline Modal (1:1 AudioPipelineModal.svelte + teks ringkas anti-overflow!)
    if app.pipeline_modal_open {
        let s = &app.snap;
        let cur = app.current_track();
        let en = app.is_english();
        let trk_sub = cur
            .map(|t| format!("{} · {}", t.title, t.artist))
            .unwrap_or_else(|| "BANKSAL Audio Engine".into());
        let fmt_short_khz = |hz: u32| -> String {
            if hz == 0 {
                "—".into()
            } else if hz % 1000 == 0 {
                format!("{} kHz", hz / 1000)
            } else {
                format!("{:.1} kHz", hz as f64 / 1000.0)
            }
        };
        let src_rate_full = format_hz_khz(s.sample_rate);
        let src_rate_short = fmt_short_khz(s.sample_rate);
        let out_rate_short = fmt_short_khz(s.output_sample_rate);
        let codec_txt = cur
            .map(|t| t.codec_container_text())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| s.codec_name.clone());
        let bitrate_txt = cur
            .map(|t| t.bitrate_text())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "—".into());
        let vol_concise = if s.bit_perfect_active && !app.settings.bit_perfect_app_volume {
            "Fixed 100% (0 dB)".to_string()
        } else if s.bit_perfect_active {
            if en { "Perceptual dB" } else { "Perseptual dB" }.to_string()
        } else {
            "Software".to_string()
        };
        let rg_concise = if s.bit_perfect_active && app.settings.replay_gain_bypass_bit_perfect {
            "Bypass".to_string()
        } else if app.settings.replay_gain_mode == "off" {
            if en { "Off" } else { "Mati" }.to_string()
        } else {
            app.settings.replay_gain_mode.to_uppercase()
        };
        let mixer_concise = if s.bit_perfect_active {
            if en { "Bypassed" } else { "Di-bypass" }.to_string()
        } else if en {
            "Active".to_string()
        } else {
            "Aktif".to_string()
        };
        let bp_footer = if s.bit_perfect_active {
            if en {
                "Direct hardware · OS mixer & DSP bypassed"
            } else {
                "Langsung ke DAC · Mixer OS & DSP di-bypass"
            }
        } else if en {
            "Shared OS mixer active"
        } else {
            "Mixer audio OS aktif"
        };

        out.push(
            div()
                .id("pipeline-modal-backdrop")
                .absolute()
                .inset_0()
                .bg(rgba(0x00000090))
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.pipeline_modal_open = false;
                        cx.notify();
                    }),
                )
                .child(
                    surface_card(p, neu)
                        .w(px(520.0))
                        .p(px(20.0))
                        .rounded(px(20.0))
                        .shadow(p.neu_float())
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(16.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.ink)
                                                .child("Audio Pipeline"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(p.soft)
                                                .truncate()
                                                .child(trk_sub),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .flex_shrink_0()
                                        .child(
                                            div()
                                                .id("open-live-pipe")
                                                .h(px(30.0))
                                                .px(px(11.0))
                                                .rounded(px(10.0))
                                                .border_1()
                                                .border_color(p.border)
                                                .when(neu, |el| {
                                                    el.bg(p.neu_raised_bg())
                                                        .shadow(p.neu_raised(px(4.5)))
                                                })
                                                .when(!neu, |el| el.bg(p.base))
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .cursor_pointer()
                                                .hover(|s| s.bg(p.high))
                                                .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                                    cx.stop_propagation();
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.pipeline_modal_open = false;
                                                    this.live_pipeline_modal_open = true;
                                                    cx.notify();
                                                }))
                                                .child(icon("graphic_eq", px(13.0), p.vault))
                                                .child(
                                                    div()
                                                        .text_size(px(12.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(p.ink)
                                                        .child("Live"),
                                                ),
                                        )
                                        .child(
                                            icon_btn("pipe-close", "close", 30.0, false, p, neu)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.pipeline_modal_open = false;
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            recessed_box(p, neu)
                                .w_full()
                                .px(px(14.0))
                                .py(px(10.0))
                                .rounded(px(12.0))
                                .overflow_hidden()
                                .font_family(font_mono())
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.0))
                                .text_size(px(11.0))
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .font_weight(FontWeight::EXTRA_BOLD)
                                        .text_color(if s.bit_perfect_active { p.vault } else { p.soft })
                                        .child(if s.bit_perfect_active {
                                            "BIT-PERFECT 1:1"
                                        } else {
                                            "SHARED OS"
                                        }),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .justify_center()
                                        .child(
                                            div()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.ink)
                                                .truncate()
                                                .child(format!("{src_rate_short} → {out_rate_short}")),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.accent)
                                        .child(s.output_format.clone()),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .grid()
                                .grid_cols(2)
                                .gap(px(10.0))
                                .child(live_stage_box(
                                    tr("source_upper", en),
                                    p.accent,
                                    &[
                                        ("Codec", codec_txt, false),
                                        ("Rate", src_rate_full, false),
                                        ("Bitrate", bitrate_txt, false),
                                    ],
                                    p,
                                    neu,
                                ))
                                .child(live_stage_box(
                                    tr("clock_upper", en),
                                    p.accent,
                                    &[
                                        (
                                            "Resampler",
                                            if !s.resampling && s.output_sample_rate > 0 {
                                                if s.bit_perfect_active {
                                                    "Bypass (1:1)".into()
                                                } else {
                                                    "Passthrough".into()
                                                }
                                            } else {
                                                "Resampling".into()
                                            },
                                            s.bit_perfect_active,
                                        ),
                                        ("PCM", format!("{} kbps", s.pcm_data_rate_kbps), false),
                                        (
                                            tr("channels", en),
                                            format!("{} ch", s.output_channels.max(2)),
                                            false,
                                        ),
                                    ],
                                    p,
                                    neu,
                                ))
                                .child(live_stage_box(
                                    tr("dsp_upper", en),
                                    p.accent,
                                    &[
                                        ("Volume", vol_concise, false),
                                        ("ReplayGain", rg_concise, false),
                                        ("Buffer", format!("{} ms", s.buffer_ms), false),
                                    ],
                                    p,
                                    neu,
                                ))
                                .child(live_stage_box(
                                    tr("output_upper", en),
                                    p.accent,
                                    &[
                                        ("API", s.output_api.clone(), false),
                                        ("OS Mixer", mixer_concise, s.bit_perfect_active),
                                        (tr("device", en), s.short_output_label(), false),
                                    ],
                                    p,
                                    neu,
                                )),
                        )
                        .child(
                            div()
                                .w_full()
                                .font_family(font_mono())
                                .text_size(px(10.5))
                                .text_color(if s.bit_perfect_active { p.vault } else { p.soft })
                                .text_center()
                                .child(bp_footer),
                        ),
                )
                .into_any_element(),
        );
    }

    // 5. Live Audio Pipeline Modal (1:1 LivePipelineModal.svelte — Stereo dBFS Gradient Meter + 2x2 Signal Chain)
    if app.live_pipeline_modal_open {
        let s = &app.snap;
        let cur = app.current_track();
        let playing = app.is_playing();
        let en = app.is_english();

        let db_to_ratio = |db: f32| -> f32 {
            if !playing || !db.is_finite() || db <= -60.0 {
                0.0
            } else {
                ((db + 60.0) / 60.0).clamp(0.0, 1.0)
            }
        };
        let fmt_db = |db: f32| -> String {
            if !playing || !db.is_finite() || db <= -90.0 {
                "−∞ dB".into()
            } else {
                format!("{db:.1} dB")
            }
        };
        let fmt_khz = |hz: u32| -> String {
            if hz == 0 {
                return "—".into();
            }
            if hz % 1000 == 0 {
                format!("{} kHz", hz / 1000)
            } else {
                format!("{:.1} kHz", hz as f64 / 1000.0)
            }
        };
        let fmt_frames = |n: u64| -> String {
            if n == 0 {
                "0".into()
            } else if n >= 1_000_000 {
                format!("{:.2}M", n as f64 / 1_000_000.0)
            } else if n >= 1_000 {
                format!("{:.1}k", n as f64 / 1_000.0)
            } else {
                n.to_string()
            }
        };

        let peak_l = app.smooth_peak_l_db;
        let peak_r = app.smooth_peak_r_db;
        let rms_db = app.smooth_rms_db;
        let peak_db = app.smooth_peak_db;

        let peak_l_ratio = db_to_ratio(peak_l);
        let peak_r_ratio = db_to_ratio(peak_r);
        let rms_ratio = db_to_ratio(rms_db);

        let src_spec = if s.sample_rate > 0 {
            let bits = if s.source_bit_depth > 0 {
                s.source_bit_depth
            } else {
                16
            };
            format!("{bits}-bit · {}", fmt_khz(s.sample_rate))
        } else {
            "—".into()
        };
        let out_spec = if s.output_sample_rate > 0 {
            let fmt = if s.output_format.trim().is_empty() {
                "PCM".to_string()
            } else {
                s.output_format.clone()
            };
            format!("{fmt} · {}", fmt_khz(s.output_sample_rate))
        } else {
            "—".into()
        };
        let codec_txt = cur
            .map(|t| t.codec_container_text())
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| {
                if s.codec_name.trim().is_empty() {
                    "—".into()
                } else {
                    s.codec_name.clone()
                }
            });
        let bitrate_txt = cur
            .map(|t| t.bitrate_text())
            .filter(|b| !b.is_empty())
            .unwrap_or_else(|| "—".into());
        let pcm_rate_txt = if s.pcm_data_rate_kbps > 0 {
            format!("{} kbps", s.pcm_data_rate_kbps)
        } else {
            "—".into()
        };
        let resampler_txt = if !s.resampling && s.output_sample_rate > 0 {
            if s.bit_perfect_active {
                "Bypass (1:1)".to_string()
            } else {
                "Passthrough".to_string()
            }
        } else if s.resampling {
            format!("{} → {}", fmt_khz(s.sample_rate), fmt_khz(s.output_sample_rate))
        } else {
            "—".to_string()
        };
        let eq_txt = if s.eq_status.trim().is_empty() {
            "Bypass".into()
        } else {
            s.eq_status.clone()
        };
        let rg_txt = if s.replay_gain_status.trim().is_empty() {
            "Off".into()
        } else {
            s.replay_gain_status.clone()
        };
        let vol_txt = if s.bit_perfect_active && !app.settings.bit_perfect_app_volume {
            "Fixed 100% (0 dB)".into()
        } else if s.bit_perfect_active {
            if en { "Perceptual dB" } else { "Perseptual dB" }.into()
        } else {
            "Software".into()
        };
        let lookahead_txt = if s.stream_buffered_ahead_ms > 0 {
            format!("{:.1} s", s.stream_buffered_ahead_ms as f64 / 1000.0)
        } else {
            "—".into()
        };
        let frames_txt = if s.buffer_frames > 0 {
            s.buffer_frames.to_string()
        } else {
            "—".into()
        };
        let api_txt = if s.output_api.trim().is_empty() {
            "Default".into()
        } else {
            s.output_api.clone()
        };
        let mixer_txt = if s.bit_perfect_active {
            if en { "Bypassed" } else { "Di-bypass" }.into()
        } else if en {
            "Active".into()
        } else {
            "Aktif".into()
        };
        let dev_footer = if !app.settings.direct_dac_device.is_empty()
            && app.settings.direct_dac_device != "auto"
        {
            if let Some(d) = app
                .dac_devices
                .iter()
                .find(|d| d.hw_id == app.settings.direct_dac_device)
            {
                format!("DAC · {} [{}]", d.name, d.hw_id)
            } else {
                format!("DAC · {}", app.settings.direct_dac_device)
            }
        } else if !s.output_device.trim().is_empty() {
            s.output_device.clone()
        } else {
            "Default Output".into()
        };
        let cache_footer = if s.stream_from_cache {
            if en { "Cache hit" } else { "Dari cache" }
        } else if en {
            "Live stream"
        } else {
            "Aliran langsung"
        };
        let trk_subtitle = cur
            .map(|t| format!("{} · {}", t.title, t.artist))
            .unwrap_or_else(|| if en { "Idle".into() } else { "Siap".into() });

        out.push(
            div()
                .id("live-pipe-backdrop")
                .absolute()
                .inset_0()
                .bg(rgba(0x00000094))
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.live_pipeline_modal_open = false;
                        cx.notify();
                    }),
                )
                .child(
                    surface_card(p, neu)
                        .w(px(580.0))
                        .p(px(22.0))
                        .rounded(px(20.0))
                        .shadow(p.neu_float())
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        // Header
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(17.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.ink)
                                                .child(if en {
                                                    "Live Audio Pipeline"
                                                } else {
                                                    "Audio Pipeline Live"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .text_color(p.soft)
                                                .truncate()
                                                .child(trk_subtitle),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(10.0))
                                        .flex_shrink_0()
                                        .child(
                                            div()
                                                .px(px(10.0))
                                                .py(px(5.0))
                                                .rounded(px(8.0))
                                                .bg(p.lowest)
                                                .border_1()
                                                .border_color(if s.bit_perfect_active {
                                                    p.vault_border
                                                } else {
                                                    p.border
                                                })
                                                .font_family(font_mono())
                                                .text_size(px(10.0))
                                                .font_weight(FontWeight::EXTRA_BOLD)
                                                .text_color(if s.bit_perfect_active {
                                                    p.vault
                                                } else {
                                                    p.soft
                                                })
                                                .child(if s.bit_perfect_active {
                                                    "BIT-PERFECT"
                                                } else {
                                                    "SHARED OS"
                                                }),
                                        )
                                        .child(
                                            icon_btn("live-pipe-close", "close", 30.0, false, p, neu)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.live_pipeline_modal_open = false;
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        // Stereo Level Meter Card (dBFS)
                        .child(
                            recessed_box(p, neu)
                                .p(px(14.0))
                                .rounded(px(14.0))
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .font_family(font_mono())
                                                .text_size(px(9.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.placeholder)
                                                .child("LEVEL METER (dBFS)"),
                                        )
                                        .child(
                                            div()
                                                .font_family(font_mono())
                                                .flex()
                                                .items_center()
                                                .gap(px(14.0))
                                                .text_size(px(10.5))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.0))
                                                        .child(div().text_color(p.soft).child("PEAK"))
                                                        .child(
                                                            div()
                                                                .font_weight(FontWeight::BOLD)
                                                                .text_color(p.ink)
                                                                .child(fmt_db(peak_db)),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.0))
                                                        .child(div().text_color(p.soft).child("RMS"))
                                                        .child(
                                                            div()
                                                                .font_weight(FontWeight::BOLD)
                                                                .text_color(p.ink)
                                                                .child(fmt_db(rms_db)),
                                                        ),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(live_vu_row(
                                            "L",
                                            peak_l_ratio,
                                            fmt_db(peak_l),
                                            true,
                                            peak_l > -3.0,
                                            p,
                                        ))
                                        .child(live_vu_row(
                                            "R",
                                            peak_r_ratio,
                                            fmt_db(peak_r),
                                            true,
                                            peak_r > -3.0,
                                            p,
                                        ))
                                        .child(live_vu_row(
                                            "RMS",
                                            rms_ratio,
                                            fmt_db(rms_db),
                                            false,
                                            false,
                                            p,
                                        )),
                                )
                                .child(
                                    div()
                                        .pl(px(36.0))
                                        .pr(px(68.0))
                                        .font_family(font_mono())
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_size(px(9.5))
                                        .text_color(p.placeholder)
                                        .child("−60")
                                        .child("−40")
                                        .child("−24")
                                        .child("−12")
                                        .child("−6")
                                        .child("0 dB"),
                                ),
                        )
                        // 2×2 Live Signal Chain Grid
                        .child(
                            div()
                                .w_full()
                                .grid()
                                .grid_cols(2)
                                .gap(px(10.0))
                                .child(live_stage_box(
                                    "01 · SOURCE",
                                    p.placeholder,
                                    &[
                                        ("Codec", codec_txt, false),
                                        ("Format", src_spec, false),
                                        ("Bitrate", bitrate_txt, false),
                                        ("PCM Rate", pcm_rate_txt, false),
                                    ],
                                    p,
                                    neu,
                                ))
                                .child(live_stage_box(
                                    "02 · CLOCK & DSP",
                                    p.placeholder,
                                    &[
                                        (
                                            "Resampler",
                                            resampler_txt,
                                            !s.resampling && s.output_sample_rate > 0,
                                        ),
                                        ("Equalizer", eq_txt, false),
                                        ("ReplayGain", rg_txt, false),
                                        ("Volume", vol_txt, false),
                                    ],
                                    p,
                                    neu,
                                ))
                                .child(live_stage_box(
                                    "03 · BUFFER & STREAM",
                                    p.placeholder,
                                    &[
                                        (
                                            "PCM Fill",
                                            format!("{}% · {} ms", s.buffer_fill_pct, s.buffer_ms),
                                            false,
                                        ),
                                        ("Frames", frames_txt, false),
                                        ("Stream Ahead", lookahead_txt, false),
                                        (
                                            "Gapless",
                                            if s.gapless_ready {
                                                "Pre-Buffered".into()
                                            } else {
                                                "Standby".into()
                                            },
                                            s.gapless_ready,
                                        ),
                                    ],
                                    p,
                                    neu,
                                ))
                                .child(live_stage_box(
                                    "04 · OUTPUT HAL",
                                    p.placeholder,
                                    &[
                                        ("API", api_txt, false),
                                        ("Output", out_spec, s.bit_perfect_active),
                                        ("OS Mixer", mixer_txt, s.bit_perfect_active),
                                        ("Played", format!("{} fr", fmt_frames(s.played_frames)), false),
                                    ],
                                    p,
                                    neu,
                                )),
                        )
                        // Footer Device & Cache Status
                        .child(
                            div()
                                .pt(px(2.0))
                                .font_family(font_mono())
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .text_size(px(11.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .text_color(p.soft)
                                        .truncate()
                                        .child(dev_footer),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_color(p.placeholder)
                                        .child(cache_footer),
                                ),
                        ),
                )
                .into_any_element(),
        );
    }

    // 6. Track Metadata Inspector Modal (Exact 1:1 TrackInspectorModal.svelte Image 5!)
    if let Some(ref trk) = app.inspector_track {
        let en = app.is_english();
        let track_disc = if trk.track_no > 0 {
            format!("{} / {}", trk.track_no, trk.disc_no.max(1))
        } else {
            "—".into()
        };
        let year_str = if trk.year > 0 {
            trk.year.to_string()
        } else {
            "—".into()
        };
        let scope_str = if trk.is_public_vault() {
            if en {
                "Public Vault".into()
            } else {
                "Vault Publik".into()
            }
        } else {
            match trk.scope.as_str() {
                "personal" => tr("personal_vault", en).to_string(),
                "local" => tr("local_music", en).to_string(),
                _ => {
                    if en {
                        "Global catalog".into()
                    } else {
                        "Katalog Global".into()
                    }
                }
            }
        };
        let lyr_str = if trk.lyrics_synced {
            if en { "Synced" } else { "Tersinkron" }
        } else if trk.has_lyrics {
            if en { "Embedded" } else { "Tertanam" }
        } else if en {
            "Not embedded"
        } else {
            "Tidak tertanam"
        };
        let offline_path = app
            .store
            .get_cached_track_path_for(&app.account_id, &trk.id)
            .ok()
            .flatten()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "—".into());

        let owner_str = if !trk.owner_username.trim().is_empty() {
            trk.owner_username.trim().to_string()
        } else if trk.scope == "personal" && app.vault_tracks.iter().any(|t| t.id == trk.id) {
            app.profile
                .as_ref()
                .map(|u| u.username.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "—".into())
        } else if trk.scope == "local" {
            tr("local_music", en).to_string()
        } else if en {
            "Global catalog".into()
        } else {
            "Katalog Global".into()
        };

        let rows: Vec<(&'static str, String)> = vec![
            (tr("title_lbl", en), trk.title.clone()),
            (tr("artist_lbl", en), trk.artist.clone()),
            ("Album", trk.album.clone()),
            (
                if en { "Album Artist" } else { "Artis Album" },
                if trk.album_artist.trim().is_empty() {
                    trk.artist.clone()
                } else {
                    trk.album_artist.clone()
                },
            ),
            (
                if en { "Track / Disc" } else { "Nomor Trek / Disk" },
                track_disc,
            ),
            (if en { "Year" } else { "Tahun" }, year_str),
            (
                if en { "Duration" } else { "Durasi" },
                format_ms(trk.duration_ms.max(0) as u64),
            ),
            (tr("quality_lbl", en), trk.quality_label()),
            ("Codec / Format", trk.codec_container_text()),
            (
                if en {
                    "Sample Rate & Depth"
                } else {
                    "Sample Rate & Bit Depth"
                },
                trk.sample_format_text(),
            ),
            ("Bitrate", trk.bitrate_text()),
            (tr("channels", en), trk.channels_text()),
            (if en { "File Size" } else { "Ukuran Berkas" }, trk.size_text()),
            (
                if en { "Source / Scope" } else { "Sumber / Cakupan" },
                scope_str,
            ),
            (if en { "Owner" } else { "Pemilik" }, owner_str),
            (if en { "Lyrics" } else { "Lirik" }, lyr_str.to_string()),
            (
                "ISRC",
                if trk.isrc.trim().is_empty() {
                    "—".into()
                } else {
                    trk.isrc.clone()
                },
            ),
            (
                if en {
                    "Offline / Local Path"
                } else {
                    "Lokasi Berkas Offline"
                },
                offline_path,
            ),
            ("Track ID", trk.id.clone()),
        ];

        let mut body = div()
            .id("inspector-rows-scroll")
            .max_h(px(520.0))
            .overflow_y_scroll()
            .pr(px(4.0))
            .flex()
            .flex_col()
            .gap(px(8.0));

        for (k, v) in rows {
            let val_s = if v.trim().is_empty() { "—".into() } else { v };
            body = body.child(
                div()
                    .flex_shrink_0()
                    .w_full()
                    .py(px(2.0))
                    .flex()
                    .items_start()
                    .gap(px(12.0))
                    .text_size(px(12.0))
                    .child(
                        div()
                            .w(px(170.0))
                            .flex_shrink_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.soft)
                            .child(k),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .truncate()
                            .child(val_s),
                    ),
            );
        }

        let sub = if trk.album.trim().is_empty() {
            trk.artist.clone()
        } else {
            format!("{} · {}", trk.artist, trk.album)
        };

        out.push(
            div()
                .id("inspector-backdrop")
                .absolute()
                .inset_0()
                .bg(rgba(0x00000090))
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.inspector_track = None;
                        cx.notify();
                    }),
                )
                .child(
                    surface_card(p, neu)
                        .w(px(560.0))
                        .p(px(22.0))
                        .rounded(px(20.0))
                        .shadow(p.neu_float())
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .flex()
                                .items_start()
                                .justify_between()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .font_weight(FontWeight::EXTRA_BOLD)
                                                .text_color(p.accent)
                                                .child(if en {
                                                    "TRACK METADATA INSPECTOR"
                                                } else {
                                                    "INSPEKSI METADATA LAGU"
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(18.0))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.ink)
                                                .truncate()
                                                .child(trk.title.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.5))
                                                .text_color(p.soft)
                                                .truncate()
                                                .child(sub),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("insp-close")
                                        .size(px(32.0))
                                        .rounded(px(999.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(p.high))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.inspector_track = None;
                                            cx.notify();
                                        }))
                                        .child(icon("close", px(16.0), p.soft)),
                                ),
                        )
                        .child(div().w_full().h(px(1.0)).bg(p.border))
                        .child(body),
                )
                .into_any_element(),
        );
    }

    // 7. Toast Notification (Exact 1:1 Image 6 — centered top 52px + dismiss × button!)
    if let Some((ref msg, _)) = app.toast {
        out.push(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(52.0))
                .flex()
                .justify_center()
                .child(
                    div()
                        .pl(px(16.0))
                        .pr(px(10.0))
                        .py(px(9.0))
                        .rounded(px(14.0))
                        .bg(p.high)
                        .border_1()
                        .border_color(p.accent_border)
                        .shadow(p.neu_float())
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .occlude()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.ink)
                                .child(msg.clone()),
                        )
                        .child(
                            div()
                                .id("toast-dismiss")
                                .size(px(26.0))
                                .rounded(px(999.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(p.highest))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toast = None;
                                    cx.notify();
                                }))
                                .child(icon("close", px(14.0), p.soft)),
                        ),
                )
                .into_any_element(),
        );
    }

    out.extend(crate::views::onboarding::render_desktop_overlays(app, p, neu, cx));
    out
}

fn live_vu_row(
    ch: &'static str,
    ratio: f32,
    db_text: String,
    gradient: bool,
    hot: bool,
    p: &Palette,
) -> Div {
    let coral: Hsla = rgba(0xf87171ff).into();
    let fill = if ratio <= 0.001 {
        div().h_full().w(px(0.0))
    } else if gradient {
        if hot {
            div()
                .h_full()
                .w(gpui::relative(ratio))
                .rounded(px(999.0))
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(p.accent, 0.0),
                    linear_color_stop(coral, 1.0),
                ))
        } else {
            div()
                .h_full()
                .w(gpui::relative(ratio))
                .rounded(px(999.0))
                .overflow_hidden()
                .flex()
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(0.76))
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(p.vault, 0.0),
                            linear_color_stop(p.accent, 1.0),
                        )),
                )
                .child(
                    div()
                        .h_full()
                        .flex_1()
                        .bg(linear_gradient(
                            90.0,
                            linear_color_stop(p.accent, 0.0),
                            linear_color_stop(coral, 1.0),
                        )),
                )
        }
    } else {
        div()
            .h_full()
            .w(gpui::relative(ratio))
            .rounded(px(999.0))
            .bg(p.vault.opacity(0.88))
    };

    div()
        .w_full()
        .font_family(font_mono())
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .w(px(28.0))
                .flex_shrink_0()
                .text_size(px(10.5))
                .font_weight(FontWeight::BOLD)
                .text_color(p.soft)
                .child(ch),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(px(7.5))
                .rounded(px(999.0))
                .bg(p.base)
                .overflow_hidden()
                .child(fill),
        )
        .child(
            div()
                .w(px(60.0))
                .flex_shrink_0()
                .flex()
                .justify_end()
                .text_size(px(10.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.ink)
                .child(db_text),
        )
}

fn live_stage_box(
    title: &'static str,
    title_color: Hsla,
    rows: &[(&'static str, String, bool)],
    p: &Palette,
    neu: bool,
) -> Div {
    let mut box_el = recessed_box(p, neu)
        .p(px(13.0))
        .rounded(px(14.0))
        .flex()
        .flex_col()
        .gap(px(7.0))
        .child(
            div()
                .font_family(font_mono())
                .text_size(px(9.5))
                .font_weight(FontWeight::BOLD)
                .text_color(title_color)
                .child(title),
        );
    for (k, v, highlight) in rows {
        box_el = box_el.child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(px(11.5))
                        .text_color(p.soft)
                        .child(*k),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .justify_end()
                        .child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if *highlight { p.vault } else { p.ink })
                                .truncate()
                                .child(v.clone()),
                        ),
                ),
        );
    }
    box_el
}
