package id.banksal.player.core

import android.content.Context

/**
 * Abstraksi bridge ke Rust Core. Implementasi produksi mendelegasikan seluruh
 * panggilan ke [BanksalNativeBridge] (JNI); pengujian dapat mengganti instance
 * `bridge` di MainViewModel dengan fake tanpa memanggil JNI.
 */
open class BanksalBridge {
    open fun init(context: Context): Result<InitPayload> = BanksalNativeBridge.init(context)
    open fun login(server: String, user: String, pass: String): Result<SavedAccount> = BanksalNativeBridge.login(server, user, pass)
    open fun loginToken(server: String, token: String): Result<SavedAccount> = BanksalNativeBridge.loginToken(server, token)
    open fun logout(): Result<Boolean> = BanksalNativeBridge.logout()
    open fun vaultQuota(): Result<VaultQuota> = BanksalNativeBridge.vaultQuota()
    open fun loadLibrary(scope: String, query: String): Result<LibraryPayload> = BanksalNativeBridge.loadLibrary(scope, query)
    open fun loadAlbumDetail(artist: String, album: String, scope: String): Result<List<PlayerTrack>> = BanksalNativeBridge.loadAlbumDetail(artist, album, scope)
    open fun loadArtistTracks(artist: String, scope: String): Result<List<PlayerTrack>> = BanksalNativeBridge.loadArtistTracks(artist, scope)
    open fun scanLocalMusic(mode: String, customFolders: String, minSecs: Int): Result<List<PlayerTrack>> = BanksalNativeBridge.scanLocalMusic(mode, customFolders, minSecs)
    open fun fetchCoverPath(coverHash: String): String? = BanksalNativeBridge.fetchCoverPath(coverHash)
    open fun fetchLyrics(trackId: String): Result<LyricsPayload> = BanksalNativeBridge.fetchLyrics(trackId)
    open fun fetchLyricsFromSource(trackId: String, provider: String): Result<LyricsPayload> = BanksalNativeBridge.fetchLyricsFromSource(trackId, provider)
    open fun playQueue(tracks: List<PlayerTrack>, index: Int, startPosMs: Long = 0L): Result<PlayerStatePayload> = BanksalNativeBridge.playQueue(tracks, index, startPosMs)
    open fun playQueueIndex(index: Int): Result<PlayerStatePayload> = BanksalNativeBridge.playQueueIndex(index)
    open fun togglePlay(): Result<PlayerStatePayload> = BanksalNativeBridge.togglePlay()
    open fun pause(): Result<PlayerStatePayload> = BanksalNativeBridge.pause()
    open fun resume(): Result<PlayerStatePayload> = BanksalNativeBridge.resume()
    open fun stopAndRelease(): Result<PlayerStatePayload> = BanksalNativeBridge.stopAndRelease()
    open fun focusLossRelease(): Result<PlayerStatePayload> = BanksalNativeBridge.focusLossRelease()
    open fun next(): Result<PlayerStatePayload> = BanksalNativeBridge.next()
    open fun prev(): Result<PlayerStatePayload> = BanksalNativeBridge.prev()
    open fun seekMs(ms: Long): Result<PlayerStatePayload> = BanksalNativeBridge.seekMs(ms)
    open fun setVolume(vol: Float): Result<Float> = BanksalNativeBridge.setVolume(vol)
    open fun setMuted(muted: Boolean): Result<Boolean> = BanksalNativeBridge.setMuted(muted)
    open fun setShuffle(on: Boolean): Result<Boolean> = BanksalNativeBridge.setShuffle(on)
    open fun setRepeatMode(mode: String): Result<String> = BanksalNativeBridge.setRepeatMode(mode)
    open fun getPlayerState(): Result<PlayerStatePayload> = BanksalNativeBridge.getPlayerState()
    open fun restorePlaybackSession(): Result<PlayerStatePayload> = BanksalNativeBridge.restorePlaybackSession()
    open fun savePlaybackSession(): Result<Boolean> = BanksalNativeBridge.savePlaybackSession()
    open fun clearPlaybackSession(): Result<Boolean> = BanksalNativeBridge.clearPlaybackSession()
    open fun saveTrackProgress(trackKey: String, positionMs: Long, durationMs: Long): Result<Boolean> = BanksalNativeBridge.saveTrackProgress(trackKey, positionMs, durationMs)
    open fun getTrackProgress(trackKey: String): Result<TrackProgressPayload> = BanksalNativeBridge.getTrackProgress(trackKey)
    open fun clearTrackProgress(trackKey: String): Result<Boolean> = BanksalNativeBridge.clearTrackProgress(trackKey)
    open fun setStreamCacheSettings(prefetchSecs: Int, maxMb: Int, enabled: Boolean): Result<AppSettings> = BanksalNativeBridge.setStreamCacheSettings(prefetchSecs, maxMb, enabled)
    open fun streamCacheStats(): Result<StreamCacheStats> = BanksalNativeBridge.streamCacheStats()
    open fun clearStreamCache(): Result<StreamCacheStats> = BanksalNativeBridge.clearStreamCache()
    open fun getSettings(): Result<AppSettings> = BanksalNativeBridge.getSettings()
    open fun saveSettings(settings: AppSettings): Result<AppSettings> = BanksalNativeBridge.saveSettings(settings)
    open fun listDacDevices(): Result<List<DacDeviceInfo>> = BanksalNativeBridge.listDacDevices()
    open fun requestUsbPermission(hwId: String): Result<Boolean> = BanksalNativeBridge.requestUsbPermission(hwId)
    open fun toggleFavorite(trackId: String, favorite: Boolean): Result<Boolean> = BanksalNativeBridge.toggleFavorite(trackId, favorite)
    open fun toggleCache(track: PlayerTrack): Result<Boolean> = BanksalNativeBridge.toggleCache(track)
    open fun listOffline(): Result<OfflinePayload> = BanksalNativeBridge.listOffline()
    open fun removeOffline(trackId: String): Result<OfflinePayload> = BanksalNativeBridge.removeOffline(trackId)
    open fun clearCache(): Result<OfflinePayload> = BanksalNativeBridge.clearCache()
    open fun enqueueNext(track: PlayerTrack): Result<PlayerStatePayload> = BanksalNativeBridge.enqueueNext(track)
    open fun getCachedTrackPath(trackId: String): String? = BanksalNativeBridge.getCachedTrackPath(trackId)
    open fun getCachedTrackPathFor(accountId: String, trackId: String): String? = BanksalNativeBridge.getCachedTrackPathFor(accountId, trackId)
    open fun updateCachedTrackPath(trackId: String, newPath: String): Result<Boolean> = BanksalNativeBridge.updateCachedTrackPath(trackId, newPath)
    open fun updateCachedTrackPathFor(accountId: String, trackId: String, newPath: String): Result<Boolean> = BanksalNativeBridge.updateCachedTrackPathFor(accountId, trackId, newPath)
    open fun getDownloadProgress(): Result<Map<String, DownloadProgressItem>> = BanksalNativeBridge.getDownloadProgress()
    open fun listFavorites(): Result<List<PlayerTrack>> = BanksalNativeBridge.listFavorites()
    open fun listPlaylists(): Result<List<PlaylistSummary>> = BanksalNativeBridge.listPlaylists()
    open fun getPlaylist(id: String): Result<PlaylistDetailPayload> = BanksalNativeBridge.getPlaylist(id)
    open fun createPlaylist(name: String, description: String = ""): Result<PlaylistSummary> = BanksalNativeBridge.createPlaylist(name, description)
    open fun updatePlaylist(id: String, name: String, description: String = ""): Result<PlaylistSummary> = BanksalNativeBridge.updatePlaylist(id, name, description)
    open fun deletePlaylist(id: String): Result<Boolean> = BanksalNativeBridge.deletePlaylist(id)
    open fun addTrackToPlaylist(playlistId: String, trackId: String): Result<Boolean> = BanksalNativeBridge.addTrackToPlaylist(playlistId, trackId)
    open fun removeTrackFromPlaylist(playlistId: String, position: Int): Result<Boolean> = BanksalNativeBridge.removeTrackFromPlaylist(playlistId, position)
    open fun listAccounts(): Result<List<SavedAccount>> = BanksalNativeBridge.listAccounts()
    open fun switchAccount(accountId: String): Result<SavedAccount> = BanksalNativeBridge.switchAccount(accountId)
    open fun removeAccount(accountId: String): Result<List<SavedAccount>> = BanksalNativeBridge.removeAccount(accountId)
    open fun getProfileStats(): Result<ProfileStatsPayload> = BanksalNativeBridge.getProfileStats()
    open fun getProfileStatsForPeriod(
        limit: Int,
        period: String,
        tzOffsetMinutes: Int,
        tzIana: String,
    ): Result<ProfileStatsPayload> = BanksalNativeBridge.getProfileStatsForPeriod(limit, period, tzOffsetMinutes, tzIana)
    open fun consumeAuthExpiredAccount(): String? = BanksalNativeBridge.consumeAuthExpiredAccount()
    open fun uploadVaultFile(localPath: String, filename: String): Result<Boolean> = BanksalNativeBridge.uploadVaultFile(localPath, filename)
    open fun uploadVaultFileV2(taskId: String, localPath: String, filename: String): Result<Boolean> = BanksalNativeBridge.uploadVaultFileV2(taskId, localPath, filename)
    open fun uploadVaultFileResumable(
        taskId: String,
        localPath: String,
        filename: String,
        resumeUploadId: String = "",
        resumeOffset: Long = 0L,
    ): Result<UploadResumeResult> = BanksalNativeBridge.uploadVaultFileResumable(taskId, localPath, filename, resumeUploadId, resumeOffset)
    open fun uploadVaultFileResumableTo(
        taskId: String,
        localPath: String,
        filename: String,
        resumeUploadId: String = "",
        resumeOffset: Long = 0L,
        storageId: String = "",
    ): Result<UploadResumeResult> = BanksalNativeBridge.uploadVaultFileResumableTo(taskId, localPath, filename, resumeUploadId, resumeOffset, storageId)
    open fun setUploadPaused(taskId: String, paused: Boolean): Result<Boolean> = BanksalNativeBridge.setUploadPaused(taskId, paused)
    open fun cancelUpload(taskId: String): Result<Boolean> = BanksalNativeBridge.cancelUpload(taskId)
    open fun cancelUploadSession(taskId: String, savedUploadId: String = ""): Result<Boolean> = BanksalNativeBridge.cancelUploadSession(taskId, savedUploadId)
    open fun getUploadProgress(): UploadProgressItem? = BanksalNativeBridge.getUploadProgress()
    open fun removeQueueIndex(index: Int): Result<PlayerStatePayload> = BanksalNativeBridge.removeQueueIndex(index)
    open fun moveQueueItem(from: Int, to: Int): Result<PlayerStatePayload> = BanksalNativeBridge.moveQueueItem(from, to)
    open fun clearUpcomingQueue(): Result<PlayerStatePayload> = BanksalNativeBridge.clearUpcomingQueue()
    open fun getLyricOffset(trackId: String): Result<Long> = BanksalNativeBridge.getLyricOffset(trackId)
    open fun setLyricOffset(trackId: String, offsetMs: Long): Result<Long> = BanksalNativeBridge.setLyricOffset(trackId, offsetMs)
    open fun listOutputProfiles(): Result<List<OutputDeviceProfile>> = BanksalNativeBridge.listOutputProfiles()
    open fun saveOutputProfile(profile: OutputDeviceProfile): Result<OutputDeviceProfile> = BanksalNativeBridge.saveOutputProfile(profile)
    open fun deleteOutputProfile(profileKey: String): Result<List<OutputDeviceProfile>> = BanksalNativeBridge.deleteOutputProfile(profileKey)
    open fun activateOutputProfile(profileKey: String,
        displayName: String,
        outputKind: String,
        directHwId: String = "",): Result<ActivateOutputProfilePayload> = BanksalNativeBridge.activateOutputProfile(profileKey, displayName, outputKind, directHwId)
    open fun usbDacDetached(): Result<PlayerStatePayload> = BanksalNativeBridge.usbDacDetached()
    open fun ejectUsbDac(): Result<PlayerStatePayload> = BanksalNativeBridge.ejectUsbDac()
    open fun parseAutoEq(rawText: String, profileName: String = ""): Result<AutoEqParseResult> = BanksalNativeBridge.parseAutoEq(rawText, profileName)
    open fun deleteVaultTrack(trackId: String, deleteFile: Boolean = true): Result<VaultDeleteResult> = BanksalNativeBridge.deleteVaultTrack(trackId, deleteFile)
    open fun deleteVaultTracks(trackIds: List<String>, deleteFile: Boolean = true): Result<VaultDeleteResult> = BanksalNativeBridge.deleteVaultTracks(trackIds, deleteFile)
    open fun updateVaultVisibility(trackIds: List<String>, visibility: String): Result<VaultVisibilityResult> = BanksalNativeBridge.updateVaultVisibility(trackIds, visibility)
    open fun getProfile(): Result<UserProfile> = BanksalNativeBridge.getProfile()
    open fun updateProfile(displayName: String, bio: String, email: String): Result<UserProfile> = BanksalNativeBridge.updateProfile(displayName, bio, email)
    open fun setResolvedLocale(isEnglish: Boolean): Result<Boolean> = BanksalNativeBridge.setResolvedLocale(isEnglish)
    open fun checkUsername(username: String): Result<UsernameCheckResponse> = BanksalNativeBridge.checkUsername(username)
    open fun changeUsername(username: String, currentPassword: String): Result<UserProfile> = BanksalNativeBridge.changeUsername(username, currentPassword)
    open fun updateProfileV2(
        displayName: String,
        bio: String,
        email: String,
        currentPassword: String = "",
    ): Result<ProfileUpdateResponse> = BanksalNativeBridge.updateProfileV2(displayName, bio, email, currentPassword)
    open fun requestEmailBind(email: String = "", currentPassword: String = ""): Result<EmailRequestResponse> = BanksalNativeBridge.requestEmailBind(email, currentPassword)
    open fun confirmEmailBind(code: String): Result<UserProfile> = BanksalNativeBridge.confirmEmailBind(code)
    open fun cancelPendingEmail(): Result<UserProfile> = BanksalNativeBridge.cancelPendingEmail()
    open fun requestPasswordChangeCode(): Result<PasswordCodeResponse> = BanksalNativeBridge.requestPasswordChangeCode()
    open fun changePassword(currentPassword: String, newPassword: String): Result<Boolean> = BanksalNativeBridge.changePassword(currentPassword, newPassword)
    open fun changePasswordWithCode(
        currentPassword: String,
        newPassword: String,
        code: String = "",
    ): Result<Boolean> = BanksalNativeBridge.changePasswordWithCode(currentPassword, newPassword, code)
    open fun requestPasswordReset(serverUrl: String, email: String): Result<Boolean> = BanksalNativeBridge.requestPasswordReset(serverUrl, email)
    open fun confirmPasswordReset(
        serverUrl: String,
        email: String,
        code: String,
        newPassword: String,
    ): Result<Boolean> = BanksalNativeBridge.confirmPasswordReset(serverUrl, email, code, newPassword)
    open fun uploadAvatar(filePath: String): Result<UserProfile> = BanksalNativeBridge.uploadAvatar(filePath)
    open fun deleteAvatar(): Result<UserProfile> = BanksalNativeBridge.deleteAvatar()
    open fun fetchAvatarPath(userId: Long, version: String): String? = BanksalNativeBridge.fetchAvatarPath(userId, version)
    open fun updateVaultTrackMetadata(
        trackId: String,
        title: String,
        artist: String,
        album: String,
        albumArtist: String = "",
        updateAlbumArtist: Boolean = false,
        trackNo: Int,
    ): Result<VaultMetadataUpdateResult> = BanksalNativeBridge.updateVaultTrackMetadata(
        trackId,
        title,
        artist,
        album,
        albumArtist,
        updateAlbumArtist,
        trackNo,
    )
    open fun checkAppUpdate(
        channel: String,
        force: Boolean,
        installedVersion: String = id.banksal.player.BuildConfig.VERSION_NAME,
    ): Result<UpdateCheckResultDto> =
        BanksalNativeBridge.checkAppUpdate(channel, force, installedVersion)
    open fun downloadAppUpdate(release: UpdateReleaseDto, destDir: String): Result<String> =
        BanksalNativeBridge.downloadAppUpdate(release, destDir)
    open fun cancelAppUpdate(): Result<Boolean> = BanksalNativeBridge.cancelAppUpdate()
    open fun getUpdateProgress(): Result<UpdateProgressDto> = BanksalNativeBridge.getUpdateProgress()
    open fun listAnnouncements(platform: String = "android"): Result<AnnouncementsResponseDto> =
        BanksalNativeBridge.listAnnouncements(platform)
    open fun markAnnouncementRead(id: Long): Result<Boolean> = BanksalNativeBridge.markAnnouncementRead(id)
    open fun dismissAnnouncement(id: Long): Result<Boolean> = BanksalNativeBridge.dismissAnnouncement(id)
    open fun clearAnnouncementState(accountId: String): Result<Boolean> =
        BanksalNativeBridge.clearAnnouncementState(accountId)
}
