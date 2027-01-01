package id.banksal.player.ui.theme

import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import java.util.Locale

@Immutable
interface BanksalStrings {
    val isIndonesian: Boolean
    // Dock & Header
    val navHome: String
    val navBrowse: String
    val navOffline: String
    val navSettings: String
    val songsCount: (Int) -> String
    val albumsCount: (Int) -> String
    val savedTracksCount: (Int) -> String
    val toggleThemeDesc: String
    val refreshDesc: String
    val backDesc: String
    val closeDesc: String

    // Login
    val loginSubtitle: String
    val loginPasswordTab: String
    val loginTokenTab: String
    val loginServerUrl: String
    val loginUsername: String
    val loginPassword: String
    val loginSubmit: String
    val loginConnecting: String
    val loginTokenLabel: String
    val loginTokenHint: String
    val loginUseToken: String
    val loginVerifyingToken: String
    val loginFooter: String

    // Browse
    val searchPlaceholder: String
    val tabTracks: String
    val tabArtists: String
    val tabAlbums: String
    val scopeAllShort: String
    val scopeLocalShort: String
    val scopeGlobalShort: String
    val scopeVaultShort: String
    val scopeCollectionsShort: String
    val playlistsLabel: String
    val favoritesLabel: String
    val manageCollectionsTitle: String
    val manageCollectionsSubtitle: String
    val selectAllLabel: String
    val clearSelectionLabel: String
    val removeSelectedLabel: (Int) -> String
    val scopeAllFull: String
    val scopeLocalFull: String
    val scopeGlobalFull: String
    val scopeVaultFull: String
    val scopePublicVaultFull: String
    val ownerLabel: String
    val publicVaultCreditLabel: (String) -> String
    val emptyLocalBrowse: String
    val emptyVaultBrowse: String
    val emptyTracksBrowse: String
    val emptyArtistsBrowse: String
    val emptyAlbumsBrowse: String
    val playAllDesc: String
    val shuffleAllDesc: String
    val playDesc: String
    val favoriteDesc: String
    val saveOfflineDesc: String
    val sortDefaultLabel: String
    val sortRecentAddedLabel: String
    val sortTitleAzLabel: String
    val sortArtistAzLabel: String
    val sortYearDescLabel: String
    val sortQualityDescLabel: String
    val losslessFilterLabel: String
    val hiResFilterLabel: String
    val searchHistoryTitle: String
    val clearSearchHistoryLabel: String

    // Now Playing, Queue, Lyrics & Audio Pipeline
    val noTrackYet: String
    val pickTrackHint: String
    val playbackQueueTitle: String
    val tracksInQueue: (Int) -> String
    val queueEmpty: String
    val lyricsTitle: String
    val lyricsSourcePrefix: (String) -> String
    val lyricsNotAvailable: String
    val lyricsSearching: String
    val pipelineSource: String
    val pipelineBitrate: String
    val pipelineOutputHal: String
    val pipelineResampling: String
    val pipelineOsMixer: String
    val pipelineVolume: String
    val pipelineBuffer: String
    val pipelineNoResampling: (String) -> String
    val pipelineActiveResampling: (String, String) -> String
    val openAudioSettingsBtn: String
    val bitPerfectUsbDirect: String
    val bitPerfectExclusive: String
    val sharedMode: String
    val activeOutputPrefix: String

    // Offline
    val offlineCacheLabel: (Int) -> String
    val saveThisTrack: String
    val removeThisTrack: String
    val clearAllBtn: String
    val offlineEmptyTitle: String
    val offlineEmptySubtitle: String
    val clearCacheDialogTitle: String
    val clearCacheDialogBody: (Int, String) -> String
    val deleteAllConfirm: String
    val cancelBtn: String

    // Settings Root & Subpages
    val settingsAudioTitle: String
    val settingsAudioSub: String
    val settingsPipelineTitle: String
    val settingsLocalTitle: String
    val settingsAppearanceTitle: String
    val settingsAppearanceSub: String
    val settingsPlaybackTitle: String
    val settingsPlaybackSub: String
    val settingsAboutTitle: String
    val settingsAboutSub: String
    val vaultQuotaLabel: String
    val logoutDesc: String
    val notLoggedIn: String
    val disabledLabel: String
    val offBadge: String
    val usbReadyBadge: String

    // Settings -> Audio
    val audioModeHeading: String
    val exclusiveBitPerfectTitle: String
    val exclusiveBitPerfectSub: String
    val appVolumeTitle: String
    val appVolumeSub: String
    val gaplessTitle: String
    val gaplessSub: String
    val rememberPositionTitle: String
    val rememberPositionSub: String
    val streamCacheTitle: String
    val streamCacheSub: String
    val streamBufferLabel: String
    val streamCacheLimitLabel: String
    val streamCacheEnabledTitle: String
    val streamCacheEnabledSub: String
    val streamCacheUsedLabel: (Int, String) -> String
    val streamClearCacheBtn: String
    val crashTitle: String
    val crashSub: String
    val crashToggleTitle: String
    val crashToggleSub: String
    val crashShareBtn: String
    val crashClearBtn: String
    val crashNoLog: String
    val shareTrackDesc: String
    val shareTrackFooter: String
    val shareM3uDesc: String
    val shareM3uChooser: String
    val shareCrashSubject: String
    val notifChannelName: String
    val notifPrevious: String
    val notifNext: String
    val notifStop: String
    val notifPlay: String
    val notifPause: String
    val streamCacheClearedMsg: String
    val streamBufferValueLabel: (Int) -> String
    val localMusicDisabledStatus: String
    val localScanPermissionStatus: String
    val localScanScanningStatus: String
    val localScanEmptyMinStatus: (Int) -> String
    val localScanEmptyStatus: String
    val localScanFoundMinStatus: (Int, Int) -> String
    val localScanFoundAllStatus: (Int) -> String
    val localScanFailedStatus: (String) -> String
    val folderUnmappableStatus: String
    val metaLyricsSynced: String
    val metaLyricsAvailable: String
    val metaLyricsAuto: String
    val singleNoAlbumLabel: String
    val bufferingLabel: String
    val outputDevicesHeading: String
    val scanBtn: String
    val noDacDetected: String
    val advancedAudioHeading: String
    val pcmFormatLabel: String
    val perfModeLabel: String
    val channelModeLabel: String
    val bufferSizeLabel: String
    val replayGainLabel: String
    val replayGainOff: String
    val perfBalanced: String
    val perfPowerSaving: String

    // Settings -> Pipeline
    val liveDiagnosticsTitle: String
    val openAudioDacSettingsBtn: String

    // Settings -> Local Music
    val localMusicSwitchTitle: String
    val localMusicSwitchSub: String
    val folderSourceLabel: String
    val folderAutoOption: String
    val folderCustomOption: String
    val pickFolderAndroidBtn: String
    val folderPathLabel: String
    val skipShortTitle: String
    val skipShortSub: String
    val minDurationLabel: String
    val secsUnit: String
    val scanLocalNowBtn: String

    // Settings -> Appearance & Language & Lyrics
    val appThemeLabel: String
    val themeAuto: String
    val themeDark: String
    val themeLight: String
    val themeAutoHint: String
    val appLanguageLabel: String
    val langSystem: String
    val langIndonesian: String
    val langEnglish: String
    val langHint: String
    val autoLyricsTitle: String
    val autoLyricsSub: String
    val depthAuraTitle: String
    val depthAuraSub: String
    val colorSchemeLabel: String
    val uiStyleLabel: String
    val uiStyleHint: String
    val coverGlowTitle: String
    val coverGlowSub: String
    val reduceMotionTitle: String
    val reduceMotionSub: String

    // Settings -> Playback & Cache & Background Permission
    val playbackControlHeading: String
    val playbackControlSub: String
    val pauseBtn: String
    val playBtn: String
    val stopAndReleaseBtn: String
    val clearEntireCacheBtn: String
    val backgroundPermHeading: String
    val backgroundPermSub: String
    val backgroundPermGranted: String
    val backgroundPermRestricted: String
    val backgroundPermRequestBtn: String

    // Track Metadata Inspector & Swipe Actions
    val inspectMetadataTitle: String
    val swipeInspectLabel: String
    val swipePlayNextLabel: String
    val swipeFavoriteLabel: String
    val swipeOfflineLabel: String
    val queuedNextToast: (String) -> String
    val metaTitle: String
    val metaArtist: String
    val metaAlbum: String
    val metaAlbumArtist: String
    val metaTrackDisc: String
    val metaYear: String
    val metaDuration: String
    val metaQuality: String
    val metaCodec: String
    val metaSampleRate: String
    val metaBitrate: String
    val metaChannels: String
    val metaFileSize: String
    val metaSource: String
    val metaLyrics: String
    val metaLocalPath: String
    val metaTrackId: String

    // Settings -> About
    val aboutVersionLine: (String) -> String
    val aboutUiLayer: String
    val aboutAudioEngine: String
    val aboutBitPerfect: String
    val aboutBackground: String
    val aboutStorage: String

    // Profil, Vault Manager & Gate Unduhan
    val profileTitle: String
    val editProfileTitle: String
    val editProfileMenu: String
    val billingPlansMenu: String
    val billingSubtitle: String
    val billingMonthly: String
    val billingYearly: String
    val billingDisabledMsg: String
    val billingCurrentTier: String
    val billingOwnerUnlimited: String
    val billingAssignedByAdmin: String
    val billingGraceUntil: String
    val billingActiveUntil: String
    val billingActiveOrderBanner: String
    val billingViewActiveOrder: String
    val billingChoosePlan: String
    val billingRenewPlan: String
    val billingUpgradeTo: String
    val billingDowngradeBlocked: String
    val billingDonationTitle: String
    val billingSendDonation: String
    val billingByoTitle: String
    val billingByoBadge: String
    val billingByoSubtitle: String
    val billingByoUnlock: String
    val billingByoKeepForever: String
    val billingByoUnlocked: String
    val billingByoPaidSubtitle: String
    val billingByoTierHint: String
    val billingByoPermanentHint: String
    val billingByoStatusUnknown: String
    val billingByoRetryStatus: String
    val billingPaymentMethod: String
    val billingNoChannels: String
    val billingRetry: String
    val billingPhoneRequired: String
    val billingPhoneOptional: String
    val billingBack: String
    val billingPayNow: String
    val billingTotalPayExact: String
    val billingBaseAmount: String
    val billingUniqueCode: String
    val billingUniqueCodeHint: String
    val billingMerchant: String
    val billingExpiresIn: String
    val billingStatus: String
    val billingCopyAmount: String
    val billingAmountCopied: String
    val billingQrUnavailable: String
    val billingSaveQris: String
    val billingQrisSaved: String
    val billingQrisSavedAppFolder: (String) -> String
    val billingQrisSaveFailed: String
    val billingPayerNoteLabel: String
    val billingPayerNoteHint: String
    val billingConfirmPaid: String
    val billingCancelTx: String
    val billingCancelConfirmTitle: String
    val billingCancelConfirmMsg: String
    val billingCancelConfirmYes: String
    val billingCancelConfirmNo: String
    val billingAwaitingTitle: String
    val billingAwaitingDesc: String
    val billingCheckStatus: String
    val billingChangeMethod: String
    val billingOpenEwallet: String
    val billingOpenPaymentPage: String
    val billingDirectUnavailable: String
    val billingPaidTitle: String
    val billingPaidHeadline: String
    val billingPaidSubtitle: String
    val billingDone: String
    val billingAmount: String
    val billingActiveRange: String
    val billingStatusCreating: String
    val billingStatusPending: String
    val billingStatusAwaiting: String
    val billingStatusPaid: String
    val billingStatusExpired: String
    val billingStatusFailed: String
    val billingStatusCancelled: String
    val listeningStatsTitle: String
    val vaultStorageTitle: String
    val accountsTitle: String
    val profileDisplayLabel: String
    val profileEmailLabel: String
    val profileBioLabel: String
    val profileSaveBtn: String
    val profileSaving: String
    val profileSavedMsg: String
    val profileDisplayRequiredMsg: String
    val profileEmailInvalidMsg: String
    val profileAvatarChange: String
    val profileAvatarDelete: String
    val profileAvatarBusy: String
    val profileAvatarUpdatedMsg: String
    val profileAvatarDeletedMsg: String
    val passwordSectionTitle: String
    val passwordSectionSub: String
    val passwordCurrentLabel: String
    val passwordNewLabel: String
    val passwordConfirmLabel: String
    val passwordChangeBtn: String
    val credentialsUpdating: String
    val passwordChangedMsg: String
    val passwordMinMsg: String
    val passwordMismatchMsg: String
    val passwordCurrentRequiredMsg: String
    val emailVerifiedBadge: String
    val emailUnverifiedBadge: String
    val emailPendingBadge: String
    val emailSendCodeBtn: String
    val emailResendCodeBtn: String
    val emailVerifyBtn: String
    val emailCancelBtn: String
    val emailOtpHint: String
    val emailReauthHint: String
    val pwOtpLabel: String
    val pwSendCodeBtn: String
    val forgotPasswordLink: String
    val resetPasswordTitle: String
    val usernameLabel: String
    val usernameHint: String
    val usernameSaveBtn: String
    val usernameChecking: String
    val usernameAvailable: String
    val usernameTaken: String
    val usernameInvalid: String
    val resetSendCodeBtn: String
    val resetConfirmBtn: String
    val resetBackToLoginBtn: String
    val resetNeutralSentMsg: String
    val resetSuccessMsg: String
    val otpCodePlaceholder: String
    val tierLabelFree: String
    val tierLabelPro: String
    val tierLabelPremium: String
    val badgeOwner: String
    val badgeYou: String
    val uploadQueueTitle: String
    val uploadDropzoneBtn: String
    val vaultManagerTitle: String
    val vaultManagerSub: String
    val vaultSelectAll: String
    val vaultSelectedCount: (Int) -> String
    val vaultVisibilityLabel: String
    val vaultVisibilityPrivate: String
    val vaultVisibilityPublicStream: String
    val vaultVisibilityPublicDownload: String
    val vaultVisibilityPrivateShort: String
    val vaultVisibilityPublicStreamShort: String
    val vaultVisibilityPublicDownloadShort: String
    val vaultByoStreamOnlyNote: String
    val vaultPublicDownloadConfirmTitle: String
    val vaultPublicDownloadConfirmBody: (Int) -> String
    val vaultPublicDownloadConfirmBtn: String
    val vaultApplyBtn: String
    val vaultClearSelection: String
    val vaultDeleteSelectedBtn: String
    val vaultDeleteConfirmTitle: String
    val vaultDeleteConfirmBody: (Int) -> String
    val vaultDeleteConfirmBtn: String
    val vaultEmptyState: String
    val vaultFolderSummary: (Int, Int) -> String
    val vaultTrackCount: (Int) -> String
    val vaultVisibilityUpdated: (Int, String) -> String
    val vaultTracksDeleted: (Int) -> String
    val vaultDeleteBusy: String
    val vaultVisibilityBusy: String
    val vaultUploadNote: String
    val downloadStreamOnlyMsg: String
    val downloadNotAllowedMsg: String
    val dlOwnerStreamOnlyShort: String
    val dlTierUpgradeShort: String
    val downloadSkippedBatchMsg: (Int) -> String
    val saveOfflineDisabledDesc: String
    val saveAllOfflineDesc: String
    val removeFromPlaylistDesc: String
    val castOrDownloadNotAllowedLabel: String
    val editMetadataBtn: String
    val vaultAlbumArtistLabel: String
    val vaultAlbumArtistHint: String
    val deleteVaultBtn: String
    val playTrackDesc: String
    val profileSaveFailedMsg: String
    val avatarUpdateFailedMsg: String
    val passwordChangeFailedMsg: String
    val vaultActionFailedMsg: String
}

val IndonesianStrings = object : BanksalStrings {
    override val isIndonesian: Boolean = true
    override val navHome: String = "Beranda"
    override val navBrowse: String = "Jelajah"
    override val navOffline: String = "Offline"
    override val navSettings: String = "Setelan"
    override val songsCount: (Int) -> String = { "$it lagu" }
    override val albumsCount: (Int) -> String = { "$it album" }
    override val savedTracksCount: (Int) -> String = { "$it unduhan offline" }
    override val toggleThemeDesc: String = "Ganti tema"
    override val refreshDesc: String = "Muat ulang"
    override val backDesc: String = "Kembali"
    override val closeDesc: String = "Tutup"

    override val loginSubtitle: String = "Pemutar Lossless Native"
    override val loginPasswordTab: String = "Kata Sandi"
    override val loginTokenTab: String = "Token API"
    override val loginServerUrl: String = "URL Server BANKSAL"
    override val loginUsername: String = "Username"
    override val loginPassword: String = "Kata Sandi"
    override val loginSubmit: String = "Masuk ke BANKSAL"
    override val loginConnecting: String = "Menghubungkan..."
    override val loginTokenLabel: String = "Bearer Token (bks_pat_...)"
    override val loginTokenHint: String = "Buat token di Panel Admin → Profil → Token API, atau masuk sekali dengan kata sandi untuk menerbitkannya otomatis."
    override val loginUseToken: String = "Gunakan Token"
    override val loginVerifyingToken: String = "Memeriksa token..."
    override val loginFooter: String = "Hi-Res Lossless · FLAC / ALAC · Bit-Perfect USB DAC"

    override val searchPlaceholder: String = "Cari lagu, artis, atau album..."
    override val tabTracks: String = "Lagu"
    override val tabArtists: String = "Artis"
    override val tabAlbums: String = "Album"
    override val scopeAllShort: String = "Semua"
    override val scopeLocalShort: String = "Lokal"
    override val scopeGlobalShort: String = "Global"
    override val scopeVaultShort: String = "Vault"
    override val scopeCollectionsShort: String = "Koleksi"
    override val playlistsLabel: String = "Playlist"
    override val favoritesLabel: String = "Favorit"
    override val manageCollectionsTitle: String = "Kelola Koleksi"
    override val manageCollectionsSubtitle: String = "Kelola playlist, favorit, dan hapus banyak lagu"
    override val selectAllLabel: String = "Pilih semua"
    override val clearSelectionLabel: String = "Batal pilih"
    override val removeSelectedLabel: (Int) -> String = { n -> if (n > 0) "Hapus ($n)" else "Hapus terpilih" }
    override val scopeAllFull: String = "Semua Sumber"
    override val scopeLocalFull: String = "Musik Lokal"
    override val scopeGlobalFull: String = "Katalog Global"
    override val scopeVaultFull: String = "Vault Pribadi"
    override val scopePublicVaultFull: String = "Vault Publik"
    override val ownerLabel: String = "Pemilik"
    override val publicVaultCreditLabel: (String) -> String = { credit -> "Vault publik · $credit" }
    override val emptyLocalBrowse: String = "Belum ada musik lokal terdeteksi. Buka Setelan → Musik Lokal untuk memilih folder & memindai."
    override val emptyVaultBrowse: String = "Belum ada lagu di Vault Pribadi. Unggah dari Profil → Penyimpanan Vault."
    override val emptyTracksBrowse: String = "Belum ada lagu pada filter ini."
    override val emptyArtistsBrowse: String = "Belum ada artis pada filter ini."
    override val emptyAlbumsBrowse: String = "Belum ada album pada filter ini."
    override val playAllDesc: String = "Putar semua"
    override val shuffleAllDesc: String = "Putar acak"
    override val playDesc: String = "Putar"
    override val favoriteDesc: String = "Favorit"
    override val saveOfflineDesc: String = "Simpan offline"
    override val sortDefaultLabel: String = "Bawaan"
    override val sortRecentAddedLabel: String = "Baru Ditambahkan"
    override val sortTitleAzLabel: String = "Judul A–Z"
    override val sortArtistAzLabel: String = "Artis A–Z"
    override val sortYearDescLabel: String = "Tahun Terbaru"
    override val sortQualityDescLabel: String = "Hi-Res Tertinggi"
    override val losslessFilterLabel: String = "Lossless"
    override val hiResFilterLabel: String = "Hi-Res Lossless"
    override val searchHistoryTitle: String = "Riwayat"
    override val clearSearchHistoryLabel: String = "Hapus"

    override val noTrackYet: String = "Belum ada lagu"
    override val pickTrackHint: String = "Pilih lagu dari Jelajah atau Offline"
    override val playbackQueueTitle: String = "Antrean Pemutaran"
    override val tracksInQueue: (Int) -> String = { "$it lagu dalam antrean" }
    override val queueEmpty: String = "Antrean masih kosong."
    override val lyricsTitle: String = "Lirik"
    override val lyricsSourcePrefix: (String) -> String = { "Sumber: $it" }
    override val lyricsNotAvailable: String = "Lirik belum tersedia untuk lagu ini"
    override val lyricsSearching: String = "Mencari lirik otomatis..."
    override val pipelineSource: String = "Sumber"
    override val pipelineBitrate: String = "Bitrate PCM"
    override val pipelineOutputHal: String = "Output HAL"
    override val pipelineResampling: String = "Resampling"
    override val pipelineOsMixer: String = "Mixer OS"
    override val pipelineVolume: String = "Volume"
    override val pipelineBuffer: String = "Buffer"
    override val pipelineNoResampling: (String) -> String = { "Tidak (1:1 Native $it)" }
    override val pipelineActiveResampling: (String, String) -> String = { from, to -> "Aktif ($from → $to)" }
    override val openAudioSettingsBtn: String = "Atur Audio & USB DAC"
    override val bitPerfectUsbDirect: String = "Bit-Perfect USB Direct"
    override val bitPerfectExclusive: String = "Bit-Perfect Exclusive"
    override val sharedMode: String = "Shared"
    override val activeOutputPrefix: String = "Output aktif:"

    override val offlineCacheLabel: (Int) -> String = { "Unduhan FLAC Offline ($it lagu)" }
    override val saveThisTrack: String = "Simpan lagu ini"
    override val removeThisTrack: String = "Hapus lagu ini"
    override val clearAllBtn: String = "Kosongkan"
    override val offlineEmptyTitle: String = "Belum ada unduhan offline"
    override val offlineEmptySubtitle: String = "Buka menu aksi di lagu atau pemutar untuk mengunduh FLAC untuk didengarkan offline."
    override val clearCacheDialogTitle: String = "Hapus Semua Unduhan Offline?"
    override val clearCacheDialogBody: (Int, String) -> String = { count, size -> "Seluruh $count file FLAC ($size) akan dihapus dari penyimpanan perangkat." }
    override val deleteAllConfirm: String = "Hapus Semua"
    override val cancelBtn: String = "Batal"

    override val settingsAudioTitle: String = "Audio & USB DAC"
    override val settingsAudioSub: String = "Bit-Perfect USB Direct, PCM, buffer, ReplayGain"
    override val settingsPipelineTitle: String = "Audio Pipeline"
    override val settingsLocalTitle: String = "Musik Lokal"
    override val settingsAppearanceTitle: String = "Tampilan, Bahasa & Lirik"
    override val settingsAppearanceSub: String = "Tema adaptif, bahasa Indonesia/English, lirik otomatis"
    override val settingsPlaybackTitle: String = "Pemutaran & Unduhan"
    override val settingsPlaybackSub: String = "Kontrol darurat, lepas USB DAC, unduhan offline"
    override val settingsAboutTitle: String = "Tentang BANKSAL"
    override val settingsAboutSub: String = "Native Kotlin Compose + Rust Core Audio Engine"
    override val vaultQuotaLabel: String = "Kuota Vault"
    override val logoutDesc: String = "Keluar akun"
    override val notLoggedIn: String = "Belum masuk"
    override val disabledLabel: String = "Dinonaktifkan"
    override val offBadge: String = "Mati"
    override val usbReadyBadge: String = "USB Siap"

    override val audioModeHeading: String = "Mode Bit-Perfect & Output"
    override val exclusiveBitPerfectTitle: String = "Exclusive Bit-Perfect"
    override val exclusiveBitPerfectSub: String = "Bypass AudioFlinger Android langsung ke USB-OTG DAC (UAC1/UAC2) atau AAudio MMAP Exclusive. Mematikan otomatis melepas DAC kembali ke OS."
    override val appVolumeTitle: String = "Kontrol Volume Aplikasi"
    override val appVolumeSub: String = "Aktifkan bila USB DAC tidak memiliki tombol/knob volume fisik saat Bit-Perfect aktif."
    override val gaplessTitle: String = "Gapless playback"
    override val gaplessSub: String = "Transisi antar lagu tanpa jeda sunyi."
    override val rememberPositionTitle: String = "Ingat posisi terakhir lagu"
    override val rememberPositionSub: String = "Lanjutkan lagu dari posisi terakhir saat diputar kembali."
    override val streamCacheTitle: String = "Buffer & Cache Streaming"
    override val streamCacheSub: String = "Unduh beberapa detik ke depan lebih cepat dan simpan potongannya sementara agar seek mundur/maju tidak memakai kuota lagi."
    override val streamBufferLabel: String = "Buffer ke depan"
    override val streamCacheLimitLabel: String = "Batas cache sementara"
    override val streamCacheEnabledTitle: String = "Aktifkan cache streaming"
    override val streamCacheEnabledSub: String = "Simpan hasil unduhan streaming sebagai cache sementara (tidak menyentuh file offline)."
    override val streamCacheUsedLabel: (Int, String) -> String = { entries, size -> "Cache terpakai: $size • $entries lagu" }
    override val streamClearCacheBtn: String = "Bersihkan cache streaming"
    override val crashTitle: String = "Laporan Crash (Opsional)"
    override val crashSub: String = "Log crash disimpan lokal dan tidak pernah dikirim otomatis. Aktifkan untuk membantu diagnosis; bagikan manual bila diperlukan."
    override val crashToggleTitle: String = "Simpan log crash lokal"
    override val crashToggleSub: String = "Catat stack trace bila aplikasi crash (nonaktif secara default)."
    override val crashShareBtn: String = "Bagikan log crash terakhir"
    override val crashClearBtn: String = "Hapus log crash"
    override val crashNoLog: String = "Belum ada log crash tersimpan."
    override val shareTrackDesc: String = "Bagikan lagu"
    override val shareTrackFooter: String = "\nDiarahkan dengan BANKSAL Player"
    override val shareM3uDesc: String = "Bagikan playlist M3U"
    override val shareM3uChooser: String = "Bagikan playlist (M3U)"
    override val shareCrashSubject: String = "Log crash BANKSAL Player"
    override val notifChannelName: String = "Pemutaran Musik BANKSAL"
    override val notifPrevious: String = "Sebelumnya"
    override val notifNext: String = "Berikutnya"
    override val notifStop: String = "Hentikan"
    override val notifPlay: String = "Putar"
    override val notifPause: String = "Jeda"
    override val streamCacheClearedMsg: String = "Cache streaming dibersihkan."
    override val streamBufferValueLabel: (Int) -> String = { secs -> "Buffer ke depan: $secs detik" }
    override val localMusicDisabledStatus: String = "Musik lokal dinonaktifkan."
    override val localScanPermissionStatus: String = "Izin penyimpanan audio diperlukan sebelum memindai musik lokal."
    override val localScanScanningStatus: String = "Memindai file musik lokal..."
    override val localScanEmptyMinStatus: (Int) -> String = { minSecs -> "Tidak ada file audio ≥ $minSecs detik pada folder terpilih." }
    override val localScanEmptyStatus: String = "Tidak ada file audio ditemukan pada folder terpilih."
    override val localScanFoundMinStatus: (Int, Int) -> String = { count, minSecs -> "$count lagu lokal ditemukan (filter < $minSecs dtk aktif)." }
    override val localScanFoundAllStatus: (Int) -> String = { count -> "$count lagu lokal ditemukan (semua durasi)." }
    override val localScanFailedStatus: (String) -> String = { msg -> "Gagal memindai: $msg" }
    override val folderUnmappableStatus: String = "Folder tidak dapat dipetakan ke penyimpanan lokal."
    override val metaLyricsSynced: String = "Tersinkron (LRC)"
    override val metaLyricsAvailable: String = "Tersedia"
    override val metaLyricsAuto: String = "Otomatis Online"
    override val singleNoAlbumLabel: String = "Single / Tanpa Album"
    override val bufferingLabel: String = "Memuat buffer..."
    override val outputDevicesHeading: String = "Perangkat Output & USB DAC"
    override val scanBtn: String = "Pindai"
    override val noDacDetected: String = "Belum ada perangkat DAC terdeteksi. Hubungkan USB DAC lalu tekan Pindai."
    override val advancedAudioHeading: String = "Teknikalitas Audio Lanjutan"
    override val pcmFormatLabel: String = "Format PCM Android"
    override val perfModeLabel: String = "Mode Performa AAudio"
    override val channelModeLabel: String = "Mode Channel"
    override val bufferSizeLabel: String = "Ukuran Buffer"
    override val replayGainLabel: String = "ReplayGain"
    override val replayGainOff: String = "Mati"
    override val perfBalanced: String = "Seimbang"
    override val perfPowerSaving: String = "Hemat"

    override val liveDiagnosticsTitle: String = "Diagnostik Audio Live"
    override val openAudioDacSettingsBtn: String = "Buka Pengaturan Audio & USB DAC"

    override val localMusicSwitchTitle: String = "Baca Musik Lokal"
    override val localMusicSwitchSub: String = "Pindai FLAC, WAV, ALAC, M4A, MP3, Opus, OGG dari penyimpanan perangkat lengkap dengan cover & lirik .lrc."
    override val folderSourceLabel: String = "Sumber Folder"
    override val folderAutoOption: String = "Otomatis (Music/Download)"
    override val folderCustomOption: String = "Folder Pilihan"
    override val pickFolderAndroidBtn: String = "Pilih Folder (Android)"
    override val folderPathLabel: String = "Path folder musik"
    override val skipShortTitle: String = "Abaikan audio berdurasi pendek"
    override val skipShortSub: String = "Jangan tampilkan rekaman suara, notifikasi, atau klip di bawah batas detik."
    override val minDurationLabel: String = "Batas Durasi Minimum"
    override val secsUnit: String = "dtk"
    override val scanLocalNowBtn: String = "Pindai Musik Lokal Sekarang"

    override val appThemeLabel: String = "Tema Aplikasi"
    override val themeAuto: String = "Otomatis"
    override val themeDark: String = "Hi-Fi Dark"
    override val themeLight: String = "Retro Sage"
    override val themeAutoHint: String = "Mode Otomatis mengikuti tema gelap/terang perangkat Android secara langsung."
    override val appLanguageLabel: String = "Bahasa / Language"
    override val langSystem: String = "Otomatis"
    override val langIndonesian: String = "Indonesia"
    override val langEnglish: String = "English"
    override val langHint: String = "Perubahan bahasa langsung diterapkan ke seluruh layar tanpa perlu restart aplikasi."
    override val autoLyricsTitle: String = "Pencarian Lirik Otomatis Online"
    override val autoLyricsSub: String = "Cari lirik tersinkron otomatis dari LRCLIB, LyricsPlus, BetterLyrics, KuGou & Lyrics.ovh bila lagu belum memiliki lirik."
    override val depthAuraTitle: String = "Latar aura adaptif"
    override val depthAuraSub: String = "Kilau warna lembut di bagian atas pemutar layar penuh."
    override val colorSchemeLabel: String = "Skema Warna"
    override val uiStyleLabel: String = "Gaya Tampilan"
    override val uiStyleHint: String = "Pilih gaya permukaan antarmuka aplikasi. Gaya lainnya dapat ditambahkan di pembaruan berikutnya."
    override val coverGlowTitle: String = "Cahaya warna sampul album"
    override val coverGlowSub: String = "Gradasi lembut di bawah sampul lagu mengikuti warna dominan sampul album."
    override val reduceMotionTitle: String = "Kurangi animasi"
    override val reduceMotionSub: String = "Matikan transisi scroll halus pada lirik dan panel."

    override val playbackControlHeading: String = "Kontrol Pemutaran & USB DAC"
    override val playbackControlSub: String = "Menekan Hentikan akan segera menghentikan pemutaran dan melepas USB DAC kembali ke kernel Android agar aplikasi lain bisa langsung mengeluarkan suara."
    override val pauseBtn: String = "Jeda"
    override val playBtn: String = "Putar"
    override val stopAndReleaseBtn: String = "Hentikan & Lepas"
    override val clearEntireCacheBtn: String = "Hapus Semua Unduhan"
    override val backgroundPermHeading: String = "Izin Berjalan di Latar Belakang"
    override val backgroundPermSub: String = "Izinkan BANKSAL melewati optimasi baterai agar kontrol layar kunci tetap responsif meski musik dijeda lama."
    override val backgroundPermGranted: String = "Diizinkan"
    override val backgroundPermRestricted: String = "Terbatas"
    override val backgroundPermRequestBtn: String = "Izinkan Berjalan di Latar Belakang"

    override val inspectMetadataTitle: String = "Inspeksi Metadata Lagu"
    override val swipeInspectLabel: String = "Inspeksi"
    override val swipePlayNextLabel: String = "Antrekan"
    override val swipeFavoriteLabel: String = "Favorit"
    override val swipeOfflineLabel: String = "Offline"
    override val queuedNextToast: (String) -> String = { "\"$it\" ditambahkan ke urutan berikutnya" }
    override val metaTitle: String = "Judul"
    override val metaArtist: String = "Artis"
    override val metaAlbum: String = "Album"
    override val metaAlbumArtist: String = "Artis Album"
    override val metaTrackDisc: String = "Track / Disk"
    override val metaYear: String = "Tahun"
    override val metaDuration: String = "Durasi"
    override val metaQuality: String = "Kualitas"
    override val metaCodec: String = "Codec / Format"
    override val metaSampleRate: String = "Sample Rate & Bit"
    override val metaBitrate: String = "Bitrate"
    override val metaChannels: String = "Kanal"
    override val metaFileSize: String = "Ukuran Berkas"
    override val metaSource: String = "Sumber"
    override val metaLyrics: String = "Lirik"
    override val metaLocalPath: String = "Lokasi Berkas"
    override val metaTrackId: String = "Track ID"

    override val aboutVersionLine: (String) -> String = { "Versi $it · Android Native (arm64-v8a)" }
    override val aboutUiLayer: String = "Lapisan UI"
    override val aboutAudioEngine: String = "Mesin Audio"
    override val aboutBitPerfect: String = "Bit-Perfect"
    override val aboutBackground: String = "Latar Belakang"
    override val aboutStorage: String = "Penyimpanan"

    override val profileTitle: String = "Profil"
    override val editProfileTitle: String = "Edit Profil"
    override val editProfileMenu: String = "Edit Profil"
    override val billingPlansMenu: String = "Paket & Donasi"
    override val billingSubtitle: String = "Langganan berperiode atau donasi sukarela sekali bayar."
    override val billingMonthly: String = "Bulanan"
    override val billingYearly: String = "Tahunan"
    override val billingDisabledMsg: String = "Pembayaran belum diaktifkan pada server ini."
    override val billingCurrentTier: String = "Tier Saat Ini"
    override val billingOwnerUnlimited: String = "Owner (tanpa batas)"
    override val billingAssignedByAdmin: String = "Ditetapkan admin"
    override val billingGraceUntil: String = "Masa tenggang s/d"
    override val billingActiveUntil: String = "Aktif s/d"
    override val billingActiveOrderBanner: String = "Anda masih memiliki transaksi aktif. Selesaikan atau batalkan sebelum membuat pesanan baru."
    override val billingViewActiveOrder: String = "Lihat Transaksi"
    override val billingChoosePlan: String = "Pilih Paket"
    override val billingRenewPlan: String = "Perpanjang"
    override val billingUpgradeTo: String = "Upgrade ke"
    override val billingDowngradeBlocked: String = "Hanya Bisa Upgrade"
    override val billingDonationTitle: String = "Donatur Sukarela (Sekali Bayar)"
    override val billingSendDonation: String = "Kirim Donasi"
    override val billingByoTitle: String = "BYO R2 Storage (Sekali Bayar)"
    override val billingByoBadge: String = "SEUMUR HIDUP"
    override val billingByoSubtitle: String = "Hubungkan bucket Cloudflare R2 milik Anda di tier apa pun (termasuk Free), aktif permanen tanpa perpanjangan."
    override val billingByoUnlock: String = "Buka BYO R2"
    override val billingByoKeepForever: String = "Miliki Permanen"
    override val billingByoUnlocked: String = "BYO R2 Sudah Aktif"
    override val billingByoPaidSubtitle: String = "Akses BYO R2 seumur hidup kini aktif di akun Anda. Buka Vault → BYO R2 lalu pilih Buka Web Console untuk menghubungkan bucket Cloudflare R2, setelah itu bucket langsung bisa dipakai di sini."
    override val billingByoTierHint: String = "Saat ini aktif dari tier Anda. Beli sekali agar tetap aktif permanen setelah langganan berakhir."
    override val billingByoPermanentHint: String = "Akses BYO R2 permanen sudah aktif pada akun Anda."
    override val billingByoStatusUnknown: String = "Status kepemilikan BYO R2 belum dapat diverifikasi. Muat ulang status sebelum membeli."
    override val billingByoRetryStatus: String = "Muat Ulang Status"
    override val billingPaymentMethod: String = "Metode Pembayaran"
    override val billingNoChannels: String = "Belum ada metode pembayaran aktif."
    override val billingRetry: String = "Coba Lagi"
    override val billingPhoneRequired: String = "Nomor HP / WhatsApp (wajib)"
    override val billingPhoneOptional: String = "Nomor HP / WhatsApp (opsional)"
    override val billingBack: String = "Kembali"
    override val billingPayNow: String = "Lanjut Bayar"
    override val billingTotalPayExact: String = "Total Bayar Tepat"
    override val billingBaseAmount: String = "Nominal Dasar"
    override val billingUniqueCode: String = "Kode Unik"
    override val billingUniqueCodeHint: String = "Transfer tepat hingga 3 digit terakhir agar mudah diverifikasi admin."
    override val billingMerchant: String = "Merchant"
    override val billingExpiresIn: String = "Batas waktu"
    override val billingStatus: String = "Status"
    override val billingCopyAmount: String = "Salin Nominal"
    override val billingAmountCopied: String = "Nominal disalin"
    override val billingQrUnavailable: String = "Gambar QRIS tidak tersedia."
    override val billingSaveQris: String = "Simpan QRIS"
    override val billingQrisSaved: String = "Gambar QRIS disimpan ke Galeri."
    override val billingQrisSavedAppFolder: (String) -> String = { path -> "Gambar QRIS disimpan di folder aplikasi: $path" }
    override val billingQrisSaveFailed: String = "Gagal menyimpan gambar QRIS."
    override val billingPayerNoteLabel: String = "Catatan / Nama Pengirim (opsional)"
    override val billingPayerNoteHint: String = "mis. a/n Budi dari BCA"
    override val billingConfirmPaid: String = "Saya Sudah Bayar"
    override val billingCancelTx: String = "Batalkan Transaksi"
    override val billingCancelConfirmTitle: String = "Batalkan transaksi ini?"
    override val billingCancelConfirmMsg: String = "Jangan melakukan pembayaran ke kode QR ini setelah transaksi dibatalkan."
    override val billingCancelConfirmYes: String = "Ya, Batalkan"
    override val billingCancelConfirmNo: String = "Tetap Lanjutkan"
    override val billingAwaitingTitle: String = "Menunggu Verifikasi Admin"
    override val billingAwaitingDesc: String = "Konfirmasi pembayaran sudah kami terima. Halaman ini akan diperbarui otomatis setiap 30 detik."
    override val billingCheckStatus: String = "Cek Status"
    override val billingChangeMethod: String = "Ganti Metode"
    override val billingOpenEwallet: String = "Buka Aplikasi E-Wallet"
    override val billingOpenPaymentPage: String = "Buka Halaman Pembayaran"
    override val billingDirectUnavailable: String = "Instrumen langsung tidak tersedia. Gunakan tautan pembayaran di bawah."
    override val billingPaidTitle: String = "Pembayaran Berhasil"
    override val billingPaidHeadline: String = "Terima kasih! Pembayaran terverifikasi."
    override val billingPaidSubtitle: String = "Tier akun, kuota Vault, dan fitur Anda sudah diperbarui otomatis."
    override val billingDone: String = "Selesai"
    override val billingAmount: String = "Nominal"
    override val billingActiveRange: String = "Aktif"
    override val billingStatusCreating: String = "Membuat"
    override val billingStatusPending: String = "Menunggu Bayar"
    override val billingStatusAwaiting: String = "Menunggu Verifikasi"
    override val billingStatusPaid: String = "Lunas"
    override val billingStatusExpired: String = "Kedaluwarsa"
    override val billingStatusFailed: String = "Gagal"
    override val billingStatusCancelled: String = "Dibatalkan"
    override val listeningStatsTitle: String = "Statistik Mendengar"
    override val vaultStorageTitle: String = "Penyimpanan Vault"
    override val accountsTitle: String = "Kelola Akun"
    override val profileDisplayLabel: String = "Nama tampilan"
    override val profileEmailLabel: String = "Email"
    override val profileBioLabel: String = "Bio"
    override val profileSaveBtn: String = "Simpan profil"
    override val profileSaving: String = "Menyimpan..."
    override val profileSavedMsg: String = "Profil berhasil diperbarui."
    override val profileDisplayRequiredMsg: String = "Nama tampilan wajib diisi."
    override val profileEmailInvalidMsg: String = "Format email tidak valid."
    override val profileAvatarChange: String = "Ganti avatar"
    override val profileAvatarDelete: String = "Hapus avatar"
    override val profileAvatarBusy: String = "Memproses avatar..."
    override val profileAvatarUpdatedMsg: String = "Avatar berhasil diperbarui."
    override val profileAvatarDeletedMsg: String = "Avatar dihapus."
    override val passwordSectionTitle: String = "Ganti Kata Sandi"
    override val passwordSectionSub: String = "Masukkan kata sandi saat ini untuk mengonfirmasi."
    override val passwordCurrentLabel: String = "Kata sandi saat ini"
    override val passwordNewLabel: String = "Kata sandi baru"
    override val passwordConfirmLabel: String = "Ulangi kata sandi baru"
    override val passwordChangeBtn: String = "Ganti kata sandi"
    override val credentialsUpdating: String = "Sedang memproses perubahan..."
    override val passwordChangedMsg: String = "Kata sandi berhasil diganti."
    override val passwordMinMsg: String = "Kata sandi baru minimal 8 karakter."
    override val passwordMismatchMsg: String = "Konfirmasi kata sandi baru tidak cocok."
    override val passwordCurrentRequiredMsg: String = "Kata sandi saat ini wajib diisi."
    override val emailVerifiedBadge: String = "Terverifikasi"
    override val emailUnverifiedBadge: String = "Belum terverifikasi"
    override val emailPendingBadge: String = "Menunggu verifikasi"
    override val emailSendCodeBtn: String = "Kirim kode"
    override val emailResendCodeBtn: String = "Kirim ulang"
    override val emailVerifyBtn: String = "Konfirmasi"
    override val emailCancelBtn: String = "Batal"
    override val emailOtpHint: String = "Harus diverifikasi OTP sebelum reset & konfirmasi ganti sandi aktif."
    override val emailReauthHint: String = "Wajib untuk ubah/hapus email terverifikasi"
    override val pwOtpLabel: String = "Kode konfirmasi email (6 digit)"
    override val pwSendCodeBtn: String = "Kirim kode"
    override val forgotPasswordLink: String = "Lupa kata sandi?"
    override val resetPasswordTitle: String = "Reset kata sandi"
    override val usernameLabel: String = "Username"
    override val usernameHint: String = "User ID acak bersifat permanen, sehingga username dapat diubah kapan saja."
    override val usernameSaveBtn: String = "Simpan username"
    override val usernameChecking: String = "Mengecek…"
    override val usernameAvailable: String = "Tersedia"
    override val usernameTaken: String = "Sudah dipakai"
    override val usernameInvalid: String = "Tidak valid"
    override val resetSendCodeBtn: String = "Kirim kode reset"
    override val resetConfirmBtn: String = "Reset kata sandi"
    override val resetBackToLoginBtn: String = "Kembali"
    override val resetNeutralSentMsg: String = "Jika email terdaftar dan terverifikasi, kode reset telah dikirim."
    override val resetSuccessMsg: String = "Kata sandi berhasil direset. Silakan masuk dengan kata sandi baru."
    override val otpCodePlaceholder: String = "Kode OTP 6 digit"
    override val tierLabelFree: String = "FREE"
    override val tierLabelPro: String = "PRO"
    override val tierLabelPremium: String = "PREMIUM"
    override val badgeOwner: String = "OWNER"
    override val badgeYou: String = "Anda"
    override val uploadQueueTitle: String = "Antrean Unggah"
    override val uploadDropzoneBtn: String = "Unggah Audio (.flac / .m4a)"
    override val vaultManagerTitle: String = "Kelola Vault"
    override val vaultManagerSub: String = "Pilih lagu (atau semua), lalu atur privat, stream-only, atau boleh diunduh."
    override val vaultSelectAll: String = "Pilih semua"
    override val vaultSelectedCount: (Int) -> String = { "$it dipilih" }
    override val vaultVisibilityLabel: String = "Visibilitas"
    override val vaultVisibilityPrivate: String = "Privat (sembunyikan)"
    override val vaultVisibilityPublicStream: String = "Publik — stream-only"
    override val vaultVisibilityPublicDownload: String = "Publik — boleh diunduh"
    override val vaultVisibilityPrivateShort: String = "Privat"
    override val vaultVisibilityPublicStreamShort: String = "Stream"
    override val vaultVisibilityPublicDownloadShort: String = "Publik"
    override val vaultByoStreamOnlyNote: String = "Stream-only tidak tersedia untuk lagu BYO R2 (pilih Privat atau Publik boleh diunduh)."
    override val vaultPublicDownloadConfirmTitle: String = "Ubah ke Publik (boleh diunduh)?"
    override val vaultPublicDownloadConfirmBody: (Int) -> String = { count -> "$count lagu terpilih akan terbuka untuk publik dan siapa pun dapat mengunduh file aslinya. Pastikan Anda berhak membagikannya." }
    override val vaultPublicDownloadConfirmBtn: String = "Ya, buka untuk publik"
    override val vaultApplyBtn: String = "Terapkan"
    override val vaultClearSelection: String = "Batal"
    override val vaultDeleteSelectedBtn: String = "Hapus terpilih"
    override val vaultDeleteConfirmTitle: String = "Hapus dari Vault Pribadi?"
    override val vaultDeleteConfirmBody: (Int) -> String = { count -> "$count lagu terpilih akan dihapus dari Vault Pribadi dan kuota penyimpanan akan diperbarui." }
    override val vaultDeleteConfirmBtn: String = "Hapus"
    override val vaultEmptyState: String = "Belum ada lagu di Vault Pribadi. Unggah berkas audio lossless untuk mulai."
    override val vaultFolderSummary: (Int, Int) -> String = { albums, tracks -> "$albums album · $tracks lagu" }
    override val vaultTrackCount: (Int) -> String = { count -> "$count lagu" }
    override val vaultVisibilityUpdated: (Int, String) -> String = { count, label -> "$count lagu diubah ke $label." }
    override val vaultTracksDeleted: (Int) -> String = { count -> "$count lagu dihapus dari Vault Pribadi." }
    override val vaultDeleteBusy: String = "Menghapus lagu terpilih..."
    override val vaultVisibilityBusy: String = "Memperbarui visibilitas..."
    override val vaultUploadNote: String = "Unggahan diproses per berkas dengan progres realtime dan bersifat privat per akun."
    override val downloadStreamOnlyMsg: String = "Lagu ini hanya bisa di-stream (unduhan tidak diizinkan)."
    override val downloadNotAllowedMsg: String = "Akun Anda belum termasuk unduhan offline. Berlangganan paket PRO atau PREMIUM terlebih dahulu."
    override val dlOwnerStreamOnlyShort: String = "Stream saja (pemilik)"
    override val dlTierUpgradeShort: String = "Langganan untuk unduh"
    override val downloadSkippedBatchMsg: (Int) -> String = { count -> "$count lagu dilewati karena tidak dapat diunduh." }
    override val saveOfflineDisabledDesc: String = "Unduhan tidak diizinkan"
    override val saveAllOfflineDesc: String = "Simpan semua offline"
    override val removeFromPlaylistDesc: String = "Hapus dari playlist"
    override val castOrDownloadNotAllowedLabel: String = "Hanya stream"
    override val editMetadataBtn: String = "Edit Metadata"
    override val vaultAlbumArtistLabel: String = "Artis Album (opsional)"
    override val vaultAlbumArtistHint: String = "Opsional untuk album kolaborasi atau kompilasi agar seluruh track tetap satu grup album."
    override val deleteVaultBtn: String = "Hapus dari Vault"
    override val playTrackDesc: String = "Putar lagu"
    override val profileSaveFailedMsg: String = "Gagal menyimpan profil."
    override val avatarUpdateFailedMsg: String = "Gagal memperbarui avatar."
    override val passwordChangeFailedMsg: String = "Gagal mengganti kata sandi."
    override val vaultActionFailedMsg: String = "Gagal memproses aksi Vault."
}

val EnglishStrings = object : BanksalStrings {
    override val isIndonesian: Boolean = false
    override val navHome: String = "Home"
    override val navBrowse: String = "Browse"
    override val navOffline: String = "Offline"
    override val navSettings: String = "Settings"
    override val songsCount: (Int) -> String = { if (it == 1) "1 track" else "$it tracks" }
    override val albumsCount: (Int) -> String = { if (it == 1) "1 album" else "$it albums" }
    override val savedTracksCount: (Int) -> String = { if (it == 1) "1 offline download" else "$it offline downloads" }
    override val toggleThemeDesc: String = "Switch theme"
    override val refreshDesc: String = "Refresh"
    override val backDesc: String = "Back"
    override val closeDesc: String = "Close"

    override val loginSubtitle: String = "Native Lossless Player"
    override val loginPasswordTab: String = "Password"
    override val loginTokenTab: String = "API Token"
    override val loginServerUrl: String = "BANKSAL Server URL"
    override val loginUsername: String = "Username"
    override val loginPassword: String = "Password"
    override val loginSubmit: String = "Sign in to BANKSAL"
    override val loginConnecting: String = "Connecting..."
    override val loginTokenLabel: String = "Bearer Token (bks_pat_...)"
    override val loginTokenHint: String = "Create a token in Admin Panel → Profile → API Token, or sign in once with your password to mint one automatically."
    override val loginUseToken: String = "Use Token"
    override val loginVerifyingToken: String = "Verifying token..."
    override val loginFooter: String = "Hi-Res Lossless · FLAC / ALAC · Bit-Perfect USB DAC"

    override val searchPlaceholder: String = "Search tracks, artists, or albums..."
    override val tabTracks: String = "Tracks"
    override val tabArtists: String = "Artists"
    override val tabAlbums: String = "Albums"
    override val scopeAllShort: String = "All"
    override val scopeLocalShort: String = "Local"
    override val scopeGlobalShort: String = "Global"
    override val scopeVaultShort: String = "Vault"
    override val scopeCollectionsShort: String = "Collections"
    override val playlistsLabel: String = "Playlists"
    override val favoritesLabel: String = "Favorites"
    override val manageCollectionsTitle: String = "Manage Collections"
    override val manageCollectionsSubtitle: String = "Manage playlists, favorites, and bulk track removal"
    override val selectAllLabel: String = "Select all"
    override val clearSelectionLabel: String = "Clear selection"
    override val removeSelectedLabel: (Int) -> String = { n -> if (n > 0) "Remove ($n)" else "Remove selected" }
    override val scopeAllFull: String = "All Sources"
    override val scopeLocalFull: String = "Local Music"
    override val scopeGlobalFull: String = "Global Catalog"
    override val scopeVaultFull: String = "Personal Vault"
    override val scopePublicVaultFull: String = "Public Vault"
    override val ownerLabel: String = "Owner"
    override val publicVaultCreditLabel: (String) -> String = { credit -> "Public Vault · $credit" }
    override val emptyLocalBrowse: String = "No local music detected yet. Open Settings → Local Music to pick a folder & scan."
    override val emptyVaultBrowse: String = "No tracks in Personal Vault yet. Upload from Profile → Vault Storage."
    override val emptyTracksBrowse: String = "No tracks match this filter."
    override val emptyArtistsBrowse: String = "No artists match this filter."
    override val emptyAlbumsBrowse: String = "No albums match this filter."
    override val playAllDesc: String = "Play all"
    override val shuffleAllDesc: String = "Shuffle play"
    override val playDesc: String = "Play"
    override val favoriteDesc: String = "Favorite"
    override val saveOfflineDesc: String = "Save offline"
    override val sortDefaultLabel: String = "Default"
    override val sortRecentAddedLabel: String = "Recently Added"
    override val sortTitleAzLabel: String = "Title A–Z"
    override val sortArtistAzLabel: String = "Artist A–Z"
    override val sortYearDescLabel: String = "Newest Year"
    override val sortQualityDescLabel: String = "Highest Quality"
    override val losslessFilterLabel: String = "Lossless"
    override val hiResFilterLabel: String = "Hi-Res Lossless"
    override val searchHistoryTitle: String = "Recent"
    override val clearSearchHistoryLabel: String = "Clear"

    override val noTrackYet: String = "No track selected"
    override val pickTrackHint: String = "Choose a track from Browse or Offline"
    override val playbackQueueTitle: String = "Play Queue"
    override val tracksInQueue: (Int) -> String = { if (it == 1) "1 track in queue" else "$it tracks in queue" }
    override val queueEmpty: String = "Queue is currently empty."
    override val lyricsTitle: String = "Lyrics"
    override val lyricsSourcePrefix: (String) -> String = { "Source: $it" }
    override val lyricsNotAvailable: String = "No lyrics available for this track"
    override val lyricsSearching: String = "Searching online lyrics..."
    override val pipelineSource: String = "Source"
    override val pipelineBitrate: String = "PCM Bitrate"
    override val pipelineOutputHal: String = "Output HAL"
    override val pipelineResampling: String = "Resampling"
    override val pipelineOsMixer: String = "OS Mixer"
    override val pipelineVolume: String = "Volume"
    override val pipelineBuffer: String = "Buffer"
    override val pipelineNoResampling: (String) -> String = { "None (1:1 Native $it)" }
    override val pipelineActiveResampling: (String, String) -> String = { from, to -> "Active ($from → $to)" }
    override val openAudioSettingsBtn: String = "Configure Audio & USB DAC"
    override val bitPerfectUsbDirect: String = "Bit-Perfect USB Direct"
    override val bitPerfectExclusive: String = "Bit-Perfect Exclusive"
    override val sharedMode: String = "Shared"
    override val activeOutputPrefix: String = "Active output:"

    override val offlineCacheLabel: (Int) -> String = { "Offline FLAC Downloads ($it tracks)" }
    override val saveThisTrack: String = "Save current track"
    override val removeThisTrack: String = "Remove current track"
    override val clearAllBtn: String = "Clear All"
    override val offlineEmptyTitle: String = "No offline downloads yet"
    override val offlineEmptySubtitle: String = "Open the track or player menu to download FLAC files for offline listening."
    override val clearCacheDialogTitle: String = "Delete All Offline Downloads?"
    override val clearCacheDialogBody: (Int, String) -> String = { count, size -> "All $count downloaded FLAC files ($size) will be removed from device storage." }
    override val deleteAllConfirm: String = "Delete All"
    override val cancelBtn: String = "Cancel"

    override val settingsAudioTitle: String = "Audio & USB DAC"
    override val settingsAudioSub: String = "Bit-Perfect USB Direct, PCM format, buffer, ReplayGain"
    override val settingsPipelineTitle: String = "Audio Pipeline"
    override val settingsLocalTitle: String = "Local Music"
    override val settingsAppearanceTitle: String = "Appearance, Language & Lyrics"
    override val settingsAppearanceSub: String = "Adaptive theme, English/Indonesian, online lyrics search"
    override val settingsPlaybackTitle: String = "Playback & Downloads"
    override val settingsPlaybackSub: String = "Emergency stop, USB DAC release, offline downloads"
    override val settingsAboutTitle: String = "About BANKSAL"
    override val settingsAboutSub: String = "Native Kotlin Compose + Rust Core Audio Engine"
    override val vaultQuotaLabel: String = "Vault Quota"
    override val logoutDesc: String = "Sign out"
    override val notLoggedIn: String = "Not signed in"
    override val disabledLabel: String = "Disabled"
    override val offBadge: String = "Off"
    override val usbReadyBadge: String = "USB Ready"

    override val audioModeHeading: String = "Bit-Perfect & Output Mode"
    override val exclusiveBitPerfectTitle: String = "Exclusive Bit-Perfect"
    override val exclusiveBitPerfectSub: String = "Bypass Android AudioFlinger directly to USB-OTG DAC (UAC1/UAC2) or AAudio MMAP Exclusive. Turning off automatically releases the DAC back to Android."
    override val appVolumeTitle: String = "In-App Volume Control"
    override val appVolumeSub: String = "Enable if your USB DAC has no hardware volume knob while Bit-Perfect is active."
    override val gaplessTitle: String = "Gapless playback"
    override val gaplessSub: String = "Seamless transitions between tracks with zero silence."
    override val rememberPositionTitle: String = "Remember last track position"
    override val rememberPositionSub: String = "Resume from where you left off when replaying a track."
    override val streamCacheTitle: String = "Streaming Buffer & Cache"
    override val streamCacheSub: String = "Download a few seconds ahead faster and keep chunks temporarily so seeking back or forward does not spend quota again."
    override val streamBufferLabel: String = "Buffer ahead"
    override val streamCacheLimitLabel: String = "Temporary cache limit"
    override val streamCacheEnabledTitle: String = "Enable streaming cache"
    override val streamCacheEnabledSub: String = "Store downloaded stream chunks as temporary cache (offline files are untouched)."
    override val streamCacheUsedLabel: (Int, String) -> String = { entries, size -> "Cache used: $size • $entries tracks" }
    override val streamClearCacheBtn: String = "Clear streaming cache"
    override val crashTitle: String = "Crash Reports (Optional)"
    override val crashSub: String = "Crash logs stay local and are never uploaded automatically. Enable to help diagnose issues; share manually when needed."
    override val crashToggleTitle: String = "Save local crash logs"
    override val crashToggleSub: String = "Record a stack trace when the app crashes (disabled by default)."
    override val crashShareBtn: String = "Share last crash log"
    override val crashClearBtn: String = "Delete crash logs"
    override val crashNoLog: String = "No crash log saved yet."
    override val shareTrackDesc: String = "Share track"
    override val shareTrackFooter: String = "\nPlayed with BANKSAL Player"
    override val shareM3uDesc: String = "Share M3U playlist"
    override val shareM3uChooser: String = "Share playlist (M3U)"
    override val shareCrashSubject: String = "BANKSAL Player crash log"
    override val notifChannelName: String = "BANKSAL Music Playback"
    override val notifPrevious: String = "Previous"
    override val notifNext: String = "Next"
    override val notifStop: String = "Stop"
    override val notifPlay: String = "Play"
    override val notifPause: String = "Pause"
    override val streamCacheClearedMsg: String = "Streaming cache cleared."
    override val streamBufferValueLabel: (Int) -> String = { secs -> "Buffer ahead: $secs s" }
    override val localMusicDisabledStatus: String = "Local music disabled."
    override val localScanPermissionStatus: String = "Audio storage permission is required before scanning local music."
    override val localScanScanningStatus: String = "Scanning local music files..."
    override val localScanEmptyMinStatus: (Int) -> String = { minSecs -> "No audio files ≥ $minSecs seconds in the selected folder." }
    override val localScanEmptyStatus: String = "No audio files found in the selected folder."
    override val localScanFoundMinStatus: (Int, Int) -> String = { count, minSecs -> "$count local tracks found (filter < $minSecs s active)." }
    override val localScanFoundAllStatus: (Int) -> String = { count -> "$count local tracks found (all durations)." }
    override val localScanFailedStatus: (String) -> String = { msg -> "Scan failed: $msg" }
    override val folderUnmappableStatus: String = "Folder cannot be mapped to local storage."
    override val metaLyricsSynced: String = "Synced (LRC)"
    override val metaLyricsAvailable: String = "Available"
    override val metaLyricsAuto: String = "Automatic Online"
    override val singleNoAlbumLabel: String = "Single / No Album"
    override val bufferingLabel: String = "Buffering..."
    override val outputDevicesHeading: String = "Output Devices & USB DAC"
    override val scanBtn: String = "Scan"
    override val noDacDetected: String = "No DAC device detected. Connect a USB DAC and tap Scan."
    override val advancedAudioHeading: String = "Advanced Audio Technicals"
    override val pcmFormatLabel: String = "Android PCM Format"
    override val perfModeLabel: String = "AAudio Performance Mode"
    override val channelModeLabel: String = "Channel Mode"
    override val bufferSizeLabel: String = "Buffer Size"
    override val replayGainLabel: String = "ReplayGain"
    override val replayGainOff: String = "Off"
    override val perfBalanced: String = "Balanced"
    override val perfPowerSaving: String = "Power Saving"

    override val liveDiagnosticsTitle: String = "Live Audio Diagnostics"
    override val openAudioDacSettingsBtn: String = "Open Audio & USB DAC Settings"

    override val localMusicSwitchTitle: String = "Read Local Music"
    override val localMusicSwitchSub: String = "Scan FLAC, WAV, ALAC, M4A, MP3, Opus, OGG from device storage with embedded covers & .lrc lyrics."
    override val folderSourceLabel: String = "Folder Source"
    override val folderAutoOption: String = "Auto (Music/Download)"
    override val folderCustomOption: String = "Custom Folder"
    override val pickFolderAndroidBtn: String = "Pick Folder (Android)"
    override val folderPathLabel: String = "Music folder path"
    override val skipShortTitle: String = "Ignore short audio files"
    override val skipShortSub: String = "Skip voice notes, notifications, or short clips below the threshold."
    override val minDurationLabel: String = "Minimum Duration Threshold"
    override val secsUnit: String = "sec"
    override val scanLocalNowBtn: String = "Scan Local Music Now"

    override val appThemeLabel: String = "App Theme"
    override val themeAuto: String = "Auto"
    override val themeDark: String = "Hi-Fi Dark"
    override val themeLight: String = "Retro Sage"
    override val themeAutoHint: String = "Auto follows your Android system dark/light theme automatically."
    override val appLanguageLabel: String = "Language / Bahasa"
    override val langSystem: String = "Auto"
    override val langIndonesian: String = "Indonesia"
    override val langEnglish: String = "English"
    override val langHint: String = "Language changes apply immediately across all screens without restarting."
    override val autoLyricsTitle: String = "Automatic Online Lyrics Search"
    override val autoLyricsSub: String = "Automatically search synced lyrics from LRCLIB, LyricsPlus, BetterLyrics, KuGou & Lyrics.ovh when a track has no local/server lyrics."
    override val depthAuraTitle: String = "Adaptive aura backdrop"
    override val depthAuraSub: String = "Subtle tinted glow at the top of the full-screen player."
    override val colorSchemeLabel: String = "Color Scheme"
    override val uiStyleLabel: String = "UI Style"
    override val uiStyleHint: String = "Choose the app surface style. Additional visual styles will be added here in future updates."
    override val coverGlowTitle: String = "Dynamic album cover glow"
    override val coverGlowSub: String = "Soft ambient gradient beneath the album artwork matching the cover's dominant color."
    override val reduceMotionTitle: String = "Reduce motion"
    override val reduceMotionSub: String = "Disable smooth scrolling transitions in lyrics and equalizer bars."

    override val playbackControlHeading: String = "Playback & USB DAC Controls"
    override val playbackControlSub: String = "Pressing Stop & Release immediately halts playback and releases the USB DAC back to the Android kernel so other apps can output audio right away."
    override val pauseBtn: String = "Pause"
    override val playBtn: String = "Play"
    override val stopAndReleaseBtn: String = "Stop & Release"
    override val clearEntireCacheBtn: String = "Delete All Downloads"
    override val backgroundPermHeading: String = "Background & Lock Screen Permission"
    override val backgroundPermSub: String = "Exempt BANKSAL from battery optimization so lock screen controls stay responsive even after long pauses."
    override val backgroundPermGranted: String = "Allowed"
    override val backgroundPermRestricted: String = "Restricted"
    override val backgroundPermRequestBtn: String = "Allow Background Execution"

    override val inspectMetadataTitle: String = "Track Metadata Inspector"
    override val swipeInspectLabel: String = "Inspect"
    override val swipePlayNextLabel: String = "Play Next"
    override val swipeFavoriteLabel: String = "Favorite"
    override val swipeOfflineLabel: String = "Offline"
    override val queuedNextToast: (String) -> String = { "\"$it\" queued to play next" }
    override val metaTitle: String = "Title"
    override val metaArtist: String = "Artist"
    override val metaAlbum: String = "Album"
    override val metaAlbumArtist: String = "Album Artist"
    override val metaTrackDisc: String = "Track / Disc"
    override val metaYear: String = "Year"
    override val metaDuration: String = "Duration"
    override val metaQuality: String = "Quality"
    override val metaCodec: String = "Codec / Format"
    override val metaSampleRate: String = "Sample Rate & Bit"
    override val metaBitrate: String = "Bitrate"
    override val metaChannels: String = "Channels"
    override val metaFileSize: String = "File Size"
    override val metaSource: String = "Source"
    override val metaLyrics: String = "Lyrics"
    override val metaLocalPath: String = "File Path"
    override val metaTrackId: String = "Track ID"

    override val aboutVersionLine: (String) -> String = { "Version $it · Android Native (arm64-v8a)" }
    override val aboutUiLayer: String = "UI Layer"
    override val aboutAudioEngine: String = "Audio Engine"
    override val aboutBitPerfect: String = "Bit-Perfect"
    override val aboutBackground: String = "Background"
    override val aboutStorage: String = "Storage"

    override val profileTitle: String = "Profile"
    override val editProfileTitle: String = "Edit Profile"
    override val editProfileMenu: String = "Edit Profile"
    override val billingPlansMenu: String = "Plans & Donation"
    override val billingSubtitle: String = "Periodic subscriptions or one-time voluntary donation."
    override val billingMonthly: String = "Monthly"
    override val billingYearly: String = "Yearly"
    override val billingDisabledMsg: String = "Payments are not enabled on this server yet."
    override val billingCurrentTier: String = "Current Tier"
    override val billingOwnerUnlimited: String = "Owner (unlimited)"
    override val billingAssignedByAdmin: String = "Assigned by admin"
    override val billingGraceUntil: String = "Grace period until"
    override val billingActiveUntil: String = "Active until"
    override val billingActiveOrderBanner: String = "You already have an active transaction. Complete or cancel it before creating a new order."
    override val billingViewActiveOrder: String = "View Transaction"
    override val billingChoosePlan: String = "Choose Plan"
    override val billingRenewPlan: String = "Renew"
    override val billingUpgradeTo: String = "Upgrade to"
    override val billingDowngradeBlocked: String = "Upgrade Only"
    override val billingDonationTitle: String = "Voluntary Donation (One-Time)"
    override val billingSendDonation: String = "Send Donation"
    override val billingByoTitle: String = "BYO R2 Storage (One-Time)"
    override val billingByoBadge: String = "LIFETIME"
    override val billingByoSubtitle: String = "Connect your own Cloudflare R2 bucket on any tier (including Free) and keep permanent access with no renewal."
    override val billingByoUnlock: String = "Unlock BYO R2"
    override val billingByoKeepForever: String = "Keep Forever"
    override val billingByoUnlocked: String = "BYO R2 Unlocked"
    override val billingByoPaidSubtitle: String = "Lifetime BYO R2 access is now active on your account. Open Vault → BYO R2 and tap Open Web Console to connect your Cloudflare R2 bucket, then return here to use it."
    override val billingByoTierHint: String = "Currently included in your active tier. Buy once to keep BYO R2 permanently after expiry."
    override val billingByoPermanentHint: String = "Permanent BYO R2 access is already active on your account."
    override val billingByoStatusUnknown: String = "Unable to verify current BYO R2 ownership. Reload status before purchasing."
    override val billingByoRetryStatus: String = "Retry Status"
    override val billingPaymentMethod: String = "Payment Method"
    override val billingNoChannels: String = "No active payment channels available."
    override val billingRetry: String = "Retry"
    override val billingPhoneRequired: String = "Phone / WhatsApp (required)"
    override val billingPhoneOptional: String = "Phone / WhatsApp (optional)"
    override val billingBack: String = "Back"
    override val billingPayNow: String = "Pay Now"
    override val billingTotalPayExact: String = "Exact Payable Total"
    override val billingBaseAmount: String = "Base Amount"
    override val billingUniqueCode: String = "Unique Code"
    override val billingUniqueCodeHint: String = "Transfer the exact amount including the last 3 digits for easier verification."
    override val billingMerchant: String = "Merchant"
    override val billingExpiresIn: String = "Expires in"
    override val billingStatus: String = "Status"
    override val billingCopyAmount: String = "Copy Amount"
    override val billingAmountCopied: String = "Amount copied"
    override val billingQrUnavailable: String = "QRIS image unavailable."
    override val billingSaveQris: String = "Save QRIS"
    override val billingQrisSaved: String = "QRIS image saved to Gallery."
    override val billingQrisSavedAppFolder: (String) -> String = { path -> "QRIS image saved in app folder: $path" }
    override val billingQrisSaveFailed: String = "Failed to save QRIS image."
    override val billingPayerNoteLabel: String = "Sender Note / Name (optional)"
    override val billingPayerNoteHint: String = "e.g. from Alex via BCA"
    override val billingConfirmPaid: String = "I Have Paid"
    override val billingCancelTx: String = "Cancel Transaction"
    override val billingCancelConfirmTitle: String = "Cancel this transaction?"
    override val billingCancelConfirmMsg: String = "Do not pay this QR code after cancelling the transaction."
    override val billingCancelConfirmYes: String = "Yes, Cancel"
    override val billingCancelConfirmNo: String = "Keep Order"
    override val billingAwaitingTitle: String = "Awaiting Admin Verification"
    override val billingAwaitingDesc: String = "We received your payment confirmation. This screen updates automatically every 30 seconds."
    override val billingCheckStatus: String = "Check Status"
    override val billingChangeMethod: String = "Change Method"
    override val billingOpenEwallet: String = "Open E-Wallet App"
    override val billingOpenPaymentPage: String = "Open Payment Page"
    override val billingDirectUnavailable: String = "Direct instrument unavailable for this channel. Open the payment link below."
    override val billingPaidTitle: String = "Payment Successful"
    override val billingPaidHeadline: String = "Thank you! Payment verified."
    override val billingPaidSubtitle: String = "Your tier, Vault quota, and features have been refreshed."
    override val billingDone: String = "Done"
    override val billingAmount: String = "Amount"
    override val billingActiveRange: String = "Active"
    override val billingStatusCreating: String = "Creating"
    override val billingStatusPending: String = "Pending Payment"
    override val billingStatusAwaiting: String = "Awaiting Verification"
    override val billingStatusPaid: String = "Paid"
    override val billingStatusExpired: String = "Expired"
    override val billingStatusFailed: String = "Failed"
    override val billingStatusCancelled: String = "Cancelled"
    override val listeningStatsTitle: String = "Listening Statistics"
    override val vaultStorageTitle: String = "Vault Storage"
    override val accountsTitle: String = "Saved Accounts"
    override val profileDisplayLabel: String = "Display name"
    override val profileEmailLabel: String = "Email"
    override val profileBioLabel: String = "Bio"
    override val profileSaveBtn: String = "Save profile"
    override val profileSaving: String = "Saving..."
    override val profileSavedMsg: String = "Profile updated successfully."
    override val profileDisplayRequiredMsg: String = "Display name is required."
    override val profileEmailInvalidMsg: String = "Invalid email format."
    override val profileAvatarChange: String = "Change avatar"
    override val profileAvatarDelete: String = "Remove avatar"
    override val profileAvatarBusy: String = "Processing avatar..."
    override val profileAvatarUpdatedMsg: String = "Avatar updated successfully."
    override val profileAvatarDeletedMsg: String = "Avatar removed."
    override val passwordSectionTitle: String = "Change Password"
    override val passwordSectionSub: String = "Enter your current password to confirm."
    override val passwordCurrentLabel: String = "Current password"
    override val passwordNewLabel: String = "New password"
    override val passwordConfirmLabel: String = "Repeat new password"
    override val passwordChangeBtn: String = "Change password"
    override val credentialsUpdating: String = "Processing changes..."
    override val passwordChangedMsg: String = "Password changed successfully."
    override val passwordMinMsg: String = "New password must be at least 8 characters."
    override val passwordMismatchMsg: String = "New password confirmation does not match."
    override val passwordCurrentRequiredMsg: String = "Current password is required."
    override val emailVerifiedBadge: String = "Verified"
    override val emailUnverifiedBadge: String = "Unverified"
    override val emailPendingBadge: String = "Pending"
    override val emailSendCodeBtn: String = "Send code"
    override val emailResendCodeBtn: String = "Resend"
    override val emailVerifyBtn: String = "Verify"
    override val emailCancelBtn: String = "Cancel"
    override val emailOtpHint: String = "Must be verified via OTP before password reset & change codes work."
    override val emailReauthHint: String = "Required to change or remove a verified email"
    override val pwOtpLabel: String = "Email confirmation code (6 digits)"
    override val pwSendCodeBtn: String = "Send code"
    override val forgotPasswordLink: String = "Forgot password?"
    override val resetPasswordTitle: String = "Reset password"
    override val usernameLabel: String = "Username"
    override val usernameHint: String = "Your random User ID is permanent, so you can change your username anytime."
    override val usernameSaveBtn: String = "Save username"
    override val usernameChecking: String = "Checking…"
    override val usernameAvailable: String = "Available"
    override val usernameTaken: String = "Taken"
    override val usernameInvalid: String = "Invalid"
    override val resetSendCodeBtn: String = "Send reset code"
    override val resetConfirmBtn: String = "Reset password"
    override val resetBackToLoginBtn: String = "Back"
    override val resetNeutralSentMsg: String = "If this email is registered and verified, a reset code has been sent."
    override val resetSuccessMsg: String = "Password reset successfully. Please sign in with your new password."
    override val otpCodePlaceholder: String = "6-digit OTP code"
    override val tierLabelFree: String = "FREE"
    override val tierLabelPro: String = "PRO"
    override val tierLabelPremium: String = "PREMIUM"
    override val badgeOwner: String = "OWNER"
    override val badgeYou: String = "You"
    override val uploadQueueTitle: String = "Upload Queue"
    override val uploadDropzoneBtn: String = "Upload Audio (.flac / .m4a)"
    override val vaultManagerTitle: String = "Manage Vault"
    override val vaultManagerSub: String = "Select tracks (or all), then set private, stream-only, or downloadable."
    override val vaultSelectAll: String = "Select all"
    override val vaultSelectedCount: (Int) -> String = { "$it selected" }
    override val vaultVisibilityLabel: String = "Visibility"
    override val vaultVisibilityPrivate: String = "Private (hidden)"
    override val vaultVisibilityPublicStream: String = "Public — stream-only"
    override val vaultVisibilityPublicDownload: String = "Public — downloadable"
    override val vaultVisibilityPrivateShort: String = "Private"
    override val vaultVisibilityPublicStreamShort: String = "Stream"
    override val vaultVisibilityPublicDownloadShort: String = "Public"
    override val vaultByoStreamOnlyNote: String = "Stream-only is unavailable for BYO R2 tracks (choose Private or Public downloadable)."
    override val vaultPublicDownloadConfirmTitle: String = "Change to Public (downloadable)?"
    override val vaultPublicDownloadConfirmBody: (Int) -> String = { count -> "$count selected tracks will be exposed publicly and anyone can download the original files. Make sure you have the right to share them." }
    override val vaultPublicDownloadConfirmBtn: String = "Yes, publish for download"
    override val vaultApplyBtn: String = "Apply"
    override val vaultClearSelection: String = "Cancel selection"
    override val vaultDeleteSelectedBtn: String = "Delete selected"
    override val vaultDeleteConfirmTitle: String = "Delete from Personal Vault?"
    override val vaultDeleteConfirmBody: (Int) -> String = { count -> "$count selected tracks will be deleted from Personal Vault and your storage quota will be updated." }
    override val vaultDeleteConfirmBtn: String = "Delete"
    override val vaultEmptyState: String = "No tracks in Personal Vault yet. Upload lossless audio files to get started."
    override val vaultFolderSummary: (Int, Int) -> String = { albums, tracks -> if (albums == 1) "1 album · $tracks tracks" else "$albums albums · $tracks tracks" }
    override val vaultTrackCount: (Int) -> String = { count -> if (count == 1) "1 track" else "$count tracks" }
    override val vaultVisibilityUpdated: (Int, String) -> String = { count, label -> "$count tracks changed to $label." }
    override val vaultTracksDeleted: (Int) -> String = { count -> "$count tracks deleted from Personal Vault." }
    override val vaultDeleteBusy: String = "Deleting selected tracks..."
    override val vaultVisibilityBusy: String = "Updating visibility..."
    override val vaultUploadNote: String = "Uploads are processed per file with realtime progress and stay private per account."
    override val downloadStreamOnlyMsg: String = "This track is stream-only (downloads are not allowed)."
    override val downloadNotAllowedMsg: String = "Your account does not include offline downloads. Subscribe to PRO or PREMIUM first."
    override val dlOwnerStreamOnlyShort: String = "Stream only (owner)"
    override val dlTierUpgradeShort: String = "Upgrade to download"
    override val downloadSkippedBatchMsg: (Int) -> String = { count -> "$count tracks skipped because they cannot be downloaded." }
    override val saveOfflineDisabledDesc: String = "Downloads not allowed"
    override val saveAllOfflineDesc: String = "Save all offline"
    override val removeFromPlaylistDesc: String = "Remove from playlist"
    override val castOrDownloadNotAllowedLabel: String = "Stream only"
    override val editMetadataBtn: String = "Edit Metadata"
    override val vaultAlbumArtistLabel: String = "Album Artist (optional)"
    override val vaultAlbumArtistHint: String = "Optional for collaboration or compilation albums so tracks stay grouped together."
    override val deleteVaultBtn: String = "Delete Vault"
    override val playTrackDesc: String = "Play track"
    override val profileSaveFailedMsg: String = "Failed to save profile."
    override val avatarUpdateFailedMsg: String = "Failed to update avatar."
    override val passwordChangeFailedMsg: String = "Failed to change password."
    override val vaultActionFailedMsg: String = "Failed to process Vault action."
}

val LocalBanksalStrings = staticCompositionLocalOf { IndonesianStrings }

fun resolveBanksalStrings(languageMode: String): BanksalStrings {
    return when (languageMode.lowercase(Locale.ROOT)) {
        "en" -> EnglishStrings
        "id", "in" -> IndonesianStrings
        else -> {
            val sysLang = Locale.getDefault().language.lowercase(Locale.ROOT)
            if (sysLang == "id" || sysLang == "in") IndonesianStrings else EnglishStrings
        }
    }
}
