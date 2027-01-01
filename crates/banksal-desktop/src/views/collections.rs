use banksal_core::PlayerTrack;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgba, AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    badge_pill, cover_box, danger_btn, hairline, neu_pill, pagination_bar, primary_btn,
    quality_badge, recessed_box, secondary_btn, surface_card, text_input_box,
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

    // Management Header (matching Vault: title, subtitle, search, Refresh)
    root = root.child(
        div()
            .flex_shrink_0()
            .flex()
            .flex_wrap()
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
                                "Manage playlists, favorites, and bulk track cleanup"
                            } else {
                                "Kelola playlist, favorit, dan hapus beberapa lagu sekaligus"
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
                            if en {
                                "Search collections…"
                            } else {
                                "Cari koleksi…"
                            },
                            false,
                            p,
                            neu,
                            cx,
                        )),
                    )
                    .child(
                        secondary_btn(
                            "col-refresh",
                            if en { "Refresh" } else { "Segarkan" },
                            false,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_collections();
                            if !this.selected_playlist_id.is_empty() {
                                let pid = this.selected_playlist_id.clone();
                                let name = this.selected_playlist_name.clone();
                                this.open_playlist(pid, name);
                            }
                            cx.notify();
                        })),
                    ),
            ),
    );

    // Tabs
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
            .filter(|pl| {
                q.is_empty()
                    || pl.name.to_ascii_lowercase().contains(&q)
                    || pl.description.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        let selected_id = app.selected_playlist_id.clone();
        let selected_pl = app
            .playlists
            .iter()
            .find(|pl| pl.id == selected_id)
            .cloned();
        let wide_pl = app.content_width() >= 980.0;

        let mut left = surface_card(p, neu)
            .when(wide_pl, |el| el.flex_1().min_w_0())
            .when(!wide_pl, |el| el.w_full())
            .p(px(20.0))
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
                            .text_size(px(15.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(if en {
                                "Manage Playlists"
                            } else {
                                "Kelola Playlist"
                            }),
                    )
                    .child(badge_pill(
                        if en {
                            format!("{} playlists", app.playlists.len())
                        } else {
                            format!("{} playlist", app.playlists.len())
                        },
                        "default",
                        p,
                    )),
            );

        if pls.is_empty() {
            left = left
                .child(
                    div()
                        .pt(px(4.0))
                        .text_size(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en {
                            "No playlists yet"
                        } else {
                            "Belum ada playlist"
                        }),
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
                let pl_sel = pl.clone();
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
                            this.select_playlist_for_manage(pl_sel.clone());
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
                                .gap(px(6.0))
                                .child(icon(
                                    if active {
                                        "chevron_down"
                                    } else {
                                        "chevron_right"
                                    },
                                    px(16.0),
                                    if active { p.accent } else { p.soft },
                                ))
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

            // Selected playlist tracks manager with multi-select checkboxes (like Vault)
            if !selected_id.is_empty() {
                let trks = app.playlist_tracks.clone();
                let total_trks = trks.len();
                let sel_count = app.collections_selected_positions.len();
                let all_sel = total_trks > 0
                    && (0..total_trks).all(|pos| app.collections_selected_positions.contains(&pos));
                let active_desc = selected_pl
                    .as_ref()
                    .map(|x| x.description.trim().to_string())
                    .unwrap_or_default();
                let busy = app.collections_mutating;

                left = left
                    .child(div().pt(px(6.0)).child(hairline(p)))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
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
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(
                                                div()
                                                    .text_size(px(15.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.ink)
                                                    .truncate()
                                                    .child(app.selected_playlist_name.clone()),
                                            )
                                            .child(badge_pill(
                                                format!("{total_trks} {}", tr("tracks", en)),
                                                "default",
                                                p,
                                            ))
                                            .when(sel_count > 0, |el| {
                                                el.child(badge_pill(
                                                    if en {
                                                        format!("{sel_count} selected")
                                                    } else {
                                                        format!("{sel_count} dipilih")
                                                    },
                                                    "accent",
                                                    p,
                                                ))
                                            }),
                                    )
                                    .when(!active_desc.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(p.soft)
                                                .truncate()
                                                .child(active_desc),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.0))
                                    .when(!all_sel && total_trks > 0, |el| {
                                        el.child(
                                            secondary_btn(
                                                "pl-trk-select-all",
                                                tr("select_all", en),
                                                false,
                                                p,
                                                neu,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                for pos in 0..total_trks {
                                                    this.collections_selected_positions.insert(pos);
                                                }
                                                cx.notify();
                                            })),
                                        )
                                    })
                                    .when(sel_count > 0, |el| {
                                        el.child(
                                            secondary_btn(
                                                "pl-trk-clear-sel",
                                                tr("deselect_all", en),
                                                true,
                                                p,
                                                neu,
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.collections_selected_positions.clear();
                                                cx.notify();
                                            })),
                                        )
                                    })
                                    .when(total_trks > 0, |el| {
                                        let del_lbl = if busy {
                                            if en {
                                                "Removing…".to_string()
                                            } else {
                                                "Menghapus…".to_string()
                                            }
                                        } else if sel_count > 0 {
                                            if en {
                                                format!("Remove ({sel_count})")
                                            } else {
                                                format!("Hapus ({sel_count})")
                                            }
                                        } else {
                                            tr("delete_selected", en).to_string()
                                        };
                                        el.child(
                                            danger_btn("pl-trk-del-sel", del_lbl, p, neu)
                                                .when(sel_count == 0 || busy, |b| b.opacity(0.5))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.remove_selected_playlist_tracks();
                                                    cx.notify();
                                                })),
                                        )
                                    }),
                            ),
                    );

                if app.playlist_loading && trks.is_empty() {
                    left = left.child(
                        div()
                            .p(px(20.0))
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_color(p.soft)
                            .child(icon("refresh", px(16.0), p.accent))
                            .child(tr("loading_tracks", en)),
                    );
                } else if !app.playlist_error.is_empty() && trks.is_empty() {
                    let err_txt = app.playlist_error.clone();
                    let retry_id = selected_id.clone();
                    let retry_name = app.selected_playlist_name.clone();
                    left = left.child(
                        recessed_box(p, neu)
                            .p(px(20.0))
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(10.0))
                            .child(div().text_color(p.error).child(err_txt))
                            .child(
                                secondary_btn(
                                    "col-pl-retry",
                                    if en { "Retry" } else { "Coba lagi" },
                                    false,
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.open_playlist(retry_id.clone(), retry_name.clone());
                                    cx.notify();
                                })),
                            ),
                    );
                } else if trks.is_empty() {
                    left = left.child(
                        recessed_box(p, neu).p(px(20.0)).text_color(p.soft).child(
                            if en {
                                "No tracks in this playlist yet. Add tracks from Browse."
                            } else {
                                "Belum ada lagu di playlist ini. Tambahkan lagu dari halaman Pustaka."
                            },
                        ),
                    );
                } else {
                    for (pos, trk) in trks.iter().enumerate() {
                        let is_sel = app.collections_selected_positions.contains(&pos);
                        left = left.child(render_playlist_manage_row(
                            app,
                            pos,
                            trk,
                            is_sel,
                            p,
                            neu,
                            cx,
                        ));
                    }
                }
            }
        }

        // Right column (360px): Auto-switches between New playlist & Edit selected playlist
        let right_card = if let Some(sel_pl) = selected_pl {
            let del_id = sel_pl.id.clone();
            surface_card(p, neu)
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
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(16.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.ink)
                                        .child(if en {
                                            "Edit playlist"
                                        } else {
                                            "Ubah playlist"
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.soft)
                                        .child(format!(
                                            "{} {}",
                                            sel_pl.track_count,
                                            tr("tracks", en)
                                        )),
                                ),
                        )
                        .child(
                            secondary_btn(
                                "col-switch-new-pl",
                                if en { "+ New" } else { "+ Baru" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.deselect_playlist_manage();
                                cx.notify();
                            })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.soft)
                        .child(if en { "Name" } else { "Nama" }),
                )
                .child(text_input_box(
                    app,
                    "pl-edit-name-input",
                    ActiveInput::PlaylistEditName,
                    if en {
                        "Playlist name"
                    } else {
                        "Nama playlist"
                    },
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
                        .gap(px(8.0))
                        .child(
                            primary_btn(
                                "pl-edit-save",
                                if en { "Save changes" } else { "Simpan perubahan" },
                                p,
                                neu,
                            )
                            .flex_1()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.save_edit_playlist();
                                cx.notify();
                            })),
                        )
                        .child(
                            danger_btn("pl-edit-del", tr("delete", en), p, neu).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.delete_playlist(del_id.clone());
                                    cx.notify();
                                }),
                            ),
                        ),
                )
        } else {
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
                        .child(if en {
                            "New playlist"
                        } else {
                            "Playlist baru"
                        }),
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
                    if en { "Optional" } else { "Opsional" },
                    false,
                    p,
                    neu,
                    cx,
                ))
                .child(
                    div().pt(px(4.0)).w_full().child(
                        primary_btn(
                            "col-create-pl-btn",
                            if en {
                                "+ Create playlist"
                            } else {
                                "+ Buat playlist"
                            },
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
                )
        };

        let right_col = div()
            .when(wide_pl, |el| el.w(px(360.0)).flex_shrink_0())
            .when(!wide_pl, |el| el.w_full())
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(right_card);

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
                    || t.album.to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        let all_fav_ids: Vec<String> = favs.iter().map(|t| t.id.clone()).collect();
        let total = favs.len();
        let visible_selected_ids: Vec<String> = all_fav_ids
            .iter()
            .filter(|id| app.collections_selected_favs.contains(*id))
            .cloned()
            .collect();
        let sel_count = visible_selected_ids.len();
        let all_sel = !all_fav_ids.is_empty() && sel_count == all_fav_ids.len();
        let busy = app.collections_mutating;

        let total_pages = (total + PER_PAGE - 1) / PER_PAGE.max(1);
        let page = app.collections_page.min(total_pages.saturating_sub(1));
        let start = page * PER_PAGE;
        let end = (start + PER_PAGE).min(total);

        let mut card = surface_card(p, neu)
            .flex_shrink_0()
            .p(px(20.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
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
                                    .child(if en {
                                        "Manage Favorites"
                                    } else {
                                        "Kelola Favorit"
                                    }),
                            )
                            .child(badge_pill(
                                format!("{total} {}", tr("tracks", en)),
                                "default",
                                p,
                            ))
                            .when(sel_count > 0, |el| {
                                el.child(badge_pill(
                                    if en {
                                        format!("{sel_count} selected")
                                    } else {
                                        format!("{sel_count} dipilih")
                                    },
                                    "accent",
                                    p,
                                ))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.0))
                            .when(!all_sel && total > 0, |el| {
                                let ids_sel = all_fav_ids.clone();
                                el.child(
                                    secondary_btn(
                                        "fav-select-all",
                                        tr("select_all", en),
                                        false,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        for id in &ids_sel {
                                            this.collections_selected_favs.insert(id.clone());
                                        }
                                        cx.notify();
                                    })),
                                )
                            })
                            .when(sel_count > 0, |el| {
                                let clear_ids = visible_selected_ids.clone();
                                el.child(
                                    secondary_btn(
                                        "fav-clear-sel",
                                        tr("deselect_all", en),
                                        true,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        for id in &clear_ids {
                                            this.collections_selected_favs.remove(id);
                                        }
                                        cx.notify();
                                    })),
                                )
                            })
                            .when(total > 0, |el| {
                                let del_ids = visible_selected_ids.clone();
                                let del_lbl = if busy {
                                    if en {
                                        "Removing…".to_string()
                                    } else {
                                        "Menghapus…".to_string()
                                    }
                                } else if sel_count > 0 {
                                    if en {
                                        format!("Remove ({sel_count})")
                                    } else {
                                        format!("Hapus ({sel_count})")
                                    }
                                } else {
                                    tr("delete_selected", en).to_string()
                                };
                                el.child(
                                    danger_btn("fav-del-sel", del_lbl, p, neu)
                                        .when(sel_count == 0 || busy, |b| b.opacity(0.5))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.remove_selected_favorites(del_ids.clone());
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            )
            .child(hairline(p));

        if total == 0 {
            card = card.child(
                div()
                    .p(px(24.0))
                    .text_color(p.soft)
                    .child(tr("no_favorites", en)),
            );
        } else {
            for idx in start..end {
                let trk = &favs[idx];
                let is_sel = app.collections_selected_favs.contains(&trk.id);
                card = card.child(render_favorite_manage_row(
                    app, idx, trk, is_sel, p, neu, cx,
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
            .p(px(20.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(if en {
                                "Listening History"
                            } else {
                                "Riwayat Mendengarkan"
                            }),
                    )
                    .child(badge_pill(
                        format!("{total} {}", tr("tracks", en)),
                        "default",
                        p,
                    )),
            )
            .child(hairline(p));

        if total == 0 {
            card = card.child(
                div()
                    .p(px(24.0))
                    .text_color(p.soft)
                    .child(tr("no_history", en)),
            );
        } else {
            for idx in start..end {
                card = card.child(render_history_readonly_row(app, idx, &tracks[idx], p));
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

fn render_playlist_manage_row(
    app: &mut BanksalApp,
    pos: usize,
    track: &PlayerTrack,
    is_sel: bool,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let cover = app.request_cover(&track.cover_hash);
    let mut row = div()
        .id(SharedString::from(format!("pl-mtrk-{pos}")))
        .flex_1()
        .min_w_0()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(if is_sel {
            p.accent_border
        } else {
            rgba(0x00000000).into()
        })
        .bg(if is_sel {
            if neu {
                p.lowest
            } else {
                p.accent_soft
            }
        } else {
            rgba(0x00000000).into()
        })
        .hover(|s| s.bg(p.high).border_color(p.border_solid))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(10.0))
        .on_click(cx.listener(move |this, _, _, cx| {
            if !this.collections_selected_positions.remove(&pos) {
                this.collections_selected_positions.insert(pos);
            }
            cx.notify();
        }));
    if is_sel && neu {
        row = row.shadow(p.neu_recessed(px(4.0)));
    }

    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .id(SharedString::from(format!("pl-mchk-{pos}")))
                .size(px(18.0))
                .rounded(px(5.0))
                .bg(if is_sel { p.accent } else { p.base })
                .border_1()
                .border_color(if is_sel { p.accent } else { p.border_solid })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.collections_selected_positions.remove(&pos) {
                        this.collections_selected_positions.insert(pos);
                    }
                    cx.notify();
                }))
                .when(is_sel, |el| {
                    el.child(icon("check", px(12.0), p.on_primary))
                }),
        )
        .child(
            row.child(
                div()
                    .w(px(22.0))
                    .text_size(px(11.5))
                    .text_color(if is_sel { p.accent } else { p.placeholder })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(format!("{}", pos + 1)),
            )
            .child(cover_box(cover, 36.0, 9.0, p))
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
                            .font_weight(if is_sel {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_sel { p.accent } else { p.ink })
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
            )
            .child(quality_badge(track, false, p))
            .child(
                div()
                    .w(px(42.0))
                    .text_size(px(11.5))
                    .text_color(p.soft)
                    .child(format_ms(track.duration_ms.max(0) as u64)),
            ),
        )
}

fn render_favorite_manage_row(
    app: &mut BanksalApp,
    index: usize,
    track: &PlayerTrack,
    is_sel: bool,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let cover = app.request_cover(&track.cover_hash);
    let tid_chk = track.id.clone();
    let tid_row = track.id.clone();
    let mut row = div()
        .id(SharedString::from(format!("fav-mtrk-{index}")))
        .flex_1()
        .min_w_0()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(if is_sel {
            p.accent_border
        } else {
            rgba(0x00000000).into()
        })
        .bg(if is_sel {
            if neu {
                p.lowest
            } else {
                p.accent_soft
            }
        } else {
            rgba(0x00000000).into()
        })
        .hover(|s| s.bg(p.high).border_color(p.border_solid))
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(10.0))
        .on_click(cx.listener(move |this, _, _, cx| {
            if !this.collections_selected_favs.remove(&tid_row) {
                this.collections_selected_favs.insert(tid_row.clone());
            }
            cx.notify();
        }));
    if is_sel && neu {
        row = row.shadow(p.neu_recessed(px(4.0)));
    }

    div()
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .id(SharedString::from(format!("fav-mchk-{index}")))
                .size(px(18.0))
                .rounded(px(5.0))
                .bg(if is_sel { p.accent } else { p.base })
                .border_1()
                .border_color(if is_sel { p.accent } else { p.border_solid })
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.collections_selected_favs.remove(&tid_chk) {
                        this.collections_selected_favs.insert(tid_chk.clone());
                    }
                    cx.notify();
                }))
                .when(is_sel, |el| {
                    el.child(icon("check", px(12.0), p.on_primary))
                }),
        )
        .child(
            row.child(
                div()
                    .w(px(22.0))
                    .text_size(px(11.5))
                    .text_color(if is_sel { p.accent } else { p.placeholder })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(format!("{}", index + 1)),
            )
            .child(cover_box(cover, 36.0, 9.0, p))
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
                            .font_weight(if is_sel {
                                FontWeight::BOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .text_color(if is_sel { p.accent } else { p.ink })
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
            )
            .child(quality_badge(track, false, p))
            .child(
                div()
                    .w(px(42.0))
                    .text_size(px(11.5))
                    .text_color(p.soft)
                    .child(format_ms(track.duration_ms.max(0) as u64)),
            ),
        )
}

fn render_history_readonly_row(
    app: &mut BanksalApp,
    index: usize,
    track: &PlayerTrack,
    p: &Palette,
) -> Div {
    let cover = app.request_cover(&track.cover_hash);
    div()
        .w_full()
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(12.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(22.0))
                .text_size(px(11.5))
                .text_color(p.placeholder)
                .flex()
                .items_center()
                .justify_center()
                .child(format!("{}", index + 1)),
        )
        .child(cover_box(cover, 36.0, 9.0, p))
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
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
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
        )
        .child(quality_badge(track, false, p))
        .child(
            div()
                .w(px(42.0))
                .text_size(px(11.5))
                .text_color(p.soft)
                .child(format_ms(track.duration_ms.max(0) as u64)),
        )
}
