use std::cell::Cell;
use std::f32::consts::PI;
use std::path::PathBuf;
use std::rc::Rc;

use banksal_core::ThemeMode;
use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, div, point, px, rgba, AnyElement, Bounds, BoxShadow, Context, Div, FontWeight,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, PathBuilder,
    PathPromptOptions, Pixels, ScrollEvent, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    console_toggle, dropdown_bar, dropdown_inline_pill, hairline, hairline_strong, hard_key,
    hard_key_destructive, surface_card, text_input_box,
};
use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{format_bytes, ActiveInput, BanksalApp, SettingsDrag, EQ_BAND_LABELS, EQ_PRESETS};
use crate::theme::{font_mono, Palette, COLOR_SCHEMES};
use crate::views::player::{paint_arc_stroke, paint_circle_fill, paint_circle_stroke};

pub fn render_settings(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let active_sec = app.settings_tab.clone();
    let bp = app.snap.bit_perfect_active;
    let cw = app.content_width();
    let pad_x = if cw < 1020.0 { 20.0 } else { 36.0 };
    let show_right_sidebar = cw >= 1120.0;
    let left_sel_w = if cw < 1220.0 { 204.0 } else { 224.0 };
    let right_col_w = if cw < 1260.0 { 244.0 } else { 276.0 };
    let col_gap = if cw < 1220.0 { 18.0 } else { 24.0 };
    let left_inset = left_sel_w + col_gap;
    let right_inset = if show_right_sidebar {
        right_col_w + col_gap
    } else {
        0.0
    };

    // Exact CSS position:sticky emulation (scrolls header off the top, locks sidebars at top: 16px!)
    let scroll_top = (-f32::from(app.settings_scroll.offset().y)).max(0.0);
    let sticky_top = (88.0 - scroll_top).max(16.0);

    let nav_sections: &[(&str, &str, f32)] = &[
        ("01", "Audio", 0.0),
        ("02", if en { "Display" } else { "Tampilan" }, 60.0),
        ("03", if en { "Playback & DSP" } else { "Pemutaran" }, 120.0),
        ("04", if en { "Storage" } else { "Penyimpanan" }, 180.0),
        ("05", if en { "Crash Reports" } else { "Laporan Crash" }, 240.0),
        ("06", if en { "About" } else { "Tentang" }, 300.0),
    ];
    let dial_angle_deg = app.settings_dial_angle_deg;

    // ─── TOP CONSOLE HEADER (Scrolls naturally off top — 1:1 Gambar 2 → Gambar 3!) ───
    let header = div()
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .size(px(44.0))
                        .rounded(px(8.0))
                        .bg(p.accent_soft)
                        .border_1()
                        .border_color(p.accent_border)
                        .font_family(font_mono())
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(active_sec.clone()),
                )
                .child(
                    div()
                        .text_size(px(32.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(if en { "SETTINGS" } else { "SETELAN" }),
                ),
        )
        .child(
            div()
                .id("console-lamp-btn")
                .px(px(10.0))
                .py(px(6.0))
                .rounded(px(999.0))
                .hover(|s| s.bg(p.low))
                .flex()
                .items_center()
                .gap(px(8.0))
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.pipeline_modal_open = true;
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(7.0))
                        .rounded(px(999.0))
                        .bg(if bp { p.vault } else { p.soft })
                        .when(bp, |el| {
                            el.shadow(vec![BoxShadow {
                                color: p.vault.opacity(0.65),
                                offset: point(px(0.0), px(0.0)),
                                blur_radius: px(8.0),
                                spread_radius: px(1.0),
                                inset: false,
                            }])
                        }),
                )
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if bp { p.vault } else { p.soft })
                        .child(if bp { "Bit-Perfect" } else { "Shared OS" }),
                ),
        );

    // ─── LEFT STICKY FLOATING ROTARY SELECTOR PANEL (1:1 Gambar 2–5!) ───
    let p_copy = *p;
    let rotary_dial = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let cx_pt = bounds.origin.x + bounds.size.width * 0.5;
            let cy_pt = bounds.origin.y + bounds.size.height * 0.5;

            // 12 perimeter tick dots (ONLY active angle dot glows amber — exact Gambar 2–5!)
            for i in 0..12 {
                let deg = (i as f32) * 30.0;
                let rad = (deg - 90.0) * PI / 180.0;
                let tx = cx_pt + px(41.0) * rad.cos();
                let ty = cy_pt + px(41.0) * rad.sin();
                let mut diff = (deg - dial_angle_deg).abs() % 360.0;
                if diff > 180.0 {
                    diff = 360.0 - diff;
                }
                let lit = diff < 14.0;
                paint_circle_fill(
                    window,
                    tx,
                    ty,
                    px(if lit { 2.6 } else { 2.0 }),
                    if lit { p_copy.accent } else { p_copy.border_solid },
                );
            }

            // Outer recessed rim (80px) & inner dial face (64px)
            paint_circle_fill(window, cx_pt, cy_pt, px(36.0), p_copy.lowest);
            paint_circle_stroke(window, cx_pt, cy_pt, px(36.0), px(1.0), p_copy.border);
            paint_circle_fill(window, cx_pt, cy_pt, px(29.0), p_copy.surface);
            paint_circle_stroke(window, cx_pt, cy_pt, px(29.0), px(1.0), p_copy.border_solid);

            // Crisp 3×14px rotating pointer bar at edge of dial face (01 UP, 02 RIGHT, 03 DOWN, 04 LEFT)
            let p_rad = (dial_angle_deg - 90.0) * PI / 180.0;
            let mut ptr = PathBuilder::stroke(px(3.0));
            ptr.move_to(point(
                cx_pt + px(19.0) * p_rad.cos(),
                cy_pt + px(19.0) * p_rad.sin(),
            ));
            ptr.line_to(point(
                cx_pt + px(33.0) * p_rad.cos(),
                cy_pt + px(33.0) * p_rad.sin(),
            ));
            if let Ok(path) = ptr.build() {
                window.paint_path(path, p_copy.accent);
            }
        },
    )
    .size(px(96.0));

    let mut index_list = div().w_full().flex().flex_col();
    for (idx, &(sid, slbl, _)) in nav_sections.iter().enumerate() {
        let is_act = active_sec == sid;
        if idx > 0 {
            index_list = index_list.child(hairline(p));
        }
        let mut row = div()
            .id(SharedString::from(format!("csec-nav-{sid}")))
            .w_full()
            .h(px(54.0))
            .px(px(10.0))
            .rounded(px(10.0))
            .bg(if is_act { p.low } else { rgba(0x00000000).into() })
            .flex()
            .items_center()
            .justify_between()
            .cursor_pointer()
            .hover(|s| s.text_color(p.ink))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.scroll_settings_to(sid);
                cx.notify();
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(20.0))
                            .font_family(font_mono())
                            .text_size(px(11.0))
                            .text_color(if is_act { p.accent } else { p.placeholder })
                            .child(sid),
                    )
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if is_act { p.ink } else { p.soft })
                            .truncate()
                            .child(slbl),
                    ),
            )
            // Exact vertical right-edge accent bar (4×20px) — 1:1 Gambar 2–5!
            .child(
                div()
                    .w(px(4.0))
                    .h(px(20.0))
                    .rounded(px(2.0))
                    .bg(if is_act {
                        p.accent
                    } else {
                        rgba(0x00000000).into()
                    }),
            );
        if is_act && neu {
            row = row.shadow(p.neu_recessed(px(3.5)));
        }
        index_list = index_list.child(row);
    }

    let left_selector = surface_card(p, neu)
        .absolute()
        .left(px(pad_x))
        .top(px(sticky_top))
        .w(px(left_sel_w))
        .rounded(px(20.0))
        .px(px(16.0))
        .pt(px(26.0))
        .pb(px(18.0))
        .shadow(p.neu_float())
        .flex()
        .flex_col()
        .items_center()
        .gap(px(20.0))
        .child(corner_screw(p).top(px(10.0)).left(px(10.0)))
        .child(corner_screw(p).top(px(10.0)).right(px(10.0)))
        .child(corner_screw(p).bottom(px(10.0)).left(px(10.0)))
        .child(corner_screw(p).bottom(px(10.0)).right(px(10.0)))
        .child(
            div()
                .id("console-rotary-cycle")
                .relative()
                .size(px(96.0))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    let next = match this.settings_tab.as_str() {
                        "01" => "02",
                        "02" => "03",
                        "03" => "04",
                        "04" => "05",
                        "05" => "06",
                        _ => "01",
                    };
                    this.scroll_settings_to(next);
                    cx.notify();
                }))
                .child(rotary_dial)
                .child(
                    div()
                        .absolute()
                        .font_family(font_mono())
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent)
                        .child(active_sec.clone()),
                ),
        )
        .child(index_list);

    // ─── FULL-PAGE UNIFIED SCROLL CONTAINER (Header + Sections 01 → 04!) ───
    let wrap_center = |child: Div| -> Div {
        div()
            .flex_shrink_0()
            .w_full()
            .pl(px(left_inset))
            .pr(px(right_inset))
            .child(child)
    };

    let mut page_scroll = div()
        .id("settings-ledger-scroll")
        .track_scroll(&app.settings_scroll)
        .w_full()
        .h_full()
        .overflow_y_scroll()
        .px(px(pad_x))
        .pt(px(24.0))
        .pb(px(136.0))
        .flex()
        .flex_col()
        .gap(px(22.0))
        // Child 0: Header scrolls smoothly off the top!
        .child(header)
        // Child 1: 01 Audio
        .child(wrap_center(render_sec_01_audio(app, p, neu, cx)))
        // Child 2: Strong Hairline
        .child(wrap_center(hairline_strong(p)))
        // Child 3: 02 Display
        .child(wrap_center(render_sec_02_display(app, p, neu, cx)))
        // Child 4: Strong Hairline
        .child(wrap_center(hairline_strong(p)))
        // Child 5: 03 Playback & DSP
        .child(wrap_center(render_sec_03_playback_dsp(app, p, neu, cx)))
        // Child 6: Strong Hairline
        .child(wrap_center(hairline_strong(p)))
        // Child 7: 04 Storage
        .child(wrap_center(render_sec_04_storage(app, p, neu, cx)))
        // Child 8: Strong Hairline
        .child(wrap_center(hairline_strong(p)))
        // Child 9: 05 Crash Reports
        .child(wrap_center(render_sec_05_crash(app, p, neu, cx)))
        // Child 10: Strong Hairline
        .child(wrap_center(hairline_strong(p)))
        // Child 11: 06 About
        .child(wrap_center(render_sec_06_about(app, p, neu, cx)));

    if !show_right_sidebar {
        page_scroll = page_scroll
            .child(wrap_center(hairline_strong(p)))
            .child(wrap_center(
                div()
                    .w_full()
                    .grid()
                    .grid_cols(if cw >= 860.0 { 2 } else { 1 })
                    .gap(px(14.0))
                    .child(render_vault_instrument_panel(app, p, neu))
                    .child(render_power_bass_meter(app, p, neu, cx)),
            ));
    }

    let mut root = div()
        .relative()
        .w_full()
        .h_full()
        .overflow_hidden()
        .child(page_scroll)
        .child(left_selector);

    if show_right_sidebar {
        let right_col = div()
            .absolute()
            .right(px(pad_x))
            .top(px(sticky_top))
            .w(px(right_col_w))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(render_vault_instrument_panel(app, p, neu))
            .child(render_power_bass_meter(app, p, neu, cx));
        root = root.child(right_col);
    }

    root.into_any_element()
}

// ─── Section 01: Audio & DAC + Detent Boxes (1:1 Gambar 2!) ─────────────────────

fn render_sec_01_audio(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let mut output_opts: Vec<(String, String)> = vec![(
        "dac:auto".into(),
        tr("auto_usb_dac", en).into(),
    )];
    for dac in &app.dac_devices {
        output_opts.push((format!("dac:{}", dac.hw_id), format!("DAC · {}", dac.name)));
    }
    for dev in &app.audio_devices {
        output_opts.push((format!("dev:{dev}"), dev.clone()));
    }
    output_opts.push((
        "__scan_dac__".into(),
        format!("↻ {}", tr("scan_dac", en)),
    ));

    let active_out_val = if !app.settings.direct_dac_device.is_empty()
        && app.settings.direct_dac_device != "auto"
    {
        format!("dac:{}", app.settings.direct_dac_device)
    } else if !app.settings.output_device.is_empty() {
        format!("dev:{}", app.settings.output_device)
    } else {
        "dac:auto".into()
    };
    let active_out_lbl = if active_out_val == "dac:auto" {
        if app.settings.output_device.is_empty() {
            "default".to_string()
        } else {
            app.settings.output_device.clone()
        }
    } else {
        output_opts
            .iter()
            .find(|(v, _)| v == &active_out_val)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| "default".into())
    };
    let out_sr = app.snap.output_sample_rate;
    let out_display = if out_sr > 0 {
        format!(
            "{active_out_lbl} · {} ({out_sr} Hz)",
            banksal_core::audio::format_hz_khz(out_sr)
        )
    } else {
        active_out_lbl
    };

    let rg_opts: Vec<(String, String)> = vec![
        ("off".into(), tr("off", en).into()),
        ("track".into(), "Track".into()),
        ("album".into(), "Album".into()),
    ];
    let rg_lbl = match app.settings.replay_gain_mode.as_str() {
        "track" => "Track".to_string(),
        "album" => "Album".to_string(),
        _ => tr("off", en).to_string(),
    };
    let rg_idx = match app.settings.replay_gain_mode.as_str() {
        "track" => 1,
        "album" => 2,
        _ => 0,
    };

    let buf_opts: Vec<(String, String)> = vec![
        ("32".into(), "32 ms".into()),
        ("64".into(), "64 ms".into()),
        ("128".into(), "128 ms".into()),
        ("256".into(), "256 ms".into()),
    ];
    let buf_idx = match app.settings.buffer_ms {
        32 => 0,
        64 => 1,
        128 => 2,
        _ => 3,
    };

    let ch_opts: Vec<(String, String)> = vec![
        ("auto".into(), "Auto".into()),
        ("stereo".into(), "Stereo".into()),
        ("mono".into(), "Mono".into()),
    ];
    let ch_lbl = match app.settings.channel_mode.as_str() {
        "stereo" => "Stereo",
        "mono" => "Mono",
        _ => "Auto",
    }
    .to_string();
    let ch_idx = match app.settings.channel_mode.as_str() {
        "stereo" => 1,
        "mono" => 2,
        _ => 0,
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(11.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(sec_heading("01", "Audio", p))
                .child(
                    div()
                        .id("s01-live-pipe")
                        .h(px(30.0))
                        .px(px(11.0))
                        .rounded(px(6.0))
                        .border_1()
                        .border_color(p.border)
                        .when(neu, |el| el.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(4.0))))
                        .when(!neu, |el| el.bg(p.base))
                        .hover(|s| s.bg(p.high).border_color(p.border_solid))
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.live_pipeline_modal_open = true;
                            cx.notify();
                        }))
                        .child(icon("graphic_eq", px(13.0), p.vault))
                        .child(if en { "Live Pipeline" } else { "Audio Pipeline Live" }),
                ),
        )
        .child(dropdown_bar(
            app,
            "set-output-dev",
            "volume",
            out_display,
            output_opts,
            &active_out_val,
            p,
            neu,
            |this, val| {
                if val == "__scan_dac__" {
                    this.rescan_dacs();
                    return;
                }
                if let Some(hw) = val.strip_prefix("dac:") {
                    this.settings.direct_dac_device = hw.to_string();
                    if hw == "auto" {
                        this.settings.output_device.clear();
                    }
                } else if let Some(dev) = val.strip_prefix("dev:") {
                    this.settings.direct_dac_device = "auto".into();
                    this.settings.output_device = dev.to_string();
                }
                this.apply_audio_settings();
            },
            cx,
        ))
        .child(ledger_toggle(
            "s01-bp",
            "Bit-Perfect",
            app.settings.exclusive_bit_perfect,
            true,
            p,
            neu,
            cx.listener(|this, _, _, cx| {
                this.settings.exclusive_bit_perfect = !this.settings.exclusive_bit_perfect;
                this.apply_audio_settings();
                cx.notify();
            }),
        ))
        .child(hairline(p))
        .child(ledger_toggle(
            "s01-gapless",
            "Gapless",
            app.settings.gapless_playback,
            false,
            p,
            neu,
            cx.listener(|this, _, _, cx| {
                this.settings.gapless_playback = !this.settings.gapless_playback;
                this.save_settings();
                cx.notify();
            }),
        ))
        .child(hairline(p))
        .child(ledger_toggle(
            "s01-appvol",
            tr("app_volume", en),
            app.settings.bit_perfect_app_volume,
            false,
            p,
            neu,
            cx.listener(|this, _, _, cx| {
                this.settings.bit_perfect_app_volume = !this.settings.bit_perfect_app_volume;
                this.apply_audio_settings();
                cx.notify();
            }),
        ))
        .child(
            div()
                .pt(px(4.0))
                .w_full()
                .grid()
                .grid_cols(3)
                .gap(px(10.0))
                .child(detent_box(
                    "ReplayGain",
                    dropdown_inline_pill(
                        app,
                        "set-rg",
                        rg_lbl,
                        rg_opts,
                        &app.settings.replay_gain_mode,
                        false,
                        p,
                        neu,
                        |this, val| {
                            this.settings.replay_gain_mode = val;
                            this.apply_audio_settings();
                        },
                        cx,
                    ),
                    3,
                    rg_idx,
                    false,
                    p,
                    neu,
                ))
                .child(detent_box(
                    "Buffer",
                    dropdown_inline_pill(
                        app,
                        "set-buf",
                        format!("{} ms", app.settings.buffer_ms),
                        buf_opts,
                        &app.settings.buffer_ms.to_string(),
                        false,
                        p,
                        neu,
                        |this, val| {
                            if let Ok(ms) = val.parse::<u32>() {
                                this.settings.buffer_ms = ms;
                                this.apply_audio_settings();
                            }
                        },
                        cx,
                    ),
                    4,
                    buf_idx,
                    false,
                    p,
                    neu,
                ))
                .child(detent_box(
                    "Channel",
                    dropdown_inline_pill(
                        app,
                        "set-ch",
                        ch_lbl,
                        ch_opts,
                        &app.settings.channel_mode,
                        true,
                        p,
                        neu,
                        |this, val| {
                            this.settings.channel_mode = val;
                            this.apply_audio_settings();
                        },
                        cx,
                    ),
                    3,
                    ch_idx,
                    true,
                    p,
                    neu,
                )),
        )
}

// ─── Section 02: Display, UI Style & Main Player Sizing (1:1 Gambar 2 & 3!) ──────

fn render_sec_02_display(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let style_opts: Vec<(String, String)> = vec![
        ("default".into(), tr("style_default", en).into()),
        ("neumorphism".into(), tr("style_neu", en).into()),
        ("brutalism".into(), tr("style_brutal", en).into()),
    ];
    let cur_style_lbl = if app.is_neu() {
        "Neumorphism".into()
    } else if app.is_brutal() {
        "Brutalism".into()
    } else {
        "Default".into()
    };

    let mut scheme_keys = div().flex().flex_wrap().items_center().gap(px(6.0));
    for &(code, lbl, _, _) in COLOR_SCHEMES {
        let act = app.settings.color_scheme.eq_ignore_ascii_case(code);
        scheme_keys = scheme_keys.child(
            hard_key(SharedString::from(format!("s02-sch-{code}")), lbl, act, p, neu).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.set_color_scheme(code);
                    cx.notify();
                }),
            ),
        );
    }

    let tt_norm = ((app.turntable_scale_pct as f32 - 70.0) / 130.0).clamp(0.0, 1.0);
    let txt_norm = ((app.player_text_scale_pct as f32 - 75.0) / 75.0).clamp(0.0, 1.0);
    let lglow_norm = (app.lyric_glow_pct as f32 / 150.0).clamp(0.0, 1.0);
    let lblur_norm = (app.lyric_blur_pct as f32 / 100.0).clamp(0.0, 1.0);
    let lang_val = app.settings.language.trim().to_ascii_lowercase();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(11.0))
        .child(sec_heading("02", tr("sec_display", en), p))
        // UI Style
        .child(
            div()
                .min_h(px(38.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child(tr("ui_style", en)),
                        )
                        .child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .child(tr("ui_style_sub", en)),
                        ),
                )
                .child(
                    div().w(px(230.0)).flex_shrink_0().child(dropdown_bar(
                        app,
                        "set-uistyle",
                        "tune",
                        cur_style_lbl,
                        style_opts,
                        &app.settings.ui_style,
                        p,
                        neu,
                        |this, val| {
                            this.set_ui_style(&val);
                        },
                        cx,
                    )),
                ),
        )
        .child(hairline(p))
        // Theme
        .child(ledger_row(
            tr("theme", en),
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .child(
                    hard_key(
                        "s02-th-sys",
                        tr("system", en),
                        matches!(app.settings.theme, ThemeMode::System),
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.theme = ThemeMode::System;
                        this.save_settings();
                        cx.notify();
                    })),
                )
                .child(
                    hard_key(
                        "s02-th-dark",
                        "Hi-Fi Dark",
                        matches!(app.settings.theme, ThemeMode::Dark),
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.theme = ThemeMode::Dark;
                        this.save_settings();
                        cx.notify();
                    })),
                )
                .child(
                    hard_key(
                        "s02-th-light",
                        "Retro Sage",
                        matches!(app.settings.theme, ThemeMode::Light),
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.theme = ThemeMode::Light;
                        this.save_settings();
                        cx.notify();
                    })),
                ),
            p,
        ))
        .child(hairline(p))
        // Color scheme
        .child(ledger_row(tr("color_scheme", en), scheme_keys, p))
        .child(hairline(p))
        // UI scale (90% | 100% | 110% — 1:1 Gambar 2 & 3!)
        .child(ledger_row(
            if en { "UI scale" } else { "Skala UI" },
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children([90u32, 100, 110].into_iter().map(|sc| {
                    hard_key(
                        SharedString::from(format!("s02-uisc-{sc}")),
                        format!("{sc}%"),
                        app.settings.ui_scale_pct == sc,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings.ui_scale_pct = sc;
                        this.save_settings();
                        cx.notify();
                    }))
                })),
            p,
        ))
        .child(hairline(p))
        // Language (System | ID | EN — 1:1 Gambar 2 & 3!)
        .child(ledger_row(
            tr("language", en),
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    hard_key(
                        "s02-lang-sys",
                        tr("system", en),
                        lang_val.is_empty() || lang_val == "system",
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.language = "system".into();
                        this.save_settings();
                        cx.notify();
                    })),
                )
                .child(
                    hard_key("s02-lang-id", "ID", lang_val == "id", p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.settings.language = "id".into();
                            this.save_settings();
                            cx.notify();
                        },
                    )),
                )
                .child(
                    hard_key("s02-lang-en", "EN", lang_val == "en", p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.settings.language = "en".into();
                            this.save_settings();
                            cx.notify();
                        },
                    )),
                ),
            p,
        ))
        .child(hairline(p))
        // 2-Column 4-Toggle Grid (exact Gambar 2 & 3!)
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(2)
                .gap(px(18.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(ledger_toggle(
                            "s02-spin",
                            tr("vinyl_rotation", en),
                            app.settings.spin_disc,
                            false,
                            p,
                            neu,
                            cx.listener(|this, _, _, cx| {
                                this.settings.spin_disc = !this.settings.spin_disc;
                                this.save_settings();
                                cx.notify();
                            }),
                        ))
                        .child(hairline(p))
                        .child(ledger_toggle(
                            "s02-redm",
                            tr("reduce_motion", en),
                            app.settings.reduce_motion,
                            false,
                            p,
                            neu,
                            cx.listener(|this, _, _, cx| {
                                this.settings.reduce_motion = !this.settings.reduce_motion;
                                this.save_settings();
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(ledger_toggle(
                            "s02-aura",
                            if en { "Cover color aura" } else { "Aura warna sampul" },
                            app.settings.depth_aura,
                            true,
                            p,
                            neu,
                            cx.listener(|this, _, _, cx| {
                                this.settings.depth_aura = !this.settings.depth_aura;
                                this.save_settings();
                                cx.notify();
                            }),
                        ))
                        .child(hairline(p))
                        .child(ledger_toggle(
                            "s02-qpanel",
                            if en {
                                "Queue panel beside Browse"
                            } else {
                                "Panel antrean di samping Jelajah"
                            },
                            app.settings.browse_queue_inspector,
                            false,
                            p,
                            neu,
                            cx.listener(|this, _, _, cx| {
                                this.settings.browse_queue_inspector =
                                    !this.settings.browse_queue_inspector;
                                this.queue_drawer_open = this.settings.browse_queue_inspector;
                                this.save_settings();
                                cx.notify();
                            }),
                        )),
                ),
        )
        // Turntable size recessed scale card with interactive orange slider + white thumb (1:1 Gambar 3!)
        .child(render_scale_card(
            app,
            "s02-tt",
            tr("turntable_size", en),
            app.turntable_scale_pct,
            tt_norm,
            &[85, 100, 130, 160, 200],
            ActiveInput::TurntableScaleInput,
            SettingsDrag::TurntableScale,
            app.tt_slider_bounds.clone(),
            |this, pct| this.set_turntable_scale(pct),
            p,
            neu,
            cx,
        ))
        // Main Player text size recessed scale card with interactive orange slider + white thumb (1:1 Gambar 3!)
        .child(render_scale_card(
            app,
            "s02-txt",
            tr("player_text_size", en),
            app.player_text_scale_pct,
            txt_norm,
            &[85, 100, 115, 130],
            ActiveInput::PlayerTextScaleInput,
            SettingsDrag::PlayerTextScale,
            app.txt_slider_bounds.clone(),
            |this, pct| this.set_player_text_scale(pct),
            p,
            neu,
            cx,
        ))
        // Lyric glow intensity (0–150%)
        .child(render_scale_card(
            app,
            "s02-lglow",
            if en {
                "Lyric glow (0–150%)"
            } else {
                "Glow lirik (0–150%)"
            },
            app.lyric_glow_pct,
            lglow_norm,
            &[0, 50, 100, 150],
            ActiveInput::LyricGlowInput,
            SettingsDrag::LyricGlow,
            app.lglow_slider_bounds.clone(),
            |this, pct| this.set_lyric_glow(pct),
            p,
            neu,
            cx,
        ))
        // Inactive lyric soft-focus blur (0–100%)
        .child(render_scale_card(
            app,
            "s02-lblur",
            if en {
                "Inactive lyric blur (0–100%)"
            } else {
                "Blur lirik tidak aktif (0–100%)"
            },
            app.lyric_blur_pct,
            lblur_norm,
            &[0, 35, 60, 100],
            ActiveInput::LyricBlurInput,
            SettingsDrag::LyricBlur,
            app.lblur_slider_bounds.clone(),
            |this, pct| this.set_lyric_blur(pct),
            p,
            neu,
            cx,
        ))
        // Lyric glow sweep mode (Per word / Per letter)
        .child(
            div()
                .min_h(px(38.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child(if en {
                                    "Lyric glow style"
                                } else {
                                    "Efek glow lirik"
                                }),
                        )
                        .child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .child(if en {
                                    "Highlight sweep per word or letter"
                                } else {
                                    "Sapuan cahaya per kata atau per huruf"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            hard_key(
                                "s02-lglow-word",
                                if en { "Word" } else { "Per kata" },
                                app.settings.lyric_glow_mode != "char",
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_lyric_glow_mode("word");
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key(
                                "s02-lglow-char",
                                if en { "Letter" } else { "Per huruf" },
                                app.settings.lyric_glow_mode == "char",
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_lyric_glow_mode("char");
                                cx.notify();
                            })),
                        ),
                ),
        )
        // Lyric popup/lift animation mode (Off / Per word / Per letter)
        .child(
            div()
                .min_h(px(38.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child(if en {
                                    "Lyric popup lift"
                                } else {
                                    "Animasi angkat lirik"
                                }),
                        )
                        .child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .child(if en {
                                    "Lift motion as glow passes across"
                                } else {
                                    "Efek naik halus saat dilewati glow"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            hard_key(
                                "s02-llift-off",
                                if en { "Off" } else { "Mati" },
                                app.settings.lyric_lift_mode == "off",
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_lyric_lift_mode("off");
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key(
                                "s02-llift-word",
                                if en { "Word" } else { "Per kata" },
                                app.settings.lyric_lift_mode == "word",
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_lyric_lift_mode("word");
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key(
                                "s02-llift-char",
                                if en { "Letter" } else { "Per huruf" },
                                app.settings.lyric_lift_mode == "char",
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_lyric_lift_mode("char");
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key(
                                "s02-llift-wave",
                                if en { "Wave" } else { "Ombak" },
                                app.settings.lyric_lift_mode == "wave",
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_lyric_lift_mode("wave");
                                cx.notify();
                            })),
                        ),
                ),
        )
}

// ─── Section 03: Playback & DSP + Interactive 10-Band EQ (1:1 Gambar 3 & 4!) ────

fn render_sec_03_playback_dsp(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let preset_opts: Vec<(String, String)> = EQ_PRESETS
        .iter()
        .map(|(id, lbl, _)| (id.to_string(), lbl.to_string()))
        .collect();
    let cur_preset_lbl = if app.settings.eq_mode == "peq" {
        format!("PEQ: {}", app.settings.peq_profile_name)
    } else if app.settings.eq_preset.eq_ignore_ascii_case("custom") {
        "CUSTOM".into()
    } else {
        EQ_PRESETS
            .iter()
            .find(|(id, _, _)| id.eq_ignore_ascii_case(&app.settings.eq_preset))
            .map(|(_, l, _)| l.to_uppercase())
            .unwrap_or_else(|| "FLAT".into())
    };

    // 176px dark recessed 10-band EQ well — exact teal bars + amber 1k center bar, drag/click/scroll!
    let mut eq_cols = div()
        .relative()
        .w_full()
        .h(px(176.0))
        .px(px(12.0))
        .pt(px(14.0))
        .pb(px(10.0))
        .rounded(px(12.0))
        .bg(p.lowest)
        .border_1()
        .border_color(p.border_soft)
        .when(neu, |el| el.shadow(p.neu_recessed(px(4.5))))
        .grid()
        .grid_cols(10)
        .gap(px(6.0))
        // Subtle 0 dB center horizontal reference line
        .child(
            div()
                .absolute()
                .left(px(12.0))
                .right(px(12.0))
                .top(px(88.0))
                .h(px(1.0))
                .bg(p.border),
        );

    for (idx, lbl) in EQ_BAND_LABELS.iter().enumerate() {
        let val = app.settings.eq_bands[idx];
        let norm = ((val + 12.0) / 24.0).clamp(0.12, 1.0);
        let bcell = app.eq_band_bounds[idx].clone();
        let probe = canvas(
            move |bounds, _window, _cx| {
                bcell.set(bounds);
            },
            move |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let bar_col = if idx == 5 { p.accent } else { p.vault };
        let val_str = if val > 0.04 {
            format!("+{val:.1}")
        } else if val < -0.04 {
            format!("{val:.1}")
        } else {
            "0.0".to_string()
        };

        eq_cols = eq_cols.child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(4.0))
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(9.5))
                        .text_color(p.soft)
                        .child(val_str),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("eq-bar-col-{idx}")))
                        .relative()
                        .flex_1()
                        .w(px(28.0))
                        .flex()
                        .items_end()
                        .justify_center()
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                this.settings_drag = Some(SettingsDrag::EqBand(idx));
                                this.update_settings_drag(ev.position);
                                cx.stop_propagation();
                                cx.notify();
                            }),
                        )
                        .on_scroll(cx.listener(move |this, ev: &ScrollEvent, _, cx| {
                            let dy = f32::from(ev.delta.pixel_delta(px(16.0)).y);
                            let step = if dy > 0.0 { 0.5 } else { -0.5 };
                            this.settings.eq_enabled = true;
                            this.settings.eq_mode = "geq".into();
                            this.settings.eq_preset = "custom".into();
                            this.settings.eq_bands[idx] =
                                (this.settings.eq_bands[idx] + step).clamp(-12.0, 12.0);
                            this.apply_eq_settings();
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .child(probe)
                        .child(
                            div()
                                .w(px(12.0))
                                .h(gpui::relative(norm))
                                .rounded(px(4.0))
                                .bg(if app.settings.eq_enabled {
                                    bar_col
                                } else {
                                    bar_col.opacity(0.32)
                                }),
                        ),
                )
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(9.5))
                        .text_color(p.soft)
                        .child(*lbl),
                ),
        );
    }

    let bal_norm = ((app.settings.balance_lr_db + 6.0) / 12.0).clamp(0.0, 1.0);
    let bal_str = if app.settings.balance_lr_db > 0.04 {
        format!("+{:.1} dB", app.settings.balance_lr_db)
    } else {
        format!("{:.1} dB", app.settings.balance_lr_db)
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(11.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(sec_heading("03", tr("playback_section", en), p))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            hard_key("s03-geq", "GEQ", app.settings.eq_mode == "geq", p, neu)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings.eq_mode = "geq".into();
                                    this.apply_eq_settings();
                                    cx.notify();
                                })),
                        )
                        .child(
                            hard_key("s03-peq", "PEQ", app.settings.eq_mode == "peq", p, neu)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings.eq_mode = "peq".into();
                                    this.apply_eq_settings();
                                    cx.notify();
                                })),
                        )
                        .child(
                            console_toggle("s03-eq-en", app.settings.eq_enabled, false, p, neu)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings.eq_enabled = !this.settings.eq_enabled;
                                    this.apply_eq_settings();
                                    cx.notify();
                                })),
                        ),
                ),
        )
        // 2-col 4-toggle grid with hairlines inside each column (exact Gambar 3 & 4!)
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(2)
                .gap(px(18.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(ledger_toggle(
                            "s03-autolyr",
                            tr("auto_lyrics", en),
                            app.settings.auto_lyrics_enabled,
                            false,
                            p,
                            neu,
                            cx.listener(|this, _, _, cx| {
                                this.settings.auto_lyrics_enabled =
                                    !this.settings.auto_lyrics_enabled;
                                this.save_settings();
                                cx.notify();
                            }),
                        ))
                        .child(hairline(p))
                        .child(ledger_toggle(
                            "s03-bg",
                            "Background",
                            app.settings.background_playback,
                            true,
                            p,
                            neu,
                            cx.listener(|this, _, _, cx| {
                                this.settings.background_playback =
                                    !this.settings.background_playback;
                                this.save_settings();
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(ledger_toggle(
                            "s03-xfeed",
                            tr("crossfeed", en),
                            app.settings.crossfeed_enabled,
                            false,
                            p,
                            neu,
                            cx.listener(|this, _, _, cx| {
                                this.settings.crossfeed_enabled = !this.settings.crossfeed_enabled;
                                this.apply_eq_settings();
                                cx.notify();
                            }),
                        ))
                        .child(hairline(p))
                        .child(ledger_toggle(
                            "s03-respos",
                            tr("resume_pos", en),
                            app.settings.remember_track_position,
                            false,
                            p,
                            neu,
                            cx.listener(|this, _, _, cx| {
                                this.settings.remember_track_position =
                                    !this.settings.remember_track_position;
                                this.save_settings();
                                cx.notify();
                            }),
                        )),
                ),
        )
        .child(hairline(p))
        // Sleep timer (15 | 30 | End | Off — 1:1 Gambar 4!)
        .child(ledger_row(
            tr("sleep_timer", en),
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    hard_key("slp-15", "15", app.sleep_label == "15m", p, neu).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.set_sleep_timer(Some(15), false);
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    hard_key("slp-30", "30", app.sleep_label == "30m", p, neu).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.set_sleep_timer(Some(30), false);
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    hard_key(
                        "slp-end",
                        if en { "End" } else { "Akhir" },
                        app.sleep_end_of_track,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_sleep_timer(None, true);
                        cx.notify();
                    })),
                )
                .child(
                    hard_key("slp-off", tr("off", en), app.sleep_label.is_empty(), p, neu)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_sleep_timer(None, false);
                            cx.notify();
                        })),
                ),
            p,
        ))
        .child(eq_cols)
        // GEQ preset centered dropdown + Reset right (1:1 Gambar 4!)
        .child(
            div()
                .min_h(px(38.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .text_color(p.soft)
                        .child(if en { "GEQ preset" } else { "Preset GEQ" }),
                )
                .child(
                    div().flex_1().max_w(px(340.0)).child(dropdown_bar(
                        app,
                        "set-eq-preset",
                        "graphic_eq",
                        cur_preset_lbl,
                        preset_opts,
                        &app.settings.eq_preset,
                        p,
                        neu,
                        |this, code| {
                            if let Some((_, _, gains)) = EQ_PRESETS
                                .iter()
                                .find(|(id, _, _)| id.eq_ignore_ascii_case(&code))
                            {
                                this.settings.eq_preset = code.clone();
                                this.settings.eq_mode = "geq".into();
                                this.settings.eq_bands = *gains;
                                this.settings.eq_enabled = code != "flat";
                                this.apply_eq_settings();
                            }
                        },
                        cx,
                    )),
                )
                .child(
                    hard_key("s03-eq-reset", "Reset", false, p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.settings.eq_preset = "flat".into();
                            this.settings.eq_mode = "geq".into();
                            this.settings.eq_bands = [0.0; 10];
                            this.settings.eq_enabled = false;
                            this.apply_eq_settings();
                            cx.notify();
                        },
                    )),
                ),
        )
        .child(hairline(p))
        // Balance L/R + interactive horizontal slider (1:1 Gambar 4!)
        .child(
            div()
                .min_h(px(32.0))
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child("Balance L/R"),
                )
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(12.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .child(bal_str),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(
                    hard_key("bal-l", "L -0.5", false, p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.settings.balance_lr_db =
                                (this.settings.balance_lr_db - 0.5).max(-6.0);
                            this.apply_eq_settings();
                            cx.notify();
                        },
                    )),
                )
                .child(render_h_slider(
                    "s03-bal-slider",
                    bal_norm,
                    SettingsDrag::BalanceLr,
                    app.bal_slider_bounds.clone(),
                    p,
                    cx,
                ))
                .child(
                    hard_key(
                        "bal-0",
                        "0 dB",
                        app.settings.balance_lr_db.abs() < 0.05,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.balance_lr_db = 0.0;
                        this.apply_eq_settings();
                        cx.notify();
                    })),
                )
                .child(
                    hard_key("bal-r", "R +0.5", false, p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.settings.balance_lr_db =
                                (this.settings.balance_lr_db + 0.5).min(6.0);
                            this.apply_eq_settings();
                            cx.notify();
                        },
                    )),
                ),
        )
        .child(hairline(p))
        // Headphone crossfeed (Low | Med | High — 1:1 Gambar 4!)
        .child(ledger_row(
            if en {
                "Headphone crossfeed"
            } else {
                "Crossfeed headphone"
            },
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children([("Low", 0.20_f32), ("Med", 0.35), ("High", 0.60)].into_iter().map(
                    |(lbl, lvl)| {
                        let act = app.settings.crossfeed_enabled
                            && (app.settings.crossfeed_level - lvl).abs() < 0.1;
                        hard_key(
                            SharedString::from(format!("s03-xf-{lbl}")),
                            lbl,
                            act,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings.crossfeed_enabled = true;
                            this.settings.crossfeed_level = lvl;
                            this.apply_eq_settings();
                            cx.notify();
                        }))
                    },
                )),
            p,
        ))
        .child(hairline(p))
        // AutoEQ (.txt) + [Browse] [AutoEQ] [Save profile] (1:1 Gambar 4!)
        .child(
            div()
                .min_h(px(38.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div().flex_1().min_w_0().child(text_input_box(
                        app,
                        "s03-autoeq-in",
                        ActiveInput::AutoEqPath,
                        "AutoEQ (.txt)",
                        false,
                        p,
                        neu,
                        cx,
                    )),
                )
                .child(
                    hard_key(
                        "s03-autoeq-browse",
                        if en { "Browse" } else { "Pilih file" },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|_this, _, _, cx| {
                        let rx = cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: false,
                            prompt: Some("Pilih berkas AutoEQ (.txt)".into()),
                        });
                        cx.spawn(async move |weak, cx| {
                            if let Ok(Ok(Some(paths))) = rx.await {
                                if let Some(path) = paths.into_iter().next() {
                                    let _ = weak.update(cx, |app, cx| {
                                        app.autoeq_path = path.to_string_lossy().to_string();
                                        app.import_autoeq_file(path);
                                        cx.notify();
                                    });
                                }
                            }
                        })
                        .detach();
                    })),
                )
                .child(
                    hard_key("s03-autoeq-go", "AutoEQ", false, p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            let path_s = this.autoeq_path.trim().to_string();
                            if !path_s.is_empty() {
                                this.import_autoeq_file(PathBuf::from(path_s));
                                cx.notify();
                            }
                        },
                    )),
                )
                .child(
                    hard_key(
                        "s03-save-prof",
                        if en { "Save profile" } else { "Simpan profil" },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.save_output_profile();
                        cx.notify();
                    })),
                ),
        )
}

// ─── Section 04: Storage, Stream Cache & Pipeline (1:1 Gambar 5!) ───────────────

fn render_sec_04_storage(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let active_acct_id = app.account_id.clone();

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(11.0))
        .child(sec_heading("04", tr("sec_storage", en), p))
        .child(ledger_toggle(
            "s04-sc-en",
            if en {
                "Stream cache & prefetch"
            } else {
                "Cache stream & prefetch"
            },
            app.settings.stream_cache_enabled,
            true,
            p,
            neu,
            cx.listener(|this, _, _, cx| {
                this.settings.stream_cache_enabled = !this.settings.stream_cache_enabled;
                this.apply_audio_settings();
                cx.notify();
            }),
        ))
        .child(hairline(p))
        .child(ledger_row(
            if en {
                "Prefetch window"
            } else {
                "Jendela prefetch"
            },
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children([6u32, 10, 15].into_iter().map(|sec| {
                    hard_key(
                        SharedString::from(format!("s04-pf-{sec}")),
                        format!("{sec}s"),
                        app.settings.stream_prefetch_secs == sec,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings.stream_prefetch_secs = sec;
                        this.apply_audio_settings();
                        cx.notify();
                    }))
                })),
            p,
        ))
        .child(hairline(p))
        .child(ledger_row(
            if en { "Cache limit" } else { "Batas cache" },
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .children([(256u32, "256 MB"), (512, "512 MB"), (1024, "1 GB")].into_iter().map(
                    |(mb, lbl)| {
                        hard_key(
                            SharedString::from(format!("s04-mb-{mb}")),
                            lbl,
                            app.settings.stream_cache_max_mb == mb,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings.stream_cache_max_mb = mb;
                            this.apply_audio_settings();
                            cx.notify();
                        }))
                    },
                )),
            p,
        ))
        .child(hairline(p))
        // Stream cache inline mono + crimson Clear stream cache button (1:1 Gambar 5!)
        .child(
            div()
                .min_h(px(38.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(10.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child("Stream cache"),
                        )
                        .child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.5))
                                .text_color(p.soft)
                                .truncate()
                                .child(format!(
                                    "{:.1} MB / {} MB",
                                    app.stream_cache_mb, app.settings.stream_cache_max_mb
                                )),
                        ),
                )
                .child(
                    hard_key_destructive(
                        "s04-clear-sc",
                        if en {
                            "Clear stream cache"
                        } else {
                            "Bersihkan cache stream"
                        },
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        let _ = this.audio.clear_stream_cache();
                        this.stream_cache_mb = 0.0;
                        this.stream_cache_entries = 0;
                        this.show_toast(if this.is_english() {
                            "Stream cache cleared."
                        } else {
                            "Cache streaming dibersihkan."
                        });
                        cx.notify();
                    })),
                ),
        )
        .child(hairline(p))
        // Cache directory readonly mono bar (1:1 Gambar 5!)
        .child(
            div()
                .w_full()
                .h(px(36.0))
                .px(px(12.0))
                .rounded(px(10.0))
                .bg(p.lowest)
                .border_1()
                .border_color(p.border_soft)
                .when(neu, |el| el.shadow(p.neu_recessed(px(3.5))))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(icon("folder", px(14.0), p.soft))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .font_family(font_mono())
                        .text_size(px(11.5))
                        .text_color(p.ink)
                        .truncate()
                        .child(app.store.cache_dir_display()),
                ),
        )
        // Local downloads + [Clear] (red) + [Sign out] (1:1 Gambar 5!)
        .child(
            div()
                .min_h(px(38.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(10.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child(if en { "Local downloads" } else { "Unduhan lokal" }),
                        )
                        .child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.5))
                                .text_color(p.soft)
                                .truncate()
                                .child(format!(
                                    "{} {} · {}",
                                    app.cache_count,
                                    tr("files", en),
                                    format_bytes(app.cache_bytes)
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            hard_key_destructive(
                                "s04-clear-off",
                                if en { "Clear" } else { "Hapus" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_all_offline();
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key(
                                "s04-signout",
                                if en { "Sign out" } else { "Keluar" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.remove_account(&active_acct_id, cx);
                                cx.notify();
                            })),
                        ),
                ),
        )
}

// ─── Section 05: Local Crash Reports (Opt-in) ──────────────────────────────────

fn render_sec_05_crash(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let has_log = app.crash_last_log.as_ref().is_some_and(|s| !s.is_empty());
    let log_for_copy = app.crash_last_log.clone().unwrap_or_default();
    let mut section = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(sec_heading(
            "05",
            if en { "Crash Reports" } else { "Laporan Crash" },
            p,
        ))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child(if en {
                                    "Save crash logs locally"
                                } else {
                                    "Simpan log crash secara lokal"
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(p.soft)
                                .child(if en {
                                    "Opt-in only. Logs never leave your device unless you copy them."
                                } else {
                                    "Opt-in saja. Log tidak pernah dikirim otomatis ke jaringan."
                                }),
                        ),
                )
                .child(console_toggle("s05-crash-toggle", app.crash_enabled, false, p, neu).on_click(
                    cx.listener(|this, _, _, cx| {
                        this.set_crash_report_enabled(!this.crash_enabled);
                        cx.notify();
                    }),
                )),
        );

    if has_log {
        let preview: String = log_for_copy.lines().take(20).collect::<Vec<_>>().join("\n");
        let copy_payload = log_for_copy;
        section = section.child(
            surface_card(p, neu)
                .rounded(px(14.0))
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .id("s05-crash-preview")
                        .max_h(px(180.0))
                        .overflow_y_scroll()
                        .p(px(10.0))
                        .rounded(px(8.0))
                        .bg(p.lowest)
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .text_color(p.soft)
                        .child(preview),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            hard_key(
                                "s05-crash-copy",
                                if en { "Copy log" } else { "Salin log" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    copy_payload.clone(),
                                ));
                                this.show_toast(if en {
                                    "Crash log copied to clipboard."
                                } else {
                                    "Log crash disalin ke papan klip."
                                });
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key_destructive(
                                "s05-crash-clear",
                                if en { "Clear" } else { "Hapus" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_crash_log();
                                cx.notify();
                            })),
                        ),
                ),
        );
    } else {
        section = section.child(
            div()
                .text_size(px(12.0))
                .text_color(p.placeholder)
                .child(if en {
                    "No crash reports recorded on this device."
                } else {
                    "Belum ada laporan crash yang tersimpan di perangkat ini."
                }),
        );
    }
    section
}

// ─── Section 06: About ──────────────────────────────────────────────────────────

fn render_sec_06_about(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let row = |label: &'static str, val: &'static str, url: Option<&'static str>, id: &'static str| {
        div()
            .min_h(px(36.0))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(p.soft)
                    .child(label),
            )
            .child(if let Some(u) = url {
                div()
                    .id(id)
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.accent)
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.8))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.open_url(u);
                    }))
                    .child(val)
                    .into_any_element()
            } else {
                div()
                    .font_family(font_mono())
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(val)
                    .into_any_element()
            })
    };

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(sec_heading("06", if en { "About" } else { "Tentang" }, p))
        .child(
            surface_card(p, neu)
                .rounded(px(16.0))
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(row(
                    if en { "App Name" } else { "Nama Aplikasi" },
                    "BANKSAL Player",
                    None,
                    "s06-app",
                ))
                .child(hairline(p))
                .child(row(
                    if en { "Maintainer" } else { "Pengelola" },
                    "efzynx",
                    Some("https://github.com/efzynx"),
                    "s06-maintainer",
                ))
                .child(hairline(p))
                .child(row(
                    if en { "Version" } else { "Versi" },
                    env!("CARGO_PKG_VERSION"),
                    None,
                    "s06-version",
                ))
                .child(hairline(p))
                .child(row(
                    if en { "Repository" } else { "Repositori" },
                    "github.com/efzynx/banksal-player",
                    Some("https://github.com/efzynx/banksal-player"),
                    "s06-repo",
                ))
                .child(hairline(p))
                .child(row(
                    if en { "Official Web" } else { "Web Resmi" },
                    "banksal.my.id",
                    Some("https://banksal.my.id"),
                    "s06-web",
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.soft)
                        .child(if en {
                            "SUPPORT & DONATE"
                        } else {
                            "DUKUNG & DONASI"
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            hard_key("s06-donate-qris", "QRIS Direct", true, p, neu).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.open_billing();
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            hard_key("s06-donate-saweria", "Saweria", false, p, neu).on_click(
                                cx.listener(|_, _, _, cx| {
                                    cx.open_url("https://saweria.co/efzynx");
                                }),
                            ),
                        )
                        .child(
                            hard_key("s06-donate-kofi", "Ko-fi", false, p, neu).on_click(
                                cx.listener(|_, _, _, cx| {
                                    cx.open_url("https://ko-fi.com/efzynx");
                                }),
                            ),
                        )
                        .child(
                            hard_key("s06-donate-trakteer", "Trakteer", false, p, neu).on_click(
                                cx.listener(|_, _, _, cx| {
                                    cx.open_url("https://trakteer.id/efzyn");
                                }),
                            ),
                        ),
                ),
        )
        .child(render_sec_06_updates_and_guide(app, p, neu, cx))
}

fn render_sec_06_updates_and_guide(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let cur_ch = banksal_core::updater::UpdateChannel::parse(&app.settings.update_channel);
    let is_beta = cur_ch == banksal_core::updater::UpdateChannel::Beta;
    let status_text = match app.update_check_result.as_ref() {
        None => if en {
            "Not checked yet."
        } else {
            "Belum pernah dicek."
        }
        .to_string(),
        Some(res) => match res.status {
            banksal_core::updater::UpdateCheckStatus::UpToDate => if en {
                format!("Up to date ({})", res.channel.as_str())
            } else {
                format!("Sudah versi terbaru ({})", res.channel.as_str())
            },
            banksal_core::updater::UpdateCheckStatus::UpdateAvailable => {
                let tag = res
                    .release
                    .as_ref()
                    .map(|r| r.tag_name.as_str())
                    .unwrap_or("");
                if en {
                    format!("Update available: {tag}")
                } else {
                    format!("Pembaruan tersedia: {tag}")
                }
            }
            banksal_core::updater::UpdateCheckStatus::InstalledNewerThanChannel => if en {
                "Installed build is newer than the latest release in this channel.".into()
            } else {
                "Versi terpasang lebih baru dari rilis terbaru di channel ini.".into()
            },
            banksal_core::updater::UpdateCheckStatus::AssetUnavailable => if en {
                "Release found, but matching installer or minisign signature is missing.".into()
            } else {
                "Rilis ditemukan, namun paket installer atau tanda tangan minisign belum lengkap.".into()
            },
            banksal_core::updater::UpdateCheckStatus::RateLimited => if en {
                "GitHub API rate limit reached. Showing cached info.".into()
            } else {
                "Batas API GitHub tercapai. Menampilkan data cache.".into()
            },
            banksal_core::updater::UpdateCheckStatus::Error => {
                format!("Error: {}", res.message)
            }
        },
    };
    let can_download = app.update_check_result.as_ref().is_some_and(|r| {
        r.status == banksal_core::updater::UpdateCheckStatus::UpdateAvailable
            && r.release.as_ref().is_some_and(|rel| {
                rel.tag_name != app.settings.skipped_update_tag && rel.asset.is_some()
            })
    });
    let sig_missing = app
        .update_check_result
        .as_ref()
        .is_some_and(|r| !r.signature_ready);
    let progress_line = if app.update_downloading {
        let pct = if app.update_progress.total_bytes > 0 {
            ((app.update_progress.downloaded_bytes as f64 / app.update_progress.total_bytes as f64)
                * 100.0)
                .clamp(0.0, 100.0) as u32
        } else {
            0
        };
        Some(format!(
            "{:?} · {}% ({} / {})",
            app.update_progress.stage,
            pct,
            format_bytes(app.update_progress.downloaded_bytes.min(i64::MAX as u64) as i64),
            format_bytes(app.update_progress.total_bytes.min(i64::MAX as u64) as i64)
        ))
    } else {
        None
    };

    div()
        .pt(px(8.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            surface_card(p, neu)
                .rounded(px(16.0))
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .child(if en {
                                            "Software Updates"
                                        } else {
                                            "Pembaruan Aplikasi"
                                        }),
                                )
                                .child(
                                    div()
                                        .font_family(font_mono())
                                        .text_size(px(11.0))
                                        .text_color(p.soft)
                                        .child(format!(
                                            "{} · {}",
                                            app.install_kind.label(),
                                            status_text
                                        )),
                                ),
                        )
                        .child(
                            hard_key(
                                "s06-upd-check",
                                if app.update_checking {
                                    if en { "Checking…" } else { "Mengecek…" }
                                } else if en {
                                    "Check now"
                                } else {
                                    "Cek sekarang"
                                },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.check_for_updates(true, cx);
                            })),
                        ),
                )
                .child(hairline(p))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(p.soft)
                                .child(if en {
                                    "Release Channel (strictly separated)"
                                } else {
                                    "Channel Rilis (terpisah ketat)"
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(
                                    hard_key("s06-ch-stable", "Stable", !is_beta, p, neu)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.request_update_channel(
                                                banksal_core::updater::UpdateChannel::Stable,
                                                cx,
                                            );
                                        })),
                                )
                                .child(
                                    hard_key("s06-ch-beta", "Beta", is_beta, p, neu).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.request_update_channel(
                                                banksal_core::updater::UpdateChannel::Beta,
                                                cx,
                                            );
                                        }),
                                    ),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(p.soft)
                                .child(if en {
                                    "Check automatically on startup"
                                } else {
                                    "Cek otomatis saat aplikasi dibuka"
                                }),
                        )
                        .child(
                            console_toggle(
                                "s06-upd-auto",
                                app.settings.auto_check_updates,
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.auto_check_updates =
                                    !this.settings.auto_check_updates;
                                this.save_settings();
                                cx.notify();
                            })),
                        ),
                )
                .when(sig_missing, |el| {
                    el.child(
                        div()
                            .font_family(font_mono())
                            .text_size(px(11.0))
                            .text_color(p.warning)
                            .child(if en {
                                "minisign release public key is not yet embedded in this build; in-app install stays fail-closed until configured."
                            } else {
                                "Public key minisign belum ditanam pada build ini; install otomatis ditahan (fail-closed) sampai dikonfigurasi."
                            }),
                    )
                })
                .when_some(progress_line, |el, line| {
                    el.child(
                        div()
                            .font_family(font_mono())
                            .text_size(px(11.0))
                            .text_color(p.accent)
                            .child(line),
                    )
                })
                .when_some(app.update_pkg_command.clone(), |el, cmd| {
                    el.child(
                        div()
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(p.low)
                            .border_1()
                            .border_color(p.border_soft)
                            .font_family(font_mono())
                            .text_size(px(11.0))
                            .text_color(p.ink)
                            .child(cmd),
                    )
                })
                .when(can_download || app.update_downloading, |el| {
                    let dl_row = if app.update_downloading {
                        hard_key_destructive(
                            "s06-upd-cancel",
                            if en { "Cancel" } else { "Batal" },
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cancel_update_download(cx);
                        }))
                        .into_any_element()
                    } else {
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(8.0))
                            .child(
                                hard_key(
                                    "s06-upd-install",
                                    if en {
                                        "Download, Verify & Install"
                                    } else {
                                        "Unduh, Verifikasi & Pasang"
                                    },
                                    true,
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.start_update_download_and_install(cx);
                                })),
                            )
                            .child(
                                hard_key(
                                    "s06-upd-skip",
                                    if en { "Skip version" } else { "Lewati versi" },
                                    false,
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.skip_current_update_tag(cx);
                                })),
                            )
                            .into_any_element()
                    };
                    el.child(dl_row)
                }),
        )
        .child(
            surface_card(p, neu)
                .rounded(px(16.0))
                .p(px(18.0))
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
                                .text_size(px(13.0))
                                .text_color(p.ink)
                                .child(if en {
                                    "Server announcement OS notifications"
                                } else {
                                    "Notifikasi OS pengumuman server"
                                }),
                        )
                        .child(
                            console_toggle(
                                "s06-ann-notif",
                                app.settings.announcement_notifications_enabled,
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.announcement_notifications_enabled =
                                    !this.settings.announcement_notifications_enabled;
                                this.save_settings();
                                cx.notify();
                            })),
                        ),
                )
                .child(hairline(p))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            hard_key(
                                "s06-open-inbox",
                                if en {
                                    "Open Announcements"
                                } else {
                                    "Buka Pengumuman"
                                },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_announcements(cx);
                            })),
                        )
                        .child(
                            hard_key(
                                "s06-replay-guide",
                                if en {
                                    "Replay Welcome & Guide"
                                } else {
                                    "Ulangi Panduan Awal"
                                },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.replay_welcome_and_guides(cx);
                            })),
                        ),
                ),
        )
}

// ─── Right Column Panel 1: Analog Vault Instrument Gauge (1:1 Gambar 2–5!) ──────

fn render_vault_instrument_panel(app: &BanksalApp, p: &Palette, neu: bool) -> Div {
    let en = app.is_english();
    let is_unlimited = app.is_owner() || app.vault_quota.quota_unlimited;
    let ratio = if !is_unlimited && app.vault_quota.quota_bytes > 0 {
        (app.vault_quota.used_bytes as f32 / app.vault_quota.quota_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let pct = (ratio * 100.0).round() as u32;
    let used_gb = app.vault_quota.used_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let total_gb = app.vault_quota.quota_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let readout = if is_unlimited {
        format!(
            "{} / {}",
            format_bytes(app.vault_quota.used_bytes),
            if en { "Unlimited" } else { "Tanpa batas" }
        )
    } else if total_gb >= 1.0 {
        format!("{used_gb:.2} / {total_gb:.2} GB · {pct}%")
    } else {
        format!(
            "{} / {} · {pct}%",
            format_bytes(app.vault_quota.used_bytes),
            format_bytes(app.vault_quota.quota_bytes)
        )
    };

    let p_copy = *p;
    let gauge_canvas = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let x0 = bounds.origin.x + px(4.0);
            let w = (bounds.size.width - px(8.0)).max(px(10.0));
            let y_top = bounds.origin.y + px(4.0);

            // 11 calibration ticks at top (major 16px at 0, 50, 100; minor 10px)
            for i in 0..=10 {
                let frac = i as f32 / 10.0;
                let tx = x0 + w * frac;
                let major = i % 5 == 0;
                let th = if major { px(16.0) } else { px(10.0) };
                let mut tk = PathBuilder::stroke(px(1.5));
                tk.move_to(point(tx, y_top));
                tk.line_to(point(tx, y_top + th));
                if let Ok(path) = tk.build() {
                    window.paint_path(path, p_copy.border_solid);
                }
            }

            // Horizontal bar track + fill
            let track_y = bounds.origin.y + bounds.size.height - px(28.0);
            let mut trk = PathBuilder::stroke(px(10.0));
            trk.move_to(point(x0, track_y));
            trk.line_to(point(x0 + w, track_y));
            if let Ok(path) = trk.build() {
                window.paint_path(path, p_copy.base);
            }
            if ratio > 0.005 {
                let mut fl = PathBuilder::stroke(px(10.0));
                fl.move_to(point(x0, track_y));
                fl.line_to(point(x0 + w * ratio, track_y));
                if let Ok(path) = fl.build() {
                    window.paint_path(path, p_copy.vault);
                }
            }

            // Vertical amber needle stem (42px) + glowing circular cap (10px) at ratio!
            let nx = x0 + w * ratio;
            let mut stem = PathBuilder::stroke(px(2.0));
            stem.move_to(point(nx, track_y - px(42.0)));
            stem.line_to(point(nx, track_y));
            if let Ok(path) = stem.build() {
                window.paint_path(path, p_copy.accent);
            }
            paint_circle_fill(window, nx, track_y, px(5.0), p_copy.accent);
        },
    )
    .w_full()
    .h(px(100.0));

    surface_card(p, neu)
        .w_full()
        .rounded(px(20.0))
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child("Vault"),
                )
                .child(
                    div()
                        .size(px(7.0))
                        .rounded(px(999.0))
                        .bg(p.vault)
                        .shadow(vec![BoxShadow {
                            color: p.vault.opacity(0.65),
                            offset: point(px(0.0), px(0.0)),
                            blur_radius: px(8.0),
                            spread_radius: px(1.0),
                            inset: false,
                        }]),
                ),
        )
        .child(
            div()
                .w_full()
                .h(px(146.0))
                .rounded(px(12.0))
                .bg(p.lowest)
                .border_1()
                .border_color(p.border_soft)
                .when(neu, |el| el.shadow(p.neu_recessed(px(4.5))))
                .px(px(14.0))
                .pt(px(14.0))
                .pb(px(12.0))
                .flex()
                .flex_col()
                .justify_between()
                .child(gauge_canvas)
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .font_family(font_mono())
                        .text_size(px(10.5))
                        .text_color(p.placeholder)
                        .child("0")
                        .child("100"),
                ),
        )
        .child(
            div()
                .font_family(font_mono())
                .text_size(px(12.0))
                .text_color(p.ink)
                .child(readout),
        )
}

// ─── Right Column Panel 2: Analog Power · Bass Watt Meter (1:1 Gambar 2–5!) ─────

fn render_power_bass_meter(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> gpui::Stateful<Div> {
    let watt = app.smooth_watt.clamp(0.0, 250.0);
    let vrms = (watt * 8.0).sqrt();
    let bass_db = app.smooth_bass_db;
    let norm = (watt / 250.0).clamp(0.0, 1.0);
    let hot = watt > 120.0;
    let p_copy = *p;

    let dial = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let w = bounds.size.width;
            let h = bounds.size.height;
            let cx_pt = bounds.origin.x + w * 0.5;
            let cy_pt = bounds.origin.y + h * 0.98;
            let r = (w * 0.42).min(h * 0.78);

            let start_rad = (-52.0_f32 - 90.0) * PI / 180.0;
            let hot_rad = (18.0_f32 - 90.0) * PI / 180.0;
            let end_rad = (52.0_f32 - 90.0) * PI / 180.0;

            paint_arc_stroke(window, cx_pt, cy_pt, r, start_rad, hot_rad, px(2.0), p_copy.border_solid);
            paint_arc_stroke(window, cx_pt, cy_pt, r, hot_rad, end_rad, px(2.6), p_copy.error.opacity(0.85));

            for &(deg, is_hot, major) in &[
                (-52.0_f32, false, true),
                (-36.0, false, false),
                (-20.0, false, true),
                (-2.0, false, true),
                (18.0, false, true),
                (36.0, true, true),
                (52.0, true, true),
            ] {
                let rad = (deg - 90.0) * PI / 180.0;
                let inner = r;
                let outer = r + px(if major { 8.0 } else { 4.5 });
                let mut tick = PathBuilder::stroke(px(if major { 1.6 } else { 1.0 }));
                tick.move_to(point(cx_pt + inner * rad.cos(), cy_pt + inner * rad.sin()));
                tick.line_to(point(cx_pt + outer * rad.cos(), cy_pt + outer * rad.sin()));
                if let Ok(path) = tick.build() {
                    window.paint_path(
                        path,
                        if is_hot {
                            p_copy.error
                        } else {
                            p_copy.soft.opacity(if major { 0.85 } else { 0.45 })
                        },
                    );
                }
            }

            let needle_rad = start_rad + (end_rad - start_rad) * norm;
            let tip_x = cx_pt + (r + px(5.0)) * needle_rad.cos();
            let tip_y = cy_pt + (r + px(5.0)) * needle_rad.sin();
            let mut needle = PathBuilder::stroke(px(2.2));
            needle.move_to(point(cx_pt, cy_pt));
            needle.line_to(point(tip_x, tip_y));
            if let Ok(path) = needle.build() {
                window.paint_path(path, if hot { p_copy.error } else { p_copy.accent });
            }
            paint_circle_fill(window, cx_pt, cy_pt, px(7.5), p_copy.high);
            paint_circle_stroke(window, cx_pt, cy_pt, px(7.5), px(1.5), p_copy.border_solid);
            paint_circle_fill(window, cx_pt, cy_pt, px(3.0), p_copy.accent);
        },
    )
    .w_full()
    .h(px(118.0));

    surface_card(p, neu)
        .id("console-power-meter")
        .w_full()
        .rounded(px(20.0))
        .p(px(16.0))
        .cursor_pointer()
        .hover(|s| s.border_color(p.accent_border))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .on_click(cx.listener(|this, _, _, cx| {
            this.live_pipeline_modal_open = true;
            cx.notify();
        }))
        .child(
            div()
                .flex()
                .items_baseline()
                .justify_between()
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.soft)
                        .child("POWER · BASS"),
                )
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(13.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if hot { p.error } else { p.accent })
                        .child(if watt >= 10.0 {
                            format!("{watt:.0} W")
                        } else {
                            format!("{watt:.1} W")
                        }),
                ),
        )
        .child(
            div()
                .relative()
                .w_full()
                .h(px(118.0))
                .rounded(px(14.0))
                .bg(p.lowest)
                .border_1()
                .border_color(p.border_soft)
                .when(neu, |el| el.shadow(p.neu_recessed(px(4.5))))
                .overflow_hidden()
                .child(dial)
                // Scale markings matching Gambar 2–5 (`5`, `25`, `80`, `160`, `250`)
                .child(
                    div()
                        .absolute()
                        .left(px(0.0))
                        .right(px(0.0))
                        .top(px(36.0))
                        .flex()
                        .justify_center()
                        .gap(px(18.0))
                        .font_family(font_mono())
                        .text_size(px(8.5))
                        .child(div().pt(px(8.0)).text_color(p.placeholder).child("5"))
                        .child(div().text_color(p.placeholder).child("25"))
                        .child(div().text_color(p.placeholder).child("80"))
                        .child(div().pt(px(8.0)).text_color(p.error).child("160")),
                )
                .child(
                    div()
                        .absolute()
                        .right(px(18.0))
                        .top(px(62.0))
                        .font_family(font_mono())
                        .text_size(px(8.5))
                        .text_color(p.error)
                        .child("250"),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom(px(8.0))
                        .flex()
                        .justify_center()
                        .font_family(font_mono())
                        .text_size(px(8.5))
                        .text_color(p.placeholder)
                        .child("WATTS · 8Ω"),
                ),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .font_family(font_mono())
                .text_size(px(10.5))
                .text_color(p.soft)
                .child(format!("{vrms:.1} Vrms"))
                .child(if app.is_playing() && bass_db > -90.0 {
                    format!("BASS {bass_db:.1} dB")
                } else {
                    "BASS −∞ dB".into()
                }),
        )
}

// ─── Reusable Settings Building Blocks (1:1 SettingsView.svelte) ────────────────

#[allow(clippy::too_many_arguments)]
fn render_scale_card(
    app: &BanksalApp,
    prefix: &'static str,
    title: &'static str,
    value_pct: u32,
    norm: f32,
    presets: &'static [u32],
    input_field: ActiveInput,
    drag_kind: SettingsDrag,
    bounds_cell: Rc<Cell<Bounds<Pixels>>>,
    on_preset: impl Fn(&mut BanksalApp, u32) + Copy + 'static,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let mut box_el = div()
        .w_full()
        .px(px(14.0))
        .py(px(12.0))
        .rounded(px(12.0))
        .bg(p.low)
        .border_1()
        .border_color(p.border_soft)
        .flex()
        .flex_col()
        .gap(px(10.0));
    if neu {
        box_el = box_el.shadow(p.neu_recessed(px(3.5)));
    }
    box_el
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(title),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .children(presets.iter().copied().map(|pct| {
                            hard_key(
                                SharedString::from(format!("{prefix}-{pct}")),
                                format!("{pct}%"),
                                value_pct == pct,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                on_preset(this, pct);
                                cx.notify();
                            }))
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(render_h_slider(
                    SharedString::from(format!("{prefix}-slider")),
                    norm,
                    drag_kind,
                    bounds_cell,
                    p,
                    cx,
                ))
                .child(
                    div()
                        .w(px(78.0))
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div().flex_1().min_w_0().child(
                                text_input_box(
                                    app,
                                    SharedString::from(format!("{prefix}-custom")),
                                    input_field,
                                    "100",
                                    false,
                                    p,
                                    neu,
                                    cx,
                                )
                                .h(px(34.0))
                                .px(px(10.0))
                                .rounded(px(10.0)),
                            ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .font_family(font_mono())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.soft)
                                .child("%"),
                        ),
                ),
        )
}

/// Interactive Horizontal Orange Slider with crisp 14px White Circular Thumb (1:1 Gambar 3 & 4!)
fn render_h_slider(
    id: impl Into<gpui::ElementId>,
    norm: f32,
    drag_kind: SettingsDrag,
    bounds_cell: Rc<Cell<Bounds<Pixels>>>,
    p: &Palette,
    cx: &mut Context<BanksalApp>,
) -> gpui::Stateful<Div> {
    let clamped = norm.clamp(0.0, 1.0);
    let p_copy = *p;
    let bar_canvas = canvas(
        move |bounds, _window, _cx| {
            bounds_cell.set(bounds);
        },
        move |bounds, _, window, _cx| {
            let cy = bounds.origin.y + bounds.size.height * 0.5;
            let x0 = bounds.origin.x + px(7.0);
            let track_w = (bounds.size.width - px(14.0)).max(px(10.0));
            let thumb_x = x0 + track_w * clamped;

            let mut bg_line = PathBuilder::stroke(px(4.5));
            bg_line.move_to(point(x0, cy));
            bg_line.line_to(point(x0 + track_w, cy));
            if let Ok(path) = bg_line.build() {
                window.paint_path(path, p_copy.border_solid);
            }

            if clamped > 0.005 {
                let mut fill_line = PathBuilder::stroke(px(4.5));
                fill_line.move_to(point(x0, cy));
                fill_line.line_to(point(thumb_x, cy));
                if let Ok(path) = fill_line.build() {
                    window.paint_path(path, p_copy.accent);
                }
            }

            // Crisp white circular thumb matching HTML range input in Gambar 3 & 4
            paint_circle_fill(window, thumb_x, cy, px(7.2), rgba(0xffffffff).into());
            paint_circle_stroke(window, thumb_x, cy, px(7.2), px(1.0), p_copy.border);
        },
    )
    .w_full()
    .h(px(22.0));

    div()
        .id(id)
        .flex_1()
        .h(px(22.0))
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                this.settings_drag = Some(drag_kind);
                this.update_settings_drag(ev.position);
                cx.stop_propagation();
                cx.notify();
            }),
        )
        .child(bar_canvas)
}

fn sec_heading(num: &'static str, title: &'static str, p: &Palette) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .min_w(px(24.0))
                .font_family(font_mono())
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.accent)
                .child(num),
        )
        .child(
            div()
                .text_size(px(20.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.ink)
                .child(title),
        )
}

fn ledger_row(label: &'static str, right: Div, p: &Palette) -> Div {
    div()
        .min_h(px(38.0))
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(label),
        )
        .child(right)
}

fn ledger_toggle(
    id: &'static str,
    label: &'static str,
    checked: bool,
    vault_tone: bool,
    p: &Palette,
    neu: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> Div {
    div()
        .min_h(px(38.0))
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(label),
        )
        .child(console_toggle(id, checked, vault_tone, p, neu).on_click(on_click))
}

fn detent_box(
    label: &'static str,
    dropdown: Div,
    total_steps: usize,
    active_step: usize,
    vault_tone: bool,
    p: &Palette,
    neu: bool,
) -> Div {
    let mut steps = div().w_full().flex().items_center().gap(px(6.0));
    let lit_col = if vault_tone { p.vault } else { p.accent };
    for step in 0..total_steps {
        steps = steps.child(
            div()
                .flex_1()
                .h(px(5.0))
                .rounded(px(3.0))
                .bg(if step == active_step {
                    lit_col
                } else {
                    p.border_solid
                }),
        );
    }

    let mut d = div()
        .px(px(12.0))
        .py(px(10.0))
        .rounded(px(10.0))
        .bg(p.low)
        .border_1()
        .border_color(p.border_soft)
        .flex()
        .flex_col()
        .gap(px(9.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .text_color(p.soft)
                        .child(label),
                )
                .child(dropdown),
        )
        .child(steps);
    if neu {
        d = d.shadow(p.neu_recessed(px(3.5)));
    }
    d
}

fn corner_screw(p: &Palette) -> Div {
    div()
        .absolute()
        .size(px(4.0))
        .rounded(px(999.0))
        .bg(p.border_solid)
}
