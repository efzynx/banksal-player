use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{
    div, px, AnyElement, ClipboardItem, Context, FontWeight, InteractiveElement, IntoElement,
    ParentElement, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{neu_pill, primary_btn, recessed_box, surface_card, text_input_box};
use crate::state::{ActiveInput, BanksalApp, BillingCheckoutTarget, Route};
use crate::theme::Palette;

fn fmt_idr(v: i64) -> String {
    let s = v.max(0).to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let rev: String = out.chars().rev().collect();
    format!("Rp{rev}")
}

fn is_safe_payment_url(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    lower.starts_with("https://")
        || lower.starts_with("gopay://")
        || lower.starts_with("dana://")
        || lower.starts_with("linkaja://")
        || lower.starts_with("shopeepay://")
        || lower.starts_with("ovo://")
        || lower.starts_with("jeniuspay://")
}

pub fn render_billing(
    app: &mut BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> AnyElement {
    let en = app.is_english();
    let mut body = div()
        .id("billing-scroll")
        .flex_1()
        .h_full()
        .overflow_y_scroll()
        .px(px(32.0))
        .pt(px(24.0))
        .pb(px(110.0))
        .flex()
        .flex_col()
        .gap(px(18.0));

    // Header
    body = body.child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .text_size(px(24.0))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(p.ink)
                            .child(if en {
                                "Plans & Donation"
                            } else {
                                "Paket & Donasi"
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.soft)
                            .child(if en {
                                "Periodic subscriptions via Mayar V2 or one-time voluntary donation."
                            } else {
                                "Langganan berperiode via Mayar V2 atau donasi sukarela sekali bayar."
                            }),
                    ),
            )
            .child(
                neu_pill(
                    "billing-back-profile",
                    if en {
                        "Back to Profile"
                    } else {
                        "Kembali ke Profil"
                    },
                    false,
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.route = Route::Profile;
                    cx.notify();
                })),
            ),
    );

    if !app.billing_error.is_empty() {
        body = body.child(
            recessed_box(p, neu)
                .rounded(px(12.0))
                .p(px(12.0))
                .text_size(px(12.5))
                .text_color(p.error)
                .child(app.billing_error.clone()),
        );
    }

    if let Some(ord) = app.billing_order.clone() {
        if ord.status == "paid" {
            let tx_id = if ord.mayar_transaction_id.is_empty() {
                ord.id.clone()
            } else {
                ord.mayar_transaction_id.clone()
            };
            body = body.child(
                surface_card(p, neu)
                    .rounded(px(18.0))
                    .p(px(24.0))
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .text_size(px(19.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child(if en {
                                "Payment Successful"
                            } else {
                                "Pembayaran Berhasil"
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(p.ink)
                            .child(format!("{} · ID: {tx_id}", fmt_idr(ord.amount_idr))),
                    )
                    .child(
                        div().text_size(px(12.5)).text_color(p.soft).child(if en {
                            "Your tier, Vault quota, and features have been refreshed."
                        } else {
                            "Tier akun, kuota Vault, dan fitur Anda sudah diperbarui otomatis."
                        }),
                    )
                    .child(
                        primary_btn("billing-done", if en { "Done" } else { "Selesai" }, p, neu)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.billing_order = None;
                                this.billing_target = None;
                                this.route = Route::Profile;
                                cx.notify();
                            })),
                    ),
            );
            return body.into_any_element();
        }

        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        let exp_ms = if ord.instrument_expires_at > 0 {
            ord.instrument_expires_at
        } else {
            ord.invoice_expires_at
        };
        let rem_sec = (exp_ms - now_ms).max(0) / 1000;
        let countdown = if exp_ms > 0 && ord.status == "pending" {
            format!(
                "{:02}:{:02}:{:02}",
                rem_sec / 3600,
                (rem_sec % 3600) / 60,
                rem_sec % 60
            )
        } else {
            String::new()
        };

        let mut card = surface_card(p, neu)
            .rounded(px(18.0))
            .p(px(22.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(17.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.ink)
                    .child(format!(
                        "{} · {} ({})",
                        fmt_idr(ord.amount_idr),
                        ord.channel_code.to_uppercase(),
                        ord.status
                    )),
            );
        if !countdown.is_empty() {
            card = card.child(
                div()
                    .text_size(px(13.0))
                    .text_color(p.accent)
                    .child(format!(
                        "{} {countdown}",
                        if en { "Expires in" } else { "Batas waktu" }
                    )),
            );
        }

        if let Some(inst) = ord.instrument.clone() {
            if inst.kind == "va" && !inst.va_number.is_empty() {
                let va = inst.va_number.clone();
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(18.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(format!("VA {}: {}", inst.bank_code, inst.va_number)),
                        )
                        .child(
                            neu_pill("copy-va", if en { "Copy" } else { "Salin" }, false, p, neu)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(va.clone()));
                                    this.show_toast("VA copied");
                                    cx.notify();
                                })),
                        ),
                );
            } else if inst.kind == "retail" && !inst.payment_code.is_empty() {
                let code = inst.payment_code.clone();
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(18.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(inst.payment_code),
                        )
                        .child(
                            neu_pill(
                                "copy-retail",
                                if en { "Copy" } else { "Salin" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(code.clone()));
                                this.show_toast("Code copied");
                                cx.notify();
                            })),
                        ),
                );
            } else if inst.kind == "qris" && !inst.qr_string.is_empty() {
                let qr = inst.qr_string.clone();
                card = card.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(p.soft)
                                .child(format!("QRIS: {}…", inst.qr_string.chars().take(48).collect::<String>())),
                        )
                        .child(
                            neu_pill(
                                "copy-qris",
                                if en { "Copy QRIS" } else { "Salin QRIS" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(qr.clone()));
                                this.show_toast("QRIS payload copied");
                                cx.notify();
                            })),
                        ),
                );
            } else if inst.kind == "ewallet" && is_safe_payment_url(&inst.action_url) {
                let url = inst.action_url.clone();
                card = card.child(
                    primary_btn(
                        "open-ewallet",
                        if en {
                            "Open E-Wallet App"
                        } else {
                            "Buka Aplikasi E-Wallet"
                        },
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.open_url(&url);
                    })),
                );
            }
        } else {
            card = card.child(
                div().text_size(px(12.5)).text_color(p.soft).child(if en {
                    "Direct instrument unavailable for this channel. Open the Mayar payment link below."
                } else {
                    "Instrumen langsung tidak tersedia. Buka tautan pembayaran Mayar di bawah."
                }),
            );
        }

        if is_safe_payment_url(&ord.payment_link) {
            let link = ord.payment_link.clone();
            card = card.child(
                neu_pill(
                    "open-mayar-link",
                    if en {
                        "Open Mayar Payment Page"
                    } else {
                        "Buka Halaman Pembayaran Mayar"
                    },
                    false,
                    p,
                    neu,
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.open_url(&link);
                })),
            );
        }

        card = card.child(
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    primary_btn(
                        "billing-check-now",
                        if en { "Check Status" } else { "Cek Status" },
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.poll_billing_order();
                        cx.notify();
                    })),
                )
                .child(
                    neu_pill(
                        "billing-new-order",
                        if en { "Change Method" } else { "Ganti Metode" },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.billing_poll_seq
                            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        this.billing_order = None;
                        cx.notify();
                    })),
                ),
        );

        body = body.child(card);
        return body.into_any_element();
    }

    if let Some(target) = app.billing_target.clone() {
        let mut channels_row = div().flex().flex_wrap().gap(px(8.0));
        if app.billing_channels.is_empty() {
            let err_txt = if !app.billing_channels_error.is_empty() {
                app.billing_channels_error.clone()
            } else if en {
                "No active payment channels available.".to_string()
            } else {
                "Belum ada metode pembayaran aktif.".to_string()
            };
            channels_row = channels_row
                .items_center()
                .child(div().text_size(px(12.5)).text_color(p.error).child(err_txt))
                .child(
                    neu_pill(
                        "billing-retry-channels",
                        if en { "Retry" } else { "Coba Lagi" },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.load_billing_data();
                        cx.notify();
                    })),
                );
        } else {
            for ch in &app.billing_channels {
                let code = ch.code.clone();
                let active = app.billing_selected_channel == ch.code;
                let label = if ch.name.is_empty() {
                    ch.code.clone()
                } else {
                    ch.name.clone()
                };
                channels_row = channels_row.child(
                    neu_pill(
                        SharedString::from(format!("bch-{code}")),
                        label,
                        active,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.billing_selected_channel = code.clone();
                        cx.notify();
                    })),
                );
            }
        }

        let mut form = surface_card(p, neu)
            .rounded(px(18.0))
            .p(px(22.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(17.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.ink)
                    .child(format!("{} · {}", target.title, fmt_idr(target.amount_idr))),
            )
            .child(channels_row)
            .child(text_input_box(
                app,
                "billing-mobile",
                ActiveInput::BillingMobile,
                if en {
                    "Phone / WhatsApp (required)"
                } else {
                    "Nomor HP / WhatsApp (wajib)"
                },
                false,
                p,
                neu,
                cx,
            ))
            .child(text_input_box(
                app,
                "billing-email",
                ActiveInput::BillingEmail,
                "Email",
                false,
                p,
                neu,
                cx,
            ));
        if app.billing_selected_channel == "ewallet/jenius" {
            form = form.child(text_input_box(
                app,
                "billing-cashtag",
                ActiveInput::BillingCashtag,
                "Cashtag Jenius",
                false,
                p,
                neu,
                cx,
            ));
        }
        let has_valid_channel = !app.billing_channels.is_empty()
            && app
                .billing_channels
                .iter()
                .any(|c| c.code == app.billing_selected_channel);
        form = form.child(
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    neu_pill(
                        "billing-cancel-target",
                        if en { "Back" } else { "Kembali" },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.billing_target = None;
                        cx.notify();
                    })),
                )
                .child(
                    primary_btn(
                        "billing-submit",
                        if app.billing_submitting {
                            "..."
                        } else if en {
                            "Pay Now"
                        } else {
                            "Lanjut Bayar"
                        },
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !has_valid_channel || this.billing_submitting {
                            return;
                        }
                        this.submit_billing_checkout();
                        cx.notify();
                    })),
                ),
        );
        body = body.child(form);
        return body.into_any_element();
    }

    // Period toggle
    body = body.child(
        div()
            .flex()
            .gap(px(8.0))
            .child(
                neu_pill(
                    "billing-monthly",
                    if en { "Monthly" } else { "Bulanan" },
                    !app.billing_yearly,
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.billing_yearly = false;
                    cx.notify();
                })),
            )
            .child(
                neu_pill(
                    "billing-yearly",
                    if en { "Yearly" } else { "Tahunan" },
                    app.billing_yearly,
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.billing_yearly = true;
                    cx.notify();
                })),
            ),
    );

    if !app.billing_loading && !app.billing_plans.billing_enabled {
        body = body.child(
            recessed_box(p, neu)
                .rounded(px(12.0))
                .p(px(14.0))
                .text_size(px(12.5))
                .text_color(p.soft)
                .child(if en {
                    "Payments are not enabled on this server yet."
                } else {
                    "Pembayaran Mayar V2 belum diaktifkan pada server ini."
                }),
        );
    }

    // Plan cards
    let mut grid = div().flex().flex_wrap().gap(px(14.0));
    let yearly = app.billing_yearly;
    let enabled = app.billing_plans.billing_enabled;
    for plan in &app.billing_plans.plans {
        let price = if yearly {
            plan.price_yearly_idr
        } else {
            plan.price_monthly_idr
        };
        let slug = plan.slug.clone();
        let name = plan.name.clone();
        let vault_txt = if plan.vault_unlimited {
            "Unlimited".into()
        } else {
            format!("{} GB", plan.vault_quota_gb)
        };
        grid = grid.child(
            surface_card(p, neu)
                .rounded(px(18.0))
                .w(px(260.0))
                .p(px(18.0))
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(plan.name.clone()),
                )
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .text_color(p.accent)
                        .child(if price > 0 { fmt_idr(price) } else { "-".into() }),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.soft)
                        .child(format!(
                            "Vault {vault_txt} · BYO R2: {} · Offline: {}",
                            if plan.byo_enabled { "ON" } else { "OFF" },
                            if plan.can_download { "ON" } else { "OFF" }
                        )),
                )
                .child(
                    primary_btn(
                        SharedString::from(format!("pick-plan-{}", plan.slug)),
                        if en { "Choose Plan" } else { "Pilih Paket" },
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !enabled || price <= 0 {
                            return;
                        }
                        this.billing_target = Some(BillingCheckoutTarget {
                            kind: "subscription".into(),
                            title: format!(
                                "{name} ({})",
                                if yearly {
                                    if en { "Yearly" } else { "Tahunan" }
                                } else if en {
                                    "Monthly"
                                } else {
                                    "Bulanan"
                                }
                            ),
                            tier_slug: Some(slug.clone()),
                            billing_period: Some(
                                if yearly { "yearly" } else { "monthly" }.into(),
                            ),
                            amount_idr: price,
                        });
                        cx.notify();
                    })),
                ),
        );
    }

    // Donation card
    grid = grid.child(
        surface_card(p, neu)
            .rounded(px(18.0))
            .w(px(280.0))
            .p(px(18.0))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.ink)
                    .child(if en {
                        "Voluntary Donation"
                    } else {
                        "Donatur Sukarela"
                    }),
            )
            .child(text_input_box(
                app,
                "billing-donation-amt",
                ActiveInput::BillingDonationAmount,
                "50000",
                false,
                p,
                neu,
                cx,
            ))
            .child(
                primary_btn(
                    "billing-donate-btn",
                    if en { "Send Donation" } else { "Kirim Donasi" },
                    p,
                    neu,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !enabled {
                        return;
                    }
                    let amt = this
                        .billing_donation_input
                        .trim()
                        .parse::<i64>()
                        .unwrap_or(0);
                    let min_a = if this.billing_plans.donation_min_idr > 0 {
                        this.billing_plans.donation_min_idr
                    } else {
                        10_000
                    };
                    let max_a = if this.billing_plans.donation_max_idr > 0 {
                        this.billing_plans.donation_max_idr
                    } else {
                        10_000_000
                    };
                    if amt < min_a || amt > max_a {
                        this.billing_error = format!("{} - {}", fmt_idr(min_a), fmt_idr(max_a));
                        cx.notify();
                        return;
                    }
                    this.billing_error.clear();
                    this.billing_target = Some(BillingCheckoutTarget {
                        kind: "donation".into(),
                        title: if en {
                            "Voluntary Donation".into()
                        } else {
                            "Donatur Sukarela".into()
                        },
                        tier_slug: None,
                        billing_period: Some("once".into()),
                        amount_idr: amt,
                    });
                    cx.notify();
                })),
            ),
    );

    body = body.child(grid);
    body.into_any_element()
}
