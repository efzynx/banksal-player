use std::time::{SystemTime, UNIX_EPOCH};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, px, rgb, AnyElement, ClipboardItem, Context, FontWeight, ImageSource,
    InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement,
    Styled,
};

use crate::components::{neu_pill, primary_btn, recessed_box, surface_card, text_input_box};
use crate::icons::icon;
use crate::state::{ActiveInput, BanksalApp, BillingCheckoutTarget, Route};
use crate::theme::{font_mono, Palette};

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

fn status_label(status: &str, en: bool) -> &'static str {
    match status {
        "creating" => if en { "Creating" } else { "Membuat" },
        "pending" => if en { "Pending Payment" } else { "Menunggu Bayar" },
        "awaiting_verification" => if en { "Awaiting Verification" } else { "Menunggu Verifikasi" },
        "paid" => if en { "Paid" } else { "Lunas" },
        "expired" => if en { "Expired" } else { "Kedaluwarsa" },
        "failed" => if en { "Failed" } else { "Gagal" },
        "cancelled" => if en { "Cancelled" } else { "Dibatalkan" },
        _ => if en { "Unknown" } else { "Tidak Diketahui" },
    }
}

fn provider_label(ord: &banksal_core::BillingOrder) -> String {
    if ord.provider == "qris_manual" || ord.channel_code == "qris_manual" {
        "QRIS Mandiri".to_string()
    } else if !ord.channel_code.is_empty() {
        ord.channel_code.to_uppercase()
    } else {
        "Mayar".to_string()
    }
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

    // Centered responsive container
    let mut inner = div()
        .w_full()
        .max_w(px(1120.0))
        .mx_auto()
        .flex()
        .flex_col()
        .gap(px(22.0));

    // Hero Header + Back button
    inner = inner.child(
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .font_family(font_mono())
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child("BANKSAL MEMBERSHIP"),
                    )
                    .child(
                        div()
                            .text_size(px(28.0))
                            .font_weight(FontWeight::EXTRA_BOLD)
                            .text_color(p.ink)
                            .child(if en {
                                "Choose Your Listening Tier"
                            } else {
                                "Pilih Paket Mendengarkan Anda"
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(p.soft)
                            .child(if en {
                                "Automatic benefit comparison across every tier, or support with a one-time donation."
                            } else {
                                "Perbandingan keuntungan otomatis antar paket, atau dukung lewat donasi sekali bayar."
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
        inner = inner.child(
            recessed_box(p, neu)
                .rounded(px(12.0))
                .p(px(12.0))
                .text_size(px(12.5))
                .text_color(p.error)
                .child(app.billing_error.clone()),
        );
    }

    if let Some(ord) = app.billing_order.clone() {
        let is_qris_manual = ord.provider == "qris_manual" || ord.channel_code == "qris_manual";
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
                            .child(format!(
                                "{} · {} · ID: {tx_id}",
                                fmt_idr(ord.amount_idr),
                                provider_label(&ord)
                            )),
                    )
                    .child(
                        div().text_size(px(12.5)).text_color(p.soft).child(
                            if ord.kind == "byo_unlock" {
                                if en {
                                    "BYO R2 lifetime access is now permanently active on your account. Open Vault → BYO R2 and choose Open Web Console to connect your Cloudflare R2 bucket, then return here to upload and stream."
                                } else {
                                    "Akses BYO R2 seumur hidup kini aktif permanen di akun Anda. Buka Vault → BYO R2 lalu pilih Buka Web Console untuk menghubungkan bucket Cloudflare R2 Anda, setelah itu bucket langsung bisa dipakai di sini."
                                }
                            } else if en {
                                "Your tier, Vault quota, and features have been refreshed."
                            } else {
                                "Tier akun, kuota Vault, dan fitur Anda sudah diperbarui otomatis."
                            },
                        ),
                    )
                    .child(
                        primary_btn("billing-done", if en { "Done" } else { "Selesai" }, p, neu)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.billing_order = None;
                                this.billing_qr_cache = None;
                                this.billing_target = None;
                                this.billing_confirm_cancel = false;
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
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(17.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.ink)
                            .child(format!(
                                "{} · {}",
                                provider_label(&ord),
                                status_label(&ord.status, en)
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(11.5))
                            .text_color(p.soft)
                            .child(format!("ID: {}", ord.id)),
                    ),
            );

        // Nominal breakdown + salin nominal tepat
        let exact_amt_str = ord.amount_idr.to_string();
        let mut amt_box = recessed_box(p, neu)
            .rounded(px(12.0))
            .p(px(14.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(11.5)).text_color(p.soft).child(if en {
                                "Exact Payable Total"
                            } else {
                                "Total Bayar Tepat"
                            }))
                            .child(
                                div()
                                    .text_size(px(22.0))
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .text_color(p.accent)
                                    .child(fmt_idr(ord.amount_idr)),
                            ),
                    )
                    .child(
                        neu_pill(
                            "copy-exact-amount",
                            if en { "Copy Amount" } else { "Salin Nominal" },
                            false,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(exact_amt_str.clone()));
                            this.show_toast(if en {
                                "Amount copied"
                            } else {
                                "Nominal disalin"
                            });
                            cx.notify();
                        })),
                    ),
            );
        if ord.unique_code > 0 && ord.base_amount_idr > 0 {
            amt_box = amt_box
                .child(
                    div().text_size(px(12.0)).text_color(p.soft).child(format!(
                        "{}: {} · {}: +{}",
                        if en { "Base Amount" } else { "Nominal Dasar" },
                        fmt_idr(ord.base_amount_idr),
                        if en { "Unique Code" } else { "Kode Unik" },
                        ord.unique_code
                    )),
                )
                .child(div().text_size(px(11.5)).text_color(p.soft).child(if en {
                    "Transfer the exact amount including the last 3 digits for easier verification."
                } else {
                    "Transfer tepat hingga 3 digit terakhir agar mudah diverifikasi admin."
                }));
        }
        card = card.child(amt_box);

        if !countdown.is_empty() {
            card = card.child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.accent)
                    .child(format!(
                        "{}: {countdown}",
                        if en { "Expires in" } else { "Batas waktu" }
                    )),
            );
        }

        if is_qris_manual && (ord.status == "cancelled" || ord.status == "expired" || ord.status == "failed") && !ord.last_error.is_empty() {
            card = card.child(
                recessed_box(p, neu)
                    .rounded(px(10.0))
                    .p(px(12.0))
                    .text_size(px(12.5))
                    .text_color(p.error)
                    .child(ord.last_error.clone()),
            );
        }

        if ord.status == "awaiting_verification" {
            let mut wait_box = recessed_box(p, neu)
                .rounded(px(12.0))
                .p(px(14.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .child(if en {
                            "Awaiting Admin Verification"
                        } else {
                            "Menunggu Verifikasi Admin"
                        }),
                )
                .child(div().text_size(px(12.5)).text_color(p.soft).child(if en {
                    "We received your payment confirmation. This screen updates automatically every 30 seconds."
                } else {
                    "Konfirmasi pembayaran sudah kami terima. Halaman ini akan diperbarui otomatis setiap 30 detik."
                }));
            if !ord.payer_note.is_empty() {
                wait_box = wait_box.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(p.ink)
                        .child(format!(
                            "{}: {}",
                            if en { "Note" } else { "Catatan" },
                            ord.payer_note
                        )),
                );
            }
            card = card.child(wait_box);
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
            } else if inst.kind == "qris" && !inst.qr_string.is_empty() && ord.status == "pending" {
                let merchant_line = match (
                    inst.merchant_name.trim().is_empty(),
                    inst.merchant_city.trim().is_empty(),
                ) {
                    (false, false) => format!("{} · {}", inst.merchant_name.trim(), inst.merchant_city.trim()),
                    (false, true) => inst.merchant_name.trim().to_string(),
                    (true, false) => inst.merchant_city.trim().to_string(),
                    (true, true) => String::new(),
                };
                if !merchant_line.is_empty() {
                    card = card.child(
                        div()
                            .text_size(px(12.5))
                            .text_color(p.soft)
                            .child(format!(
                                "{}: {merchant_line}",
                                if en { "Merchant" } else { "Merchant" }
                            )),
                    );
                }

                let cached_qr = app
                    .billing_qr_cache
                    .as_ref()
                    .filter(|(raw, _)| raw == &inst.qr_string)
                    .map(|(_, im)| im.clone());
                let mut qr_panel = div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .py(px(8.0));
                if let Some(qr_img) = cached_qr {
                    qr_panel = qr_panel.child(
                        div()
                            .p(px(10.0))
                            .rounded(px(14.0))
                            .bg(rgb(0xFFFFFF))
                            .child(
                                img(ImageSource::Render(qr_img))
                                    .w(px(220.0))
                                    .h(px(220.0)),
                            ),
                    );
                } else {
                    qr_panel = qr_panel.child(
                        div().text_size(px(12.0)).text_color(p.soft).child(if en {
                            "QRIS image unavailable."
                        } else {
                            "Gambar QRIS tidak tersedia."
                        }),
                    );
                }
                qr_panel = qr_panel.child(
                    neu_pill(
                        "save-qris-png",
                        if en { "Save QRIS PNG" } else { "Simpan Gambar QRIS" },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.save_billing_qris_png();
                        cx.notify();
                    })),
                );
                card = card.child(qr_panel);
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
        } else if !is_qris_manual {
            card = card.child(
                div().text_size(px(12.5)).text_color(p.soft).child(if en {
                    "Direct instrument unavailable for this channel. Open the payment link below."
                } else {
                    "Instrumen langsung tidak tersedia. Buka tautan pembayaran di bawah."
                }),
            );
        }

        if is_qris_manual && ord.status == "pending" {
            card = card
                .child(
                    div().text_size(px(12.0)).text_color(p.soft).child(if en {
                        "Sender Note / Name (optional)"
                    } else {
                        "Catatan / Nama Pengirim (opsional)"
                    }),
                )
                .child(text_input_box(
                    app,
                    "billing-payer-note",
                    ActiveInput::BillingPayerNote,
                    if en {
                        "e.g. from Alex via BCA"
                    } else {
                        "mis. a/n Budi dari BCA"
                    },
                    false,
                    p,
                    neu,
                    cx,
                ));

            if app.billing_confirm_cancel {
                card = card.child(
                    recessed_box(p, neu)
                        .rounded(px(12.0))
                        .p(px(12.0))
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.error)
                                .child(if en {
                                    "Cancel this transaction?"
                                } else {
                                    "Batalkan transaksi ini?"
                                }),
                        )
                        .child(div().text_size(px(12.0)).text_color(p.soft).child(if en {
                            "Do not pay this QR code after cancelling the transaction."
                        } else {
                            "Jangan melakukan pembayaran ke kode QR ini setelah transaksi dibatalkan."
                        }))
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(
                                    neu_pill(
                                        "billing-cancel-no",
                                        if en { "Keep Order" } else { "Tetap Lanjutkan" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.billing_confirm_cancel = false;
                                        cx.notify();
                                    })),
                                )
                                .child(
                                    primary_btn(
                                        "billing-cancel-yes",
                                        if app.billing_submitting {
                                            "..."
                                        } else if en {
                                            "Yes, Cancel"
                                        } else {
                                            "Ya, Batalkan"
                                        },
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cancel_billing_order();
                                        cx.notify();
                                    })),
                                ),
                        ),
                );
            }
        }

        if is_safe_payment_url(&ord.payment_link) {
            let link = ord.payment_link.clone();
            card = card.child(
                neu_pill(
                    "open-payment-link",
                    if en {
                        "Open Payment Page"
                    } else {
                        "Buka Halaman Pembayaran"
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

        let mut actions_row = div().flex().flex_wrap().gap(px(10.0));
        if is_qris_manual && ord.status == "pending" {
            actions_row = actions_row
                .child(
                    primary_btn(
                        "billing-confirm-paid",
                        if app.billing_submitting {
                            "..."
                        } else if en {
                            "I Have Paid"
                        } else {
                            "Saya Sudah Bayar"
                        },
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.confirm_billing_order();
                        cx.notify();
                    })),
                )
                .child(
                    neu_pill(
                        "billing-cancel-open",
                        if en { "Cancel Transaction" } else { "Batalkan Transaksi" },
                        false,
                        p,
                        neu,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.billing_confirm_cancel = true;
                        cx.notify();
                    })),
                );
        }

        actions_row = actions_row.child(
            if is_qris_manual && ord.status == "pending" {
                neu_pill(
                    "billing-check-now",
                    if en { "Check Status" } else { "Cek Status" },
                    false,
                    p,
                    neu,
                )
            } else {
                primary_btn(
                    "billing-check-now",
                    if en { "Check Status" } else { "Cek Status" },
                    p,
                    neu,
                )
            }
            .on_click(cx.listener(|this, _, _, cx| {
                this.poll_billing_order();
                cx.notify();
            })),
        );

        if !(is_qris_manual && (ord.status == "pending" || ord.status == "awaiting_verification")) {
            actions_row = actions_row.child(
                neu_pill(
                    "billing-new-order",
                    if en {
                        "Back to Plans"
                    } else {
                        "Kembali ke Paket"
                    },
                    false,
                    p,
                    neu,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.billing_poll_seq
                        .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    this.billing_submitting = false;
                    this.billing_order = None;
                    this.billing_qr_cache = None;
                    this.billing_confirm_cancel = false;
                    cx.notify();
                })),
            );
        }

        card = card.child(actions_row);
        body = body.child(card);
        return body.into_any_element();
    }

    if let Some(target) = app.billing_target.clone() {
        let is_qris_manual_selected = app.billing_selected_channel == "qris_manual";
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
                    if is_qris_manual_selected {
                        "Phone / WhatsApp (optional)"
                    } else {
                        "Phone / WhatsApp (required)"
                    }
                } else if is_qris_manual_selected {
                    "Nomor HP / WhatsApp (opsional)"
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

    // Active order banner (1 active order per user rule)
    let active_ord = app.active_billing_order();
    if let Some(ref act) = active_ord {
        let act_clone = act.clone();
        inner = inner.child(
            recessed_box(p, neu)
                .rounded(px(14.0))
                .p(px(14.0))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div().text_size(px(12.5)).text_color(p.ink).child(if en {
                        "You already have an active transaction. Complete or cancel it before creating a new order."
                    } else {
                        "Anda masih memiliki transaksi aktif. Selesaikan atau batalkan sebelum membuat pesanan baru."
                    }),
                )
                .child(
                    primary_btn(
                        "billing-view-active",
                        if en {
                            "View Transaction"
                        } else {
                            "Lihat Transaksi"
                        },
                        p,
                        neu,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_existing_billing_order(act_clone.clone());
                        cx.notify();
                    })),
                ),
        );
    }

    // Sort plans by sort_order then monthly price for deterministic auto-comparison
    let mut sorted_plans = app.billing_plans.plans.clone();
    sorted_plans.sort_by(|a, b| {
        a.sort_order
            .cmp(&b.sort_order)
            .then_with(|| a.price_monthly_idr.cmp(&b.price_monthly_idr))
    });

    // Compute maximum automatic yearly discount percentage across plans
    let max_yearly_save_pct = sorted_plans
        .iter()
        .filter_map(|pl| {
            let full = pl.price_monthly_idr.saturating_mul(12);
            if full > 0 && pl.price_yearly_idr > 0 && pl.price_yearly_idr < full {
                Some(((full - pl.price_yearly_idr) * 100) / full)
            } else {
                None
            }
        })
        .max()
        .unwrap_or(0);

    // Period switch bar
    inner = inner.child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .p(px(4.0))
                    .rounded(px(999.0))
                    .bg(p.lowest)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .items_center()
                    .gap(px(4.0))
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
                            if max_yearly_save_pct > 0 {
                                if en {
                                    format!("Yearly · Save up to {max_yearly_save_pct}%")
                                } else {
                                    format!("Tahunan · Hemat s/d {max_yearly_save_pct}%")
                                }
                            } else if en {
                                "Yearly".to_string()
                            } else {
                                "Tahunan".to_string()
                            },
                            app.billing_yearly,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.billing_yearly = true;
                            cx.notify();
                        })),
                    ),
            )
            .when(max_yearly_save_pct > 0 && !app.billing_yearly, |el| {
                el.child(
                    div()
                        .font_family(font_mono())
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.vault)
                        .child(if en {
                            format!("Switch to Yearly to save up to {max_yearly_save_pct}%")
                        } else {
                            format!("Pilih Tahunan untuk hemat hingga {max_yearly_save_pct}%")
                        }),
                )
            }),
    );

    if !app.billing_loading && !app.billing_plans.billing_enabled {
        inner = inner.child(
            recessed_box(p, neu)
                .rounded(px(12.0))
                .p(px(14.0))
                .text_size(px(12.5))
                .text_color(p.soft)
                .child(if en {
                    "Payments are not enabled on this server yet."
                } else {
                    "Pembayaran belum diaktifkan pada server ini."
                }),
        );
    }

    // First plan with server vault quota > 0 anchors automatic storage multipliers.
    let base_quota_gb = sorted_plans
        .iter()
        .find(|b| !b.vault_unlimited && b.vault_quota_gb > 0)
        .map(|b| b.vault_quota_gb);
    let recommended_slug = sorted_plans.last().map(|pl| pl.slug.clone());

    let feature_row = |ok: bool, text: String, badge: Option<String>| {
        div()
            .w_full()
            .flex()
            .items_center()
            .gap(px(9.0))
            .child(
                div()
                    .size(px(18.0))
                    .flex_shrink_0()
                    .rounded(px(999.0))
                    .bg(if ok {
                        p.vault.opacity(0.16)
                    } else {
                        p.lowest
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(
                        if ok { "check" } else { "close" },
                        px(11.0),
                        if ok { p.vault } else { p.placeholder },
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.5))
                    .font_weight(if ok {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(if ok { p.ink } else { p.placeholder })
                    .child(text),
            )
            .when_some(badge, |el, b| {
                el.child(
                    div()
                        .flex_shrink_0()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(999.0))
                        .bg(p.accent_soft)
                        .border_1()
                        .border_color(p.accent_border)
                        .font_family(font_mono())
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .child(b),
                )
            })
    };

    // Expansive balanced plan cards filling available container width
    let mut grid = div()
        .w_full()
        .flex()
        .flex_wrap()
        .items_stretch()
        .gap(px(18.0));
    let yearly = app.billing_yearly;
    let enabled = app.billing_plans.billing_enabled;
    let has_active_order = active_ord.is_some();

    for (idx, plan) in sorted_plans.iter().enumerate() {
        let price = if yearly {
            plan.price_yearly_idr
        } else {
            plan.price_monthly_idr
        };
        let slug = plan.slug.clone();
        let name = plan.name.clone();
        let relation = app.billing_plan_relation(plan);
        let is_current = relation == "renew";
        let is_recommended =
            !is_current && recommended_slug.as_deref() == Some(plan.slug.as_str()) && sorted_plans.len() >= 2;
        let blocked = relation == "blocked_downgrade" || has_active_order || !enabled || price <= 0;

        let prev_plan = if idx > 0 { Some(&sorted_plans[idx - 1]) } else { None };
        let storage_badge = if plan.vault_unlimited {
            if prev_plan.is_some_and(|pv| !pv.vault_unlimited) {
                Some("∞".to_string())
            } else {
                None
            }
        } else if let Some(base_gb) = base_quota_gb {
            if idx > 0 && plan.vault_quota_gb > base_gb {
                let ratio = plan.vault_quota_gb as f64 / base_gb as f64;
                if (ratio - ratio.round()).abs() < 0.05 {
                    Some(format!(
                        "{}× {}",
                        ratio.round() as i64,
                        if en { "storage" } else { "lipat" }
                    ))
                } else {
                    Some(format!(
                        "{ratio:.1}× {}",
                        if en { "storage" } else { "lipat" }
                    ))
                }
            } else {
                None
            }
        } else {
            None
        };

        let yearly_save_pct = {
            let full = plan.price_monthly_idr.saturating_mul(12);
            if yearly && full > 0 && plan.price_yearly_idr > 0 && plan.price_yearly_idr < full {
                Some(((full - plan.price_yearly_idr) * 100) / full)
            } else {
                None
            }
        };

        let vault_ok = plan.vault_unlimited || plan.vault_quota_gb > 0;
        let vault_txt = if plan.vault_unlimited {
            if en {
                "Unlimited Vault Storage".to_string()
            } else {
                "Penyimpanan Vault Tanpa Batas".to_string()
            }
        } else if plan.vault_quota_gb > 0 {
            if en {
                format!("{} GB Personal Vault", plan.vault_quota_gb)
            } else {
                format!("Vault Pribadi {} GB", plan.vault_quota_gb)
            }
        } else if en {
            "Server Vault Storage".to_string()
        } else {
            "Penyimpanan Vault Server".to_string()
        };

        let btn_label = match relation {
            "renew" => {
                if en {
                    format!("Renew {}", plan.name)
                } else {
                    format!("Perpanjang {}", plan.name)
                }
            }
            "upgrade" => {
                if en {
                    format!("Upgrade to {}", plan.name)
                } else {
                    format!("Upgrade ke {}", plan.name)
                }
            }
            "blocked_downgrade" => {
                if en {
                    "Upgrade Only".to_string()
                } else {
                    "Hanya Bisa Upgrade".to_string()
                }
            }
            _ => {
                if en {
                    format!("Choose {}", plan.name)
                } else {
                    format!("Pilih {}", plan.name)
                }
            }
        };

        let btn_el = if blocked {
            neu_pill(
                SharedString::from(format!("pick-plan-{}", plan.slug)),
                btn_label,
                false,
                p,
                neu,
            )
            .w_full()
            .h(px(42.0))
        } else {
            primary_btn(
                SharedString::from(format!("pick-plan-{}", plan.slug)),
                btn_label,
                p,
                neu,
            )
            .w_full()
            .h(px(42.0))
            .on_click(cx.listener(move |this, _, _, cx| {
                if !enabled || price <= 0 || this.active_billing_order().is_some() {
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
                    billing_period: Some(if yearly { "yearly" } else { "monthly" }.into()),
                    amount_idr: price,
                });
                cx.notify();
            }))
        };

        let period_suffix = if yearly {
            if en { "/ year" } else { "/ tahun" }
        } else if en {
            "/ month"
        } else {
            "/ bulan"
        };

        let mut card = surface_card(p, neu)
            .flex_1()
            .min_w(px(296.0))
            .rounded(px(22.0))
            .p(px(24.0))
            .border_1()
            .border_color(if is_current {
                p.vault_border
            } else if is_recommended {
                p.accent_border
            } else {
                p.border
            })
            .when(is_recommended, |el| {
                el.shadow(vec![gpui::BoxShadow {
                    color: p.accent.opacity(if p.is_dark { 0.16 } else { 0.10 }),
                    offset: gpui::point(px(0.0), px(8.0)),
                    blur_radius: px(30.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
            })
            .flex()
            .flex_col()
            .gap(px(14.0))
            // Top title + highlight badge
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(icon(
                                if is_recommended { "crown" } else { "diamond" },
                                px(18.0),
                                if is_current {
                                    p.vault
                                } else if is_recommended {
                                    p.accent
                                } else {
                                    p.soft
                                },
                            ))
                            .child(
                                div()
                                    .text_size(px(20.0))
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .text_color(p.ink)
                                    .child(plan.name.clone()),
                            ),
                    )
                    .when(is_current || is_recommended, |el| {
                        el.child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(999.0))
                                .bg(if is_current {
                                    p.vault.opacity(0.16)
                                } else {
                                    p.accent_soft
                                })
                                .border_1()
                                .border_color(if is_current {
                                    p.vault_border
                                } else {
                                    p.accent_border
                                })
                                .font_family(font_mono())
                                .text_size(px(10.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(if is_current { p.vault } else { p.accent })
                                .child(if is_current {
                                    if en { "ACTIVE PLAN" } else { "PAKET AKTIF" }
                                } else if en {
                                    "RECOMMENDED"
                                } else {
                                    "DIREKOMENDASIKAN"
                                }),
                        )
                    }),
            )
            // Pricing line
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .text_size(px(30.0))
                                    .font_weight(FontWeight::EXTRA_BOLD)
                                    .text_color(if is_recommended { p.accent } else { p.ink })
                                    .child(if price > 0 { fmt_idr(price) } else { "-".into() }),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(p.soft)
                                    .child(period_suffix),
                            ),
                    )
                    .when_some(yearly_save_pct, |el, pct| {
                        let equiv = price / 12;
                        el.child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.vault)
                                .child(if en {
                                    format!("Save {pct}% · ~{}/mo", fmt_idr(equiv))
                                } else {
                                    format!("Hemat {pct}% · ~{}/bln", fmt_idr(equiv))
                                }),
                        )
                    }),
            );

        let desc = plan.description.trim();
        if !desc.is_empty() {
            let short_desc = if desc.chars().count() > 110 {
                let prefix: String = desc.chars().take(110).collect();
                let trimmed = prefix
                    .rfind(' ')
                    .map(|pos| prefix[..pos].trim_end())
                    .unwrap_or(prefix.trim_end());
                format!("{trimmed}…")
            } else {
                desc.to_string()
            };
            card = card.child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(18.0))
                    .text_color(p.soft)
                    .child(short_desc),
            );
        }

        let dl_label = if !plan.can_download && plan.byo_enabled {
            if en {
                "Catalog Offline Download (Vault allowed)".to_string()
            } else {
                "Unduh Katalog Offline (Vault tetap bisa)".to_string()
            }
        } else if en {
            "Offline Download".to_string()
        } else {
            "Unduh Offline".to_string()
        };
        let quota_row_label = if plan.exempt_stream_quota {
            if en {
                "Unlimited Daily Streaming".to_string()
            } else {
                "Streaming Harian Tanpa Batas".to_string()
            }
        } else if plan.daily_track_quota > 0 {
            if en {
                format!("{} Tracks / Day (Global Catalog)", plan.daily_track_quota)
            } else {
                format!("{} Lagu / Hari (Katalog Global)", plan.daily_track_quota)
            }
        } else if en {
            "Standard Daily Quota (Global Catalog)".to_string()
        } else {
            "Kuota Harian Standar (Katalog Global)".to_string()
        };

        card = card
            .child(div().w_full().h(px(1.0)).bg(p.border))
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(feature_row(vault_ok, vault_txt, storage_badge))
                    .child(feature_row(
                        plan.can_stream,
                        if en {
                            "Catalog Streaming Access".to_string()
                        } else {
                            "Akses Streaming Katalog".to_string()
                        },
                        None,
                    ))
                    .child(feature_row(plan.can_download, dl_label, None))
                    .child(feature_row(
                        plan.byo_enabled,
                        if en {
                            "Bring Your Own R2 Storage".to_string()
                        } else {
                            "BYO R2 Storage Pribadi".to_string()
                        },
                        None,
                    ))
                    .child(feature_row(plan.can_stream, quota_row_label, None)),
            )
            .child(div().flex_1())
            .child(btn_el);

        grid = grid.child(card);
    }

    inner = inner.child(grid);

    // Automatic Comparison Matrix when >= 2 plans exist
    if sorted_plans.len() >= 2 {
        let mut header_row = div()
            .w_full()
            .pb(px(10.0))
            .border_b_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .child(
                div()
                    .w(px(210.0))
                    .flex_shrink_0()
                    .font_family(font_mono())
                    .text_size(px(11.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.soft)
                    .child(if en { "FEATURE" } else { "FITUR" }),
            );
        for pl in &sorted_plans {
            let hi = recommended_slug.as_deref() == Some(pl.slug.as_str());
            header_row = header_row.child(
                div()
                    .flex_1()
                    .min_w(px(110.0))
                    .text_size(px(13.0))
                    .font_weight(FontWeight::EXTRA_BOLD)
                    .text_color(if hi { p.accent } else { p.ink })
                    .child(pl.name.clone()),
            );
        }

        let make_cmp_row = |label: &'static str, cells: Vec<(String, bool)>| {
            let mut r = div()
                .w_full()
                .py(px(10.0))
                .border_b_1()
                .border_color(p.border.opacity(0.6))
                .flex()
                .items_center()
                .child(
                    div()
                        .w(px(210.0))
                        .flex_shrink_0()
                        .text_size(px(12.5))
                        .text_color(p.soft)
                        .child(label),
                );
            for (txt, highlight) in cells {
                r = r.child(
                    div()
                        .flex_1()
                        .min_w(px(110.0))
                        .text_size(px(12.5))
                        .font_weight(if highlight {
                            FontWeight::BOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(if highlight { p.vault } else { p.ink })
                        .child(txt),
                );
            }
            r
        };

        let storage_cells: Vec<(String, bool)> = sorted_plans
            .iter()
            .map(|pl| {
                if pl.vault_unlimited {
                    (if en { "Unlimited ∞".into() } else { "Tanpa Batas ∞".into() }, true)
                } else if pl.vault_quota_gb <= 0 {
                    if pl.byo_enabled {
                        ("BYO".into(), true)
                    } else {
                        ("—".into(), false)
                    }
                } else if let Some(b_gb) = base_quota_gb {
                    if pl.vault_quota_gb > b_gb {
                        let ratio = pl.vault_quota_gb as f64 / b_gb as f64;
                        let mult = if (ratio - ratio.round()).abs() < 0.05 {
                            format!("{}×", ratio.round() as i64)
                        } else {
                            format!("{ratio:.1}×")
                        };
                        (format!("{} GB ({mult})", pl.vault_quota_gb), true)
                    } else {
                        (format!("{} GB", pl.vault_quota_gb), false)
                    }
                } else {
                    (format!("{} GB", pl.vault_quota_gb), false)
                }
            })
            .collect();

        let dl_cells: Vec<(String, bool)> = sorted_plans
            .iter()
            .map(|pl| {
                if pl.can_download {
                    ("✓".into(), true)
                } else {
                    ("—".into(), false)
                }
            })
            .collect();
        let byo_cells: Vec<(String, bool)> = sorted_plans
            .iter()
            .map(|pl| {
                if pl.byo_enabled {
                    ("✓".into(), true)
                } else {
                    ("—".into(), false)
                }
            })
            .collect();
        let quota_cells: Vec<(String, bool)> = sorted_plans
            .iter()
            .map(|pl| {
                if pl.exempt_stream_quota {
                    (if en { "Unlimited".into() } else { "Tanpa Batas".into() }, true)
                } else if pl.daily_track_quota > 0 {
                    (
                        if en {
                            format!("{} / day", pl.daily_track_quota)
                        } else {
                            format!("{} / hari", pl.daily_track_quota)
                        },
                        false,
                    )
                } else {
                    (if en { "Standard".into() } else { "Standar".into() }, false)
                }
            })
            .collect();

        let cmp_min_w = 210.0 + (sorted_plans.len() as f32) * 124.0;
        let cmp_table = div()
            .w_full()
            .min_w(px(cmp_min_w))
            .flex()
            .flex_col()
            .child(header_row)
            .child(make_cmp_row(
                if en { "Vault Storage" } else { "Penyimpanan Vault" },
                storage_cells,
            ))
            .child(make_cmp_row(
                if en { "Offline Download" } else { "Unduh Offline" },
                dl_cells,
            ))
            .child(make_cmp_row("BYO R2 Storage", byo_cells))
            .child(make_cmp_row(
                if en { "Daily Stream Quota" } else { "Kuota Stream Harian" },
                quota_cells,
            ));

        inner = inner.child(
            surface_card(p, neu)
                .w_full()
                .rounded(px(20.0))
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .pb(px(10.0))
                        .text_size(px(15.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(if en {
                            "Automatic Tier Comparison"
                        } else {
                            "Perbandingan Paket Otomatis"
                        }),
                )
                .child(
                    div()
                        .id("billing-cmp-scroll")
                        .w_full()
                        .overflow_x_scroll()
                        .child(cmp_table),
                ),
        );
    }

    // Standalone One-Time BYO R2 Lifetime Unlock card (independent of subscription tier)
    if let Some(addon) = app.billing_plans.byo_addon.clone() {
        if addon.enabled && addon.price_idr > 0 {
            let sub_loaded = app.billing_sub.is_some();
            let sub_failed = !sub_loaded && !app.billing_sub_error.is_empty();
            let byo_permanent = app
                .billing_sub
                .as_ref()
                .is_some_and(|s| s.byo_permanent || s.is_owner || s.byo_purchased);
            let byo_via_tier = app
                .billing_sub
                .as_ref()
                .is_some_and(|s| !byo_permanent && s.byo_source == "tier");
            let byo_price = addon.price_idr;
            let byo_btn_label = if !sub_loaded {
                if sub_failed {
                    if en {
                        "Retry Status".to_string()
                    } else {
                        "Muat Ulang Status".to_string()
                    }
                } else if en {
                    "Checking Status...".to_string()
                } else {
                    "Memeriksa Status...".to_string()
                }
            } else if byo_permanent {
                if en {
                    "BYO R2 Unlocked".to_string()
                } else {
                    "BYO R2 Sudah Aktif".to_string()
                }
            } else if byo_via_tier {
                if en {
                    format!("Keep Forever — {}", fmt_idr(byo_price))
                } else {
                    format!("Miliki Permanen — {}", fmt_idr(byo_price))
                }
            } else if en {
                format!("Unlock BYO R2 — {}", fmt_idr(byo_price))
            } else {
                format!("Buka BYO R2 — {}", fmt_idr(byo_price))
            };
            let byo_note = if !sub_loaded {
                if en {
                    "Unable to verify current BYO R2 ownership yet. Reload account status before purchasing."
                } else {
                    "Status kepemilikan BYO R2 belum dapat diverifikasi. Muat ulang status akun sebelum membeli."
                }
            } else if byo_permanent {
                let src = app
                    .billing_sub
                    .as_ref()
                    .map(|s| s.byo_source.as_str())
                    .unwrap_or("");
                match src {
                    "owner" => if en {
                        "Included permanently with owner account."
                    } else {
                        "Aktif permanen untuk akun owner."
                    },
                    "lifetime" => if en {
                        "Lifetime BYO R2 access is already unlocked on your account."
                    } else {
                        "Akses BYO R2 seumur hidup sudah aktif pada akun Anda."
                    },
                    _ => if en {
                        "BYO R2 access is permanently granted by administrator."
                    } else {
                        "Akses BYO R2 sudah diaktifkan permanen oleh admin."
                    },
                }
            } else if byo_via_tier {
                if en {
                    "Currently included in your active tier. Pay once to keep BYO R2 permanently even after your plan ends."
                } else {
                    "Saat ini aktif dari tier Anda. Bayar sekali agar tetap aktif permanen meski langganan berakhir."
                }
            } else if en {
                "Connect your own Cloudflare R2 bucket on any tier — including Free — with zero server storage quota used and no recurring renewal."
            } else {
                "Hubungkan bucket Cloudflare R2 milik Anda di tier apa pun — termasuk Free — tanpa memakan kuota server dan tanpa perpanjangan."
            };

            let byo_card = surface_card(p, neu)
                .w_full()
                .rounded(px(20.0))
                .p(px(24.0))
                .border_1()
                .border_color(p.vault_border)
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
                                .flex_col()
                                .gap(px(4.0))
                                .child(
                                    div()
                                        .text_size(px(18.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .child(if en {
                                            "BYO R2 Storage · Lifetime Unlock"
                                        } else {
                                            "BYO R2 Storage · Akses Seumur Hidup"
                                        }),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(p.soft)
                                        .child(byo_note),
                                ),
                        )
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(4.0))
                                .rounded(px(999.0))
                                .bg(p.vault.opacity(0.14))
                                .border_1()
                                .border_color(p.vault_border)
                                .font_family(font_mono())
                                .text_size(px(10.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.vault)
                                .child(if en {
                                    "ONE-TIME · LIFETIME"
                                } else {
                                    "SEKALI BAYAR · PERMANEN"
                                }),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .text_size(px(24.0))
                                        .font_weight(FontWeight::EXTRA_BOLD)
                                        .text_color(p.ink)
                                        .child(fmt_idr(byo_price)),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(p.soft)
                                        .child(if en {
                                            "pay once · no expiry"
                                        } else {
                                            "bayar sekali · tanpa batas waktu"
                                        }),
                                ),
                        )
                        .child(if !sub_loaded {
                            if sub_failed {
                                neu_pill("billing-byo-retry-btn", byo_btn_label, false, p, neu)
                                    .px(px(20.0))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.load_billing_data();
                                        cx.notify();
                                    }))
                            } else {
                                neu_pill("billing-byo-btn", byo_btn_label, false, p, neu)
                                    .px(px(20.0))
                            }
                        } else if byo_permanent || has_active_order || !enabled {
                            neu_pill("billing-byo-btn", byo_btn_label, byo_permanent, p, neu)
                                .px(px(20.0))
                        } else {
                            primary_btn("billing-byo-btn", byo_btn_label, p, neu)
                                .px(px(24.0))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !enabled || this.billing_sub.is_none() || this.active_billing_order().is_some() {
                                        return;
                                    }
                                    this.billing_error.clear();
                                    this.billing_target = Some(BillingCheckoutTarget {
                                        kind: "byo_unlock".into(),
                                        title: if en {
                                            "BYO R2 Storage (Lifetime Unlock)".into()
                                        } else {
                                            "BYO R2 Storage (Akses Seumur Hidup)".into()
                                        },
                                        tier_slug: None,
                                        billing_period: Some("once".into()),
                                        amount_idr: byo_price,
                                    });
                                    cx.notify();
                                }))
                        }),
                );

            inner = inner.child(byo_card);
        }
    }

    // Separate full-width horizontal Voluntary Donation section
    let presets: [i64; 4] = [20_000, 50_000, 100_000, 250_000];
    let cur_amt = app.billing_donation_input.trim().parse::<i64>().unwrap_or(0);
    let mut preset_row = div().flex().flex_wrap().items_center().gap(px(8.0));
    for amt in presets {
        preset_row = preset_row.child(
            neu_pill(
                SharedString::from(format!("donate-preset-{amt}")),
                fmt_idr(amt),
                cur_amt == amt,
                p,
                neu,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.billing_donation_input = amt.to_string();
                this.billing_error.clear();
                cx.notify();
            })),
        );
    }

    let donation_card = surface_card(p, neu)
        .w_full()
        .rounded(px(20.0))
        .p(px(24.0))
        .flex()
        .flex_col()
        .gap(px(14.0))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(
                            div()
                                .text_size(px(18.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if en {
                                    "Voluntary Donation"
                                } else {
                                    "Donatur Sukarela"
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(p.soft)
                                .child(if en {
                                    "Support BANKSAL development with a one-time contribution of your choice."
                                } else {
                                    "Dukung pengembangan BANKSAL dengan kontribusi sekali bayar sesuai pilihan Anda."
                                }),
                        ),
                )
                .child(
                    div()
                        .px(px(10.0))
                        .py(px(4.0))
                        .rounded(px(999.0))
                        .bg(p.vault.opacity(0.14))
                        .border_1()
                        .border_color(p.vault_border)
                        .font_family(font_mono())
                        .text_size(px(10.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.vault)
                        .child(if en { "ONE-TIME" } else { "SEKALI BAYAR" }),
                ),
        )
        .child(preset_row)
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(220.0))
                        .max_w(px(340.0))
                        .child(text_input_box(
                            app,
                            "billing-donation-amt",
                            ActiveInput::BillingDonationAmount,
                            "50000",
                            false,
                            p,
                            neu,
                            cx,
                        )),
                )
                .child(
                    if has_active_order || !enabled {
                        neu_pill(
                            "billing-donate-btn",
                            if en { "Send Donation" } else { "Kirim Donasi" },
                            false,
                            p,
                            neu,
                        )
                        .px(px(20.0))
                    } else {
                        primary_btn(
                            "billing-donate-btn",
                            if en { "Send Donation" } else { "Kirim Donasi" },
                            p,
                            neu,
                        )
                        .px(px(24.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !enabled || this.active_billing_order().is_some() {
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
                                this.billing_error =
                                    format!("{} - {}", fmt_idr(min_a), fmt_idr(max_a));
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
                        }))
                    },
                ),
        );

    inner = inner.child(donation_card);
    body = body.child(inner);
    body.into_any_element()
}
