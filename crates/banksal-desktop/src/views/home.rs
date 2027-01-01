use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    badge_pill, cover_box, equalizer_bars, icon_btn, quality_badge, recessed_box,
    render_album_card, secondary_btn, surface_card,
};
use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{format_ms, BanksalApp, Route};
use crate::theme::Palette;

pub fn render_home(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let bp = app.snap.bit_perfect_active;
    let playing = app.is_playing();
    let tick = app.tick_counter;
    let cw = app.content_width();
    let pad_x = if cw < 980.0 { 20.0 } else { 36.0 };
    let inner_w = (cw - pad_x * 2.0).max(300.0);

    let mut root = div()
        .id("home-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .px(px(pad_x))
        .pt(px(22.0))
        .pb(px(116.0))
        .flex()
        .flex_col()
        .gap(px(18.0));

    // ─── Header 1:1 Image 11 ───
    let mut pipe_pill = div()
        .id("home-pipeline-pill")
        .h(px(36.0))
        .px(px(14.0))
        .rounded(px(14.0))
        .bg(if bp { p.vault_soft } else { p.base })
        .border_1()
        .border_color(if bp { p.vault_border } else { p.border })
        .flex()
        .items_center()
        .gap(px(8.0))
        .cursor_pointer()
        .hover(|s| s.bg(p.high))
        .on_click(cx.listener(|this, _, _, cx| {
            this.settings_tab = "01".into();
            this.navigate(Route::Settings);
            cx.notify();
        }))
        .child(icon(
            "graphic_eq",
            px(15.0),
            if bp { p.vault } else { p.soft },
        ))
        .child(
            div()
                .max_w(px(if inner_w < 860.0 { 165.0 } else { 320.0 }))
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if bp { p.vault } else { p.ink })
                .truncate()
                .child(format!(
                    "{}{}",
                    if bp { "Bit-Perfect · " } else { "Output · " },
                    app.snap.short_output_label()
                )),
        )
        .child(
            div()
                .text_size(px(10.5))
                .font_weight(FontWeight::BOLD)
                .text_color(p.vault)
                .child("Pipeline"),
        );
    if neu && !bp {
        pipe_pill = pipe_pill.shadow(p.neu_raised(px(4.5)));
    }

    root = root.child(
        div()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(32.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child(if en { "Home" } else { "Beranda" }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.soft)
                            .child(if en {
                                "Library overview, playback, and recommendations from your account data."
                            } else {
                                "Ringkasan pustaka, pemutaran, dan rekomendasi dari akun Anda."
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        icon_btn("home-refresh", "refresh", 34.0, false, p, neu).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.refresh_current_account();
                                cx.notify();
                            }),
                        ),
                    )
                    .child(pipe_pill),
            ),
    );

    // ─── Top Row: Continue Listening (128px) + 2x2 Quick Access ───
    let cur = app.current_track().cloned();
    let dur = app.effective_duration_ms();
    let pos = app.smooth_pos_ms.max(0.0) as u64;
    let ratio = if dur > 0 {
        (pos as f32 / dur as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cur_cov = cur.as_ref().and_then(|t| app.request_cover(&t.cover_hash));
    let cur_fav = cur
        .as_ref()
        .map(|t| app.favorite_ids.contains(&t.id))
        .unwrap_or(false);
    let cur_for_fav = cur.clone();

    let wide_top = inner_w >= 960.0;
    let continue_card = surface_card(p, neu)
        .when(wide_top, |el| el.flex_1().min_w_0())
        .when(!wide_top, |el| el.w_full())
        .h(px(128.0))
        .px(px(18.0))
        .border_color(if bp { p.vault_border } else { p.accent_border })
        .flex()
        .items_center()
        .gap(px(16.0))
        .child(
            div()
                .id("home-continue-art")
                .cursor_pointer()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.navigate(Route::Player);
                    cx.notify();
                }))
                .child(cover_box(cur_cov, 84.0, 16.0, p)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(if bp { p.vault } else { p.accent })
                        .child(if en {
                            "CONTINUE LISTENING"
                        } else {
                            "LANJUTKAN MENDENGARKAN"
                        }),
                )
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .truncate()
                        .child(
                            cur.as_ref()
                                .map(|t| t.title.clone())
                                .unwrap_or_else(|| tr("select_track", en).into()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.soft)
                        .truncate()
                        .child(
                            cur.as_ref()
                                .map(|t| format!("{} · {}", t.artist, t.quality_label()))
                                .unwrap_or_else(|| tr("queue_ready", en).into()),
                        ),
                )
                .child(
                    div()
                        .pt(px(4.0))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            recessed_box(p, neu)
                                .flex_1()
                                .h(px(5.0))
                                .rounded(px(999.0))
                                .overflow_hidden()
                                .child(div().h_full().w(gpui::relative(ratio)).bg(p.accent)),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(p.soft)
                                .child(format!("{} / {}", format_ms(pos), format_ms(dur))),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    icon_btn(
                        "home-cont-fav",
                        if cur_fav { "favorite" } else { "favorite_border" },
                        34.0,
                        cur_fav,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(ref t) = cur_for_fav {
                            this.toggle_favorite(t.clone());
                            cx.notify();
                        }
                    })),
                )
                .child(
                    icon_btn("home-cont-prev", "skip_previous", 34.0, false, p, neu).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.step_track(-1);
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    div()
                        .id("home-cont-play")
                        .size(px(48.0))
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
                        .child(icon(
                            if playing { "pause" } else { "play" },
                            px(22.0),
                            p.on_primary,
                        )),
                )
                .child(
                    icon_btn("home-cont-next", "skip_next", 34.0, false, p, neu).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.step_track(1);
                            cx.notify();
                        }),
                    ),
                ),
        );

    let trk_lbl = if en { "tracks" } else { "lagu" };
    let quick_cols: u16 = if wide_top {
        2
    } else if inner_w >= 640.0 {
        4
    } else {
        2
    };
    let quick_grid = div()
        .when(wide_top, |el| {
            el.w(px((inner_w * 0.36).clamp(340.0, 430.0))).flex_shrink_0()
        })
        .when(!wide_top, |el| el.w_full())
        .grid()
        .grid_cols(quick_cols)
        .gap(px(12.0))
        .child(quick_tile(
            "qa-fav",
            "favorite",
            if en { "Favorites" } else { "Favorit" },
            format!("{} {trk_lbl}", app.favorite_tracks.len()),
            p.accent,
            p,
            neu,
            cx.listener(|this, _, _, cx| {
                this.browse_scope = "collections".into();
                this.browse_collection_tab = "favorites".into();
                this.browse_page = 0;
                this.navigate(Route::Browse);
                this.refresh_collections();
                cx.notify();
            }),
        ))
        .child(quick_tile(
            "qa-offline",
            "offline_pin",
            "Offline",
            format!("{} {trk_lbl}", app.offline_tracks.len()),
            p.vault,
            p,
            neu,
            cx.listener(|this, _, _, cx| {
                this.navigate(Route::Offline);
                cx.notify();
            }),
        ))
        .child(quick_tile(
            "qa-vault",
            "cloud",
            "Personal Vault",
            format!("{} {trk_lbl}", app.vault_tracks.len()),
            p.vault,
            p,
            neu,
            cx.listener(|this, _, _, cx| {
                this.navigate(Route::Vault);
                cx.notify();
            }),
        ))
        .child(quick_tile(
            "qa-local",
            "folder",
            if en { "Local Music" } else { "Musik Lokal" },
            format!("{} {trk_lbl}", app.local_tracks.len()),
            p.accent,
            p,
            neu,
            cx.listener(|this, _, _, cx| {
                this.browse_scope = "local".into();
                this.navigate(Route::Browse);
                cx.notify();
            }),
        ));

    root = root.child(
        div()
            .flex_shrink_0()
            .w_full()
            .flex()
            .when(!wide_top, |el| el.flex_col())
            .items_stretch()
            .gap(px(if wide_top { 20.0 } else { 14.0 }))
            .child(continue_card)
            .child(quick_grid),
    );

    // ─── Recently Added Albums (bezel tipis + hover taktil!) ───
    let shelf_count: usize = ((inner_w + 14.0) / 172.0).floor().clamp(3.0, 7.0) as usize;
    let shelf_card_w =
        (inner_w - 14.0 * (shelf_count.saturating_sub(1) as f32)) / (shelf_count as f32);
    let shelf_cover_sz = (shelf_card_w - 16.0).clamp(96.0, 260.0);
    let recent_albums: Vec<_> = app.albums.iter().take(shelf_count).cloned().collect();

    root = root.child(
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(if en {
                                "Recently Added Albums"
                            } else {
                                "Album Baru Ditambahkan"
                            }),
                    )
                    .child(badge_pill(
                        format!("{} {}", recent_albums.len(), tr("albums", en)),
                        "default",
                        p,
                    )),
            )
            .child(
                secondary_btn(
                    "home-see-all",
                    if en { "See all" } else { "Lihat semua" },
                    false,
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.browse_tab = "albums".into();
                    this.navigate(Route::Browse);
                    cx.notify();
                })),
            ),
    );

    if !recent_albums.is_empty() {
        let mut shelf = div()
            .flex_shrink_0()
            .w_full()
            .grid()
            .grid_cols(shelf_count as u16)
            .gap(px(14.0));

        for (idx, alb) in recent_albums.into_iter().enumerate() {
            shelf = shelf.child(render_album_card(
                app,
                "home-alb",
                idx,
                &alb,
                shelf_cover_sz,
                alb.artist.clone(),
                p.soft,
                p,
                neu,
                cx,
            ));
        }
        root = root.child(shelf);
    }

    // ─── Bottom Row: Frequently Played (4 rows) + Hi-Res Lossless Picks (2×3) ───
    let top_tracks = app.top_song_tracks.clone();
    let top_counts = app.top_song_counts.clone();
    let hires_tracks = app.home_hires_tracks.clone();

    let mut left_panel = surface_card(p, neu)
        .min_w_0()
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(16.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child(if en { "Frequently Played" } else { "Sering Diputar" }),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.placeholder)
                                .child(if app.stats_capped {
                                    "200 riwayat terakhir"
                                } else if en {
                                    "Real listening data"
                                } else {
                                    "Data mendengarkan nyata"
                                }),
                        ),
                )
                .when(!top_tracks.is_empty(), |el| {
                    let top_play = top_tracks.clone();
                    el.child(
                        div()
                            .id("home-play-top")
                            .size(px(32.0))
                            .rounded(px(999.0))
                            .bg(p.accent)
                            .when(neu, |b| b.shadow(p.neu_primary()))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.play_queue(top_play.clone(), 0);
                                cx.notify();
                            }))
                            .child(icon("play", px(15.0), p.on_primary)),
                    )
                }),
        );

    if top_tracks.is_empty() {
        left_panel = left_panel.child(
            div()
                .py(px(18.0))
                .text_size(px(12.5))
                .text_color(p.soft)
                .child(tr("no_history", en)),
        );
    } else {
        for (i, trk) in top_tracks.iter().take(4).enumerate() {
            let cov = app.request_cover(&trk.cover_hash);
            let is_cur = app
                .current_track()
                .map(|c| c.id == trk.id)
                .unwrap_or(false);
            let plays = top_counts.get(i).copied().unwrap_or(0);
            let list_c = top_tracks.clone();
            let mut row = div()
                .id(SharedString::from(format!("home-top-r-{i}")))
                .w_full()
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(12.0))
                .bg(if is_cur {
                    if neu { p.lowest } else { p.accent_soft }
                } else {
                    gpui::rgba(0x00000000).into()
                })
                .border_1()
                .border_color(if is_cur {
                    p.accent_border
                } else {
                    gpui::rgba(0x00000000).into()
                })
                .hover(|s| s.bg(p.high))
                .flex()
                .items_center()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.play_queue(list_c.clone(), i);
                    cx.notify();
                }))
                .child(cover_box(cov, 38.0, 9.0, p))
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
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .truncate()
                                .child(format!("{} · {}", trk.artist, trk.quality_label())),
                        ),
                )
                .child(if is_cur {
                    equalizer_bars(playing, tick, p.accent).into_any_element()
                } else {
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .child(format!("{plays}x"))
                        .into_any_element()
                });
            if is_cur && neu {
                row = row.shadow(p.neu_recessed(px(3.5)));
            }
            left_panel = left_panel.child(row);
        }
    }

    let two_col_bottom = inner_w >= 900.0;
    let hires_cols: u16 = if two_col_bottom && inner_w < 1120.0 { 1 } else { 2 };
    let mut right_panel = surface_card(p, neu)
        .min_w_0()
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon("graphic_eq", px(18.0), p.vault))
                        .child(
                            div()
                                .text_size(px(16.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child(if en {
                                    "Hi-Res Lossless Picks"
                                } else {
                                    "Pilihan Hi-Res Lossless"
                                }),
                        ),
                )
                .child(badge_pill("True 24-bit / >48 kHz", "vault", p)),
        );

    if hires_tracks.is_empty() {
        right_panel = right_panel.child(
            div()
                .py(px(18.0))
                .text_size(px(12.5))
                .text_color(p.soft)
                .child(tr("no_hires", en)),
        );
    } else {
        let mut hgrid = div().w_full().grid().grid_cols(hires_cols).gap(px(10.0));
        for (i, trk) in hires_tracks.iter().take(6).enumerate() {
            let cov = app.request_cover(&trk.cover_hash);
            let is_cur = app
                .current_track()
                .map(|c| c.id == trk.id)
                .unwrap_or(false);
            let list_c = hires_tracks.clone();
            let mut hcard = div()
                .id(SharedString::from(format!("home-hr-{i}")))
                .p(px(10.0))
                .rounded(px(14.0))
                .bg(if is_cur && neu { p.lowest } else { p.low })
                .border_1()
                .border_color(if is_cur { p.accent_border } else { p.border_soft })
                .hover(|s| s.bg(p.high).border_color(p.vault_border))
                .flex()
                .items_center()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.play_queue(list_c.clone(), i);
                    cx.notify();
                }))
                .child(cover_box(cov, 46.0, 10.0, p))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.5))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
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
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(quality_badge(trk, true, p))
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.soft)
                                        .child(format_ms(trk.duration_ms.max(0) as u64)),
                                ),
                        ),
                );
            if is_cur && neu {
                hcard = hcard.shadow(p.neu_recessed(px(3.5)));
            }
            hgrid = hgrid.child(hcard);
        }
        right_panel = right_panel.child(hgrid);
    }

    root = root.child(
        div()
            .flex_shrink_0()
            .w_full()
            .grid()
            .grid_cols(if two_col_bottom { 2 } else { 1 })
            .gap(px(18.0))
            .child(left_panel)
            .child(right_panel),
    );

    root.into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn quick_tile(
    id: &'static str,
    ic: &'static str,
    title: &'static str,
    sub: String,
    accent: Hsla,
    p: &Palette,
    neu: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<Div> {
    surface_card(p, neu)
        .id(id)
        .h(px(58.0))
        .px(px(12.0))
        .rounded(px(16.0))
        .cursor_pointer()
        .hover(|s| s.border_color(p.accent_border))
        .flex()
        .items_center()
        .gap(px(10.0))
        .on_click(on_click)
        .child(
            recessed_box(p, neu)
                .size(px(34.0))
                .rounded(px(10.0))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .child(icon(ic, px(16.0), accent)),
        )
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
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.soft)
                        .truncate()
                        .child(sub),
                ),
        )
}
