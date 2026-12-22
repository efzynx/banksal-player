use std::collections::{BTreeMap, HashSet};

use banksal_core::PlayerTrack;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    PathPromptOptions, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    badge_pill, danger_btn, neu_pill, pagination_bar, primary_btn, recessed_box, render_track_row,
    secondary_btn, surface_card, text_input_box,
};
use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{format_bytes, ActiveInput, BanksalApp};
use crate::theme::Palette;

const PER_PAGE: usize = 25;

pub fn render_offline(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let offline_all = app.offline_tracks.clone();

    let mut root = div()
        .id("offline-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .px(px(36.0))
        .pt(px(22.0))
        .pb(px(116.0))
        .flex()
        .flex_col()
        .gap(px(18.0));

    // ─── Header 1:1 Image 15 (Offline + pill + ▶ Play offline + red Delete all) ───
    root = root.child(
        div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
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
                            .child("Offline"),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.soft)
                            .child(tr("offline_sub", en)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(badge_pill(
                        format!("{} {} · {}", app.cache_count, tr("files", en), format_bytes(app.cache_bytes)),
                        "vault",
                        p,
                    ))
                    .child(
                        primary_btn(
                            "off-play-all",
                            if en { "▶ Play offline" } else { "▶ Putar offline" },
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !offline_all.is_empty() {
                                this.play_queue(offline_all.clone(), 0);
                                cx.notify();
                            }
                        })),
                    )
                    .child(
                        danger_btn("off-clear-all", if en { "Delete all" } else { "Hapus semua" }, p, neu)
                            .when(app.offline_tracks.is_empty(), |el| el.opacity(0.5))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.clear_all_offline();
                                cx.notify();
                            })),
                    ),
            ),
    );

    // ─── Top 2-Column Cards: Offline storage (Left) + Local import & sync (Right) — 1:1 Image 15! ───
    let left_storage = surface_card(p, neu)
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
                        .text_size(px(14.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(tr("offline_storage", en)),
                )
                .child(badge_pill("FLAC", "default", p)),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(12.0))
                .child(div().text_color(p.soft).child(tr("offline_cache", en)))
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(format!(
                            "{} files · {}",
                            app.cache_count,
                            format_bytes(app.cache_bytes)
                        )),
                ),
        )
        .child(
            recessed_box(p, neu)
                .w_full()
                .h(px(6.0))
                .rounded(px(999.0))
                .overflow_hidden()
                .child(
                    div()
                        .h_full()
                        .w(gpui::relative(if app.cache_count > 0 { 0.08 } else { 0.0 }))
                        .bg(p.vault),
                ),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(11.0))
                .text_color(p.placeholder)
                .child(app.store.cache_dir_display())
                .child(format!(
                    "{} files · {}",
                    app.cache_count,
                    format_bytes(app.cache_bytes)
                )),
        );

    let right_local = surface_card(p, neu)
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(14.5))
                .font_weight(FontWeight::BOLD)
                .text_color(p.ink)
                .child(tr("local_import", en)),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(p.soft)
                .child(tr("local_folder", en)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    recessed_box(p, neu)
                        .flex_1()
                        .h(px(38.0))
                        .px(px(12.0))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon("folder", px(14.0), p.soft))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(p.ink)
                                .truncate()
                                .child(app.local_folder.clone()),
                        ),
                )
                .child(
                    secondary_btn("off-pick-folder", tr("browse_folder", en), false, p, neu).on_click(
                        cx.listener(|_this, _, _, cx| {
                            let rx = cx.prompt_for_paths(PathPromptOptions {
                                files: false,
                                directories: true,
                                multiple: false,
                                prompt: Some("Pilih folder musik lokal".into()),
                            });
                            cx.spawn(async move |weak, cx| {
                                if let Ok(Ok(Some(paths))) = rx.await {
                                    if let Some(dir) = paths.into_iter().next() {
                                        let _ = weak.update(cx, |app, cx| {
                                            let s = dir.display().to_string();
                                            app.local_folder = s.clone();
                                            app.settings.local_music_folder = s;
                                            app.save_settings();
                                            app.trigger_local_scan(true);
                                            cx.notify();
                                        });
                                    }
                                }
                            })
                            .detach();
                        }),
                    ),
                )
                .child(
                    secondary_btn(
                        "off-rescan-local",
                        if app.local_scanning {
                            tr("scanning", en)
                        } else {
                            tr("scan_folder", en)
                        },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.trigger_local_scan(true);
                        cx.notify();
                    })),
                ),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(p.placeholder)
                .child(format!(
                    "{} {} · {}",
                    app.local_tracks.len(),
                    tr("tracks", en),
                    tr("skip_banksal_hint", en)
                )),
        );

    let wide_off = app.content_width() >= 920.0;
    root = root.child(
        div()
            .flex_shrink_0()
            .w_full()
            .grid()
            .grid_cols(if wide_off { 2 } else { 1 })
            .gap(px(18.0))
            .child(left_storage)
            .child(right_local),
    );

    // ─── Bottom Full-Width Offline Library Card (1:1 Image 15!) ───
    let tab = app.offline_tab.clone();
    let q = app.offline_search.trim().to_ascii_lowercase();
    let filtered: Vec<PlayerTrack> = app
        .offline_tracks
        .iter()
        .filter(|t| {
            q.is_empty()
                || t.title.to_ascii_lowercase().contains(&q)
                || t.artist.to_ascii_lowercase().contains(&q)
                || t.album.to_ascii_lowercase().contains(&q)
        })
        .cloned()
        .collect();

    let mut lib_card = surface_card(p, neu)
        .flex_shrink_0()
        .p(px(20.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .mr(px(4.0))
                                .child(tr("offline_library", en)),
                        )
                        .child(neu_pill("off-t-artists", tr("artists", en), tab == "artists", p, neu).on_click(cx.listener(|this, _, _, cx| {
                            this.offline_tab = "artists".into();
                            this.offline_page = 0;
                            cx.notify();
                        })))
                        .child(neu_pill("off-t-albums", tr("albums_tab", en), tab == "albums", p, neu).on_click(cx.listener(|this, _, _, cx| {
                            this.offline_tab = "albums".into();
                            this.offline_page = 0;
                            cx.notify();
                        })))
                        .child(neu_pill("off-t-tracks", tr("tracks_tab", en), tab == "tracks", p, neu).on_click(cx.listener(|this, _, _, cx| {
                            this.offline_tab = "tracks".into();
                            this.offline_page = 0;
                            cx.notify();
                        })))
                        .child(neu_pill("off-t-recent", tr("recent", en), tab == "recent", p, neu).on_click(cx.listener(|this, _, _, cx| {
                            this.offline_tab = "recent".into();
                            this.offline_page = 0;
                            cx.notify();
                        }))),
                )
                .child(
                    div().w(px(240.0)).child(text_input_box(
                        app,
                        "off-search-input",
                        ActiveInput::OfflineSearch,
                        tr("search_offline_ph", en),
                        false,
                        p,
                        neu,
                        cx,
                    )),
                ),
        );

    if filtered.is_empty() {
        lib_card = lib_card.child(
            recessed_box(p, neu)
                .p(px(28.0))
                .text_color(p.soft)
                .child(tr("no_offline", en)),
        );
    } else if tab == "artists" || tab == "albums" {
        let mut groups: BTreeMap<String, Vec<PlayerTrack>> = BTreeMap::new();
        for t in filtered {
            let display_key = if tab == "artists" {
                if t.artist.trim().is_empty() {
                    "Unknown Artist".into()
                } else {
                    t.artist.trim().to_string()
                }
            } else if t.album.trim().is_empty() {
                "Single".into()
            } else {
                format!("{} — {}", t.album.trim(), t.artist.trim())
            };
            let norm_key = display_key.to_lowercase();
            groups.entry(norm_key).or_default().push(t);
        }

        for (idx, (norm_key, gtracks)) in groups.into_iter().enumerate() {
            let mut label_counts: BTreeMap<String, usize> = BTreeMap::new();
            for t in &gtracks {
                let lbl = if tab == "artists" {
                    if t.artist.trim().is_empty() {
                        "Unknown Artist".to_string()
                    } else {
                        t.artist.trim().to_string()
                    }
                } else if t.album.trim().is_empty() {
                    "Single".to_string()
                } else {
                    format!("{} — {}", t.album.trim(), t.artist.trim())
                };
                *label_counts.entry(lbl).or_insert(0) += 1;
            }
            let gname = label_counts
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(k, _)| k)
                .unwrap_or_else(|| norm_key.clone());
            let gkey = format!("{tab}:{norm_key}");
            let expanded = app.offline_expanded.contains(&gkey);
            let gkey_click = gkey.clone();
            let gids_del: Vec<String> = gtracks.iter().map(|t| t.id.clone()).collect();
            let total_bytes: i64 = gtracks.iter().map(|t| t.size_bytes.max(0)).sum();
            let uniq_albums: HashSet<String> = gtracks
                .iter()
                .map(|t| t.album.trim().to_lowercase())
                .collect();

            let mut row_card = recessed_box(p, neu)
                .p(px(12.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .id(SharedString::from(format!("off-grp-{idx}")))
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.offline_expanded.remove(&gkey_click) {
                                        this.offline_expanded.insert(gkey_click.clone());
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .size(px(30.0))
                                        .rounded(px(8.0))
                                        .bg(p.base)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(icon(
                                            if tab == "artists" { "person" } else { "album" },
                                            px(15.0),
                                            p.soft,
                                        )),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .text_size(px(13.5))
                                                .font_weight(FontWeight::BOLD)
                                                .text_color(p.ink)
                                                .truncate()
                                                .child(gname),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(p.soft)
                                                .child(format!(
                                                    "{} albums · {} tracks · {}",
                                                    uniq_albums.len(),
                                                    gtracks.len(),
                                                    format_bytes(total_bytes)
                                                )),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .id(SharedString::from(format!("off-gdel-{idx}")))
                                        .size(px(28.0))
                                        .rounded(px(8.0))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(p.error_bg))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.delete_offline_tracks(&gids_del);
                                            cx.notify();
                                        }))
                                        .child(icon("trash", px(14.0), p.soft)),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("off-gplus-{idx}")))
                                        .size(px(28.0))
                                        .rounded(px(999.0))
                                        .bg(p.base)
                                        .border_1()
                                        .border_color(p.border)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.offline_expanded.remove(&gkey) {
                                                this.offline_expanded.insert(gkey.clone());
                                            }
                                            cx.notify();
                                        }))
                                        .child(icon(
                                            if expanded { "chevron_up" } else { "plus" },
                                            px(14.0),
                                            p.soft,
                                        )),
                                ),
                        ),
                );

            if expanded {
                for (ti, trk) in gtracks.iter().enumerate() {
                    let tid = trk.id.clone();
                    row_card = row_card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(div().flex_1().child(render_track_row(
                                app,
                                SharedString::from(format!("off-gtrk-{idx}-{ti}")),
                                ti,
                                trk,
                                gtracks.clone(),
                                p,
                                neu,
                                cx,
                            )))
                            .child(
                                div()
                                    .id(SharedString::from(format!("off-tdel-{idx}-{ti}")))
                                    .size(px(28.0))
                                    .rounded(px(8.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.error_bg))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.delete_offline_tracks(std::slice::from_ref(&tid));
                                        cx.notify();
                                    }))
                                    .child(icon("trash", px(14.0), p.error)),
                            ),
                    );
                }
            }
            lib_card = lib_card.child(row_card);
        }
    } else {
        let mut items = filtered;
        if tab == "recent" {
            items.reverse();
        }
        let total = items.len();
        let total_pages = (total + PER_PAGE - 1) / PER_PAGE.max(1);
        let page = app.offline_page.min(total_pages.saturating_sub(1));
        let start = page * PER_PAGE;
        let end = (start + PER_PAGE).min(total);
        for idx in start..end {
            let trk = &items[idx];
            let tid = trk.id.clone();
            lib_card = lib_card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(div().flex_1().child(render_track_row(
                        app,
                        SharedString::from(format!("off-trk-{idx}")),
                        idx,
                        trk,
                        items.clone(),
                        p,
                        neu,
                        cx,
                    )))
                    .child(
                        div()
                            .id(SharedString::from(format!("off-del-{idx}")))
                            .size(px(28.0))
                            .rounded(px(8.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(p.error_bg))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.delete_offline_tracks(std::slice::from_ref(&tid));
                                cx.notify();
                            }))
                            .child(icon("trash", px(14.0), p.error)),
                    ),
            );
        }
        lib_card = lib_card.child(pagination_bar(
            "off-pg",
            page,
            total_pages,
            total,
            en,
            p,
            neu,
            |this, _| this.offline_page = this.offline_page.saturating_sub(1),
            |this, _| this.offline_page += 1,
            cx,
        ));
    }

    root = root.child(lib_card);
    root.into_any_element()
}
