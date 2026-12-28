use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    danger_btn, neu_pill, pagination_bar, primary_btn, recessed_box, render_track_row,
    secondary_btn, surface_card, text_input_box,
};
use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{format_ms, ActiveInput, BanksalApp};
use crate::theme::Palette;

const PER_PAGE: usize = 25;

pub fn render_collections(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let tab = app.collections_tab.clone();
    let q = app.collections_search.trim().to_ascii_lowercase();

    let active_play_list = match tab.as_str() {
        "favorites" => app.favorite_tracks.clone(),
        "history" => app.history_items.iter().map(|h| h.track.clone()).collect(),
        _ => app.playlist_tracks.clone(),
    };

    let mut root = div()
        .id("collections-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .px(px(36.0))
        .pt(px(22.0))
        .pb(px(116.0))
        .flex()
        .flex_col()
        .gap(px(16.0));

    // ─── Header 1:1 Image 13 ───
    let play_col = active_play_list.clone();
    root = root.child(
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(32.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child(if en { "Collections" } else { "Koleksi" }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.soft)
                            .child(if en {
                                "Playlists, favorites, and listening history"
                            } else {
                                "Playlist, favorit, dan riwayat mendengarkan"
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div().w(px(230.0)).child(text_input_box(
                            app,
                            "col-search-in",
                            ActiveInput::CollectionsSearch,
                            if en { "Search playlists…" } else { "Cari koleksi…" },
                            false,
                            p,
                            neu,
                            cx,
                        )),
                    )
                    .child({
                        let is_empty = play_col.is_empty();
                        primary_btn(
                            "col-play-all",
                            if en { "▶ Play collection" } else { "▶ Putar koleksi" },
                            p,
                            neu,
                        )
                        .when(is_empty, |el| el.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !play_col.is_empty() {
                                this.play_queue(play_col.clone(), 0);
                                cx.notify();
                            }
                        }))
                    }),
            ),
    );

    // ─── Tabs di bawah header kiri (1:1 Image 13) ───
    root = root.child(
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                neu_pill(
                    "col-tab-pl",
                    format!("Playlists ({})", app.playlists.len()),
                    tab == "playlists",
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.collections_tab = "playlists".into();
                    this.collections_page = 0;
                    cx.notify();
                })),
            )
            .child(
                neu_pill(
                    "col-tab-fav",
                    format!(
                        "{} ({})",
                        if en { "Favorites" } else { "Favorit" },
                        app.favorite_tracks.len()
                    ),
                    tab == "favorites",
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.collections_tab = "favorites".into();
                    this.collections_page = 0;
                    cx.notify();
                })),
            )
            .child(
                neu_pill(
                    "col-tab-hist",
                    format!(
                        "{} ({})",
                        if en { "History" } else { "Riwayat" },
                        app.history_items.len()
                    ),
                    tab == "history",
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.collections_tab = "history".into();
                    this.collections_page = 0;
                    cx.notify();
                })),
            ),
    );

    if tab == "playlists" {
        let pls: Vec<_> = app
            .playlists
            .iter()
            .filter(|pl| q.is_empty() || pl.name.to_ascii_lowercase().contains(&q))
            .cloned()
            .collect();
        let selected_id = app.selected_playlist_id.clone();

        // Kolom Kiri: Daftar Playlist (atau detail playlist terpilih)
        let wide_pl = app.content_width() >= 980.0;
        let mut left = surface_card(p, neu)
            .when(wide_pl, |el| el.flex_1().min_w_0())
            .when(!wide_pl, |el| el.w_full())
            .p(px(20.0))
            .flex()
            .flex_col()
            .gap(px(10.0));

        if pls.is_empty() {
            left = left
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en { "No playlists yet" } else { "Belum ada playlist" }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.soft)
                        .child(if en {
                            "Create a playlist from the panel on the right to organize your Global and Vault tracks."
                        } else {
                            "Buat playlist dari panel di sebelah kanan untuk mengelompokkan lagu Global dan Vault."
                        }),
                );
        } else {
            for pl in pls {
                let active = pl.id == selected_id;
                let pl_id = pl.id.clone();
                let pl_name = pl.name.clone();
                let pl_edit = pl.clone();
                let pl_del_id = pl.id.clone();
                left = left.child(
                    recessed_box(p, neu)
                        .id(SharedString::from(format!("pl-row-{}", pl.id)))
                        .p(px(12.0))
                        .when(active, |el| el.border_color(p.accent_border))
                        .cursor_pointer()
                        .hover(|s| s.bg(p.high))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.selected_playlist_id == pl_id {
                                this.playlist_req_gen = this.playlist_req_gen.wrapping_add(1);
                                this.selected_playlist_id.clear();
                                this.selected_playlist_name.clear();
                                this.playlist_tracks.clear();
                            } else {
                                this.open_playlist(pl_id.clone(), pl_name.clone());
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(icon(
                                    "playlist",
                                    px(18.0),
                                    if active { p.accent } else { p.soft },
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(if active { p.accent } else { p.ink })
                                                .truncate()
                                                .child(pl.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(p.soft)
                                                .truncate()
                                                .child(if pl.description.trim().is_empty() {
                                                    format!("{} {}", pl.track_count, tr("tracks", en))
                                                } else {
                                                    format!(
                                                        "{} {} · {}",
                                                        pl.track_count,
                                                        tr("tracks", en),
                                                        pl.description.trim()
                                                    )
                                                }),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .child(icon(
                                    if active { "chevron_down" } else { "chevron_right" },
                                    px(16.0),
                                    if active { p.accent } else { p.soft },
                                ))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("pl-edit-{}", pl.id)))
                                        .size(px(28.0))
                                        .rounded(px(8.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(p.high))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.start_edit_playlist(pl_edit.clone());
                                            cx.notify();
                                        }))
                                        .child(icon("edit", px(14.0), p.soft)),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("pl-del-{}", pl.id)))
                                        .size(px(28.0))
                                        .rounded(px(8.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(p.error_bg))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.delete_playlist(pl_del_id.clone());
                                            cx.notify();
                                        }))
                                        .child(icon("trash", px(14.0), p.error)),
                                ),
                        ),
                );
            }

            if !app.editing_playlist_id.is_empty() {
                left = left.child(
                    recessed_box(p, neu)
                        .w_full()
                        .p(px(14.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .child(if en { "Edit playlist" } else { "Ubah playlist" }),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .child(if en { "Name" } else { "Nama" }),
                        )
                        .child(text_input_box(
                            app,
                            "pl-edit-name-input",
                            ActiveInput::PlaylistEditName,
                            if en { "Playlist name" } else { "Nama playlist" },
                            false,
                            p,
                            neu,
                            cx,
                        ))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .child(if en { "Description" } else { "Deskripsi" }),
                        )
                        .child(text_input_box(
                            app,
                            "pl-edit-note-input",
                            ActiveInput::PlaylistEditNote,
                            if en { "Optional" } else { "Opsional" },
                            false,
                            p,
                            neu,
                            cx,
                        ))
                        .child(
                            div()
                                .pt(px(4.0))
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap(px(8.0))
                                .child(
                                    secondary_btn(
                                        "pl-edit-cancel",
                                        if en { "Cancel" } else { "Batal" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cancel_edit_playlist();
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    primary_btn(
                                        "pl-edit-save",
                                        if en { "Save" } else { "Simpan" },
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.save_edit_playlist();
                                        cx.notify();
                                    })),
                                ),
                        ),
                );
            }

            if !selected_id.is_empty() {
                let trks = app.playlist_tracks.clone();
                let trks_play = trks.clone();
                let del_id = selected_id.clone();
                let active_pl_opt = app.playlists.iter().find(|x| x.id == selected_id).cloned();
                let active_desc = active_pl_opt
                    .as_ref()
                    .map(|x| x.description.trim().to_string())
                    .unwrap_or_default();
                left = left.child(
                    div()
                        .pt(px(10.0))
                        .border_t_1()
                        .border_color(p.border_soft)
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
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .truncate()
                                        .child(app.selected_playlist_name.clone()),
                                )
                                .when(!active_desc.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(p.soft)
                                            .truncate()
                                            .child(active_desc.clone()),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .when(!trks.is_empty(), |el| {
                                    el.child(
                                        primary_btn("pl-play-all", tr("play", en), p, neu).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.play_queue(trks_play.clone(), 0);
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                })
                                .when_some(active_pl_opt, |el, pl_obj| {
                                    el.child(
                                        secondary_btn(
                                            "pl-edit-active",
                                            if en { "Edit" } else { "Ubah" },
                                            false,
                                            p,
                                            neu,
                                        )
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.start_edit_playlist(pl_obj.clone());
                                            cx.notify();
                                        })),
                                    )
                                })
                                .child(danger_btn("pl-del-active", tr("delete", en), p, neu).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.delete_playlist(del_id.clone());
                                        cx.notify();
                                    }),
                                )),
                        ),
                );
                for (i, trk) in trks.iter().enumerate() {
                    left = left.child(render_track_row(
                        app,
                        SharedString::from(format!("pl-trk-{i}")),
                        i,
                        trk,
                        trks.clone(),
                        p,
                        neu,
                        cx,
                    ));
                }
            }
        }

        // Kolom Kanan (360px): New playlist card + Recent favorites card (1:1 Image 13!)
        let favs_preview = app.favorite_tracks.clone();
        let favs_play_btn = favs_preview.clone();
        let mut recent_favs_card = surface_card(p, neu)
            .w_full()
            .p(px(18.0))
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
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(if en { "Recent favorites" } else { "Favorit terbaru" }),
                    )
                    .when(!favs_preview.is_empty(), |el| {
                        el.child(
                            secondary_btn("col-rfav-play", "▶ Play", false, p, neu).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.play_queue(favs_play_btn.clone(), 0);
                                    cx.notify();
                                }),
                            ),
                        )
                    }),
            );

        for (i, f) in favs_preview.iter().take(5).enumerate() {
            let list_c = favs_preview.clone();
            recent_favs_card = recent_favs_card.child(
                div()
                    .id(SharedString::from(format!("col-rfav-{i}")))
                    .w_full()
                    .py(px(6.0))
                    .px(px(6.0))
                    .rounded(px(10.0))
                    .hover(|s| s.bg(p.high))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.play_queue(list_c.clone(), i);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .w(px(18.0))
                            .text_size(px(11.5))
                            .text_color(p.placeholder)
                            .child(format!("{}.", i + 1)),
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
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .truncate()
                                    .child(f.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .text_color(p.soft)
                                    .truncate()
                                    .child(format!("{} · {}", f.artist, f.quality_label())),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(p.soft)
                            .child(format_ms(f.duration_ms.max(0) as u64)),
                    ),
            );
        }
        recent_favs_card = recent_favs_card.child(
            div()
                .pt(px(4.0))
                .text_size(px(11.0))
                .text_color(p.placeholder)
                .child(format!(
                    "{} favorite tracks saved to this account.",
                    favs_preview.len()
                )),
        );

        let right_col = div()
            .when(wide_pl, |el| el.w(px(360.0)).flex_shrink_0())
            .when(!wide_pl, |el| el.w_full())
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                surface_card(p, neu)
                    .w_full()
                    .p(px(18.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(if en { "New playlist" } else { "Playlist baru" }),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.soft)
                            .child(if en { "Name" } else { "Nama" }),
                    )
                    .child(text_input_box(
                        app,
                        "col-new-pl-input",
                        ActiveInput::NewPlaylistName,
                        "e.g. Late Night",
                        false,
                        p,
                        neu,
                        cx,
                    ))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.soft)
                            .child(if en { "Note" } else { "Catatan" }),
                    )
                    .child(text_input_box(
                        app,
                        "col-new-pl-note",
                        ActiveInput::NewPlaylistNote,
                        "Optional",
                        false,
                        p,
                        neu,
                        cx,
                    ))
                    .child(
                        div().pt(px(4.0)).w_full().child(
                            primary_btn(
                                "col-create-pl-btn",
                                if en { "+ Create playlist" } else { "+ Buat playlist" },
                                p,
                                neu,
                            )
                            .w_full()
                            .on_click(cx.listener(|this, _, _, cx| {
                                let name = std::mem::take(&mut this.new_playlist_name);
                                let note = std::mem::take(&mut this.new_playlist_note);
                                this.create_playlist_with_desc(name, note, Vec::new());
                                cx.notify();
                            })),
                        ),
                    ),
            )
            .child(recent_favs_card);

        root = root.child(
            div()
                .flex_shrink_0()
                .w_full()
                .flex()
                .when(wide_pl, |el| el.items_start())
                .when(!wide_pl, |el| el.flex_col().items_stretch())
                .gap(px(20.0))
                .child(left)
                .child(right_col),
        );
    } else if tab == "favorites" {
        let favs: Vec<_> = app
            .favorite_tracks
            .iter()
            .filter(|t| {
                q.is_empty()
                    || t.title.to_ascii_lowercase().contains(&q)
                    || t.artist.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        let total = favs.len();
        let total_pages = (total + PER_PAGE - 1) / PER_PAGE.max(1);
        let page = app.collections_page.min(total_pages.saturating_sub(1));
        let start = page * PER_PAGE;
        let end = (start + PER_PAGE).min(total);

        let mut card = surface_card(p, neu)
            .flex_shrink_0()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(4.0));
        if total == 0 {
            card = card.child(
                div()
                    .p(px(24.0))
                    .text_color(p.soft)
                    .child(tr("no_favorites", en)),
            );
        } else {
            for idx in start..end {
                card = card.child(render_track_row(
                    app,
                    SharedString::from(format!("fav-trk-{idx}")),
                    idx,
                    &favs[idx],
                    favs.clone(),
                    p,
                    neu,
                    cx,
                ));
            }
        }
        root = root.child(card);
        root = root.child(div().flex_shrink_0().child(pagination_bar(
            "fav-pg",
            page,
            total_pages,
            total,
            en,
            p,
            neu,
            |this, _| this.collections_page = this.collections_page.saturating_sub(1),
            |this, _| this.collections_page += 1,
            cx,
        )));
    } else {
        let tracks: Vec<_> = app
            .history_items
            .iter()
            .map(|h| h.track.clone())
            .filter(|t| {
                q.is_empty()
                    || t.title.to_ascii_lowercase().contains(&q)
                    || t.artist.to_ascii_lowercase().contains(&q)
            })
            .collect();
        let total = tracks.len();
        let total_pages = (total + PER_PAGE - 1) / PER_PAGE.max(1);
        let page = app.collections_page.min(total_pages.saturating_sub(1));
        let start = page * PER_PAGE;
        let end = (start + PER_PAGE).min(total);

        let mut card = surface_card(p, neu)
            .flex_shrink_0()
            .p(px(16.0))
            .flex()
            .flex_col()
            .gap(px(4.0));
        if total == 0 {
            card = card.child(
                div()
                    .p(px(24.0))
                    .text_color(p.soft)
                    .child(tr("no_history", en)),
            );
        } else {
            for idx in start..end {
                card = card.child(render_track_row(
                    app,
                    SharedString::from(format!("hist-trk-{idx}")),
                    idx,
                    &tracks[idx],
                    tracks.clone(),
                    p,
                    neu,
                    cx,
                ));
            }
        }
        root = root.child(card);
        root = root.child(div().flex_shrink_0().child(pagination_bar(
            "hist-pg",
            page,
            total_pages,
            total,
            en,
            p,
            neu,
            |this, _| this.collections_page = this.collections_page.saturating_sub(1),
            |this, _| this.collections_page += 1,
            cx,
        )));
    }

    root.into_any_element()
}
