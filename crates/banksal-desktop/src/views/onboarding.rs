use banksal_core::announcements::AnnouncementSeverity;
use banksal_core::updater::UpdateChannel;
use banksal_core::ThemeMode;
use gpui::prelude::FluentBuilder;
use gpui::{
    div, px, rgba, AnyElement, ClipboardItem, Context, Div, FontWeight, InteractiveElement,
    IntoElement, MouseButton, ParentElement, SharedString, StatefulInteractiveElement, Styled,
};

use crate::components::{hard_key, primary_btn, secondary_btn, surface_card};
use crate::state::{BanksalApp, Route};
use crate::theme::{font_mono, Palette};

pub const CURRENT_GUIDE_VERSION: u32 = 1;

pub fn route_guide_key(route: Route) -> Option<&'static str> {
    match route {
        Route::Home => Some("home"),
        Route::Browse | Route::AlbumDetail => Some("browse"),
        Route::Collections => Some("collections"),
        Route::Vault => Some("vault"),
        Route::Offline => Some("offline"),
        Route::Player => Some("player"),
        Route::Settings => Some("settings"),
        Route::Profile => Some("profile"),
        Route::Billing | Route::Login => None,
    }
}

fn guide_copy(key: &str, en: bool) -> (&'static str, &'static str) {
    match key {
        "home" => if en {
            (
                "Home Overview",
                "See real listening stats, resume your last track, jump into favorites, and discover true Hi-Res lossless picks from your catalog.",
            )
        } else {
            (
                "Ringkasan Beranda",
                "Lihat statistik mendengarkan asli, lanjutkan lagu terakhir, akses cepat favorit, dan pilihan Hi-Res lossless dari katalog Anda.",
            )
        },
        "browse" => if en {
            (
                "Browse & Filters",
                "Switch sources between All, Local, Global, Vault, and Collections. Use the search bar and filters to quickly narrow tracks, albums, or artists.",
            )
        } else {
            (
                "Jelajah & Filter",
                "Ganti sumber antara Semua, Lokal, Global, Vault, dan Koleksi. Gunakan pencarian serta filter untuk menemukan lagu, album, atau artis.",
            )
        },
        "collections" => if en {
            (
                "Manage Collections",
                "Create or edit playlists, organize Favorites, and multi-select tracks to remove items cleanly without losing your place.",
            )
        } else {
            (
                "Kelola Koleksi",
                "Buat atau sunting playlist, atur Favorit, serta pilih banyak lagu sekaligus untuk penghapusan cepat.",
            )
        },
        "vault" => if en {
            (
                "Personal Vault",
                "Upload private lossless tracks, edit metadata, manage visibility, and monitor your storage quota (including BYO R2 if enabled).",
            )
        } else {
            (
                "Personal Vault",
                "Unggah musik lossless pribadi, sunting metadata, atur visibilitas, dan pantau kuota penyimpanan Anda (termasuk BYO R2 jika aktif).",
            )
        },
        "offline" => if en {
            (
                "Offline & Local Music",
                "Manage cached offline tracks for travel and scan local music folders on your computer without duplicating downloaded files.",
            )
        } else {
            (
                "Offline & Musik Lokal",
                "Kelola unduhan offline untuk diputar tanpa internet dan pindai folder musik lokal tanpa menduplikasi file unduhan.",
            )
        },
        "player" => if en {
            (
                "Now Playing & Signal Path",
                "Track live audio quality and bit-perfect status, adjust synced lyrics timing, manage the queue, or switch between turntable and cover layouts.",
            )
        } else {
            (
                "Pemutar & Jalur Sinyal",
                "Pantau kualitas audio serta status bit-perfect, geser offset lirik tersinkron, atur antrean, atau ganti tampilan turntable/sampul.",
            )
        },
        "settings" => if en {
            (
                "Settings, Styles & Updates",
                "Configure USB DAC exclusive mode, EQ/DSP, Brutalism/Neumorphism styles, Stable/Beta updates, notifications, and replay this guide anytime.",
            )
        } else {
            (
                "Setelan, Style & Pembaruan",
                "Atur USB DAC eksklusif, EQ/DSP, style Brutalism/Neumorphism, updater Stable/Beta, notifikasi, serta ulangi panduan kapan saja.",
            )
        },
        _ => if en {
            (
                "Profile & Accounts",
                "Switch between saved accounts, view your listening stats, manage API keys or profile details, and sign out safely.",
            )
        } else {
            (
                "Profil & Akun",
                "Beralih antar akun tersimpan, lihat statistik mendengarkan, kelola profil Anda, dan keluar akun dengan aman.",
            )
        },
    }
}

pub fn render_announcement_banner(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Option<Div> {
    let en = app.is_english();
    let ann = app
        .announcements
        .iter()
        .find(|a| !a.is_dismissed && (a.pinned || a.severity == AnnouncementSeverity::Critical))?
        .clone();

    let (accent_col, bg_col, badge_txt) = match ann.severity {
        AnnouncementSeverity::Critical => (p.error, p.error_bg, if en { "CRITICAL" } else { "KRITIS" }),
        AnnouncementSeverity::Warning => (
            p.warning,
            p.accent_soft,
            if en { "NOTICE" } else { "INFO PENTING" },
        ),
        AnnouncementSeverity::Info => (p.accent, p.accent_soft, if en { "UPDATE" } else { "PENGUMUMAN" }),
    };

    let safe_action = ann.safe_action_url();
    let safe_migration = ann.safe_new_server_url();
    let ann_id = ann.id;

    let mut actions = div().flex().items_center().gap(px(8.0)).flex_shrink_0();
    if let Some(new_url) = safe_migration {
        let copy_url = new_url.clone();
        actions = actions.child(
            hard_key(
                "ann-banner-copy-srv",
                if en { "Copy Server URL" } else { "Salin URL Server" },
                true,
                p,
                neu,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy_url.clone()));
                this.show_toast(if this.is_english() {
                    "New server URL copied. Update manually in Accounts after verifying."
                } else {
                    "URL server baru disalin. Ganti manual di Akun setelah diverifikasi."
                });
                cx.notify();
            })),
        );
    }
    if let Some(url) = safe_action {
        let lbl = if ann.action_label.trim().is_empty() {
            if en { "Open Link" } else { "Buka Tautan" }.to_string()
        } else {
            ann.action_label.trim().to_string()
        };
        actions = actions.child(
            hard_key("ann-banner-link", lbl, false, p, neu).on_click(cx.listener(
                move |_, _, _, cx| {
                    cx.open_url(&url);
                },
            )),
        );
    }
    if ann.dismissible {
        actions = actions.child(
            hard_key(
                "ann-banner-dismiss",
                if en { "Got it" } else { "Mengerti" },
                false,
                p,
                neu,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.dismiss_announcement(ann_id, cx);
            })),
        );
    }

    Some(
        div()
            .w_full()
            .px(px(16.0))
            .py(px(9.0))
            .bg(bg_col)
            .border_b_1()
            .border_color(accent_col.opacity(0.55))
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .min_w_0()
                    .flex_1()
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(accent_col)
                            .font_family(font_mono())
                            .text_size(px(10.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(accent_col)
                            .flex_shrink_0()
                            .child(badge_txt),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.ink)
                                    .truncate()
                                    .child(ann.localized_title(en).to_string()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(p.soft)
                                    .truncate()
                                    .child(ann.localized_body(en).to_string()),
                            ),
                    ),
            )
            .child(actions),
    )
}

pub fn render_desktop_overlays(
    app: &BanksalApp,
    p: &Palette,
    neu: bool,
    cx: &mut Context<BanksalApp>,
) -> Vec<AnyElement> {
    let en = app.is_english();
    let mut out = Vec::new();

    // 1. Pending update channel switch confirmation dialog
    if let Some(target_ch) = app.pending_channel_switch {
        let to_beta = target_ch == UpdateChannel::Beta;
        let title = if to_beta {
            if en { "Switch to Beta Channel?" } else { "Pindah ke Channel Beta?" }
        } else if en {
            "Switch to Stable Channel?"
        } else {
            "Pindah ke Channel Stable?"
        };
        let body = if to_beta {
            if en {
                "Beta builds are strictly separated from Stable and only receive pre-releases. They may contain bugs or unfinished features. You must switch back manually to return to Stable."
            } else {
                "Build Beta dipisahkan ketat dari Stable dan hanya menerima rilis pre-release. Versi Beta mungkin mengandung bug atau perubahan belum final. Untuk kembali ke Stable, Anda harus pindah channel secara manual."
            }
        } else if en {
            "Stable only receives verified vX.Y.Z releases. If you are currently running a newer Beta version, it will stay installed until a newer Stable release is published."
        } else {
            "Stable hanya menerima rilis vX.Y.Z yang sudah terverifikasi. Jika saat ini Anda memakai versi Beta yang lebih baru, versi tersebut tetap terpasang sampai ada rilis Stable yang lebih tinggi."
        };
        out.push(modal_backdrop(
            "ch-switch-backdrop",
            cx.listener(|this, _, _, cx| {
                this.pending_channel_switch = None;
                cx.notify();
            }),
            surface_card(p, neu)
                .w(px(440.0))
                .max_w(px(520.0))
                .p(px(22.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .text_size(px(17.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(p.soft)
                        .child(body),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .child(
                            secondary_btn(
                                "ch-switch-cancel",
                                if en { "Cancel" } else { "Batal" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pending_channel_switch = None;
                                cx.notify();
                            })),
                        )
                        .child(
                            primary_btn(
                                "ch-switch-confirm",
                                if to_beta {
                                    if en { "Use Beta" } else { "Gunakan Beta" }
                                } else if en {
                                    "Use Stable"
                                } else {
                                    "Gunakan Stable"
                                },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.confirm_update_channel(target_ch, cx);
                            })),
                        ),
                )
                .into_any_element(),
        ));
    }

    // 2. Announcements Inbox modal
    if app.announcements_open {
        let mut list = div()
            .id("ann-inbox-scroll")
            .flex()
            .flex_col()
            .gap(px(10.0))
            .max_h(px(360.0))
            .overflow_y_scroll();
        if app.announcements_loading && app.announcements.is_empty() {
            list = list.child(
                div()
                    .py(px(28.0))
                    .text_size(px(13.0))
                    .text_color(p.soft)
                    .flex()
                    .justify_center()
                    .child(if en { "Loading announcements…" } else { "Memuat pengumuman…" }),
            );
        } else if app.announcements.is_empty() {
            list = list.child(
                div()
                    .py(px(28.0))
                    .text_size(px(13.0))
                    .text_color(p.soft)
                    .flex()
                    .justify_center()
                    .child(if en {
                        "No active announcements from your server."
                    } else {
                        "Belum ada pengumuman aktif dari server Anda."
                    }),
            );
        } else {
            for ann in &app.announcements {
                let id = ann.id;
                let sev_color = match ann.severity {
                    AnnouncementSeverity::Critical => p.error,
                    AnnouncementSeverity::Warning => p.warning,
                    AnnouncementSeverity::Info => p.accent,
                };
                let mut foot = div().flex().flex_wrap().items_center().gap(px(8.0));
                if let Some(new_url) = ann.safe_new_server_url() {
                    let cp = new_url.clone();
                    foot = foot.child(
                        hard_key(
                            SharedString::from(format!("ann-copy-{id}")),
                            if en { "Copy New Server URL" } else { "Salin URL Server Baru" },
                            true,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(cp.clone()));
                            this.show_toast(if this.is_english() {
                                "New server URL copied. Verify it before changing accounts."
                            } else {
                                "URL server baru disalin. Pastikan alamatnya benar sebelum mengganti akun."
                            });
                            cx.notify();
                        })),
                    );
                }
                if let Some(url) = ann.safe_action_url() {
                    let lbl = if ann.action_label.trim().is_empty() {
                        if en { "Open Link" } else { "Buka Tautan" }.to_string()
                    } else {
                        ann.action_label.trim().to_string()
                    };
                    foot = foot.child(
                        hard_key(
                            SharedString::from(format!("ann-open-{id}")),
                            lbl,
                            false,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |_, _, _, cx| {
                            cx.open_url(&url);
                        })),
                    );
                }
                if !ann.is_read {
                    foot = foot.child(
                        hard_key(
                            SharedString::from(format!("ann-read-{id}")),
                            if en { "Mark read" } else { "Tandai dibaca" },
                            false,
                            p,
                            neu,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.mark_announcement_read(id, cx);
                        })),
                    );
                }
                list = list.child(
                    div()
                        .p(px(13.0))
                        .rounded(px(10.0))
                        .bg(p.low)
                        .border_1()
                        .border_color(if !ann.is_read { sev_color } else { p.border_soft })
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
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.ink)
                                        .child(ann.localized_title(en).to_string()),
                                )
                                .when(!ann.is_read, |el| {
                                    el.child(
                                        div()
                                            .size(px(8.0))
                                            .rounded(px(999.0))
                                            .bg(sev_color),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(p.soft)
                                .child(ann.localized_body(en).to_string()),
                        )
                        .child(foot),
                );
            }
        }

        out.push(modal_backdrop(
            "ann-inbox-backdrop",
            cx.listener(|this, _, _, cx| {
                this.announcements_open = false;
                cx.notify();
            }),
            surface_card(p, neu)
                .w(px(520.0))
                .p(px(20.0))
                .flex()
                .flex_col()
                .gap(px(14.0))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(px(17.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(if en { "Server Announcements" } else { "Pengumuman Server" }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .child(
                                    hard_key(
                                        "ann-refresh",
                                        if en { "Refresh" } else { "Muat ulang" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.refresh_announcements(cx);
                                    })),
                                )
                                .child(
                                    hard_key(
                                        "ann-close",
                                        if en { "Close" } else { "Tutup" },
                                        false,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.announcements_open = false;
                                        cx.notify();
                                    })),
                                ),
                        ),
                )
                .child(list)
                .into_any_element(),
        ));
    }

    // 3. Per-page contextual guide card
    if let Some(page_key) = app.active_guide_page.as_deref() {
        let (title, body) = guide_copy(page_key, en);
        let key_owned = page_key.to_string();
        out.push(
            div()
                .absolute()
                .right(px(22.0))
                .top(px(52.0))
                .w(px(340.0))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    surface_card(p, neu)
                        .p(px(16.0))
                        .flex()
                        .flex_col()
                        .gap(px(10.0))
                        .child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(10.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.accent)
                                .child(if en { "PAGE GUIDE" } else { "PANDUAN HALAMAN" }),
                        )
                        .child(
                            div()
                                .text_size(px(15.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.ink)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .text_color(p.soft)
                                .child(body),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(8.0))
                                .child(
                                    hard_key(
                                        "guide-dismiss",
                                        if en { "Got it" } else { "Mengerti" },
                                        true,
                                        p,
                                        neu,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dismiss_page_guide(&key_owned, cx);
                                    })),
                                ),
                        ),
                )
                .into_any_element(),
        );
    }

    // 4. First-run Welcome modal
    if app.welcome_open {
        let step = app.welcome_step.min(2);
        let (title, body) = match step {
            0 => if en {
                (
                    "Welcome to BANKSAL Player",
                    "Enjoy lossless and Hi-Res music streaming, your private Personal Vault, offline downloads, and direct USB DAC bit-perfect playback.",
                )
            } else {
                (
                    "Selamat Datang di BANKSAL Player",
                    "Nikmati streaming lossless & Hi-Res, Personal Vault pribadi, unduhan offline, dan pemutaran USB DAC bit-perfect langsung dari desktop Anda.",
                )
            },
            1 => if en {
                (
                    "Quick Appearance Setup",
                    "Choose your language, brightness mode, and surface style (Default, Neumorphism, or Brutalism). You can change everything later in Settings.",
                )
            } else {
                (
                    "Atur Tampilan Awal",
                    "Pilih bahasa, mode kecerahan, dan style permukaan (Default, Neumorphism, atau Brutalism). Semua tetap bisa diubah kapan saja di Setelan.",
                )
            },
            _ => if en {
                (
                    "Guided Pages & Updates",
                    "Tap the ? button in the top bar for quick help on any screen, and check the bell icon for server announcements such as maintenance or migration notices.",
                )
            } else {
                (
                    "Panduan & Pengumuman",
                    "Klik tombol ? di bar atas untuk panduan singkat tiap halaman, serta ikon lonceng untuk pengumuman penting dari server seperti jadwal maintenance atau migrasi.",
                )
            },
        };

        let mut extra = div().flex().flex_col().gap(px(10.0));
        if step == 1 {
            extra = extra
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(
                            hard_key("wlc-lang-id", "Bahasa Indonesia", !en, p, neu).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.set_language("id");
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            hard_key("wlc-lang-en", "English", en, p, neu).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.set_language("en");
                                    cx.notify();
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(
                            hard_key(
                                "wlc-th-dark",
                                if en { "Dark" } else { "Gelap" },
                                matches!(app.settings.theme, ThemeMode::Dark),
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_theme(ThemeMode::Dark);
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key(
                                "wlc-th-light",
                                if en { "Light" } else { "Terang" },
                                matches!(app.settings.theme, ThemeMode::Light),
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_theme(ThemeMode::Light);
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key(
                                "wlc-th-sys",
                                if en { "System" } else { "Sistem" },
                                matches!(app.settings.theme, ThemeMode::System),
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_theme(ThemeMode::System);
                                cx.notify();
                            })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.0))
                        .child(
                            hard_key(
                                "wlc-st-def",
                                "Default",
                                app.settings.ui_style.eq_ignore_ascii_case("default"),
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_ui_style("default");
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key(
                                "wlc-st-neu",
                                "Neumorphism",
                                app.settings.ui_style.eq_ignore_ascii_case("neumorphism"),
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_ui_style("neumorphism");
                                cx.notify();
                            })),
                        )
                        .child(
                            hard_key(
                                "wlc-st-bru",
                                "Brutalism",
                                app.settings.ui_style.eq_ignore_ascii_case("brutalism"),
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.set_ui_style("brutalism");
                                cx.notify();
                            })),
                        ),
                );
        }

        out.push(modal_backdrop(
            "welcome-backdrop",
            cx.listener(|this, _, _, cx| {
                this.complete_welcome(false, cx);
            }),
            surface_card(p, neu)
                .w(px(500.0))
                .p(px(26.0))
                .flex()
                .flex_col()
                .gap(px(16.0))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(font_mono())
                                .text_size(px(11.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.accent)
                                .child(format!("{} / 3", step + 1)),
                        )
                        .child(
                            hard_key(
                                "welcome-skip",
                                if en { "Skip" } else { "Lewati" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.complete_welcome(false, cx);
                            })),
                        ),
                )
                .child(
                    div()
                        .text_size(px(21.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.ink)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(px(13.5))
                        .text_color(p.soft)
                        .child(body),
                )
                .when(step == 1, |el| el.child(extra))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(4.0))
                        .child(if step > 0 {
                            secondary_btn(
                                "welcome-back",
                                if en { "Back" } else { "Kembali" },
                                false,
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.welcome_step = this.welcome_step.saturating_sub(1);
                                cx.notify();
                            }))
                            .into_any_element()
                        } else {
                            div().into_any_element()
                        })
                        .child(if step < 2 {
                            primary_btn(
                                "welcome-next",
                                if en { "Next" } else { "Lanjut" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.welcome_step = (this.welcome_step + 1).min(2);
                                cx.notify();
                            }))
                            .into_any_element()
                        } else {
                            primary_btn(
                                "welcome-start",
                                if en { "Start Tour" } else { "Mulai Panduan" },
                                p,
                                neu,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.complete_welcome(true, cx);
                            }))
                            .into_any_element()
                        }),
                )
                .into_any_element(),
        ));
    }

    out
}

fn modal_backdrop(
    id: &'static str,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    card: AnyElement,
) -> AnyElement {
    div()
        .id(id)
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .p(px(24.0))
        .occlude()
        .on_click(on_click)
        .child(card)
        .into_any_element()
}
