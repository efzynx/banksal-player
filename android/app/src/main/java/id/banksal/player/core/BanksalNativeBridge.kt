package id.banksal.player.core

import android.content.Context
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/**
 * Jembatan JNI langsung ke `libbanksal_mobile_ffi.so` (Rust `banksal-core`).
 */
object BanksalNativeBridge {
    init {
        System.loadLibrary("banksal_mobile_ffi")
    }

    val json = Json {
        ignoreUnknownKeys = true
        encodeDefaults = true
        isLenient = true
    }

    @JvmStatic private external fun nativeInit(context: Context, dataDir: String): String
    @JvmStatic private external fun nativeLogin(server: String, user: String, pass: String): String
    @JvmStatic private external fun nativeLoginToken(server: String, token: String): String
    @JvmStatic private external fun nativeLogout(): String
    @JvmStatic private external fun nativeVaultQuota(): String
    @JvmStatic private external fun nativeLoadLibrary(scope: String, query: String): String
    @JvmStatic private external fun nativeLoadAlbumDetail(artist: String, album: String, scope: String): String
    @JvmStatic private external fun nativeLoadArtistTracks(artist: String, scope: String): String
    @JvmStatic private external fun nativeScanLocalMusic(mode: String, customFolders: String, minSecs: Int): String
    @JvmStatic private external fun nativeFetchCoverPath(coverHash: String): String
    @JvmStatic private external fun nativeFetchLyrics(trackId: String): String
    @JvmStatic private external fun nativeFetchLyricsFromSource(trackId: String, provider: String): String
    @JvmStatic private external fun nativePlayQueue(tracksJson: String, index: Int, startPosMs: Long): String
    @JvmStatic private external fun nativePlayQueueIndex(index: Int): String
    @JvmStatic private external fun nativeTogglePlay(): String
    @JvmStatic private external fun nativePause(): String
    @JvmStatic private external fun nativeResume(): String
    @JvmStatic private external fun nativeStopAndRelease(): String
    @JvmStatic private external fun nativeFocusLossRelease(): String
    @JvmStatic private external fun nativeNext(): String
    @JvmStatic private external fun nativePrev(): String
    @JvmStatic private external fun nativeSeekMs(ms: Long): String
    @JvmStatic private external fun nativeSetVolume(vol: Float): String
    @JvmStatic private external fun nativeSetMuted(muted: Boolean): String
    @JvmStatic private external fun nativeSetShuffle(on: Boolean): String
    @JvmStatic private external fun nativeSetRepeatMode(mode: String): String
    @JvmStatic private external fun nativeGetPlayerState(): String
    @JvmStatic private external fun nativeRestorePlaybackSession(): String
    @JvmStatic private external fun nativeSavePlaybackSession(): String
    @JvmStatic private external fun nativeClearPlaybackSession(): String
    @JvmStatic private external fun nativeSaveTrackProgress(trackKey: String, positionMs: Long, durationMs: Long): String
    @JvmStatic private external fun nativeGetTrackProgress(trackKey: String): String
    @JvmStatic private external fun nativeClearTrackProgress(trackKey: String): String
    @JvmStatic private external fun nativeSetStreamCacheSettings(prefetchSecs: Int, maxMb: Int, enabled: Boolean): String
    @JvmStatic private external fun nativeStreamCacheStats(): String
    @JvmStatic private external fun nativeClearStreamCache(): String
    @JvmStatic private external fun nativeGetSettings(): String
    @JvmStatic private external fun nativeSaveSettings(settingsJson: String): String
    @JvmStatic private external fun nativeListDacDevices(): String
    @JvmStatic private external fun nativeRequestUsbPermission(hwId: String): String
    @JvmStatic private external fun nativeToggleFavorite(trackId: String, favorite: Boolean): String
    @JvmStatic private external fun nativeToggleCache(trackJson: String): String
    @JvmStatic private external fun nativeListOffline(): String
    @JvmStatic private external fun nativeRemoveOffline(trackId: String): String
    @JvmStatic private external fun nativeClearCache(): String
    @JvmStatic private external fun nativeEnqueueNext(trackJson: String): String
    @JvmStatic private external fun nativeGetCachedTrackPath(trackId: String): String
    @JvmStatic private external fun nativeGetCachedTrackPathFor(accountId: String, trackId: String): String
    @JvmStatic private external fun nativeUpdateCachedTrackPath(trackId: String, newPath: String): String
    @JvmStatic private external fun nativeUpdateCachedTrackPathFor(accountId: String, trackId: String, newPath: String): String
    @JvmStatic private external fun nativeGetDownloadProgress(): String
    @JvmStatic private external fun nativeListFavorites(): String
    @JvmStatic private external fun nativeListPlaylists(): String
    @JvmStatic private external fun nativeGetPlaylist(id: String): String
    @JvmStatic private external fun nativeCreatePlaylist(name: String, description: String): String
    @JvmStatic private external fun nativeUpdatePlaylist(id: String, name: String, description: String): String
    @JvmStatic private external fun nativeDeletePlaylist(id: String): String
    @JvmStatic private external fun nativeAddTrackToPlaylist(playlistId: String, trackId: String): String
    @JvmStatic private external fun nativeRemoveTrackFromPlaylist(playlistId: String, position: Int): String
    @JvmStatic private external fun nativeListAccounts(): String
    @JvmStatic private external fun nativeSwitchAccount(accountId: String): String
    @JvmStatic private external fun nativeRemoveAccount(accountId: String): String
    @JvmStatic private external fun nativeGetProfileStats(): String
    @JvmStatic private external fun nativeGetProfileStatsPeriod(
        limit: Int,
        period: String,
        tzOffsetMinutes: Int,
        tzIana: String,
    ): String
    @JvmStatic private external fun nativeConsumeAuthExpiredAccount(): String

    @Volatile
    var onSessionExpired: ((String?) -> Unit)? = null
    @JvmStatic private external fun nativeGetProfile(): String
    @JvmStatic private external fun nativeUpdateProfile(displayName: String, bio: String, email: String): String
    @JvmStatic private external fun nativeSetResolvedLocale(isEnglish: Boolean): String
    @JvmStatic private external fun nativeCheckUsername(username: String): String
    @JvmStatic private external fun nativeChangeUsername(username: String, currentPassword: String): String
    @JvmStatic private external fun nativeUpdateProfileV2(
        displayName: String,
        bio: String,
        email: String,
        currentPassword: String,
    ): String
    @JvmStatic private external fun nativeRequestEmailBind(email: String, currentPassword: String): String
    @JvmStatic private external fun nativeConfirmEmailBind(code: String): String
    @JvmStatic private external fun nativeCancelPendingEmail(): String
    @JvmStatic private external fun nativeRequestPasswordChangeCode(): String
    @JvmStatic private external fun nativeChangePassword(currentPassword: String, newPassword: String): String
    @JvmStatic private external fun nativeChangePasswordWithCode(
        currentPassword: String,
        newPassword: String,
        code: String,
    ): String
    @JvmStatic private external fun nativeRequestPasswordReset(serverUrl: String, email: String): String
    @JvmStatic private external fun nativeConfirmPasswordReset(
        serverUrl: String,
        email: String,
        code: String,
        newPassword: String,
    ): String
    @JvmStatic private external fun nativeUploadAvatar(filePath: String): String
    @JvmStatic private external fun nativeDeleteAvatar(): String
    @JvmStatic private external fun nativeFetchAvatarPath(userId: Long, version: String): String
    @JvmStatic private external fun nativeDeleteVaultTracks(trackIdsJson: String, deleteFile: Boolean): String
    @JvmStatic private external fun nativeUpdateVaultVisibility(trackIdsJson: String, visibility: String): String
    @JvmStatic private external fun nativeUploadVaultFile(localPath: String, filename: String): String
    @JvmStatic private external fun nativeUploadVaultFileV2(taskId: String, localPath: String, filename: String): String
    @JvmStatic private external fun nativeUploadVaultFileResumable(
        taskId: String,
        localPath: String,
        filename: String,
        resumeUploadId: String,
        resumeOffset: Long,
    ): String
    @JvmStatic private external fun nativeUploadVaultFileResumableTo(
        taskId: String,
        localPath: String,
        filename: String,
        resumeUploadId: String,
        resumeOffset: Long,
        storageId: String,
    ): String
    @JvmStatic private external fun nativeSetUploadPaused(taskId: String, paused: Boolean): String
    @JvmStatic private external fun nativeCancelUpload(taskId: String): String
    @JvmStatic private external fun nativeCancelUploadSession(taskId: String, savedUploadId: String): String
    @JvmStatic private external fun nativeGetUploadProgress(): String
    @JvmStatic private external fun nativeRemoveQueueIndex(index: Int): String
    @JvmStatic private external fun nativeMoveQueueItem(from: Int, to: Int): String
    @JvmStatic private external fun nativeClearUpcomingQueue(): String
    @JvmStatic private external fun nativeGetLyricOffset(trackId: String): String
    @JvmStatic private external fun nativeSetLyricOffset(trackId: String, offsetMs: Long): String
    @JvmStatic private external fun nativeListOutputProfiles(): String
    @JvmStatic private external fun nativeSaveOutputProfile(profileJson: String): String
    @JvmStatic private external fun nativeDeleteOutputProfile(profileKey: String): String
    @JvmStatic private external fun nativeActivateOutputProfile(
        profileKey: String,
        displayName: String,
        outputKind: String,
        directHwId: String,
    ): String
    @JvmStatic private external fun nativeUsbDacDetached(): String
    @JvmStatic private external fun nativeEjectUsbDac(): String
    @JvmStatic private external fun nativeParseAutoEq(rawText: String, profileName: String): String
    @JvmStatic private external fun nativeDeleteVaultTrack(trackId: String, deleteFile: Boolean): String
    @JvmStatic private external fun nativeUpdateVaultTrackMetadata(
        trackId: String,
        title: String,
        artist: String,
        album: String,
        albumArtist: String,
        updateAlbumArtist: Boolean,
        trackNo: Int,
    ): String
    @JvmStatic private external fun nativeBillingPlans(): String
    @JvmStatic private external fun nativeBillingChannels(): String
    @JvmStatic private external fun nativeBillingSubscription(): String
    @JvmStatic private external fun nativeBillingCheckout(reqJson: String): String
    @JvmStatic private external fun nativeBillingOrders(): String
    @JvmStatic private external fun nativeBillingOrder(orderId: String): String
    @JvmStatic private external fun nativeBillingConfirm(orderId: String, payerNote: String): String
    @JvmStatic private external fun nativeBillingCancel(orderId: String): String
    @JvmStatic private external fun nativeQrMatrix(payload: String): String
    @JvmStatic private external fun nativeCheckAppUpdate(
        channel: String,
        force: Boolean,
        installedVersion: String,
    ): String
    @JvmStatic private external fun nativeDownloadAppUpdate(releaseJson: String, destDir: String): String
    @JvmStatic private external fun nativeCancelAppUpdate(): String
    @JvmStatic private external fun nativeGetUpdateProgress(): String
    @JvmStatic private external fun nativeListAnnouncements(platform: String): String
    @JvmStatic private external fun nativeMarkAnnouncementRead(id: Long): String
    @JvmStatic private external fun nativeDismissAnnouncement(id: Long): String
    @JvmStatic private external fun nativeHasNotifiedAnnouncement(accountId: String, id: Long, updatedAt: Long): String
    @JvmStatic private external fun nativeMarkAnnouncementNotified(accountId: String, id: Long, updatedAt: Long): String
    @JvmStatic private external fun nativeClearAnnouncementState(accountId: String): String

    private inline fun <reified T> decode(raw: String): Result<T> {
        return try {
            val env = json.decodeFromString<ApiEnvelope<T>>(raw)
            if (env.ok && env.data != null) {
                Result.success(env.data)
            } else {
                if (env.unauthorized) {
                    onSessionExpired?.invoke(env.accountId)
                }
                Result.failure(IllegalStateException(env.error ?: "Kesalahan Rust Core"))
            }
        } catch (t: Throwable) {
            Result.failure(t)
        }
    }

    private fun decodeNullableString(raw: String): String? {
        return try {
            val env = json.decodeFromString<ApiEnvelope<String?>>(raw)
            if (env.ok) env.data else null
        } catch (_: Throwable) {
            null
        }
    }

    fun init(context: Context): Result<InitPayload> =
        decode(nativeInit(context.applicationContext, context.filesDir.absolutePath))

    fun login(server: String, user: String, pass: String): Result<SavedAccount> =
        decode(nativeLogin(server, user, pass))

    fun loginToken(server: String, token: String): Result<SavedAccount> =
        decode(nativeLoginToken(server, token))

    fun logout(): Result<Boolean> = decode(nativeLogout())

    fun vaultQuota(): Result<VaultQuota> = decode(nativeVaultQuota())

    fun loadLibrary(scope: String, query: String): Result<LibraryPayload> =
        decode(nativeLoadLibrary(scope, query))

    fun loadAlbumDetail(artist: String, album: String, scope: String): Result<List<PlayerTrack>> =
        decode(nativeLoadAlbumDetail(artist, album, scope))

    fun loadArtistTracks(artist: String, scope: String): Result<List<PlayerTrack>> =
        decode(nativeLoadArtistTracks(artist, scope))

    fun scanLocalMusic(mode: String, customFolders: String, minSecs: Int): Result<List<PlayerTrack>> =
        decode(nativeScanLocalMusic(mode, customFolders, minSecs))

    fun fetchCoverPath(coverHash: String): String? =
        decodeNullableString(nativeFetchCoverPath(coverHash))

    fun fetchLyrics(trackId: String): Result<LyricsPayload> =
        decode(nativeFetchLyrics(trackId))

    fun fetchLyricsFromSource(trackId: String, provider: String): Result<LyricsPayload> =
        decode(nativeFetchLyricsFromSource(trackId, provider))

    fun playQueue(tracks: List<PlayerTrack>, index: Int, startPosMs: Long = 0L): Result<PlayerStatePayload> {
        val raw = json.encodeToString(ListSerializer(PlayerTrack.serializer()), tracks)
        return decode(nativePlayQueue(raw, index, startPosMs))
    }

    fun playQueueIndex(index: Int): Result<PlayerStatePayload> = decode(nativePlayQueueIndex(index))
    fun togglePlay(): Result<PlayerStatePayload> = decode(nativeTogglePlay())
    fun pause(): Result<PlayerStatePayload> = decode(nativePause())
    fun resume(): Result<PlayerStatePayload> = decode(nativeResume())
    fun stopAndRelease(): Result<PlayerStatePayload> = decode(nativeStopAndRelease())
    fun focusLossRelease(): Result<PlayerStatePayload> = decode(nativeFocusLossRelease())
    fun next(): Result<PlayerStatePayload> = decode(nativeNext())
    fun prev(): Result<PlayerStatePayload> = decode(nativePrev())
    fun seekMs(ms: Long): Result<PlayerStatePayload> = decode(nativeSeekMs(ms))

    fun setVolume(vol: Float): Result<Float> = decode(nativeSetVolume(vol))
    fun setMuted(muted: Boolean): Result<Boolean> = decode(nativeSetMuted(muted))
    fun setShuffle(on: Boolean): Result<Boolean> = decode(nativeSetShuffle(on))
    fun setRepeatMode(mode: String): Result<String> = decode(nativeSetRepeatMode(mode))

    fun getPlayerState(): Result<PlayerStatePayload> = decode(nativeGetPlayerState())

    fun restorePlaybackSession(): Result<PlayerStatePayload> = decode(nativeRestorePlaybackSession())
    fun savePlaybackSession(): Result<Boolean> = decode(nativeSavePlaybackSession())
    fun clearPlaybackSession(): Result<Boolean> = decode(nativeClearPlaybackSession())
    fun saveTrackProgress(trackKey: String, positionMs: Long, durationMs: Long): Result<Boolean> =
        decode(nativeSaveTrackProgress(trackKey, positionMs, durationMs))
    fun getTrackProgress(trackKey: String): Result<TrackProgressPayload> = decode(nativeGetTrackProgress(trackKey))
    fun clearTrackProgress(trackKey: String): Result<Boolean> = decode(nativeClearTrackProgress(trackKey))
    fun setStreamCacheSettings(prefetchSecs: Int, maxMb: Int, enabled: Boolean): Result<AppSettings> =
        decode(nativeSetStreamCacheSettings(prefetchSecs, maxMb, enabled))
    fun streamCacheStats(): Result<StreamCacheStats> = decode(nativeStreamCacheStats())
    fun clearStreamCache(): Result<StreamCacheStats> = decode(nativeClearStreamCache())
    fun getSettings(): Result<AppSettings> = decode(nativeGetSettings())

    fun saveSettings(settings: AppSettings): Result<AppSettings> =
        decode(nativeSaveSettings(json.encodeToString(settings)))

    fun listDacDevices(): Result<List<DacDeviceInfo>> = decode(nativeListDacDevices())
    fun requestUsbPermission(hwId: String): Result<Boolean> = decode(nativeRequestUsbPermission(hwId))
    fun toggleFavorite(trackId: String, favorite: Boolean): Result<Boolean> =
        decode(nativeToggleFavorite(trackId, favorite))

    fun toggleCache(track: PlayerTrack): Result<Boolean> =
        decode(nativeToggleCache(json.encodeToString(track)))

    fun listOffline(): Result<OfflinePayload> = decode(nativeListOffline())
    fun removeOffline(trackId: String): Result<OfflinePayload> = decode(nativeRemoveOffline(trackId))
    fun clearCache(): Result<OfflinePayload> = decode(nativeClearCache())

    fun enqueueNext(track: PlayerTrack): Result<PlayerStatePayload> {
        val raw = json.encodeToString(PlayerTrack.serializer(), track)
        return decode(nativeEnqueueNext(raw))
    }

    fun getCachedTrackPath(trackId: String): String? =
        decodeNullableString(nativeGetCachedTrackPath(trackId))

    fun getCachedTrackPathFor(accountId: String, trackId: String): String? =
        decodeNullableString(nativeGetCachedTrackPathFor(accountId, trackId))

    fun updateCachedTrackPath(trackId: String, newPath: String): Result<Boolean> =
        decode(nativeUpdateCachedTrackPath(trackId, newPath))

    fun updateCachedTrackPathFor(accountId: String, trackId: String, newPath: String): Result<Boolean> =
        decode(nativeUpdateCachedTrackPathFor(accountId, trackId, newPath))

    fun getDownloadProgress(): Result<Map<String, DownloadProgressItem>> =
        decode(nativeGetDownloadProgress())

    fun listFavorites(): Result<List<PlayerTrack>> = decode(nativeListFavorites())
    fun listPlaylists(): Result<List<PlaylistSummary>> = decode(nativeListPlaylists())
    fun getPlaylist(id: String): Result<PlaylistDetailPayload> = decode(nativeGetPlaylist(id))
    fun createPlaylist(name: String, description: String = ""): Result<PlaylistSummary> =
        decode(nativeCreatePlaylist(name, description))
    fun updatePlaylist(id: String, name: String, description: String = ""): Result<PlaylistSummary> =
        decode(nativeUpdatePlaylist(id, name, description))
    fun deletePlaylist(id: String): Result<Boolean> = decode(nativeDeletePlaylist(id))
    fun addTrackToPlaylist(playlistId: String, trackId: String): Result<Boolean> =
        decode(nativeAddTrackToPlaylist(playlistId, trackId))
    fun removeTrackFromPlaylist(playlistId: String, position: Int): Result<Boolean> =
        decode(nativeRemoveTrackFromPlaylist(playlistId, position))

    fun listAccounts(): Result<List<SavedAccount>> = decode(nativeListAccounts())
    fun switchAccount(accountId: String): Result<SavedAccount> = decode(nativeSwitchAccount(accountId))
    fun removeAccount(accountId: String): Result<List<SavedAccount>> = decode(nativeRemoveAccount(accountId))
    fun getProfileStats(): Result<ProfileStatsPayload> = decode(nativeGetProfileStats())

    fun getProfileStatsForPeriod(
        limit: Int,
        period: String,
        tzOffsetMinutes: Int,
        tzIana: String,
    ): Result<ProfileStatsPayload> =
        decode(nativeGetProfileStatsPeriod(limit, period, tzOffsetMinutes, tzIana))

    fun consumeAuthExpiredAccount(): String? = decodeNullableString(nativeConsumeAuthExpiredAccount())
    fun uploadVaultFile(localPath: String, filename: String): Result<Boolean> =
        decode(nativeUploadVaultFile(localPath, filename))
    fun uploadVaultFileV2(taskId: String, localPath: String, filename: String): Result<Boolean> =
        decode(nativeUploadVaultFileV2(taskId, localPath, filename))
    fun uploadVaultFileResumable(
        taskId: String,
        localPath: String,
        filename: String,
        resumeUploadId: String = "",
        resumeOffset: Long = 0L,
    ): Result<UploadResumeResult> =
        decode(nativeUploadVaultFileResumable(taskId, localPath, filename, resumeUploadId, resumeOffset))
    fun uploadVaultFileResumableTo(
        taskId: String,
        localPath: String,
        filename: String,
        resumeUploadId: String = "",
        resumeOffset: Long = 0L,
        storageId: String = "",
    ): Result<UploadResumeResult> =
        decode(nativeUploadVaultFileResumableTo(taskId, localPath, filename, resumeUploadId, resumeOffset, storageId))
    fun setUploadPaused(taskId: String, paused: Boolean): Result<Boolean> =
        decode(nativeSetUploadPaused(taskId, paused))
    fun cancelUpload(taskId: String): Result<Boolean> =
        decode(nativeCancelUpload(taskId))
    fun cancelUploadSession(taskId: String, savedUploadId: String = ""): Result<Boolean> =
        decode(nativeCancelUploadSession(taskId, savedUploadId))
    fun getUploadProgress(): UploadProgressItem? {
        return try {
            val env = json.decodeFromString<ApiEnvelope<UploadProgressItem?>>(nativeGetUploadProgress())
            if (env.ok) env.data else null
        } catch (_: Throwable) {
            null
        }
    }

    fun removeQueueIndex(index: Int): Result<PlayerStatePayload> = decode(nativeRemoveQueueIndex(index))
    fun moveQueueItem(from: Int, to: Int): Result<PlayerStatePayload> = decode(nativeMoveQueueItem(from, to))
    fun clearUpcomingQueue(): Result<PlayerStatePayload> = decode(nativeClearUpcomingQueue())
    fun getLyricOffset(trackId: String): Result<Long> = decode(nativeGetLyricOffset(trackId))
    fun setLyricOffset(trackId: String, offsetMs: Long): Result<Long> = decode(nativeSetLyricOffset(trackId, offsetMs))

    fun listOutputProfiles(): Result<List<OutputDeviceProfile>> = decode(nativeListOutputProfiles())
    fun saveOutputProfile(profile: OutputDeviceProfile): Result<OutputDeviceProfile> =
        decode(nativeSaveOutputProfile(json.encodeToString(profile)))
    fun deleteOutputProfile(profileKey: String): Result<List<OutputDeviceProfile>> =
        decode(nativeDeleteOutputProfile(profileKey))
    fun activateOutputProfile(
        profileKey: String,
        displayName: String,
        outputKind: String,
        directHwId: String = "",
    ): Result<ActivateOutputProfilePayload> =
        decode(nativeActivateOutputProfile(profileKey, displayName, outputKind, directHwId))
    fun usbDacDetached(): Result<PlayerStatePayload> = decode(nativeUsbDacDetached())
    fun ejectUsbDac(): Result<PlayerStatePayload> = decode(nativeEjectUsbDac())
    fun parseAutoEq(rawText: String, profileName: String = ""): Result<AutoEqParseResult> =
        decode(nativeParseAutoEq(rawText, profileName))

    fun deleteVaultTrack(trackId: String, deleteFile: Boolean = true): Result<VaultDeleteResult> =
        decode(nativeDeleteVaultTrack(trackId, deleteFile))

    fun deleteVaultTracks(trackIds: List<String>, deleteFile: Boolean = true): Result<VaultDeleteResult> {
        val raw = json.encodeToString(ListSerializer(String.serializer()), trackIds)
        return decode(nativeDeleteVaultTracks(raw, deleteFile))
    }

    fun updateVaultVisibility(trackIds: List<String>, visibility: String): Result<VaultVisibilityResult> {
        val raw = json.encodeToString(ListSerializer(String.serializer()), trackIds)
        return decode(nativeUpdateVaultVisibility(raw, visibility))
    }

    fun getProfile(): Result<UserProfile> = decode(nativeGetProfile())
    fun updateProfile(displayName: String, bio: String, email: String): Result<UserProfile> =
        decode(nativeUpdateProfile(displayName, bio, email))
    fun setResolvedLocale(isEnglish: Boolean): Result<Boolean> =
        decode(nativeSetResolvedLocale(isEnglish))
    fun checkUsername(username: String): Result<UsernameCheckResponse> =
        decode(nativeCheckUsername(username))
    fun changeUsername(username: String, currentPassword: String): Result<UserProfile> =
        decode(nativeChangeUsername(username, currentPassword))
    fun updateProfileV2(
        displayName: String,
        bio: String,
        email: String,
        currentPassword: String = "",
    ): Result<ProfileUpdateResponse> =
        decode(nativeUpdateProfileV2(displayName, bio, email, currentPassword))
    fun requestEmailBind(email: String = "", currentPassword: String = ""): Result<EmailRequestResponse> =
        decode(nativeRequestEmailBind(email, currentPassword))
    fun confirmEmailBind(code: String): Result<UserProfile> =
        decode(nativeConfirmEmailBind(code))
    fun cancelPendingEmail(): Result<UserProfile> =
        decode(nativeCancelPendingEmail())
    fun requestPasswordChangeCode(): Result<PasswordCodeResponse> =
        decode(nativeRequestPasswordChangeCode())
    fun changePassword(currentPassword: String, newPassword: String): Result<Boolean> =
        decode(nativeChangePassword(currentPassword, newPassword))
    fun changePasswordWithCode(
        currentPassword: String,
        newPassword: String,
        code: String = "",
    ): Result<Boolean> =
        decode(nativeChangePasswordWithCode(currentPassword, newPassword, code))
    fun requestPasswordReset(serverUrl: String, email: String): Result<Boolean> =
        decode(nativeRequestPasswordReset(serverUrl, email))
    fun confirmPasswordReset(
        serverUrl: String,
        email: String,
        code: String,
        newPassword: String,
    ): Result<Boolean> =
        decode(nativeConfirmPasswordReset(serverUrl, email, code, newPassword))
    fun uploadAvatar(filePath: String): Result<UserProfile> = decode(nativeUploadAvatar(filePath))
    fun deleteAvatar(): Result<UserProfile> = decode(nativeDeleteAvatar())
    fun fetchAvatarPath(userId: Long, version: String): String? =
        decodeNullableString(nativeFetchAvatarPath(userId, version))

    fun updateVaultTrackMetadata(
        trackId: String,
        title: String,
        artist: String,
        album: String,
        albumArtist: String = "",
        updateAlbumArtist: Boolean = false,
        trackNo: Int,
    ): Result<VaultMetadataUpdateResult> =
        decode(
            nativeUpdateVaultTrackMetadata(
                trackId,
                title,
                artist,
                album,
                albumArtist,
                updateAlbumArtist,
                trackNo,
            ),
        )

    fun getBillingPlans(): Result<BillingPlansPayload> = decode(nativeBillingPlans())
    fun getBillingChannels(): Result<BillingChannelsPayload> = decode(nativeBillingChannels())
    fun getBillingSubscription(): Result<BillingSubscriptionPayload> = decode(nativeBillingSubscription())
    fun createBillingCheckout(
        kind: String,
        channelCode: String,
        mobile: String? = null,
        email: String? = null,
        tierSlug: String? = null,
        billingPeriod: String? = null,
        amountIdr: Long? = null,
        cashtag: String? = null,
    ): Result<BillingOrder> {
        val body = buildString {
            append("{")
            append("\"kind\":").append(json.encodeToString(String.serializer(), kind)).append(",")
            append("\"channel_code\":").append(json.encodeToString(String.serializer(), channelCode))
            if (!mobile.isNullOrBlank()) {
                append(",\"mobile\":").append(json.encodeToString(String.serializer(), mobile))
            }
            if (!tierSlug.isNullOrBlank()) {
                append(",\"tier_slug\":").append(json.encodeToString(String.serializer(), tierSlug))
            }
            if (!billingPeriod.isNullOrBlank()) {
                append(",\"billing_period\":").append(json.encodeToString(String.serializer(), billingPeriod))
            }
            if (amountIdr != null && amountIdr > 0L) {
                append(",\"amount_idr\":").append(amountIdr)
            }
            if (!email.isNullOrBlank()) {
                append(",\"email\":").append(json.encodeToString(String.serializer(), email))
            }
            if (!cashtag.isNullOrBlank()) {
                append(",\"cashtag\":").append(json.encodeToString(String.serializer(), cashtag))
            }
            append("}")
        }
        return decode(nativeBillingCheckout(body))
    }
    fun getBillingOrders(): Result<List<BillingOrder>> = decode(nativeBillingOrders())
    fun getBillingOrder(orderId: String): Result<BillingOrder> = decode(nativeBillingOrder(orderId))
    fun confirmBillingOrder(orderId: String, payerNote: String): Result<BillingOrder> =
        decode(nativeBillingConfirm(orderId, payerNote))
    fun cancelBillingOrder(orderId: String): Result<BillingOrder> =
        decode(nativeBillingCancel(orderId))
    fun encodeQrMatrix(payload: String): Result<QrMatrixPayload> =
        decode(nativeQrMatrix(payload))

    fun checkAppUpdate(
        channel: String,
        force: Boolean,
        installedVersion: String = id.banksal.player.BuildConfig.VERSION_NAME,
    ): Result<UpdateCheckResultDto> =
        decode(nativeCheckAppUpdate(channel, force, installedVersion))

    fun downloadAppUpdate(release: UpdateReleaseDto, destDir: String): Result<String> {
        val raw = json.encodeToString(UpdateReleaseDto.serializer(), release)
        return decode(nativeDownloadAppUpdate(raw, destDir))
    }

    fun cancelAppUpdate(): Result<Boolean> = decode(nativeCancelAppUpdate())
    fun getUpdateProgress(): Result<UpdateProgressDto> = decode(nativeGetUpdateProgress())
    fun listAnnouncements(platform: String = "android"): Result<AnnouncementsResponseDto> =
        decode(nativeListAnnouncements(platform))
    fun markAnnouncementRead(id: Long): Result<Boolean> = decode(nativeMarkAnnouncementRead(id))
    fun dismissAnnouncement(id: Long): Result<Boolean> = decode(nativeDismissAnnouncement(id))
    fun hasNotifiedAnnouncement(accountId: String, id: Long, updatedAt: Long): Result<Boolean> =
        decode(nativeHasNotifiedAnnouncement(accountId, id, updatedAt))
    fun markAnnouncementNotified(accountId: String, id: Long, updatedAt: Long): Result<Boolean> =
        decode(nativeMarkAnnouncementNotified(accountId, id, updatedAt))
    fun clearAnnouncementState(accountId: String): Result<Boolean> =
        decode(nativeClearAnnouncementState(accountId))
}
