use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgba, Context, Div, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{
    badge_pill, console_toggle, danger_btn, icon_btn, primary_btn, recessed_box, secondary_btn,
    surface_card, text_input_box,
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
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.soft)
                            .child(if en {
                                "Only server owners can open the admin console."
                            } else {
                                "Hanya owner server yang dapat membuka konsol admin."
                            }),
                    ),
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
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.soft)
                                .child(if en {
                                    "Protected by a separate admin-scoped session token."
                                } else {
                                    "Dilindungi token sesi admin terpisah (khusus di memori)."
                                }),
                        ),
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

    let tabs = [
        ("overview", if en { "Overview" } else { "Ringkasan" }),
        ("users", if en { "Users" } else { "Pengguna" }),
        ("settings", if en { "Settings" } else { "Setelan" }),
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
                    "users" => this.load_admin_users(),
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
        "users" => render_admin_users(app, p, neu, cx),
        "settings" => render_admin_settings(app, p, neu, cx),
        _ => render_admin_overview(app, p, neu),
    };

    let mut page = div()
        .relative()
        .flex_1()
        .h_full()
        .overflow_hidden()
        .child(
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
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.ink)
                                    .child(if en {
                                        "You have unsaved settings changes. Discard them and refresh?"
                                    } else {
                                        "Ada perubahan setelan yang belum disimpan. Buang dan muat ulang?"
                                    }),
                            )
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
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.admin_settings_confirm_discard = false;
                                            cx.notify();
                                        })),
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
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.admin_settings_dirty = false;
                                            this.admin_settings_confirm_discard = false;
                                            this.load_admin_all();
                                            cx.notify();
                                        })),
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
        .child(div().text_size(px(10.5)).text_color(p.placeholder).child(sub))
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
                        .bg(if pt.today { p.accent } else { p.vault.opacity(0.65) }),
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
                    if en { "Budget Today" } else { "Budget Hari Ini" },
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
                                .child(if en { "Top Active IPs" } else { "IP Paling Aktif" }),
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
            .child(div().flex_1().min_w(px(140.0)).child(if en { "ACCOUNT" } else { "AKUN" }))
            .child(div().w(px(74.0)).child("ROLE"))
            .child(div().w(px(190.0)).child(if en { "TIER & VAULT" } else { "TIER & VAULT" }))
            .child(div().w(px(80.0)).child("BYO R2"))
            .child(div().w(px(84.0)).child("STATUS"))
            .child(div().w(px(64.0)).child("KEY"))
            .child(div().w(px(192.0)).text_right().child(if en { "ACTIONS" } else { "AKSI" })),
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
                    this.revealed_inputs.remove(&ActiveInput::AdminResetPassword);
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
                                    format!("@{} ({})", u.username, if en { "you" } else { "kamu" })
                                } else {
                                    format!("@{}", u.username)
                                }),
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
                        .w(px(190.0))
                        .text_size(px(11.5))
                        .text_color(p.ink)
                        .truncate()
                        .child(format!(
                            "{} · {} / {:.1} GB",
                            u.tier.to_uppercase(),
                            format_bytes(u.storage_used_bytes.max(0)),
                            quota_gb_val
                        )),
                )
                .child(div().w(px(80.0)).flex().child(badge_pill(
                    if u.byo_active {
                        if en { "Active" } else { "Aktif" }
                    } else if en {
                        "Locked"
                    } else {
                        "Terkunci"
                    },
                    if u.byo_active { "vault" } else { "neutral" },
                    p,
                )))
                .child(div().w(px(84.0)).flex().child(badge_pill(
                    if u.disabled {
                        if en { "Disabled" } else { "Nonaktif" }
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
                                this.admin_modal_open_seq = this.admin_modal_open_seq.wrapping_add(1);
                                this.revealed_inputs.remove(&ActiveInput::AdminCreatePassword);
                                this.revealed_until.remove(&ActiveInput::AdminCreatePassword);
                                this.admin_create_open = true;
                                cx.notify();
                            })),
                        ),
                )
                .child(table),
        )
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
                "Memuat setelan server…"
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
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(p.ink)
                    .child(label),
            )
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
                    if en { "Max quota per key" } else { "Kuota maks per key" },
                    "adm-set-kmk",
                    ActiveInput::AdminSetKuotaKey,
                    cx,
                ))
                .child(num_field(
                    if en { "Daily budget (GB)" } else { "Budget harian (GB)" },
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

    let policies = div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(14.5))
                .font_weight(FontWeight::BOLD)
                .text_color(p.ink)
                .pb(px(6.0))
                .child(if en {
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
        ))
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
                this.admin_settings_save_req_id = this.admin_settings_save_req_id.wrapping_add(1);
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
                this.admin_settings_save_req_id = this.admin_settings_save_req_id.wrapping_add(1);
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
                this.admin_settings_save_req_id = this.admin_settings_save_req_id.wrapping_add(1);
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
                this.admin_settings_save_req_id = this.admin_settings_save_req_id.wrapping_add(1);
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
                this.admin_settings_save_req_id = this.admin_settings_save_req_id.wrapping_add(1);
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
                this.admin_settings_save_req_id = this.admin_settings_save_req_id.wrapping_add(1);
                this.admin_settings_confirm_discard = false;
            }),
            cx,
        ));

    card.child(policies).child(
        div().flex().justify_end().pt(px(4.0)).child(
            primary_btn(
                "admin-settings-save",
                if app.admin_mutating {
                    if en { "Saving…" } else { "Menyimpan…" }
                } else if en {
                    "Save Settings"
                } else {
                    "Simpan Setelan"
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
    let modal_card = if app.admin_create_open {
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
                                this.revealed_inputs.remove(&ActiveInput::AdminCreatePassword);
                                this.revealed_until.remove(&ActiveInput::AdminCreatePassword);
                                cx.notify();
                            })),
                        )
                        .child(
                            primary_btn(
                                "adm-c-submit",
                                if en { "Create" } else { "Buat" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.admin_submit_create_user();
                                cx.notify();
                            })),
                        ),
                ),
        )
    } else if let Some(ref u) = app.admin_quota_user {
        let mut tier_row = div().flex().gap(px(8.0));
        for (tk, label) in [("free", "FREE"), ("pro", "PRO"), ("premium", "PREMIUM")] {
            let active = app.admin_quota_tier.eq_ignore_ascii_case(tk);
            let tk_s = tk.to_string();
            tier_row = tier_row.child(
                secondary_btn(
                    SharedString::from(format!("adm-q-tier-{tk}")),
                    label,
                    active,
                    p,
                    neu,
                )
                .flex_1()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.admin_quota_tier = tk_s.clone();
                    cx.notify();
                })),
            );
        }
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
                                "Tier, Quota & BYO R2"
                            } else {
                                "Tier, Kuota & BYO R2"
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
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.soft)
                                .child(if en {
                                    "Vault Quota (GB)"
                                } else {
                                    "Kuota Vault (GB)"
                                }),
                        )
                        .child(text_input_box(
                            app,
                            "adm-q-gb",
                            ActiveInput::AdminQuotaGb,
                            "1.0",
                            false,
                            p,
                            neu,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(p.ink)
                                .child(if en {
                                    "Enable BYO Cloudflare R2"
                                } else {
                                    "Aktifkan akses BYO Cloudflare R2"
                                }),
                        )
                        .child(
                            console_toggle("adm-q-byo", app.admin_quota_byo, true, p, neu)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.admin_quota_byo = !this.admin_quota_byo;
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
                                if en { "Save" } else { "Simpan" },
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
                            if en { "Reset Password" } else { "Reset Kata Sandi" },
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
                                this.revealed_inputs.remove(&ActiveInput::AdminResetPassword);
                                this.revealed_until.remove(&ActiveInput::AdminResetPassword);
                                cx.notify();
                            })),
                        )
                        .child(
                            danger_btn(
                                "adm-r-submit",
                                if en {
                                    "Reset Password"
                                } else {
                                    "Ya, Reset"
                                },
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
                    this.admin_quota_user = None;
                    this.admin_reset_user = None;
                    this.admin_reset_password.clear();
                    this.admin_disable_user = None;
                    this.admin_disable_error.clear();
                    this.admin_delete_user = None;
                    this.admin_delete_error.clear();
                    this.revealed_inputs.remove(&ActiveInput::AdminCreatePassword);
                    this.revealed_inputs.remove(&ActiveInput::AdminResetPassword);
                    this.revealed_until.remove(&ActiveInput::AdminCreatePassword);
                    this.revealed_until.remove(&ActiveInput::AdminResetPassword);
                    cx.notify();
                }),
            )
            .child(modal_card),
    )
}
