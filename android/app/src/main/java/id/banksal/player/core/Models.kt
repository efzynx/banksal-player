package id.banksal.player.core

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class ApiEnvelope<T>(
    val ok: Boolean = false,
    val data: T? = null,
    val error: String? = null,
    val unauthorized: Boolean = false,
    @SerialName("account_id") val accountId: String? = null,
)

@Serializable
data class SavedAccount(
    val id: String = "",
    @SerialName("server_url") val serverUrl: String = "",
    val username: String = "",
    @SerialName("server_user_id") val serverUserId: Long = 0L,
    val tier: String = "free",
    val token: String = "",
    @SerialName("token_hint") val tokenHint: String = "",
    val active: Boolean = false,
)

/** Normalisasi nama tier server: alias lama `vvip` dipetakan ke `premium`, slug kustom dipertahankan. */
fun normalizeTier(raw: String): String {
    val norm = raw.trim().lowercase()
    return when (norm) {
        "" -> "free"
        "vvip" -> "premium"
        else -> norm
    }
}

@Serializable
data class ByoStorageSummary(
    val id: String = "",
    val label: String = "",
    val bucket: String = "",
    val prefix: String = "",
    val status: String = "",
    @SerialName("used_bytes") val usedBytes: Long? = null,
    @SerialName("track_count") val trackCount: Long? = null,
)

@Serializable
data class VaultQuota(
    val tier: String = "free",
    @SerialName("tier_name") val tierName: String = "",
    @SerialName("tier_color") val tierColor: String = "",
    @SerialName("used_bytes") val usedBytes: Long = 0,
    @SerialName("quota_bytes") val quotaBytes: Long = 0,
    @SerialName("quota_unlimited") val quotaUnlimited: Boolean = false,
    @SerialName("byo_enabled") val byoEnabled: Boolean = false,
    @SerialName("byo_active") val byoActive: Boolean = false,
    @SerialName("byo_storages") val byoStorages: List<ByoStorageSummary> = emptyList(),
)

@Serializable
data class VaultDeleteResult(
    val deleted: Int = 0,
    @SerialName("used_bytes") val usedBytes: Long = 0,
)

@Serializable
data class VaultMetadataUpdateResult(
    @SerialName("synced_to_server") val syncedToServer: Boolean = false,
    val title: String = "",
    val artist: String = "",
    val album: String = "",
    @SerialName("album_artist") val albumArtist: String = "",
    @SerialName("album_artist_updated") val albumArtistUpdated: Boolean = false,
    @SerialName("track_no") val trackNo: Int = 0,
)

fun shouldSendAlbumArtistUpdate(
    prevArtist: String,
    prevAlbumArtist: String,
    nextAlbumArtist: String,
): Boolean {
    val cleanPrevArtist = prevArtist.trim()
    val cleanPrevAlbumArtist = prevAlbumArtist.trim()
    val cleanNextAlbumArtist = nextAlbumArtist.trim()
    return cleanNextAlbumArtist != cleanPrevAlbumArtist ||
        (cleanNextAlbumArtist.isNotEmpty() && cleanNextAlbumArtist != cleanPrevArtist)
}

fun resolveNextAlbumArtist(
    prevArtist: String,
    prevAlbumArtist: String,
    nextArtist: String,
    result: VaultMetadataUpdateResult,
): String = when {
    result.albumArtistUpdated -> result.albumArtist
    nextArtist.trim() != prevArtist.trim() -> nextArtist.trim()
    else -> prevAlbumArtist
}

@Serializable
data class UserProfile(
    val id: Long = 0,
    val username: String = "",
    val display: String = "",
    val bio: String = "",
    val email: String = "",
    @SerialName("email_verified") val emailVerified: Boolean = false,
    @SerialName("pending_email") val pendingEmail: String = "",
    @SerialName("avatar_url") val avatarUrl: String = "",
    val role: String = "",
    val tier: String = "",
    @SerialName("tier_name") val tierName: String = "",
    @SerialName("tier_color") val tierColor: String = "",
    @SerialName("can_stream") val canStream: Boolean = true,
    @SerialName("can_download") val canDownload: Boolean = true,
    @SerialName("storage_quota_bytes") val storageQuotaBytes: Long = 0,
    @SerialName("storage_used_bytes") val storageUsedBytes: Long = 0,
    @SerialName("byo_storage_enabled") val byoStorageEnabled: Boolean = false,
    @SerialName("byo_active") val byoActive: Boolean = false,
) {
    val isOwner: Boolean get() = role.equals("owner", ignoreCase = true)
}

@Serializable
data class UsernameCheckResponse(
    val username: String = "",
    val valid: Boolean = false,
    val available: Boolean = false,
    val unchanged: Boolean = false,
    val reason: String = "",
)

@Serializable
data class ProfileUpdateResponse(
    val user: UserProfile = UserProfile(),
    @SerialName("verification_sent") val verificationSent: Boolean = false,
    @SerialName("pending_email") val pendingEmail: String = "",
    @SerialName("expires_at") val expiresAt: Long = 0L,
)

@Serializable
data class EmailRequestResponse(
    val ok: Boolean = false,
    @SerialName("pending_email") val pendingEmail: String = "",
    @SerialName("expires_at") val expiresAt: Long = 0L,
    val user: UserProfile = UserProfile(),
)

@Serializable
data class PasswordCodeResponse(
    val ok: Boolean = false,
    @SerialName("expires_at") val expiresAt: Long = 0L,
    @SerialName("email_masked") val emailMasked: String = "",
)

@Serializable
data class VaultVisibilityResult(
    val updated: Int = 0,
    val visibility: String = "private",
)

@Serializable
data class PeqFilter(
    val enabled: Boolean = true,
    @SerialName("filter_type") val filterType: String = "peaking",
    @SerialName("freq_hz") val freqHz: Float = 1000f,
    @SerialName("gain_db") val gainDb: Float = 0f,
    val q: Float = 1.41f,
)

@Serializable
data class AutoEqParseResult(
    val name: String = "",
    @SerialName("preamp_db") val preampDb: Float = 0f,
    val filters: List<PeqFilter> = emptyList(),
)

@Serializable
data class AppSettings(
    @SerialName("output_device") val outputDevice: String = "",
    @SerialName("direct_dac_device") val directDacDevice: String = "auto",
    @SerialName("exclusive_bit_perfect") val exclusiveBitPerfect: Boolean = false,
    @SerialName("bit_perfect_app_volume") val bitPerfectAppVolume: Boolean = true,
    @SerialName("bit_perfect_volume_mode") val bitPerfectVolumeMode: String = "auto",
    @SerialName("channel_mode") val channelMode: String = "auto",
    @SerialName("gapless_playback") val gaplessPlayback: Boolean = true,
    @SerialName("replay_gain_mode") val replayGainMode: String = "album",
    @SerialName("buffer_ms") val bufferMs: Int = 64,
    @SerialName("spin_disc") val spinDisc: Boolean = true,
    @SerialName("reduce_motion") val reduceMotion: Boolean = false,
    @SerialName("depth_aura") val depthAura: Boolean = true,
    @SerialName("browse_queue_inspector") val browseQueueInspector: Boolean = true,
    val theme: String = "system",
    @SerialName("ui_scale_pct") val uiScalePct: Int = 100,
    @SerialName("main_player_mode") val mainPlayerMode: String = "turntable",
    @SerialName("background_playback") val backgroundPlayback: Boolean = true,
    val volume: Float = 0.85f,
    val muted: Boolean = false,
    @SerialName("android_pcm_format") val androidPcmFormat: String = "auto",
    @SerialName("android_perf_mode") val androidPerfMode: String = "low_latency",
    @SerialName("local_music_enabled") val localMusicEnabled: Boolean = true,
    @SerialName("local_music_mode") val localMusicMode: String = "auto",
    @SerialName("local_music_folder") val localMusicFolder: String = "/storage/emulated/0/Music",
    @SerialName("local_skip_short_enabled") val localSkipShortEnabled: Boolean = true,
    @SerialName("local_min_duration_secs") val localMinDurationSecs: Int = 45,
    @SerialName("local_skip_banksal_folder") val localSkipBanksalFolder: Boolean = true,
    val language: String = "system",
    @SerialName("auto_lyrics_enabled") val autoLyricsEnabled: Boolean = true,
    @SerialName("color_scheme") val colorScheme: String = "amber",
    @SerialName("ui_style") val uiStyle: String = "default",
    @SerialName("cover_glow_enabled") val coverGlowEnabled: Boolean = true,
    @SerialName("eq_enabled") val eqEnabled: Boolean = false,
    @SerialName("eq_preset") val eqPreset: String = "flat",
    @SerialName("eq_preamp_db") val eqPreampDb: Float = 0f,
    @SerialName("eq_bands") val eqBands: List<Float> = List(10) { 0f },
    @SerialName("usb_hotplug_auto_switch") val usbHotplugAutoSwitch: Boolean = true,
    @SerialName("usb_detach_auto_pause") val usbDetachAutoPause: Boolean = true,
    @SerialName("auto_eject_dac_on_close") val autoEjectDacOnClose: Boolean = true,
    @SerialName("output_profiles_enabled") val outputProfilesEnabled: Boolean = true,
    @SerialName("active_output_profile_key") val activeOutputProfileKey: String = "",
    @SerialName("crossfade_secs") val crossfadeSecs: Int = 0,
    @SerialName("replay_gain_bypass_bit_perfect") val replayGainBypassBitPerfect: Boolean = true,
    @SerialName("eq_mode") val eqMode: String = "geq",
    @SerialName("peq_profile_name") val peqProfileName: String = "",
    @SerialName("peq_filters") val peqFilters: List<PeqFilter> = emptyList(),
    @SerialName("balance_lr_db") val balanceLrDb: Float = 0f,
    @SerialName("crossfeed_enabled") val crossfeedEnabled: Boolean = false,
    @SerialName("crossfeed_level") val crossfeedLevel: Float = 0.35f,
    @SerialName("remember_track_position") val rememberTrackPosition: Boolean = true,
    @SerialName("stream_prefetch_secs") val streamPrefetchSecs: Int = 10,
    @SerialName("stream_cache_max_mb") val streamCacheMaxMb: Int = 512,
    @SerialName("stream_cache_enabled") val streamCacheEnabled: Boolean = true,
    @SerialName("lyric_glow_pct") val lyricGlowPct: Int = 100,
    @SerialName("lyric_blur_pct") val lyricBlurPct: Int = 55,
    @SerialName("lyric_glow_mode") val lyricGlowMode: String = "word",
    @SerialName("lyric_lift_mode") val lyricLiftMode: String = "word",
    @SerialName("app_theme") val appTheme: String = "default",
    @SerialName("update_channel") val updateChannel: String = "stable",
    @SerialName("auto_check_updates") val autoCheckUpdates: Boolean = true,
    @SerialName("skipped_update_tag") val skippedUpdateTag: String = "",
    @SerialName("onboarding_completed") val onboardingCompleted: Boolean = false,
    @SerialName("guide_version") val guideVersion: Int = 0,
    @SerialName("seen_page_guides") val seenPageGuides: List<String> = emptyList(),
    @SerialName("announcement_notifications_enabled") val announcementNotificationsEnabled: Boolean = true,
)

@Serializable
data class UpdateAssetDto(
    val name: String = "",
    @SerialName("download_url") val downloadUrl: String = "",
    @SerialName("size_bytes") val sizeBytes: Long = 0L,
)

@Serializable
data class UpdateReleaseDto(
    val channel: String = "stable",
    @SerialName("tag_name") val tagName: String = "",
    val version: String = "",
    val name: String = "",
    val body: String = "",
    @SerialName("published_at") val publishedAt: String = "",
    @SerialName("html_url") val htmlUrl: String = "",
    val asset: UpdateAssetDto? = null,
    @SerialName("checksums_url") val checksumsUrl: String? = null,
    @SerialName("checksums_sig_url") val checksumsSigUrl: String? = null,
)

@Serializable
data class UpdateCheckResultDto(
    val status: String = "up_to_date",
    val channel: String = "stable",
    @SerialName("current_version") val currentVersion: String = "1.0.0",
    @SerialName("current_is_prerelease") val currentIsPrerelease: Boolean = false,
    val release: UpdateReleaseDto? = null,
    @SerialName("checked_at") val checkedAt: Long = 0L,
    @SerialName("from_cache") val fromCache: Boolean = false,
    @SerialName("can_install_in_place") val canInstallInPlace: Boolean = false,
    @SerialName("signature_ready") val signatureReady: Boolean = false,
    val message: String = "",
)

@Serializable
data class UpdateProgressDto(
    val stage: String = "idle",
    @SerialName("downloaded_bytes") val downloadedBytes: Long = 0L,
    @SerialName("total_bytes") val totalBytes: Long = 0L,
    val message: String = "",
)

@Serializable
data class AnnouncementDto(
    val id: Long = 0L,
    @SerialName("title_en") val titleEn: String = "",
    @SerialName("title_id") val titleId: String = "",
    @SerialName("body_en") val bodyEn: String = "",
    @SerialName("body_id") val bodyId: String = "",
    val severity: String = "info",
    val kind: String = "general",
    @SerialName("action_label") val actionLabel: String = "",
    @SerialName("action_url") val actionUrl: String = "",
    @SerialName("new_server_url") val newServerUrl: String = "",
    val pinned: Boolean = false,
    val dismissible: Boolean = true,
    @SerialName("updated_at") val updatedAt: Long = 0L,
    @SerialName("is_read") val isRead: Boolean = false,
    @SerialName("is_dismissed") val isDismissed: Boolean = false,
) {
    fun localizedTitle(en: Boolean): String =
        if (en) titleEn.ifBlank { titleId } else titleId.ifBlank { titleEn }

    fun localizedBody(en: Boolean): String =
        if (en) bodyEn.ifBlank { bodyId } else bodyId.ifBlank { bodyEn }

    fun safeActionUrl(): String? = safeHttpsUrl(actionUrl)
    fun safeNewServerUrl(): String? =
        if (kind.equals("migration", ignoreCase = true)) safeHttpsUrl(newServerUrl) else null
}

@Serializable
data class AnnouncementsResponseDto(
    val announcements: List<AnnouncementDto> = emptyList(),
    @SerialName("unread_count") val unreadCount: Int = 0,
)

private fun safeHttpsUrl(raw: String): String? {
    val trimmed = raw.trim()
    if (trimmed.isEmpty() || !trimmed.startsWith("https://", ignoreCase = true)) return null
    val uri = android.net.Uri.parse(trimmed)
    return if (uri.scheme.equals("https", true) && !uri.host.isNullOrBlank() && uri.userInfo.isNullOrEmpty()) {
        trimmed.trimEnd('/')
    } else {
        null
    }
}

@Serializable
data class InitPayload(
    val version: String = "1.0.0",
    val settings: AppSettings = AppSettings(),
    val account: SavedAccount? = null,
)

@Serializable
data class PlayerTrack(
    val id: String = "",
    val title: String = "",
    val artist: String = "",
    val album: String = "",
    @SerialName("album_artist") val albumArtist: String = "",
    @SerialName("track_no") val trackNo: Int = 0,
    @SerialName("disc_no") val discNo: Int = 1,
    val year: Int = 0,
    @SerialName("duration_ms") val durationMs: Long = 0,
    val duration: Long = 0,
    val codec: String = "flac",
    val container: String = "",
    val quality: String = "",
    @SerialName("sample_rate") val sampleRate: Int = 44100,
    @SerialName("bit_depth") val bitDepth: Int = 16,
    val channels: Int = 2,
    val bitrate: Long = 0,
    @SerialName("size_bytes") val sizeBytes: Long = 0,
    val isrc: String = "",
    @SerialName("cover_hash") val coverHash: String = "",
    @SerialName("cover_url") val coverUrl: String = "",
    val scope: String = "global",
    val visibility: String = "",
    @SerialName("download_allowed") val downloadAllowed: Boolean = true,
    @SerialName("download_deny_reason") val downloadDenyReason: String = "",
    @SerialName("owner_user_id") val ownerUserId: Long = 0L,
    @SerialName("owner_username") val ownerUsername: String = "",
    @SerialName("owner_display") val ownerDisplay: String = "",
    @SerialName("storage_id") val storageId: String? = null,
    @SerialName("has_lyrics") val hasLyrics: Boolean = false,
    @SerialName("lyrics_synced") val lyricsSynced: Boolean = false,
    val favorite: Boolean = false,
    @SerialName("added_at") val addedAt: Long = 0,
    @SerialName("replay_gain_track_db") val replayGainTrackDb: Float? = null,
    @SerialName("replay_gain_album_db") val replayGainAlbumDb: Float? = null,
    @SerialName("playlist_position") val playlistPosition: Int? = null,
) {
    val isLossless: Boolean
        get() {
            val c = codec.trim().lowercase()
            if (c.isEmpty()) {
                val ct = container.trim().lowercase()
                if (ct == "m4a" || ct == "mp4") {
                    val q = quality.trim().lowercase()
                    return q in setOf("lossless", "hi-res", "hi_res", "hi-res lossless", "hi_res_lossless")
                }
                return ct !in setOf("mp3", "aac", "opus", "ogg", "vorbis", "wma", "webm")
            }
            return c in setOf("flac", "alac", "wav", "aiff", "aif", "dsd", "dsf", "dff", "pcm")
        }

    val isHiRes: Boolean
        get() = isLossless && (bitDepth > 16 || sampleRate > 48000)

    val displayQualityLabel: String
        get() = when {
            isHiRes -> "Hi-Res Lossless"
            isLossless -> "Lossless"
            else -> codec.uppercase().ifBlank { quality.ifBlank { "Lossy" } }
        }

    val isPersonalVaultTrack: Boolean
        get() = scope == "personal"

    val isStreamOnly: Boolean
        get() = isPersonalVaultTrack && visibility == "public_stream"

    val isPublicVaultTrack: Boolean
        get() = isPersonalVaultTrack && (visibility == "public_stream" || visibility == "public_download")

    /** Kredit pemilik untuk track Vault yang dibagikan ke katalog publik. */
    val publicVaultCredit: String
        get() {
            if (!isPublicVaultTrack) return ""
            val display = ownerDisplay.trim()
            val username = ownerUsername.trim()
            return when {
                display.isNotEmpty() && username.isNotEmpty() && !display.equals(username, ignoreCase = true) ->
                    "$display (@$username)"
                username.isNotEmpty() -> "@$username"
                display.isNotEmpty() -> display
                else -> ""
            }
        }

    /** Alasan penolakan unduhan yang membedakan kebijakan pemilik Vault vs batas tier. */
    fun downloadDenial(userCanDownload: Boolean, isOwnVault: Boolean = false): DownloadDenial {
        if (id.startsWith("local::") || scope == "local") return DownloadDenial.LOCAL
        if (isOwnVault) return DownloadDenial.ALLOWED
        val reason = downloadDenyReason.trim().lowercase()
        if (reason == "owner_stream_only") return DownloadDenial.OWNER_STREAM_ONLY
        if (reason == "tier_upgrade_required") return DownloadDenial.TIER_UPGRADE_REQUIRED
        if (isStreamOnly || !downloadAllowed) return DownloadDenial.OWNER_STREAM_ONLY
        if (!userCanDownload) return DownloadDenial.TIER_UPGRADE_REQUIRED
        return DownloadDenial.ALLOWED
    }

    /** Gate unduhan: track lokal dan Vault milik sendiri selalu boleh; track lain butuh izin tier + kebijakan visibilitas. */
    fun isDownloadPermitted(userCanDownload: Boolean, isOwnVault: Boolean = false): Boolean {
        val denial = downloadDenial(userCanDownload, isOwnVault)
        return denial == DownloadDenial.ALLOWED || denial == DownloadDenial.LOCAL
    }

    val shortSpec: String
        get() = if (bitDepth > 0 && sampleRate > 0) {
            val khz = sampleRate / 1000.0
            val rounded = kotlin.math.round(khz)
            if (kotlin.math.abs(khz - rounded) < 0.05) {
                "$bitDepth/${rounded.toInt()}"
            } else {
                "$bitDepth/${"%.1f".format(khz)}"
            }
        } else {
            codec.uppercase().ifEmpty { "FLAC" }
        }
}

enum class DownloadDenial {
    ALLOWED,
    LOCAL,
    OWNER_STREAM_ONLY,
    TIER_UPGRADE_REQUIRED,
}

@Serializable
data class AlbumSummary(
    val album: String = "",
    val artist: String = "",
    val year: Int = 0,
    @SerialName("cover_hash") val coverHash: String = "",
    @SerialName("cover_url") val coverUrl: String = "",
    @SerialName("track_count") val trackCount: Long = 0,
    @SerialName("duration_ms") val durationMs: Long = 0,
    val scope: String = "global",
    @SerialName("added_at") val addedAt: Long = 0,
)

@Serializable
data class ArtistSummary(
    val artist: String = "",
    @SerialName("album_count") val albumCount: Long = 0,
    @SerialName("track_count") val trackCount: Long = 0,
    @SerialName("cover_hash") val coverHash: String = "",
    @SerialName("cover_url") val coverUrl: String = "",
)

@Serializable
data class LibraryPayload(
    val tracks: List<PlayerTrack> = emptyList(),
    val artists: List<ArtistSummary> = emptyList(),
    val albums: List<AlbumSummary> = emptyList(),
)

@Serializable
data class LyricWord(
    @SerialName("start_ms") val startMs: Long = 0,
    @SerialName("end_ms") val endMs: Long = 0,
    val text: String = "",
)

@Serializable
data class LyricLine(
    @SerialName("time_ms") val timeMs: Long = 0,
    val text: String = "",
    val words: List<LyricWord> = emptyList(),
    @SerialName("end_ms") val endMs: Long? = null,
)

@Serializable
data class LyricsPayload(
    val lines: List<LyricLine> = emptyList(),
    val text: String = "",
    val source: String = "",
)

@Serializable
data class CachedTrackEntry(
    val track: PlayerTrack = PlayerTrack(),
    @SerialName("local_path") val localPath: String = "",
    @SerialName("size_bytes") val sizeBytes: Long = 0,
    @SerialName("cached_at") val cachedAt: Long = 0,
)

@Serializable
data class OfflinePayload(
    val entries: List<CachedTrackEntry> = emptyList(),
    @SerialName("total_bytes") val totalBytes: Long = 0,
    @SerialName("cache_dir") val cacheDir: String = "",
)

@Serializable
data class DownloadProgressItem(
    @SerialName("downloaded_bytes") val downloadedBytes: Long = 0,
    @SerialName("total_bytes") val totalBytes: Long = 0,
)

@Serializable
data class PlaylistSummary(
    val id: String = "",
    val name: String = "",
    val description: String = "",
    @SerialName("track_count") val trackCount: Long = 0,
    @SerialName("updated_at") val updatedAt: Long = 0,
)

@Serializable
data class PlaylistDetailPayload(
    val playlist: PlaylistSummary = PlaylistSummary(),
    val tracks: List<PlayerTrack> = emptyList(),
)

@Serializable
data class UploadProgressItem(
    @SerialName("task_id") val taskId: String = "",
    val filename: String = "",
    @SerialName("uploaded_bytes") val uploadedBytes: Long = 0,
    @SerialName("total_bytes") val totalBytes: Long = 0,
    val stage: String = "uploading",
)

@Serializable
data class UploadResumeResult(
    val status: String = "completed",
    @SerialName("upload_id") val uploadId: String = "",
    val offset: Long = 0,
    @SerialName("total_size") val totalSize: Long = 0,
    @SerialName("avg_bps") val avgBps: Long = 0,
    @SerialName("had_slow_chunk") val hadSlowChunk: Boolean = false,
    @SerialName("had_retry") val hadRetry: Boolean = false,
) {
    fun adaptiveCooldownMs(nextRemainingBytes: Long): Long = when {
        hadSlowChunk || hadRetry -> 3_000L
        nextRemainingBytes in 1L..(2L * 1024L * 1024L) -> 0L
        avgBps >= 2L * 1024L * 1024L -> 500L
        else -> 1_000L
    }
}

@Serializable
data class TopArtistStat(
    val artist: String = "",
    val plays: Long = 0,
    val ratio: Float = 0f,
)

@Serializable
data class TopSongStat(
    val track: PlayerTrack = PlayerTrack(),
    val plays: Long = 0,
    val ratio: Float = 0f,
)

@Serializable
data class ListeningChartPoint(
    val key: String = "",
    val label: String = "",
    val plays: Long = 0,
    @SerialName("listen_ms") val listenMs: Long = 0,
    @SerialName("hires_plays") val hiresPlays: Long = 0,
    @SerialName("hires_listen_ms") val hiresListenMs: Long = 0,
)

@Serializable
data class ProfileStatsPayload(
    val period: String = "",
    @SerialName("total_plays") val totalPlays: Long = 0,
    @SerialName("unique_tracks") val uniqueTracks: Long = 0,
    @SerialName("total_listen_ms") val totalListenMs: Long = 0,
    @SerialName("unique_artists") val uniqueArtists: Long = 0,
    @SerialName("hires_pct") val hiresPct: Int = 0,
    @SerialName("top_album") val topAlbum: String = "—",
    @SerialName("top_album_artist") val topAlbumArtist: String = "",
    @SerialName("top_album_plays") val topAlbumPlays: Long = 0,
    @SerialName("top_artists") val topArtists: List<TopArtistStat> = emptyList(),
    @SerialName("top_songs") val topSongs: List<TopSongStat> = emptyList(),
    val series: List<ListeningChartPoint> = emptyList(),
    @SerialName("history_capped") val historyCapped: Boolean = false,
)

@Serializable
data class DacDeviceInfo(
    @SerialName("hw_id") val hwId: String = "",
    val name: String = "",
    val subtitle: String = "",
    @SerialName("rates_label") val ratesLabel: String = "",
    @SerialName("is_usb") val isUsb: Boolean = false,
    @SerialName("profile_key") val profileKey: String = "",
)

@Serializable
data class OutputDeviceProfile(
    @SerialName("profile_key") val profileKey: String = "",
    @SerialName("display_name") val displayName: String = "",
    @SerialName("output_kind") val outputKind: String = "speaker",
    @SerialName("exclusive_bit_perfect") val exclusiveBitPerfect: Boolean = false,
    @SerialName("bit_perfect_app_volume") val bitPerfectAppVolume: Boolean = true,
    @SerialName("bit_perfect_volume_mode") val bitPerfectVolumeMode: String = "auto",
    @SerialName("safe_volume") val safeVolume: Float = 0.7f,
    @SerialName("eq_enabled") val eqEnabled: Boolean = false,
    @SerialName("eq_preset") val eqPreset: String = "flat",
    @SerialName("updated_at") val updatedAt: Long = 0L,
)

@Serializable
data class ActivateOutputProfilePayload(
    val profile: OutputDeviceProfile = OutputDeviceProfile(),
    val settings: AppSettings = AppSettings(),
    val player: PlayerStatePayload = PlayerStatePayload(),
)

@Serializable
data class AudioSnapshot(
    val status: String = "stopped",
    @SerialName("position_ms") val positionMs: Long = 0,
    @SerialName("duration_ms") val durationMs: Long = 0,
    @SerialName("codec_name") val codecName: String = "FLAC",
    @SerialName("sample_rate") val sampleRate: Int = 0,
    @SerialName("source_bit_depth") val sourceBitDepth: Int = 16,
    val channels: Int = 2,
    @SerialName("pcm_data_rate_kbps") val pcmDataRateKbps: Int = 0,
    @SerialName("output_sample_rate") val outputSampleRate: Int = 0,
    @SerialName("output_bit_depth") val outputBitDepth: Int = 16,
    @SerialName("output_channels") val outputChannels: Int = 2,
    @SerialName("output_format") val outputFormat: String = "F32",
    @SerialName("output_api") val outputApi: String = "AAudio",
    @SerialName("buffer_ms") val bufferMs: Int = 64,
    @SerialName("buffer_frames") val bufferFrames: Int = 0,
    @SerialName("channel_mode") val channelMode: String = "Auto",
    @SerialName("volume_status") val volumeStatus: String = "—",
    @SerialName("os_mixer_status") val osMixerStatus: String = "—",
    @SerialName("bit_perfect_active") val bitPerfectActive: Boolean = false,
    @SerialName("direct_exclusive_active") val directExclusiveActive: Boolean = false,
    @SerialName("app_volume_enabled") val appVolumeEnabled: Boolean = false,
    val resampling: Boolean = false,
    @SerialName("bit_perfect_reason") val bitPerfectReason: String = "",
    @SerialName("eq_status") val eqStatus: String = "Nonaktif",
    @SerialName("uac_hw_volume") val uacHwVolume: Boolean = false,
    @SerialName("gapless_ready") val gaplessReady: Boolean = false,
    @SerialName("buffer_fill_pct") val bufferFillPct: Int = 0,
    @SerialName("played_frames") val playedFrames: Long = 0,
    @SerialName("uac_hw_vol_min_db") val uacHwVolMinDb: Float = 0f,
    @SerialName("uac_hw_vol_max_db") val uacHwVolMaxDb: Float = 0f,
    @SerialName("uac_hw_vol_step_db") val uacHwVolStepDb: Float = 0f,
    @SerialName("uac_hw_vol_cur_db") val uacHwVolCurDb: Float = 0f,
    @SerialName("uac_hw_vol_channels") val uacHwVolChannels: String = "",
    @SerialName("usb_sync_mode") val usbSyncMode: String = "",
    @SerialName("usb_bus_speed") val usbBusSpeed: String = "",
    @SerialName("output_device") val outputDevice: String = "",
    @SerialName("replay_gain_status") val replayGainStatus: String = "Nonaktif",
    @SerialName("dsp_fx_status") val dspFxStatus: String = "Flat",
    @SerialName("stream_buffered_ahead_ms") val streamBufferedAheadMs: Long = 0L,
    @SerialName("stream_from_cache") val streamFromCache: Boolean = false,
    @SerialName("stream_range_supported") val streamRangeSupported: Boolean = false,
    @SerialName("last_error") val lastError: String? = null,
) {
    val isPlaying: Boolean get() = status == "playing"
    val isLoading: Boolean get() = status == "loading"
    val isPaused: Boolean get() = status == "paused"
    val isStopped: Boolean get() = status == "stopped" || status == "ended"
}

@Serializable
data class PlayerStatePayload(
    val snapshot: AudioSnapshot = AudioSnapshot(),
    @SerialName("current_track") val currentTrack: PlayerTrack? = null,
    val queue: List<PlayerTrack> = emptyList(),
    @SerialName("queue_index") val queueIndex: Int = -1,
    @SerialName("shuffle_on") val shuffleOn: Boolean = false,
    @SerialName("repeat_on") val repeatOn: Boolean = false,
    @SerialName("repeat_mode") val repeatMode: String = "off",
    val volume: Float = 0.85f,
    val muted: Boolean = false,
    @SerialName("current_cached") val currentCached: Boolean = false,
    @SerialName("current_cover_path") val currentCoverPath: String? = null,
    @SerialName("quality_label") val qualityLabel: String = "Lossless",
    @SerialName("is_hires") val isHires: Boolean = false,
    @SerialName("spec_detail") val specDetail: String = "",
    @SerialName("resume_applied_ms") val resumeAppliedMs: Long? = null,
)

@Serializable
data class StreamCacheStats(
    val entries: Int = 0,
    @SerialName("bytes_used") val bytesUsed: Long = 0L,
    @SerialName("max_bytes") val maxBytes: Long = 0L,
)

@Serializable
data class TrackProgressPayload(
    @SerialName("position_ms") val positionMs: Long = 0L,
    @SerialName("duration_ms") val durationMs: Long = 0L,
    @SerialName("updated_at") val updatedAt: Long = 0L,
)

@Serializable
data class BillingPlan(
    val slug: String = "",
    val name: String = "",
    @SerialName("badge_color") val badgeColor: String = "neutral",
    @SerialName("sort_order") val sortOrder: Int = 0,
    val description: String = "",
    @SerialName("price_monthly_idr") val priceMonthlyIdr: Long = 0L,
    @SerialName("price_yearly_idr") val priceYearlyIdr: Long = 0L,
    @SerialName("can_stream") val canStream: Boolean = true,
    @SerialName("can_download") val canDownload: Boolean = false,
    @SerialName("exempt_stream_quota") val exemptStreamQuota: Boolean = false,
    @SerialName("daily_track_quota") val dailyTrackQuota: Int = 0,
    @SerialName("byo_enabled") val byoEnabled: Boolean = false,
    @SerialName("vault_quota_gb") val vaultQuotaGb: Int = 0,
    @SerialName("vault_unlimited") val vaultUnlimited: Boolean = false,
)

@Serializable
data class BillingBYOAddon(
    val enabled: Boolean = false,
    @SerialName("price_idr") val priceIdr: Long = 0L,
    @SerialName("billing_period") val billingPeriod: String = "once",
)

@Serializable
data class BillingPlansPayload(
    @SerialName("billing_enabled") val billingEnabled: Boolean = false,
    @SerialName("donation_min_idr") val donationMinIdr: Long = 10_000L,
    @SerialName("donation_max_idr") val donationMaxIdr: Long = 10_000_000L,
    @SerialName("byo_addon") val byoAddon: BillingBYOAddon? = null,
    val plans: List<BillingPlan> = emptyList(),
)

@Serializable
data class BillingChannel(
    val code: String = "",
    val name: String = "",
    val type: String = "",
    @SerialName("image_url") val imageUrl: String = "",
)

@Serializable
data class BillingChannelsPayload(
    @SerialName("billing_enabled") val billingEnabled: Boolean = false,
    val channels: List<BillingChannel> = emptyList(),
)

@Serializable
data class BillingInstrument(
    val kind: String = "",
    @SerialName("channel_code") val channelCode: String = "",
    @SerialName("qr_string") val qrString: String = "",
    @SerialName("qr_image_url") val qrImageUrl: String = "",
    @SerialName("merchant_name") val merchantName: String = "",
    @SerialName("merchant_city") val merchantCity: String = "",
    @SerialName("bank_code") val bankCode: String = "",
    @SerialName("va_number") val vaNumber: String = "",
    @SerialName("payment_code") val paymentCode: String = "",
    @SerialName("action_url") val actionUrl: String = "",
    @SerialName("expires_at_ms") val expiresAtMs: Long = 0L,
)

@Serializable
data class BillingOrder(
    val id: String = "",
    val provider: String = "",
    val kind: String = "",
    @SerialName("tier_slug") val tierSlug: String = "",
    @SerialName("billing_period") val billingPeriod: String = "",
    @SerialName("base_amount_idr") val baseAmountIdr: Long = 0L,
    @SerialName("unique_code") val uniqueCode: Int = 0,
    @SerialName("amount_idr") val amountIdr: Long = 0L,
    @SerialName("channel_code") val channelCode: String = "",
    val status: String = "",
    @SerialName("mayar_transaction_id") val mayarTransactionId: String = "",
    @SerialName("payment_link") val paymentLink: String = "",
    val instrument: BillingInstrument? = null,
    @SerialName("instrument_expires_at") val instrumentExpiresAt: Long = 0L,
    @SerialName("invoice_expires_at") val invoiceExpiresAt: Long = 0L,
    @SerialName("period_start") val periodStart: Long = 0L,
    @SerialName("period_end") val periodEnd: Long = 0L,
    @SerialName("payer_note") val payerNote: String = "",
    @SerialName("reviewed_at") val reviewedAt: Long = 0L,
    @SerialName("last_error") val lastError: String = "",
    val reused: Boolean = false,
    @SerialName("created_at") val createdAt: Long = 0L,
    @SerialName("updated_at") val updatedAt: Long = 0L,
)

@Serializable
data class BillingSubscription(
    @SerialName("user_id") val userId: Long = 0L,
    @SerialName("tier_slug") val tierSlug: String = "",
    val status: String = "",
    @SerialName("billing_period") val billingPeriod: String = "",
    @SerialName("current_period_start") val currentPeriodStart: Long = 0L,
    @SerialName("current_period_end") val currentPeriodEnd: Long = 0L,
    @SerialName("grace_until") val graceUntil: Long = 0L,
)

@Serializable
data class BillingSubscriptionPayload(
    @SerialName("billing_enabled") val billingEnabled: Boolean = false,
    @SerialName("is_owner") val isOwner: Boolean = false,
    val tier: String = "",
    @SerialName("tier_name") val tierName: String = "",
    @SerialName("tier_color") val tierColor: String = "neutral",
    @SerialName("tier_sort_order") val tierSortOrder: Int = 0,
    @SerialName("tier_price_monthly_idr") val tierPriceMonthlyIdr: Long = 0L,
    @SerialName("tier_source") val tierSource: String = "manual",
    @SerialName("access_active") val accessActive: Boolean = false,
    @SerialName("in_grace") val inGrace: Boolean = false,
    @SerialName("byo_active") val byoActive: Boolean = false,
    @SerialName("byo_purchased") val byoPurchased: Boolean = false,
    @SerialName("byo_purchased_at") val byoPurchasedAt: Long = 0L,
    @SerialName("byo_permanent") val byoPermanent: Boolean = false,
    @SerialName("byo_source") val byoSource: String = "none",
    val subscription: BillingSubscription? = null,
)

@Serializable
data class QrMatrixPayload(
    val width: Int = 0,
    val modules: String = "",
)

fun formatMs(ms: Long): String {
    val totalSecs = (ms.coerceAtLeast(0L) / 1000L)
    val mins = totalSecs / 60
    val secs = totalSecs % 60
    return "%02d:%02d".format(mins, secs)
}

fun formatBytes(bytes: Long): String {
    val b = bytes.coerceAtLeast(0L)
    return when {
        b >= 1_073_741_824L -> "%.1f GB".format(b / 1_073_741_824.0)
        b >= 1_048_576L -> "%.0f MB".format(b / 1_048_576.0)
        b >= 1024L -> "%.0f KB".format(b / 1024.0)
        else -> "$b B"
    }
}

fun formatBytesPrecise(bytes: Long): String {
    val b = bytes.coerceAtLeast(0L)
    return when {
        b >= 1_073_741_824L -> "%.2f GB".format(b / 1_073_741_824.0)
        b >= 1_048_576L -> "%.1f MB".format(b / 1_048_576.0)
        b >= 1024L -> "%.0f KB".format(b / 1024.0)
        else -> "$b B"
    }
}

fun formatHzKhz(hz: Int): String {
    if (hz <= 0) return "—"
    if (hz < 1000) return "$hz kHz"
    val khz = hz / 1000.0
    val rounded = kotlin.math.round(khz)
    return if (kotlin.math.abs(khz - rounded) < 0.05) {
        "${rounded.toInt()} kHz"
    } else {
        "%.1f kHz".format(khz)
    }
}

fun formatListenDuration(totalMs: Long, isEnglish: Boolean = false): String {
    val mins = (totalMs.coerceAtLeast(0L) / 60_000L)
    return if (mins >= 60L) {
        val h = mins / 60L
        val m = mins % 60L
        if (isEnglish) "${h}h ${m}m" else "${h}j ${m}m"
    } else {
        "${mins}m"
    }
}
