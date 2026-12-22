use std::sync::Arc;
use std::time::Duration;

use banksal_core::PlaybackStatus;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

#[derive(Debug, Clone)]
pub enum OsMediaCmd {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    SeekToMs(u64),
    SeekByMs(i64),
}

pub struct OsMediaController {
    controls: Option<MediaControls>,
    #[cfg(target_os = "windows")]
    on_cmd: Arc<dyn Fn(OsMediaCmd) + Send + Sync>,
    #[cfg(target_os = "windows")]
    hwnd_attached: bool,
}

impl OsMediaController {
    pub fn start(on_cmd: impl Fn(OsMediaCmd) + Send + Sync + 'static) -> Self {
        let on_cmd: Arc<dyn Fn(OsMediaCmd) + Send + Sync> = Arc::new(on_cmd);
        #[cfg(target_os = "windows")]
        let controls = None;
        #[cfg(not(target_os = "windows"))]
        let controls = Self::build_controls(None, on_cmd);

        Self {
            controls,
            #[cfg(target_os = "windows")]
            on_cmd,
            #[cfg(target_os = "windows")]
            hwnd_attached: false,
        }
    }

    /// Pada Windows, SMTC membutuhkan handle jendela (`HWND`) yang valid agar aktif.
    #[cfg(target_os = "windows")]
    pub fn attach_window_handle(&mut self, hwnd: Option<*mut std::ffi::c_void>) {
        if self.hwnd_attached || hwnd.is_none() {
            return;
        }
        self.controls = Self::build_controls(hwnd, self.on_cmd.clone());
        self.hwnd_attached = self.controls.is_some();
    }

    #[cfg(not(target_os = "windows"))]
    #[allow(dead_code)]
    pub fn attach_window_handle(&mut self, _hwnd: Option<*mut std::ffi::c_void>) {}

    fn build_controls(
        hwnd: Option<*mut std::ffi::c_void>,
        on_cmd: Arc<dyn Fn(OsMediaCmd) + Send + Sync>,
    ) -> Option<MediaControls> {
        let cfg = PlatformConfig {
            dbus_name: "banksal_player_gpui",
            display_name: "BANKSAL Player",
            hwnd,
        };

        match MediaControls::new(cfg) {
            Ok(mut mc) => {
                if let Err(err) = mc.attach(move |ev: MediaControlEvent| {
                    let cmd = match ev {
                        MediaControlEvent::Play => Some(OsMediaCmd::Play),
                        MediaControlEvent::Pause => Some(OsMediaCmd::Pause),
                        MediaControlEvent::Toggle => Some(OsMediaCmd::Toggle),
                        MediaControlEvent::Next => Some(OsMediaCmd::Next),
                        MediaControlEvent::Previous => Some(OsMediaCmd::Previous),
                        MediaControlEvent::Stop => Some(OsMediaCmd::Stop),
                        MediaControlEvent::SetPosition(MediaPosition(d)) => {
                            Some(OsMediaCmd::SeekToMs(d.as_millis() as u64))
                        }
                        MediaControlEvent::SeekBy(dir, d) => {
                            let ms = d.as_millis() as i64;
                            Some(OsMediaCmd::SeekByMs(match dir {
                                SeekDirection::Forward => ms,
                                SeekDirection::Backward => -ms,
                            }))
                        }
                        _ => None,
                    };
                    if let Some(c) = cmd {
                        on_cmd(c);
                    }
                }) {
                    tracing::warn!("gagal memasang listener kontrol media OS: {err:?}");
                }
                Some(mc)
            }
            Err(err) => {
                tracing::warn!("kontrol media OS (MPRIS/SMTC) tidak tersedia: {err:?}");
                None
            }
        }
    }

    pub fn set_metadata(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        duration_ms: u64,
        cover_url: Option<&str>,
    ) {
        let Some(ref mut mc) = self.controls else {
            return;
        };
        let dur = if duration_ms > 0 {
            Some(Duration::from_millis(duration_ms))
        } else {
            None
        };
        let _ = mc.set_metadata(MediaMetadata {
            title: Some(title),
            artist: Some(artist),
            album: Some(album),
            duration: dur,
            cover_url,
        });
    }

    pub fn set_playback(&mut self, status: PlaybackStatus, position_ms: u64) {
        let Some(ref mut mc) = self.controls else {
            return;
        };
        let pos = Some(MediaPosition(Duration::from_millis(position_ms)));
        let pb = match status {
            PlaybackStatus::Playing | PlaybackStatus::Loading => {
                MediaPlayback::Playing { progress: pos }
            }
            PlaybackStatus::Paused => MediaPlayback::Paused { progress: pos },
            PlaybackStatus::Stopped | PlaybackStatus::Ended | PlaybackStatus::Error => {
                MediaPlayback::Stopped
            }
        };
        let _ = mc.set_playback(pb);
    }
}
