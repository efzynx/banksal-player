use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled,
};

use crate::components::{hairline, primary_btn, secondary_btn, surface_card, text_input_box};
use crate::i18n::tr;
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
    let reset_mode = app.login_reset_mode.as_str();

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
                        .child(if !reset_mode.is_empty() {
                            tr("reset_password_title", en)
                        } else if en {
                            "Sign in to account"
                        } else {
                            "Masuk ke akun"
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.soft)
                        .child(if reset_mode == "request" {
                            if en {
                                "Enter your verified email to receive a 6-digit reset code."
                            } else {
                                "Masukkan email terverifikasi Anda untuk menerima kode reset 6 digit."
                            }
                        } else if reset_mode == "confirm" {
                            if en {
                                "Enter the 6-digit code and choose a new password."
                            } else {
                                "Masukkan kode 6 digit dan buat kata sandi baru."
                            }
                        } else if en {
                            "Use your BANKSAL server or a native API token."
                        } else {
                            "Gunakan akun BANKSAL atau token API native Anda."
                        }),
                ),
        );

    if reset_mode == "request" || reset_mode == "confirm" {
        if !app.reset_info.is_empty() {
            card = card.child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .bg(p.vault.opacity(0.16))
                    .text_size(px(12.0))
                    .text_color(p.vault)
                    .child(app.reset_info.clone()),
            );
        }
        if !app.reset_error.is_empty() {
            card = card.child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(10.0))
                    .bg(p.error_bg)
                    .text_size(px(12.0))
                    .text_color(p.on_error)
                    .child(app.reset_error.clone()),
            );
        }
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
                        "reset-server-in",
                        ActiveInput::LoginServer,
                        "https://…",
                        false,
                        p,
                        neu,
                        cx,
                    )),
            );
        }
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
                        .child(tr("email_label", en)),
                )
                .child(text_input_box(
                    app,
                    "reset-email-in",
                    ActiveInput::ResetEmail,
                    tr("email_placeholder", en),
                    false,
                    p,
                    neu,
                    cx,
                )),
        );
        if reset_mode == "confirm" {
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
                                .child(tr("otp_placeholder", en)),
                        )
                        .child(text_input_box(
                            app,
                            "reset-code-in",
                            ActiveInput::ResetCode,
                            "123456",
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
                                .child(tr("new_password", en)),
                        )
                        .child(text_input_box(
                            app,
                            "reset-newpw-in",
                            ActiveInput::ResetNewPassword,
                            "••••••••••",
                            true,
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
                                .child(tr("confirm_password", en)),
                        )
                        .child(text_input_box(
                            app,
                            "reset-cfmpw-in",
                            ActiveInput::ResetConfirmPassword,
                            "••••••••••",
                            true,
                            p,
                            neu,
                            cx,
                        )),
                );
        }
        let is_confirm = reset_mode == "confirm";
        card = card
            .child(
                div().pt(px(4.0)).w_full().child(
                    primary_btn(
                        "reset-submit-btn",
                        if app.reset_busy {
                            if en { "Processing…" } else { "Memproses…" }
                        } else if is_confirm {
                            tr("reset_password_btn", en)
                        } else {
                            tr("send_reset_code", en)
                        },
                        p,
                        neu,
                    )
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if is_confirm {
                            this.submit_password_reset_confirm();
                        } else {
                            this.submit_password_reset_request();
                        }
                        cx.notify();
                    })),
                ),
            )
            .when(is_confirm, |el| {
                el.child(
                    secondary_btn("reset-resend-btn", tr("resend_code", en), false, p, neu)
                        .w_full()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.restart_password_reset();
                            cx.notify();
                        })),
                )
            })
            .child(
                secondary_btn("reset-back-btn", tr("back_to_login", en), false, p, neu)
                    .w_full()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.cancel_password_reset();
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("reset-toggle-server")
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
        return div()
            .w_full()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .child(card)
            .into_any_element();
    }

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
                .flex()
                .items_center()
                .justify_center()
                .gap(px(16.0))
                .when(!is_token, |el| {
                    el.child(
                        div()
                            .id("login-forgot-pw")
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.accent)
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.8))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.login_reset_mode = "request".into();
                                this.reset_error.clear();
                                this.reset_info.clear();
                                cx.notify();
                            }))
                            .child(tr("forgot_password", en)),
                    )
                })
                .child(
                    div()
                        .id("login-toggle-server")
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
                ),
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
