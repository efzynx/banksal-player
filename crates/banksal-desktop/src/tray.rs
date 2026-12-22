use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCmd {
    ToggleWindow,
    TogglePlay,
    NextTrack,
    PrevTrack,
    ToggleBackground,
    Quit,
}

#[derive(Debug, Clone)]
pub struct TraySnapshot {
    pub playing: bool,
    pub title: String,
    pub artist: String,
    pub window_visible: bool,
    pub background_playback: bool,
}

impl Default for TraySnapshot {
    fn default() -> Self {
        Self {
            playing: false,
            title: "Belum ada lagu diputar".into(),
            artist: "BANKSAL".into(),
            window_visible: true,
            background_playback: true,
        }
    }
}

/// Memuat ikon aplikasi BANKSAL 32x32 RGBA dari aset resmi `icons/32x32.png`.
fn render_logo_rgba(size: u32) -> Vec<u8> {
    const ICON_PNG: &[u8] = include_bytes!("../icons/32x32.png");
    if let Ok(img) = image::load_from_memory(ICON_PNG) {
        let rgba = if img.width() == size && img.height() == size {
            img.to_rgba8()
        } else {
            img.resize_exact(size, size, image::imageops::FilterType::Lanczos3)
                .to_rgba8()
        };
        return rgba.into_raw();
    }
    vec![0u8; (size * size * 4) as usize]
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use ksni::blocking::{Handle, TrayMethods};
    use std::sync::Mutex;

    fn rgba_to_argb(rgba: &[u8]) -> Vec<u8> {
        let mut argb = Vec::with_capacity(rgba.len());
        for px in rgba.chunks_exact(4) {
            argb.push(px[3]);
            argb.push(px[0]);
            argb.push(px[1]);
            argb.push(px[2]);
        }
        argb
    }

    struct BanksalTray {
        snap: TraySnapshot,
        icon_argb: Vec<u8>,
        emit: Arc<dyn Fn(TrayCmd) + Send + Sync>,
    }

    impl ksni::Tray for BanksalTray {
        fn id(&self) -> String {
            "banksal-player".into()
        }

        fn category(&self) -> ksni::Category {
            ksni::Category::ApplicationStatus
        }

        fn title(&self) -> String {
            if self.snap.playing {
                format!("BANKSAL - {} ({})", self.snap.title, self.snap.artist)
            } else {
                "BANKSAL Player".into()
            }
        }

        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                title: self.snap.title.clone(),
                description: format!(
                    "{} - {}",
                    self.snap.artist,
                    if self.snap.playing { "Sedang diputar" } else { "Dijeda" }
                ),
                ..Default::default()
            }
        }

        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            vec![ksni::Icon {
                width: 32,
                height: 32,
                data: self.icon_argb.clone(),
            }]
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            (self.emit)(TrayCmd::ToggleWindow);
        }

        fn secondary_activate(&mut self, _x: i32, _y: i32) {
            (self.emit)(TrayCmd::TogglePlay);
        }

        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::*;
            let status_lbl = if self.snap.artist.is_empty() {
                self.snap.title.clone()
            } else {
                format!("{} - {}", self.snap.title, self.snap.artist)
            };

            vec![
                StandardItem {
                    label: status_lbl,
                    enabled: false,
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: if self.snap.playing {
                        "Jeda".into()
                    } else {
                        "Putar".into()
                    },
                    activate: Box::new(|this: &mut Self| (this.emit)(TrayCmd::TogglePlay)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Lagu Berikutnya".into(),
                    activate: Box::new(|this: &mut Self| (this.emit)(TrayCmd::NextTrack)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "Lagu Sebelumnya".into(),
                    activate: Box::new(|this: &mut Self| (this.emit)(TrayCmd::PrevTrack)),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: if self.snap.window_visible {
                        "Sembunyikan ke Taskbar".into()
                    } else {
                        "Tampilkan BANKSAL".into()
                    },
                    activate: Box::new(|this: &mut Self| (this.emit)(TrayCmd::ToggleWindow)),
                    ..Default::default()
                }
                .into(),
                CheckmarkItem {
                    label: "Putar di Latar Belakang".into(),
                    checked: self.snap.background_playback,
                    activate: Box::new(|this: &mut Self| (this.emit)(TrayCmd::ToggleBackground)),
                    ..Default::default()
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: "Keluar".into(),
                    activate: Box::new(|this: &mut Self| (this.emit)(TrayCmd::Quit)),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    pub struct TrayController {
        handle: Arc<Mutex<Option<Handle<BanksalTray>>>>,
    }

    impl TrayController {
        pub fn spawn(
            _app: tauri::AppHandle,
            _rt: &tokio::runtime::Runtime,
            initial: TraySnapshot,
            on_cmd: impl Fn(TrayCmd) + Send + Sync + 'static,
        ) -> Self {
            let handle_slot: Arc<Mutex<Option<Handle<BanksalTray>>>> = Arc::new(Mutex::new(None));
            let slot_clone = handle_slot.clone();
            let icon_argb = rgba_to_argb(&render_logo_rgba(32));
            let tray = BanksalTray {
                snap: initial,
                icon_argb,
                emit: Arc::new(on_cmd),
            };
            std::thread::Builder::new()
                .name("banksal-tray".into())
                .spawn(move || match tray.assume_sni_available(true).spawn() {
                    Ok(h) => {
                        if let Ok(mut guard) = slot_clone.lock() {
                            *guard = Some(h);
                        }
                    }
                    Err(err) => {
                        tracing::warn!("system tray StatusNotifierItem tidak tersedia: {err}");
                    }
                })
                .ok();
            Self {
                handle: handle_slot,
            }
        }

        pub fn update(&self, _rt: &tokio::runtime::Runtime, snap: TraySnapshot) {
            let h = self.handle.lock().ok().and_then(|g| g.clone());
            if let Some(handle) = h {
                std::thread::spawn(move || {
                    let _ = handle.update(move |tray: &mut BanksalTray| {
                        tray.snap = snap;
                    });
                });
            }
        }
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod platform {
    use super::*;
    use std::cell::RefCell;
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    struct WinTrayInner {
        _tray: Option<TrayIcon>,
        status_item: MenuItem,
        play_item: MenuItem,
        win_item: MenuItem,
        bg_item: CheckMenuItem,
    }

    impl WinTrayInner {
        fn build(
            initial: TraySnapshot,
            on_cmd: impl Fn(TrayCmd) + Send + Sync + 'static,
        ) -> Self {
            let emit = Arc::new(on_cmd);
            let menu = Menu::new();
            let status_item = MenuItem::with_id(
                MenuId::new("status"),
                format!("{} — {}", initial.title, initial.artist),
                false,
                None,
            );
            let play_item = MenuItem::with_id(
                MenuId::new("play"),
                if initial.playing { "Jeda" } else { "Putar" },
                true,
                None,
            );
            let next_item = MenuItem::with_id(MenuId::new("next"), "Lagu Berikutnya", true, None);
            let prev_item = MenuItem::with_id(MenuId::new("prev"), "Lagu Sebelumnya", true, None);
            let win_item = MenuItem::with_id(
                MenuId::new("toggle_win"),
                if initial.window_visible {
                    "Sembunyikan ke Taskbar"
                } else {
                    "Tampilkan BANKSAL"
                },
                true,
                None,
            );
            let bg_item = CheckMenuItem::with_id(
                MenuId::new("toggle_bg"),
                "Putar di Latar Belakang",
                true,
                initial.background_playback,
                None,
            );
            let quit_item = MenuItem::with_id(MenuId::new("quit"), "Keluar", true, None);

            let _ = menu.append(&status_item);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&play_item);
            let _ = menu.append(&next_item);
            let _ = menu.append(&prev_item);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&win_item);
            let _ = menu.append(&bg_item);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&quit_item);

            let emit_menu = emit.clone();
            MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
                match ev.id.0.as_str() {
                    "play" => emit_menu(TrayCmd::TogglePlay),
                    "next" => emit_menu(TrayCmd::NextTrack),
                    "prev" => emit_menu(TrayCmd::PrevTrack),
                    "toggle_win" => emit_menu(TrayCmd::ToggleWindow),
                    "toggle_bg" => emit_menu(TrayCmd::ToggleBackground),
                    "quit" => emit_menu(TrayCmd::Quit),
                    _ => {}
                }
            }));

            let emit_click = emit.clone();
            TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = ev
                {
                    emit_click(TrayCmd::ToggleWindow);
                }
            }));

            let tray = Icon::from_rgba(render_logo_rgba(32), 32, 32)
                .ok()
                .and_then(|ic| {
                    TrayIconBuilder::new()
                        .with_menu(Box::new(menu))
                        .with_tooltip("BANKSAL Player")
                        .with_icon(ic)
                        .build()
                        .ok()
                });

            Self {
                _tray: tray,
                status_item,
                play_item,
                win_item,
                bg_item,
            }
        }

        fn apply(&self, snap: TraySnapshot) {
            self.status_item
                .set_text(format!("{} — {}", snap.title, snap.artist));
            self.play_item
                .set_text(if snap.playing { "Jeda" } else { "Putar" });
            self.win_item.set_text(if snap.window_visible {
                "Sembunyikan ke Taskbar"
            } else {
                "Tampilkan BANKSAL"
            });
            self.bg_item.set_checked(snap.background_playback);
            if let Some(ref t) = self._tray {
                let _ = t.set_tooltip(Some(format!(
                    "BANKSAL — {} · {}",
                    snap.title, snap.artist
                )));
            }
        }
    }

    thread_local! {
        // TrayIcon & muda MenuItem contain Rc<RefCell<...>> and must stay on the UI main thread.
        static MAIN_THREAD_TRAY: RefCell<Option<WinTrayInner>> = const { RefCell::new(None) };
    }

    pub struct TrayController {
        app: tauri::AppHandle,
    }

    impl TrayController {
        pub fn spawn(
            app: tauri::AppHandle,
            _rt: &tokio::runtime::Runtime,
            initial: TraySnapshot,
            on_cmd: impl Fn(TrayCmd) + Send + Sync + 'static,
        ) -> Self {
            let init_app = app.clone();
            let _ = init_app.run_on_main_thread(move || {
                let inner = WinTrayInner::build(initial, on_cmd);
                MAIN_THREAD_TRAY.with(|slot| {
                    *slot.borrow_mut() = Some(inner);
                });
            });
            Self { app }
        }

        pub fn update(&self, _rt: &tokio::runtime::Runtime, snap: TraySnapshot) {
            let _ = self.app.run_on_main_thread(move || {
                MAIN_THREAD_TRAY.with(|slot| {
                    if let Some(ref inner) = *slot.borrow() {
                        inner.apply(snap);
                    }
                });
            });
        }
    }
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
mod platform {
    use super::*;
    pub struct TrayController;
    impl TrayController {
        pub fn spawn(
            _app: tauri::AppHandle,
            _rt: &tokio::runtime::Runtime,
            _initial: TraySnapshot,
            _on_cmd: impl Fn(TrayCmd) + Send + Sync + 'static,
        ) -> Self {
            Self
        }
        pub fn update(&self, _rt: &tokio::runtime::Runtime, _snap: TraySnapshot) {}
    }
}

pub use platform::TrayController;
