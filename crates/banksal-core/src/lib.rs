#[cfg(target_os = "android")]
pub(crate) mod android_aaudio;
#[cfg(target_os = "android")]
pub(crate) mod android_usb_uac;
pub mod announcements;
pub mod audio;
pub mod cache;
pub mod client;
pub mod diag_log;
pub mod eq;
#[cfg(target_os = "linux")]
pub(crate) mod linux_alsa;
pub mod local_music;
pub mod lyrics;
pub mod models;
pub mod qr;
pub mod stream_cache;
pub(crate) mod uac_descriptors;
pub mod updater;

pub use audio::{AudioEngine, AudioInput, AudioSnapshot, ChannelMode, PlaybackStatus};
pub use cache::LocalStore;
pub use client::{ApiError, BanksalClient, UploadOutcome, UploadSummary};
pub use stream_cache::{StreamCacheStats, StreamCacheStatus};
pub use models::*;
pub use qr::{encode_qr_matrix, QrMatrix};
