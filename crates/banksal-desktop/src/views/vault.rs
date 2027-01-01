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
use crate::views::profile::web_vault_url;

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

    // ─── Header Section Switcher + Vault vs BYO comparison ───
    let server_count = app
        .vault_tracks
        .iter()
        .filter(|t| t.storage_id.as_deref().is_none_or(|s| s.trim().is_empty()))
        .count();
    let byo_track_count = app.vault_tracks.len().saturating_sub(server_count);
    let in_byo = app.vault_section == "byo";
    root = root.child(
        div()
            .flex_shrink_0()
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
                        neu_pill(
                            "vault-sec-vault",
                            if en {
                                "Vault & Files".to_string()
                            } else {
                                "Vault & File".to_string()
                            },
                            !in_byo,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.vault_section = "vault".into();
                            cx.notify();
                        })),
                    )
                    .child(
                        neu_pill(
                            "vault-sec-byo",
                            format!("BYO R2 ({})", app.vault_quota.byo_storages.len()),
                            in_byo,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.vault_section = "byo".into();
                            cx.notify();
                        })),
                    ),
            )
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(p.soft)
                    .child(if en {
                        "Server Vault uses tier quota · BYO R2 uses your own bucket (no quota, Private or Public download)"
                    } else {
                        "Vault Server memakai kuota tier · BYO R2 memakai bucket sendiri (tanpa kuota, Privat atau Publik unduh)"
                    }),
            ),
    );

    if in_byo {
        root = root.child(render_byo_section(app, p, neu, en, cx));
        let wrapped = div().relative().size_full().flex().child(root);
        return if app.byo_guide_open {
            wrapped.child(render_byo_guide_modal(p, neu, en, cx)).into_any_element()
        } else {
            wrapped.into_any_element()
        };
    }

    // ─── Top Card: Storage Quota + 2-Column Upload Dropzone (1:1 Image 14) ───
    let target_id_now = app.vault_upload_target_id.clone();
    let target_label_now = app.upload_target_label(&target_id_now);
    let selected_byo = if target_id_now.is_empty() {
        None
    } else {
        app.vault_quota
            .byo_storages
            .iter()
            .find(|s| s.id == target_id_now)
    };
    let server_quota_empty =
        app.vault_quota_loaded && !is_unlimited && app.vault_quota.quota_bytes <= 0;
    let selected_byo_usage = selected_byo.map(|st| {
        let count = st.track_count.unwrap_or_else(|| {
            app.vault_tracks
                .iter()
                .filter(|t| t.storage_id.as_deref() == Some(st.id.as_str()))
                .count() as u64
        });
        let bytes = st.used_bytes.unwrap_or_else(|| {
            app.vault_tracks
                .iter()
                .filter(|t| t.storage_id.as_deref() == Some(st.id.as_str()))
                .map(|t| t.size_bytes.max(0) as u64)
                .sum()
        });
        (count, bytes as i64)
    });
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
                                .child(if let Some(st) = selected_byo {
                                    let name = if st.label.trim().is_empty() {
                                        st.bucket.as_str()
                                    } else {
                                        st.label.as_str()
                                    };
                                    format!("BYO R2 · {name}")
                                } else {
                                    tr("storage_quota", en).to_string()
                                }),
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
                        .child(if let Some((_, bytes)) = selected_byo_usage {
                            format!(
                                "{} · {}",
                                format_bytes(bytes),
                                if en {
                                    "No server quota"
                                } else {
                                    "Tanpa kuota server"
                                }
                            )
                        } else if is_unlimited {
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
                .child(if let Some((count, _)) = selected_byo_usage {
                    format!(
                        "{count} {} · {} {} ({})",
                        if en { "tracks in bucket" } else { "file di bucket ini" },
                        server_count,
                        if en { "server tracks" } else { "file server" },
                        format_bytes(app.vault_quota.used_bytes)
                    )
                } else {
                    format!(
                        "{server_count} {} · {byo_track_count} BYO R2",
                        if en { "server tracks" } else { "file server" }
                    )
                })
                .child(if selected_byo.is_some() {
                    "BYO R2".to_string()
                } else if is_unlimited {
                    unlimited_label.to_string()
                } else {
                    format!("{quota_pct}%")
                }),
        )
        .when(
            app.vault_quota.byo_active && !app.vault_quota.byo_storages.is_empty(),
            |el| {
                let mut row = div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.soft)
                            .child(if en { "Upload target:" } else { "Tujuan unggah:" }),
                    )
                    .child(
                        neu_pill(
                            "vtgt-server",
                            if en { "Server Vault" } else { "Vault Server" },
                            target_id_now.is_empty(),
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.vault_upload_target_id.clear();
                            this.vault_upload_target_touched = true;
                            cx.notify();
                        })),
                    );
                for st in &app.vault_quota.byo_storages {
                    let sid = st.id.clone();
                    let st_name = if st.label.trim().is_empty() {
                        st.bucket.clone()
                    } else {
                        st.label.clone()
                    };
                    row = row.child(
                        neu_pill(
                            SharedString::from(format!("vtgt-byo-{}", sid)),
                            format!("BYO · {st_name}"),
                            target_id_now == sid,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.vault_upload_target_id = sid.clone();
                            this.vault_upload_target_touched = true;
                            cx.notify();
                        })),
                    );
                }
                el.child(row)
            },
        )
        .when(server_quota_empty && target_id_now.is_empty(), |el| {
            let has_verified_byo = app
                .vault_quota
                .byo_storages
                .iter()
                .any(|s| s.status == "verified");
            el.child(
                div()
                    .w_full()
                    .p(px(10.0))
                    .rounded(px(10.0))
                    .bg(p.accent.opacity(0.12))
                    .border_1()
                    .border_color(p.accent.opacity(0.35))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(11.5))
                            .text_color(p.ink)
                            .child(if app.vault_quota.byo_active {
                                if has_verified_byo {
                                    if en {
                                        "Server Vault quota is 0 B. Choose a BYO R2 bucket or open the BYO R2 tab to upload."
                                    } else {
                                        "Kuota Vault server 0 B. Pilih bucket BYO R2 atau buka tab BYO R2 untuk mengunggah."
                                    }
                                } else if !app.vault_quota.byo_storages.is_empty() {
                                    if en {
                                        "Server Vault quota is 0 B. Verify your BYO R2 bucket in the Web Console before uploading."
                                    } else {
                                        "Kuota Vault server 0 B. Verifikasi bucket BYO R2 di Web Console sebelum mengunggah."
                                    }
                                } else if en {
                                    "Server Vault quota is 0 B. Connect a BYO R2 bucket in the Web Console to start uploading."
                                } else {
                                    "Kuota Vault server 0 B. Hubungkan bucket BYO R2 di Web Console untuk mulai mengunggah."
                                }
                            } else if en {
                                "Server Vault quota is 0 B. Upgrade your plan to add Vault quota or enable BYO R2."
                            } else {
                                "Kuota Vault server 0 B. Upgrade paket untuk menambah kuota atau mengaktifkan BYO R2."
                            }),
                    )
                    .when(app.vault_quota.byo_active, |row| {
                        row.child(
                            secondary_btn(
                                "vault-open-byo-btn",
                                if en { "Open BYO R2" } else { "Buka BYO R2" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.vault_section = "byo".into();
                                cx.notify();
                            })),
                        )
                    }),
            )
        })
        .when(selected_byo.is_none(), |el| {
            el.child(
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
        })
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
                                        .child(format!(
                                            "{} → {target_label_now}",
                                            tr("drop_files_here", en)
                                        )),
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
            .filter(|u| matches!(u.stage.as_str(), "queued" | "uploading" | "waiting" | "paused" | "processing"))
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
            let is_active = matches!(up.stage.as_str(), "queued" | "uploading" | "waiting" | "paused");
            let is_paused = up.stage == "paused";
            let is_waiting = up.stage == "waiting";
            let stage_col = match up.stage.as_str() {
                "done" => p.vault,
                "failed" | "cancelled" => p.error,
                "paused" | "waiting" => p.accent,
                _ => p.soft,
            };
            let stage_txt = match up.stage.as_str() {
                "queued" => if en { "Queued" } else { "Menunggu" },
                "waiting" => if en { "Preparing" } else { "Menyiapkan" },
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
                                    .child(if up.target_label.is_empty() {
                                        up.filename.clone()
                                    } else {
                                        format!("{} · {}", up.filename, up.target_label)
                                    }),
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
                                            .child(if up.total_bytes > 0 {
                                                let spd = if up.stage == "uploading" && up.speed_bps > 0 {
                                                    if up.speed_bps >= 1024 * 1024 {
                                                        format!(
                                                            " · {:.1} MB/s",
                                                            up.speed_bps as f64 / (1024.0 * 1024.0)
                                                        )
                                                    } else {
                                                        format!(
                                                            " · {} KB/s",
                                                            (up.speed_bps / 1024).max(1)
                                                        )
                                                    }
                                                } else {
                                                    String::new()
                                                };
                                                format!(
                                                    "{stage_txt} · {} / {} · {}%{spd}",
                                                    format_bytes(up.sent_bytes as i64),
                                                    format_bytes(up.total_bytes as i64),
                                                    up.pct
                                                )
                                            } else {
                                                format!("{stage_txt} · {}%", up.pct)
                                            }),
                                    )
                                    .when(
                                        matches!(up.stage.as_str(), "failed" | "cancelled")
                                            && !up.path.as_os_str().is_empty(),
                                        |el| {
                                            el.child(
                                                hard_key(
                                                    SharedString::from(format!("up-retry-{item_id}")),
                                                    if en { "Retry" } else { "Coba lagi" },
                                                    false,
                                                    p,
                                                    neu,
                                                )
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.retry_upload_item(item_id);
                                                    cx.notify();
                                                })),
                                            )
                                        },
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
                        let phase = ((app.tick_counter as f32) * 0.14).sin() * 0.5 + 0.5;
                        el.child(
                            div()
                                .w_full()
                                .h(px(4.0))
                                .rounded(px(999.0))
                                .bg(p.high)
                                .overflow_hidden()
                                .flex()
                                .when(is_waiting || up.stage == "processing", |bar| {
                                    bar.child(div().h_full().w(gpui::relative(phase * 0.72)))
                                        .child(
                                            div()
                                                .h_full()
                                                .w(gpui::relative(0.28))
                                                .rounded(px(999.0))
                                                .bg(p.accent),
                                        )
                                })
                                .when(!is_waiting && up.stage != "processing", |bar| {
                                    bar.child(
                                        div()
                                            .h_full()
                                            .w(gpui::relative(up.pct as f32 / 100.0))
                                            .bg(if is_paused { p.accent } else { p.vault }),
                                    )
                                }),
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
    let src_filter = app.vault_source_filter.clone();
    let filtered: Vec<PlayerTrack> = app
        .vault_tracks
        .iter()
        .filter(|t| {
            let is_byo = t.storage_id.as_deref().is_some_and(|s| !s.trim().is_empty());
            let src_ok = match src_filter.as_str() {
                "server" => !is_byo,
                "byo" => is_byo,
                _ => true,
            };
            src_ok
                && (q.is_empty()
                    || t.title.to_lowercase().contains(&q)
                    || t.artist.to_lowercase().contains(&q)
                    || t.album_artist.to_lowercase().contains(&q)
                    || t.album.to_lowercase().contains(&q))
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
                        )
                        .child(
                            neu_pill(
                                "vsrc-all",
                                if en { "All" } else { "Semua" },
                                src_filter == "all",
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.vault_source_filter != "all" {
                                    this.vault_source_filter = "all".into();
                                    this.vault_selected.clear();
                                    this.vault_page = 0;
                                    cx.notify();
                                }
                            })),
                        )
                        .child(
                            neu_pill(
                                "vsrc-srv",
                                format!("Server ({server_count})"),
                                src_filter == "server",
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.vault_source_filter != "server" {
                                    this.vault_source_filter = "server".into();
                                    this.vault_selected.clear();
                                    this.vault_page = 0;
                                    cx.notify();
                                }
                            })),
                        )
                        .child(
                            neu_pill(
                                "vsrc-byo",
                                format!("BYO ({byo_track_count})"),
                                src_filter == "byo",
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.vault_source_filter != "byo" {
                                    this.vault_source_filter = "byo".into();
                                    this.vault_selected.clear();
                                    this.vault_page = 0;
                                    cx.notify();
                                }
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
            let group_artist = if t.album_artist.trim().is_empty() {
                t.artist.trim()
            } else {
                t.album_artist.trim()
            };
            let display_key = if tab == "artists" {
                if group_artist.is_empty() {
                    "Unknown Artist".into()
                } else {
                    group_artist.to_string()
                }
            } else if t.album.trim().is_empty() {
                "Single".into()
            } else {
                format!("{} — {}", t.album.trim(), group_artist)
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
                let group_artist = if t.album_artist.trim().is_empty() {
                    t.artist.trim()
                } else {
                    t.album_artist.trim()
                };
                let lbl = if tab == "artists" {
                    if group_artist.is_empty() {
                        "Unknown Artist".to_string()
                    } else {
                        group_artist.to_string()
                    }
                } else if t.album.trim().is_empty() {
                    "Single".to_string()
                } else {
                    format!("{} — {}", t.album.trim(), group_artist)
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
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .child(tr("album_artist", en)),
                        )
                        .when(is_bulk, |el| {
                            el.child(
                                neu_pill(
                                    "ve-clear-album-artist",
                                    if en {
                                        "Clear album artist"
                                    } else {
                                        "Kosongkan artis album"
                                    },
                                    app.vault_edit_clear_album_artist,
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.vault_edit_clear_album_artist =
                                        !this.vault_edit_clear_album_artist;
                                    if this.vault_edit_clear_album_artist {
                                        this.vault_edit_album_artist.clear();
                                    }
                                    cx.notify();
                                })),
                            )
                        }),
                )
                .child(text_input_box(
                    app,
                    "ve-album-artist-in",
                    ActiveInput::VaultEditAlbumArtist,
                    if is_bulk && app.vault_edit_clear_album_artist {
                        if en {
                            "Will be cleared on save"
                        } else {
                            "Akan dikosongkan saat disimpan"
                        }
                    } else if is_bulk {
                        if en { "Keep existing" } else { "Tetap sama" }
                    } else if en {
                        "Optional (e.g. Various Artists)"
                    } else {
                        "Opsional (mis. Various Artists)"
                    },
                    false,
                    p,
                    neu,
                    cx,
                ))
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(p.placeholder)
                        .child(tr("album_artist_hint", en)),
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
                        .when(!all_sel, |el| {
                            el.child(
                                secondary_btn(
                                    "v-select-all",
                                    tr("select_all", en),
                                    false,
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    for id in &all_ids {
                                        this.vault_selected.insert(id.clone());
                                    }
                                    this.sync_vault_edit_fields();
                                    cx.notify();
                                })),
                            )
                        })
                        .when(!app.vault_selected.is_empty(), |el| {
                            el.child(
                                secondary_btn(
                                    "v-clear-sel",
                                    tr("deselect_all", en),
                                    true,
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.vault_selected.clear();
                                    this.sync_vault_edit_fields();
                                    cx.notify();
                                })),
                            )
                        })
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
    let wrapped = div().relative().size_full().flex().child(root);
    if app.byo_guide_open {
        wrapped.child(render_byo_guide_modal(p, neu, en, cx)).into_any_element()
    } else {
        wrapped.into_any_element()
    }
}

fn render_byo_section(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    en: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let wide = app.content_width() >= 980.0;
    let vault_web_url = web_vault_url(&app.server_url);
    let mut wrap = div().w_full().flex().flex_col().gap(px(14.0));

    if app.vault_quota_loaded && !app.vault_quota.byo_active {
        wrap = wrap.child(
            div()
                .w_full()
                .p(px(12.0))
                .rounded(px(12.0))
                .bg(p.accent.opacity(0.12))
                .border_1()
                .border_color(p.accent.opacity(0.35))
                .text_size(px(12.0))
                .text_color(p.ink)
                .child(if en {
                    "BYO R2 is not enabled on this account yet. Check Plans & Billing for available unlock options (including one-time lifetime unlock where offered), or contact an admin."
                } else {
                    "Fitur BYO R2 belum aktif pada akun ini. Cek menu Paket & Billing untuk opsi aktivasi yang tersedia (termasuk pembelian sekali bayar bila diaktifkan), atau hubungi admin."
                }),
        );
    }

    let mut left_card = surface_card(p, neu)
        .when(wide, |el| el.flex_1().min_w_0())
        .when(!wide, |el| el.w_full())
        .p(px(20.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::BOLD)
                .text_color(p.ink)
                .child(if en {
                    "Connected BYO R2 Buckets"
                } else {
                    "Bucket BYO R2 Tersambung"
                }),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(p.soft)
                .child(if en {
                    "Pick a connected bucket below to upload directly from Desktop without using server quota."
                } else {
                    "Pilih bucket tersambung di bawah untuk mengunggah langsung dari Desktop tanpa memakan kuota server."
                }),
        );

    if app.vault_quota.byo_storages.is_empty() {
        left_card = left_card.child(
            div()
                .text_size(px(12.5))
                .text_color(p.soft)
                .child(if en {
                    "No BYO R2 buckets connected yet. Add one in the Web Console."
                } else {
                    "Belum ada bucket BYO R2 terhubung. Tambahkan lewat Web Console."
                }),
        );
    } else {
        for st in app.vault_quota.byo_storages.clone() {
            let sid = st.id.clone();
            let sid_up = sid.clone();
            let count = st.track_count.unwrap_or_else(|| {
                app.vault_tracks
                    .iter()
                    .filter(|t| t.storage_id.as_deref() == Some(sid.as_str()))
                    .count() as u64
            });
            let bytes = st.used_bytes.unwrap_or_else(|| {
                app.vault_tracks
                    .iter()
                    .filter(|t| t.storage_id.as_deref() == Some(sid.as_str()))
                    .map(|t| t.size_bytes.max(0) as u64)
                    .sum()
            }) as i64;
            let verified = st.status == "verified";
            left_card = left_card.child(
                recessed_box(p, neu)
                    .p(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        div()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.ink)
                                            .truncate()
                                            .child(if st.label.trim().is_empty() {
                                                st.bucket.clone()
                                            } else {
                                                st.label.clone()
                                            }),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.5))
                                            .text_color(p.soft)
                                            .truncate()
                                            .child(format!(
                                                "{}{} · {count} {} · {}",
                                                st.bucket,
                                                if st.prefix.trim().is_empty() {
                                                    String::new()
                                                } else {
                                                    format!(" / {}", st.prefix)
                                                },
                                                if en { "tracks" } else { "file" },
                                                format_bytes(bytes)
                                            )),
                                    ),
                            )
                            .child(badge_pill(
                                SharedString::from(st.status.clone()),
                                if verified { "success" } else { "muted" },
                                p,
                            )),
                    )
                    .child(
                        primary_btn(
                            SharedString::from(format!("byo-up-{sid}")),
                            if en { "Upload here" } else { "Unggah ke sini" },
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.vault_quota.byo_active {
                                return;
                            }
                            let target_id = sid_up.clone();
                            this.vault_upload_target_id = target_id.clone();
                            this.vault_upload_target_touched = true;
                            let rx = cx.prompt_for_paths(PathPromptOptions {
                                files: true,
                                directories: false,
                                multiple: true,
                                prompt: Some(
                                    if this.is_english() {
                                        "Select audio files to upload to BYO R2"
                                    } else {
                                        "Pilih berkas audio untuk diunggah ke BYO R2"
                                    }
                                    .into(),
                                ),
                            });
                            cx.spawn(async move |weak, cx| {
                                if let Ok(Ok(Some(paths))) = rx.await {
                                    let _ = weak.update(cx, |app, cx| {
                                        app.vault_section = "vault".into();
                                        app.upload_vault_files_to(paths, target_id);
                                        cx.notify();
                                    });
                                }
                            })
                            .detach();
                        })),
                    ),
            );
        }
    }

    let right_card = surface_card(p, neu)
        .when(wide, |el| el.w(px(390.0)).flex_shrink_0())
        .when(!wide, |el| el.w_full())
        .p(px(20.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::BOLD)
                .text_color(p.ink)
                .child(if en {
                    "Manage Credentials in Web Console"
                } else {
                    "Kelola Kredensial di Web Console"
                }),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(p.soft)
                .child(if en {
                    "For security, adding, testing, indexing, or deleting BYO R2 credentials requires a browser cookie session in the Web Console. Once connected, you can upload directly from Desktop."
                } else {
                    "Demi keamanan, menambah, menguji, mengindeks, atau menghapus kredensial BYO R2 dilakukan melalui sesi browser di Web Console. Setelah tersambung, kamu bisa langsung unggah dari Desktop."
                }),
        )
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .when_some(vault_web_url, |row, url| {
                    row.child(
                        primary_btn(
                            "byo-open-web-console",
                            if en {
                                "Open Web Console"
                            } else {
                                "Buka Web Console"
                            },
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.open_url(&url);
                        })),
                    )
                })
                .child(
                    secondary_btn(
                        "byo-guide-open",
                        if en {
                            "Where to get keys?"
                        } else {
                            "Cara dapat kredensial?"
                        },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.byo_guide_open = true;
                        cx.notify();
                    })),
                ),
        );

    wrap = wrap.child(
        div()
            .w_full()
            .flex()
            .when(!wide, |el| el.flex_col())
            .items_start()
            .gap(px(16.0))
            .child(left_card)
            .child(right_card),
    );
    wrap
}

fn render_byo_guide_modal(
    p: &Palette,
    neu: bool,
    en: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    div()
        .id("byo-guide-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x000000aa))
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .on_click(cx.listener(|this, _, _, cx| {
            this.byo_guide_open = false;
            cx.notify();
        }))
        .child(
            surface_card(p, neu)
                .id("byo-guide-card")
                .w(px(540.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_click(|_, _, _| {})
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en {
                            "How to Find Cloudflare R2 Credentials"
                        } else {
                            "Cara Mendapatkan Kredensial Cloudflare R2"
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.soft)
                        .child(if en {
                            "1. Create a bucket: Cloudflare Dashboard → R2 Object Storage → Create bucket. Enter that name in Bucket name."
                        } else {
                            "1. Buat bucket: Cloudflare Dashboard → R2 Object Storage → Create bucket. Isi namanya ke kolom Nama bucket."
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.soft)
                        .child(if en {
                            "2. S3 API Endpoint: open bucket Settings (or Account Details) and use https://<account_id>.r2.cloudflarestorage.com (no bucket name or trailing path)."
                        } else {
                            "2. Endpoint S3 R2: buka Settings bucket (atau Account Details) lalu pakai https://<account_id>.r2.cloudflarestorage.com (tanpa nama bucket di belakang)."
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.soft)
                        .child(if en {
                            "3. Access Key ID & Secret Access Key: R2 → Manage R2 API Tokens → Create API Token → Object Read & Write → Apply to specific buckets only. Copy both keys shown once (do not paste the REST Token value)."
                        } else {
                            "3. Access Key ID & Secret Access Key: R2 → Manage R2 API Tokens → Create API Token → Object Read & Write → Apply to specific buckets only. Salin kedua key yang tampil sekali (bukan nilai REST API Token)."
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.soft)
                        .child(if en {
                            "4. Save & verify: click Save BYO R2 Connection, then Test. Once verified, click Upload here or Index bucket for existing files."
                        } else {
                            "4. Simpan & uji: klik Simpan Koneksi BYO R2, lalu Uji. Setelah verified, klik Unggah ke sini atau Indeks bucket untuk file yang sudah ada."
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            primary_btn(
                                "byo-open-cf-dash",
                                if en {
                                    "Open Cloudflare Dashboard"
                                } else {
                                    "Buka Cloudflare Dashboard"
                                },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.open_url("https://dash.cloudflare.com/");
                            })),
                        )
                        .child(
                            secondary_btn(
                                "byo-guide-close",
                                if en { "Got it" } else { "Mengerti" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.byo_guide_open = false;
                                cx.notify();
                            })),
                        ),
                ),
        )
        .into_any_element()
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
