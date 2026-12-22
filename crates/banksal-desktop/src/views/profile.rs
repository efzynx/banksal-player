use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, div, px, AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement,
    ParentElement, PathPromptOptions, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    avatar_square, danger_btn, equalizer_bars, hairline, icon_btn, primary_btn, surface_card,
    text_input_box, tier_badge, tier_badge_sm,
};
use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{ActiveInput, BanksalApp};
use crate::theme::{font_mono, Palette};
use crate::views::player::{paint_circle_fill, paint_circle_stroke};

pub fn render_profile(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let is_edit = app.profile_tab == "edit";
    let user = app.profile.clone();
    let username = user
        .as_ref()
        .map(|u| {
            if !u.display.trim().is_empty() {
                u.display.clone()
            } else {
                u.username.clone()
            }
        })
        .unwrap_or_else(|| "owner".into());
    let tier = user.as_ref().map(|u| u.tier.as_str()).unwrap_or("free");
    let is_owner = user
        .as_ref()
        .map(|u| u.role.eq_ignore_ascii_case("owner"))
        .unwrap_or(false);

    let vault_ratio = if app.vault_quota.quota_bytes > 0 {
        (app.vault_quota.used_bytes as f32 / app.vault_quota.quota_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let vault_pct = (vault_ratio * 100.0).round() as u32;

    // ─── LEFT COLUMN: Member Vinyl Sleeve (1:1 ProfileView.svelte Gambar 2) ───
    let cw = app.content_width();
    let wide_prof = cw >= 980.0;
    let sleeve_w = if cw >= 1220.0 { 324.0 } else { 286.0 };
    let disc_sz = if cw >= 1220.0 { 246.0 } else { 216.0 };
    let avatar_sz = if cw >= 1220.0 { 126.0 } else { 112.0 };
    let initials: String = username.chars().take(2).collect::<String>().to_uppercase();
    let has_avatar = app.avatar_path.is_some();

    let p_copy = *p;
    let vinyl_backdrop = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let cx_pt = bounds.origin.x + bounds.size.width * 0.5;
            let cy_pt = bounds.origin.y + bounds.size.height * 0.5;
            let r = bounds.size.width.min(bounds.size.height) * 0.495;
            paint_circle_fill(window, cx_pt, cy_pt, r, p_copy.lowest);
            paint_circle_stroke(window, cx_pt, cy_pt, r, px(1.0), p_copy.border);
            for k in [0.82_f32, 0.66, 0.52] {
                paint_circle_stroke(
                    window,
                    cx_pt,
                    cy_pt,
                    r * k,
                    px(1.0),
                    p_copy.border_solid.opacity(0.7),
                );
            }
        },
    )
    .size(px(disc_sz));

    let active_acct_id = app.account_id.clone();

    let member_sleeve = surface_card(p, neu)
        .rounded(px(24.0))
        .when(wide_prof, |el| el.w(px(sleeve_w)).min_h(px(560.0)).flex_shrink_0())
        .when(!wide_prof, |el| el.w_full())
        .p(px(26.0))
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .gap(px(24.0))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(12.0))
                .child(
                    // Profile Vinyl Record + Circular Cover-Fit Avatar + Spindle (klik ganti foto)
                    div()
                        .id("prof-vinyl-avatar")
                        .relative()
                        .size(px(disc_sz))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .on_click(cx.listener(|_this, _, _, cx| {
                            let rx = cx.prompt_for_paths(PathPromptOptions {
                                files: true,
                                directories: false,
                                multiple: false,
                                prompt: Some("Pilih foto profil (JPG/PNG/WebP)".into()),
                            });
                            cx.spawn(async move |weak, cx| {
                                if let Ok(Ok(Some(paths))) = rx.await {
                                    if let Some(p) = paths.into_iter().next() {
                                        let _ = weak.update(cx, |app, cx| {
                                            app.upload_avatar_file(p);
                                            cx.notify();
                                        });
                                    }
                                }
                            })
                            .detach();
                        }))
                        .child(vinyl_backdrop)
                        .child(
                            div()
                                .absolute()
                                .size(px(avatar_sz))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(avatar_square(
                                    app.avatar_path.clone(),
                                    &initials,
                                    avatar_sz,
                                    999.0,
                                    p.accent_border,
                                    p,
                                )),
                        )
                        .child(
                            div()
                                .absolute()
                                .size(px(10.0))
                                .rounded(px(999.0))
                                .bg(if has_avatar {
                                    p.lowest.opacity(0.28)
                                } else {
                                    p.accent
                                })
                                .border_1()
                                .border_color(if has_avatar {
                                    gpui::rgba(0xffffff59).into()
                                } else {
                                    p.lowest
                                }),
                        ),
                )
                .child(
                    div()
                        .text_size(px(28.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .truncate()
                        .child(username),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .child(tier_badge(tier, p))
                        .when(is_owner, |el| el.child(tier_badge("owner", p))),
                ),
        )
        .child(
            // Sleeve Vault Quota (1:1 Gambar 2!)
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .child(div().text_color(p.soft).child("Vault"))
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.vault)
                                .child(format!("{vault_pct}%")),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(6.0))
                        .rounded(px(3.0))
                        .bg(p.lowest)
                        .when(neu, |el| el.shadow(p.neu_recessed(px(2.5))))
                        .overflow_hidden()
                        .child(div().h_full().w(gpui::relative(vault_ratio)).bg(p.vault)),
                )
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(10.0))
                        .text_color(p.placeholder)
                        .child(format!(
                            "{:.2} / {:.2} GB · {vault_pct}%",
                            app.vault_quota.used_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
                            (app.vault_quota.quota_bytes as f64 / (1024.0 * 1024.0 * 1024.0)).max(0.01),
                        )),
                ),
        )
        .child(
            // Editorial Underlined Actions side-by-side centered (1:1 Gambar 2!)
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(36.0))
                .pt(px(4.0))
                .child(
                    div()
                        .id("prof-toggle-edit")
                        .pb(px(4.0))
                        .border_b_2()
                        .border_color(if is_edit { p.accent } else { p.ink })
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if is_edit { p.accent } else { p.ink })
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.78))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.profile_tab = if this.profile_tab == "edit" {
                                "overview".into()
                            } else {
                                "edit".into()
                            };
                            cx.notify();
                        }))
                        .child(if is_edit {
                            if en { "Overview" } else { "Ringkasan" }
                        } else {
                            "Edit"
                        }),
                )
                .child(
                    div()
                        .id("prof-logout-link")
                        .pb(px(4.0))
                        .border_b_2()
                        .border_color(p.error)
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.error)
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.78))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.remove_account(&active_acct_id, cx);
                            cx.notify();
                        }))
                        .child(if en { "Sign out" } else { "Keluar" }),
                ),
        );

    // ─── RIGHT COLUMN: Editorial Liner Notes (Overview or Edit) ───
    let right_col = if !is_edit {
        render_liner_overview(app, p, neu, cx)
    } else {
        render_liner_edit(app, p, neu, cx)
    };

    div()
        .id("profile-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .px(px(if wide_prof { 36.0 } else { 20.0 }))
        .pt(px(24.0))
        .pb(px(112.0))
        .child(
            div()
                .w_full()
                .flex()
                .when(wide_prof, |el| el.items_start())
                .when(!wide_prof, |el| el.flex_col().items_stretch())
                .gap(px(if wide_prof { 28.0 } else { 20.0 }))
                .child(member_sleeve)
                .child(right_col.when(!wide_prof, |el| el.w_full())),
        )
        .into_any_element()
}

fn render_liner_overview(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let playing = app.is_playing();
    let tick = app.tick_counter;

    let (total_plays, listen_mins, hires_pct, top_album) =
        if let Some(ref st) = app.profile_stats {
            let mins = st.total_listen_ms / 60_000;
            let hrs = mins / 60;
            let rem = mins % 60;
            let time_str = if hrs > 0 {
                if en {
                    format!("{hrs}h {rem}m")
                } else {
                    format!("{hrs}j {rem}m")
                }
            } else {
                format!("{rem}m")
            };
            (
                format!("{}x", st.total_plays),
                time_str,
                format!("{}%", st.hires_pct),
                if st.top_album.trim().is_empty() {
                    "—".into()
                } else {
                    st.top_album.clone()
                },
            )
        } else {
            let plays = app.history_items.len();
            let ms: i64 = app
                .history_items
                .iter()
                .map(|h| h.track.duration_ms.max(0))
                .sum();
            let mins = ms / 60_000;
            let hrs = mins / 60;
            let rem = mins % 60;
            let time_str = if hrs > 0 {
                if en {
                    format!("{hrs}h {rem}m")
                } else {
                    format!("{hrs}j {rem}m")
                }
            } else {
                format!("{rem}m")
            };
            let hr = app
                .history_items
                .iter()
                .filter(|h| h.track.is_hi_res())
                .count();
            let hr_p = if plays > 0 { (hr * 100) / plays } else { 0 };
            (
                format!("{plays}x"),
                time_str,
                format!("{hr_p}%"),
                app.top_song_tracks
                    .first()
                    .map(|t| t.album.clone())
                    .unwrap_or_else(|| "—".into()),
            )
        };

    let top_songs = app.top_song_tracks.clone();
    let top_counts = app.top_song_counts.clone();
    let top_artists = app
        .profile_stats
        .as_ref()
        .map(|s| s.top_artists.clone())
        .unwrap_or_default();

    // Typographic Stats Ledger (tetap lebar penuh responsif sesuai layar — tanpa gap!)
    let stats_ledger = div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(hairline(p))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.0))
                .py(px(4.0))
                .child(metric_col(total_plays, if en { "Total Plays" } else { "Total putar" }, p.ink, p))
                .child(div().w(px(1.0)).h(px(44.0)).bg(p.border))
                .child(metric_col(listen_mins, if en { "Listen Time" } else { "Waktu dengar" }, p.accent, p))
                .child(div().w(px(1.0)).h(px(44.0)).bg(p.border))
                .child(metric_col(hires_pct, "Hi-Res", p.vault, p))
                .child(div().w(px(1.0)).h(px(44.0)).bg(p.border))
                .child(metric_col(top_album, if en { "Top Album" } else { "Album teratas" }, p.ink, p)),
        )
        .child(hairline(p));

    // Left Chart: Frequently Played (1:1 Gambar 2!)
    let mut songs_list = div().w_full().flex().flex_col();
    for (idx, song) in top_songs.iter().take(5).enumerate() {
        if idx > 0 {
            songs_list = songs_list.child(hairline(p));
        }
        let is_cur = app
            .current_track()
            .map(|c| c.id == song.id)
            .unwrap_or(false);
        let plays = top_counts.get(idx).copied().unwrap_or(0);
        let list_c = top_songs.clone();
        songs_list = songs_list.child(
            div()
                .id(SharedString::from(format!("prof-song-{idx}")))
                .w_full()
                .h(px(42.0))
                .px(px(6.0))
                .rounded(px(8.0))
                .when(is_cur, |el| el.bg(p.accent_soft))
                .hover(|s| s.bg(p.low))
                .flex()
                .items_center()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.play_queue(list_c.clone(), idx);
                    cx.notify();
                }))
                .child(
                    div()
                        .w(px(22.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_shrink_0()
                        .child(if is_cur {
                            equalizer_bars(playing, tick, p.accent).into_any_element()
                        } else {
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.0))
                                .text_color(if idx == 0 { p.accent } else { p.placeholder })
                                .child(format!("{:02}", idx + 1))
                                .into_any_element()
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if is_cur { p.accent } else { p.ink })
                        .truncate()
                        .child(song.title.clone()),
                )
                .child(
                    div()
                        .max_w(px(140.0))
                        .text_size(px(12.0))
                        .text_color(p.soft)
                        .truncate()
                        .child(song.artist.clone()),
                )
                .child(
                    div()
                        .w(px(38.0))
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .text_color(if idx == 0 || is_cur { p.accent } else { p.soft })
                        .flex()
                        .justify_end()
                        .flex_shrink_0()
                        .child(format!("{plays}x")),
                ),
        );
    }

    // Right Chart: Top artists dengan bar proporsional horizontal (1:1 Gambar 2!)
    let max_art_plays = top_artists
        .iter()
        .map(|a| a.plays.max(1))
        .max()
        .unwrap_or(1) as f32;
    let mut artists_list = div().w_full().flex().flex_col();
    if top_artists.is_empty() {
        artists_list = artists_list.child(
            div()
                .py(px(12.0))
                .text_size(px(12.0))
                .text_color(p.soft)
                .child(if en {
                    "No top artists data yet."
                } else {
                    "Belum ada data artis teratas."
                }),
        );
    } else {
        for (idx, art) in top_artists.iter().take(5).enumerate() {
            let ratio = ((art.plays as f32) / max_art_plays).clamp(0.08, 1.0);
            artists_list = artists_list.child(
                div()
                    .w_full()
                    .h(px(42.0))
                    .px(px(6.0))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(22.0))
                            .font_family(font_mono())
                            .text_size(px(11.0))
                            .text_color(if idx == 0 { p.accent } else { p.placeholder })
                            .flex_shrink_0()
                            .child(format!("{:02}", idx + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .truncate()
                            .child(art.artist.clone()),
                    )
                    .child(
                        div()
                            .w(px(112.0))
                            .h(px(6.0))
                            .rounded(px(3.0))
                            .bg(p.low)
                            .when(neu, |el| el.shadow(p.neu_recessed(px(2.0))))
                            .overflow_hidden()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(ratio))
                                    .rounded(px(3.0))
                                    .bg(if idx == 0 {
                                        p.accent
                                    } else if idx <= 2 {
                                        p.vault
                                    } else {
                                        p.soft
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .w(px(38.0))
                            .font_family(font_mono())
                            .text_size(px(11.0))
                            .text_color(p.soft)
                            .flex()
                            .justify_end()
                            .flex_shrink_0()
                            .child(format!("{}x", art.plays)),
                    ),
            );
        }
    }

    // Horizontal Account Tickets (1:1 Gambar 2: 3 kolom lebar, 2 sedang, 1 sempit!)
    let cw = app.content_width();
    let ticket_cols: u16 = if cw >= 1140.0 {
        3
    } else if cw >= 820.0 {
        2
    } else {
        1
    };
    let mut tickets = div().w_full().grid().grid_cols(ticket_cols).gap(px(12.0));
    for acct in &app.accounts {
        let is_cur = acct.id == app.account_id;
        let id_sw = acct.id.clone();
        let id_rm = acct.id.clone();
        let av = app.account_avatar_paths.get(&acct.id).cloned();
        let init: String = acct.username.chars().take(2).collect::<String>().to_uppercase();
        let mut ticket = div()
            .h(px(84.0))
            .px(px(14.0))
            .py(px(12.0))
            .rounded(px(12.0))
            .bg(if is_cur { p.low } else { p.lowest })
            .border_1()
            .border_color(if is_cur { p.accent_border } else { p.border_soft })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0));
        if neu {
            ticket = ticket.shadow(if is_cur {
                p.neu_recessed(px(3.5))
            } else {
                p.neu_raised(px(4.0))
            });
        }
        tickets = tickets.child(
            ticket
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .min_w_0()
                        .flex_1()
                        .child(avatar_square(
                            av,
                            &init,
                            38.0,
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
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.ink)
                                        .truncate()
                                        .child(acct.username.clone()),
                                )
                                .child(tier_badge_sm(&acct.tier, p)),
                        ),
                )
                .child(if is_cur {
                    div()
                        .size(px(8.0))
                        .rounded(px(999.0))
                        .bg(p.vault)
                        .shadow(vec![gpui::BoxShadow {
                            color: p.vault.opacity(0.65),
                            offset: gpui::point(px(0.0), px(0.0)),
                            blur_radius: px(8.0),
                            spread_radius: px(0.0),
                            inset: false,
                        }])
                        .flex_shrink_0()
                        .into_any_element()
                } else {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .flex_shrink_0()
                        .child(
                            div()
                                .id(SharedString::from(format!("ptick-sw-{}", acct.id)))
                                .font_family(font_mono())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.accent)
                                .cursor_pointer()
                                .hover(|s| s.opacity(0.78))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.switch_account(&id_sw, cx);
                                    cx.notify();
                                }))
                                .child(tr("use_account", en)),
                        )
                        .child(
                            div()
                                .id(SharedString::from(format!("ptick-rm-{}", acct.id)))
                                .size(px(24.0))
                                .rounded(px(6.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(p.destructive_hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.remove_account(&id_rm, cx);
                                    cx.notify();
                                }))
                                .child(icon("trash", px(13.0), p.soft)),
                        )
                        .into_any_element()
                }),
        );
    }

    let play_top = top_songs.clone();

    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(22.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(32.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(if en { "PROFILE" } else { "PROFIL" }),
                )
                .child(
                    icon_btn("prof-refresh", "refresh", 34.0, false, p, neu).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.refresh_current_account();
                            cx.notify();
                        },
                    )),
                ),
        )
        .child(stats_ledger)
        .when(app.stats_capped, |el| {
            el.child(
                div()
                    .font_family(font_mono())
                    .text_size(px(11.0))
                    .text_color(p.placeholder)
                    .child(if en {
                        "Fallback stats: computed from the last 200 plays."
                    } else {
                        "Statistik fallback: dihitung dari 200 riwayat terakhir."
                    }),
            )
        })
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(if cw >= 940.0 { 2 } else { 1 })
                .gap(px(28.0))
                .child(
                    div()
                        .min_w_0()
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
                                        .text_size(px(20.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.ink)
                                        .child(tr("frequently_played", en)),
                                )
                                .when(!top_songs.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .id("prof-play-top")
                                            .font_family(font_mono())
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.accent)
                                            .cursor_pointer()
                                            .hover(|s| s.opacity(0.8))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.play_queue(play_top.clone(), 0);
                                                cx.notify();
                                            }))
                                            .child(format!("▸ {}", tr("play_top", en))),
                                    )
                                }),
                        )
                        .child(songs_list),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.ink)
                                .child(tr("top_artists", en)),
                        )
                        .child(artists_list),
                ),
        )
        .child(
            div()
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
                                .text_size(px(20.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.ink)
                                .child(if en { "Accounts" } else { "Akun" }),
                        )
                        .child(
                            div()
                                .id("prof-add-acct")
                                .h(px(30.0))
                                .px(px(12.0))
                                .rounded(px(10.0))
                                .border_1()
                                .border_color(p.border)
                                .when(neu, |el| el.bg(p.neu_raised_bg()).shadow(p.neu_raised(px(4.0))))
                                .when(!neu, |el| el.bg(p.base))
                                .hover(|s| s.bg(p.high).border_color(p.border_solid))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.open_add_account();
                                    cx.notify();
                                }))
                                .child(icon("plus", px(14.0), p.ink))
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.ink)
                                        .child(if en { "Add account" } else { "Tambah akun" }),
                                ),
                        ),
                )
                .child(tickets),
        )
}

fn render_liner_edit(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(28.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(if en {
                            "Edit Profile & Security"
                        } else {
                            "Edit Profil & Keamanan"
                        }),
                )
                .when(app.avatar_path.is_some(), |el| {
                    el.child(
                        danger_btn(
                            "prof-del-av",
                            if en {
                                "Remove Profile Photo"
                            } else {
                                "Hapus Foto Profil"
                            },
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.delete_avatar();
                            cx.notify();
                        })),
                    )
                }),
        )
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(2)
                .gap(px(18.0))
                .child(
                    surface_card(p, neu)
                        .p(px(20.0))
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(tr("profile_details", en)),
                        )
                        .child(form_field(
                            tr("display_name", en),
                            text_input_box(
                                app,
                                "prof-disp-in",
                                ActiveInput::ProfileDisplay,
                                tr("display_name", en),
                                false,
                                p,
                                neu,
                                cx,
                            ),
                            p,
                        ))
                        .child(form_field(
                            tr("bio_label", en),
                            text_input_box(
                                app,
                                "prof-bio-in",
                                ActiveInput::ProfileBio,
                                tr("bio_label", en),
                                false,
                                p,
                                neu,
                                cx,
                            ),
                            p,
                        ))
                        .child(
                            primary_btn("prof-save-btn", tr("save_profile", en), p, neu).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.save_profile_edit();
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(
                    surface_card(p, neu)
                        .p(px(20.0))
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(tr("change_password", en)),
                        )
                        .child(form_field(
                            tr("current_password", en),
                            text_input_box(
                                app,
                                "pw-cur-in",
                                ActiveInput::PasswordCurrent,
                                tr("current_password", en),
                                true,
                                p,
                                neu,
                                cx,
                            ),
                            p,
                        ))
                        .child(form_field(
                            tr("new_password", en),
                            text_input_box(
                                app,
                                "pw-new-in",
                                ActiveInput::PasswordNew,
                                tr("new_password", en),
                                true,
                                p,
                                neu,
                                cx,
                            ),
                            p,
                        ))
                        .child(form_field(
                            tr("confirm_password", en),
                            text_input_box(
                                app,
                                "pw-cfm-in",
                                ActiveInput::PasswordConfirm,
                                tr("confirm_password", en),
                                true,
                                p,
                                neu,
                                cx,
                            ),
                            p,
                        ))
                        .child(
                            primary_btn("pw-save-btn", tr("update_password", en), p, neu).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.submit_password_change();
                                    cx.notify();
                                }),
                            ),
                        ),
                ),
        )
}

fn metric_col(val: String, label: &'static str, color: gpui::Hsla, p: &Palette) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .child(
            div()
                .text_size(px(28.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color)
                .truncate()
                .child(val),
        )
        .child(
            div()
                .font_family(font_mono())
                .text_size(px(11.0))
                .text_color(p.soft)
                .child(label),
        )
}

fn form_field(label: &'static str, input: gpui::Stateful<Div>, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.soft)
                .child(label),
        )
        .child(input)
}
