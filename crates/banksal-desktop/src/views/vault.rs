use std::collections::{BTreeMap, HashSet};

use banksal_core::PlayerTrack;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgba, AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement,
    ParentElement, PathPromptOptions, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    badge_pill, cover_box, danger_btn, hard_key, hard_key_destructive, neu_pill, pagination_bar,
    primary_btn, quality_badge, recessed_box, secondary_btn, surface_card, text_input_box,
    tier_badge, tier_badge_styled,
};
use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{format_bytes, format_ms, ActiveInput, BanksalApp};
use crate::theme::{font_mono, Palette};

const PER_PAGE: usize = 25;

pub fn render_vault(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let is_owner = app
        .profile
        .as_ref()
        .map(|u| u.role.eq_ignore_ascii_case("owner"))
        .unwrap_or(false);
    let is_unlimited = is_owner || app.vault_quota.quota_unlimited;
    let quota_ratio = if !is_unlimited && app.vault_quota.quota_bytes > 0 {
        (app.vault_quota.used_bytes as f64 / app.vault_quota.quota_bytes as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let quota_pct = (quota_ratio * 100.0).round() as u32;
    let tier = app
        .profile
        .as_ref()
        .map(|u| u.tier.as_str())
        .unwrap_or("free");
    let unlimited_label = if en { "Unlimited" } else { "Tanpa batas" };

    let mut root = div()
        .id("vault-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .px(px(36.0))
        .pt(px(22.0))
        .pb(px(116.0))
        .flex()
        .flex_col()
        .gap(px(18.0));

    // ─── Header 1:1 Image 14 (Personal Vault + OWNER + PREMIUM + Refresh) ───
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
                            .child(tr("vault_title", en)),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(p.soft)
                            .child(tr("vault_sub", en)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .when(is_owner, |el| el.child(tier_badge("owner", p)))
                    .child(tier_badge_styled(
                        tier,
                        &app.vault_quota.tier_name,
                        &app.vault_quota.tier_color,
                        p,
                    ))
                    .child(
                        secondary_btn(
                            "vault-refresh",
                            if en { "Refresh" } else { "Segarkan" },
                            false,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.refresh_current_account();
                            cx.notify();
                        })),
                    ),
            ),
    );

    // ─── Top Card: Storage Quota + 2-Column Upload Dropzone (1:1 Image 14) ───
    let mut top_card = surface_card(p, neu)
        .flex_shrink_0()
        .p(px(20.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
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
                        .child(icon("cloud", px(17.0), p.vault))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(tr("storage_quota", en)),
                        )
                        .child(tier_badge_styled(
                            tier,
                            &app.vault_quota.tier_name,
                            &app.vault_quota.tier_color,
                            p,
                        )),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.vault)
                        .child(if is_unlimited {
                            format!(
                                "{} / {unlimited_label}",
                                format_bytes(app.vault_quota.used_bytes)
                            )
                        } else {
                            format!(
                                "{} / {} · {quota_pct}%",
                                format_bytes(app.vault_quota.used_bytes),
                                format_bytes(app.vault_quota.quota_bytes)
                            )
                        }),
                ),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(11.5))
                .text_color(p.soft)
                .child(format!("{} {}", app.vault_tracks.len(), tr("tracks_stored", en)))
                .child(if is_unlimited {
                    unlimited_label.to_string()
                } else {
                    format!("{quota_pct}%")
                }),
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
                        .w(gpui::relative(quota_ratio as f32))
                        .bg(p.vault),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .when(app.content_width() < 980.0, |el| el.flex_col())
                .items_stretch()
                .gap(px(16.0))
                .child(
                    // Left dashed drop/click upload zone
                    recessed_box(p, neu)
                        .id("vault-drop-pick")
                        .flex_1()
                        .py(px(22.0))
                        .px(px(18.0))
                        .border_color(p.border_solid)
                        .cursor_pointer()
                        .hover(|s| s.border_color(p.accent_border))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(4.0))
                        .on_click(cx.listener(|_this, _, _, cx| {
                            let rx = cx.prompt_for_paths(PathPromptOptions {
                                files: true,
                                directories: false,
                                multiple: true,
                                prompt: Some("Pilih berkas audio untuk diunggah ke Vault".into()),
                            });
                            cx.spawn(async move |weak, cx| {
                                if let Ok(Ok(Some(paths))) = rx.await {
                                    let _ = weak.update(cx, |app, cx| {
                                        app.upload_vault_files(paths);
                                        cx.notify();
                                    });
                                }
                            })
                            .detach();
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .child(icon("upload", px(16.0), p.vault))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .child(tr("drop_files_here", en)),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .child(tr("drop_files_sub", en)),
                        ),
                )
                .child(
                    // Right quick upload trigger (editable path + Browse + Upload)
                    div()
                        .when(app.content_width() >= 1060.0, |el| el.w(px(460.0)).flex_shrink_0())
                        .when(app.content_width() < 1060.0, |el| el.w_full())
                        .flex()
                        .flex_col()
                        .justify_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.soft)
                                .child(if en {
                                    "Upload audio from local path"
                                } else {
                                    "Unggah audio dari path lokal"
                                }),
                        )
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(div().flex_1().min_w_0().child(text_input_box(
                                    app,
                                    "vault-path-input",
                                    ActiveInput::VaultUploadPath,
                                    "/home/user/Music/track.flac",
                                    false,
                                    p,
                                    neu,
                                    cx,
                                )))
                                .child(
                                    secondary_btn(
                                        "vault-browse-btn",
                                        if en { "Browse" } else { "Pilih" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .flex_shrink_0()
                                    .on_click(cx.listener(|_this, _, _, cx| {
                                        let rx = cx.prompt_for_paths(PathPromptOptions {
                                            files: true,
                                            directories: false,
                                            multiple: true,
                                            prompt: Some(
                                                "Pilih berkas audio untuk diunggah ke Vault".into(),
                                            ),
                                        });
                                        cx.spawn(async move |weak, cx| {
                                            if let Ok(Ok(Some(paths))) = rx.await {
                                                let _ = weak.update(cx, |app, cx| {
                                                    app.set_upload_selected_paths(paths);
                                                    cx.notify();
                                                });
                                            }
                                        })
                                        .detach();
                                    })),
                                )
                                .child(
                                    primary_btn("vault-upload-btn", "↑ Upload", p, neu)
                                        .flex_shrink_0()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            if this.upload_from_path_input() {
                                                cx.notify();
                                                return;
                                            }
                                            let rx = cx.prompt_for_paths(PathPromptOptions {
                                                files: true,
                                                directories: false,
                                                multiple: true,
                                                prompt: Some(
                                                    "Pilih berkas audio untuk diunggah ke Vault"
                                                        .into(),
                                                ),
                                            });
                                            cx.spawn(async move |weak, cx| {
                                                if let Ok(Ok(Some(paths))) = rx.await {
                                                    let _ = weak.update(cx, |app, cx| {
                                                        app.upload_vault_files(paths);
                                                        cx.notify();
                                                    });
                                                }
                                            })
                                            .detach();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(p.placeholder)
                                .child(if en {
                                    "Progress shown per file · multi-file selection supported"
                                } else {
                                    "Progres tampil per berkas · mendukung banyak berkas"
                                }),
                        ),
                ),
        );

    if !app.upload_queue.is_empty() {
        let active_count = app
            .upload_queue
            .iter()
            .filter(|u| matches!(u.stage.as_str(), "queued" | "uploading" | "paused" | "processing"))
            .count();
        let done_count = app
            .upload_queue
            .iter()
            .filter(|u| matches!(u.stage.as_str(), "done" | "cancelled" | "failed"))
            .count();
        let all_paused = active_count > 0 && app.upload_paused_all;

        let mut q_card = recessed_box(p, neu)
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(if en {
                                format!("Upload Queue ({})", app.upload_queue.len())
                            } else {
                                format!("Antrean Unggah ({})", app.upload_queue.len())
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap(px(6.0))
                            .when(active_count > 0, |el| {
                                el.child(
                                    hard_key(
                                        "vault-upload-pause-all",
                                        if all_paused {
                                            if en { "Resume all" } else { "Lanjut semua" }
                                        } else if en {
                                            "Pause all"
                                        } else {
                                            "Jeda semua"
                                        },
                                        all_paused,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_upload_pause_all();
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    hard_key_destructive(
                                        "vault-upload-cancel-all-btn",
                                        if en { "Cancel all" } else { "Batal semua" },
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cancel_all_uploads();
                                        cx.notify();
                                    })),
                                )
                            })
                            .when(done_count > 0, |el| {
                                el.child(
                                    hard_key(
                                        "vault-upload-clear-done",
                                        if en {
                                            format!("Clear done ({done_count})")
                                        } else {
                                            format!("Bersihkan ({done_count})")
                                        },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clear_completed_uploads();
                                        cx.notify();
                                    })),
                                )
                            }),
                    ),
            );

        for up in &app.upload_queue {
            let item_id = up.id;
            let is_active = matches!(up.stage.as_str(), "queued" | "uploading" | "paused");
            let is_paused = up.stage == "paused";
            let stage_col = match up.stage.as_str() {
                "done" => p.vault,
                "failed" | "cancelled" => p.error,
                "paused" => p.accent,
                _ => p.soft,
            };
            let stage_txt = match up.stage.as_str() {
                "queued" => if en { "Queued" } else { "Menunggu" },
                "paused" => if en { "Paused" } else { "Dijeda" },
                "processing" => if en { "Indexing" } else { "Mengindeks" },
                "done" => if en { "Done" } else { "Selesai" },
                "cancelled" => if en { "Cancelled" } else { "Dibatalkan" },
                "failed" => if en { "Failed" } else { "Gagal" },
                _ => if en { "Uploading" } else { "Mengunggah" },
            };
            q_card = q_card.child(
                div()
                    .w_full()
                    .p(px(9.0))
                    .rounded(px(10.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(if up.stage == "failed" {
                        p.error.opacity(0.5)
                    } else if up.stage == "done" {
                        p.vault_border
                    } else {
                        p.border
                    })
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.ink)
                                    .truncate()
                                    .child(up.filename.clone()),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .flex_shrink_0()
                                    .child(
                                        div()
                                            .font_family(font_mono())
                                            .text_size(px(11.0))
                                            .text_color(stage_col)
                                            .child(format!(
                                                "{stage_txt} · {}%",
                                                up.pct
                                            )),
                                    )
                                    .when(is_active, |el| {
                                        el.child(
                                            hard_key(
                                                SharedString::from(format!("up-pause-{item_id}")),
                                                if is_paused {
                                                    if en { "Resume" } else { "Lanjut" }
                                                } else if en {
                                                    "Pause"
                                                } else {
                                                    "Jeda"
                                                },
                                                is_paused,
                                                p,
                                                neu,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_upload_pause_item(item_id);
                                                cx.notify();
                                            })),
                                        )
                                    })
                                    .when(up.stage != "processing", |el| {
                                        el.child(
                                            hard_key_destructive(
                                                SharedString::from(format!("up-cancel-{item_id}")),
                                                if is_active {
                                                    if en { "Cancel" } else { "Batal" }
                                                } else if en {
                                                    "Clear"
                                                } else {
                                                    "Hapus"
                                                },
                                                p,
                                                neu,
                                            )
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.cancel_upload_item(item_id);
                                                cx.notify();
                                            })),
                                        )
                                    }),
                            ),
                    )
                    .when(is_active || up.stage == "processing", |el| {
                        el.child(
                            div()
                                .w_full()
                                .h(px(4.0))
                                .rounded(px(999.0))
                                .bg(p.high)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(up.pct as f32 / 100.0))
                                        .bg(if is_paused { p.accent } else { p.vault }),
                                ),
                        )
                    })
                    .when(!up.error.is_empty(), |el| {
                        el.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.error)
                                .child(up.error.clone()),
                        )
                    }),
            );
        }
        top_card = top_card.child(q_card);
    }
    root = root.child(top_card);

    // ─── Bottom Card: Manage Vault (2-Column: Tree Left + Edit Selected Track Metadata Right — 1:1 Image 14!) ───
    let q = app.vault_search.trim().to_lowercase();
    let filtered: Vec<PlayerTrack> = app
        .vault_tracks
        .iter()
        .filter(|t| {
            q.is_empty()
                || t.title.to_lowercase().contains(&q)
                || t.artist.to_lowercase().contains(&q)
                || t.album.to_lowercase().contains(&q)
        })
        .cloned()
        .collect();
    let all_ids: Vec<String> = filtered.iter().map(|t| t.id.clone()).collect();
    let all_sel = !all_ids.is_empty() && all_ids.iter().all(|id| app.vault_selected.contains(id));
    let tab = app.vault_tab.clone();

    let wide_vault = app.content_width() >= 1040.0;
    let mut manage_left = div()
        .when(wide_vault, |el| el.flex_1().min_w_0())
        .when(!wide_vault, |el| el.w_full())
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.soft)
                                .mr(px(2.0))
                                .child(tr("view", en)),
                        )
                        .child(
                            neu_pill("vt-artists", tr("artists", en), tab == "artists", p, neu)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.vault_tab = "artists".into();
                                    this.vault_page = 0;
                                    cx.notify();
                                })),
                        )
                        .child(
                            neu_pill("vt-albums", tr("albums_tab", en), tab == "albums", p, neu)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.vault_tab = "albums".into();
                                    this.vault_page = 0;
                                    cx.notify();
                                })),
                        )
                        .child(
                            neu_pill("vt-files", tr("file_tab", en), tab == "files", p, neu)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.vault_tab = "files".into();
                                    this.vault_page = 0;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div().w(px(230.0)).child(text_input_box(
                        app,
                        "vault-search-input",
                        ActiveInput::VaultSearch,
                        tr("search_vault_ph", en),
                        false,
                        p,
                        neu,
                        cx,
                    )),
                ),
        );

    if filtered.is_empty() {
        manage_left = manage_left.child(
            recessed_box(p, neu)
                .p(px(24.0))
                .text_color(p.soft)
                .child(tr("vault_empty", en)),
        );
    } else if tab == "artists" || tab == "albums" {
        let mut groups: BTreeMap<String, (String, Vec<PlayerTrack>)> = BTreeMap::new();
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
            groups
                .entry(norm_key)
                .or_insert_with(|| (display_key, Vec::new()))
                .1
                .push(t);
        }

        for (idx, (norm_key, (first_label, gtracks))) in groups.into_iter().enumerate() {
            // Pilih penulisan huruf yang paling sering muncul di dalam grup (mis. "Linkin Park" vs "LINKIN PARK")
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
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
                *counts.entry(lbl).or_insert(0) += 1;
            }
            let gname = counts
                .into_iter()
                .max_by_key(|(_, c)| *c)
                .map(|(l, _)| l)
                .unwrap_or(first_label);
            let gkey = format!("{tab}:{norm_key}");
            let expanded = app.vault_expanded.contains(&gkey);
            let grp_sel = !gtracks.is_empty()
                && gtracks.iter().all(|t| app.vault_selected.contains(&t.id));
            let gids: Vec<String> = gtracks.iter().map(|t| t.id.clone()).collect();
            let gkey_click = gkey.clone();
            let total_bytes: i64 = gtracks.iter().map(|t| t.size_bytes.max(0)).sum();
            let uniq_albums: HashSet<String> = gtracks
                .iter()
                .map(|t| t.album.trim().to_lowercase())
                .collect();

            let mut row_card = recessed_box(p, neu)
                .p(px(10.0))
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
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .id(SharedString::from(format!("vgrp-chk-{idx}")))
                                        .size(px(18.0))
                                        .rounded(px(5.0))
                                        .bg(if grp_sel { p.accent } else { p.base })
                                        .border_1()
                                        .border_color(if grp_sel {
                                            p.accent
                                        } else {
                                            p.border_solid
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if grp_sel {
                                                for id in &gids {
                                                    this.vault_selected.remove(id);
                                                }
                                            } else {
                                                for id in &gids {
                                                    this.vault_selected.insert(id.clone());
                                                }
                                            }
                                            this.sync_vault_edit_fields();
                                            cx.notify();
                                        }))
                                        .when(grp_sel, |el| {
                                            el.child(icon("check", px(12.0), p.on_primary))
                                        }),
                                )
                                .child(
                                    div()
                                        .size(px(28.0))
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
                                        .id(SharedString::from(format!("vgrp-exp-{idx}")))
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if !this.vault_expanded.remove(&gkey_click) {
                                                this.vault_expanded.insert(gkey_click.clone());
                                            }
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .text_size(px(13.0))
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
                                .id(SharedString::from(format!("vgrp-plus-{idx}")))
                                .size(px(26.0))
                                .rounded(px(999.0))
                                .bg(p.base)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.vault_expanded.remove(&gkey) {
                                        this.vault_expanded.insert(gkey.clone());
                                    }
                                    cx.notify();
                                }))
                                .child(icon(
                                    if expanded { "chevron_up" } else { "plus" },
                                    px(13.0),
                                    p.soft,
                                )),
                        ),
                );

            if expanded {
                for (ti, trk) in gtracks.iter().enumerate() {
                    let is_sel = app.vault_selected.contains(&trk.id);
                    let tid = trk.id.clone();
                    row_card = row_card.child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id(SharedString::from(format!("vchk-{idx}-{ti}")))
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
                                        if !this.vault_selected.remove(&tid) {
                                            this.vault_selected.insert(tid.clone());
                                        }
                                        this.sync_vault_edit_fields();
                                        cx.notify();
                                    }))
                                    .when(is_sel, |el| {
                                        el.child(icon("check", px(12.0), p.on_primary))
                                    }),
                            )
                            .child(div().flex_1().min_w_0().child(render_vault_manage_row(
                                app,
                                SharedString::from(format!("vtrk-{idx}-{ti}")),
                                ti,
                                trk,
                                is_sel,
                                p,
                                neu,
                                cx,
                            )))
                            .child(vis_badge(&trk.visibility, p)),
                    );
                }
            }
            manage_left = manage_left.child(row_card);
        }
    } else {
        let total = filtered.len();
        let total_pages = (total + PER_PAGE - 1) / PER_PAGE.max(1);
        let page = app.vault_page.min(total_pages.saturating_sub(1));
        let start = page * PER_PAGE;
        let end = (start + PER_PAGE).min(total);
        for idx in start..end {
            let trk = &filtered[idx];
            let is_sel = app.vault_selected.contains(&trk.id);
            let tid = trk.id.clone();
            manage_left = manage_left.child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(
                        div()
                            .id(SharedString::from(format!("vf-chk-{idx}")))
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
                                if !this.vault_selected.remove(&tid) {
                                    this.vault_selected.insert(tid.clone());
                                }
                                this.sync_vault_edit_fields();
                                cx.notify();
                            }))
                            .when(is_sel, |el| el.child(icon("check", px(12.0), p.on_primary))),
                    )
                    .child(div().flex_1().min_w_0().child(render_vault_manage_row(
                        app,
                        SharedString::from(format!("vf-trk-{idx}")),
                        idx,
                        trk,
                        is_sel,
                        p,
                        neu,
                        cx,
                    )))
                    .child(vis_badge(&trk.visibility, p)),
            );
        }
        manage_left = manage_left.child(pagination_bar(
            "vault-pg",
            page,
            total_pages,
            total,
            en,
            p,
            neu,
            |this, _| this.vault_page = this.vault_page.saturating_sub(1),
            |this, _| this.vault_page += 1,
            cx,
        ));
    }

    // Kolom Kanan: DUA kartu terpisah — (1) Visibility & (2) Edit Metadata
    let sel_count = app.vault_selected.len();
    let is_bulk = sel_count > 1;
    let edit_vis = app.vault_edit_vis.clone();
    let sel_label = if sel_count == 0 {
        if en {
            "No selection".to_string()
        } else {
            "Belum dipilih".to_string()
        }
    } else if en {
        format!("{sel_count} selected")
    } else {
        format!("{sel_count} dipilih")
    };

    let has_byo_sel = app.vault_selected_has_byo();
    let vis_card = recessed_box(p, neu)
        .w_full()
        .p(px(16.0))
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
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(tr("visibility", en)),
                        )
                        .child(badge_pill(sel_label.clone(), "default", p)),
                )
                .when(!edit_vis.is_empty(), |el| el.child(vis_badge(&edit_vis, p))),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.0))
                .child(
                    neu_pill("ve-v-priv", tr("private", en), edit_vis == "private", p, neu)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.vault_edit_vis = "private".into();
                            this.vault_confirm_public_download = false;
                            cx.notify();
                        })),
                )
                .when(!has_byo_sel, |el| {
                    el.child(
                        neu_pill(
                            "ve-v-stream",
                            tr("public_stream", en),
                            edit_vis == "public_stream",
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.vault_edit_vis = "public_stream".into();
                            this.vault_confirm_public_download = false;
                            cx.notify();
                        })),
                    )
                })
                .child(
                    neu_pill(
                        "ve-v-dl",
                        tr("public_download", en),
                        edit_vis == "public_download",
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.vault_edit_vis = "public_download".into();
                        this.vault_confirm_public_download = false;
                        cx.notify();
                    })),
                ),
        )
        .when(has_byo_sel, |el| {
            el.child(
                div()
                    .text_size(px(11.0))
                    .text_color(p.soft)
                    .child(if en {
                        "Stream-only is unavailable for BYO R2 tracks (choose Private or Public download)."
                    } else {
                        "Stream-only tidak tersedia untuk lagu BYO R2 (pilih Private atau Public download)."
                    }),
            )
        })
        .when(app.vault_confirm_public_download, |el| {
            el.child(
                div()
                    .w_full()
                    .p(px(12.0))
                    .rounded(px(10.0))
                    .bg(p.error.opacity(0.10))
                    .border_1()
                    .border_color(p.error.opacity(0.45))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.ink)
                            .child(if en {
                                "This will expose the selected file(s) publicly and allow anyone to download the original audio. Continue?"
                            } else {
                                "File terpilih akan terbuka untuk publik dan siapa pun dapat mengunduh file aslinya. Lanjutkan?"
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(6.0))
                            .child(
                                secondary_btn(
                                    "ve-cancel-pub-dl",
                                    if en { "Cancel" } else { "Batal" },
                                    false,
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.vault_confirm_public_download = false;
                                    cx.notify();
                                })),
                            )
                            .child(
                                primary_btn(
                                    "ve-confirm-pub-dl",
                                    if en {
                                        "Yes, publish for download"
                                    } else {
                                        "Ya, buka untuk publik"
                                    },
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirm_vault_public_download();
                                    cx.notify();
                                })),
                            ),
                    ),
            )
        })
        .when(!app.vault_confirm_public_download, |el| {
            el.child(
                div().pt(px(2.0)).child(
                    secondary_btn(
                        "ve-apply-vis",
                        if en {
                            "Apply visibility"
                        } else {
                            "Terapkan visibilitas"
                        },
                        false,
                        p,
                        neu,
                    )
                    .when(sel_count == 0, |el| el.opacity(0.55))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.apply_vault_visibility_selected();
                        cx.notify();
                    })),
                ),
            )
        });

    let meta_card = recessed_box(p, neu)
        .w_full()
        .p(px(16.0))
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
                        .text_size(px(13.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(tr("edit_metadata", en)),
                )
                .child(badge_pill(
                    if is_bulk {
                        if en {
                            "Bulk · Album/Artist".to_string()
                        } else {
                            "Massal · Album/Artis".to_string()
                        }
                    } else {
                        sel_label
                    },
                    if is_bulk { "accent" } else { "default" },
                    p,
                )),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(div().text_size(px(11.0)).text_color(p.soft).child(tr("title", en)))
                .child(if is_bulk {
                    div()
                        .h(px(40.0))
                        .px(px(12.0))
                        .rounded(px(12.0))
                        .bg(p.lowest.opacity(0.65))
                        .border_1()
                        .border_color(p.border_soft)
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon("lock", px(13.0), p.placeholder))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.placeholder)
                                .truncate()
                                .child(if en {
                                    "Preserved per track in bulk edit"
                                } else {
                                    "Judul dipertahankan per lagu (edit massal)"
                                }),
                        )
                        .into_any_element()
                } else {
                    text_input_box(
                        app,
                        "ve-title-in",
                        ActiveInput::VaultEditTitle,
                        tr("title", en),
                        false,
                        p,
                        neu,
                        cx,
                    )
                    .into_any_element()
                }),
        )
        .child(
            div()
                .grid()
                .grid_cols(2)
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_size(px(11.0)).text_color(p.soft).child(tr("artist", en)))
                        .child(text_input_box(
                            app,
                            "ve-artist-in",
                            ActiveInput::VaultEditArtist,
                            if is_bulk {
                                if en { "Keep existing" } else { "Tetap sama" }
                            } else {
                                tr("artist", en)
                            },
                            false,
                            p,
                            neu,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_size(px(11.0)).text_color(p.soft).child(tr("album", en)))
                        .child(text_input_box(
                            app,
                            "ve-album-in",
                            ActiveInput::VaultEditAlbum,
                            if is_bulk {
                                if en { "Keep existing" } else { "Tetap sama" }
                            } else {
                                tr("album", en)
                            },
                            false,
                            p,
                            neu,
                            cx,
                        )),
                ),
        )
        .child(
            div().pt(px(4.0)).child(
                primary_btn(
                    "ve-save-meta",
                    format!("✓ {}", tr("save_metadata", en)),
                    p,
                    neu,
                )
                .when(sel_count == 0, |el| el.opacity(0.55))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.save_vault_selected_metadata();
                    cx.notify();
                })),
            ),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(p.placeholder)
                .child(tr("metadata_local_hint", en)),
        );

    let manage_right = div()
        .when(wide_vault, |el| el.w(px(360.0)).flex_shrink_0())
        .when(!wide_vault, |el| el.w_full())
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(vis_card)
        .child(meta_card);

    let manage_card = surface_card(p, neu)
        .flex_shrink_0()
        .p(px(20.0))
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
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(tr("manage_vault", en)),
                        )
                        .child(badge_pill(
                            format!("{} {}", app.vault_tracks.len(), tr("files", en)),
                            "default",
                            p,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "v-select-all",
                                if all_sel {
                                    tr("deselect_all", en)
                                } else {
                                    tr("select_all", en)
                                },
                                all_sel,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if all_sel {
                                    this.vault_selected.clear();
                                } else {
                                    for id in &all_ids {
                                        this.vault_selected.insert(id.clone());
                                    }
                                }
                                this.sync_vault_edit_fields();
                                cx.notify();
                            })),
                        )
                        .child(
                            danger_btn("v-del-sel", tr("delete_selected", en), p, neu)
                                .when(app.vault_selected.is_empty(), |el| el.opacity(0.55))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.delete_vault_selected();
                                    cx.notify();
                                })),
                        ),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .when(wide_vault, |el| el.items_start())
                .when(!wide_vault, |el| el.flex_col().items_stretch())
                .gap(px(18.0))
                .child(manage_left)
                .child(manage_right),
        );

    root = root.child(manage_card);
    root.into_any_element()
}

fn render_vault_manage_row(
    app: &mut BanksalApp,
    id: impl Into<gpui::ElementId>,
    index: usize,
    track: &PlayerTrack,
    is_sel: bool,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> gpui::Stateful<Div> {
    let cover = app.request_cover(&track.cover_hash);
    let trk_c = track.clone();
    let mut row = div()
        .id(id)
        .flex_shrink_0()
        .w_full()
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
            if !this.vault_selected.remove(&trk_c.id) {
                this.vault_selected.insert(trk_c.id.clone());
            }
            this.sync_vault_edit_fields();
            cx.notify();
        }));
    if is_sel && neu {
        row = row.shadow(p.neu_recessed(px(4.0)));
    }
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
    )
}

fn vis_badge(vis: &str, p: &Palette) -> Div {
    let (label, color) = match vis.trim().to_ascii_lowercase().as_str() {
        "public_download" => ("Public download", p.vault),
        "public_stream" => ("Public stream", p.accent),
        _ => ("Private", p.soft),
    };
    div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(7.0))
        .bg(color.opacity(0.14))
        .border_1()
        .border_color(color.opacity(0.4))
        .text_size(px(10.0))
        .font_weight(FontWeight::BOLD)
        .text_color(color)
        .flex_shrink_0()
        .child(label)
}
