#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod components;
mod crash;
mod i18n;
mod icons;
mod media;
mod single_instance;
mod state;
mod theme;
mod tray;
mod updater_install;
mod views;

use std::borrow::Cow;

use gpui::{
    div, px, size, App, AppContext, Bounds, Context, Entity, Global, InteractiveElement,
    IntoElement, MouseButton, MouseMoveEvent, ParentElement, QuitMode, Render, Styled, TaskExt,
    TitlebarOptions, Window, WindowBounds, WindowDecorations, WindowOptions,
};

use crate::components::{
    render_capsule_bar, render_overlays, render_queue_drawer, render_sidebar, render_title_bar,
};
use crate::icons::BanksalAssets;
use crate::state::{ActiveInput, BanksalApp, Route};
use crate::theme::{font_sans, init_font_families};

pub struct AppHolder(pub Entity<BanksalApp>);
impl Global for AppHolder {}

pub fn open_main_window(cx: &mut App) {
    let Some(app_entity) = cx.try_global::<AppHolder>().map(|h| h.0.clone()) else {
        return;
    };
    let bounds = Bounds::centered(None, size(px(1360.0), px(840.0)), cx);
    cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(920.0), px(620.0))),
            window_decorations: Some(WindowDecorations::Client),
            titlebar: Some(TitlebarOptions {
                title: Some("BANKSAL".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            app_id: Some("banksal-player".into()),
            ..Default::default()
        },
        move |window, cx| {
            #[cfg(target_os = "windows")]
            {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                if let Ok(wh) = HasWindowHandle::window_handle(window) {
                    if let RawWindowHandle::Win32(h) = wh.as_raw() {
                        let ptr = h.hwnd.get() as *mut std::ffi::c_void;
                        app_entity.update(cx, |this, _| {
                            if let Some(ref mut media) = this.os_media {
                                media.attach_window_handle(Some(ptr));
                                this.last_media_track_id.clear();
                            }
                        });
                    }
                }
            }
            let _ = (window, cx);
            app_entity.clone()
        },
    )
    .detach_and_log_err(cx);
    cx.activate(true);
}

impl Render for BanksalApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vp = window.viewport_size();
        self.viewport_w = f32::from(vp.width).max(320.0);
        self.viewport_h = f32::from(vp.height).max(320.0);
        let p = self.palette();
        let neu = self.is_neu();
        let is_login = self.route == Route::Login;
        let show_capsule = !is_login && self.route != Route::Player && self.current_track().is_some();

        let content = match self.route {
            Route::Home => views::home::render_home(self, &p, neu, cx),
            Route::Browse => views::browse::render_browse(self, &p, neu, cx),
            Route::AlbumDetail => views::browse::render_album_detail(self, &p, neu, cx),
            Route::Collections => views::collections::render_collections(self, &p, neu, cx),
            Route::Vault => views::vault::render_vault(self, &p, neu, cx),
            Route::Offline => views::offline::render_offline(self, &p, neu, cx),
            Route::Player => views::player::render_player(self, &p, neu, cx),
            Route::Settings => views::settings::render_settings(self, &p, neu, cx),
            Route::Profile => views::profile::render_profile(self, &p, neu, cx),
            Route::Billing => views::billing::render_billing(self, &p, neu, cx),
            Route::Login => views::login::render_login(self, &p, neu, cx),
        };

        let title_bar = render_title_bar(self, &p, neu, cx);
        let sidebar = if !is_login && self.route != Route::Player {
            Some(render_sidebar(self, &p, neu, cx))
        } else {
            None
        };
        let queue_drawer = if !is_login && self.queue_drawer_open && self.route != Route::Player {
            Some(render_queue_drawer(self, &p, neu, cx))
        } else {
            None
        };
        let capsule = if show_capsule {
            Some(render_capsule_bar(self, &p, neu, cx))
        } else {
            None
        };
        let overlays = render_overlays(self, &p, neu, cx);

        let mut workspace = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .items_stretch()
            .relative();

        if let Some(sb) = sidebar {
            workspace = workspace.child(sb);
        }

        let mut center = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .relative()
            .flex()
            .flex_col();
        if !is_login {
            if let Some(banner) = views::onboarding::render_announcement_banner(self, &p, neu, cx) {
                center = center.child(banner);
            }
        }
        center = center.child(content);

        if let Some(cap) = capsule {
            center = center.child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(px(16.0))
                    .flex()
                    .justify_center()
                    .px(px(20.0))
                    .child(cap),
            );
        }

        workspace = workspace.child(center);

        if let Some(qd) = queue_drawer {
            workspace = workspace.child(qd);
        }

        let mut root = div()
            .size_full()
            .font_family(font_sans())
            .bg(p.canvas)
            .text_color(p.ink)
            .flex()
            .flex_col()
            .relative()
            // Klik di luar popup / dropdown / input teks otomatis menutup/melepas fokusnya
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    let mut changed = false;
                    if this.has_open_popup() {
                        this.close_overlays();
                        changed = true;
                    }
                    if this.active_input.is_some() {
                        this.active_input = None;
                        this.input_anchor = None;
                        this.input_dragging = false;
                        this.clear_revealed_passwords();
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                }),
            )
            // Dragging kontinu untuk slider volume, seek radial, slider Settings, scrollbar & seleksi teks
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                if this.vol_dragging {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.update_volume_from_y(ev.position.y);
                        cx.notify();
                    } else {
                        this.vol_dragging = false;
                    }
                } else if this.seek_dragging {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.update_seek_from_point(ev.position);
                        cx.notify();
                    } else {
                        this.seek_dragging = false;
                    }
                } else if this.settings_drag.is_some() {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.update_settings_drag(ev.position);
                        cx.notify();
                    } else {
                        this.settings_drag = None;
                    }
                } else if this.browse_scrollbar_dragging {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        this.update_browse_scroll_from_y(ev.position.y);
                        cx.notify();
                    } else {
                        this.browse_scrollbar_dragging = false;
                    }
                } else if this.input_dragging {
                    if ev.pressed_button == Some(MouseButton::Left) {
                        if let Some(field) = this.active_input {
                            let masked = this.is_input_masked(field);
                            if field == ActiveInput::ProfileBio {
                                this.update_multiline_pointer(
                                    field,
                                    ev.position.x,
                                    ev.position.y,
                                    window,
                                    true,
                                );
                            } else {
                                this.update_input_pointer(field, ev.position.x, masked, window, true);
                            }
                            cx.notify();
                        }
                    } else {
                        this.input_dragging = false;
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.vol_dragging = false;
                    this.seek_dragging = false;
                    if this.settings_drag.take().is_some() {
                        this.save_settings();
                    }
                    this.browse_scrollbar_dragging = false;
                    this.input_dragging = false;
                }),
            )
            .child(title_bar)
            .child(workspace);

        for ov in overlays {
            root = root.child(ov);
        }

        root
    }
}

fn main() {
    crash::install_panic_hook();
    updater_install::cleanup_stale_update_artifacts();
    let _instance_guard = match single_instance::acquire() {
        single_instance::AcquireResult::Primary(guard) => Some(guard),
        single_instance::AcquireResult::Secondary => return,
        single_instance::AcquireResult::Unavailable => None,
    };

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .init();

    gpui_platform::application()
        .with_quit_mode(QuitMode::Explicit)
        .with_assets(BanksalAssets)
        .run(|cx: &mut App| {
            // Daftarkan font fallback embedded + pilih font sistem 1:1 SvelteKit (Inter / Noto Sans + JetBrains Mono)
            let _ = cx.text_system().add_fonts(vec![
                Cow::Borrowed(include_bytes!("../assets/fonts/InstrumentSans.ttf")),
                Cow::Borrowed(include_bytes!("../assets/fonts/SplineSansMono.ttf")),
            ]);
            let installed = cx.text_system().all_font_names();
            init_font_families(&installed);

            let app_entity = cx.new(|cx| {
                let app = BanksalApp::new(cx);
                cx.observe_keystrokes(|this: &mut BanksalApp, ev, window, cx| {
                    this.handle_keystroke(ev, window, cx);
                })
                .detach();
                app
            });
            cx.set_global(AppHolder(app_entity));

            // Jika Background Playback aktif, menutup jendela tetap membiarkan audio & tray hidup!
            cx.on_window_closed(|cx, _wid| {
                if cx.windows().is_empty() {
                    let keep_bg = cx
                        .try_global::<AppHolder>()
                        .map(|h| {
                            let s = h.0.read(cx);
                            s.settings.background_playback && !s.should_quit
                        })
                        .unwrap_or(false);
                    if keep_bg {
                        if let Some(h) = cx.try_global::<AppHolder>() {
                            h.0.read(cx).persist_playback_session();
                        }
                    } else {
                        if let Some(h) = cx.try_global::<AppHolder>() {
                            let ent = h.0.clone();
                            ent.update(cx, |this, _| {
                                this.persist_playback_session();
                                this.audio.stop_and_release_sync();
                            });
                        }
                        cx.quit();
                    }
                }
            })
            .detach();

            open_main_window(cx);
        });
}
