use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
};

use crate::components::{hairline, primary_btn, secondary_btn, surface_card, text_input_box};
use crate::icons::icon;
use crate::state::{ActiveInput, BanksalApp, Route};
use crate::theme::Palette;

pub fn render_login(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let is_token = app.login_mode == "token";

    let mut card = surface_card(p, neu)
        .w(px(430.0))
        .p(px(28.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        // Header row 1:1 Image 19: BrandLogo + BANKSAL / Private Music Library · Desktop + Close
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(
                            div()
                                .size(px(40.0))
                                .rounded(px(11.0))
                                .bg(p.base)
                                .border_1()
                                .border_color(p.border)
                                .when(neu, |el| el.shadow(p.neu_raised(px(4.0))))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icon("brand_logo", px(24.0), p.accent)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .child("BANKSAL"),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(p.soft)
                                        .child("Private Music Library · Desktop"),
                                ),
                        ),
                )
                .when(app.login_is_add_account && !app.account_id.is_empty(), |el| {
                    el.child(
                        secondary_btn("login-cancel-add", if en { "Close" } else { "Tutup" }, false, p, neu)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.login_is_add_account = false;
                                this.navigate(Route::Home);
                                cx.notify();
                            })),
                    )
                }),
        )
        .child(hairline(p))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .text_size(px(22.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(if en {
                            "Sign in to account"
                        } else {
                            "Masuk ke akun"
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.soft)
                        .child(if en {
                            "Use your BANKSAL server or a native API token."
                        } else {
                            "Gunakan akun BANKSAL atau token API native Anda."
                        }),
                ),
        );

    if app.login_show_custom_server {
        card = card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.soft)
                        .child(if en { "Server URL" } else { "Alamat Server" }),
                )
                .child(text_input_box(
                    app,
                    "login-server-in",
                    ActiveInput::LoginServer,
                    "https://…",
                    false,
                    p,
                    neu,
                    cx,
                )),
        );
    }

    if is_token {
        card = card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.soft)
                        .child("API Token"),
                )
                .child(text_input_box(
                    app,
                    "login-token-in",
                    ActiveInput::LoginToken,
                    "bks_pat_… (Ctrl+V)",
                    true,
                    p,
                    neu,
                    cx,
                )),
        );
    } else {
        card = card
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.soft)
                            .child("Username"),
                    )
                    .child(text_input_box(
                        app,
                        "login-user-in",
                        ActiveInput::LoginUsername,
                        "owner",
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
                    .gap(px(5.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.soft)
                            .child(if en { "Password" } else { "Kata Sandi" }),
                    )
                    .child(text_input_box(
                        app,
                        "login-pass-in",
                        ActiveInput::LoginPassword,
                        "••••••••••",
                        true,
                        p,
                        neu,
                        cx,
                    )),
            );
    }

    if !app.login_error.is_empty() {
        card = card.child(
            div()
                .px(px(12.0))
                .py(px(8.0))
                .rounded(px(10.0))
                .bg(p.error_bg)
                .text_size(px(12.0))
                .text_color(p.on_error)
                .child(app.login_error.clone()),
        );
    }

    card = card
        .child(
            div().pt(px(4.0)).w_full().child(
                primary_btn(
                    "login-submit-btn",
                    if app.login_busy {
                        if en { "Signing in…" } else { "Memproses…" }
                    } else if en {
                        "Sign in"
                    } else {
                        "Masuk"
                    },
                    p,
                    neu,
                )
                .w_full()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.submit_login();
                    cx.notify();
                })),
            ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(div().flex_1().h(px(1.0)).bg(p.border_soft))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(p.placeholder)
                        .child(if en { "or" } else { "atau" }),
                )
                .child(div().flex_1().h(px(1.0)).bg(p.border_soft)),
        )
        .child(
            secondary_btn(
                "login-switch-mode",
                if is_token {
                    if en {
                        "Sign in with username & password"
                    } else {
                        "Masuk dengan username & sandi"
                    }
                } else if en {
                    "Sign in with API token"
                } else {
                    "Masuk dengan token API"
                },
                false,
                p,
                neu,
            )
            .w_full()
            .on_click(cx.listener(|this, _, _, cx| {
                this.login_mode = if this.login_mode == "token" {
                    "credentials".into()
                } else {
                    "token".into()
                };
                cx.notify();
            })),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(p.placeholder)
                .flex()
                .justify_center()
                .child("Native tokens start with bks_pat_ and are stored on this device."),
        )
        .child(
            div()
                .id("login-toggle-server")
                .flex()
                .justify_center()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(p.soft)
                .cursor_pointer()
                .hover(|s| s.text_color(p.accent))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.login_show_custom_server = !this.login_show_custom_server;
                    cx.notify();
                }))
                .child(if app.login_show_custom_server {
                    if en {
                        "Hide custom server URL"
                    } else {
                        "Sembunyikan server kustom"
                    }
                } else if en {
                    "Use custom self-hosted server"
                } else {
                    "Gunakan server self-hosted kustom"
                }),
        );

    div()
        .w_full()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .child(card)
        .into_any_element()
}
