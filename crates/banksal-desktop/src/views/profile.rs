use gpui::prelude::FluentBuilder;
use gpui::{
    canvas, div, px, AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement,
    ParentElement, PathPromptOptions, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    avatar_square, danger_btn, equalizer_bars, hairline, icon_btn, multiline_input_box, neu_pill,
    primary_btn, recessed_box, surface_card, text_input_box, text_input_box_validated, tier_badge,
    tier_badge_sm, tier_badge_styled,
};
use crate::i18n::tr;
use crate::icons::icon;
use crate::state::{
    format_chart_bucket_display, web_portal_origin, ActiveInput, BanksalApp, StatsChartState,
};
use crate::theme::{font_mono, Palette};
use crate::views::player::{paint_circle_fill, paint_circle_stroke};

fn open_avatar_picker(en: bool, cx: &mut Context<BanksalApp>) {
    let rx = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(
            if en {
                "Select profile photo (JPG/PNG/WebP)"
            } else {
                "Pilih foto profil (JPG/PNG/WebP)"
            }
            .into(),
        ),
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
}

pub(crate) fn web_admin_url(server_url: &str) -> Option<String> {
    web_portal_origin(server_url).map(|origin| format!("{origin}/admin"))
}

pub(crate) fn web_vault_url(server_url: &str) -> Option<String> {
    web_portal_origin(server_url).map(|origin| format!("{origin}/app/vault"))
}

#[cfg(test)]
mod web_admin_url_tests {
    use super::web_admin_url;

    #[test]
    fn maps_official_api_origin_to_web_portal() {
        assert_eq!(
            web_admin_url("https://api.banksal.my.id"),
            Some("https://banksal.my.id/admin".into())
        );
        assert_eq!(
            web_admin_url("https://API.BANKSAL.MY.ID/api/v1?foo=1#bar"),
            Some("https://banksal.my.id/admin".into())
        );
    }

    #[test]
    fn strips_path_query_fragment_for_self_hosted_origins() {
        assert_eq!(
            web_admin_url("https://music.example.com/sub/path?x=1#frag"),
            Some("https://music.example.com/admin".into())
        );
        assert_eq!(
            web_admin_url("http://127.0.0.1:8080/api"),
            Some("http://127.0.0.1:8080/admin".into())
        );
    }

    #[test]
    fn rejects_invalid_or_non_http_urls() {
        assert_eq!(web_admin_url("ftp://banksal.my.id"), None);
        assert_eq!(web_admin_url("javascript:alert(1)"), None);
        assert_eq!(web_admin_url("https://user:pass@banksal.my.id"), None);
        assert_eq!(web_admin_url(""), None);
    }
}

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

    let is_unlimited = is_owner || app.vault_quota.quota_unlimited;
    let vault_ratio = if !is_unlimited && app.vault_quota.quota_bytes > 0 {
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
                    // Profile Vinyl Record + Circular Cover-Fit Avatar + Spindle + Camera Badge
                    div()
                        .id("prof-vinyl-avatar")
                        .relative()
                        .size(px(disc_sz))
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.94))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.avatar_busy {
                                return;
                            }
                            open_avatar_picker(en, cx);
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
                        )
                        .child(
                            div()
                                .absolute()
                                .right(px((disc_sz - avatar_sz) * 0.5 - 2.0))
                                .bottom(px((disc_sz - avatar_sz) * 0.5 - 2.0))
                                .size(px(30.0))
                                .rounded(px(999.0))
                                .bg(if app.avatar_busy { p.high } else { p.accent })
                                .border_2()
                                .border_color(p.lowest)
                                .shadow(vec![gpui::BoxShadow {
                                    color: gpui::rgba(0x00000055).into(),
                                    offset: gpui::point(px(0.0), px(2.0)),
                                    blur_radius: px(8.0),
                                    spread_radius: px(0.0),
                                    inset: false,
                                }])
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon(
                                    "camera",
                                    px(14.0),
                                    if app.avatar_busy { p.soft } else { p.on_primary },
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(28.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.ink)
                                .truncate()
                                .child(username),
                        )
                        .when_some(user.as_ref(), |el, u| {
                            el.child(
                                div()
                                    .font_family(font_mono())
                                    .text_size(px(11.0))
                                    .text_color(p.placeholder)
                                    .child(format!("@{} · ID {}", u.username, u.id)),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(8.0))
                        .child(tier_badge_styled(
                            tier,
                            user.as_ref().map(|u| u.tier_name.as_str()).unwrap_or(""),
                            user.as_ref().map(|u| u.tier_color.as_str()).unwrap_or(""),
                            p,
                        ))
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
                        .child(if is_unlimited {
                            format!(
                                "{:.2} GB / {}",
                                app.vault_quota.used_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
                                if en { "Unlimited" } else { "Tanpa batas" },
                            )
                        } else {
                            format!(
                                "{:.2} / {:.2} GB · {vault_pct}%",
                                app.vault_quota.used_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
                                (app.vault_quota.quota_bytes as f64 / (1024.0 * 1024.0 * 1024.0))
                                    .max(0.01),
                            )
                        }),
                ),
        )
        .child(
            // Wrapped centered actions so Sign out never overflows the left profile card
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_center()
                .gap_x(px(18.0))
                .gap_y(px(10.0))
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
                        .id("prof-open-billing")
                        .pb(px(4.0))
                        .border_b_2()
                        .border_color(p.accent)
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent)
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.78))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_billing();
                            cx.notify();
                        }))
                        .child(if en { "Plans" } else { "Paket" }),
                )
                .when(app.is_owner(), |row| {
                    let Some(admin_url) = web_admin_url(&app.server_url) else {
                        return row;
                    };
                    row.child(
                        div()
                            .id("prof-open-web-admin")
                            .pb(px(4.0))
                            .border_b_2()
                            .border_color(p.border)
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.soft)
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.78))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.open_url(&admin_url);
                            }))
                            .child("Web Admin"),
                    )
                })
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

    let is_period_ready = matches!(&app.stats_chart_state, StatsChartState::Ready(_));
    let period_stats = match &app.stats_chart_state {
        StatsChartState::Ready(st) => Some(st),
        _ => app.profile_stats.as_ref(),
    };
    let period_lbl = if is_period_ready {
        match app.stats_period.as_str() {
            "day" => {
                if en {
                    "Today"
                } else {
                    "Hari ini"
                }
            }
            "week" => {
                if en {
                    "Last 7 days"
                } else {
                    "7 hari terakhir"
                }
            }
            "month" => {
                if en {
                    "Last 30 days"
                } else {
                    "30 hari terakhir"
                }
            }
            "year" => {
                if en {
                    "Last 12 months"
                } else {
                    "12 bulan terakhir"
                }
            }
            _ => {
                if en {
                    "Selected period"
                } else {
                    "Periode dipilih"
                }
            }
        }
    } else if app.profile_stats.is_some() {
        if en {
            "All time"
        } else {
            "Sepanjang waktu"
        }
    } else if en {
        "Latest history"
    } else {
        "Riwayat terbaru"
    };

    let (total_plays, listen_mins, hires_pct, top_album) =
        if let Some(st) = period_stats {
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

    let (top_songs, top_counts, top_artists) = match &app.stats_chart_state {
        StatsChartState::Ready(st) => (
            st.top_songs.iter().map(|s| s.track.clone()).collect(),
            st.top_songs
                .iter()
                .map(|s| s.plays.max(0) as usize)
                .collect(),
            st.top_artists.clone(),
        ),
        _ => (
            app.top_song_tracks.clone(),
            app.top_song_counts.clone(),
            app.profile_stats
                .as_ref()
                .map(|s| s.top_artists.clone())
                .unwrap_or_default(),
        ),
    };

    // Typographic Stats Ledger (mengikuti periode terpilih)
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
                .child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.soft)
                        .child(period_lbl.to_uppercase()),
                ),
        )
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
    let activity_chart = render_listening_chart_card(app, p, neu, cw, cx);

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
        .child(activity_chart)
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

fn format_listen_duration_short(ms: i64, en: bool) -> String {
    let mins = (ms.max(0) + 30_000) / 60_000;
    let hrs = mins / 60;
    let rem = mins % 60;
    if hrs > 0 {
        if en {
            if rem > 0 {
                format!("{hrs}h {rem}m")
            } else {
                format!("{hrs}h")
            }
        } else if rem > 0 {
            format!("{hrs}j {rem}m")
        } else {
            format!("{hrs}j")
        }
    } else {
        format!("{mins}m")
    }
}

fn format_axis_minutes(mins: f32, en: bool) -> String {
    let m = mins.round().max(0.0) as i64;
    if m >= 60 {
        let h = m / 60;
        let rem = m % 60;
        let unit = if en { "h" } else { "j" };
        if rem == 0 {
            format!("{h}{unit}")
        } else {
            format!("{:.1}{unit}", (m as f32) / 60.0)
        }
    } else {
        format!("{m}m")
    }
}

fn render_listening_chart_card(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cw: f32,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let period = app.stats_period.as_str();
    let metric = app.stats_metric.as_str();
    let chart_loading = app.is_stats_chart_loading();
    let (series, from_fallback, chart_error) = app.effective_chart_series();
    let is_partial_sample = from_fallback && app.history_items.len() >= 200;

    let total_plays: i64 = series.iter().map(|pt| pt.plays.max(0)).sum();
    let total_listen_ms: i64 = series.iter().map(|pt| pt.listen_ms.max(0)).sum();
    let total_hires: i64 = series.iter().map(|pt| pt.hires_plays.max(0)).sum();
    let total_hires_ms: i64 = series.iter().map(|pt| pt.hires_listen_ms.max(0)).sum();
    let hires_pct = if total_plays > 0 {
        (total_hires * 100) / total_plays
    } else {
        0
    };
    let time_split_supported = metric != "time"
        || total_hires == 0
        || total_hires_ms > 0;

    let values: Vec<f32> = series
        .iter()
        .map(|pt| {
            if metric == "time" {
                (pt.listen_ms.max(0) as f32) / 60_000.0
            } else {
                pt.plays.max(0) as f32
            }
        })
        .collect();
    let max_val = values.iter().copied().fold(0.0_f32, f32::max);

    let default_idx = values
        .iter()
        .enumerate()
        .fold(None::<(usize, f32)>, |best, (i, &v)| {
            if v <= 0.0 {
                return best;
            }
            match best {
                None => Some((i, v)),
                Some((_, bv)) if v >= bv => Some((i, v)),
                Some(_) => best,
            }
        })
        .map(|(i, _)| i)
        .unwrap_or_else(|| series.len().saturating_sub(1));

    let active_idx = app
        .stats_chart_selected_idx
        .filter(|&i| i < series.len())
        .unwrap_or(default_idx);

    let (y_top, y_mid) = if metric == "time" {
        let top = max_val.max(1.0);
        (
            format_axis_minutes(top, en),
            format_axis_minutes(top * 0.5, en),
        )
    } else {
        let top = max_val.ceil().max(1.0) as i64;
        let mid = ((top as f32) * 0.5).round() as i64;
        (format!("{top}"), format!("{mid}"))
    };

    let period_opts: [(&str, &str); 4] = [
        ("day", if en { "Daily" } else { "Harian" }),
        ("week", if en { "Weekly" } else { "Mingguan" }),
        ("month", if en { "Monthly" } else { "Bulanan" }),
        ("year", if en { "Yearly" } else { "Tahunan" }),
    ];

    let mut period_pills = div().flex().items_center().gap(px(6.0));
    for (key, label) in period_opts {
        let k = key.to_string();
        let active = period == key;
        period_pills = period_pills.child(
            neu_pill(
                SharedString::from(format!("stats-period-{key}")),
                label,
                active,
                p,
                neu,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_stats_period(&k);
                cx.notify();
            })),
        );
    }

    let metric_pills = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(
            neu_pill(
                "stats-metric-plays",
                if en { "Plays" } else { "Putar" },
                metric != "time",
                p,
                neu,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.stats_metric = "plays".into();
                cx.notify();
            })),
        )
        .child(
            neu_pill(
                "stats-metric-time",
                if en { "Time" } else { "Durasi" },
                metric == "time",
                p,
                neu,
            )
            .on_click(cx.listener(|this, _, _, cx| {
                this.stats_metric = "time".into();
                cx.notify();
            })),
        );

    let bar_gap = match period {
        "week" => 8.0,
        "year" => 6.0,
        "day" => 3.0,
        _ => 3.0,
    };
    let bar_max_w = match period {
        "week" => 88.0,
        "year" => 52.0,
        "day" => 32.0,
        _ => 28.0,
    };
    let bar_radius = match period {
        "week" | "year" => 8.0,
        _ => 5.0,
    };

    let len = series.len();
    let mut bars_row = div()
        .relative()
        .size_full()
        .flex()
        .items_end()
        .gap(px(bar_gap));
    let mut labels_row = div()
        .w_full()
        .h(px(22.0))
        .pt(px(6.0))
        .flex()
        .items_center()
        .gap(px(bar_gap));

    for (idx, pt) in series.iter().enumerate() {
        let val = values[idx];
        let is_sel = idx == active_idx;
        let has_val = val > 0.0 && max_val > 0.0;
        let bar_h = if has_val {
            ((val / max_val) * 124.0).max(6.0)
        } else {
            2.5
        };

        let hires_frac: Option<f32> = if metric == "time" {
            if !time_split_supported {
                None
            } else if pt.listen_ms > 0 {
                Some((pt.hires_listen_ms.clamp(0, pt.listen_ms) as f32) / (pt.listen_ms as f32))
            } else {
                Some(0.0)
            }
        } else if pt.plays > 0 {
            Some((pt.hires_plays.clamp(0, pt.plays) as f32) / (pt.plays as f32))
        } else {
            Some(0.0)
        };
        let (hires_h, other_h) = match (has_val, hires_frac) {
            (true, Some(frac)) => {
                let hh = bar_h * frac;
                (hh, (bar_h - hh).max(0.0))
            }
            (true, None) => (bar_h, 0.0),
            (false, _) => (0.0, 0.0),
        };

        let (axis_lbl, _) = format_chart_bucket_display(period, &pt.key, &pt.label, en);
        let show_tick = match period {
            "week" => true,
            "year" => cw >= 820.0 || idx % 2 == 0 || idx + 1 == len,
            "day" => idx % 3 == 0 || idx + 1 == len,
            _ => idx == 0 || idx % 5 == 0 || idx + 1 == len,
        };

        let mut bar_body = div()
            .w_full()
            .max_w(px(bar_max_w))
            .h(px(bar_h))
            .rounded_t(px(bar_radius))
            .overflow_hidden()
            .flex()
            .flex_col();

        if has_val {
            if is_sel {
                bar_body = bar_body.shadow(vec![gpui::BoxShadow {
                    color: p.accent.opacity(0.38),
                    offset: gpui::point(px(0.0), px(0.0)),
                    blur_radius: px(10.0),
                    spread_radius: px(0.0),
                    inset: false,
                }]);
            }
            if other_h > 0.25 {
                bar_body = bar_body.child(
                    div()
                        .w_full()
                        .h(px(other_h))
                        .bg(p.vault.opacity(if is_sel { 1.0 } else { 0.68 })),
                );
            }
            if hires_h > 0.25 {
                bar_body = bar_body.child(
                    div()
                        .w_full()
                        .h(px(hires_h))
                        .bg(p.accent.opacity(if is_sel { 1.0 } else { 0.84 })),
                );
            }
        } else {
            bar_body = bar_body.bg(p.border_solid.opacity(if is_sel { 0.95 } else { 0.42 }));
        }

        bars_row = bars_row.child(
            div()
                .id(SharedString::from(format!("stats-bar-{period}-{idx}")))
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .justify_end()
                .items_center()
                .gap(px(4.0))
                .cursor_pointer()
                .hover(|s| s.opacity(0.92))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.stats_chart_selected_idx = Some(idx);
                    cx.notify();
                }))
                .when(is_sel && has_val, |el| {
                    el.child(div().size(px(4.5)).rounded(px(999.0)).bg(p.accent))
                })
                .child(bar_body),
        );

        labels_row = labels_row.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .font_family(font_mono())
                .text_size(px(10.0))
                .font_weight(if is_sel {
                    FontWeight::BOLD
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if is_sel { p.accent } else { p.placeholder })
                .child(if show_tick || is_sel {
                    axis_lbl
                } else {
                    String::new()
                }),
        );
    }

    let detail_el = if let Some(sel) = series.get(active_idx) {
        let (_, detail_title) = format_chart_bucket_display(period, &sel.key, &sel.label, en);
        let dur_s = format_listen_duration_short(sel.listen_ms, en);
        div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child(detail_title),
            )
            .child(
                div()
                    .font_family(font_mono())
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.accent)
                    .child(if en {
                        format!("{} plays", sel.plays)
                    } else {
                        format!("{}x putar", sel.plays)
                    }),
            )
            .child(
                div()
                    .font_family(font_mono())
                    .text_size(px(11.5))
                    .text_color(p.soft)
                    .child(format!("· {dur_s}")),
            )
            .when(sel.hires_plays > 0, |el| {
                el.child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .text_color(p.vault)
                        .child(format!("· {} Hi-Res", sel.hires_plays)),
                )
            })
    } else {
        div()
    };

    let summary_text = if chart_error.is_some() {
        if en {
            "Unable to load listening statistics from server.".to_string()
        } else {
            "Gagal memuat statistik mendengarkan dari server.".to_string()
        }
    } else {
        let dur_str = format_listen_duration_short(total_listen_ms, en);
        if is_partial_sample {
            if en {
                format!("Partial sample (last 200 plays): {total_plays} plays · {dur_str} · {hires_pct}% Hi-Res")
            } else {
                format!("Sampel parsial (200 riwayat terakhir): {total_plays}x putar · {dur_str} · {hires_pct}% Hi-Res")
            }
        } else if en {
            format!("{total_plays} plays · {dur_str} · {hires_pct}% Hi-Res")
        } else {
            format!("{total_plays}x putar · {dur_str} · {hires_pct}% Hi-Res")
        }
    };

    surface_card(p, neu)
        .rounded(px(18.0))
        .p(px(20.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(icon("bar_chart", px(16.0), p.accent))
                                .child(
                                    div()
                                        .text_size(px(17.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.ink)
                                        .child(if en {
                                            "Listening Activity"
                                        } else {
                                            "Grafik Mendengarkan"
                                        }),
                                )
                                .when(chart_loading, |el| {
                                    el.child(
                                        div()
                                            .font_family(font_mono())
                                            .text_size(px(10.5))
                                            .text_color(p.accent)
                                            .child(if en { "Updating…" } else { "Memuat…" }),
                                    )
                                })
                                .when(is_partial_sample && !chart_loading, |el| {
                                    el.child(
                                        div()
                                            .px(px(7.0))
                                            .py(px(2.0))
                                            .rounded(px(6.0))
                                            .bg(p.accent_soft)
                                            .border_1()
                                            .border_color(p.accent_border)
                                            .font_family(font_mono())
                                            .text_size(px(10.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.accent)
                                            .child(if en {
                                                "Partial · 200 plays"
                                            } else {
                                                "Sampel · 200 riwayat"
                                            }),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.5))
                                .text_color(if chart_error.is_some() { p.error } else { p.soft })
                                .child(summary_text),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(px(8.0))
                        .child(period_pills)
                        .child(div().w(px(1.0)).h(px(20.0)).bg(p.border))
                        .child(metric_pills),
                ),
        )
        .child(
            recessed_box(p, neu)
                .w_full()
                .rounded(px(14.0))
                .px(px(14.0))
                .pt(px(16.0))
                .pb(px(10.0))
                .flex()
                .items_stretch()
                .gap(px(10.0))
                .child(
                    div()
                        .w(px(36.0))
                        .h(px(140.0))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .items_end()
                        .flex_shrink_0()
                        .font_family(font_mono())
                        .text_size(px(10.0))
                        .text_color(p.placeholder)
                        .child(y_top)
                        .child(y_mid)
                        .child("0"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(140.0))
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .flex()
                                        .flex_col()
                                        .justify_between()
                                        .child(div().w_full().h(px(1.0)).bg(p.border.opacity(0.45)))
                                        .child(div().w_full().h(px(1.0)).bg(p.border.opacity(0.45)))
                                        .child(div().w_full().h(px(1.0)).bg(p.border_solid.opacity(0.65))),
                                )
                                .child(bars_row)
                                .when(chart_error.is_some(), |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .px(px(14.0))
                                                    .py(px(8.0))
                                                    .rounded(px(12.0))
                                                    .bg(p.base.opacity(0.95))
                                                    .border_1()
                                                    .border_color(p.error.opacity(0.5))
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .child(
                                                        div()
                                                            .font_family(font_mono())
                                                            .text_size(px(11.0))
                                                            .text_color(p.error)
                                                            .child(if en {
                                                                "Failed to load chart"
                                                            } else {
                                                                "Gagal memuat grafik"
                                                            }),
                                                    )
                                                    .child(
                                                        div()
                                                            .id("stats-chart-retry")
                                                            .px(px(10.0))
                                                            .py(px(4.0))
                                                            .rounded(px(8.0))
                                                            .bg(p.accent_soft)
                                                            .border_1()
                                                            .border_color(p.accent_border)
                                                            .font_family(font_mono())
                                                            .text_size(px(10.5))
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(p.accent)
                                                            .cursor_pointer()
                                                            .hover(|s| s.opacity(0.85))
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.fetch_stats_chart();
                                                                cx.notify();
                                                            }))
                                                            .child(if en { "Retry" } else { "Coba lagi" }),
                                                    ),
                                            ),
                                    )
                                })
                                .when(chart_error.is_none() && total_plays == 0 && !chart_loading, |el| {
                                    el.child(
                                        div()
                                            .absolute()
                                            .inset_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(
                                                div()
                                                    .px(px(12.0))
                                                    .py(px(5.0))
                                                    .rounded(px(999.0))
                                                    .bg(p.base.opacity(0.9))
                                                    .border_1()
                                                    .border_color(p.border)
                                                    .font_family(font_mono())
                                                    .text_size(px(11.0))
                                                    .text_color(p.soft)
                                                    .child(if en {
                                                        "No listening activity in this period"
                                                    } else {
                                                        "Belum ada aktivitas pada periode ini"
                                                    }),
                                            ),
                                    )
                                }),
                        )
                        .child(labels_row),
                ),
        )
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .flex_wrap()
                .gap(px(10.0))
                .child(detail_el)
                .child(if time_split_supported {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .font_family(font_mono())
                        .text_size(px(10.5))
                        .text_color(p.soft)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(div().size(px(8.0)).rounded(px(2.5)).bg(p.accent))
                                .child("Hi-Res"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .child(div().size(px(8.0)).rounded(px(2.5)).bg(p.vault))
                                .child(if en {
                                    "Standard / Lossless"
                                } else {
                                    "Standar / Lossless"
                                }),
                        )
                } else {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .font_family(font_mono())
                        .text_size(px(10.5))
                        .text_color(p.soft)
                        .child(div().size(px(8.0)).rounded(px(2.5)).bg(p.accent))
                        .child(if en {
                            "Total listen time"
                        } else {
                            "Total waktu dengar"
                        })
                }),
        )
}

fn render_liner_edit(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let cw = app.content_width();
    let initials: String = app
        .profile
        .as_ref()
        .map(|u| {
            if !u.display.trim().is_empty() {
                u.display.as_str()
            } else {
                u.username.as_str()
            }
        })
        .unwrap_or("BK")
        .chars()
        .take(2)
        .collect::<String>()
        .to_uppercase();
    let has_avatar = app.avatar_path.is_some();
    let busy = app.avatar_busy;

    let upload_label = if busy {
        if en {
            "Uploading…"
        } else {
            "Mengunggah…"
        }
    } else if has_avatar {
        if en {
            "Change Photo"
        } else {
            "Ganti Foto"
        }
    } else if en {
        "Upload Photo"
    } else {
        "Unggah Foto"
    };

    let mut upload_btn = div()
        .id("prof-upload-av")
        .h(px(36.0))
        .px(px(16.0))
        .rounded(px(11.0))
        .when(busy, |el| el.bg(p.high))
        .when(!busy, |el| el.bg(p.neu_primary_bg()))
        .text_color(if busy { p.soft } else { p.on_primary })
        .text_size(px(12.5))
        .font_weight(FontWeight::BOLD)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.0))
        .when(!busy, |el| el.cursor_pointer().hover(|s| s.bg(p.primary)))
        .when(neu && !busy, |el| el.shadow(p.neu_primary()))
        .on_click(cx.listener(move |this, _, _, cx| {
            if this.avatar_busy {
                return;
            }
            open_avatar_picker(en, cx);
        }))
        .child(icon(
            "camera",
            px(14.0),
            if busy { p.soft } else { p.on_primary },
        ))
        .child(upload_label);
    if neu && busy {
        upload_btn = upload_btn.shadow(p.neu_recessed(px(3.0)));
    }

    let photo_card = surface_card(p, neu)
        .p(px(20.0))
        .flex()
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap(px(16.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(16.0))
                .min_w_0()
                .child(avatar_square(
                    app.avatar_path.clone(),
                    &initials,
                    72.0,
                    999.0,
                    p.accent_border,
                    p,
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if en { "Profile Photo" } else { "Foto Profil" }),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(p.soft)
                                .child(if en {
                                    "JPG, PNG, or WebP · Cropped square and refreshed instantly."
                                } else {
                                    "JPG, PNG, atau WebP · Dipotong persegi dan langsung diperbarui."
                                }),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .flex_wrap()
                .gap(px(10.0))
                .child(upload_btn)
                .when(has_avatar && !busy, |el| {
                    el.child(
                        danger_btn(
                            "prof-del-av",
                            if en { "Remove Photo" } else { "Hapus Foto" },
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.delete_avatar();
                            cx.notify();
                        })),
                    )
                }),
        );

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
                ),
        )
        .child(photo_card)
        .child(
            div()
                .w_full()
                .grid()
                .grid_cols(if cw >= 940.0 { 2 } else { 1 })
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
                        .child({
                            let cur_uname = app
                                .profile
                                .as_ref()
                                .map(|u| u.username.clone())
                                .unwrap_or_default();
                            let cur_uid = app.profile.as_ref().map(|u| u.id).unwrap_or(0);
                            let typed = app.profile_username_input.trim().to_string();
                            let uname_changed = !typed.is_empty() && typed != cur_uname;
                            let st = app.username_check_status.as_str();
                            let badge = match st {
                                "checking" => Some((tr("username_checking", en), p.high, p.soft)),
                                "available" => Some((tr("username_available", en), p.vault.opacity(0.16), p.vault)),
                                "taken" => Some((tr("username_taken", en), p.error_bg, p.on_error)),
                                "invalid" => Some((tr("username_invalid", en), p.error_bg, p.on_error)),
                                "unchanged" if uname_changed => Some((tr("username_ready", en), p.vault.opacity(0.16), p.vault)),
                                _ => None,
                            };
                            let mut box_col = div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .pb(px(12.0))
                                .border_b_1()
                                .border_color(p.border)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.soft)
                                                .child(tr("username_label", en)),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .when(cur_uid > 0, |el| {
                                                    el.child(
                                                        div()
                                                            .font_family(font_mono())
                                                            .text_size(px(10.5))
                                                            .text_color(p.placeholder)
                                                            .child(format!("ID: {cur_uid}")),
                                                    )
                                                })
                                                .when_some(badge, |el, (lbl, bg, fg)| {
                                                    el.child(
                                                        div()
                                                            .px(px(7.0))
                                                            .py(px(2.0))
                                                            .rounded(px(999.0))
                                                            .bg(bg)
                                                            .text_size(px(10.0))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(fg)
                                                            .child(lbl),
                                                    )
                                                }),
                                        ),
                                )
                                .child(text_input_box(
                                    app,
                                    "prof-uname-in",
                                    ActiveInput::ProfileUsername,
                                    tr("username_label", en),
                                    false,
                                    p,
                                    neu,
                                    cx,
                                ));
                            if !app.username_check_reason.is_empty() {
                                box_col = box_col.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.error)
                                        .child(app.username_check_reason.clone()),
                                );
                            } else {
                                box_col = box_col.child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.placeholder)
                                        .child(tr("username_hint", en)),
                                );
                            }
                            if uname_changed {
                                let can_submit = !app.username_busy
                                    && matches!(st, "available" | "unchanged")
                                    && !app.profile_username_password_input.is_empty();
                                box_col = box_col
                                    .child(form_field(
                                        tr("current_password", en),
                                        text_input_box(
                                            app,
                                            "prof-uname-pw-in",
                                            ActiveInput::ProfileUsernamePassword,
                                            tr("current_password", en),
                                            true,
                                            p,
                                            neu,
                                            cx,
                                        ),
                                        p,
                                    ))
                                    .child(
                                        secondary_btn_sm(
                                            "prof-uname-save-btn",
                                            if app.username_busy {
                                                "..."
                                            } else {
                                                tr("username_save", en)
                                            },
                                            p,
                                            neu,
                                        )
                                        .when(!can_submit, |el| el.opacity(0.5))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if can_submit {
                                                this.submit_username_change();
                                                cx.notify();
                                            }
                                        })),
                                    );
                            }
                            box_col
                        })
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
                        .child({
                            let bio_len = app.profile_bio_input.chars().count();
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.soft)
                                                .child(tr("bio_label", en)),
                                        )
                                        .child(
                                            div()
                                                .font_family(font_mono())
                                                .text_size(px(11.0))
                                                .text_color(if bio_len >= 300 {
                                                    p.accent
                                                } else {
                                                    p.placeholder
                                                })
                                                .child(format!("{bio_len} / 300")),
                                        ),
                                )
                                .child(multiline_input_box(
                                    app,
                                    "prof-bio-in",
                                    ActiveInput::ProfileBio,
                                    tr("bio_label", en),
                                    108.0,
                                    p,
                                    neu,
                                    cx,
                                ))
                        })
                        .child({
                            let email_verified =
                                app.profile.as_ref().map_or(false, |u| u.email_verified);
                            let cur_email = app
                                .profile
                                .as_ref()
                                .map(|u| u.email.clone())
                                .unwrap_or_default();
                            let pending_email = app
                                .profile
                                .as_ref()
                                .map(|u| u.pending_email.clone())
                                .unwrap_or_default();
                            let badge = if !pending_email.is_empty() {
                                Some((tr("email_pending_badge", en), p.accent.opacity(0.16), p.accent))
                            } else if email_verified {
                                Some((tr("email_verified_badge", en), p.vault.opacity(0.16), p.vault))
                            } else if !cur_email.is_empty() {
                                Some((tr("email_unverified_badge", en), p.accent.opacity(0.16), p.accent))
                            } else {
                                None
                            };

                            let mut col = div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(12.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(p.soft)
                                                .child(tr("email_label", en)),
                                        )
                                        .when_some(badge, |el, (lbl, bg, fg)| {
                                            el.child(
                                                div()
                                                    .px(px(8.0))
                                                    .py(px(2.0))
                                                    .rounded(px(999.0))
                                                    .bg(bg)
                                                    .text_size(px(10.5))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(fg)
                                                    .child(lbl),
                                            )
                                        }),
                                )
                                .child(text_input_box(
                                    app,
                                    "prof-email-in",
                                    ActiveInput::ProfileEmail,
                                    tr("email_placeholder", en),
                                    false,
                                    p,
                                    neu,
                                    cx,
                                ))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.placeholder)
                                        .child(tr("email_hint", en)),
                                );

                            if email_verified
                                && !app
                                    .profile_email_input
                                    .trim()
                                    .eq_ignore_ascii_case(cur_email.trim())
                            {
                                col = col.child(form_field(
                                    tr("current_password", en),
                                    text_input_box(
                                        app,
                                        "prof-email-pw-in",
                                        ActiveInput::ProfileEmailPassword,
                                        tr("current_password", en),
                                        true,
                                        p,
                                        neu,
                                        cx,
                                    ),
                                    p,
                                ));
                            }

                            if !pending_email.is_empty() {
                                let pe_resend = pending_email.clone();
                                col = col.child(
                                    recessed_box(p, neu)
                                        .p(px(12.0))
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(11.5))
                                                .text_color(p.soft)
                                                .child(if en {
                                                    format!("Enter the 6-digit code sent to {pending_email}:")
                                                } else {
                                                    format!("Masukkan kode 6 digit yang dikirim ke {pending_email}:")
                                                }),
                                        )
                                        .child(text_input_box(
                                            app,
                                            "prof-email-otp-in",
                                            ActiveInput::ProfileEmailOtp,
                                            tr("otp_placeholder", en),
                                            false,
                                            p,
                                            neu,
                                            cx,
                                        ))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(8.0))
                                                .child(
                                                    primary_btn(
                                                        "prof-email-otp-confirm",
                                                        tr("verify_code_btn", en),
                                                        p,
                                                        neu,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.confirm_pending_email();
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    secondary_btn_sm(
                                                        "prof-email-otp-resend",
                                                        tr("resend_code", en),
                                                        p,
                                                        neu,
                                                    )
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.send_email_verification(Some(pe_resend.clone()));
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    secondary_btn_sm(
                                                        "prof-email-otp-cancel",
                                                        tr("cancel_pending_email", en),
                                                        p,
                                                        neu,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.cancel_pending_email();
                                                        cx.notify();
                                                    })),
                                                ),
                                        ),
                                );
                            } else if !cur_email.is_empty() && !email_verified {
                                let ce_verify = cur_email.clone();
                                col = col.child(
                                    secondary_btn_sm(
                                        "prof-email-verify-btn",
                                        tr("send_verify_code", en),
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.send_email_verification(Some(ce_verify.clone()));
                                        cx.notify();
                                    })),
                                );
                            }
                            col
                        })
                        .child(
                            primary_btn("prof-save-btn", tr("save_profile", en), p, neu).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.save_profile_edit();
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child({
                    let rmode = app.profile_reset_mode.as_str();
                    let mut pw_card = surface_card(p, neu)
                        .p(px(20.0))
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if rmode.is_empty() {
                                    tr("change_password", en)
                                } else {
                                    tr("reset_password_title", en)
                                }),
                        );
                    if rmode == "request" || rmode == "confirm" {
                        let is_confirm = rmode == "confirm";
                        if !app.reset_info.is_empty() {
                            pw_card = pw_card.child(
                                div()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(9.0))
                                    .bg(p.vault.opacity(0.16))
                                    .text_size(px(11.5))
                                    .text_color(p.vault)
                                    .child(app.reset_info.clone()),
                            );
                        }
                        if !app.reset_error.is_empty() {
                            pw_card = pw_card.child(
                                div()
                                    .px(px(10.0))
                                    .py(px(7.0))
                                    .rounded(px(9.0))
                                    .bg(p.error_bg)
                                    .text_size(px(11.5))
                                    .text_color(p.on_error)
                                    .child(app.reset_error.clone()),
                            );
                        }
                        pw_card = pw_card.child(form_field(
                            tr("email_label", en),
                            text_input_box(
                                app,
                                "prof-reset-email-in",
                                ActiveInput::ResetEmail,
                                tr("email_placeholder", en),
                                false,
                                p,
                                neu,
                                cx,
                            ),
                            p,
                        ));
                        if is_confirm {
                            let r_new_too_short = !app.reset_new_password_input.is_empty()
                                && app.reset_new_password_input.chars().count() < 8;
                            let r_mismatch = !app.reset_confirm_password_input.is_empty()
                                && app.reset_confirm_password_input != app.reset_new_password_input;
                            pw_card = pw_card
                                .child(form_field(
                                    tr("otp_placeholder", en),
                                    text_input_box(
                                        app,
                                        "prof-reset-code-in",
                                        ActiveInput::ResetCode,
                                        "123456",
                                        false,
                                        p,
                                        neu,
                                        cx,
                                    ),
                                    p,
                                ))
                                .child(form_field(
                                    tr("new_password", en),
                                    text_input_box_validated(
                                        app,
                                        "prof-reset-new-in",
                                        ActiveInput::ResetNewPassword,
                                        "••••••••",
                                        true,
                                        r_new_too_short,
                                        p,
                                        neu,
                                        cx,
                                    ),
                                    p,
                                ))
                                .when(r_new_too_short, |el| {
                                    el.child(
                                        div().text_size(px(11.0)).text_color(p.error).child(
                                            if en {
                                                "Minimum 8 characters."
                                            } else {
                                                "Minimal 8 karakter."
                                            },
                                        ),
                                    )
                                })
                                .child(form_field(
                                    tr("confirm_password", en),
                                    text_input_box_validated(
                                        app,
                                        "prof-reset-cfm-in",
                                        ActiveInput::ResetConfirmPassword,
                                        "••••••••",
                                        true,
                                        r_mismatch,
                                        p,
                                        neu,
                                        cx,
                                    ),
                                    p,
                                ))
                                .when(r_mismatch, |el| {
                                    el.child(
                                        div().text_size(px(11.0)).text_color(p.error).child(
                                            if en {
                                                "Passwords do not match."
                                            } else {
                                                "Kata sandi tidak sama."
                                            },
                                        ),
                                    )
                                });
                        }
                        pw_card = pw_card.child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap(px(8.0))
                                .child(
                                    primary_btn(
                                        "prof-reset-submit-btn",
                                        if app.reset_busy {
                                            "..."
                                        } else if is_confirm {
                                            tr("reset_password_btn", en)
                                        } else {
                                            tr("send_reset_code", en)
                                        },
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if is_confirm {
                                            this.submit_password_reset_confirm();
                                        } else {
                                            this.submit_password_reset_request();
                                        }
                                        cx.notify();
                                    })),
                                )
                                .when(is_confirm, |el| {
                                    el.child(
                                        secondary_btn_sm(
                                            "prof-reset-resend-btn",
                                            tr("resend_code", en),
                                            p,
                                            neu,
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.restart_password_reset();
                                            cx.notify();
                                        })),
                                    )
                                })
                                .child(
                                    secondary_btn_sm(
                                        "prof-reset-cancel-btn",
                                        tr("cancel", en),
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cancel_password_reset();
                                        cx.notify();
                                    })),
                                ),
                        );
                        pw_card
                    } else {
                        let pw_too_short = !app.password_new_input.is_empty()
                            && app.password_new_input.chars().count() < 8;
                        let pw_mismatch = !app.password_confirm_input.is_empty()
                            && app.password_confirm_input != app.password_new_input;
                        let pw_form_invalid = pw_too_short
                            || pw_mismatch
                            || app.password_new_input.is_empty()
                            || app.password_confirm_input.is_empty();
                        pw_card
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
                                text_input_box_validated(
                                    app,
                                    "pw-new-in",
                                    ActiveInput::PasswordNew,
                                    tr("new_password", en),
                                    true,
                                    pw_too_short,
                                    p,
                                    neu,
                                    cx,
                                ),
                                p,
                            ))
                            .when(pw_too_short, |el| {
                                el.child(
                                    div().text_size(px(11.0)).text_color(p.error).child(if en {
                                        "Minimum 8 characters."
                                    } else {
                                        "Minimal 8 karakter."
                                    }),
                                )
                            })
                            .child(form_field(
                                tr("confirm_password", en),
                                text_input_box_validated(
                                    app,
                                    "pw-cfm-in",
                                    ActiveInput::PasswordConfirm,
                                    tr("confirm_password", en),
                                    true,
                                    pw_mismatch,
                                    p,
                                    neu,
                                    cx,
                                ),
                                p,
                            ))
                            .when(pw_mismatch, |el| {
                                el.child(
                                    div().text_size(px(11.0)).text_color(p.error).child(if en {
                                        "Passwords do not match."
                                    } else {
                                        "Kata sandi tidak sama."
                                    }),
                                )
                            })
                            .when(app.profile.as_ref().map_or(false, |u| u.email_verified), |el| {
                                let sent_to = app.password_otp_sent_to.clone();
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(5.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .text_size(px(12.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(p.soft)
                                                        .child(tr("pw_otp_label", en)),
                                                )
                                                .child(
                                                    secondary_btn_sm(
                                                        "pw-send-code-btn",
                                                        if app.password_code_busy {
                                                            "..."
                                                        } else {
                                                            tr("send_pw_code", en)
                                                        },
                                                        p,
                                                        neu,
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.send_password_change_code();
                                                        cx.notify();
                                                    })),
                                                ),
                                        )
                                        .child(text_input_box(
                                            app,
                                            "pw-otp-in",
                                            ActiveInput::PasswordOtp,
                                            tr("otp_placeholder", en),
                                            false,
                                            p,
                                            neu,
                                            cx,
                                        ))
                                        .when(!sent_to.is_empty(), |el2| {
                                            el2.child(
                                                div()
                                                    .text_size(px(11.0))
                                                    .text_color(p.placeholder)
                                                    .child(if en {
                                                        format!("Code sent to {sent_to} (valid 10 min).")
                                                    } else {
                                                        format!("Kode terkirim ke {sent_to} (berlaku 10 menit).")
                                                    }),
                                            )
                                        }),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .flex_wrap()
                                    .gap(px(10.0))
                                    .child(
                                        primary_btn("pw-save-btn", tr("update_password", en), p, neu)
                                            .when(pw_form_invalid, |el| el.opacity(0.5))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if pw_form_invalid {
                                                    return;
                                                }
                                                this.submit_password_change();
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("prof-forgot-pw-link")
                                            .text_size(px(11.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.accent)
                                            .cursor_pointer()
                                            .hover(|s| s.opacity(0.8))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.open_profile_password_reset();
                                                cx.notify();
                                            }))
                                            .child(tr("forgot_password", en)),
                                    ),
                            )
                    }
                }),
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

fn secondary_btn_sm(
    id: &'static str,
    label: &'static str,
    p: &Palette,
    neu: bool,
) -> gpui::Stateful<Div> {
    let mut b = div()
        .id(id)
        .px(px(11.0))
        .py(px(6.0))
        .rounded(px(9.0))
        .bg(p.base)
        .border_1()
        .border_color(p.border)
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.ink)
        .cursor_pointer()
        .hover(|s| s.bg(p.high));
    if neu {
        b = b.shadow(p.neu_raised(px(3.0)));
    }
    b.child(label)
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
