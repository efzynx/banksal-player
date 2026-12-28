use std::f32::consts::PI;

use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, deferred, div, point, px, rgba, size, AnyElement, Bounds, BoxShadow, Context, Corners,
    Div, FontWeight, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    PathBuilder, ScrollEvent, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    badge_pill, cover_box, equalizer_bars, icon_btn, primary_btn, quality_badge, surface_card,
    text_input_box,
};
use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{find_active_lyric_index, format_ms, ActiveInput, BanksalApp, Route};
use crate::theme::{font_mono, Palette};
use unicode_segmentation::UnicodeSegmentation;

fn requires_word_shaping(word: &str) -> bool {
    word.chars().any(|ch| {
        let c = ch as u32;
        matches!(
            c,
            0x0600..=0x074F // Arabic, Syriac
                | 0x0750..=0x077F // Arabic Supplement
                | 0x08A0..=0x08FF // Arabic Extended-A
                | 0x0900..=0x0DFF // Indic & Sinhala
                | 0x0E00..=0x0EFF // Thai & Lao
                | 0x1000..=0x109F // Myanmar
                | 0x1780..=0x17FF // Khmer
                | 0xFB50..=0xFDFF // Arabic Presentation Forms-A
                | 0xFE70..=0xFEFF // Arabic Presentation Forms-B
        )
    })
}

pub fn render_player(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let back_label = app.player_return_route.label(en);
    let cur = app.current_track().cloned();
    let playing = app.is_playing();
    let buffering = app.is_buffering();
    let tick = app.tick_counter;
    let dur = app.effective_duration_ms();
    let pos = app.smooth_pos_ms.max(0.0) as u64;
    let progress = if dur > 0 {
        (pos as f32 / dur as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let tt_scale = (app.turntable_scale_pct.clamp(70, 200) as f32) / 100.0;
    let txt_scale = (app.player_text_scale_pct.clamp(75, 150) as f32) / 100.0;
    let win_w = app.viewport_w;
    let win_h = app.viewport_h;
    let stage_h = (win_h - 120.0).max(380.0);
    // Reserve arc (~0.507*diam) + pivot clearance so 200% fills vertically without clipping.
    let max_by_h = ((stage_h - 40.0) / 1.04).max(220.0);
    let max_by_w = (win_w * 0.50 - 24.0).max(260.0) / 0.59;
    let base_diam = (stage_h * 0.48).max(240.0).min(win_w * 0.34);
    let platter_diam = (base_diam * tt_scale)
        .min(max_by_h)
        .min(max_by_w)
        .clamp(220.0, 1400.0);
    let r_platter_f = platter_diam * 0.485;
    let r_vinyl_f = (r_platter_f - (platter_diam * 0.026).clamp(10.0, 18.0)).max(80.0);
    let arc_r_f = r_platter_f + (platter_diam * 0.022).clamp(9.0, 14.0);
    let center_x_f = platter_diam * 0.06;
    let visible_w = center_x_f + arc_r_f + 34.0;
    let label_size = (r_vinyl_f * 2.0 * 0.34).clamp(96.0, 240.0);
    let spin_angle = app.spin_angle_rad;
    let arm_angle = app.tonearm_angle_rad;
    let spin_visual = app.settings.spin_disc && !app.settings.reduce_motion;

    let Some(track) = cur else {
        return div()
            .w_full()
            .h_full()
            .p(px(28.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                div()
                    .id("p-empty-back")
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let back = this.player_return_route;
                        this.navigate(back);
                        cx.notify();
                    }))
                    .child(icon_btn("pe-back-ic", "chevron_left", 36.0, false, p, neu))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.soft)
                            .child(back_label),
                    ),
            )
            .child(
                surface_card(p, neu)
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(p.soft)
                    .child(tr("no_track_playing", en)),
            )
            .into_any_element();
    };

    let cover = app.request_cover(&track.cover_hash);
    if app.turntable_rotated_img.is_none() && cover.is_some() {
        app.refresh_turntable_disc_image(cx);
    }
    let rotated_cover = app.turntable_rotated_img.clone();
    let has_rotated_cover = rotated_cover.is_some();
    let cover_mini = cover.clone();
    let is_fav = app.favorite_ids.contains(&track.id);
    let is_cached = app.cached_ids.contains(&track.id);
    let dl_denial = app.download_denial(&track);
    let can_dl = dl_denial == crate::state::DownloadDenial::Allowed;
    let cur_num = app
        .queue_index
        .map(|i| format!("{}.", i + 1))
        .unwrap_or_default();
    let depth_aura = app.settings.depth_aura;
    let p_copy = *p;
    let seek_bounds_cell = app.seek_arc_bounds.clone();
    let seek_center_cell = app.seek_arc_center.clone();

    // ─── LEFT HALF-BLEED TURNTABLE STAGE (Spinning Cover + Realistic Tonearm Park/Play!) ───
    let turntable_canvas = canvas(
        move |bounds, _window, _cx| {
            seek_bounds_cell.set(bounds);
            let cx_abs = f32::from(bounds.origin.x) + center_x_f;
            let cy_abs = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.50;
            seek_center_cell.set((cx_abs, cy_abs));
        },
        move |bounds, _, window, _cx| {
            let cx_pt = bounds.origin.x + px(center_x_f);
            let cy_pt = bounds.origin.y + bounds.size.height * 0.50;
            let r_platter = px(r_platter_f);
            let r_vinyl = px(r_vinyl_f);

            // 1. Platter outer matte bezel & dark vinyl disc
            paint_circle_fill(window, cx_pt, cy_pt, r_platter, p_copy.low);
            paint_circle_stroke(window, cx_pt, cy_pt, r_platter, px(1.2), p_copy.border);
            paint_circle_fill(window, cx_pt, cy_pt, r_vinyl, p_copy.vinyl_disc);
            paint_circle_stroke(window, cx_pt, cy_pt, r_vinyl, px(1.0), p_copy.vinyl_rim);

            // 2. 4 crisp concentric micro-grooves + subtle monochrome specular sheen rotating with disc
            for k in [0.84_f32, 0.68, 0.52, 0.38] {
                paint_circle_stroke(
                    window,
                    cx_pt,
                    cy_pt,
                    r_vinyl * k,
                    px(1.0),
                    p_copy.vinyl_groove,
                );
            }
            if spin_visual {
                let sheen_col = p_copy.ink.opacity(if p_copy.is_dark { 0.045 } else { 0.07 });
                for &(r_mul, a_off) in &[(0.76_f32, 0.0_f32), (0.60, PI)] {
                    let s0 = spin_angle + a_off;
                    paint_arc_stroke(
                        window,
                        cx_pt,
                        cy_pt,
                        r_vinyl * r_mul,
                        s0,
                        s0 + 0.48,
                        px(2.0),
                        sheen_col,
                    );
                }
            }

            // 3. Rotating circular album art label painted directly on GPU + center vinyl spindle
            let lbl_half = label_size * 0.5;
            if let Some(ref rot_img) = rotated_cover {
                let lbl_bounds = Bounds {
                    origin: point(cx_pt - px(lbl_half), cy_pt - px(lbl_half)),
                    size: size(px(label_size), px(label_size)),
                };
                let _ = window.paint_image(
                    lbl_bounds,
                    lbl_bounds,
                    Corners::all(px(lbl_half)),
                    rot_img.clone(),
                    0,
                    false,
                );
                paint_circle_stroke(window, cx_pt, cy_pt, px(lbl_half), px(2.0), p_copy.border_solid);
            }
            // Subtle center spindle ring (1:1 SvelteKit .spindle!)
            let spindle_r = (label_size * 0.056).clamp(7.0, 11.5);
            paint_circle_fill(window, cx_pt, cy_pt, px(spindle_r), p_copy.surface);
            paint_circle_stroke(window, cx_pt, cy_pt, px(spindle_r), px(1.6), p_copy.border_solid);
            paint_circle_fill(window, cx_pt, cy_pt, px(spindle_r * 0.36), p_copy.canvas);

            // 4. Interactive Radial Seek Arc (-84°..+84° = 168°, hampir 1/2 keliling penuh turntable!)
            let arc_r = px(arc_r_f);
            let start_rad = -84.0_f32 * PI / 180.0;
            let end_rad = 84.0_f32 * PI / 180.0;
            let cur_rad = start_rad + (end_rad - start_rad) * progress.clamp(0.002, 0.998);
            paint_arc_stroke(
                window,
                cx_pt,
                cy_pt,
                arc_r,
                start_rad,
                end_rad,
                px(3.5),
                p_copy.border_solid,
            );
            paint_arc_stroke(
                window,
                cx_pt,
                cy_pt,
                arc_r,
                start_rad,
                cur_rad,
                px(4.5),
                p_copy.accent,
            );
            let knob_x = cx_pt + arc_r * cur_rad.cos();
            let knob_y = cy_pt + arc_r * cur_rad.sin();
            paint_circle_fill(window, knob_x, knob_y, px(7.8), p_copy.ink);
            paint_circle_fill(window, knob_x, knob_y, px(5.0), p_copy.surface);

            // 5. Precision Metallic Tonearm:
            //    Pivot digeser tepat ke titik awal busur seek (-84°) agar sejajar garis menit di atas,
            //    lalu berayun mulus dari luar piringan (park 0.46 rad) ke alur vinyl (0.80..1.24 rad)!
            let pivot_x = cx_pt + arc_r * start_rad.cos();
            let pivot_y = cy_pt + arc_r * start_rad.sin();
            let pivot_r = (r_platter_f * 0.054).clamp(11.5, 16.0);

            let back_len = r_platter * 0.11;
            let tail_x = pivot_x - back_len * arm_angle.cos();
            let tail_y = pivot_y - back_len * arm_angle.sin();

            let seg1 = r_platter * 0.64;
            let seg2 = r_platter * 0.24;
            let elbow_x = pivot_x + seg1 * arm_angle.cos();
            let elbow_y = pivot_y + seg1 * arm_angle.sin();
            let head_angle = arm_angle + 0.32;
            let tip_x = elbow_x + seg2 * head_angle.cos();
            let tip_y = elbow_y + seg2 * head_angle.sin();

            let arm_w = (r_platter_f * 0.016).clamp(3.2, 4.6);
            let mut arm = PathBuilder::stroke(px(arm_w));
            arm.move_to(point(tail_x, tail_y));
            arm.line_to(point(pivot_x, pivot_y));
            arm.line_to(point(elbow_x, elbow_y));
            arm.line_to(point(tip_x, tip_y));
            if let Ok(path) = arm.build() {
                window.paint_path(path, p_copy.arm_metal);
            }

            // Counterweight cylinder behind pivot
            paint_rotated_rect(
                window,
                tail_x,
                tail_y,
                px((r_platter_f * 0.07).clamp(14.0, 22.0)),
                px((r_platter_f * 0.044).clamp(9.0, 14.0)),
                arm_angle,
                p_copy.arm_dark,
                p_copy.arm_metal,
            );

            // Pivot mount circle + center pin (cleanly OUTSIDE the platter!)
            paint_circle_fill(window, pivot_x, pivot_y, px(pivot_r), p_copy.base);
            paint_circle_stroke(
                window,
                pivot_x,
                pivot_y,
                px(pivot_r),
                px(2.0),
                p_copy.border_solid,
            );
            paint_circle_fill(window, pivot_x, pivot_y, px(pivot_r * 0.36), p_copy.soft);

            // Angled rectangular headshell cartridge aligned along head_angle
            let hs_len = (r_platter_f * 0.115).clamp(22.0, 34.0);
            let hs_thick = (r_platter_f * 0.058).clamp(11.0, 17.0);
            paint_rotated_rect(
                window,
                tip_x,
                tip_y,
                px(hs_len),
                px(hs_thick),
                head_angle,
                p_copy.arm_dark,
                p_copy.arm_metal,
            );
        },
    )
    .w(px(visible_w))
    .h_full();

    let turntable_box = div()
        .id("player-turntable-stage")
        .relative()
        .w(px(visible_w))
        .h_full()
        .overflow_hidden()
        .flex()
        .items_center()
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                this.seek_dragging = true;
                this.update_seek_from_point(ev.position);
                cx.notify();
            }),
        )
        .child(turntable_canvas)
        .when(!has_rotated_cover, |el| {
            el.child(
                div()
                    .absolute()
                    .left(px(center_x_f - label_size * 0.5))
                    .size(px(label_size))
                    .rounded(px(999.0))
                    .overflow_hidden()
                    .border_2()
                    .border_color(p.border_solid)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(cover_box(cover, label_size, 999.0, p)),
            )
        });

    let left_gap = if win_w < 1080.0 { 12.0 } else { 22.0 };
    let left_stage = div()
        .h_full()
        .flex()
        .items_center()
        .gap(px(left_gap))
        .flex_shrink_0()
        .child(turntable_box)
        .child(render_vertical_vol_rail(app, p, neu, stage_h, cx));

    // ─── RIGHT STAGE (1:1 Images 1 & 2!) ───
    let trk_fav = track.clone();

    let stage_topbar = div()
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .id("player-back-wrap")
                .flex()
                .items_center()
                .gap(px(10.0))
                .cursor_pointer()
                .hover(|s| s.text_color(p.ink))
                .on_click(cx.listener(|this, _, _, cx| {
                    let back = this.player_return_route;
                    this.navigate(back);
                    cx.notify();
                }))
                .child(icon_btn("player-back-ic", "chevron_left", 36.0, false, p, neu))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.soft)
                        .child(back_label),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    // Output button with leading volume icon (1:1 Image 1 top-right!)
                    div()
                        .id("p-top-output")
                        .h(px(38.0))
                        .px(px(14.0))
                        .rounded(px(12.0))
                        .border_1()
                        .border_color(if app.pipeline_modal_open {
                            p.accent_border
                        } else {
                            p.border
                        })
                        .when(neu && !app.pipeline_modal_open, |el| {
                            el.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(5.0)))
                        })
                        .when(!neu && !app.pipeline_modal_open, |el| el.bg(p.base))
                        .when(app.pipeline_modal_open, |el| {
                            el.bg(if neu { p.lowest } else { p.high })
                                .when(neu, |e| e.shadow(p.neu_recessed(px(4.5))))
                        })
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(p.high).border_color(p.border_solid))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.pipeline_modal_open = true;
                            cx.notify();
                        }))
                        .child(icon(
                            "volume",
                            px(15.0),
                            if app.pipeline_modal_open { p.accent } else { p.ink },
                        ))
                        .child(
                            div()
                                .max_w(px(if win_w < 1080.0 { 150.0 } else { 260.0 }))
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if app.pipeline_modal_open { p.accent } else { p.ink })
                                .truncate()
                                .child(app.snap.short_output_label()),
                        ),
                )
                .child(
                    icon_btn(
                        "p-top-theme",
                        if app.is_dark() { "sun" } else { "moon" },
                        36.0,
                        app.scheme_popover_open && app.scheme_popover_from_player,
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
                            let next = !(this.scheme_popover_open && this.scheme_popover_from_player);
                            this.close_overlays();
                            this.scheme_popover_open = next;
                            this.scheme_popover_from_player = next;
                            cx.notify();
                        }),
                    ),
                ),
        );

    // Massive UPPERCASE Artist Headline (responsive + generous line_height so descenders NEVER clip!)
    let headline_fs = ((win_w * 0.041).min(win_h * 0.068) * txt_scale).clamp(24.0, 68.0 * txt_scale);
    let artist_block = div()
        .flex_shrink_0()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(headline_fs))
                .line_height(px(headline_fs * 1.18))
                .pb(px(4.0))
                .font_weight(FontWeight::BLACK)
                .text_color(p.ink)
                .truncate()
                .child(track.artist.to_uppercase()),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .min_w_0()
                        .text_size(px((12.0 * txt_scale).clamp(11.0, 16.5)))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.soft)
                        .truncate()
                        .child(track.full_spec_line()),
                )
                .child(
                    div()
                        .id("p-qual-pill")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.pipeline_modal_open = true;
                            cx.notify();
                        }))
                        .child(quality_badge(&track, false, p)),
                )
                .when(track.is_public_vault(), |el| {
                    let credit = track.public_vault_credit();
                    let lbl = if credit.is_empty() {
                        if en {
                            "Public Vault".to_string()
                        } else {
                            "Vault Publik".to_string()
                        }
                    } else if en {
                        format!("Public Vault · {credit}")
                    } else {
                        format!("Vault Publik · {credit}")
                    };
                    el.child(badge_pill(lbl, "vault", p))
                }),
        );

    let is_queue_tab = app.player_tab == "queue";
    let is_lyrics_tab = !is_queue_tab;
    let lyric_btn_label = {
        let src = if app.lyrics_source.is_empty() {
            "Auto"
        } else {
            &app.lyrics_source
        };
        if app.lyric_offset_ms != 0 {
            format!(
                "{src} · {}{:.1}s",
                if app.lyric_offset_ms > 0 { "+" } else { "" },
                app.lyric_offset_ms as f64 / 1000.0
            )
        } else {
            src.to_string()
        }
    };

    // Clean Tabs Bar (NO full-width bottom rule — only active tab underline, exact Image 1 & 2!)
    let tabs_bar = div()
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
                .gap(px(22.0))
                .child(
                    div()
                        .id("ptab-queue")
                        .pb(px(6.0))
                        .border_b_2()
                        .border_color(if is_queue_tab {
                            p.accent
                        } else {
                            rgba(0x00000000).into()
                        })
                        .text_size(px((12.0 * txt_scale).clamp(11.0, 16.0)))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if is_queue_tab { p.accent } else { p.soft })
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.player_tab = "queue".into();
                            this.lyrics_popup_open = false;
                            cx.notify();
                        }))
                        .child(format!("{} ({})", tr("queue_upper", en), app.queue.len())),
                )
                .child(
                    div()
                        .id("ptab-lyrics")
                        .pb(px(6.0))
                        .border_b_2()
                        .border_color(if is_lyrics_tab {
                            p.accent
                        } else {
                            rgba(0x00000000).into()
                        })
                        .text_size(px((12.0 * txt_scale).clamp(11.0, 16.0)))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if is_lyrics_tab { p.accent } else { p.soft })
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.player_tab = "lyrics".into();
                            cx.notify();
                        }))
                        .child(tr("lyrics_upper", en)),
                )
                .when(!app.sleep_label.is_empty(), |el| {
                    el.child(badge_pill(format!("⏱ {}", app.sleep_label), "vault", p))
                }),
        )
        .child(if is_queue_tab {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    chip_with_icon(
                        "pq-save-open",
                        "plus",
                        tr("save", en),
                        app.player_save_pl_open,
                        p,
                        neu,
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.player_save_pl_open = !this.player_save_pl_open;
                        cx.notify();
                    })),
                )
                .when(app.queue.len() > 1, |el| {
                    el.child(
                        chip_with_icon("pq-clear-up", "trash", tr("clear", en), false, p, neu)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.queue_clear_upcoming();
                                cx.notify();
                            })),
                    )
                })
                .into_any_element()
        } else {
            let btn_bounds_cell = app.lyric_btn_bounds.clone();
            let btn_probe = canvas(
                move |bounds, _window, _cx| {
                    btn_bounds_cell.set(bounds);
                },
                move |_bounds, _, _window, _cx| {},
            )
            .absolute()
            .inset_0();
            div()
                .relative()
                .child(
                    chip_with_icon(
                        "lyrics-sync-popup-btn",
                        "tune",
                        lyric_btn_label,
                        app.lyrics_popup_open || app.lyric_offset_ms != 0,
                        p,
                        neu,
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.lyrics_popup_open = !this.lyrics_popup_open;
                        cx.notify();
                    })),
                )
                .child(btn_probe)
                .into_any_element()
        });

    let save_pl_bar = if is_queue_tab && app.player_save_pl_open {
        Some(
            div()
                .flex_shrink_0()
                .w_full()
                .flex()
                .items_center()
                .gap(px(8.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div().flex_1().child(text_input_box(
                        app,
                        "pq-save-pl-in",
                        ActiveInput::QueuePlaylistName,
                        tr("save_queue_pl_ph", en),
                        false,
                        p,
                        neu,
                        cx,
                    )),
                )
                .child(
                    primary_btn("pq-save-pl-go", tr("save", en), p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            let name = std::mem::take(&mut this.queue_playlist_name);
                            let ids: Vec<String> =
                                this.queue.iter().map(|t| t.id.clone()).collect();
                            this.create_playlist(name, ids);
                            this.player_save_pl_open = false;
                            cx.notify();
                        },
                    )),
                ),
        )
    } else {
        None
    };

    let viewport = if is_lyrics_tab {
        render_lyrics_viewport(app, p, cx)
    } else {
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .pl(px(44.0))
            .flex()
            .flex_col()
            .child(render_queue_viewport(app, p, neu, playing, tick, cx))
            .into_any_element()
    };

    let right_pr = if win_w < 1080.0 { 22.0 } else { 44.0 };
    let mut right_stage = div()
        .flex_1()
        .min_w_0()
        .h_full()
        .pl(px(0.0))
        .pr(px(right_pr))
        .pt(px(20.0))
        .pb(px(14.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(div().flex_shrink_0().w_full().pl(px(44.0)).child(stage_topbar))
        .child(div().flex_shrink_0().w_full().pl(px(44.0)).child(artist_block))
        .child(div().flex_shrink_0().w_full().pl(px(44.0)).child(tabs_bar));

    if let Some(bar) = save_pl_bar {
        right_stage = right_stage.child(div().flex_shrink_0().w_full().pl(px(44.0)).child(bar));
    }
    right_stage = right_stage.child(viewport);

    // ─── BOTTOM 82px TRANSPORT DECK (Exact 1:1 Image 1 — NO top seek bar, 54px Play, `•••` Actions!) ───
    let rep_icon = if app.repeat_mode == "one" {
        "repeat_one"
    } else {
        "repeat"
    };
    let rep_active = app.repeat_mode != "off";

    let bottom_transport = div()
        .flex_shrink_0()
        .w_full()
        .h(px(82.0))
        .px(px(if win_w < 1080.0 { 18.0 } else { 32.0 }))
        .bg(p.surface)
        .border_t_1()
        .border_color(p.border)
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        // Left: Track Index + 44px Cover + Title + Artist
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.soft)
                        .child(cur_num),
                )
                .child(cover_box(cover_mini, 44.0, 10.0, p))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px((13.5 * txt_scale).clamp(12.0, 18.0)))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .truncate()
                                .child(track.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px((11.5 * txt_scale).clamp(10.5, 15.0)))
                                .text_color(p.soft)
                                .truncate()
                                .child(track.artist.clone()),
                        ),
                ),
        )
        // Center: 38 Heart · 38 Shuffle · 42 Prev · 54 Play · 42 Next · 38 Repeat · 38 More (•••)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    icon_btn(
                        "p-fav",
                        if is_fav { "favorite" } else { "favorite_border" },
                        38.0,
                        is_fav,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.toggle_favorite(trk_fav.clone());
                        cx.notify();
                    })),
                )
                .child(
                    icon_btn("p-shuf", "shuffle", 38.0, app.shuffle_on, p, neu).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.toggle_shuffle();
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    icon_btn("p-prev", "skip_previous", 42.0, false, p, neu).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.step_track(-1);
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    div()
                        .id("p-play-main")
                        .size(px(54.0))
                        .rounded(px(999.0))
                        .bg(p.neu_primary_bg())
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
                            crate::components::loading_spinner(24.0, 2.8, p.on_primary)
                                .into_any_element()
                        } else {
                            icon(
                                if playing { "pause" } else { "play" },
                                px(25.0),
                                p.on_primary,
                            )
                            .into_any_element()
                        }),
                )
                .child(
                    icon_btn("p-next", "skip_next", 42.0, false, p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.step_track(1);
                            cx.notify();
                        },
                    )),
                )
                .child(
                    icon_btn("p-rep", rep_icon, 38.0, rep_active, p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.cycle_repeat_mode();
                            cx.notify();
                        },
                    )),
                )
                .child(
                    icon_btn(
                        "p-actions-btn",
                        "more_horiz",
                        38.0,
                        app.player_actions_open,
                        p,
                        neu,
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.player_actions_open = !this.player_actions_open;
                        cx.notify();
                    })),
                ),
        )
        // Right: Elapsed (accent bold) / Total (soft) in monospace (1:1 Image 1!)
        .child(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .child(
                    div()
                        .font_family(font_mono())
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .text_size(px((14.0 * txt_scale).clamp(12.0, 18.0)))
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.accent)
                                .child(format_ms(pos)),
                        )
                        .child(div().text_color(p.soft).child(format!("/ {}", format_ms(dur)))),
                ),
        );

    let root_bounds_cell = app.player_root_bounds.clone();
    let root_bounds_probe = canvas(
        move |bounds, _window, _cx| {
            root_bounds_cell.set(bounds);
        },
        move |_bounds, _, _window, _cx| {},
    )
    .absolute()
    .inset_0();

    let mut root = div()
        .w_full()
        .h_full()
        .flex()
        .flex_col()
        .relative()
        .overflow_hidden()
        .child(root_bounds_probe)
        // Smooth GPU Gaussian ambient aura derived from the active cover color
        .when(depth_aura, |el| {
            let mut aura_col = app.cover_aura_color.unwrap_or(p.accent);
            if !p.is_dark {
                aura_col.l = aura_col.l.min(0.48);
                aura_col.s = aura_col.s.max(0.62);
            } else {
                aura_col.l = aura_col.l.clamp(0.48, 0.60);
                aura_col.s = aura_col.s.max(0.68);
            }
            el.child(
                div()
                    .absolute()
                    .left(px(-150.0))
                    .top(px(60.0))
                    .size(px(540.0))
                    .rounded(px(999.0))
                    .shadow(vec![
                        BoxShadow {
                            color: aura_col.opacity(if p.is_dark { 0.36 } else { 0.28 }),
                            offset: point(px(0.0), px(0.0)),
                            blur_radius: px(210.0),
                            spread_radius: px(55.0),
                            inset: false,
                        },
                        BoxShadow {
                            color: aura_col.opacity(if p.is_dark { 0.18 } else { 0.14 }),
                            offset: point(px(160.0), px(70.0)),
                            blur_radius: px(280.0),
                            spread_radius: px(70.0),
                            inset: false,
                        },
                    ]),
            )
        })
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .flex()
                .items_stretch()
                .gap(px(if win_w < 1080.0 { 4.0 } else { 10.0 }))
                .child(left_stage)
                .child(right_stage),
        )
        .child(bottom_transport);

    // ─── Track Actions Popup Menu (Exact 1:1 Image 8 anchored above `•••` button!) ───
    if app.player_actions_open {
        let trk_dl2 = track.clone();
        let trk_insp2 = track.clone();
        let trk_share2 = track.clone();
        let artist_q = track.artist.clone();
        let web_url = if app.server_url.trim().is_empty() {
            "https://banksal.my.id".to_string()
        } else {
            app.server_url.clone()
        };
        let alb_match = app
            .albums
            .iter()
            .chain(app.local_albums.iter())
            .find(|a| a.album == track.album && a.artist == track.artist)
            .cloned();

        let dl_label = if is_cached {
            if en {
                "Remove offline copy"
            } else {
                "Hapus dari offline"
            }
        } else if en {
            "Download for offline"
        } else {
            "Unduh untuk offline"
        };

        let mut menu = div()
            .w(px(236.0))
            .p(px(6.0))
            .rounded(px(15.0))
            .bg(p.glass_strong)
            .border_1()
            .border_color(p.border_solid)
            .shadow(p.neu_float())
            .flex()
            .flex_col()
            .gap(px(2.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation());

        if track.scope != "local" && (can_dl || is_cached) {
            let tid_rm = track.id.clone();
            menu = menu.child(
                action_menu_item(
                    "pact-dl",
                    if is_cached { "offline_pin" } else { "download" },
                    dl_label,
                    if is_cached { p.vault } else { p.ink },
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.player_actions_open = false;
                    if is_cached {
                        this.delete_offline_tracks(std::slice::from_ref(&tid_rm));
                    } else {
                        this.enqueue_download(trk_dl2.clone());
                    }
                    cx.notify();
                })),
            );
        } else if track.scope != "local" {
            let is_tier = dl_denial == crate::state::DownloadDenial::TierUpgradeRequired;
            let locked_lbl = if is_tier {
                tr("dl_tier_upgrade_short", en)
            } else {
                tr("dl_owner_stream_only_short", en)
            };
            menu = menu.child(
                action_menu_item(
                    "pact-dl-locked",
                    if is_tier { "crown" } else { "lock" },
                    locked_lbl,
                    if is_tier { p.accent } else { p.soft },
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.player_actions_open = false;
                    this.enqueue_download(trk_dl2.clone());
                    cx.notify();
                })),
            );
        }

        menu = menu
            .child(
                action_menu_item(
                    "pact-info",
                    "info",
                    if en {
                        "Song info & metadata"
                    } else {
                        "Info & metadata lagu"
                    },
                    p.ink,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.player_actions_open = false;
                    this.inspector_track = Some(trk_insp2.clone());
                    cx.notify();
                })),
            )
            .when_some(alb_match, |el, alb| {
                el.child(
                    action_menu_item(
                        "pact-alb",
                        "album",
                        if en { "Go to album" } else { "Buka album" },
                        p.ink,
                        p,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.player_actions_open = false;
                        this.open_album_detail(alb.clone());
                        cx.notify();
                    })),
                )
            })
            .child(
                action_menu_item(
                    "pact-artist",
                    "person",
                    if en { "Go to artist" } else { "Lihat artis" },
                    p.ink,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.player_actions_open = false;
                    this.browse_search = artist_q.clone();
                    this.browse_tab = "tracks".into();
                    this.navigate(Route::Browse);
                    cx.notify();
                })),
            )
            // Separator
            .child(div().h(px(1.0)).mx(px(6.0)).my(px(4.0)).bg(p.border))
            .child(
                action_menu_item(
                    "pact-pipe",
                    "graphic_eq",
                    "Audio pipeline & DAC",
                    p.vault,
                    p,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.player_actions_open = false;
                    this.pipeline_modal_open = true;
                    cx.notify();
                })),
            )
            .child(
                action_menu_item(
                    "pact-share",
                    "share",
                    if en { "Share track" } else { "Bagikan lagu" },
                    p.ink,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.player_actions_open = false;
                    this.copy_share_text(&trk_share2, cx);
                    cx.notify();
                })),
            )
            .child(
                action_menu_item(
                    "pact-web",
                    "public",
                    if en {
                        "Open web console"
                    } else {
                        "Buka web konsol"
                    },
                    p.ink,
                    p,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.player_actions_open = false;
                    cx.open_url(&web_url);
                    cx.notify();
                })),
            );

        // Anchor directly above `•••` button (center + 60px right, bottom 88px — exact Image 8!)
        let anchor = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(88.0))
            .flex()
            .justify_center()
            .pl(px(110.0))
            .child(menu);
        root = root.child(deferred(anchor).with_priority(100));
    }

    // ─── Lyrics Source & Timing Offset Popover (Exact 1:1 Image 7!) ───
    if app.lyrics_popup_open {
        let providers = [
            ("auto", "Auto", "Word-sync priority"),
            ("betterlyrics", "BetterLyrics", "Apple Music TTML"),
            ("lyricsplus", "LyricsPlus", "Syllable-synced"),
            ("server", "Server", "Embedded / server"),
            ("lrclib", "LRCLIB", "Line-synced LRC"),
            ("kugou", "KuGou", "Asian & global"),
            ("lyricsovh", "Lyrics.ovh", "Plain fallback"),
        ];
        let mut src_list = div().flex().flex_col().gap(px(3.0));
        for (code, label, sub) in providers {
            let is_cur = app.lyrics_source.to_ascii_lowercase().contains(code)
                || (app.lyrics_source.is_empty() && code == "auto");
            src_list = src_list.child(
                div()
                    .id(SharedString::from(format!("lprov-{code}")))
                    .w_full()
                    .px(px(9.0))
                    .py(px(7.0))
                    .rounded(px(10.0))
                    .bg(if is_cur { p.lowest } else { p.low })
                    .border_1()
                    .border_color(if is_cur {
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
                        this.lyrics_popup_open = false;
                        this.switch_lyrics_provider(code);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if is_cur { p.accent } else { p.ink })
                            .child(label),
                    )
                    .child(div().text_size(px(10.5)).text_color(p.soft).child(sub)),
            );
        }

        let offset_chip = |id: &'static str, lbl: &'static str| {
            div()
                .id(id)
                .h(px(28.0))
                .px(px(8.0))
                .rounded(px(9.0))
                .bg(p.base)
                .border_1()
                .border_color(p.border)
                .font_family(font_mono())
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.soft)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(p.high).text_color(p.ink))
                .child(lbl)
        };

        let btn_b = app.lyric_btn_bounds.get();
        let root_b = app.player_root_bounds.get();
        let pop_top = if btn_b.size.height > px(0.0) && root_b.size.height > px(0.0) {
            (f32::from(btn_b.bottom()) - f32::from(root_b.top()) + 10.0).max(160.0)
        } else {
            280.0
        };
        let mut pop = surface_card(p, neu)
            .absolute()
            .right(px(right_pr))
            .top(px(pop_top))
            .w(px(292.0))
            .p(px(12.0))
            .rounded(px(16.0))
            .shadow(p.neu_float())
            .flex()
            .flex_col()
            .gap(px(10.0))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .font_family(font_mono())
                    .text_size(px(9.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.placeholder)
                    .child(tr("timing_offset", en)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(5.0))
                    .child(offset_chip("loff-m500", "−0.5s").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.adjust_lyric_offset(-500);
                            cx.notify();
                        },
                    )))
                    .child(offset_chip("loff-m100", "−0.1s").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.adjust_lyric_offset(-100);
                            cx.notify();
                        },
                    )))
                    .child(
                        div()
                            .id("loff-reset")
                            .min_w(px(48.0))
                            .h(px(28.0))
                            .px(px(6.0))
                            .rounded(px(8.0))
                            .bg(p.lowest)
                            .border_1()
                            .border_color(p.border_soft)
                            .font_family(font_mono())
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.reset_lyric_offset();
                                cx.notify();
                            }))
                            .child(format!(
                                "{}{:.1}s",
                                if app.lyric_offset_ms > 0 { "+" } else { "" },
                                app.lyric_offset_ms as f64 / 1000.0
                            )),
                    )
                    .child(offset_chip("loff-p100", "+0.1s").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.adjust_lyric_offset(100);
                            cx.notify();
                        },
                    )))
                    .child(offset_chip("loff-p500", "+0.5s").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.adjust_lyric_offset(500);
                            cx.notify();
                        },
                    ))),
            )
            .child(div().w_full().h(px(1.0)).bg(p.border))
            .child(
                div()
                    .font_family(font_mono())
                    .text_size(px(9.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.placeholder)
                    .child(tr("lyrics_source", en)),
            )
            .child(src_list);
        if neu {
            pop = pop.shadow(p.neu_float());
        }
        root = root.child(deferred(pop).with_priority(100));
    }

    root.into_any_element()
}

fn chip_with_icon(
    id: &'static str,
    ic: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let fg = if active { p.accent } else { p.soft };
    let mut d = div()
        .id(id)
        .h(px(30.0))
        .px(px(11.0))
        .rounded(px(10.0))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.0))
        .cursor_pointer()
        .child(icon(ic, px(13.0), fg))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(fg)
                .child(label.into()),
        );
    if active {
        d = d
            .bg(if neu { p.lowest } else { p.high })
            .border_color(p.accent_border);
        if neu {
            d = d.shadow(p.neu_recessed(px(4.0)));
        }
    } else {
        d = d
            .border_color(p.border)
            .hover(|s| s.bg(p.high));
        if neu {
            d = d.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(4.5)));
        } else {
            d = d.bg(p.base);
        }
    }
    d
}

fn action_menu_item(
    id: &'static str,
    ic: &'static str,
    label: &'static str,
    ic_col: gpui::Hsla,
    p: &Palette,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .px(px(11.0))
        .py(px(9.0))
        .rounded(px(10.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .cursor_pointer()
        .hover(|s| s.bg(p.high).text_color(p.accent))
        .child(icon(ic, px(15.0), ic_col))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.ink)
                .child(label),
        )
}

fn render_vertical_vol_rail(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    stage_h: f32,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let bp_fixed = app.snap.bit_perfect_active && !app.snap.app_volume_enabled;
    let vol = if bp_fixed {
        1.0
    } else if app.settings.muted {
        0.0
    } else {
        app.settings.volume.clamp(0.0, 1.0)
    };
    let track_h = (stage_h * 0.32).clamp(130.0, 224.0);
    let fill_h = (track_h * vol).clamp(0.0, track_h);
    let thumb_bottom = (fill_h - 10.0).clamp(0.0, track_h - 20.0);
    let accent_col = if bp_fixed { p.vault } else { p.accent };
    let bounds_cell = app.vol_rail_bounds.clone();

    let bounds_probe = canvas(
        move |bounds, _window, _cx| {
            bounds_cell.set(bounds);
        },
        move |_bounds, _, _window, _cx| {},
    )
    .absolute()
    .inset_0();

    // Exact slim 3px hairline vertical rail + 7x20px rounded thumb (1:1 Image 1!)
    let rail = div()
        .id("player-vol-rail")
        .relative()
        .w(px(26.0))
        .h(px(track_h))
        .flex()
        .justify_center()
        .when(!bp_fixed, |el| {
            el.cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                        this.vol_dragging = true;
                        this.update_volume_from_y(ev.position.y);
                        cx.notify();
                    }),
                )
                .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                    let dy = f32::from(ev.delta.pixel_delta(px(16.0)).y);
                    let step = if dy > 0.0 { 0.04 } else { -0.04 };
                    this.set_volume((this.settings.volume + step).clamp(0.0, 1.0));
                    cx.stop_propagation();
                    cx.notify();
                }))
        })
        .child(bounds_probe)
        .child(
            div()
                .w(px(3.0))
                .h_full()
                .rounded(px(999.0))
                .bg(p.border_solid),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .w(px(3.0))
                .h(px(fill_h))
                .rounded(px(999.0))
                .bg(accent_col),
        )
        .child(
            div()
                .absolute()
                .bottom(px(thumb_bottom))
                .w(px(7.0))
                .h(px(20.0))
                .rounded(px(4.0))
                .bg(accent_col),
        );

    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(12.0))
        .child(rail)
        .child(
            icon_btn(
                "p-vol-mute",
                if app.settings.muted || vol <= 0.01 {
                    "volume_mute"
                } else {
                    "volume"
                },
                34.0,
                app.settings.muted,
                p,
                neu,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                if !bp_fixed {
                    this.toggle_mute();
                    cx.notify();
                }
            })),
        )
}

fn render_lyrics_viewport(
    app: &BanksalApp,
    p: &Palette,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let txt_scale = (app.player_text_scale_pct.clamp(75, 150) as f32) / 100.0;
    let glow_mul = (app.lyric_glow_pct.clamp(0, 150) as f32) / 100.0;
    let blur_mul = (app.lyric_blur_pct.clamp(0, 100) as f32) / 100.0;
    let active_fs = (25.0 * txt_scale).clamp(20.0, 34.0);
    let inactive_fs = (20.0 * txt_scale).clamp(16.0, 28.0);

    let latency_comp = (app.snap.buffer_ms.min(120) as i64) / 2;
    let eff_ms = (app.smooth_pos_ms as i64) - latency_comp + app.lyric_offset_ms;
    let active_idx = find_active_lyric_index(&app.lyrics, eff_ms);

    // Padding kiri 44px mencegah glow Gaussian (radius 28+6=34px) terpotong di sisi kiri viewport!
    let mut body = div()
        .id("player-lyrics-scroll")
        .track_scroll(&app.lyrics_scroll)
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .overflow_x_hidden()
        .pr(px(34.0))
        .pl(px(44.0))
        .flex()
        .flex_col()
        .gap(px(14.0));

    if !app.lyrics.is_empty() {
        body = body.pt(px(160.0)).pb(px(220.0));

        for (idx, line) in app.lyrics.iter().enumerate() {
            let is_active = active_idx == Some(idx);
            let is_past = active_idx.map(|a| idx < a).unwrap_or(false);
            let dist = active_idx.map(|a| a.abs_diff(idx)).unwrap_or(idx);
            let seek_target = (line.time_ms - app.lyric_offset_ms).max(0) as u64;

            let glow_mode = app.settings.lyric_glow_mode.as_str();
            let lift_mode = app.settings.lyric_lift_mode.as_str();
            let reduce_motion = app.settings.reduce_motion;
            let char_mode = glow_mode == "char" || lift_mode == "char" || lift_mode == "wave";
            let is_wave = lift_mode == "wave";
            let (word_starts, wave_pos): (Vec<usize>, f32) = if is_wave && !line.words.is_empty() && is_active {
                let mut starts = Vec::with_capacity(line.words.len());
                let mut cursor = 0usize;
                for w in &line.words {
                    starts.push(cursor);
                    cursor += w.text.graphemes(true).count().max(1) + 1;
                }
                let mut wp = -4.0_f32;
                let mut found = false;
                for (wi, w) in line.words.iter().enumerate() {
                    let g_len = w.text.graphemes(true).count().max(1) as f32;
                    let ws = starts[wi] as f32;
                    if eff_ms < w.start_ms {
                        if wi == 0 {
                            let pre = ((w.start_ms - eff_ms) as f32 / 350.0).clamp(0.0, 1.0);
                            wp = ws - pre * 4.0;
                        } else {
                            let prev = &line.words[wi - 1];
                            let gap = (w.start_ms - prev.end_ms).max(1) as f32;
                            let t = ((eff_ms - prev.end_ms) as f32 / gap).clamp(0.0, 1.0);
                            let prev_end = starts[wi - 1] as f32 + prev.text.graphemes(true).count().max(1) as f32;
                            wp = prev_end + (ws - prev_end) * t;
                        }
                        found = true;
                        break;
                    } else if eff_ms <= w.end_ms {
                        let span = (w.end_ms - w.start_ms).max(100) as f32;
                        let p_w = ((eff_ms - w.start_ms) as f32 / span).clamp(0.0, 1.0);
                        wp = ws + p_w * g_len;
                        found = true;
                        break;
                    }
                }
                if !found {
                    let last = line.words.last().unwrap();
                    let tail = ((eff_ms - last.end_ms) as f32 / 350.0).clamp(0.0, 1.0);
                    wp = (cursor as f32) + tail * 4.0;
                }
                (starts, wp)
            } else {
                (Vec::new(), -10.0)
            };
            let line_el = if !line.words.is_empty() && is_active {
                let mut row = div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(5.0))
                    .gap_y(px(6.0));
                for (wi, w) in line.words.iter().enumerate() {
                    let span = (w.end_ms - w.start_ms).max(100) as f32;
                    let raw_prog = ((eff_ms - w.start_ms) as f32 / span).clamp(0.0, 1.0);
                    let w_eased = raw_prog * raw_prog * (3.0 - 2.0 * raw_prog);
                    let word_lift = if !reduce_motion && lift_mode == "word" && raw_prog > 0.0 && raw_prog < 1.0 {
                        -((w_eased * PI).sin() * 2.8)
                    } else {
                        0.0
                    };
                    let warm_inner: gpui::Hsla = if p.is_dark {
                        rgba(0xffe7b8ff).into()
                    } else {
                        p.accent
                    };
                    if char_mode && !requires_word_shaping(&w.text) {
                        let graphemes: Vec<&str> = w.text.graphemes(true).collect();
                        let total_c = graphemes.len().max(1) as f32;
                        let g_start = word_starts.get(wi).copied().unwrap_or(0);
                        let mut word_group = div()
                            .relative()
                            .top(px(word_lift))
                            .flex()
                            .items_center();
                        for (ci, g) in graphemes.into_iter().enumerate() {
                            let c_raw = (raw_prog * total_c - ci as f32).clamp(0.0, 1.0);
                            let c_eased = c_raw * c_raw * (3.0 - 2.0 * c_raw);
                            let g_p = if glow_mode == "char" { c_eased } else { w_eased };
                            let c_lift = if reduce_motion {
                                0.0
                            } else if is_wave {
                                let d = (g_start + ci) as f32 - wave_pos;
                                -((-(d * d) / 6.5_f32).exp() * 5.0)
                            } else if lift_mode == "char" && c_raw > 0.0 && c_raw < 1.0 {
                                -((c_eased * PI).sin() * 2.8)
                            } else {
                                0.0
                            };
                            let alpha = 0.34 + 0.66 * g_p;
                            let glow = ((g_p - 0.06) / 0.94).clamp(0.0, 1.0);
                            let ch_col: gpui::Hsla = if p.is_dark && g_p > 0.25 {
                                rgba(0xfffaf0ff).into()
                            } else {
                                p.ink.opacity(alpha)
                            };
                            word_group = word_group.child(
                                div()
                                    .relative()
                                    .top(px(c_lift))
                                    .text_size(px(active_fs))
                                    .line_height(px(active_fs * 1.32))
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .text_color(ch_col)
                                    .when(glow > 0.02 && glow_mul > 0.01, |el| {
                                        el.shadow(vec![
                                            BoxShadow {
                                                color: p.accent.opacity(
                                                    (if p.is_dark { 0.22 } else { 0.13 }) * glow * glow_mul,
                                                ),
                                                offset: point(px(0.0), px(0.0)),
                                                blur_radius: px(22.0),
                                                spread_radius: px(4.0),
                                                inset: false,
                                            },
                                            BoxShadow {
                                                color: warm_inner.opacity(
                                                    (if p.is_dark { 0.14 } else { 0.08 }) * glow * glow_mul,
                                                ),
                                                offset: point(px(0.0), px(0.0)),
                                                blur_radius: px(12.0),
                                                spread_radius: px(1.5),
                                                inset: false,
                                            },
                                        ])
                                    })
                                    .child(g.to_string()),
                            );
                        }
                        row = row.child(word_group);
                    } else {
                        // Smooth per-word glow with optional popup lift
                        let alpha = 0.34 + 0.66 * w_eased;
                        let lit = w_eased > 0.08;
                        let glow = ((w_eased - 0.08) / 0.92).clamp(0.0, 1.0);
                        let word_col = if lit && p.is_dark {
                            rgba(0xfffaf0ff).into()
                        } else {
                            p.ink.opacity(alpha)
                        };
                        row = row.child(
                            div()
                                .relative()
                                .top(px(word_lift))
                                .px(px(2.0))
                                .py(px(1.0))
                                .rounded(px(999.0))
                                .text_size(px(active_fs))
                                .line_height(px(active_fs * 1.32))
                                .font_weight(FontWeight::EXTRA_BOLD)
                                .text_color(word_col)
                                .when(lit && glow_mul > 0.01, |el| {
                                    el.shadow(vec![
                                        BoxShadow {
                                            color: p.accent.opacity(
                                                (if p.is_dark { 0.24 } else { 0.14 }) * glow * glow_mul,
                                            ),
                                            offset: point(px(0.0), px(0.0)),
                                            blur_radius: px(28.0),
                                            spread_radius: px(6.0),
                                            inset: false,
                                        },
                                        BoxShadow {
                                            color: warm_inner.opacity(
                                                (if p.is_dark { 0.16 } else { 0.09 }) * glow * glow_mul,
                                            ),
                                            offset: point(px(0.0), px(0.0)),
                                            blur_radius: px(16.0),
                                            spread_radius: px(2.0),
                                            inset: false,
                                        },
                                    ])
                                })
                                .child(w.text.clone()),
                        );
                    }
                }
                row
            } else {
                let (fs, fw, alpha) = if is_active {
                    (active_fs, FontWeight::EXTRA_BOLD, 1.0)
                } else if is_past {
                    (inactive_fs, FontWeight::BOLD, 0.28)
                } else if dist >= 2 {
                    (inactive_fs, FontWeight::BOLD, 0.24)
                } else {
                    (inactive_fs, FontWeight::BOLD, 0.40)
                };
                let warm_inner: gpui::Hsla = if p.is_dark {
                    rgba(0xffe7b8ff).into()
                } else {
                    p.accent
                };
                let text_str = if line.text.trim().is_empty() {
                    "♪".to_string()
                } else {
                    line.text.clone()
                };
                if !is_active && blur_mul > 0.02 {
                    // Optical soft-focus defocus via multi-directional feathered glyph ghost layers
                    let dist_factor = (dist.min(3) as f32 / 2.0).clamp(0.5, 1.35);
                    let spread = (0.65 + 1.35 * blur_mul) * dist_factor;
                    let core_alpha = (alpha * (1.0 - 0.36 * blur_mul)).max(0.08);
                    let ghost_alpha = alpha * (0.20 + 0.14 * blur_mul);
                    let ghost_layer = |dx: f32, dy: f32| {
                        div()
                            .absolute()
                            .inset_0()
                            .left(px(dx))
                            .top(px(dy))
                            .px(px(4.0))
                            .py(px(1.0))
                            .text_size(px(fs))
                            .line_height(px(fs * 1.36))
                            .font_weight(fw)
                            .text_color(p.ink.opacity(ghost_alpha))
                            .child(text_str.clone())
                    };
                    div()
                        .w_full()
                        .relative()
                        .child(ghost_layer(-spread, 0.0))
                        .child(ghost_layer(spread, 0.0))
                        .child(ghost_layer(0.0, -spread * 0.65))
                        .child(ghost_layer(0.0, spread * 0.65))
                        .child(
                            div()
                                .relative()
                                .px(px(4.0))
                                .py(px(1.0))
                                .text_size(px(fs))
                                .line_height(px(fs * 1.36))
                                .font_weight(fw)
                                .text_color(p.ink.opacity(core_alpha))
                                .child(text_str),
                        )
                } else {
                    div()
                        .w_full()
                        .flex()
                        .child(
                            div()
                                .px(px(4.0))
                                .py(px(1.0))
                                .rounded(px(999.0))
                                .text_size(px(fs))
                                .line_height(px(fs * 1.36))
                                .font_weight(fw)
                                .text_color(if is_active && p.is_dark {
                                    rgba(0xfffaf0ff).into()
                                } else {
                                    p.ink.opacity(alpha)
                                })
                                .when(is_active && glow_mul > 0.01, |el| {
                                    el.shadow(vec![
                                        BoxShadow {
                                            color: p.accent.opacity(
                                                (if p.is_dark { 0.22 } else { 0.13 }) * glow_mul,
                                            ),
                                            offset: point(px(0.0), px(0.0)),
                                            blur_radius: px(28.0),
                                            spread_radius: px(6.0),
                                            inset: false,
                                        },
                                        BoxShadow {
                                            color: warm_inner.opacity(
                                                (if p.is_dark { 0.14 } else { 0.08 }) * glow_mul,
                                            ),
                                            offset: point(px(0.0), px(0.0)),
                                            blur_radius: px(16.0),
                                            spread_radius: px(2.0),
                                            inset: false,
                                        },
                                    ])
                                })
                                .child(text_str),
                        )
                }
            };

            body = body.child(
                div()
                    .id(SharedString::from(format!("lyr-line-{idx}")))
                    .flex_shrink_0()
                    .w_full()
                    .py(px(6.0))
                    .px(px(4.0))
                    .rounded(px(12.0))
                    .cursor_pointer()
                    .hover(|s| s.opacity(0.92))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.seek_ms(seek_target);
                        this.lyrics_user_scroll_until = None;
                        cx.notify();
                    }))
                    .child(line_el),
            );
        }
    } else if !app.plain_lyrics.trim().is_empty() {
        body = body.pt(px(24.0)).pb(px(140.0)).child(
            div()
                .flex_shrink_0()
                .text_size(px((16.0 * txt_scale).clamp(14.0, 22.0)))
                .line_height(px((28.0 * txt_scale).clamp(22.0, 38.0)))
                .text_color(p.soft)
                .child(app.plain_lyrics.clone()),
        );
    } else {
        body = body.child(
            div()
                .pt(px(90.0))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(8.0))
                .text_color(p.soft)
                .child(icon("lyrics", px(32.0), p.placeholder))
                .child(tr("lyrics_empty", en)),
        );
    }

    body.into_any_element()
}

fn render_queue_viewport(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    playing: bool,
    tick: u64,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let cur_idx = app.queue_index;
    let total = app.queue.len();
    let start = cur_idx.unwrap_or(0).saturating_sub(6);
    let end = (start + 45).min(total);
    let snapshot = app.queue.clone();

    let mut list = div()
        .id("player-queue-scroll")
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(4.0));

    for idx in start..end {
        let trk = &snapshot[idx];
        let is_cur = cur_idx == Some(idx);
        let cov = app.request_cover(&trk.cover_hash);
        let mut row = div()
            .id(SharedString::from(format!("pq-row-{idx}")))
            .flex_shrink_0()
            .w_full()
            .px(px(10.0))
            .py(px(8.0))
            .rounded(px(13.0))
            .bg(if is_cur {
                if neu { p.lowest } else { p.base }
            } else {
                rgba(0x00000000).into()
            })
            .border_1()
            .border_color(if is_cur {
                p.accent_border
            } else {
                rgba(0x00000000).into()
            })
            .hover(|s| s.bg(p.low))
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .id(SharedString::from(format!("pq-play-{idx}")))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.queue_index = Some(idx);
                        this.play_current_track(0);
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
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.soft)
                                    .child(format!("{}.", idx + 1))
                                    .into_any_element()
                            }),
                    )
                    .child(cover_box(cov, 40.0, 9.0, p))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if is_cur { p.accent } else { p.ink })
                                    .truncate()
                                    .child(trk.title.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .text_size(px(11.0))
                                            .text_color(p.soft)
                                            .truncate()
                                            .child(trk.artist.clone()),
                                    )
                                    .child(quality_badge(trk, true, p)),
                            ),
                    ),
            )
            .child(
                div()
                    .font_family(font_mono())
                    .text_size(px(11.0))
                    .text_color(p.soft)
                    .child(format_ms(trk.duration_ms.max(0) as u64)),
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
                                    .id(SharedString::from(format!("pqup-{idx}")))
                                    .size(px(24.0))
                                    .rounded(px(999.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.high))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.queue_move(idx, idx - 1);
                                        cx.notify();
                                    }))
                                    .child(icon("chevron_up", px(15.0), p.soft)),
                            )
                        })
                        .when(idx + 1 < total, |e| {
                            e.child(
                                div()
                                    .id(SharedString::from(format!("pqdn-{idx}")))
                                    .size(px(24.0))
                                    .rounded(px(999.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.high))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.queue_move(idx, idx + 1);
                                        cx.notify();
                                    }))
                                    .child(icon("chevron_down", px(15.0), p.soft)),
                            )
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!("pqrm-{idx}")))
                                .size(px(24.0))
                                .rounded(px(999.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(p.high))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.queue_remove(idx);
                                    cx.notify();
                                }))
                                .child(icon("close", px(13.0), p.soft)),
                        ),
                )
            });
        if is_cur && neu {
            row = row.shadow(p.neu_recessed(px(4.0)));
        }
        list = list.child(row);
    }

    list.into_any_element()
}

// ─── Canvas Geometry Helpers ─────────────────────────────────────────────────────

pub fn paint_circle_fill(
    window: &mut gpui::Window,
    cx: gpui::Pixels,
    cy: gpui::Pixels,
    r: gpui::Pixels,
    color: gpui::Hsla,
) {
    let mut pb = PathBuilder::fill();
    let segs = 56;
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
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

pub fn paint_circle_stroke(
    window: &mut gpui::Window,
    cx: gpui::Pixels,
    cy: gpui::Pixels,
    r: gpui::Pixels,
    width: gpui::Pixels,
    color: gpui::Hsla,
) {
    let mut pb = PathBuilder::stroke(width);
    let segs = 56;
    for i in 0..=segs {
        let a = (i as f32 / segs as f32) * std::f32::consts::TAU;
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

pub fn paint_arc_stroke(
    window: &mut gpui::Window,
    cx: gpui::Pixels,
    cy: gpui::Pixels,
    r: gpui::Pixels,
    start_rad: f32,
    end_rad: f32,
    width: gpui::Pixels,
    color: gpui::Hsla,
) {
    if (end_rad - start_rad).abs() < 0.002 {
        return;
    }
    let mut pb = PathBuilder::stroke(width);
    let segs = 48;
    for i in 0..=segs {
        let t = i as f32 / segs as f32;
        let a = start_rad + (end_rad - start_rad) * t;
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

#[allow(clippy::too_many_arguments)]
fn paint_rotated_rect(
    window: &mut gpui::Window,
    cx: gpui::Pixels,
    cy: gpui::Pixels,
    len: gpui::Pixels,
    thick: gpui::Pixels,
    angle: f32,
    fill: gpui::Hsla,
    stroke: gpui::Hsla,
) {
    let hl = f32::from(len) * 0.5;
    let ht = f32::from(thick) * 0.5;
    let (s, c) = angle.sin_cos();
    let corners = [(-hl, -ht), (hl, -ht), (hl, ht), (-hl, ht)];
    let pts: Vec<_> = corners
        .iter()
        .map(|&(lx, ly)| point(cx + px(lx * c - ly * s), cy + px(lx * s + ly * c)))
        .collect();

    let mut pf = PathBuilder::fill();
    pf.move_to(pts[0]);
    pf.line_to(pts[1]);
    pf.line_to(pts[2]);
    pf.line_to(pts[3]);
    pf.close();
    if let Ok(path) = pf.build() {
        window.paint_path(path, fill);
    }

    let mut ps = PathBuilder::stroke(px(1.4));
    ps.move_to(pts[0]);
    ps.line_to(pts[1]);
    ps.line_to(pts[2]);
    ps.line_to(pts[3]);
    ps.line_to(pts[0]);
    if let Ok(path) = ps.build() {
        window.paint_path(path, stroke);
    }
}
