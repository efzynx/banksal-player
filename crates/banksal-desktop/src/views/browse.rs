use banksal_core::PlayerTrack;
use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, div, point, px, rgba, AnyElement, Context, FontWeight, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ParentElement, SharedString,
    StatefulInteractiveElement, Styled,
};

use crate::components::{
    badge_pill, cover_box, dropdown_button, equalizer_bars, hairline, icon_btn, neu_pill,
    primary_btn, quality_badge, recessed_box, render_album_card, render_track_row, secondary_btn,
    surface_card, text_input_box,
};
use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{format_ms, track_matches_album, ActiveInput, BanksalApp, Route};
use crate::theme::Palette;

pub fn render_browse(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();

    let scopes: &[(&str, &str)] = &[
        ("all", if en { "All" } else { "Semua" }),
        ("local", if en { "Local" } else { "Lokal" }),
        ("global", "Global"),
        ("personal", "Vault"),
        ("collections", if en { "Collections" } else { "Koleksi" }),
    ];
    let in_collections = app.browse_scope == "collections";
    let in_col_playlists_grid = in_collections
        && app.browse_collection_tab == "playlists"
        && app.browse_playlist_id.is_empty();
    let show_track_filters = !in_col_playlists_grid;
    let sort_options: Vec<(String, String)> = vec![
        ("default".into(), "Default".into()),
        (
            "recent".into(),
            if en {
                "Recently Added".into()
            } else {
                "Baru Ditambahkan".into()
            },
        ),
        (
            "title".into(),
            if en {
                "Title (A–Z)".into()
            } else {
                "Judul (A–Z)".into()
            },
        ),
        (
            "artist".into(),
            if en {
                "Artist (A–Z)".into()
            } else {
                "Artis (A–Z)".into()
            },
        ),
        (
            "quality".into(),
            if en {
                "Audio Quality (Hi-Res first)".into()
            } else {
                "Kualitas Audio (Hi-Res dulu)".into()
            },
        ),
    ];
    let sort_label = format!(
        "{}: {}",
        if en { "Sort" } else { "Urutkan" },
        sort_options
            .iter()
            .find(|(v, _)| v == &app.browse_sort)
            .map(|(_, l)| l.as_str())
            .unwrap_or("Default")
    );

    let all_filtered_tracks = app.filtered_tracks();
    let cw = app.content_width();
    let pad_x = if cw < 980.0 { 20.0 } else { 30.0 };
    let inner_w = (cw - pad_x * 2.0).max(300.0);

    // Emulasi position:sticky untuk toolbar filter: header Library ikut ter-scroll, toolbar mengambang di atas.
    let scroll_top = (-f32::from(app.browse_scroll.offset().y)).max(0.0);
    let header_rest_top = if inner_w < 700.0 { 116.0 } else { 80.0 };
    let sticky_top = (header_rest_top - scroll_top).max(12.0);
    let is_pinned = scroll_top > (header_rest_top - 12.0);
    let toolbar_spacer_h = if inner_w < 960.0 { 92.0 } else { 52.0 };

    let mut scroll = div()
        .id("browse-scroll")
        .track_scroll(&app.browse_scroll)
        .w_full()
        .h_full()
        .overflow_y_scroll()
        .px(px(pad_x))
        .pt(px(22.0))
        .pb(px(116.0))
        .flex()
        .flex_col()
        .gap(px(16.0));

    // ─── Header 1:1 Image 12 ───
    let play_trks = all_filtered_tracks.clone();
    let shuffle_trks = all_filtered_tracks.clone();
    scroll = scroll.child(
        div()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(32.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.ink)
                    .child(if en { "Library" } else { "Pustaka" }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .w(px(if inner_w < 840.0 { 190.0 } else { 260.0 }))
                            .child(text_input_box(
                            app,
                            "browse-search-input",
                            ActiveInput::BrowseSearch,
                            if en {
                                "Search tracks, artists…"
                            } else {
                                "Cari lagu, artis…"
                            },
                            false,
                            p,
                            neu,
                            cx,
                        )),
                    )
                    .child({
                        let is_empty = shuffle_trks.is_empty();
                        div()
                            .id("browse-shuffle-all")
                            .h(px(36.0))
                            .px(px(14.0))
                            .rounded(px(999.0))
                            .bg(p.base)
                            .border_1()
                            .border_color(p.border)
                            .when(neu, |el| el.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(4.5))))
                            .when(is_empty, |el| el.opacity(0.45))
                            .flex()
                            .items_center()
                            .gap(px(7.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(p.high).border_color(p.border_solid))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !shuffle_trks.is_empty() {
                                    this.play_queue_shuffled(shuffle_trks.clone());
                                    cx.notify();
                                }
                            }))
                            .child(icon("shuffle", px(15.0), p.ink))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .child(if en { "Shuffle" } else { "Acak" }),
                            )
                    })
                    .child({
                        let is_empty = play_trks.is_empty();
                        primary_btn(
                            "browse-play-all",
                            if en { "▶ Play" } else { "▶ Putar" },
                            p,
                            neu,
                        )
                        .when(is_empty, |el| el.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !play_trks.is_empty() {
                                this.play_queue(play_trks.clone(), 0);
                                cx.notify();
                            }
                        }))
                    }),
            ),
    );

    // Spacer untuk tempat toolbar filter melayang saat scroll_top == 0
    scroll = scroll.child(div().flex_shrink_0().h(px(toolbar_spacer_h)));

    // ─── Filter Toolbar Surface Card (Melayang di atas saat di-scroll) ───
    let mut scope_group = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.soft)
                .mr(px(2.0))
                .child(if en { "Source" } else { "Sumber" }),
        );
    for &(sc, lbl) in scopes {
        let active = app.browse_scope == sc;
        scope_group = scope_group.child(
            neu_pill(
                SharedString::from(format!("bscope-{sc}")),
                lbl,
                active,
                p,
                neu,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.browse_scope = sc.to_string();
                this.browse_page = 0;
                this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                if sc == "collections" {
                    this.refresh_collections();
                }
                cx.notify();
            })),
        );
    }

    let mut right_group = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(6.0));

    if in_collections {
        right_group = right_group
            .child(
                neu_pill(
                    "btab-col-playlists",
                    if en {
                        format!("Playlists ({})", app.playlists.len())
                    } else {
                        format!("Playlist ({})", app.playlists.len())
                    },
                    app.browse_collection_tab == "playlists",
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.browse_collection_tab = "playlists".into();
                    this.close_browse_playlist();
                    this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                    cx.notify();
                })),
            )
            .child(
                neu_pill(
                    "btab-col-favorites",
                    if en {
                        format!("Favorites ({})", app.favorite_tracks.len())
                    } else {
                        format!("Favorit ({})", app.favorite_tracks.len())
                    },
                    app.browse_collection_tab == "favorites",
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.browse_collection_tab = "favorites".into();
                    this.browse_page = 0;
                    this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                    cx.notify();
                })),
            );
    } else {
        right_group = right_group
            .child(
                neu_pill(
                    "btab-albums",
                    if en { "Albums" } else { "Album" },
                    app.browse_tab == "albums",
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.browse_tab = "albums".into();
                    this.browse_page = 0;
                    this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                    cx.notify();
                })),
            )
            .child(
                neu_pill(
                    "btab-tracks",
                    if en { "Tracks" } else { "Lagu" },
                    app.browse_tab == "tracks",
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.browse_tab = "tracks".into();
                    this.browse_page = 0;
                    this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                    cx.notify();
                })),
            );
    }

    if show_track_filters {
        right_group = right_group
            .child(div().w(px(1.0)).h(px(20.0)).bg(p.border).mx(px(2.0)))
            .child(dropdown_button(
                app,
                "browse-sort",
                sort_label,
                sort_options,
                &app.browse_sort,
                p,
                neu,
                |this, val| {
                    this.browse_sort = val;
                    this.browse_page = 0;
                    this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                },
                cx,
            ))
            .child({
            let active_count = usize::from(app.browse_lossless_filter)
                + usize::from(app.browse_hi_res_only);
            let q_open = app.active_dropdown == Some("browse-quality");
            let q_label = match (app.browse_lossless_filter, app.browse_hi_res_only) {
                (false, false) => {
                    if en {
                        "Quality".to_string()
                    } else {
                        "Kualitas".to_string()
                    }
                }
                (true, false) => "Lossless".to_string(),
                (false, true) => "Hi-Res".to_string(),
                (true, true) => {
                    if en {
                        "Quality (2)".to_string()
                    } else {
                        "Kualitas (2)".to_string()
                    }
                }
            };
            let mut q_wrap = div().relative();
            let q_trig = div()
                .id("dd-trig-browse-quality")
                .h(px(32.0))
                .px(px(11.0))
                .rounded(px(10.0))
                .bg(if q_open && neu {
                    p.lowest
                } else if active_count > 0 {
                    p.accent_soft
                } else {
                    p.base
                })
                .border_1()
                .border_color(if q_open || active_count > 0 {
                    p.accent_border
                } else {
                    p.border
                })
                .when(neu && !q_open && active_count == 0, |el| {
                    el.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(4.5)))
                })
                .when(neu && q_open, |el| el.shadow(p.neu_recessed(px(4.5))))
                .flex()
                .items_center()
                .gap(px(6.0))
                .cursor_pointer()
                .hover(|s| s.bg(p.high))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _, _, cx| {
                    let next = if this.active_dropdown == Some("browse-quality") {
                        None
                    } else {
                        Some("browse-quality")
                    };
                    this.close_overlays();
                    this.active_dropdown = next;
                    cx.notify();
                }))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if q_open || active_count > 0 {
                            p.accent
                        } else {
                            p.ink
                        })
                        .child(q_label),
                )
                .child(icon(
                    if q_open { "chevron_up" } else { "chevron_down" },
                    px(14.0),
                    if q_open || active_count > 0 {
                        p.accent
                    } else {
                        p.soft
                    },
                ));
            q_wrap = q_wrap.child(q_trig);
            if q_open {
                let ll_on = app.browse_lossless_filter;
                let hr_on = app.browse_hi_res_only;
                let mut menu_list = div()
                    .w(px(236.0))
                    .p(px(6.0))
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .id("bq-opt-lossless")
                            .w_full()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(9.0))
                            .bg(if ll_on { p.accent_soft } else { rgba(0x00000000).into() })
                            .border_1()
                            .border_color(if ll_on { p.accent_border } else { rgba(0x00000000).into() })
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(p.high))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.browse_lossless_filter = !this.browse_lossless_filter;
                                this.browse_page = 0;
                                this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if ll_on { p.accent } else { p.ink })
                                            .child("Lossless"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(p.soft)
                                            .child("16-bit / ≤48 kHz"),
                                    ),
                            )
                            .child(
                                div()
                                    .size(px(16.0))
                                    .rounded(px(5.0))
                                    .border_1()
                                    .border_color(if ll_on { p.accent } else { p.border_solid })
                                    .bg(if ll_on { p.accent } else { rgba(0x00000000).into() })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(ll_on, |el| el.child(icon("check", px(11.0), p.on_primary))),
                            ),
                    )
                    .child(
                        div()
                            .id("bq-opt-hires")
                            .w_full()
                            .px(px(10.0))
                            .py(px(8.0))
                            .rounded(px(9.0))
                            .bg(if hr_on { p.accent_soft } else { rgba(0x00000000).into() })
                            .border_1()
                            .border_color(if hr_on { p.accent_border } else { rgba(0x00000000).into() })
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(p.high))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.browse_hi_res_only = !this.browse_hi_res_only;
                                this.browse_page = 0;
                                this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(1.0))
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if hr_on { p.accent } else { p.ink })
                                            .child("Hi-Res Lossless"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(p.soft)
                                            .child(">16-bit / >48 kHz"),
                                    ),
                            )
                            .child(
                                div()
                                    .size(px(16.0))
                                    .rounded(px(5.0))
                                    .border_1()
                                    .border_color(if hr_on { p.accent } else { p.border_solid })
                                    .bg(if hr_on { p.accent } else { rgba(0x00000000).into() })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .when(hr_on, |el| el.child(icon("check", px(11.0), p.on_primary))),
                            ),
                    );
                if active_count > 0 {
                    menu_list = menu_list
                        .child(div().h(px(1.0)).mx(px(4.0)).my(px(2.0)).bg(p.border))
                        .child(
                            div()
                                .id("bq-clear")
                                .w_full()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(p.high))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.browse_lossless_filter = false;
                                    this.browse_hi_res_only = false;
                                    this.browse_page = 0;
                                    this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.soft)
                                        .child(if en { "Clear filters" } else { "Hapus filter" }),
                                ),
                        );
                }
                let q_menu = surface_card(p, neu)
                    .absolute()
                    .top(px(36.0))
                    .right_0()
                    .rounded(px(14.0))
                    .bg(p.low)
                    .border_color(p.border)
                    .shadow(p.neu_float())
                    .overflow_hidden()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .child(menu_list);
                q_wrap = q_wrap.child(gpui::deferred(q_menu).with_priority(100));
            }
            q_wrap
        });
    }

    let mut filter_bar = surface_card(p, neu)
        .rounded(px(16.0))
        .px(px(12.0))
        .py(px(8.0))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .occlude()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(scope_group)
        .child(right_group);
    if is_pinned {
        filter_bar = filter_bar
            .bg(p.glass_strong)
            .border_color(p.border_solid)
            .shadow(p.neu_float());
    }
    let floating_toolbar = div()
        .absolute()
        .left(px(pad_x))
        .right(px(pad_x))
        .top(px(sticky_top))
        .child(filter_bar);

    let mut tracks_scrollbar: Option<AnyElement> = None;

    if in_col_playlists_grid {
        let q = app.browse_search.trim().to_ascii_lowercase();
        let pls: Vec<_> = app
            .playlists
            .iter()
            .filter(|pl| {
                q.is_empty()
                    || pl.name.to_ascii_lowercase().contains(&q)
                    || pl.description.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        if pls.is_empty() {
            scroll = scroll.child(
                surface_card(p, neu)
                    .flex_shrink_0()
                    .p(px(36.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_color(p.soft)
                            .child(if app.playlists.is_empty() {
                                if en {
                                    "No playlists yet. Create and manage playlists in Collections."
                                } else {
                                    "Belum ada playlist. Buat dan kelola playlist di halaman Koleksi."
                                }
                            } else if en {
                                "No matching playlists."
                            } else {
                                "Tidak ada playlist yang cocok."
                            }),
                    )
                    .when(app.playlists.is_empty(), |el| {
                        el.child(
                            secondary_btn(
                                "browse-open-collections-mgr",
                                if en {
                                    "Open Collections Manager"
                                } else {
                                    "Buka Kelola Koleksi"
                                },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.collections_tab = "playlists".into();
                                this.navigate(Route::Collections);
                                cx.notify();
                            })),
                        )
                    }),
            );
        } else {
            let cols = ((inner_w + 14.0) / 230.0).floor().clamp(2.0, 5.0) as u16;
            let mut grid = div()
                .flex_shrink_0()
                .w_full()
                .grid()
                .grid_cols(cols)
                .gap(px(14.0));
            for (i, pl) in pls.into_iter().enumerate() {
                let pl_open = pl.clone();
                let desc = pl.description.trim().to_string();
                grid = grid.child(
                    surface_card(p, neu)
                        .id(SharedString::from(format!("bcol-pl-{i}")))
                        .p(px(16.0))
                        .rounded(px(16.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(p.high).border_color(p.accent_border))
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_browse_playlist(pl_open.clone());
                            this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(10.0))
                                .child(
                                    recessed_box(p, neu)
                                        .size(px(44.0))
                                        .rounded(px(12.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(icon("playlist", px(22.0), p.accent)),
                                )
                                .child(badge_pill(
                                    format!("{} {}", pl.track_count, tr("tracks", en)),
                                    "default",
                                    p,
                                )),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .text_size(px(14.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .truncate()
                                        .child(pl.name.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(p.soft)
                                        .truncate()
                                        .child(if desc.is_empty() {
                                            if en {
                                                "Click to browse tracks".to_string()
                                            } else {
                                                "Klik untuk melihat daftar lagu".to_string()
                                            }
                                        } else {
                                            desc
                                        }),
                                ),
                        ),
                );
            }
            scroll = scroll.child(grid);
        }
    } else if !in_collections && app.browse_tab == "albums" {
        let albums = app.filtered_albums();
        let total = albums.len();

        if total == 0 {
            scroll = scroll.child(
                surface_card(p, neu)
                    .flex_shrink_0()
                    .p(px(36.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(p.soft)
                    .child(tr("no_matching_albums", en)),
            );
        } else {
            // Jumlah kolom & ukuran sampul 1:1 adaptif (bezel tipis + hover taktil!)
            let cols = ((inner_w + 14.0) / 168.0).floor().clamp(3.0, 8.0) as u16;
            let card_w = (inner_w - 14.0 * (cols.saturating_sub(1) as f32)) / (cols as f32);
            let art_sz: f32 = (card_w - 16.0).clamp(96.0, 260.0);

            let mut grid = div()
                .flex_shrink_0()
                .w_full()
                .grid()
                .grid_cols(cols)
                .gap(px(14.0));
            for (i, alb) in albums.iter().enumerate() {
                let is_own_vault = alb.scope == "personal"
                    && app.vault_tracks.iter().any(|t| track_matches_album(t, alb));
                let is_pub_vault = alb.scope == "personal" && !is_own_vault;
                let sub_col = if alb.scope == "personal" {
                    p.vault
                } else if alb.scope == "local" {
                    p.accent
                } else {
                    p.soft
                };
                let spec_tail = if is_pub_vault {
                    if en {
                        "Public Vault".to_string()
                    } else {
                        "Vault Publik".to_string()
                    }
                } else if alb.scope == "personal" {
                    "Vault".to_string()
                } else if alb.scope == "local" {
                    "Local".to_string()
                } else if alb.year > 0 {
                    alb.year.to_string()
                } else {
                    format!("{} tracks", alb.track_count)
                };
                grid = grid.child(render_album_card(
                    app,
                    "balb",
                    i,
                    alb,
                    art_sz,
                    format!("{} · {spec_tail}", alb.artist),
                    sub_col,
                    p,
                    neu,
                    cx,
                ));
            }
            scroll = scroll.child(grid);
        }
    } else {
        let tracks = all_filtered_tracks;
        let total = tracks.len();
        let in_open_playlist =
            in_collections && app.browse_collection_tab == "playlists" && !app.browse_playlist_id.is_empty();
        let in_col_favorites = in_collections && app.browse_collection_tab == "favorites";

        if in_open_playlist {
            let pl_total_ms: u64 = tracks.iter().map(|t| t.duration_ms.max(0) as u64).sum();
            let trks_dl = tracks.clone();
            let dl_count = tracks
                .iter()
                .filter(|t| app.is_download_permitted(t) && !app.cached_ids.contains(&t.id))
                .count();
            let pl_desc = app.browse_playlist_desc.trim().to_string();
            scroll = scroll.child(
                surface_card(p, neu)
                    .flex_shrink_0()
                    .p(px(16.0))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .min_w_0()
                            .flex_1()
                            .child(
                                icon_btn("bcol-pl-back", "chevron_left", 34.0, false, p, neu)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.close_browse_playlist();
                                        this.browse_scroll.set_offset(point(px(0.0), px(0.0)));
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.ink)
                                            .truncate()
                                            .child(app.browse_playlist_name.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(p.soft)
                                            .truncate()
                                            .child(if pl_desc.is_empty() {
                                                format!(
                                                    "{total} {} · {}",
                                                    tr("tracks", en),
                                                    format_ms(pl_total_ms)
                                                )
                                            } else {
                                                format!(
                                                    "{pl_desc} · {total} {} · {}",
                                                    tr("tracks", en),
                                                    format_ms(pl_total_ms)
                                                )
                                            }),
                                    ),
                            ),
                    )
                    .when(dl_count > 0, |el| {
                        el.child(
                            secondary_btn(
                                "bcol-pl-dl-all",
                                format!("Offline ({dl_count})"),
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.enqueue_downloads(trks_dl.clone());
                                cx.notify();
                            })),
                        )
                    }),
            );
        }

        let list_title = if in_open_playlist {
            tr("track_list", en)
        } else if in_col_favorites {
            if en { "Favorites" } else { "Favorit" }
        } else if en {
            "All Tracks"
        } else {
            "Semua Lagu"
        };

        if in_open_playlist && app.browse_playlist_loading && total == 0 {
            scroll = scroll.child(
                surface_card(p, neu)
                    .flex_shrink_0()
                    .p(px(36.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.0))
                    .text_color(p.soft)
                    .child(icon("refresh", px(16.0), p.accent))
                    .child(tr("loading_tracks", en)),
            );
        } else if in_open_playlist && !app.browse_playlist_error.is_empty() && total == 0 {
            let err_txt = app.browse_playlist_error.clone();
            let retry_pl = app
                .playlists
                .iter()
                .find(|pl| pl.id == app.browse_playlist_id)
                .cloned()
                .unwrap_or(banksal_core::PlaylistSummary {
                    id: app.browse_playlist_id.clone(),
                    name: app.browse_playlist_name.clone(),
                    description: app.browse_playlist_desc.clone(),
                    ..Default::default()
                });
            scroll = scroll.child(
                surface_card(p, neu)
                    .flex_shrink_0()
                    .p(px(32.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(12.0))
                    .child(div().text_color(p.error).child(err_txt))
                    .child(
                        secondary_btn(
                            "bcol-pl-retry",
                            if en { "Retry" } else { "Coba lagi" },
                            false,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.open_browse_playlist(retry_pl.clone());
                            cx.notify();
                        })),
                    ),
            );
        } else if total == 0 {
            scroll = scroll.child(
                surface_card(p, neu)
                    .flex_shrink_0()
                    .p(px(36.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(p.soft)
                    .child(if in_col_favorites && app.favorite_tracks.is_empty() {
                        tr("no_favorites", en)
                    } else if in_open_playlist && app.browse_playlist_tracks.is_empty() {
                        if en {
                            "This playlist has no tracks yet."
                        } else {
                            "Playlist ini belum memiliki lagu."
                        }
                    } else {
                        tr("no_matching_tracks", en)
                    }),
            );
        } else {
            // Virtualisasi jendela baris: hanya merender baris yang terlihat + overscan,
            // dan tanpa tracks.clone() per baris agar RAM & CPU tetap sangat rendah!
            const ROW_H: f32 = 54.0;
            const ROW_GAP: f32 = 4.0;
            const ROW_STRIDE: f32 = ROW_H + ROW_GAP;
            const OVERSCAN: usize = 6;

            let list_top_y =
                header_rest_top + toolbar_spacer_h + if in_open_playlist { 148.0 } else { 62.0 };
            let vp_h = (app.viewport_h - 104.0).max(360.0);
            let list_scroll = (scroll_top - list_top_y).max(0.0);
            let first_idx = ((list_scroll / ROW_STRIDE).floor() as usize)
                .saturating_sub(OVERSCAN)
                .min(total);
            let vis_count = ((vp_h / ROW_STRIDE).ceil() as usize) + OVERSCAN * 2;
            let end_idx = (first_idx + vis_count).min(total);
            let top_pad_h = first_idx as f32 * ROW_STRIDE;
            let bot_pad_h = (total.saturating_sub(end_idx)) as f32 * ROW_STRIDE;

            let mut card = surface_card(p, neu)
                .flex_shrink_0()
                .p(px(16.0))
                .flex()
                .flex_col()
                .gap(px(ROW_GAP))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(6.0))
                        .pb(px(4.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(list_title),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(p.soft)
                                .child(format!("{total} {}", tr("tracks", en))),
                        ),
                )
                .child(hairline(p));

            if top_pad_h > 0.5 {
                card = card.child(div().flex_shrink_0().w_full().h(px(top_pad_h)));
            }
            for idx in first_idx..end_idx {
                let trk = &tracks[idx];
                card = card.child(render_browse_track_row(app, idx, trk, ROW_H, p, neu, cx));
            }
            if bot_pad_h > 0.5 {
                card = card.child(div().flex_shrink_0().w_full().h(px(bot_pad_h)));
            }
            scroll = scroll.child(card);

            // Scrollbar vertikal terlihat & bisa di-klik / drag di mode Tracks
            let est_total_h = list_top_y + total as f32 * ROW_STRIDE + 140.0;
            let max_scroll = f32::from(app.browse_scroll.max_offset().y)
                .max((est_total_h - vp_h).max(0.0));
            if max_scroll > 12.0 {
                let bar_top = sticky_top + toolbar_spacer_h + 6.0;
                let bar_bottom = 94.0_f32;
                let bar_h = (app.viewport_h - 46.0 - bar_top - bar_bottom).max(120.0);
                let ratio_vis = (vp_h / (vp_h + max_scroll)).clamp(0.06, 0.90);
                let thumb_h = (bar_h * ratio_vis).clamp(38.0, bar_h);
                let scroll_frac = (scroll_top / max_scroll).clamp(0.0, 1.0);
                let thumb_top = (bar_h - thumb_h) * scroll_frac;
                let sb_bounds = app.browse_scrollbar_bounds.clone();
                let dragging = app.browse_scrollbar_dragging;
                let sb_probe = canvas(
                    move |bounds, _window, _cx| {
                        sb_bounds.set(bounds);
                    },
                    move |_bounds, _, _window, _cx| {},
                )
                .absolute()
                .inset_0();

                tracks_scrollbar = Some(
                    div()
                        .id("browse-tracks-scrollbar")
                        .absolute()
                        .right(px(6.0))
                        .top(px(bar_top))
                        .bottom(px(bar_bottom))
                        .w(px(14.0))
                        .flex()
                        .justify_center()
                        .cursor_pointer()
                        .occlude()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                this.browse_scrollbar_dragging = true;
                                this.update_browse_scroll_from_y(ev.position.y);
                                cx.notify();
                            }),
                        )
                        .child(sb_probe)
                        .child(
                            div()
                                .relative()
                                .w(px(6.0))
                                .h_full()
                                .rounded(px(999.0))
                                .bg(p.low.opacity(0.65))
                                .child(
                                    div()
                                        .absolute()
                                        .top(px(thumb_top))
                                        .left_0()
                                        .right_0()
                                        .h(px(thumb_h))
                                        .rounded(px(999.0))
                                        .bg(p.accent.opacity(if dragging { 0.95 } else { 0.58 }))
                                        .hover(|s| s.bg(p.accent.opacity(0.88))),
                                ),
                        )
                        .into_any_element(),
                );
            }
        }
    }

    let mut outer = div()
        .relative()
        .flex_1()
        .w_full()
        .h_full()
        .overflow_hidden()
        .child(scroll)
        .child(floating_toolbar);
    if let Some(sb) = tracks_scrollbar {
        outer = outer.child(sb);
    }
    outer.into_any_element()
}

fn render_browse_track_row(
    app: &mut BanksalApp,
    index: usize,
    track: &PlayerTrack,
    row_h: f32,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> gpui::Stateful<gpui::Div> {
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
        .id(SharedString::from(format!("btrk-{index}-row")))
        .flex_shrink_0()
        .w_full()
        .h(px(row_h))
        .px(px(10.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(if is_cur {
            p.accent_border
        } else {
            rgba(0x00000000).into()
        })
        .bg(if is_cur {
            if neu {
                p.lowest
            } else {
                p.accent_soft
            }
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
            .id(SharedString::from(format!("btrk-{index}")))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(10.0))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                let list = this.filtered_tracks();
                if index < list.len() {
                    this.play_queue(list, index);
                    cx.notify();
                }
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
            .child(cover_box(cover, 36.0, 8.0, p))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.5))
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
                    .id(SharedString::from(format!("btrk-{index}-fav")))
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
                        .id(SharedString::from(format!("btrk-{index}-dl")))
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
                    .id(SharedString::from(format!("btrk-{index}-more")))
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

// ─── Album Detail View (1:1 BrowseView.svelte N09) ───────────────────────────────

pub fn render_album_detail(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let Some(alb) = app.detail_album.clone() else {
        return div()
            .p(px(24.0))
            .text_color(p.soft)
            .child(tr("album_not_found", en))
            .into_any_element();
    };
    let cov = app.request_cover(&alb.cover_hash);
    let tracks = app.detail_tracks.clone();
    let total_ms: u64 = tracks.iter().map(|t| t.duration_ms.max(0) as u64).sum();
    let back_label = app.album_return_route.label(app.is_english());
    let is_playing_alb = app.is_current_album(&alb.album, &alb.artist);
    let playing = app.is_playing();
    let tick = app.tick_counter;

    let downloadable_count = tracks
        .iter()
        .filter(|t| app.is_download_permitted(t) && !app.cached_ids.contains(&t.id))
        .count();
    let all_blocked = !tracks.is_empty()
        && alb.scope != "local"
        && tracks
            .iter()
            .all(|t| !app.is_download_permitted(t) && !app.cached_ids.contains(&t.id));
    let blocked_by_tier_only = all_blocked
        && tracks
            .iter()
            .all(|t| app.download_denial(t) == crate::state::DownloadDenial::TierUpgradeRequired);

    let mut root = div()
        .id("album-detail-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .px(px(30.0))
        .pt(px(24.0))
        .pb(px(116.0))
        .flex()
        .flex_col()
        .gap(px(20.0));

    root = root.child(
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .id("alb-back-wrap")
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        let target = this.album_return_route;
                        this.navigate(target);
                        cx.notify();
                    }))
                    .child(icon_btn("alb-back-ic", "chevron_left", 34.0, false, p, neu))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(back_label),
                    ),
            )
            .child(badge_pill(
                format!("{} {} · {}", tracks.len(), tr("tracks", en), format_ms(total_ms)),
                "vault",
                p,
            )),
    );

    let trks_play = tracks.clone();
    let trks_shuf = tracks.clone();
    let trks_dl = tracks.clone();

    root = root.child(
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(24.0))
            .child(
                div()
                    .relative()
                    .child(cover_box(cov, 180.0, 20.0, p))
                    .when(is_playing_alb, |el| {
                        el.child(
                            div()
                                .absolute()
                                .right(px(10.0))
                                .bottom(px(10.0))
                                .px(px(8.0))
                                .py(px(5.0))
                                .rounded(px(9.0))
                                .bg(p.accent)
                                .child(equalizer_bars(playing, tick, p.on_primary)),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(28.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .truncate()
                            .child(alb.album.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(p.soft)
                            .child(alb.artist.clone()),
                    )
                    .child({
                        let pub_track = tracks
                            .iter()
                            .find(|t| t.is_public_vault())
                            .or_else(|| {
                                app.library_tracks
                                    .iter()
                                    .find(|t| t.is_public_vault() && track_matches_album(t, &alb))
                            });
                        let (scope_label, scope_variant) = if alb.scope == "local" {
                            (tr("local_music", en).to_string(), "accent")
                        } else if let Some(pt) = pub_track {
                            let credit = pt.public_vault_credit();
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
                            (lbl, "vault")
                        } else if alb.scope == "personal" {
                            (tr("personal_vault", en).to_string(), "accent")
                        } else {
                            (tr("global_catalog", en).to_string(), "accent")
                        };
                        let quality_opt = if tracks.iter().any(|t| t.is_hi_res()) {
                            Some("Hi-Res Lossless".to_string())
                        } else if tracks.iter().any(|t| t.is_lossless()) {
                            Some("Lossless".to_string())
                        } else {
                            tracks.first().map(|t| t.quality_label())
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(badge_pill(scope_label, scope_variant, p))
                            .when_some(quality_opt, |el, ql| el.child(badge_pill(ql, "default", p)))
                    })
                    .child(
                        div()
                            .pt(px(6.0))
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                primary_btn(
                                    "alb-play-all",
                                    format!("▶ {}", tr("play", en)),
                                    p,
                                    neu,
                                )
                                .when(tracks.is_empty(), |b| b.opacity(0.45))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !trks_play.is_empty() {
                                        this.shuffle_on = false;
                                        this.play_queue(trks_play.clone(), 0);
                                        cx.notify();
                                    }
                                })),
                            )
                            .child(
                                secondary_btn("alb-shuffle-all", tr("shuffle", en), false, p, neu)
                                    .when(tracks.is_empty(), |b| b.opacity(0.45))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !trks_shuf.is_empty() {
                                            this.shuffle_on = true;
                                            this.play_queue(trks_shuf.clone(), 0);
                                            cx.notify();
                                        }
                                    })),
                            )
                            .when(alb.scope != "local" && !tracks.is_empty(), |el| {
                                el.child(
                                    secondary_btn(
                                        "alb-dl-all",
                                        if all_blocked {
                                            if blocked_by_tier_only {
                                                tr("dl_tier_upgrade_short", en).to_string()
                                            } else {
                                                tr("stream_only", en).to_string()
                                            }
                                        } else if downloadable_count > 0 {
                                            format!("Offline ({downloadable_count})")
                                        } else {
                                            tr("saved_offline", en).to_string()
                                        },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .when(all_blocked, |b| {
                                        b.opacity(if blocked_by_tier_only { 0.85 } else { 0.60 })
                                            .when(blocked_by_tier_only, |el| {
                                                el.border_color(p.accent_border).text_color(p.accent)
                                            })
                                    })
                                    .when(all_blocked || downloadable_count > 0, |b| {
                                        b.on_click(cx.listener(move |this, _, _, cx| {
                                            this.enqueue_downloads(trks_dl.clone());
                                            cx.notify();
                                        }))
                                    }),
                                )
                            }),
                    ),
            ),
    );

    let mut list_card = surface_card(p, neu)
        .flex_shrink_0()
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(6.0))
                .pb(px(4.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(tr("track_list", en)),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.soft)
                        .child(format!("{} {}", tracks.len(), tr("tracks", en))),
                ),
        )
        .child(hairline(p));

    if app.detail_loading && tracks.is_empty() {
        list_card = list_card.child(
            div()
                .p(px(20.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_color(p.soft)
                .child(icon("refresh", px(16.0), p.accent))
                .child(tr("loading_tracks", en)),
        );
    } else if tracks.is_empty() {
        list_card = list_card.child(
            div()
                .p(px(20.0))
                .text_color(p.soft)
                .child(tr("no_album_tracks", en)),
        );
    } else {
        for (i, trk) in tracks.iter().enumerate() {
            list_card = list_card.child(render_track_row(
                app,
                SharedString::from(format!("alb-trk-{i}")),
                i,
                trk,
                tracks.clone(),
                p,
                neu,
                cx,
            ));
        }
    }

    root = root.child(list_card);
    root.into_any_element()
}
