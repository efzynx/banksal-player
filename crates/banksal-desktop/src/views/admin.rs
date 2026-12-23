use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgba, ClipboardItem, Context, Div, ExternalPaths, FontWeight, InteractiveElement,
    IntoElement, MouseButton, ParentElement, PathPromptOptions, SharedString,
    StatefulInteractiveElement, Styled,
};

use crate::components::{
    avatar_square, badge_pill, console_toggle, danger_btn, icon_btn, primary_btn, recessed_box,
    secondary_btn, surface_card, text_input_box, tier_badge_sm, tier_badge_styled,
    tier_badge_styled_sm,
};
use crate::icons::icon;
use crate::state::{format_bytes, ActiveInput, BanksalApp};
use crate::theme::Palette;

fn format_quota_gb(bytes: i64) -> String {
    let gb = (bytes.max(0) as f64) / (1024.0 * 1024.0 * 1024.0);
    let s = format!("{gb:.6}");
    let trimmed = s.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() {
        "0".into()
    } else {
        trimmed.into()
    }
}

pub fn render_admin(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> gpui::AnyElement {
    let en = app.is_english();

    if !app.is_owner() {
        return div()
            .flex_1()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .p(px(28.0))
            .child(
                surface_card(p, neu)
                    .w(px(440.0))
                    .p(px(24.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .child(icon("lock", px(28.0), p.error))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(if en {
                                "Owner access required"
                            } else {
                                "Khusus akun Owner"
                            }),
                    )
                    .child(div().text_size(px(12.5)).text_color(p.soft).child(if en {
                        "Only server owners can open the admin console."
                    } else {
                        "Hanya owner server yang dapat membuka konsol admin."
                    })),
            )
            .into_any_element();
    }

    if app.admin_token.is_none() {
        return render_admin_unlock(app, p, neu, cx).into_any_element();
    }

    let tab = app.admin_tab.as_str();
    let header = div()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .flex_wrap()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .size(px(42.0))
                        .rounded(px(13.0))
                        .bg(p.accent_soft)
                        .border_1()
                        .border_color(p.accent_border)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon("shield_star", px(22.0), p.accent)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if en { "Admin Console" } else { "Konsol Admin" }),
                        )
                        .child(div().text_size(px(11.5)).text_color(p.soft).child(if en {
                            "Protected by a separate admin-scoped session token."
                        } else {
                            "Dilindungi token sesi admin terpisah (khusus di memori)."
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    icon_btn("admin-refresh", "refresh", 36.0, false, p, neu).on_click(
                        cx.listener(|this, _, _, cx| {
                            if this.admin_settings_dirty {
                                this.admin_settings_confirm_discard = true;
                            } else {
                                this.load_admin_all();
                            }
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    secondary_btn(
                        "admin-lock-btn",
                        if en { "Lock Admin" } else { "Kunci Admin" },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.lock_admin();
                        cx.notify();
                    })),
                ),
        );

    // Urutan menu disamakan dengan konsol admin web:
    // Ringkasan, API Key, Pengguna, Penyimpanan, Pengaturan.
    let tabs = [
        ("overview", if en { "Overview" } else { "Ringkasan" }),
        ("keys", "API Key"),
        ("users", if en { "Users" } else { "Pengguna" }),
        ("storage", if en { "Storage" } else { "Penyimpanan" }),
        ("settings", if en { "Settings" } else { "Pengaturan" }),
    ];
    let mut tab_bar = recessed_box(p, neu)
        .p(px(4.0))
        .rounded(px(14.0))
        .flex()
        .items_center()
        .gap(px(4.0))
        .flex_shrink_0();
    for (id, label) in tabs {
        let active = tab == id;
        let tab_key = id.to_string();
        let mut tbtn = div()
            .id(SharedString::from(format!("admin-tab-{id}")))
            .h(px(34.0))
            .px(px(16.0))
            .rounded(px(10.0))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(px(12.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if active { p.accent } else { p.soft })
            .border_1()
            .border_color(if active {
                p.accent_border
            } else {
                rgba(0x00000000).into()
            })
            .when(active, |el| el.bg(p.surface))
            .when(active && neu, |el| el.shadow(p.neu_raised(px(3.5))))
            .hover(|s| s.text_color(p.ink))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.admin_tab = tab_key.clone();
                this.admin_error.clear();
                match tab_key.as_str() {
                    "overview" => this.load_admin_stats(),
                    "keys" => this.load_admin_keys(),
                    "users" => this.load_admin_users(),
                    "storage" => {
                        this.load_admin_storage();
                        this.load_admin_storage_job();
                    }
                    "settings" => this.load_admin_settings(),
                    _ => {}
                }
                cx.notify();
            }))
            .child(label);
        if !active {
            tbtn = tbtn.bg(rgba(0x00000000));
        }
        tab_bar = tab_bar.child(tbtn);
    }

    let body = match tab {
        "keys" => render_admin_keys(app, p, neu, cx),
        "users" => render_admin_users(app, p, neu, cx),
        "storage" => render_admin_storage(app, p, neu, cx),
        "settings" => render_admin_settings(app, p, neu, cx),
        _ => render_admin_overview(app, p, neu),
    };

    let mut page = div().relative().flex_1().h_full().overflow_hidden().child(
        div()
            .id("admin-scroll")
            .size_full()
            .overflow_y_scroll()
            .p(px(24.0))
            .pb(px(108.0))
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(header)
            .child(div().flex().child(tab_bar))
            .when(app.admin_settings_confirm_discard, |el| {
                el.child(
                    surface_card(p, neu)
                        .p(px(12.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(div().text_size(px(12.0)).text_color(p.ink).child(if en {
                            "You have unsaved settings changes. Discard them and refresh?"
                        } else {
                            "Ada perubahan pengaturan yang belum disimpan. Buang dan muat ulang?"
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    secondary_btn(
                                        "admin-discard-keep",
                                        if en { "Keep Editing" } else { "Lanjutkan Edit" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.admin_settings_confirm_discard = false;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    danger_btn(
                                        "admin-discard-confirm",
                                        if en {
                                            "Discard & Refresh"
                                        } else {
                                            "Buang & Muat Ulang"
                                        },
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.admin_settings_dirty = false;
                                            this.admin_settings_confirm_discard = false;
                                            this.load_admin_all();
                                            cx.notify();
                                        },
                                    )),
                                ),
                        ),
                )
            })
            .when(!app.admin_error.is_empty(), |el| {
                el.child(
                    div()
                        .w_full()
                        .px(px(14.0))
                        .py(px(10.0))
                        .rounded(px(12.0))
                        .bg(p.error.opacity(0.12))
                        .border_1()
                        .border_color(p.error.opacity(0.45))
                        .text_size(px(12.0))
                        .text_color(p.error)
                        .child(app.admin_error.clone()),
                )
            })
            .child(body),
    );

    if let Some(ov) = render_admin_modal_overlay(app, p, neu, cx) {
        page = page.child(ov);
    }
    page.into_any_element()
}

fn render_admin_unlock(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    div()
        .flex_1()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .child(
            surface_card(p, neu)
                .w(px(440.0))
                .max_w_full()
                .p(px(28.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .size(px(46.0))
                                .rounded(px(14.0))
                                .bg(p.accent_soft)
                                .border_1()
                                .border_color(p.accent_border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon("shield_star", px(24.0), p.accent)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(18.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .child(if en {
                                            "Unlock Admin Console"
                                        } else {
                                            "Buka Konsol Admin"
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .text_color(p.soft)
                                        .child(if en {
                                            "Re-enter your owner password to mint an admin token."
                                        } else {
                                            "Masukkan sandi owner untuk membuat token admin sementara."
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.soft)
                        .child(if en {
                            "Your regular player token cannot call admin endpoints. This admin token lives in memory only and is revoked automatically when locked, signed out, or closed."
                        } else {
                            "Token player harian Anda tidak bisa mengakses endpoint admin. Token admin ini hanya disimpan di memori dan otomatis dicabut saat dikunci, logout, atau aplikasi ditutup."
                        }),
                )
                .when(!app.admin_error.is_empty(), |el| {
                    el.child(
                        div()
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(10.0))
                            .bg(p.error.opacity(0.12))
                            .border_1()
                            .border_color(p.error.opacity(0.4))
                            .text_size(px(12.0))
                            .text_color(p.error)
                            .child(app.admin_error.clone()),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.soft)
                                .child(if en { "Owner Password" } else { "Kata Sandi Owner" }),
                        )
                        .child(text_input_box(
                            app,
                            "admin-unlock-pw",
                            ActiveInput::AdminUnlockPassword,
                            if en {
                                "Enter owner password"
                            } else {
                                "Masukkan kata sandi owner"
                            },
                            true,
                            p,
                            neu,
                            cx,
                        )),
                )
                .child(
                    primary_btn(
                        "admin-unlock-submit",
                        if app.admin_mutating {
                            if en { "Verifying…" } else { "Memverifikasi…" }
                        } else if en {
                            "Unlock Admin"
                        } else {
                            "Buka Akses Admin"
                        },
                        p,
                        neu,
                    )
                    .w_full()
                    .when(app.admin_mutating, |el| el.opacity(0.6))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.unlock_admin();
                        cx.notify();
                    })),
                ),
        )
}

fn kpi_tile(label: &str, value: String, sub: String, p: &Palette, neu: bool) -> Div {
    surface_card(p, neu)
        .p(px(16.0))
        .flex()
        .flex_col()
        .gap(px(6.0))
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.soft)
                .child(label.to_string()),
        )
        .child(
            div()
                .text_size(px(24.0))
                .font_weight(FontWeight::BOLD)
                .text_color(p.ink)
                .child(value),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(p.placeholder)
                .child(sub),
        )
}

fn render_admin_overview(app: &BanksalApp, p: &Palette, neu: bool) -> Div {
    let en = app.is_english();
    let Some(ref st) = app.admin_stats else {
        return surface_card(p, neu)
            .p(px(24.0))
            .text_size(px(12.5))
            .text_color(p.soft)
            .child(if en {
                "Loading server metrics…"
            } else {
                "Memuat ringkasan server…"
            });
    };

    let mut bars = div()
        .w_full()
        .h(px(150.0))
        .flex()
        .items_end()
        .gap(px(10.0))
        .pt(px(12.0));
    for pt in &st.series {
        let ratio = (pt.bar.clamp(0, 100) as f32) / 100.0;
        let bar_h = (ratio * 100.0).max(4.0);
        bars = bars.child(
            div()
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_end()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(10.0))
                        .text_color(if pt.today { p.accent } else { p.placeholder })
                        .child(pt.value.to_string()),
                )
                .child(
                    div()
                        .w_full()
                        .max_w(px(36.0))
                        .h(px(bar_h))
                        .rounded_t(px(7.0))
                        .bg(if pt.today {
                            p.accent
                        } else {
                            p.vault.opacity(0.65)
                        }),
                )
                .child(
                    div()
                        .text_size(px(10.0))
                        .font_weight(if pt.today {
                            FontWeight::BOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if pt.today { p.ink } else { p.soft })
                        .child(pt.label.clone()),
                ),
        );
    }

    let mut ip_rows = div().flex().flex_col().gap(px(8.0));
    if st.top_ips.is_empty() {
        ip_rows = ip_rows.child(
            div()
                .text_size(px(12.0))
                .text_color(p.placeholder)
                .child(if en {
                    "No traffic recorded today."
                } else {
                    "Belum ada trafik hari ini."
                }),
        );
    } else {
        for ip in &st.top_ips {
            let pct_f = (ip.pct.clamp(0, 100) as f32) / 100.0;
            ip_rows = ip_rows.child(
                recessed_box(p, neu)
                    .px(px(12.0))
                    .py(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .text_size(px(12.0))
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .child(ip.full.clone()),
                            )
                            .child(
                                div()
                                    .text_color(p.soft)
                                    .child(format!("{} / {} ({}%)", ip.tracks, ip.cap, ip.pct)),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(4.0))
                            .rounded(px(999.0))
                            .bg(p.high)
                            .overflow_hidden()
                            .child(div().h_full().w(gpui::relative(pct_f)).bg(p.accent)),
                    ),
            );
        }
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .child(
            div()
                .grid()
                .grid_cols(4)
                .gap(px(12.0))
                .child(kpi_tile(
                    if en { "Active Keys" } else { "Key Aktif" },
                    st.keys.active.to_string(),
                    format!("{} {}", st.keys.total, if en { "total" } else { "total" }),
                    p,
                    neu,
                ))
                .child(kpi_tile(
                    if en { "Tracks Today" } else { "Lagu Hari Ini" },
                    st.today.tracks.to_string(),
                    st.today.day.clone(),
                    p,
                    neu,
                ))
                .child(kpi_tile(
                    if en { "Unique IPs" } else { "IP Unik" },
                    st.today.unique_ips.to_string(),
                    format!("{} {}", if en { "Uptime" } else { "Uptime" }, st.uptime),
                    p,
                    neu,
                ))
                .child(kpi_tile(
                    if en {
                        "Budget Today"
                    } else {
                        "Budget Hari Ini"
                    },
                    format!("{}%", st.today.budget_pct),
                    format!(
                        "{} / {}",
                        format_bytes(st.today.budget_used.max(0)),
                        format_bytes(st.today.budget_total.max(0))
                    ),
                    p,
                    neu,
                )),
        )
        .child(
            div()
                .w_full()
                .flex()
                .gap(px(14.0))
                .flex_wrap()
                .child(
                    surface_card(p, neu)
                        .flex_1()
                        .min_w(px(360.0))
                        .p(px(18.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if en { "7-Day Plays" } else { "Trafik 7 Hari" }),
                        )
                        .child(bars),
                )
                .child(
                    surface_card(p, neu)
                        .w(px(320.0))
                        .flex_shrink_0()
                        .p(px(18.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if en {
                                    "Top Active IPs"
                                } else {
                                    "IP Paling Aktif"
                                }),
                        )
                        .child(ip_rows),
                ),
        )
}

fn render_admin_users(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let Some(ref data) = app.admin_users else {
        return surface_card(p, neu)
            .p(px(24.0))
            .text_size(px(12.5))
            .text_color(p.soft)
            .child(if en {
                "Loading users…"
            } else {
                "Memuat daftar pengguna…"
            });
    };

    let mut table = div().w_full().flex().flex_col();
    table = table.child(
        div()
            .w_full()
            .px(px(14.0))
            .py(px(10.0))
            .border_b_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .gap(px(10.0))
            .text_size(px(10.5))
            .font_weight(FontWeight::BOLD)
            .text_color(p.soft)
            .child(
                div()
                    .flex_1()
                    .min_w(px(140.0))
                    .child(if en { "ACCOUNT" } else { "AKUN" }),
            )
            .child(div().w(px(74.0)).child("ROLE"))
            .child(
                div()
                    .w(px(190.0))
                    .child(if en { "TIER & VAULT" } else { "TIER & VAULT" }),
            )
            .child(div().w(px(80.0)).child("BYO R2"))
            .child(div().w(px(84.0)).child("STATUS"))
            .child(div().w(px(64.0)).child("KEY"))
            .child(
                div()
                    .w(px(192.0))
                    .text_right()
                    .child(if en { "ACTIONS" } else { "AKSI" }),
            ),
    );

    for u in &data.users {
        let u_quota = u.clone();
        let u_reset = u.clone();
        let u_disable = u.clone();
        let u_delete = u.clone();
        let quota_gb_val = (u.storage_quota_bytes.max(0) as f64) / (1024.0 * 1024.0 * 1024.0);
        let disp = if u.display.trim().is_empty() {
            u.username.clone()
        } else {
            u.display.clone()
        };
        let mut actions = div()
            .w(px(192.0))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(6.0))
            .child(
                secondary_btn(
                    SharedString::from(format!("adm-u-quota-{}", u.id)),
                    if en { "Manage" } else { "Atur" },
                    false,
                    p,
                    neu,
                )
                .h(px(30.0))
                .px(px(10.0))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.admin_quota_tier = if u_quota.tier.trim().is_empty() {
                        "free".into()
                    } else {
                        u_quota.tier.clone()
                    };
                    this.admin_quota_gb = format_quota_gb(u_quota.storage_quota_bytes);
                    this.admin_quota_byo = u_quota.byo_storage_enabled;
                    this.admin_quota_error.clear();
                    this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                    if this.admin_settings.is_none() {
                        this.load_admin_settings();
                    }
                    this.admin_quota_user = Some(u_quota.clone());
                    cx.notify();
                })),
            );
        if !u.is_self {
            actions = actions.child(
                icon_btn(
                    SharedString::from(format!("adm-u-reset-{}", u.id)),
                    "key",
                    30.0,
                    false,
                    p,
                    neu,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.admin_reset_password.clear();
                    this.admin_reset_error.clear();
                    this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                    this.revealed_inputs
                        .remove(&ActiveInput::AdminResetPassword);
                    this.revealed_until.remove(&ActiveInput::AdminResetPassword);
                    this.admin_reset_user = Some(u_reset.clone());
                    cx.notify();
                })),
            );
            if !u.disabled {
                actions = actions.child(
                    icon_btn(
                        SharedString::from(format!("adm-u-dis-{}", u.id)),
                        "lock",
                        30.0,
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.admin_disable_error.clear();
                        this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                        this.admin_disable_user = Some(u_disable.clone());
                        cx.notify();
                    })),
                );
            }
            actions = actions.child(
                icon_btn(
                    SharedString::from(format!("adm-u-del-{}", u.id)),
                    "trash",
                    30.0,
                    false,
                    p,
                    neu,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.admin_delete_error.clear();
                    this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                    this.admin_delete_user = Some(u_delete.clone());
                    cx.notify();
                })),
            );
        }

        table = table.child(
            div()
                .w_full()
                .px(px(14.0))
                .py(px(10.0))
                .border_b_1()
                .border_color(p.border_soft)
                .flex()
                .items_center()
                .gap(px(10.0))
                .hover(|s| s.bg(p.high.opacity(0.4)))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(140.0))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(avatar_square(
                            app.admin_user_avatars.get(&u.id).cloned(),
                            &disp
                                .chars()
                                .take(2)
                                .collect::<String>()
                                .to_uppercase(),
                            34.0,
                            10.0,
                            if u.role == "owner" {
                                p.accent.opacity(0.6)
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
                                .gap(px(1.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.ink)
                                        .truncate()
                                        .child(disp),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.soft)
                                        .truncate()
                                        .child(if u.is_self {
                                            format!(
                                                "@{} ({})",
                                                u.username,
                                                if en { "you" } else { "kamu" }
                                            )
                                        } else {
                                            format!("@{}", u.username)
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .w(px(74.0))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if u.role == "owner" { p.accent } else { p.soft })
                        .child(u.role_text.clone()),
                )
                .child(
                    div()
                        .w(px(210.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .min_w_0()
                        .child(if u.role == "owner" {
                            tier_badge_sm("owner", p)
                        } else {
                            tier_badge_styled_sm(&u.tier, &u.tier_name, &u.tier_color, p)
                        })
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.ink)
                                .truncate()
                                .child(if u.role == "owner" || u.quota_unlimited {
                                    format!(
                                        "{} / {}",
                                        format_bytes(u.storage_used_bytes.max(0)),
                                        if en { "Unlimited" } else { "Tanpa batas" }
                                    )
                                } else {
                                    format!(
                                        "{} / {:.1} GB",
                                        format_bytes(u.storage_used_bytes.max(0)),
                                        quota_gb_val
                                    )
                                }),
                        ),
                )
                .child(div().w(px(80.0)).flex().child(badge_pill(
                    if u.role == "owner" {
                        "Owner"
                    } else if u.byo_active {
                        if en {
                            "Active"
                        } else {
                            "Aktif"
                        }
                    } else if en {
                        "Locked"
                    } else {
                        "Terkunci"
                    },
                    if u.role == "owner" || u.byo_active {
                        "vault"
                    } else {
                        "neutral"
                    },
                    p,
                )))
                .child(div().w(px(84.0)).flex().child(badge_pill(
                    if u.disabled {
                        if en {
                            "Disabled"
                        } else {
                            "Nonaktif"
                        }
                    } else if en {
                        "Active"
                    } else {
                        "Aktif"
                    },
                    if u.disabled { "neutral" } else { "vault" },
                    p,
                )))
                .child(
                    div()
                        .w(px(64.0))
                        .text_size(px(12.0))
                        .text_color(p.soft)
                        .child(format!("{} / {}", u.active_keys, u.key_count)),
                )
                .child(actions),
        );
    }

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .grid()
                .grid_cols(4)
                .gap(px(12.0))
                .child(kpi_tile(
                    if en { "Accounts" } else { "Akun" },
                    data.summary.count.to_string(),
                    if en { "Total users" } else { "Total pengguna" }.into(),
                    p,
                    neu,
                ))
                .child(kpi_tile(
                    if en { "Active" } else { "Aktif" },
                    data.summary.active.to_string(),
                    if en { "Can sign in" } else { "Dapat masuk" }.into(),
                    p,
                    neu,
                ))
                .child(kpi_tile(
                    "Owner",
                    data.summary.owners.to_string(),
                    if en { "Admin role" } else { "Peran admin" }.into(),
                    p,
                    neu,
                ))
                .child(kpi_tile(
                    "Member",
                    data.summary.members.to_string(),
                    if en { "Standard role" } else { "Peran standar" }.into(),
                    p,
                    neu,
                )),
        )
        .child(
            surface_card(p, neu)
                .w_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .px(px(16.0))
                        .py(px(14.0))
                        .border_b_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if en {
                                    "Accounts & Vault Quotas"
                                } else {
                                    "Akun & Kuota Vault"
                                }),
                        )
                        .child(
                            primary_btn(
                                "admin-create-user-open",
                                if en { "+ Create User" } else { "+ Buat Akun" },
                                p,
                                neu,
                            )
                            .h(px(32.0))
                            .px(px(12.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_create_username.clear();
                                this.admin_create_display.clear();
                                this.admin_create_role = "member".into();
                                this.admin_create_password.clear();
                                this.admin_create_error.clear();
                                this.admin_modal_open_seq =
                                    this.admin_modal_open_seq.wrapping_add(1);
                                this.revealed_inputs
                                    .remove(&ActiveInput::AdminCreatePassword);
                                this.revealed_until
                                    .remove(&ActiveInput::AdminCreatePassword);
                                this.admin_create_open = true;
                                cx.notify();
                            })),
                        ),
                )
                .child(table),
        )
}

fn admin_section_head(title: &str, sub: &str, p: &Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(16.0))
                .font_weight(FontWeight::BOLD)
                .text_color(p.ink)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(p.soft)
                .child(sub.to_string()),
        )
}

fn render_admin_keys(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let Some(ref data) = app.admin_keys else {
        return surface_card(p, neu)
            .p(px(24.0))
            .text_size(px(12.5))
            .text_color(p.soft)
            .child(if en {
                "Loading API keys…"
            } else {
                "Memuat daftar API key…"
            });
    };

    let mut status_row = div().flex().items_center().gap(px(6.0)).flex_wrap();
    for (id, label) in [
        ("", if en { "All statuses" } else { "Semua Status" }),
        ("aktif", if en { "Active" } else { "Aktif" }),
        ("kedaluwarsa", if en { "Expired" } else { "Kedaluwarsa" }),
        ("dicabut", if en { "Revoked" } else { "Dicabut" }),
    ] {
        let active = app.admin_keys_status == id;
        let id_s = id.to_string();
        status_row = status_row.child(
            secondary_btn(
                SharedString::from(format!("adm-key-status-{id}")),
                label,
                active,
                p,
                neu,
            )
            .h(px(30.0))
            .px(px(10.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.admin_keys_status = id_s.clone();
                this.admin_keys_page = 1;
                this.load_admin_keys();
                cx.notify();
            })),
        );
    }
    let mut sort_row = div().flex().items_center().gap(px(6.0));
    for (id, label) in [
        ("terbaru", if en { "Newest" } else { "Terbaru" }),
        ("terlama", if en { "Oldest" } else { "Terlama" }),
        ("nama", if en { "Name" } else { "Nama" }),
    ] {
        let active = app.admin_keys_sort == id;
        let id_s = id.to_string();
        sort_row = sort_row.child(
            secondary_btn(
                SharedString::from(format!("adm-key-sort-{id}")),
                label,
                active,
                p,
                neu,
            )
            .h(px(30.0))
            .px(px(10.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.admin_keys_sort = id_s.clone();
                this.admin_keys_page = 1;
                this.load_admin_keys();
                cx.notify();
            })),
        );
    }

    let mut table = div().w_full().flex().flex_col();
    table = table.child(
        div()
            .w_full()
            .px(px(14.0))
            .py(px(10.0))
            .border_b_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .gap(px(10.0))
            .text_size(px(10.5))
            .font_weight(FontWeight::BOLD)
            .text_color(p.soft)
            .child(div().flex_1().min_w(px(150.0)).child(if en {
                "ADDON NAME"
            } else {
                "NAMA ADDON"
            }))
            .child(div().w(px(170.0)).child("API KEY"))
            .child(div().w(px(150.0)).child(if en { "QUOTA" } else { "KUOTA" }))
            .child(div().w(px(96.0)).child("STATUS"))
            .child(
                div()
                    .w(px(150.0))
                    .child(if en { "EXPIRES" } else { "KEDALUWARSA" }),
            )
            .child(
                div()
                    .w(px(196.0))
                    .text_right()
                    .child(if en { "ACTIONS" } else { "AKSI" }),
            ),
    );

    if data.keys.is_empty() {
        table = table.child(
            div()
                .w_full()
                .px(px(14.0))
                .py(px(18.0))
                .text_size(px(12.5))
                .text_color(p.soft)
                .child(if en {
                    "No API keys match. Issue the first key to start using addons."
                } else {
                    "Tidak ada API key yang cocok. Terbitkan key pertama untuk mulai memakai addon."
                }),
        );
    }

    for k in &data.keys {
        let k_edit = k.clone();
        let k_revoke = k.clone();
        let k_restore = k.clone();
        let k_delete = k.clone();
        let copy_value = k.copy_value.clone();
        let tone = if k.revoked {
            "neutral"
        } else if k.status == "aktif" {
            "vault"
        } else {
            "accent"
        };
        let quota = if k.unlimited {
            if en {
                "Unlimited".to_string()
            } else {
                "Tanpa batas".to_string()
            }
        } else if k.quota_text.trim().is_empty() {
            if en {
                "Global limits".to_string()
            } else {
                "Ikut global".to_string()
            }
        } else {
            k.quota_text.clone()
        };
        let mut actions = div()
            .w(px(196.0))
            .flex()
            .items_center()
            .justify_end()
            .gap(px(6.0))
            .child(
                icon_btn(
                    SharedString::from(format!("adm-key-copy-{}", k.id)),
                    "share",
                    30.0,
                    false,
                    p,
                    neu,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copy_value.clone()));
                    this.show_toast(if this.is_english() {
                        "Key ID copied."
                    } else {
                        "ID key disalin."
                    });
                    cx.notify();
                })),
            )
            .child(
                secondary_btn(
                    SharedString::from(format!("adm-key-edit-{}", k.id)),
                    if en { "Edit" } else { "Edit" },
                    false,
                    p,
                    neu,
                )
                .h(px(30.0))
                .px(px(10.0))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.admin_key_edit_name = k_edit.name.clone();
                    this.admin_key_edit_status = k_edit.status.clone();
                    this.admin_key_edit_original_status = k_edit.status.clone();
                    let max_days = this
                        .admin_keys
                        .as_ref()
                        .map(|d| d.limits.days)
                        .filter(|&d| d > 0)
                        .unwrap_or(30);
                    this.admin_key_edit_days = if k_edit.days_total > 0 {
                        k_edit.days_total.to_string()
                    } else {
                        max_days.to_string()
                    };
                    this.admin_key_edit_original_days = this.admin_key_edit_days.clone();
                    this.admin_key_edit_tracks = k_edit
                        .daily_tracks
                        .map(|n| n.to_string())
                        .unwrap_or_default();
                    this.admin_key_edit_gb = k_edit.daily_gb.clone();
                    this.admin_key_edit_slots =
                        k_edit.slots.map(|n| n.to_string()).unwrap_or_default();
                    this.admin_key_edit_unlimited = k_edit.unlimited;
                    this.admin_key_edit_error.clear();
                    this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                    this.admin_key_edit = Some(k_edit.clone());
                    cx.notify();
                })),
            );
        if k.revoked {
            actions = actions.child(
                secondary_btn(
                    SharedString::from(format!("adm-key-restore-{}", k.id)),
                    if en { "Restore" } else { "Pulihkan" },
                    false,
                    p,
                    neu,
                )
                .h(px(30.0))
                .px(px(10.0))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.admin_key_confirm_error.clear();
                    this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                    this.admin_key_confirm_kind = "restore".to_string();
                    this.admin_key_confirm = Some(k_restore.clone());
                    cx.notify();
                })),
            );
        } else {
            actions = actions.child(
                secondary_btn(
                    SharedString::from(format!("adm-key-revoke-{}", k.id)),
                    if en { "Revoke" } else { "Cabut" },
                    false,
                    p,
                    neu,
                )
                .h(px(30.0))
                .px(px(10.0))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.admin_key_confirm_error.clear();
                    this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                    this.admin_key_confirm_kind = "revoke".to_string();
                    this.admin_key_confirm = Some(k_revoke.clone());
                    cx.notify();
                })),
            );
        }
        actions = actions.child(
            icon_btn(
                SharedString::from(format!("adm-key-del-{}", k.id)),
                "trash",
                30.0,
                false,
                p,
                neu,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.admin_key_confirm_error.clear();
                this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                this.admin_key_confirm_kind = "delete".to_string();
                this.admin_key_confirm = Some(k_delete.clone());
                cx.notify();
            })),
        );

        table = table.child(
            div()
                .w_full()
                .px(px(14.0))
                .py(px(10.0))
                .border_b_1()
                .border_color(p.border_soft)
                .flex()
                .items_center()
                .gap(px(10.0))
                .hover(|s| s.bg(p.high.opacity(0.4)))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(150.0))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .truncate()
                                .child(k.name.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .truncate()
                                .child(match k.user_id {
                                    Some(uid) => format!("{} · user #{}", k.created, uid),
                                    None => k.created.clone(),
                                }),
                        ),
                )
                .child(
                    div()
                        .w(px(170.0))
                        .text_size(px(11.5))
                        .text_color(p.soft)
                        .truncate()
                        .child(k.masked.clone()),
                )
                .child(
                    div()
                        .w(px(150.0))
                        .text_size(px(11.5))
                        .text_color(p.ink)
                        .truncate()
                        .child(quota),
                )
                .child(
                    div()
                        .w(px(96.0))
                        .flex()
                        .child(badge_pill(k.status_label.clone(), tone, p)),
                )
                .child(
                    div()
                        .w(px(150.0))
                        .text_size(px(11.5))
                        .text_color(p.ink)
                        .truncate()
                        .child(if k.unlimited {
                            if en {
                                "No quota limit".to_string()
                            } else {
                                "Tanpa batas kuota".to_string()
                            }
                        } else if k.days_left > 0 {
                            if en {
                                format!("{} days left", k.days_left)
                            } else {
                                format!("Sisa {} hari", k.days_left)
                            }
                        } else {
                            k.expires_label.clone()
                        }),
                )
                .child(actions),
        );
    }

    let page = data.page.max(1);
    let pages = data.pages.max(1);
    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .w_full()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .flex_wrap()
                .child(admin_section_head(
                    "API Key",
                    if en {
                        "Issue a new key, edit status and quotas, or revoke access without affecting other keys."
                    } else {
                        "Terbitkan key baru, ubah status dan kuota, atau cabut akses tanpa mengganggu key lain."
                    },
                    p,
                ))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-key-revoke-all-open",
                                if en { "Revoke all" } else { "Cabut semua" },
                                false,
                                p,
                                neu,
                            )
                            .h(px(34.0))
                            .px(px(12.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_confirm_error.clear();
                                this.admin_modal_open_seq =
                                    this.admin_modal_open_seq.wrapping_add(1);
                                this.admin_key_confirm_kind = "revoke_all".to_string();
                                this.admin_key_confirm = None;
                                cx.notify();
                            })),
                        )
                        .child(
                            primary_btn(
                                "adm-key-create-open",
                                if en { "+ Add API Key" } else { "+ Tambah API Key" },
                                p,
                                neu,
                            )
                            .h(px(34.0))
                            .px(px(12.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_create_tier.clear();
                                this.admin_key_create_name.clear();
                                this.admin_key_create_tracks.clear();
                                this.admin_key_create_gb.clear();
                                this.admin_key_create_slots.clear();
                                this.admin_key_create_unlimited = false;
                                this.admin_key_create_error.clear();
                                this.admin_modal_open_seq =
                                    this.admin_modal_open_seq.wrapping_add(1);
                                this.admin_key_create_open = true;
                                cx.notify();
                            })),
                        ),
                ),
        )
        .child(
            surface_card(p, neu)
                .w_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .px(px(16.0))
                        .py(px(12.0))
                        .border_b_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .flex_wrap()
                        .child(
                            div().w(px(260.0)).child(text_input_box(
                                app,
                                "adm-key-search",
                                ActiveInput::AdminKeySearch,
                                if en {
                                    "Search addon or key..."
                                } else {
                                    "Cari addon atau key..."
                                },
                                false,
                                p,
                                neu,
                                cx,
                            )),
                        )
                        .child(
                            secondary_btn(
                                "adm-key-search-btn",
                                if en { "Search" } else { "Cari" },
                                false,
                                p,
                                neu,
                            )
                            .h(px(32.0))
                            .px(px(12.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_keys_page = 1;
                                this.load_admin_keys();
                                cx.notify();
                            })),
                        )
                        .child(status_row)
                        .child(sort_row),
                )
                .child(table)
                .child(
                    div()
                        .w_full()
                        .px(px(16.0))
                        .py(px(12.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.soft)
                                .child(if en {
                                    format!("{} keys · page {} / {}", data.total, page, pages)
                                } else {
                                    format!("{} key · halaman {} / {}", data.total, page, pages)
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    secondary_btn(
                                        "adm-key-prev",
                                        if en { "Previous" } else { "Sebelumnya" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .when(page <= 1, |el| el.opacity(0.5))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.admin_keys_page > 1 {
                                            this.admin_keys_page -= 1;
                                            this.load_admin_keys();
                                        }
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    secondary_btn(
                                        "adm-key-next",
                                        if en { "Next" } else { "Berikutnya" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .when(page >= pages, |el| el.opacity(0.5))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let pages = this
                                            .admin_keys
                                            .as_ref()
                                            .map(|d| d.pages.max(1))
                                            .unwrap_or(1);
                                        if this.admin_keys_page < pages {
                                            this.admin_keys_page += 1;
                                            this.load_admin_keys();
                                        }
                                        cx.notify();
                                    })),
                                ),
                        ),
                ),
        )
}

fn render_admin_storage(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    let Some(ref data) = app.admin_storage else {
        return surface_card(p, neu)
            .p(px(24.0))
            .text_size(px(12.5))
            .text_color(p.soft)
            .child(if en {
                "Loading storage…"
            } else {
                "Memuat penyimpanan…"
            });
    };

    if !data.available {
        return div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(admin_section_head(
                if en { "Storage" } else { "Penyimpanan" },
                if en {
                    "Browse the bucket, index files, and organize the catalog."
                } else {
                    "Jelajahi bucket, indeks berkas, dan rapikan katalog."
                },
                p,
            ))
            .child(
                surface_card(p, neu)
                    .p(px(24.0))
                    .text_size(px(12.5))
                    .text_color(p.soft)
                    .child(if data.reason.as_deref().unwrap_or("").trim().is_empty() {
                        if en {
                            "Storage is not available on this server.".to_string()
                        } else {
                            "Penyimpanan tidak tersedia di server ini.".to_string()
                        }
                    } else {
                        data.reason.clone().unwrap_or_default()
                    }),
            );
    }

    // Breadcrumb prefix.
    let mut crumbs = div().flex().items_center().gap(px(4.0)).flex_wrap();
    for seg in &data.segments {
        let target = seg.path.clone();
        crumbs = crumbs.child(
            secondary_btn(
                SharedString::from(format!("adm-storage-crumb-{}", seg.path)),
                seg.name.clone(),
                seg.path == data.prefix,
                p,
                neu,
            )
            .h(px(28.0))
            .px(px(9.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.admin_storage_prefix = target.clone();
                this.admin_storage_after.clear();
                this.admin_storage_selected.clear();
                this.load_admin_storage();
                cx.notify();
            })),
        );
    }

    let mut status_row = div().flex().items_center().gap(px(6.0));
    for (id, label) in [
        ("", if en { "All" } else { "Semua" }),
        ("belum", if en { "Not indexed" } else { "Belum terindeks" }),
        ("sudah", if en { "Indexed" } else { "Terindeks" }),
    ] {
        let active = app.admin_storage_status == id;
        let id_s = id.to_string();
        status_row = status_row.child(
            secondary_btn(
                SharedString::from(format!("adm-storage-status-{id}")),
                label,
                active,
                p,
                neu,
            )
            .h(px(30.0))
            .px(px(10.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.admin_storage_status = id_s.clone();
                this.admin_storage_after.clear();
                this.admin_storage_selected.clear();
                this.load_admin_storage();
                cx.notify();
            })),
        );
    }

    let selected_count = app.admin_storage_visible_selected().len();
    let job_running = app
        .admin_storage_job
        .as_ref()
        .map(|j| j.status == "running")
        .unwrap_or(false);

    let folder_cols = if app.content_width() >= 1120.0 {
        4
    } else if app.content_width() >= 820.0 {
        3
    } else {
        2
    };
    let mut folder_grid = div().w_full().grid().grid_cols(folder_cols).gap(px(8.0));
    for folder in &data.folders {
        let target = folder.path.clone();
        let display_name = folder.name.trim().trim_end_matches('/').to_string();
        folder_grid = folder_grid.child(
            div()
                .id(SharedString::from(format!(
                    "adm-storage-folder-{}",
                    folder.path
                )))
                .h(px(38.0))
                .px(px(11.0))
                .rounded(px(11.0))
                .bg(p.low)
                .border_1()
                .border_color(p.border)
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(8.0))
                .overflow_hidden()
                .hover(|s| s.bg(p.high).border_color(p.accent.opacity(0.55)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.admin_storage_prefix = target.clone();
                    this.admin_storage_after.clear();
                    this.admin_storage_selected.clear();
                    this.load_admin_storage();
                    cx.notify();
                }))
                .child(icon("folder", px(15.0), p.accent).flex_shrink_0())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .truncate()
                        .child(display_name),
                ),
        );
    }
    let folders = div()
        .w_full()
        .pt(px(8.0))
        .border_t_1()
        .border_color(p.border_soft)
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .text_color(p.soft)
                .child(if en {
                    format!("Folders ({})", data.folders.len())
                } else {
                    format!("Folder ({})", data.folders.len())
                }),
        )
        .child(folder_grid);

    let mut table = div().w_full().flex().flex_col();
    table = table.child(
        div()
            .w_full()
            .px(px(14.0))
            .py(px(10.0))
            .border_b_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .gap(px(10.0))
            .text_size(px(10.5))
            .font_weight(FontWeight::BOLD)
            .text_color(p.soft)
            .child(div().w(px(34.0)).child(""))
            .child(div().flex_1().min_w(px(220.0)).child(if en {
                "FILE / TRACK"
            } else {
                "BERKAS / TRACK"
            }))
            .child(div().w(px(110.0)).child(if en { "SIZE" } else { "UKURAN" }))
            .child(
                div()
                    .w(px(110.0))
                    .child(if en { "INDEX" } else { "INDEKS" }),
            )
            .child(
                div()
                    .w(px(150.0))
                    .child(if en { "MODIFIED" } else { "DIUBAH" }),
            )
            .child(
                div()
                    .w(px(150.0))
                    .text_right()
                    .child(if en { "ACTIONS" } else { "AKSI" }),
            ),
    );
    let storage_query = app.admin_storage_query.trim().to_lowercase();
    let visible_objects: Vec<_> = data
        .objects
        .iter()
        .filter(|obj| {
            storage_query.is_empty()
                || obj.name.to_lowercase().contains(&storage_query)
                || obj
                    .title
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&storage_query)
                || obj
                    .artist
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&storage_query)
                || obj
                    .album
                    .as_deref()
                    .unwrap_or("")
                    .to_lowercase()
                    .contains(&storage_query)
        })
        .collect();
    if visible_objects.is_empty() {
        table = table.child(
            div()
                .w_full()
                .px(px(14.0))
                .py(px(18.0))
                .text_size(px(12.5))
                .text_color(p.soft)
                .child(if en {
                    "No objects in this prefix."
                } else {
                    "Tidak ada objek di prefix ini."
                }),
        );
    }
    for obj in visible_objects {
        let key = obj.key.clone();
        let checked = app.admin_storage_selected.contains(&obj.key);
        let obj_title = obj.title.as_deref().unwrap_or("").trim();
        let obj_artist = obj.artist.as_deref().unwrap_or("").trim();
        let title = if obj_title.is_empty() {
            obj.name.clone()
        } else if obj_artist.is_empty() {
            obj_title.to_string()
        } else {
            format!("{} — {}", obj_title, obj_artist)
        };
        table = table.child(
            div()
                .w_full()
                .px(px(14.0))
                .py(px(9.0))
                .border_b_1()
                .border_color(p.border_soft)
                .flex()
                .items_center()
                .gap(px(10.0))
                .hover(|s| s.bg(p.high.opacity(0.4)))
                .child(
                    div().w(px(34.0)).flex().child(
                        console_toggle(
                            SharedString::from(format!("adm-storage-sel-{}", obj.key)),
                            checked,
                            false,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if this.admin_storage_selected.contains(&key) {
                                this.admin_storage_selected.remove(&key);
                            } else {
                                this.admin_storage_selected.insert(key.clone());
                            }
                            cx.notify();
                        })),
                    ),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.0))
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.ink)
                                .truncate()
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(10.5))
                                .text_color(p.soft)
                                .truncate()
                                .child(obj.key.clone()),
                        ),
                )
                .child(
                    div()
                        .w(px(110.0))
                        .text_size(px(11.5))
                        .text_color(p.ink)
                        .child(obj.size.clone()),
                )
                .child(div().w(px(110.0)).flex().child(badge_pill(
                    if !obj.track_id.trim().is_empty() {
                        if en {
                            "Indexed"
                        } else {
                            "Terindeks"
                        }
                    } else if en {
                        "Not indexed"
                    } else {
                        "Belum terindeks"
                    },
                    if !obj.track_id.trim().is_empty() {
                        "vault"
                    } else {
                        "accent"
                    },
                    p,
                )))
                .child(
                    div()
                        .w(px(150.0))
                        .text_size(px(11.5))
                        .text_color(p.soft)
                        .truncate()
                        .child(obj.modified.clone()),
                )
                .child({
                    let key_index = obj.key.clone();
                    let key_delete = obj.key.clone();
                    let download_url = obj.download_url.clone();
                    div()
                        .w(px(150.0))
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap(px(6.0))
                        .child(
                            secondary_btn(
                                SharedString::from(format!("adm-storage-index-{}", obj.key)),
                                if en { "Index" } else { "Indeks" },
                                false,
                                p,
                                neu,
                            )
                            .h(px(28.0))
                            .px(px(9.0))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.admin_storage_selected.clear();
                                    this.admin_storage_selected.insert(key_index.clone());
                                    this.admin_storage_error.clear();
                                    this.admin_modal_open_seq =
                                        this.admin_modal_open_seq.wrapping_add(1);
                                    this.admin_storage_confirm = "index_selected".to_string();
                                    cx.notify();
                                },
                            )),
                        )
                        .when(!download_url.trim().is_empty(), |el| {
                            el.child(
                                icon_btn(
                                    SharedString::from(format!("adm-storage-download-{}", obj.key)),
                                    "download",
                                    28.0,
                                    false,
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(
                                    move |_, _, _, cx| {
                                        cx.open_url(&download_url);
                                    },
                                )),
                            )
                        })
                        .child(
                            icon_btn(
                                SharedString::from(format!("adm-storage-del-{}", obj.key)),
                                "trash",
                                28.0,
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.admin_storage_selected.clear();
                                    this.admin_storage_selected.insert(key_delete.clone());
                                    this.admin_storage_error.clear();
                                    this.admin_modal_open_seq =
                                        this.admin_modal_open_seq.wrapping_add(1);
                                    this.admin_storage_confirm = "delete".to_string();
                                    cx.notify();
                                },
                            )),
                        )
                }),
        );
    }

    let job_card = match &app.admin_storage_job {
        Some(job) => {
            let mut card = surface_card(p, neu)
                .w_full()
                .p(px(16.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(format!(
                                    "{} · {} · {}%",
                                    job.kind.as_deref().unwrap_or("index"),
                                    job.status,
                                    job.percent.unwrap_or(0)
                                )),
                        )
                        .child(badge_pill(
                            format!(
                                "OK {} · {} {}",
                                job.ok,
                                job.failed,
                                if en { "failed" } else { "gagal" }
                            ),
                            if job.failed > 0 { "accent" } else { "vault" },
                            p,
                        )),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.soft)
                        .child(format!("{}/{} · {}", job.done, job.total, job.created_at)),
                );
            if job.status == "running" {
                card = card.child(
                    div().flex().gap(px(8.0)).child(
                        danger_btn(
                            "adm-storage-job-cancel",
                            if en { "Cancel job" } else { "Batalkan job" },
                            p,
                            neu,
                        )
                        .px(px(12.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                            this.admin_storage_cancel_job();
                            cx.notify();
                        })),
                    ),
                );
            }
            card
        }
        None => surface_card(p, neu)
            .w_full()
            .p(px(16.0))
            .text_size(px(12.5))
            .text_color(p.soft)
            .child(if en {
                "No index/organize job has run yet."
            } else {
                "Belum ada job indeks/organize yang berjalan."
            }),
    };

    let mut root = div().w_full().flex().flex_col().gap(px(14.0)).child(
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .flex_wrap()
            .child(admin_section_head(
                if en { "Storage" } else { "Penyimpanan" },
                if en {
                    "Browse the bucket, index files, and organize the catalog."
                } else {
                    "Jelajahi bucket, indeks berkas, dan rapikan katalog."
                },
                p,
            ))
            .child(badge_pill(
                format!(
                    "{} · {} {} · {} {}",
                    data.bucket,
                    data.count_sudah,
                    if en { "indexed" } else { "terindeks" },
                    data.count_belum,
                    if en { "pending" } else { "belum" }
                ),
                "vault",
                p,
            )),
    );
    if !app.admin_storage_error.trim().is_empty() {
        root = root.child(
            surface_card(p, neu)
                .w_full()
                .p(px(14.0))
                .text_size(px(12.5))
                .text_color(p.error)
                .child(app.admin_storage_error.clone()),
        );
    }
    root = root
        .child(job_card)
        .child(
            surface_card(p, neu)
                .w_full()
                .p(px(16.0))
                .flex()
                .id("adm-storage-upload-dropzone")
                .flex_col()
                .gap(px(12.0))
                .border_1()
                .border_color(p.border)
                .drag_over::<ExternalPaths>({
                    let drop_border = p.accent;
                    let drop_bg = p.accent_soft;
                    move |s, _, _, _| s.border_color(drop_border).bg(drop_bg)
                })
                .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                    if let Some(first) = paths.paths().first() {
                        this.admin_set_dropped_storage_file(first.clone());
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .flex_wrap()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if en { "Upload audio" } else { "Unggah audio" }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(11.0))
                                .text_color(p.soft)
                                .child(icon("upload", px(13.0), p.accent))
                                .child(if en {
                                    "Drag & drop an audio file onto this card"
                                } else {
                                    "Seret & lepas berkas audio ke kartu ini"
                                }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .flex_wrap()
                        .child(div().flex_1().min_w(px(260.0)).child(text_input_box(
                            app,
                            "adm-storage-upload-path",
                            ActiveInput::AdminStorageUploadPath,
                            if en {
                                "Drop an audio file here or enter absolute path..."
                            } else {
                                "Seret berkas audio ke sini atau isi path absolut..."
                            },
                            false,
                            p,
                            neu,
                            cx,
                        )))
                        .child(
                            secondary_btn(
                                "adm-storage-browse-btn",
                                if en { "Browse" } else { "Pilih Berkas" },
                                false,
                                p,
                                neu,
                            )
                            .h(px(34.0))
                            .px(px(12.0))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                let rx = cx.prompt_for_paths(PathPromptOptions {
                                    files: true,
                                    directories: false,
                                    multiple: false,
                                    prompt: Some(
                                        if en {
                                            "Select audio file to upload"
                                        } else {
                                            "Pilih berkas audio untuk diunggah"
                                        }
                                        .into(),
                                    ),
                                });
                                cx.spawn(async move |weak, cx| {
                                    if let Ok(Ok(Some(paths))) = rx.await {
                                        if let Some(path) = paths.into_iter().next() {
                                            let _ = weak.update(cx, |this, cx| {
                                                this.admin_storage_upload_path =
                                                    path.display().to_string();
                                                this.admin_storage_error.clear();
                                                cx.notify();
                                            });
                                        }
                                    }
                                })
                                .detach();
                            })),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    console_toggle(
                                        "adm-storage-auto-organize",
                                        app.admin_storage_auto_organize,
                                        false,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.admin_storage_auto_organize =
                                                !this.admin_storage_auto_organize;
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(div().text_size(px(12.0)).text_color(p.ink).child(if en {
                                    "Auto organize"
                                } else {
                                    "Organize otomatis"
                                })),
                        )
                        .child(
                            primary_btn(
                                "adm-storage-upload-btn",
                                if app.admin_storage_uploading {
                                    if en {
                                        "Uploading…"
                                    } else {
                                        "Mengunggah…"
                                    }
                                } else if en {
                                    "Upload"
                                } else {
                                    "Unggah"
                                },
                                p,
                                neu,
                            )
                            .h(px(34.0))
                            .px(px(14.0))
                            .when(app.admin_storage_uploading, |el| el.opacity(0.6))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_storage_upload();
                                cx.notify();
                            })),
                        ),
                )
                .when(!app.admin_storage_progress.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.soft)
                            .child(app.admin_storage_progress.clone()),
                    )
                }),
        )
        .child(
            surface_card(p, neu)
                .w_full()
                .flex()
                .flex_col()
                .child(
                    div()
                        .w_full()
                        .px(px(16.0))
                        .py(px(12.0))
                        .border_b_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(crumbs)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .flex_wrap()
                                .child(div().w(px(240.0)).child(text_input_box(
                                    app,
                                    "adm-storage-search",
                                    ActiveInput::AdminStorageSearch,
                                    if en {
                                        "Search loaded objects..."
                                    } else {
                                        "Cari objek yang dimuat..."
                                    },
                                    false,
                                    p,
                                    neu,
                                    cx,
                                )))
                                .child(status_row)
                                .child(
                                    secondary_btn(
                                        "adm-storage-refresh",
                                        if en { "Refresh" } else { "Muat ulang" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.load_admin_storage();
                                            this.load_admin_storage_job();
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    secondary_btn(
                                        "adm-storage-index-belum",
                                        if en {
                                            "Index pending"
                                        } else {
                                            "Indeks yang belum"
                                        },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .when(job_running, |el| el.opacity(0.5))
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if !this
                                                .admin_storage_job
                                                .as_ref()
                                                .map(|j| j.status == "running")
                                                .unwrap_or(false)
                                            {
                                                this.admin_storage_error.clear();
                                                this.admin_modal_open_seq =
                                                    this.admin_modal_open_seq.wrapping_add(1);
                                                this.admin_storage_confirm =
                                                    "index_belum".to_string();
                                            }
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(
                                    secondary_btn(
                                        "adm-storage-organize",
                                        if en { "Organize" } else { "Rapikan" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .h(px(30.0))
                                    .px(px(10.0))
                                    .when(job_running, |el| el.opacity(0.5))
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            if !this
                                                .admin_storage_job
                                                .as_ref()
                                                .map(|j| j.status == "running")
                                                .unwrap_or(false)
                                            {
                                                this.admin_storage_organize = None;
                                                this.admin_storage_confirm.clear();
                                                this.admin_modal_open_seq =
                                                    this.admin_modal_open_seq.wrapping_add(1);
                                                this.admin_storage_open_organize_preview();
                                            }
                                            cx.notify();
                                        },
                                    )),
                                ),
                        )
                        .when(!data.folders.is_empty(), |el| el.child(folders)),
                )
                .when(selected_count > 0, |el| {
                    el.child(
                        div()
                            .w_full()
                            .px(px(16.0))
                            .py(px(10.0))
                            .border_b_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .flex_wrap()
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.ink)
                                    .child(if en {
                                        format!("{selected_count} selected")
                                    } else {
                                        format!("{selected_count} dipilih")
                                    }),
                            )
                            .child(
                                secondary_btn(
                                    "adm-storage-index-selected",
                                    if en {
                                        "Index selected"
                                    } else {
                                        "Indeks terpilih"
                                    },
                                    false,
                                    p,
                                    neu,
                                )
                                .h(px(30.0))
                                .px(px(10.0))
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.admin_storage_error.clear();
                                        this.admin_modal_open_seq =
                                            this.admin_modal_open_seq.wrapping_add(1);
                                        this.admin_storage_confirm = "index_selected".to_string();
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                danger_btn(
                                    "adm-storage-delete-selected",
                                    if en {
                                        "Delete selected"
                                    } else {
                                        "Hapus terpilih"
                                    },
                                    p,
                                    neu,
                                )
                                .px(px(12.0))
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.admin_storage_error.clear();
                                        this.admin_modal_open_seq =
                                            this.admin_modal_open_seq.wrapping_add(1);
                                        this.admin_storage_confirm = "delete".to_string();
                                        cx.notify();
                                    },
                                )),
                            )
                            .child(
                                secondary_btn(
                                    "adm-storage-clear-selected",
                                    if en { "Clear" } else { "Bersihkan" },
                                    false,
                                    p,
                                    neu,
                                )
                                .h(px(30.0))
                                .px(px(10.0))
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.admin_storage_selected.clear();
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                })
                .child(table)
                .when(!data.next.trim().is_empty(), |el| {
                    let next = data.next.clone();
                    el.child(
                        div()
                            .w_full()
                            .px(px(16.0))
                            .py(px(12.0))
                            .flex()
                            .justify_end()
                            .child(
                                secondary_btn(
                                    "adm-storage-next",
                                    if en {
                                        "Next page"
                                    } else {
                                        "Halaman berikutnya"
                                    },
                                    false,
                                    p,
                                    neu,
                                )
                                .h(px(30.0))
                                .px(px(10.0))
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.admin_storage_after = next.clone();
                                        this.admin_storage_selected.clear();
                                        this.load_admin_storage();
                                        cx.notify();
                                    },
                                )),
                            ),
                    )
                })
                .when(data.truncated, |el| {
                    el.child(
                        div()
                            .w_full()
                            .px(px(16.0))
                            .py(px(12.0))
                            .text_size(px(11.5))
                            .text_color(p.soft)
                            .child(if en {
                                "Listing is truncated by the server; open a subfolder to narrow it."
                            } else {
                                "Daftar dipotong server; buka subfolder untuk mempersempit."
                            }),
                    )
                }),
        );
    root
}

fn render_admin_settings(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Div {
    let en = app.is_english();
    if app.admin_settings.is_none() {
        return surface_card(p, neu)
            .p(px(24.0))
            .text_size(px(12.5))
            .text_color(p.soft)
            .child(if en {
                "Loading settings…"
            } else {
                "Memuat pengaturan server…"
            });
    }

    let d = &app.admin_settings_draft;
    let num_field = |label: &'static str,
                     id: &'static str,
                     field: ActiveInput,
                     cx: &mut Context<BanksalApp>| {
        div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.soft)
                    .child(label),
            )
            .child(text_input_box(app, id, field, "1", false, p, neu, cx))
    };

    let policy_row = |id: &'static str,
                      label: &'static str,
                      checked: bool,
                      vault_tone: bool,
                      on_toggle: Box<dyn Fn(&mut BanksalApp)>,
                      cx: &mut Context<BanksalApp>| {
        div()
            .w_full()
            .py(px(8.0))
            .border_b_1()
            .border_color(p.border_soft)
            .flex()
            .items_center()
            .justify_between()
            .child(div().text_size(px(12.5)).text_color(p.ink).child(label))
            .child(
                console_toggle(id, checked, vault_tone, p, neu).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.admin_settings_dirty = true;
                        on_toggle(this);
                        cx.notify();
                    },
                )),
            )
    };

    let mut card = surface_card(p, neu)
        .w_full()
        .p(px(20.0))
        .flex()
        .flex_col()
        .gap(px(16.0));

    card = card
        .child(
            div()
                .text_size(px(14.5))
                .font_weight(FontWeight::BOLD)
                .text_color(p.ink)
                .child(if en {
                    "Runtime Limits"
                } else {
                    "Batas Runtime Server"
                }),
        )
        .child(
            div()
                .grid()
                .grid_cols(3)
                .gap(px(12.0))
                .child(num_field(
                    if en {
                        "Max key duration (days, 1–30)"
                    } else {
                        "Durasi maks key (hari, 1–30)"
                    },
                    "adm-set-durasi",
                    ActiveInput::AdminSetDurasi,
                    cx,
                ))
                .child(num_field(
                    if en { "Quota per IP" } else { "Kuota per IP" },
                    "adm-set-kip",
                    ActiveInput::AdminSetKuotaIp,
                    cx,
                ))
                .child(num_field(
                    if en {
                        "Max quota per key"
                    } else {
                        "Kuota maks per key"
                    },
                    "adm-set-kmk",
                    ActiveInput::AdminSetKuotaKey,
                    cx,
                ))
                .child(num_field(
                    if en {
                        "Daily budget (GB)"
                    } else {
                        "Budget harian (GB)"
                    },
                    "adm-set-budget",
                    ActiveInput::AdminSetBudget,
                    cx,
                ))
                .child(num_field(
                    if en {
                        "Concurrent streams"
                    } else {
                        "Stream bersamaan"
                    },
                    "adm-set-con",
                    ActiveInput::AdminSetConcurrent,
                    cx,
                ))
                .child(num_field(
                    if en {
                        "Keys created / hour"
                    } else {
                        "Buat key / jam"
                    },
                    "adm-set-rate",
                    ActiveInput::AdminSetRate,
                    cx,
                )),
        );

    let dynamic_tiers = app
        .admin_settings
        .as_ref()
        .map(|s| !s.tiers.is_empty())
        .unwrap_or(false);

    let mut policies = div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(14.5))
                .font_weight(FontWeight::BOLD)
                .text_color(p.ink)
                .pb(px(6.0))
                .child(if dynamic_tiers {
                    if en {
                        "Access Policy"
                    } else {
                        "Kebijakan Akses"
                    }
                } else if en {
                    "Access & Tier Policies"
                } else {
                    "Kebijakan Akses & Tier"
                }),
        )
        .child(policy_row(
            "adm-pol-reg",
            if en {
                "Allow public registration"
            } else {
                "Izinkan pendaftaran publik"
            },
            d.allow_registration == 1,
            true,
            Box::new(|this| {
                this.admin_settings_draft.allow_registration =
                    if this.admin_settings_draft.allow_registration == 1 {
                        0
                    } else {
                        1
                    };
                this.admin_settings_dirty = true;
                this.admin_settings_save_req_id = this.admin_settings_save_req_id.wrapping_add(1);
                this.admin_settings_confirm_discard = false;
            }),
            cx,
        ));
    if dynamic_tiers {
        policies = policies.child(
            div()
                .pt(px(6.0))
                .text_size(px(11.0))
                .text_color(p.soft)
                .child(if en {
                    "Stream and download permissions are managed per tier in the Custom Tiers section below."
                } else {
                    "Izin stream dan unduh dikelola per tier pada bagian Tier Kustom di bawah."
                }),
        );
    } else {
        policies = policies
            .child(policy_row(
                "adm-pol-sf",
                "Stream — FREE",
                d.stream_free == 1,
                false,
                Box::new(|this| {
                    this.admin_settings_draft.stream_free =
                        if this.admin_settings_draft.stream_free == 1 {
                            0
                        } else {
                            1
                        };
                    this.admin_settings_dirty = true;
                    this.admin_settings_save_req_id =
                        this.admin_settings_save_req_id.wrapping_add(1);
                    this.admin_settings_confirm_discard = false;
                }),
                cx,
            ))
            .child(policy_row(
                "adm-pol-sp",
                "Stream — PRO",
                d.stream_pro == 1,
                false,
                Box::new(|this| {
                    this.admin_settings_draft.stream_pro =
                        if this.admin_settings_draft.stream_pro == 1 {
                            0
                        } else {
                            1
                        };
                    this.admin_settings_dirty = true;
                    this.admin_settings_save_req_id =
                        this.admin_settings_save_req_id.wrapping_add(1);
                    this.admin_settings_confirm_discard = false;
                }),
                cx,
            ))
            .child(policy_row(
                "adm-pol-sv",
                "Stream — PREMIUM",
                d.stream_premium == 1,
                false,
                Box::new(|this| {
                    this.admin_settings_draft.stream_premium =
                        if this.admin_settings_draft.stream_premium == 1 {
                            0
                        } else {
                            1
                        };
                    this.admin_settings_dirty = true;
                    this.admin_settings_save_req_id =
                        this.admin_settings_save_req_id.wrapping_add(1);
                    this.admin_settings_confirm_discard = false;
                }),
                cx,
            ))
            .child(policy_row(
                "adm-pol-df",
                "Download — FREE",
                d.download_free == 1,
                true,
                Box::new(|this| {
                    this.admin_settings_draft.download_free =
                        if this.admin_settings_draft.download_free == 1 {
                            0
                        } else {
                            1
                        };
                    this.admin_settings_dirty = true;
                    this.admin_settings_save_req_id =
                        this.admin_settings_save_req_id.wrapping_add(1);
                    this.admin_settings_confirm_discard = false;
                }),
                cx,
            ))
            .child(policy_row(
                "adm-pol-dp",
                "Download — PRO",
                d.download_pro == 1,
                true,
                Box::new(|this| {
                    this.admin_settings_draft.download_pro =
                        if this.admin_settings_draft.download_pro == 1 {
                            0
                        } else {
                            1
                        };
                    this.admin_settings_dirty = true;
                    this.admin_settings_save_req_id =
                        this.admin_settings_save_req_id.wrapping_add(1);
                    this.admin_settings_confirm_discard = false;
                }),
                cx,
            ))
            .child(policy_row(
                "adm-pol-dv",
                "Download — PREMIUM",
                d.download_premium == 1,
                true,
                Box::new(|this| {
                    this.admin_settings_draft.download_premium =
                        if this.admin_settings_draft.download_premium == 1 {
                            0
                        } else {
                            1
                        };
                    this.admin_settings_dirty = true;
                    this.admin_settings_save_req_id =
                        this.admin_settings_save_req_id.wrapping_add(1);
                    this.admin_settings_confirm_discard = false;
                }),
                cx,
            ));
    }

    let cur_tpl_tab = app.admin_tpl_tab.as_str();
    let cur_tpl_unlimited = match cur_tpl_tab {
        "pro" => app.admin_tier_templates_draft.pro.unlimited,
        "premium" => app.admin_tier_templates_draft.premium.unlimited,
        _ => app.admin_tier_templates_draft.free.unlimited,
    };
    let cur_tpl_byo = match cur_tpl_tab {
        "pro" => app.admin_tier_templates_draft.pro.byo_enabled,
        "premium" => app.admin_tier_templates_draft.premium.byo_enabled,
        _ => app.admin_tier_templates_draft.free.byo_enabled,
    };
    let mut tpl_tabs = div().flex().gap(px(6.0));
    for (tk, label) in [("free", "FREE"), ("pro", "PRO"), ("premium", "PREMIUM")] {
        let active = cur_tpl_tab == tk;
        tpl_tabs = tpl_tabs.child(
            secondary_btn(
                SharedString::from(format!("adm-tpl-tab-{tk}")),
                label,
                active,
                p,
                neu,
            )
            .h(px(30.0))
            .px(px(12.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.admin_select_tpl_tab(tk);
                cx.notify();
            })),
        );
    }
    let tier_templates_section = if let Some(tiers) = app.admin_settings.as_ref().map(|s| &s.tiers).filter(|v| !v.is_empty()) {
        let mut grid = div().grid().grid_cols(3).gap(px(12.0));
        for t in tiers {
            let t_edit = t.clone();
            let t_del = t.clone();
            let is_def = t.is_default;
            let global_lbl = if en { "Global" } else { "Global" };
            grid = grid.child(
                recessed_box(p, neu)
                    .p(px(12.0))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(tier_badge_styled_sm(&t.slug, &t.name, &t.badge_color, p))
                                    .when(is_def, |el| {
                                        el.child(
                                            div()
                                                .text_size(px(10.0))
                                                .text_color(p.soft)
                                                .child("Default"),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(p.soft)
                                    .child(format!(
                                        "{} {}",
                                        t.user_count,
                                        if en { "users" } else { "akun" }
                                    )),
                            ),
                    )
                    .child(
                        div().text_size(px(11.0)).text_color(p.soft).child(format!(
                            "Vault: {} · BYO: {}",
                            if t.vault_unlimited {
                                "∞".to_string()
                            } else {
                                format!("{} GB", t.vault_quota_gb)
                            },
                            if t.byo_enabled {
                                if en { "On" } else { "Aktif" }
                            } else if en {
                                "Off"
                            } else {
                                "Terkunci"
                            }
                        )),
                    )
                    .child(
                        div().text_size(px(10.5)).text_color(p.soft).child(format!(
                            "Stream: {} · DL: {} · Exempt: {}",
                            if t.can_stream { "✓" } else { "✗" },
                            if t.can_download { "✓" } else { "✗" },
                            if t.exempt_stream_quota { "✓" } else { "✗" }
                        )),
                    )
                    .child(
                        div().text_size(px(10.5)).text_color(p.soft).child(format!(
                            "Key: {}d · Trk: {} · MB: {} · Slot: {}",
                            t.key_days,
                            if t.daily_tracks_unlimited {
                                "∞".to_string()
                            } else if t.daily_tracks > 0 {
                                t.daily_tracks.to_string()
                            } else {
                                global_lbl.to_string()
                            },
                            if t.daily_mb_unlimited {
                                "∞".to_string()
                            } else if t.daily_mb > 0 {
                                t.daily_mb.to_string()
                            } else {
                                global_lbl.to_string()
                            },
                            if t.slots_unlimited {
                                "∞".to_string()
                            } else if t.slots > 0 {
                                t.slots.to_string()
                            } else {
                                global_lbl.to_string()
                            }
                        )),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(6.0))
                            .pt(px(4.0))
                            .child(
                                secondary_btn(
                                    SharedString::from(format!("adm-tier-edit-{}", t.slug)),
                                    if en { "Edit" } else { "Edit" },
                                    false,
                                    p,
                                    neu,
                                )
                                .h(px(28.0))
                                .px(px(10.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.admin_open_edit_tier(t_edit.clone());
                                    cx.notify();
                                })),
                            )
                            .when(!is_def, |el| {
                                el.child(
                                    icon_btn(
                                        SharedString::from(format!("adm-tier-del-{}", t.slug)),
                                        "trash",
                                        28.0,
                                        false,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.admin_tier_delete_error.clear();
                                        this.admin_modal_open_seq =
                                            this.admin_modal_open_seq.wrapping_add(1);
                                        this.admin_tier_delete_confirm = Some(t_del.clone());
                                        cx.notify();
                                    })),
                                )
                            }),
                    ),
            );
        }
        div()
            .w_full()
            .pt(px(10.0))
            .border_t_1()
            .border_color(p.border)
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .flex_wrap()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.ink)
                                    .child(if en {
                                        "Custom Tiers (Dynamic)"
                                    } else {
                                        "Manajemen Tier Kustom"
                                    }),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.soft)
                                    .child(if en {
                                        "Create unlimited custom tiers with per-option Unlimited toggles and an Unlimited All shortcut. Owner accounts always bypass limits."
                                    } else {
                                        "Buat tier kustom bebas jumlah dengan toggle Unlimited per opsi dan shortcut Unlimited All. Akun Owner selalu bebas batas."
                                    }),
                            ),
                    )
                    .child(
                        primary_btn(
                            "adm-tier-add",
                            if en { "+ Add Tier" } else { "+ Tambah Tier" },
                            p,
                            neu,
                        )
                        .h(px(32.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.admin_open_create_tier();
                            cx.notify();
                        })),
                    ),
            )
            .child(grid)
    } else {
        div()
        .w_full()
        .pt(px(10.0))
        .border_t_1()
        .border_color(p.border)
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.0))
                .flex_wrap()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(14.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if en {
                                    "Tier Templates (Auto Key & Vault Defaults)"
                                } else {
                                    "Template Tier (Bawaan Key & Vault Otomatis)"
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.soft)
                                .child(if en {
                                    "Applied automatically on member creation, tier changes (Vault quota, BYO R2, active keys), and new keys. Set 0 on tracks/MB/streams for global limits. Owner accounts bypass limits and always have BYO R2 active."
                                } else {
                                    "Otomatis diterapkan saat buat akun member, ubah tier (kuota Vault, BYO R2, key aktif), dan buat key baru. Isi 0 pada track/MB/stream untuk ikut batas global. Akun Owner otomatis bebas batas dan selalu aktif BYO R2."
                                }),
                        ),
                )
                .child(tpl_tabs),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .py(px(6.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.ink)
                        .child(if en {
                            format!("Unlimited quota for {} keys", cur_tpl_tab.to_uppercase())
                        } else {
                            format!("Kuota tanpa batas untuk key {}", cur_tpl_tab.to_uppercase())
                        }),
                )
                .child(
                    console_toggle("adm-tpl-unlimited", cur_tpl_unlimited, true, p, neu)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.admin_toggle_tpl_unlimited();
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .py(px(6.0))
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.ink)
                        .child(if en {
                            format!("Enable BYO Cloudflare R2 for {} tier", cur_tpl_tab.to_uppercase())
                        } else {
                            format!("Aktifkan BYO Cloudflare R2 untuk tier {}", cur_tpl_tab.to_uppercase())
                        }),
                )
                .child(
                    console_toggle("adm-tpl-byo", cur_tpl_byo, true, p, neu)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.admin_toggle_tpl_byo();
                            cx.notify();
                        })),
                ),
        )
        .child(
            div()
                .grid()
                .grid_cols(3)
                .gap(px(12.0))
                .child(num_field(
                    if en {
                        "Key validity (days, 1–30)"
                    } else {
                        "Umur key (hari, 1–30)"
                    },
                    "adm-tpl-days",
                    ActiveInput::AdminTplKeyDays,
                    cx,
                ))
                .child(num_field(
                    if en {
                        "Tracks / day (0 = global)"
                    } else {
                        "Track / hari (0 = global)"
                    },
                    "adm-tpl-tracks",
                    ActiveInput::AdminTplDailyTracks,
                    cx,
                ))
                .child(num_field(
                    if en {
                        "Data MB / day (0 = global)"
                    } else {
                        "Data MB / hari (0 = global)"
                    },
                    "adm-tpl-mb",
                    ActiveInput::AdminTplDailyMb,
                    cx,
                ))
                .child(num_field(
                    if en {
                        "Concurrent streams (0 = global)"
                    } else {
                        "Stream bersamaan (0 = global)"
                    },
                    "adm-tpl-slots",
                    ActiveInput::AdminTplSlots,
                    cx,
                ))
                .child(num_field(
                    if en {
                        "Default Vault quota (GB)"
                    } else {
                        "Bawaan kuota Vault (GB)"
                    },
                    "adm-tpl-vault",
                    ActiveInput::AdminTplVaultGb,
                    cx,
                )),
        )
    };

    card.child(policies).child(tier_templates_section).child(
        div().flex().justify_end().pt(px(4.0)).child(
            primary_btn(
                "admin-settings-save",
                if app.admin_mutating {
                    if en {
                        "Saving…"
                    } else {
                        "Menyimpan…"
                    }
                } else if en {
                    "Save Settings"
                } else {
                    "Simpan Pengaturan"
                },
                p,
                neu,
            )
            .when(app.admin_mutating, |el| el.opacity(0.6))
            .on_click(cx.listener(|this, _, _, cx| {
                this.admin_submit_settings();
                cx.notify();
            })),
        ),
    )
}

fn render_admin_modal_overlay(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Option<impl IntoElement> {
    let en = app.is_english();
    let modal_card = if app.admin_tier_modal_open {
        let d = &app.admin_tier_draft;
        let is_edit = app.admin_tier_editing_slug.is_some();
        let mut colors_row = div().flex().flex_wrap().gap(px(6.0));
        for col in ["neutral", "blue", "gold", "emerald", "violet", "rose"] {
            let active = d.badge_color.eq_ignore_ascii_case(col);
            let col_s = col.to_string();
            colors_row = colors_row.child(
                div()
                    .id(SharedString::from(format!("adm-tier-col-{col}")))
                    .cursor_pointer()
                    .rounded(px(999.0))
                    .border_2()
                    .border_color(if active { p.accent } else { gpui::transparent_black() })
                    .child(tier_badge_styled_sm(col, col, col, p))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.admin_tier_draft.badge_color = col_s.clone();
                        cx.notify();
                    })),
            );
        }
        let limit_toggle_row = |label: &str,
                                input_id: &'static str,
                                input_kind: ActiveInput,
                                id_toggle: &'static str,
                                unl: bool,
                                on_toggle: Box<dyn Fn(&mut BanksalApp)>,
                                cx: &mut Context<BanksalApp>| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.soft)
                        .child(label.to_string()),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .when(unl, |el| el.opacity(0.45))
                                .child(text_input_box(
                                    app,
                                    input_id,
                                    input_kind,
                                    "0",
                                    false,
                                    p,
                                    neu,
                                    cx,
                                )),
                        )
                        .child(
                            console_toggle(id_toggle, unl, true, p, neu)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    on_toggle(this);
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .w(px(58.0))
                                .text_size(px(10.5))
                                .text_color(if unl { p.vault } else { p.soft })
                                .child(if unl { "Unlimited" } else { "Limit" }),
                        ),
                )
        };
        let flag_row = |id: &'static str,
                        label: &str,
                        on: bool,
                        on_toggle: Box<dyn Fn(&mut BanksalApp)>,
                        cx: &mut Context<BanksalApp>| {
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(p.ink)
                        .child(label.to_string()),
                )
                .child(
                    console_toggle(id, on, true, p, neu)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            on_toggle(this);
                            cx.notify();
                        })),
                )
        };
        Some(
            surface_card(p, neu)
                .id("admin-modal-tier")
                .w(px(560.0))
                .max_w_full()
                .max_h(px(680.0))
                .overflow_y_scroll()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(11.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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
                                .gap(px(8.0))
                                .child(tier_badge_styled(
                                    &app.admin_tier_slug,
                                    if app.admin_tier_name.trim().is_empty() {
                                        "Preview"
                                    } else {
                                        &app.admin_tier_name
                                    },
                                    &d.badge_color,
                                    p,
                                ))
                                .child(
                                    div()
                                        .text_size(px(15.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .child(if is_edit {
                                            if en { "Edit Tier" } else { "Edit Tier" }
                                        } else if en {
                                            "New Custom Tier"
                                        } else {
                                            "Tambah Tier Kustom"
                                        }),
                                ),
                        )
                        .child(
                            secondary_btn(
                                "adm-tier-unl-all",
                                "Unlimited All",
                                false,
                                p,
                                neu,
                            )
                            .h(px(30.0))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_tier_unlimited_all();
                                cx.notify();
                            })),
                        ),
                )
                .when(!app.admin_tier_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_tier_error.clone()),
                    )
                })
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div().text_size(px(11.0)).text_color(p.soft).child(if is_edit {
                                        if en {
                                            "Slug (cannot be changed)"
                                        } else {
                                            "Slug (tidak dapat diubah)"
                                        }
                                    } else {
                                        "Slug"
                                    }),
                                )
                                .child(if is_edit {
                                    recessed_box(p, neu)
                                        .w_full()
                                        .h(px(36.0))
                                        .px(px(12.0))
                                        .flex()
                                        .items_center()
                                        .text_size(px(12.5))
                                        .text_color(p.soft)
                                        .child(app.admin_tier_slug.clone())
                                        .into_any_element()
                                } else {
                                    text_input_box(
                                        app,
                                        "adm-tier-slug",
                                        ActiveInput::AdminTierSlug,
                                        "family",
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
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.soft)
                                        .child(if en { "Display Name" } else { "Nama Tampilan" }),
                                )
                                .child(text_input_box(
                                    app,
                                    "adm-tier-name",
                                    ActiveInput::AdminTierName,
                                    "Family VIP",
                                    false,
                                    p,
                                    neu,
                                    cx,
                                )),
                        ),
                )
                .child(colors_row)
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.soft)
                                        .child(if en { "Sort Order" } else { "Urutan" }),
                                )
                                .child(text_input_box(
                                    app,
                                    "adm-tier-order",
                                    ActiveInput::AdminTierOrder,
                                    "40",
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
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.soft)
                                        .child(if en {
                                            "Key Validity (1–30 days)"
                                        } else {
                                            "Umur Key (1–30 hari)"
                                        }),
                                )
                                .child(text_input_box(
                                    app,
                                    "adm-tier-kdays",
                                    ActiveInput::AdminTierKeyDays,
                                    "30",
                                    false,
                                    p,
                                    neu,
                                    cx,
                                )),
                        ),
                )
                .child(limit_toggle_row(
                    if en { "Vault Quota (GB)" } else { "Kuota Vault (GB)" },
                    "adm-tier-vgb",
                    ActiveInput::AdminTierVaultGb,
                    "adm-tier-vgb-unl",
                    d.vault_unlimited,
                    Box::new(|this| {
                        this.admin_tier_draft.vault_unlimited =
                            !this.admin_tier_draft.vault_unlimited
                    }),
                    cx,
                ))
                .child(limit_toggle_row(
                    if en { "Tracks / day (0 = global)" } else { "Track / hari (0 = global)" },
                    "adm-tier-trk",
                    ActiveInput::AdminTierTracks,
                    "adm-tier-trk-unl",
                    d.daily_tracks_unlimited,
                    Box::new(|this| {
                        this.admin_tier_draft.daily_tracks_unlimited =
                            !this.admin_tier_draft.daily_tracks_unlimited
                    }),
                    cx,
                ))
                .child(limit_toggle_row(
                    if en { "Data MB / day (0 = global)" } else { "Data MB / hari (0 = global)" },
                    "adm-tier-mb",
                    ActiveInput::AdminTierMb,
                    "adm-tier-mb-unl",
                    d.daily_mb_unlimited,
                    Box::new(|this| {
                        this.admin_tier_draft.daily_mb_unlimited =
                            !this.admin_tier_draft.daily_mb_unlimited
                    }),
                    cx,
                ))
                .child(limit_toggle_row(
                    if en { "Concurrent streams (0 = global)" } else { "Stream bersamaan (0 = global)" },
                    "adm-tier-slots",
                    ActiveInput::AdminTierSlots,
                    "adm-tier-slots-unl",
                    d.slots_unlimited,
                    Box::new(|this| {
                        this.admin_tier_draft.slots_unlimited =
                            !this.admin_tier_draft.slots_unlimited
                    }),
                    cx,
                ))
                .child(
                    div()
                        .grid()
                        .grid_cols(2)
                        .gap(px(8.0))
                        .pt(px(4.0))
                        .child(flag_row(
                            "adm-tier-f-stream",
                            if en { "Allow stream" } else { "Izinkan stream" },
                            d.can_stream,
                            Box::new(|this| {
                                this.admin_tier_draft.can_stream = !this.admin_tier_draft.can_stream
                            }),
                            cx,
                        ))
                        .child(flag_row(
                            "adm-tier-f-dl",
                            if en { "Allow download" } else { "Izinkan download" },
                            d.can_download,
                            Box::new(|this| {
                                this.admin_tier_draft.can_download =
                                    !this.admin_tier_draft.can_download
                            }),
                            cx,
                        ))
                        .child(flag_row(
                            "adm-tier-f-ex",
                            if en { "Bypass stream quota" } else { "Bypass kuota stream" },
                            d.exempt_stream_quota,
                            Box::new(|this| {
                                this.admin_tier_draft.exempt_stream_quota =
                                    !this.admin_tier_draft.exempt_stream_quota
                            }),
                            cx,
                        ))
                        .child(flag_row(
                            "adm-tier-f-byo",
                            "BYO Cloudflare R2",
                            d.byo_enabled,
                            Box::new(|this| {
                                this.admin_tier_draft.byo_enabled =
                                    !this.admin_tier_draft.byo_enabled
                            }),
                            cx,
                        ))
                        .child(flag_row(
                            "adm-tier-f-kunl",
                            if en { "Key unlimited (owner)" } else { "Key unlimited (owner)" },
                            d.key_unlimited,
                            Box::new(|this| {
                                this.admin_tier_draft.key_unlimited =
                                    !this.admin_tier_draft.key_unlimited
                            }),
                            cx,
                        ))
                        .child(flag_row(
                            "adm-tier-f-def",
                            if en { "Default tier" } else { "Tier default" },
                            d.is_default,
                            Box::new(|this| {
                                this.admin_tier_draft.is_default = !this.admin_tier_draft.is_default
                            }),
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .child(
                            secondary_btn(
                                "adm-tier-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_tier_modal_open = false;
                                cx.notify();
                            })),
                        )
                        .child(
                            primary_btn(
                                "adm-tier-save",
                                if en { "Save Tier" } else { "Simpan Tier" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_submit_tier();
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else if let Some(t) = app.admin_tier_delete_confirm.clone() {
        let slug = t.slug.clone();
        Some(
            surface_card(p, neu)
                .id("admin-modal-tier-delete")
                .w(px(420.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en {
                            "Delete Custom Tier?"
                        } else {
                            "Hapus Tier Kustom?"
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(tier_badge_styled_sm(&t.slug, &t.name, &t.badge_color, p))
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(p.soft)
                                .child(format!("slug: {}", t.slug)),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(if t.user_count > 0 { p.error } else { p.soft })
                        .child(if t.user_count > 0 {
                            if en {
                                format!(
                                    "{} account(s) currently use this tier. Reassign them before deleting.",
                                    t.user_count
                                )
                            } else {
                                format!(
                                    "{} akun masih memakai tier ini. Pindahkan akun tersebut terlebih dahulu sebelum menghapus.",
                                    t.user_count
                                )
                            }
                        } else if en {
                            "This action permanently removes the tier definition."
                                .to_string()
                        } else {
                            "Tindakan ini akan menghapus definisi tier secara permanen."
                                .to_string()
                        }),
                )
                .when(!app.admin_tier_delete_error.is_empty(), |el| {
                    el.child(
                        div()
                            .px(px(12.0))
                            .py(px(8.0))
                            .rounded(px(10.0))
                            .bg(p.error.opacity(0.12))
                            .border_1()
                            .border_color(p.error.opacity(0.4))
                            .text_size(px(12.0))
                            .text_color(p.error)
                            .child(app.admin_tier_delete_error.clone()),
                    )
                })
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(4.0))
                        .child(
                            secondary_btn(
                                "adm-tier-del-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_tier_delete_confirm = None;
                                this.admin_tier_delete_error.clear();
                                cx.notify();
                            })),
                        )
                        .child(
                            danger_btn(
                                "adm-tier-del-confirm",
                                if en { "Delete Tier" } else { "Hapus Tier" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.admin_delete_tier(slug.clone());
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else if app.admin_create_open {
        let role_member = app.admin_create_role != "owner";
        Some(
            surface_card(p, neu)
                .id("admin-modal-create")
                .w(px(440.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en { "Create Account" } else { "Buat Akun" }),
                )
                .when(!app.admin_create_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_create_error.clone()),
                    )
                })
                .child(text_input_box(
                    app,
                    "adm-c-user",
                    ActiveInput::AdminCreateUsername,
                    "Username",
                    false,
                    p,
                    neu,
                    cx,
                ))
                .child(text_input_box(
                    app,
                    "adm-c-disp",
                    ActiveInput::AdminCreateDisplay,
                    if en {
                        "Display name (optional)"
                    } else {
                        "Nama tampilan (opsional)"
                    },
                    false,
                    p,
                    neu,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            secondary_btn("adm-c-role-m", "Member", role_member, p, neu)
                                .flex_1()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.admin_create_role = "member".into();
                                    cx.notify();
                                })),
                        )
                        .child(
                            secondary_btn("adm-c-role-o", "Owner", !role_member, p, neu)
                                .flex_1()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.admin_create_role = "owner".into();
                                    cx.notify();
                                })),
                        ),
                )
                .child(text_input_box(
                    app,
                    "adm-c-pw",
                    ActiveInput::AdminCreatePassword,
                    if en {
                        "Password (min. 8)"
                    } else {
                        "Kata sandi (min. 8)"
                    },
                    true,
                    p,
                    neu,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-c-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_create_open = false;
                                this.admin_create_password.clear();
                                this.revealed_inputs
                                    .remove(&ActiveInput::AdminCreatePassword);
                                this.revealed_until
                                    .remove(&ActiveInput::AdminCreatePassword);
                                cx.notify();
                            })),
                        )
                        .child(
                            primary_btn("adm-c-submit", if en { "Create" } else { "Buat" }, p, neu)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.admin_submit_create_user();
                                    cx.notify();
                                })),
                        ),
                ),
        )
    } else if let Some(ref u) = app.admin_quota_user {
        let is_owner_target = u.role.eq_ignore_ascii_case("owner");
        if is_owner_target {
            Some(
                surface_card(p, neu)
                    .id("admin-modal-quota")
                    .w(px(440.0))
                    .max_w_full()
                    .p(px(22.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(format!(
                                "{} · @{}",
                                if en { "Owner Access" } else { "Hak Akses Owner" },
                                u.username
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.soft)
                            .child(if en {
                                "Owner accounts automatically bypass tier templates and Vault quotas, and always have BYO Cloudflare R2 enabled."
                            } else {
                                "Akun dengan role Owner otomatis bebas dari batas kuota Vault maupun template tier, dan selalu memiliki akses BYO Cloudflare R2 aktif."
                            }),
                    )
                    .child(
                        div().flex().justify_end().child(
                            primary_btn(
                                "adm-q-close",
                                if en { "Close" } else { "Tutup" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_quota_user = None;
                                cx.notify();
                            })),
                        ),
                    ),
            )
        } else {
            let dyn_tiers: Vec<(String, String)> = app
                .admin_settings
                .as_ref()
                .filter(|s| !s.tiers.is_empty())
                .map(|s| {
                    s.tiers
                        .iter()
                        .map(|t| (t.slug.clone(), t.name.clone()))
                        .collect()
                })
                .unwrap_or_else(|| {
                    vec![
                        ("free".into(), "FREE".into()),
                        ("pro".into(), "PRO".into()),
                        ("premium".into(), "PREMIUM".into()),
                    ]
                });
            let mut tier_row = div().flex().flex_wrap().gap(px(8.0));
            for (tk, label) in dyn_tiers {
                let active = app.admin_quota_tier.eq_ignore_ascii_case(&tk);
                let tk_s = tk.clone();
                tier_row = tier_row.child(
                    secondary_btn(
                        SharedString::from(format!("adm-q-tier-{tk}")),
                        &label,
                        active,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.admin_quota_tier = tk_s.clone();
                        cx.notify();
                    })),
                );
            }
            let preview_dyn = app
                .admin_settings
                .as_ref()
                .and_then(|s| s.tiers.iter().find(|t| t.slug.eq_ignore_ascii_case(&app.admin_quota_tier)));
            let preview_card = if let Some(t) = preview_dyn {
                let global_lbl = if en { "Global" } else { "Ikut global" };
                let tracks = if t.daily_tracks_unlimited {
                    "Unlimited".to_string()
                } else if t.daily_tracks > 0 {
                    t.daily_tracks.to_string()
                } else {
                    global_lbl.to_string()
                };
                let mb = if t.daily_mb_unlimited {
                    "Unlimited".to_string()
                } else if t.daily_mb > 0 {
                    format!("{} MB", t.daily_mb)
                } else {
                    global_lbl.to_string()
                };
                let slots = if t.slots_unlimited {
                    "Unlimited".to_string()
                } else if t.slots > 0 {
                    t.slots.to_string()
                } else {
                    global_lbl.to_string()
                };
                let vault = if t.vault_unlimited {
                    "Unlimited".to_string()
                } else {
                    format!("{} GB", t.vault_quota_gb)
                };
                let byo_txt = if t.byo_enabled {
                    if en { "Active" } else { "Aktif" }
                } else if en {
                    "Locked"
                } else {
                    "Terkunci"
                };
                Some(
                    div()
                        .p(px(12.0))
                        .rounded(px(12.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .grid()
                        .grid_cols(2)
                        .gap(px(8.0))
                        .text_size(px(11.5))
                        .text_color(p.soft)
                        .child(format!(
                            "{}: {vault}",
                            if en { "Vault Quota" } else { "Kuota Vault" }
                        ))
                        .child(format!("BYO R2: {byo_txt}"))
                        .child(format!(
                            "Stream: {} · DL: {}",
                            if t.can_stream { "✓" } else { "✗" },
                            if t.can_download { "✓" } else { "✗" }
                        ))
                        .child(format!(
                            "{}: {}",
                            if en { "Quota exempt" } else { "Bypass kuota" },
                            if t.exempt_stream_quota { "✓" } else { "✗" }
                        ))
                        .child(format!(
                            "{}: {} {}",
                            if en { "Key validity" } else { "Umur key baru" },
                            t.key_days,
                            if en { "days" } else { "hari" }
                        ))
                        .child(format!(
                            "{}: {tracks}",
                            if en { "Tracks/day" } else { "Track/hari" }
                        ))
                        .child(format!(
                            "{}: {mb}",
                            if en { "Data/day" } else { "Data/hari" }
                        ))
                        .child(format!(
                            "{}: {slots}",
                            if en { "Streams" } else { "Stream" }
                        )),
                )
            } else {
                app.admin_settings.as_ref().map(|s| {
                    let tpl = match app.admin_quota_tier.to_ascii_lowercase().as_str() {
                        "pro" => &s.tier_templates.pro,
                        "premium" => &s.tier_templates.premium,
                        _ => &s.tier_templates.free,
                    };
                    let global_lbl = if en { "Global" } else { "Ikut global" };
                    let byo_lbl = if tpl.byo_enabled {
                        if en { "Active" } else { "Aktif" }
                    } else if en {
                        "Locked"
                    } else {
                        "Terkunci"
                    };
                    div()
                        .p(px(12.0))
                        .rounded(px(12.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .grid()
                        .grid_cols(2)
                        .gap(px(8.0))
                        .text_size(px(11.5))
                        .text_color(p.soft)
                        .child(format!(
                            "{}: {} GB",
                            if en { "Vault Quota" } else { "Kuota Vault" },
                            tpl.vault_quota_gb
                        ))
                        .child(format!("BYO R2: {byo_lbl}"))
                        .child(format!(
                            "{}: {} {}",
                            if en { "Key validity" } else { "Umur key baru" },
                            tpl.key_days,
                            if en { "days" } else { "hari" }
                        ))
                        .child(format!(
                            "{}: {}",
                            if en { "Tracks/day" } else { "Track/hari" },
                            if tpl.daily_tracks > 0 {
                                tpl.daily_tracks.to_string()
                            } else {
                                global_lbl.to_string()
                            }
                        ))
                        .child(format!(
                            "{}: {}",
                            if en { "Data/day" } else { "Data/hari" },
                            if tpl.daily_mb > 0 {
                                format!("{} MB", tpl.daily_mb)
                            } else {
                                global_lbl.to_string()
                            }
                        ))
                        .child(format!(
                            "{}: {}",
                            if en { "Streams" } else { "Stream" },
                            if tpl.slots > 0 {
                                tpl.slots.to_string()
                            } else {
                                global_lbl.to_string()
                            }
                        ))
                })
            };
            Some(
                surface_card(p, neu)
                    .id("admin-modal-quota")
                    .w(px(440.0))
                    .max_w_full()
                    .p(px(22.0))
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(format!(
                                "{} · @{}",
                                if en {
                                    "Change User Tier"
                                } else {
                                    "Ubah Tier Pengguna"
                                },
                                u.username
                            )),
                    )
                    .when(!app.admin_quota_error.is_empty(), |el| {
                        el.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.error)
                                .child(app.admin_quota_error.clone()),
                        )
                    })
                    .child(tier_row)
                    .child(
                        div().text_size(px(11.5)).text_color(p.soft).child(if en {
                            "All limits, BYO R2 access, and active member keys automatically follow the selected tier template."
                        } else {
                            "Seluruh batas kuota, akses BYO R2, dan key aktif member otomatis mengikuti template tier di Pengaturan."
                        }),
                    )
                    .when_some(preview_card, |el, card| el.child(card))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.0))
                            .child(
                                secondary_btn(
                                    "adm-q-cancel",
                                    if en { "Cancel" } else { "Batal" },
                                    false,
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.admin_quota_user = None;
                                    cx.notify();
                                })),
                            )
                            .child(
                                primary_btn(
                                    "adm-q-save",
                                    if en { "Save Tier" } else { "Simpan Tier" },
                                    p,
                                    neu,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.admin_submit_quota();
                                    cx.notify();
                                })),
                            ),
                    ),
            )
        }
    } else if let Some(ref u) = app.admin_reset_user {
        Some(
            surface_card(p, neu)
                .id("admin-modal-reset")
                .w(px(420.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(format!(
                            "{} · @{}",
                            if en {
                                "Reset Password"
                            } else {
                                "Reset Kata Sandi"
                            },
                            u.username
                        )),
                )
                .when(!app.admin_reset_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_reset_error.clone()),
                    )
                })
                .child(text_input_box(
                    app,
                    "adm-r-pw",
                    ActiveInput::AdminResetPassword,
                    if en {
                        "New password (min. 8)"
                    } else {
                        "Kata sandi baru (min. 8)"
                    },
                    true,
                    p,
                    neu,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-r-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_reset_user = None;
                                this.admin_reset_password.clear();
                                this.revealed_inputs
                                    .remove(&ActiveInput::AdminResetPassword);
                                this.revealed_until.remove(&ActiveInput::AdminResetPassword);
                                cx.notify();
                            })),
                        )
                        .child(
                            danger_btn(
                                "adm-r-submit",
                                if en { "Reset Password" } else { "Ya, Reset" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_submit_reset_password();
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else if let Some(ref u) = app.admin_disable_user {
        Some(
            surface_card(p, neu)
                .id("admin-modal-disable")
                .w(px(420.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en {
                            "Disable Account?"
                        } else {
                            "Nonaktifkan Akun?"
                        }),
                )
                .when(!app.admin_disable_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_disable_error.clone()),
                    )
                })
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.soft)
                        .child(if en {
                            format!(
                                "Active sessions for @{} will end immediately and the account cannot sign in.",
                                u.username
                            )
                        } else {
                            format!(
                                "Sesi aktif @{} akan segera diakhiri dan akun tidak dapat masuk kembali.",
                                u.username
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-d-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_disable_user = None;
                                this.admin_disable_error.clear();
                                cx.notify();
                            })),
                        )
                        .child(
                            danger_btn(
                                "adm-d-submit",
                                if en {
                                    "Disable"
                                } else {
                                    "Ya, Nonaktifkan"
                                },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_submit_disable_user();
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else if let Some(ref u) = app.admin_delete_user {
        Some(
            surface_card(p, neu)
                .id("admin-modal-delete")
                .w(px(440.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en {
                            "Delete Account Permanently?"
                        } else {
                            "Hapus Akun Permanen?"
                        }),
                )
                .when(!app.admin_delete_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_delete_error.clone()),
                    )
                })
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.soft)
                        .child(if en {
                            format!(
                                "This cannot be undone. @{}, personal Vault tracks, playlists, favorites, history, API tokens, and keys will be permanently removed or revoked.",
                                u.username
                            )
                        } else {
                            format!(
                                "Tindakan ini tidak bisa dibatalkan. @{}, lagu Vault pribadi, playlist, favorit, riwayat, token API, dan key miliknya akan dihapus atau dicabut permanen.",
                                u.username
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-del-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_delete_user = None;
                                this.admin_delete_error.clear();
                                cx.notify();
                            })),
                        )
                        .child(
                            danger_btn(
                                "adm-del-submit",
                                if en {
                                    "Delete Permanently"
                                } else {
                                    "Ya, Hapus Permanen"
                                },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_submit_delete_user();
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else if let Some((ref issued_name, ref issued_plain)) = app.admin_key_issued {
        let plain = issued_plain.clone();
        Some(
            surface_card(p, neu)
                .id("admin-modal-key-issued")
                .w(px(480.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en {
                            "API Key Issued"
                        } else {
                            "API Key Diterbitkan"
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(p.soft)
                        .child(if en {
                            format!("Copy the key for {issued_name} now. It is shown only once and is not stored by the app.")
                        } else {
                            format!("Salin key untuk {issued_name} sekarang. Key hanya ditampilkan sekali dan tidak disimpan aplikasi.")
                        }),
                )
                .child(
                    recessed_box(p, neu)
                        .p(px(12.0))
                        .text_size(px(12.0))
                        .text_color(p.ink)
                        .child(issued_plain.clone()),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-key-issued-copy",
                                if en { "Copy key" } else { "Salin key" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(plain.clone()));
                                this.show_toast(if this.is_english() {
                                    "API key copied."
                                } else {
                                    "API key disalin."
                                });
                                cx.notify();
                            })),
                        )
                        .child(
                            primary_btn(
                                "adm-key-issued-close",
                                if en { "Done" } else { "Selesai" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_issued = None;
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else if app.admin_key_create_open {
        Some(
            surface_card(p, neu)
                .id("admin-modal-key-create")
                .w(px(460.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en { "Add API Key" } else { "Tambah API Key" }),
                )
                .when(!app.admin_key_create_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_key_create_error.clone()),
                    )
                })
                .child(text_input_box(
                    app,
                    "adm-kc-name",
                    ActiveInput::AdminKeyCreateName,
                    if en {
                        "Addon name (max 40 characters)"
                    } else {
                        "Nama addon (maksimal 40 karakter)"
                    },
                    false,
                    p,
                    neu,
                    cx,
                ))
                .child({
                    let mut row = div().flex().gap(px(6.0));
                    for (tk, label) in [
                        ("", if en { "Global" } else { "Global" }),
                        ("free", "FREE"),
                        ("pro", "PRO"),
                        ("premium", "PREMIUM"),
                    ] {
                        let active = app.admin_key_create_tier == tk;
                        let tk_s = tk.to_string();
                        row = row.child(
                            secondary_btn(
                                SharedString::from(format!(
                                    "adm-kc-tier-{}",
                                    if tk.is_empty() { "global" } else { tk }
                                )),
                                label,
                                active,
                                p,
                                neu,
                            )
                            .flex_1()
                            .h(px(30.0))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.admin_key_create_tier = tk_s.clone();
                                cx.notify();
                            })),
                        );
                    }
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_size(px(11.0)).text_color(p.soft).child(if en {
                            "Tier template (optional)"
                        } else {
                            "Template tier (opsional)"
                        }))
                        .child(row)
                })
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(div().flex_1().child(text_input_box(
                            app,
                            "adm-kc-tracks",
                            ActiveInput::AdminKeyCreateTracks,
                            if en {
                                "Tracks/day (blank = global)"
                            } else {
                                "Track/hari (kosong = global)"
                            },
                            false,
                            p,
                            neu,
                            cx,
                        )))
                        .child(div().flex_1().child(text_input_box(
                            app,
                            "adm-kc-gb",
                            ActiveInput::AdminKeyCreateGb,
                            if en {
                                "GB/day (blank = global)"
                            } else {
                                "GB/hari (kosong = global)"
                            },
                            false,
                            p,
                            neu,
                            cx,
                        )))
                        .child(div().flex_1().child(text_input_box(
                            app,
                            "adm-kc-slots",
                            ActiveInput::AdminKeyCreateSlots,
                            if en {
                                "Streams (blank = global)"
                            } else {
                                "Stream (kosong = global)"
                            },
                            false,
                            p,
                            neu,
                            cx,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_size(px(12.5)).text_color(p.ink).child(if en {
                            "Unlimited quota"
                        } else {
                            "Kuota tanpa batas"
                        }))
                        .child(
                            console_toggle(
                                "adm-kc-unlimited",
                                app.admin_key_create_unlimited,
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_create_unlimited = !this.admin_key_create_unlimited;
                                cx.notify();
                            })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-kc-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_create_open = false;
                                this.admin_key_create_error.clear();
                                cx.notify();
                            })),
                        )
                        .child(
                            primary_btn(
                                "adm-kc-submit",
                                if en { "Issue key" } else { "Terbitkan key" },
                                p,
                                neu,
                            )
                            .when(app.admin_mutating, |el| el.opacity(0.6))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_submit_create_key();
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else if let Some(ref k) = app.admin_key_edit {
        let status_active = app.admin_key_edit_status != "dicabut";
        Some(
            surface_card(p, neu)
                .id("admin-modal-key-edit")
                .w(px(480.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en {
                            format!("Edit API Key · {}", k.name)
                        } else {
                            format!("Edit API Key · {}", k.name)
                        }),
                )
                .when(!app.admin_key_edit_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_key_edit_error.clone()),
                    )
                })
                .child(text_input_box(
                    app,
                    "adm-ke-name",
                    ActiveInput::AdminKeyEditName,
                    if en {
                        "Addon name / note"
                    } else {
                        "Nama addon / catatan"
                    },
                    false,
                    p,
                    neu,
                    cx,
                ))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-ke-status-active",
                                if en { "Active" } else { "Aktif" },
                                status_active,
                                p,
                                neu,
                            )
                            .flex_1()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_edit_status = "aktif".into();
                                cx.notify();
                            })),
                        )
                        .child(
                            secondary_btn(
                                "adm-ke-status-revoked",
                                if en { "Revoked" } else { "Dicabut" },
                                !status_active,
                                p,
                                neu,
                            )
                            .flex_1()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_edit_status = "dicabut".into();
                                cx.notify();
                            })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(div().flex_1().child(text_input_box(
                            app,
                            "adm-ke-days",
                            ActiveInput::AdminKeyEditDays,
                            if en {
                                "Validity (days)"
                            } else {
                                "Masa berlaku (hari)"
                            },
                            false,
                            p,
                            neu,
                            cx,
                        )))
                        .child(div().flex_1().child(text_input_box(
                            app,
                            "adm-ke-tracks",
                            ActiveInput::AdminKeyEditTracks,
                            if en {
                                "Tracks/day (blank = global)"
                            } else {
                                "Track/hari (kosong = global)"
                            },
                            false,
                            p,
                            neu,
                            cx,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(div().flex_1().child(text_input_box(
                            app,
                            "adm-ke-gb",
                            ActiveInput::AdminKeyEditGb,
                            if en {
                                "GB/day (blank = global)"
                            } else {
                                "GB/hari (kosong = global)"
                            },
                            false,
                            p,
                            neu,
                            cx,
                        )))
                        .child(div().flex_1().child(text_input_box(
                            app,
                            "adm-ke-slots",
                            ActiveInput::AdminKeyEditSlots,
                            if en {
                                "Streams (blank = global)"
                            } else {
                                "Stream (kosong = global)"
                            },
                            false,
                            p,
                            neu,
                            cx,
                        ))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(div().text_size(px(12.5)).text_color(p.ink).child(if en {
                            "Unlimited quota"
                        } else {
                            "Kuota tanpa batas"
                        }))
                        .child(
                            console_toggle(
                                "adm-ke-unlimited",
                                app.admin_key_edit_unlimited,
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_edit_unlimited = !this.admin_key_edit_unlimited;
                                cx.notify();
                            })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-ke-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_edit = None;
                                this.admin_key_edit_error.clear();
                                cx.notify();
                            })),
                        )
                        .child(
                            primary_btn(
                                "adm-ke-submit",
                                if en {
                                    "Save changes"
                                } else {
                                    "Simpan perubahan"
                                },
                                p,
                                neu,
                            )
                            .when(app.admin_mutating, |el| el.opacity(0.6))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_submit_edit_key();
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else if !app.admin_key_confirm_kind.is_empty() {
        let kind = app.admin_key_confirm_kind.as_str();
        let target_name = app
            .admin_key_confirm
            .as_ref()
            .map(|k| k.name.clone())
            .unwrap_or_default();
        let (title, body, action): (String, String, &str) = match kind {
            "restore" => (
                if en {
                    "Restore API Key?"
                } else {
                    "Pulihkan API Key?"
                }
                .into(),
                if en {
                    format!("{target_name} will become usable again if it has not expired.")
                } else {
                    format!("{target_name} dapat digunakan lagi bila belum kedaluwarsa.")
                },
                if en { "Restore" } else { "Ya, Pulihkan" },
            ),
            "delete" => {
                (
                    if en {
                        "Delete API Key Permanently?"
                    } else {
                        "Hapus API Key Permanen?"
                    }
                    .into(),
                    if en {
                        format!("{target_name} will be removed permanently. This cannot be undone.")
                    } else {
                        format!("{target_name} akan dihapus permanen. Tindakan ini tidak bisa dibatalkan.")
                    },
                    if en {
                        "Delete Permanently"
                    } else {
                        "Ya, Hapus Permanen"
                    },
                )
            }
            "revoke_all" => (
                if en {
                    "Revoke All API Keys?"
                } else {
                    "Cabut Semua API Key?"
                }
                .into(),
                if en {
                    "Every addon key will stop working immediately. Keys can be restored individually.".into()
                } else {
                    "Semua key addon berhenti bekerja seketika. Key dapat dipulihkan satu per satu."
                        .into()
                },
                if en { "Revoke All" } else { "Ya, Cabut Semua" },
            ),
            _ => {
                (
                    if en {
                        "Revoke API Key?"
                    } else {
                        "Cabut API Key?"
                    }
                    .into(),
                    if en {
                        format!("{target_name} will stop working immediately, but can be restored later.")
                    } else {
                        format!("{target_name} berhenti bekerja seketika, tetapi dapat dipulihkan nanti.")
                    },
                    if en { "Revoke" } else { "Ya, Cabut" },
                )
            }
        };
        let destructive = kind != "restore";
        Some(
            surface_card(p, neu)
                .id("admin-modal-key-confirm")
                .w(px(440.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(title),
                )
                .when(!app.admin_key_confirm_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_key_confirm_error.clone()),
                    )
                })
                .child(div().text_size(px(12.5)).text_color(p.soft).child(body))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-kconfirm-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_key_confirm = None;
                                this.admin_key_confirm_kind.clear();
                                this.admin_key_confirm_error.clear();
                                cx.notify();
                            })),
                        )
                        .when(destructive, |el| {
                            el.child(
                                danger_btn("adm-kconfirm-submit", action, p, neu)
                                    .when(app.admin_mutating, |el| el.opacity(0.6))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.admin_submit_key_confirm();
                                        cx.notify();
                                    })),
                            )
                        })
                        .when(!destructive, |el| {
                            el.child(
                                primary_btn("adm-kconfirm-submit", action, p, neu)
                                    .when(app.admin_mutating, |el| el.opacity(0.6))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.admin_submit_key_confirm();
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
        )
    } else if !app.admin_storage_confirm.is_empty() {
        let kind = app.admin_storage_confirm.as_str();
        let selected = app.admin_storage_visible_selected().len();
        let (title, body, action): (String, String, &str) = match kind {
            "delete" => (
                if en {
                    "Delete Selected Objects?"
                } else {
                    "Hapus Objek Terpilih?"
                }
                .into(),
                if en {
                    format!("{selected} storage objects and their catalog entries will be deleted. This cannot be undone.")
                } else {
                    format!("{selected} objek penyimpanan dan entri katalognya akan dihapus. Tindakan ini tidak bisa dibatalkan.")
                },
                if en { "Delete" } else { "Ya, Hapus" },
            ),
            "index_selected" => (
                if en {
                    "Index Selected Files?"
                } else {
                    "Indeks Berkas Terpilih?"
                }
                .into(),
                if en {
                    format!("An index job will process {selected} selected files on the server.")
                } else {
                    format!("Job indeks akan memproses {selected} berkas terpilih di server.")
                },
                if en { "Start Index" } else { "Mulai Indeks" },
            ),
            _ => (
                if en {
                    "Index Pending Files?"
                } else {
                    "Indeks Berkas yang Belum Terindeks?"
                }
                .into(),
                if en {
                    "An index job will process files that are not indexed yet in the current prefix.".into()
                } else {
                    "Job indeks akan memproses berkas yang belum terindeks di prefix saat ini."
                        .into()
                },
                if en { "Start Index" } else { "Mulai Indeks" },
            ),
        };
        let destructive = kind == "delete";
        Some(
            surface_card(p, neu)
                .id("admin-modal-storage-confirm")
                .w(px(440.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(title),
                )
                .when(!app.admin_storage_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_storage_error.clone()),
                    )
                })
                .child(div().text_size(px(12.5)).text_color(p.soft).child(body))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-sconfirm-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_storage_confirm.clear();
                                this.admin_storage_error.clear();
                                cx.notify();
                            })),
                        )
                        .when(destructive, |el| {
                            el.child(
                                danger_btn("adm-sconfirm-submit", action, p, neu)
                                    .when(app.admin_mutating, |el| el.opacity(0.6))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.admin_submit_storage_confirm();
                                        cx.notify();
                                    })),
                            )
                        })
                        .when(!destructive, |el| {
                            el.child(
                                primary_btn("adm-sconfirm-submit", action, p, neu)
                                    .when(app.admin_mutating, |el| el.opacity(0.6))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.admin_submit_storage_confirm();
                                        cx.notify();
                                    })),
                            )
                        }),
                ),
        )
    } else if let Some(ref preview) = app.admin_storage_organize {
        let mut pending_rows = div().flex().flex_col().gap(px(6.0));
        for item in preview.pending.iter().take(8) {
            pending_rows = pending_rows.child(
                recessed_box(p, neu)
                    .p(px(10.0))
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .truncate()
                            .child(if item.artist.trim().is_empty() {
                                item.title.clone()
                            } else {
                                format!("{} — {}", item.title, item.artist)
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(10.5))
                            .text_color(p.soft)
                            .truncate()
                            .child(format!("{} -> {}", item.from, item.to)),
                    ),
            );
        }
        Some(
            surface_card(p, neu)
                .id("admin-modal-storage-organize")
                .w(px(560.0))
                .max_w_full()
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en {
                            "Organize Storage"
                        } else {
                            "Rapikan Penyimpanan"
                        }),
                )
                .when(!app.admin_storage_error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.error)
                            .child(app.admin_storage_error.clone()),
                    )
                })
                .child(div().text_size(px(12.5)).text_color(p.soft).child(if en {
                    format!(
                        "{} tracks checked, {} already organized, {} pending.",
                        preview.total_tracks, preview.already_organized, preview.pending_count
                    )
                } else {
                    format!(
                        "{} track diperiksa, {} sudah terorganisasi, {} menunggu.",
                        preview.total_tracks, preview.already_organized, preview.pending_count
                    )
                }))
                .when(!preview.pending.is_empty(), |el| el.child(pending_rows))
                .when(preview.pending_count > 8, |el| {
                    el.child(div().text_size(px(11.0)).text_color(p.soft).child(if en {
                        format!("And {} more files.", preview.pending_count - 8)
                    } else {
                        format!("Dan {} berkas lainnya.", preview.pending_count - 8)
                    }))
                })
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "adm-organize-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_storage_organize = None;
                                this.admin_storage_error.clear();
                                cx.notify();
                            })),
                        )
                        .child(
                            primary_btn(
                                "adm-organize-submit",
                                if preview.pending_count > 0 {
                                    if en {
                                        "Start Organize"
                                    } else {
                                        "Mulai Rapikan"
                                    }
                                } else if en {
                                    "Done"
                                } else {
                                    "Selesai"
                                },
                                p,
                                neu,
                            )
                            .when(app.admin_mutating, |el| el.opacity(0.6))
                            .on_click(cx.listener(|this, _, _, cx| {
                                let pending = this
                                    .admin_storage_organize
                                    .as_ref()
                                    .map(|preview| preview.pending_count)
                                    .unwrap_or(0);
                                if pending > 0 {
                                    this.admin_storage_confirm = "organize".to_string();
                                    this.admin_submit_storage_confirm();
                                } else {
                                    this.admin_storage_organize = None;
                                }
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else {
        None
    }?;

    Some(
        div()
            .id("admin-modal-backdrop")
            .absolute()
            .inset_0()
            .bg(rgba(0x00000099))
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.0))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.admin_create_open = false;
                    this.admin_create_password.clear();
                    this.admin_tier_modal_open = false;
                    this.admin_tier_error.clear();
                    this.admin_tier_delete_confirm = None;
                    this.admin_tier_delete_error.clear();
                    this.admin_quota_user = None;
                    this.admin_reset_user = None;
                    this.admin_reset_password.clear();
                    this.admin_disable_user = None;
                    this.admin_disable_error.clear();
                    this.admin_delete_user = None;
                    this.admin_delete_error.clear();
                    this.admin_key_issued = None;
                    this.admin_key_create_open = false;
                    this.admin_key_create_error.clear();
                    this.admin_key_edit = None;
                    this.admin_key_edit_error.clear();
                    this.admin_key_confirm = None;
                    this.admin_key_confirm_kind.clear();
                    this.admin_key_confirm_error.clear();
                    this.admin_storage_confirm.clear();
                    this.admin_storage_organize = None;
                    this.admin_storage_error.clear();
                    this.revealed_inputs
                        .remove(&ActiveInput::AdminCreatePassword);
                    this.revealed_inputs
                        .remove(&ActiveInput::AdminResetPassword);
                    this.revealed_until
                        .remove(&ActiveInput::AdminCreatePassword);
                    this.revealed_until.remove(&ActiveInput::AdminResetPassword);
                    cx.notify();
                }),
            )
            .child(modal_card),
    )
}
