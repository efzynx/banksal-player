package id.banksal.player.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Logout
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.BarChart
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Group
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.compose.AsyncImage
import id.banksal.player.core.ListeningChartPoint
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.UserProfile
import id.banksal.player.core.formatBytes
import id.banksal.player.core.formatBytesPrecise
import id.banksal.player.core.formatListenDuration
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.UploadStage
import id.banksal.player.ui.VaultUploadTask
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.BanksalMeterBar
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.components.TierBadge
import id.banksal.player.ui.components.TierBadgeStyle
import id.banksal.player.ui.components.VaultMetadataEditDialog
import id.banksal.player.ui.components.tierDisplayLabel
import id.banksal.player.ui.components.tierStyleFor
import id.banksal.player.ui.theme.BanksalStrings
import id.banksal.player.ui.theme.BanksalTheme
import java.io.File

private enum class ProfileSubpage { ROOT, EDIT, STATS, VAULT, ACCOUNTS }

private data class VaultAlbumGroup(
    val album: String,
    val tracks: List<PlayerTrack>,
)

private data class VaultArtistGroup(
    val artist: String,
    val albums: List<VaultAlbumGroup>,
    val tracks: List<PlayerTrack>,
)

private fun groupVaultTracks(
    tracks: List<PlayerTrack>,
    unknownArtist: String,
    noAlbum: String,
): List<VaultArtistGroup> {
    val byArtist = LinkedHashMap<String, LinkedHashMap<String, MutableList<PlayerTrack>>>()
    tracks.forEach { t ->
        val artist = t.artist.ifBlank { unknownArtist }
        val album = t.album.ifBlank { noAlbum }
        byArtist.getOrPut(artist) { LinkedHashMap() }
            .getOrPut(album) { mutableListOf() }
            .add(t)
    }
    return byArtist.map { (artist, albums) ->
        val albumGroups = albums.map { (album, list) -> VaultAlbumGroup(album, list) }
        VaultArtistGroup(artist, albumGroups, albumGroups.flatMap { it.tracks })
    }
}

private fun visibilityLabel(visibility: String, str: BanksalStrings): String = when (visibility) {
    "public_stream" -> str.vaultVisibilityPublicStream
    "public_download" -> str.vaultVisibilityPublicDownload
    else -> str.vaultVisibilityPrivate
}

private fun visibilityShortLabel(visibility: String, str: BanksalStrings): String = when (visibility) {
    "public_stream" -> str.vaultVisibilityPublicStreamShort
    "public_download" -> str.vaultVisibilityPublicDownloadShort
    else -> str.vaultVisibilityPrivateShort
}

/**
 * Halaman Profil mengikuti layout hero terpusat + daftar menu berkelompok:
 * - Kartu Hero Profil terpusat (avatar/initials, username, server, tier, tombol pill utama).
 * - Sub-halaman Edit Profil (avatar, nama tampilan, bio, email, ganti kata sandi).
 * - Sub-halaman Statistik Mendengar, Manajer Vault Pribadi, dan Kelola Akun.
 */
@Composable
fun ProfileScreen(
    state: MainUiState,
    onClose: () -> Unit,
    onRefresh: () -> Unit,
    onPickVaultFiles: () -> Unit,
    onDismissUpload: (String) -> Unit,
    onRetryUpload: (String) -> Unit = {},
    onSaveProfile: (displayName: String, bio: String, email: String, currentPassword: String) -> Unit = { _, _, _, _ -> },
    onUsernameDraftChanged: (String) -> Unit = {},
    onChangeUsername: (username: String, currentPassword: String) -> Unit = { _, _ -> },
    onSendEmailVerification: (email: String, currentPassword: String) -> Unit = { _, _ -> },
    onConfirmEmailBind: (code: String) -> Unit = {},
    onCancelPendingEmail: () -> Unit = {},
    onSendPasswordChangeCode: () -> Unit = {},
    onChangePassword: (currentPassword: String, newPassword: String, code: String) -> Unit = { _, _, _ -> },
    onStartPasswordReset: () -> Unit = {},
    onRestartPasswordReset: () -> Unit = {},
    onCancelPasswordReset: () -> Unit = {},
    onRequestPasswordReset: (email: String) -> Unit = {},
    onConfirmPasswordReset: (email: String, code: String, newPassword: String) -> Unit = { _, _, _ -> },
    onPickAvatar: () -> Unit = {},
    onDeleteAvatar: () -> Unit = {},
    onDeleteVaultTracks: (List<PlayerTrack>) -> Unit = {},
    onUpdateVaultVisibility: (List<PlayerTrack>, String) -> Unit = { _, _ -> },
    onEditVaultMetadata: (PlayerTrack, String, String, String, Int) -> Unit = { _, _, _, _, _ -> },
    onDeleteVaultTrack: (PlayerTrack) -> Unit = {},
    onPlayTracks: (List<PlayerTrack>, Int) -> Unit,
    onAddAccount: () -> Unit,
    onSwitchAccount: (String) -> Unit,
    onRemoveAccount: (String) -> Unit,
    onLogout: () -> Unit,
    onSelectStatsPeriod: (String) -> Unit = {},
    onSelectStatsMetric: (String) -> Unit = {},
    onStartVaultConsumed: () -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = str.isIndonesian.not()
    val acct = state.account
    val profile = state.profileUser
    val stats = state.profileStats
    val quota = state.vaultQuota
    val isQuotaUnlimited = quota.quotaUnlimited || profile?.role.equals("owner", ignoreCase = true)
    val quotaRatio = if (!isQuotaUnlimited && quota.quotaBytes > 0L) {
        (quota.usedBytes.toFloat() / quota.quotaBytes.toFloat()).coerceIn(0f, 1f)
    } else 0f

    var subpage by remember { mutableStateOf(ProfileSubpage.ROOT) }
    var showBillingDialog by remember { mutableStateOf(false) }
    LaunchedEffect(state.profileStartVault) {
        if (state.profileStartVault) {
            subpage = ProfileSubpage.VAULT
            onStartVaultConsumed()
        }
    }
    val headerTitle = when (subpage) {
        ProfileSubpage.ROOT -> str.profileTitle
        ProfileSubpage.EDIT -> str.editProfileTitle
        ProfileSubpage.STATS -> str.listeningStatsTitle
        ProfileSubpage.VAULT -> str.vaultStorageTitle
        ProfileSubpage.ACCOUNTS -> str.accountsTitle
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .drawBehind {
                // Sentuhan ambient glow lembut di sudut kanan atas & kiri bawah
                drawRect(
                    brush = Brush.radialGradient(
                        colorStops = arrayOf(
                            0.0f to c.accent.copy(alpha = if (c.isDark) 0.14f else 0.13f),
                            0.6f to c.accent.copy(alpha = if (c.isDark) 0.04f else 0.03f),
                            1.0f to Color.Transparent,
                        ),
                        center = Offset(size.width * 0.88f, size.height * 0.08f),
                        radius = size.width * 0.92f,
                    ),
                )
            }
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        Column(modifier = Modifier.fillMaxSize()) {
            // ── Header Atas Bersih ──────────────────────────────────────────
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 18.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    RoundIconButton(
                        icon = Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = str.backDesc,
                        onClick = {
                            if (subpage != ProfileSubpage.ROOT) subpage = ProfileSubpage.ROOT
                            else onClose()
                        },
                        size = 38.dp,
                    )
                    RoundIconButton(
                        icon = Icons.Rounded.Refresh,
                        contentDescription = str.refreshDesc,
                        onClick = onRefresh,
                        size = 38.dp,
                    )
                }
                Text(
                    text = headerTitle,
                    color = c.ink,
                    fontSize = 26.sp,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 1,
                )
            }

            when (subpage) {
                ProfileSubpage.ROOT -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 6.dp, bottom = 32.dp),
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        // ── Centered Hero Profile Card ──────────────────────
                        item(key = "profile_hero") {
                            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 24.dp) {
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(horizontal = 20.dp, vertical = 26.dp),
                                    horizontalAlignment = Alignment.CenterHorizontally,
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    val displayName = profile?.display?.takeIf { it.isNotBlank() }
                                        ?: profile?.username?.takeIf { it.isNotBlank() }
                                        ?: acct?.username
                                        ?: "—"
                                    val initials = displayName.take(2).uppercase()
                                    Box(
                                        modifier = Modifier
                                            .size(82.dp)
                                            .clip(CircleShape)
                                            .background(c.accentSoft)
                                            .border(2.dp, c.accentBorder, CircleShape),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        if (!state.profileAvatarPath.isNullOrBlank()) {
                                            AsyncImage(
                                                model = File(state.profileAvatarPath),
                                                contentDescription = displayName,
                                                contentScale = ContentScale.Crop,
                                                modifier = Modifier.fillMaxSize(),
                                            )
                                        } else {
                                            Text(
                                                text = initials,
                                                color = c.accent,
                                                fontSize = 28.sp,
                                                fontWeight = FontWeight.ExtraBold,
                                            )
                                        }
                                    }
                                    Spacer(Modifier.height(2.dp))
                                    Text(
                                        text = displayName,
                                        color = c.ink,
                                        fontSize = 20.sp,
                                        fontWeight = FontWeight.ExtraBold,
                                        textAlign = TextAlign.Center,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    val username = profile?.username?.takeIf { it.isNotBlank() } ?: acct?.username
                                    val uid = profile?.id ?: 0L
                                    if (!username.isNullOrBlank() || uid > 0L) {
                                        val handle = buildString {
                                            if (!username.isNullOrBlank()) append("@$username")
                                            if (!username.isNullOrBlank() && uid > 0L) append(" · ")
                                            if (uid > 0L) append("ID $uid")
                                        }
                                        Text(
                                            text = handle,
                                            color = c.soft,
                                            fontSize = 12.sp,
                                            textAlign = TextAlign.Center,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        val tierRaw = profile?.tier?.ifBlank { acct?.tier } ?: "free"
                                        TierBadge(
                                            label = tierDisplayLabel(tierRaw, str, profile?.tierName.orEmpty().ifBlank { quota.tierName }),
                                            style = tierStyleFor(tierRaw, profile?.tierColor.orEmpty().ifBlank { quota.tierColor }),
                                        )
                                        if (profile?.isOwner == true) {
                                            TierBadge(
                                                label = str.badgeOwner,
                                                style = TierBadgeStyle.OWNER,
                                            )
                                        }
                                    }
                                    Text(
                                        text = "${if (stats.historyCapped) "${stats.totalPlays}+" else "${stats.totalPlays}"} ${if (isEn) "plays" else "putar"}",
                                        color = c.placeholder,
                                        fontSize = 11.5.sp,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                    Spacer(Modifier.height(6.dp))
                                    Button(
                                        onClick = {
                                            subpage = ProfileSubpage.VAULT
                                            onPickVaultFiles()
                                        },
                                        shape = RoundedCornerShape(999.dp),
                                        colors = ButtonDefaults.buttonColors(
                                            containerColor = c.accent,
                                            contentColor = c.onPrimary,
                                        ),
                                        contentPadding = PaddingValues(horizontal = 22.dp, vertical = 10.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.CloudUpload,
                                            contentDescription = null,
                                            modifier = Modifier.size(16.dp),
                                        )
                                        Spacer(Modifier.width(7.dp))
                                        Text(
                                            text = if (isEn) "Upload to Vault" else "Unggah ke Vault",
                                            fontSize = 13.sp,
                                            fontWeight = FontWeight.Bold,
                                        )
                                    }
                                }
                            }
                        }

                        // ── Grup 1: Profil, Statistik & Penyimpanan Vault ───
                        item(key = "profile_group_1") {
                            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 18.dp) {
                                Column(modifier = Modifier.fillMaxWidth()) {
                                    ProfileMenuRow(
                                        icon = Icons.Rounded.Edit,
                                        label = str.editProfileMenu,
                                        trailingValue = profile?.username?.takeIf { it.isNotBlank() } ?: acct?.username.orEmpty(),
                                        onClick = { subpage = ProfileSubpage.EDIT },
                                    )
                                    HorizontalDivider(color = c.border, modifier = Modifier.padding(horizontal = 16.dp))
                                    val playValue = if (stats.historyCapped) "${stats.totalPlays}+" else "${stats.totalPlays}x"
                                    ProfileMenuRow(
                                        icon = Icons.Rounded.BarChart,
                                        label = str.listeningStatsTitle,
                                        trailingValue = playValue,
                                        onClick = { subpage = ProfileSubpage.STATS },
                                    )
                                    HorizontalDivider(color = c.border, modifier = Modifier.padding(horizontal = 16.dp))
                                    ProfileMenuRow(
                                        icon = Icons.Rounded.Star,
                                        label = str.billingPlansMenu,
                                        trailingValue = profile?.tierName.orEmpty().ifBlank { quota.tierName },
                                        onClick = { showBillingDialog = true },
                                    )
                                    HorizontalDivider(color = c.border, modifier = Modifier.padding(horizontal = 16.dp))
                                    val quotaSummary = if (isQuotaUnlimited) {
                                        "${formatBytesPrecise(quota.usedBytes)} / ${if (isEn) "Unlimited" else "Tanpa batas"}"
                                    } else if (quota.quotaBytes > 0L) {
                                        "${formatBytesPrecise(quota.usedBytes)} / ${formatBytes(quota.quotaBytes)}"
                                    } else {
                                        formatBytesPrecise(quota.usedBytes)
                                    }
                                    ProfileMenuRow(
                                        icon = Icons.Rounded.Storage,
                                        label = str.vaultStorageTitle,
                                        trailingValue = quotaSummary,
                                        onClick = { subpage = ProfileSubpage.VAULT },
                                    )
                                }
                            }
                        }

                        // ── Grup 2: Akun & Sesi ─────────────────────────────
                        item(key = "profile_group_2") {
                            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 18.dp) {
                                Column(modifier = Modifier.fillMaxWidth()) {
                                    ProfileMenuRow(
                                        icon = Icons.Rounded.Group,
                                        label = str.accountsTitle,
                                        trailingValue = "${state.savedAccounts.size}",
                                        onClick = { subpage = ProfileSubpage.ACCOUNTS },
                                    )
                                    HorizontalDivider(color = c.border, modifier = Modifier.padding(horizontal = 16.dp))
                                    ProfileMenuRow(
                                        icon = Icons.AutoMirrored.Rounded.Logout,
                                        label = if (isEn) "Sign Out" else "Keluar dari Akun",
                                        tint = c.error,
                                        showChevron = false,
                                        onClick = onLogout,
                                    )
                                }
                            }
                        }

                        if (state.vaultUploads.isNotEmpty()) {
                            item(key = "profile_active_uploads") {
                                BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 18.dp) {
                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(14.dp),
                                        verticalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Text(
                                            text = str.uploadQueueTitle,
                                            color = c.ink,
                                            fontSize = 13.5.sp,
                                            fontWeight = FontWeight.ExtraBold,
                                        )
                                        state.vaultUploads.forEach { task ->
                                            VaultUploadProgressRow(
                                                task = task,
                                                isEnglish = isEn,
                                                onDismiss = { onDismissUpload(task.id) },
                                                onRetry = { onRetryUpload(task.id) },
                                            )
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                ProfileSubpage.EDIT -> {
                    EditProfileContent(
                        state = state,
                        profile = profile,
                        isEn = isEn,
                        onPickAvatar = onPickAvatar,
                        onDeleteAvatar = onDeleteAvatar,
                        onSaveProfile = onSaveProfile,
                        onUsernameDraftChanged = onUsernameDraftChanged,
                        onChangeUsername = onChangeUsername,
                        onSendEmailVerification = onSendEmailVerification,
                        onConfirmEmailBind = onConfirmEmailBind,
                        onCancelPendingEmail = onCancelPendingEmail,
                        onSendPasswordChangeCode = onSendPasswordChangeCode,
                        onChangePassword = onChangePassword,
                        onStartPasswordReset = onStartPasswordReset,
                        onRestartPasswordReset = onRestartPasswordReset,
                        onCancelPasswordReset = onCancelPasswordReset,
                        onRequestPasswordReset = onRequestPasswordReset,
                        onConfirmPasswordReset = onConfirmPasswordReset,
                    )
                }

                ProfileSubpage.STATS -> {
                    val periodStats = state.statsPeriodPayload?.takeIf { it.series.isNotEmpty() || it.totalPlays > 0L }
                    val activeStats = periodStats ?: stats
                    val periodLabel = when (state.statsPeriod) {
                        "day" -> if (isEn) "Today" else "Hari ini"
                        "week" -> if (isEn) "Last 7 days" else "7 hari terakhir"
                        "month" -> if (isEn) "Last 30 days" else "30 hari terakhir"
                        "year" -> if (isEn) "Last 12 months" else "12 bulan terakhir"
                        else -> if (isEn) "Selected period" else "Periode dipilih"
                    }
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 4.dp, bottom = 32.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        item(key = "stats_activity_chart") {
                            ListeningActivityChartCard(
                                period = state.statsPeriod,
                                metric = state.statsMetric,
                                series = state.statsPeriodPayload?.series.orEmpty(),
                                loading = state.statsChartLoading,
                                errorMsg = state.statsChartError,
                                isEn = isEn,
                                onSelectPeriod = onSelectStatsPeriod,
                                onSelectMetric = onSelectStatsMetric,
                            )
                        }

                        if (activeStats.historyCapped) {
                            item(key = "stats_cap_notice") {
                                Surface(
                                    shape = RoundedCornerShape(14.dp),
                                    color = c.accentSoft,
                                    border = BorderStroke(1.dp, c.accentBorder),
                                    modifier = Modifier.fillMaxWidth(),
                                ) {
                                    Row(
                                        modifier = Modifier.padding(12.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.Info,
                                            contentDescription = null,
                                            tint = c.accent,
                                            modifier = Modifier.size(18.dp),
                                        )
                                        Text(
                                            text = if (isEn) {
                                                "Showing real stats from the latest 200 plays (server /api/v1/history currently caps limit at 200)."
                                            } else {
                                                "Statistik dihitung nyata dari 200 riwayat putar terakhir (endpoint /api/v1/history server membatasi maks. 200 entri)."
                                            },
                                            color = c.ink,
                                            fontSize = 11.5.sp,
                                            lineHeight = 16.sp,
                                        )
                                    }
                                }
                            }
                        }

                        item(key = "stats_kpi") {
                            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(16.dp),
                                    verticalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Text(
                                            text = periodLabel.uppercase(),
                                            color = c.soft,
                                            fontSize = 10.5.sp,
                                            fontWeight = FontWeight.Bold,
                                        )
                                        if (state.profileStatsLoading || state.statsChartLoading) {
                                            CircularProgressIndicator(
                                                color = c.accent,
                                                strokeWidth = 2.dp,
                                                modifier = Modifier.size(14.dp),
                                            )
                                        }
                                    }
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        StatKpiTile(
                                            label = if (isEn) "Total Plays" else "Total Putar",
                                            value = if (activeStats.historyCapped) "${activeStats.totalPlays}+" else "${activeStats.totalPlays}x",
                                            sub = if (isEn) "${activeStats.uniqueTracks} unique songs" else "${activeStats.uniqueTracks} lagu unik",
                                            accent = true,
                                            modifier = Modifier.weight(1f),
                                        )
                                        StatKpiTile(
                                            label = if (isEn) "Listen Time" else "Waktu Dengar",
                                            value = formatListenDuration(activeStats.totalListenMs, isEn),
                                            sub = if (isEn) "${activeStats.uniqueArtists} artists" else "${activeStats.uniqueArtists} artis unik",
                                            modifier = Modifier.weight(1f),
                                        )
                                    }
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        StatKpiTile(
                                            label = "Hi-Res Lossless",
                                            value = "${activeStats.hiresPct}%",
                                            sub = if (isEn) "True >16-bit / >48 kHz" else "Asli >16-bit / >48 kHz",
                                            highlightVault = true,
                                            modifier = Modifier.weight(1f),
                                        )
                                        StatKpiTile(
                                            label = if (isEn) "Top Album" else "Album Terfavorit",
                                            value = activeStats.topAlbum.ifBlank { "—" },
                                            sub = if (activeStats.topAlbumPlays > 0L) "${activeStats.topAlbumPlays}x · ${activeStats.topAlbumArtist}" else "—",
                                            compactValue = true,
                                            modifier = Modifier.weight(1f),
                                        )
                                    }
                                }
                            }
                        }

                        if (activeStats.topArtists.isNotEmpty()) {
                            item(key = "top_artists") {
                                BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(16.dp),
                                        verticalArrangement = Arrangement.spacedBy(10.dp),
                                    ) {
                                        Text(
                                            text = if (isEn) "Top Artists" else "Artis Teratas",
                                            color = c.ink,
                                            fontSize = 15.sp,
                                            fontWeight = FontWeight.ExtraBold,
                                        )
                                        activeStats.topArtists.forEachIndexed { idx, art ->
                                            BanksalMeterBar(
                                                label = "${idx + 1}. ${art.artist}",
                                                valueText = "${art.plays}x",
                                                ratio = art.ratio,
                                                fillColor = if (idx == 0) c.accent else c.vault,
                                            )
                                        }
                                    }
                                }
                            }
                        }

                        if (activeStats.topSongs.isNotEmpty()) {
                            item(key = "top_songs") {
                                val topTrackList = activeStats.topSongs.map { it.track }
                                BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .padding(16.dp),
                                        verticalArrangement = Arrangement.spacedBy(10.dp),
                                    ) {
                                        Row(
                                            modifier = Modifier.fillMaxWidth(),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.SpaceBetween,
                                        ) {
                                            Text(
                                                text = if (isEn) "Top Songs" else "Lagu Teratas",
                                                color = c.ink,
                                                fontSize = 15.sp,
                                                fontWeight = FontWeight.ExtraBold,
                                            )
                                            RoundIconButton(
                                                icon = Icons.Rounded.PlayArrow,
                                                contentDescription = if (isEn) "Play all" else "Putar semua",
                                                onClick = { onPlayTracks(topTrackList, 0) },
                                                size = 34.dp,
                                                primary = true,
                                            )
                                        }
                                        activeStats.topSongs.forEachIndexed { idx, item ->
                                            Row(
                                                modifier = Modifier
                                                    .fillMaxWidth()
                                                    .clip(RoundedCornerShape(12.dp))
                                                    .background(c.base)
                                                    .clickable { onPlayTracks(topTrackList, idx) }
                                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                                            ) {
                                                Text(
                                                    text = "${idx + 1}",
                                                    color = if (idx == 0) c.accent else c.soft,
                                                    fontSize = 12.5.sp,
                                                    fontWeight = FontWeight.ExtraBold,
                                                    modifier = Modifier.width(18.dp),
                                                )
                                                CoverThumb(
                                                    coverPath = state.coverPaths[item.track.coverHash],
                                                    size = 40.dp,
                                                    cornerRadius = 10.dp,
                                                )
                                                Column(modifier = Modifier.weight(1f)) {
                                                    Text(
                                                        text = item.track.title,
                                                        color = c.ink,
                                                        fontSize = 13.sp,
                                                        fontWeight = FontWeight.Bold,
                                                        maxLines = 1,
                                                        overflow = TextOverflow.Ellipsis,
                                                    )
                                                    Text(
                                                        text = item.track.artist,
                                                        color = c.soft,
                                                        fontSize = 11.sp,
                                                        maxLines = 1,
                                                        overflow = TextOverflow.Ellipsis,
                                                    )
                                                }
                                                Text(
                                                    text = "${item.plays}x",
                                                    color = c.accent,
                                                    fontSize = 12.sp,
                                                    fontWeight = FontWeight.ExtraBold,
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                ProfileSubpage.VAULT -> {
                    VaultManagerContent(
                        state = state,
                        isEn = isEn,
                        quotaRatio = quotaRatio,
                        onPickVaultFiles = onPickVaultFiles,
                        onDismissUpload = onDismissUpload,
                        onRetryUpload = onRetryUpload,
                        onDeleteVaultTracks = onDeleteVaultTracks,
                        onUpdateVaultVisibility = onUpdateVaultVisibility,
                        onEditVaultMetadata = onEditVaultMetadata,
                        onDeleteVaultTrack = onDeleteVaultTrack,
                    )
                }

                ProfileSubpage.ACCOUNTS -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 4.dp, bottom = 32.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        item(key = "accounts_card") {
                            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(16.dp),
                                    verticalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Text(
                                            text = if (isEn) "Saved Accounts" else "Daftar Akun",
                                            color = c.ink,
                                            fontSize = 15.sp,
                                            fontWeight = FontWeight.ExtraBold,
                                        )
                                        OutlinedButton(
                                            onClick = onAddAccount,
                                            shape = RoundedCornerShape(10.dp),
                                            contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                                            border = BorderStroke(1.dp, c.accentBorder),
                                            modifier = Modifier.height(32.dp),
                                        ) {
                                            Icon(Icons.Rounded.Add, contentDescription = null, tint = c.accent, modifier = Modifier.size(15.dp))
                                            Spacer(Modifier.width(4.dp))
                                            Text(if (isEn) "Add" else "Tambah", color = c.accent, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                                        }
                                    }

                                    state.savedAccounts.forEach { saved ->
                                        val isCurrent = saved.id == acct?.id
                                        Row(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .clip(RoundedCornerShape(13.dp))
                                                .background(if (isCurrent) c.accentSoft else c.base)
                                                .border(
                                                    width = if (isCurrent) 1.4.dp else 1.dp,
                                                    color = if (isCurrent) c.accentBorder else c.border,
                                                    shape = RoundedCornerShape(13.dp),
                                                )
                                                .clickable(enabled = !isCurrent) { onSwitchAccount(saved.id) }
                                                .padding(horizontal = 12.dp, vertical = 10.dp),
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(10.dp),
                                        ) {
                                            Column(modifier = Modifier.weight(1f)) {
                                                Text(
                                                    text = saved.username,
                                                    color = if (isCurrent) c.accent else c.ink,
                                                    fontSize = 13.5.sp,
                                                    fontWeight = FontWeight.Bold,
                                                    maxLines = 1,
                                                )
                                                Text(
                                                    text = tierDisplayLabel(saved.tier, str),
                                                    color = c.soft,
                                                    fontSize = 11.sp,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                            }
                                            if (isCurrent) {
                                                Icon(
                                                    imageVector = Icons.Rounded.CheckCircle,
                                                    contentDescription = null,
                                                    tint = c.accent,
                                                    modifier = Modifier.size(20.dp),
                                                )
                                            } else {
                                                IconButton(
                                                    onClick = { onRemoveAccount(saved.id) },
                                                    modifier = Modifier.size(30.dp),
                                                ) {
                                                    Icon(
                                                        imageVector = Icons.Rounded.DeleteOutline,
                                                        contentDescription = if (isEn) "Remove" else "Hapus",
                                                        tint = c.soft,
                                                        modifier = Modifier.size(18.dp),
                                                    )
                                                }
                                            }
                                        }
                                    }

                                    Spacer(Modifier.height(2.dp))
                                    OutlinedButton(
                                        onClick = onLogout,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .height(42.dp),
                                        shape = RoundedCornerShape(12.dp),
                                        border = BorderStroke(1.dp, c.error.copy(alpha = 0.45f)),
                                        colors = ButtonDefaults.outlinedButtonColors(contentColor = c.error),
                                    ) {
                                        Icon(Icons.AutoMirrored.Rounded.Logout, contentDescription = null, modifier = Modifier.size(16.dp))
                                        Spacer(Modifier.width(6.dp))
                                        Text(
                                            text = if (isEn) "Sign Out Active Account" else "Keluar dari Akun Aktif",
                                            fontSize = 12.5.sp,
                                            fontWeight = FontWeight.Bold,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if (showBillingDialog) {
        BillingDialog(
            accountId = acct?.id.orEmpty().ifBlank { profile?.id?.toString().orEmpty() },
            initialEmail = profile?.email.orEmpty(),
            onDismiss = { showBillingDialog = false },
            onSettled = { onRefresh() },
        )
    }
}

@Composable
private fun EditProfileContent(
    state: MainUiState,
    profile: UserProfile?,
    isEn: Boolean,
    onPickAvatar: () -> Unit,
    onDeleteAvatar: () -> Unit,
    onSaveProfile: (String, String, String, String) -> Unit,
    onUsernameDraftChanged: (String) -> Unit,
    onChangeUsername: (String, String) -> Unit,
    onSendEmailVerification: (String, String) -> Unit,
    onConfirmEmailBind: (String) -> Unit,
    onCancelPendingEmail: () -> Unit,
    onSendPasswordChangeCode: () -> Unit,
    onChangePassword: (String, String, String) -> Unit,
    onStartPasswordReset: () -> Unit,
    onRestartPasswordReset: () -> Unit,
    onCancelPasswordReset: () -> Unit,
    onRequestPasswordReset: (String) -> Unit,
    onConfirmPasswordReset: (String, String, String) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val initialDisplay = profile?.display?.takeIf { it.isNotBlank() } ?: profile?.username.orEmpty()
    var usernameInput by remember(profile?.id, profile?.username) { mutableStateOf(profile?.username.orEmpty()) }
    var usernamePassword by remember { mutableStateOf("") }
    var display by remember(profile?.id, profile?.display, profile?.username) { mutableStateOf(initialDisplay) }
    var bio by remember(profile?.id, profile?.bio) { mutableStateOf(profile?.bio.orEmpty()) }
    var email by remember(profile?.id, profile?.email) { mutableStateOf(profile?.email.orEmpty()) }
    var emailCurrentPassword by remember { mutableStateOf("") }
    var emailOtpCode by remember { mutableStateOf("") }

    var currentPassword by remember { mutableStateOf("") }
    var newPassword by remember { mutableStateOf("") }
    var confirmPassword by remember { mutableStateOf("") }
    var passwordOtpCode by remember { mutableStateOf("") }
    var passwordError by remember { mutableStateOf<String?>(null) }

    var resetEmail by remember(profile?.id, profile?.email) { mutableStateOf(profile?.email.orEmpty()) }
    var resetCode by remember { mutableStateOf("") }
    var resetNewPw by remember { mutableStateOf("") }
    var resetConfirmPw by remember { mutableStateOf("") }
    var resetLocalError by remember { mutableStateOf<String?>(null) }

    val emailVerified = profile?.emailVerified == true
    val pendingEmail = profile?.pendingEmail.orEmpty()
    val curEmail = profile?.email.orEmpty()
    val needsEmailReauth = emailVerified && !email.trim().equals(curEmail.trim(), ignoreCase = true)

    LazyColumn(
        modifier = Modifier
            .fillMaxSize()
            .imePadding(),
        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 4.dp, bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item(key = "edit_avatar_card") {
            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(14.dp),
                ) {
                    val displayName = profile?.display?.takeIf { it.isNotBlank() } ?: profile?.username.orEmpty()
                    Box(
                        modifier = Modifier
                            .size(72.dp)
                            .clip(CircleShape)
                            .background(c.accentSoft)
                            .border(2.dp, c.accentBorder, CircleShape),
                        contentAlignment = Alignment.Center,
                    ) {
                        if (!state.profileAvatarPath.isNullOrBlank()) {
                            AsyncImage(
                                model = File(state.profileAvatarPath),
                                contentDescription = if (isEn) "Avatar" else "Avatar",
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.fillMaxSize(),
                            )
                        } else {
                            Text(
                                text = displayName.ifBlank { "U" }.take(2).uppercase(),
                                color = c.accent,
                                fontSize = 24.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                        }
                    }
                    Column(
                        modifier = Modifier.weight(1f),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = if (isEn) "Profile Photo (JPEG/PNG/WebP, max 1 MB)" else "Foto Profil (JPEG/PNG/WebP, maks 1 MB)",
                            color = c.soft,
                            fontSize = 11.5.sp,
                        )
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            OutlinedButton(
                                onClick = onPickAvatar,
                                enabled = !state.avatarBusy,
                                shape = RoundedCornerShape(10.dp),
                                border = BorderStroke(1.dp, c.accentBorder),
                                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                            ) {
                                Text(
                                    text = if (state.avatarBusy) str.profileAvatarBusy else str.profileAvatarChange,
                                    color = if (state.avatarBusy) c.placeholder else c.accent,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                            if (!state.profileAvatarPath.isNullOrBlank() || !profile?.avatarUrl.isNullOrBlank()) {
                                TextButton(
                                    onClick = onDeleteAvatar,
                                    enabled = !state.avatarBusy,
                                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                                ) {
                                    Text(
                                        text = str.profileAvatarDelete,
                                        color = c.error,
                                        fontSize = 11.5.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }

        item(key = "edit_profile_form") {
            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text(
                        text = str.editProfileTitle,
                        color = c.ink,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    val curUname = profile?.username.orEmpty()
                    val unameChanged = usernameInput.trim() != curUname && usernameInput.trim().isNotEmpty()
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = if ((profile?.id ?: 0L) > 0L) "${str.usernameLabel} · ID ${profile?.id}" else str.usernameLabel,
                            color = c.soft,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        val uBadge: Pair<String, androidx.compose.ui.graphics.Color>? = when (state.usernameCheckState) {
                            "checking" -> str.usernameChecking to c.soft
                            "available" -> str.usernameAvailable to c.vault
                            "taken" -> str.usernameTaken to c.error
                            "invalid" -> str.usernameInvalid to c.error
                            else -> null
                        }
                        if (uBadge != null) {
                            Text(
                                text = uBadge.first,
                                color = uBadge.second,
                                fontSize = 10.5.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                    }
                    ProfileTextField(
                        value = usernameInput,
                        onValueChange = {
                            usernameInput = it
                            onUsernameDraftChanged(it)
                        },
                        label = str.usernameLabel,
                        maxLength = 32,
                    )
                    Text(
                        text = state.usernameCheckReason.ifBlank { str.usernameHint },
                        color = if (state.usernameCheckReason.isNotBlank()) c.error else c.placeholder,
                        fontSize = 11.sp,
                    )
                    if (unameChanged) {
                        ProfileTextField(
                            value = usernamePassword,
                            onValueChange = { usernamePassword = it },
                            label = str.passwordCurrentLabel,
                            maxLength = 128,
                            keyboardType = KeyboardType.Password,
                            visualTransformation = PasswordVisualTransformation(),
                        )
                        val canSaveUname = !state.usernameBusy &&
                            state.usernameCheckState in setOf("available", "unchanged") &&
                            usernamePassword.isNotEmpty()
                        OutlinedButton(
                            onClick = {
                                onChangeUsername(usernameInput.trim(), usernamePassword)
                                usernamePassword = ""
                            },
                            enabled = canSaveUname,
                            shape = RoundedCornerShape(10.dp),
                            border = BorderStroke(1.dp, c.accentBorder),
                        ) {
                            Text(
                                text = if (state.usernameBusy) "…" else str.usernameSaveBtn,
                                color = if (canSaveUname) c.accent else c.placeholder,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                    }
                    ProfileTextField(
                        value = display,
                        onValueChange = { display = it },
                        label = str.profileDisplayLabel,
                        maxLength = 60,
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(text = str.profileEmailLabel, color = c.soft, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                        val badgeLabel = when {
                            pendingEmail.isNotBlank() -> str.emailPendingBadge
                            emailVerified -> str.emailVerifiedBadge
                            curEmail.isNotBlank() -> str.emailUnverifiedBadge
                            else -> null
                        }
                        if (badgeLabel != null) {
                            Text(
                                text = badgeLabel,
                                color = if (emailVerified && pendingEmail.isBlank()) c.vault else c.accent,
                                fontSize = 10.5.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                    }
                    ProfileTextField(
                        value = email,
                        onValueChange = { email = it },
                        label = str.profileEmailLabel,
                        maxLength = 160,
                        keyboardType = KeyboardType.Email,
                    )
                    Text(
                        text = str.emailOtpHint,
                        color = c.placeholder,
                        fontSize = 11.sp,
                    )
                    if (needsEmailReauth) {
                        ProfileTextField(
                            value = emailCurrentPassword,
                            onValueChange = { emailCurrentPassword = it },
                            label = "${str.passwordCurrentLabel} (${str.emailReauthHint})",
                            maxLength = 160,
                            keyboardType = KeyboardType.Password,
                            visualTransformation = PasswordVisualTransformation(),
                        )
                    }
                    if (pendingEmail.isNotBlank()) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(12.dp))
                                .background(c.low)
                                .border(1.dp, c.border, RoundedCornerShape(12.dp))
                                .padding(12.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Text(
                                text = if (isEn) "Enter the 6-digit code sent to $pendingEmail:" else "Masukkan kode 6 digit yang dikirim ke $pendingEmail:",
                                color = c.soft,
                                fontSize = 11.5.sp,
                            )
                            ProfileTextField(
                                value = emailOtpCode,
                                onValueChange = { emailOtpCode = it },
                                label = str.otpCodePlaceholder,
                                maxLength = 6,
                                keyboardType = KeyboardType.Number,
                            )
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                Button(
                                    onClick = { onConfirmEmailBind(emailOtpCode); emailOtpCode = "" },
                                    enabled = !state.emailOtpBusy,
                                    shape = RoundedCornerShape(10.dp),
                                    colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                                ) {
                                    Text(str.emailVerifyBtn, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                                }
                                OutlinedButton(
                                    onClick = { onSendEmailVerification(pendingEmail, "") },
                                    enabled = !state.emailOtpBusy,
                                    shape = RoundedCornerShape(10.dp),
                                ) {
                                    Text(str.emailResendCodeBtn, fontSize = 11.5.sp)
                                }
                                TextButton(
                                    onClick = { onCancelPendingEmail(); emailOtpCode = "" },
                                    enabled = !state.emailOtpBusy,
                                ) {
                                    Text(str.emailCancelBtn, color = c.soft, fontSize = 11.5.sp)
                                }
                            }
                        }
                    } else if (curEmail.isNotBlank() && !emailVerified) {
                        OutlinedButton(
                            onClick = { onSendEmailVerification(curEmail, "") },
                            enabled = !state.emailOtpBusy,
                            shape = RoundedCornerShape(10.dp),
                        ) {
                            Text(str.emailSendCodeBtn, color = c.accent, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(text = str.profileBioLabel, color = c.soft, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                        Text(text = "${bio.length} / 300", color = if (bio.length >= 300) c.accent else c.placeholder, fontSize = 11.sp)
                    }
                    ProfileTextField(
                        value = bio,
                        onValueChange = { bio = it },
                        label = str.profileBioLabel,
                        maxLength = 300,
                        singleLine = false,
                        minLines = 4,
                    )
                    Button(
                        onClick = {
                            onSaveProfile(display, bio, email, emailCurrentPassword)
                            emailCurrentPassword = ""
                        },
                        enabled = !state.profileBusy,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(44.dp),
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = c.primary,
                            contentColor = c.onPrimary,
                        ),
                    ) {
                        if (state.profileBusy) {
                            CircularProgressIndicator(
                                color = c.onPrimary,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(16.dp),
                            )
                            Spacer(Modifier.width(8.dp))
                        }
                        Text(
                            text = if (state.profileBusy) str.profileSaving else str.profileSaveBtn,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                }
            }
        }

        item(key = "edit_password_form") {
            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = if (state.resetStep.isEmpty()) str.passwordSectionTitle else str.resetPasswordTitle,
                            color = c.ink,
                            fontSize = 15.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                        if (state.resetStep.isEmpty()) {
                            Text(
                                text = str.forgotPasswordLink,
                                color = c.accent,
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.clickable {
                                    resetCode = ""
                                    resetNewPw = ""
                                    resetConfirmPw = ""
                                    resetLocalError = null
                                    onStartPasswordReset()
                                },
                            )
                        }
                    }
                    if (state.resetStep == "request" || state.resetStep == "confirm") {
                        ProfileTextField(
                            value = resetEmail,
                            onValueChange = { resetEmail = it; resetLocalError = null },
                            label = str.profileEmailLabel,
                            maxLength = 160,
                            keyboardType = KeyboardType.Email,
                        )
                        if (state.resetStep == "confirm") {
                            if (!state.resetInfo.isNullOrBlank()) {
                                Text(text = state.resetInfo, color = c.accent, fontSize = 11.5.sp)
                            }
                            ProfileTextField(
                                value = resetCode,
                                onValueChange = { resetCode = it; resetLocalError = null },
                                label = str.otpCodePlaceholder,
                                maxLength = 6,
                                keyboardType = KeyboardType.Number,
                            )
                            val resetShort = resetNewPw.isNotEmpty() && resetNewPw.length < 8
                            val resetMismatch = resetConfirmPw.isNotEmpty() && resetConfirmPw != resetNewPw
                            ProfileTextField(
                                value = resetNewPw,
                                onValueChange = { resetNewPw = it; resetLocalError = null },
                                label = str.passwordNewLabel,
                                maxLength = 160,
                                keyboardType = KeyboardType.Password,
                                visualTransformation = PasswordVisualTransformation(),
                                isError = resetShort,
                                errorText = if (resetShort) str.passwordMinMsg else null,
                            )
                            ProfileTextField(
                                value = resetConfirmPw,
                                onValueChange = { resetConfirmPw = it; resetLocalError = null },
                                label = str.passwordConfirmLabel,
                                maxLength = 160,
                                keyboardType = KeyboardType.Password,
                                visualTransformation = PasswordVisualTransformation(),
                                isError = resetMismatch,
                                errorText = if (resetMismatch) str.passwordMismatchMsg else null,
                            )
                        }
                        val shownErr = resetLocalError ?: state.resetError
                        if (!shownErr.isNullOrBlank()) {
                            Text(text = shownErr, color = c.error, fontSize = 11.5.sp, fontWeight = FontWeight.SemiBold)
                        }
                        val resetInvalid = state.resetStep == "confirm" &&
                            (resetNewPw.length < 8 || resetConfirmPw != resetNewPw || resetCode.trim().length != 6)
                        Button(
                            onClick = {
                                if (state.resetStep == "confirm") {
                                    if (resetNewPw != resetConfirmPw) {
                                        resetLocalError = str.passwordMismatchMsg
                                    } else {
                                        onConfirmPasswordReset(resetEmail, resetCode, resetNewPw)
                                    }
                                } else {
                                    onRequestPasswordReset(resetEmail)
                                }
                            },
                            enabled = !state.resetBusy && !resetInvalid,
                            modifier = Modifier.fillMaxWidth().height(44.dp),
                            shape = RoundedCornerShape(12.dp),
                            colors = ButtonDefaults.buttonColors(containerColor = c.primary, contentColor = c.onPrimary),
                        ) {
                            Text(
                                text = if (state.resetBusy) str.credentialsUpdating else if (state.resetStep == "confirm") str.resetConfirmBtn else str.resetSendCodeBtn,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            if (state.resetStep == "confirm") {
                                TextButton(
                                    enabled = !state.resetBusy,
                                    onClick = {
                                        resetCode = ""
                                        resetLocalError = null
                                        onRequestPasswordReset(resetEmail.trim())
                                    },
                                ) {
                                    Text(str.emailResendCodeBtn, color = if (state.resetBusy) c.placeholder else c.accent, fontSize = 12.sp)
                                }
                            } else {
                                Spacer(Modifier.width(1.dp))
                            }
                            TextButton(onClick = {
                                resetCode = ""
                                resetNewPw = ""
                                resetConfirmPw = ""
                                resetLocalError = null
                                onCancelPasswordReset()
                            }) {
                                Text(str.resetBackToLoginBtn, color = c.soft, fontSize = 12.sp)
                            }
                        }
                    } else {
                    Text(
                        text = str.passwordSectionSub,
                        color = c.soft,
                        fontSize = 11.5.sp,
                    )
                    val pwShort = newPassword.isNotEmpty() && newPassword.length < 8
                    val pwMismatch = confirmPassword.isNotEmpty() && confirmPassword != newPassword
                    val pwInvalid = currentPassword.isEmpty() || newPassword.length < 8 || confirmPassword != newPassword ||
                        (emailVerified && passwordOtpCode.trim().length != 6)
                    ProfileTextField(
                        value = currentPassword,
                        onValueChange = {
                            currentPassword = it
                            if (passwordError != null) passwordError = null
                        },
                        label = str.passwordCurrentLabel,
                        maxLength = 160,
                        keyboardType = KeyboardType.Password,
                        visualTransformation = PasswordVisualTransformation(),
                    )
                    ProfileTextField(
                        value = newPassword,
                        onValueChange = {
                            newPassword = it
                            if (passwordError != null) passwordError = null
                        },
                        label = str.passwordNewLabel,
                        maxLength = 160,
                        keyboardType = KeyboardType.Password,
                        visualTransformation = PasswordVisualTransformation(),
                        isError = pwShort,
                        errorText = if (pwShort) str.passwordMinMsg else null,
                    )
                    ProfileTextField(
                        value = confirmPassword,
                        onValueChange = {
                            confirmPassword = it
                            if (passwordError != null) passwordError = null
                        },
                        label = str.passwordConfirmLabel,
                        maxLength = 160,
                        keyboardType = KeyboardType.Password,
                        visualTransformation = PasswordVisualTransformation(),
                        isError = pwMismatch,
                        errorText = if (pwMismatch) str.passwordMismatchMsg else null,
                    )
                    if (emailVerified) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            ProfileTextField(
                                value = passwordOtpCode,
                                onValueChange = { passwordOtpCode = it; passwordError = null },
                                label = str.pwOtpLabel,
                                maxLength = 6,
                                keyboardType = KeyboardType.Number,
                                modifier = Modifier.weight(1f),
                            )
                            OutlinedButton(
                                onClick = onSendPasswordChangeCode,
                                enabled = !state.passwordCodeBusy,
                                shape = RoundedCornerShape(10.dp),
                            ) {
                                Text(
                                    text = if (state.passwordCodeBusy) "..." else str.pwSendCodeBtn,
                                    color = c.accent,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                        }
                        if (state.passwordOtpSentTo.isNotBlank()) {
                            Text(
                                text = if (isEn) "Code sent to ${state.passwordOtpSentTo} (valid 10 min)." else "Kode terkirim ke ${state.passwordOtpSentTo} (berlaku 10 menit).",
                                color = c.placeholder,
                                fontSize = 11.sp,
                            )
                        }
                    }
                    val pwdError = passwordError
                    if (!pwdError.isNullOrBlank()) {
                        Text(
                            text = pwdError,
                            color = c.error,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    Button(
                        onClick = {
                            val validation = when {
                                currentPassword.isEmpty() -> str.passwordCurrentRequiredMsg
                                newPassword.length < 8 -> str.passwordMinMsg
                                confirmPassword != newPassword -> str.passwordMismatchMsg
                                emailVerified && passwordOtpCode.trim().length != 6 -> str.otpCodePlaceholder
                                else -> null
                            }
                            passwordError = validation
                            if (validation == null) {
                                onChangePassword(currentPassword, newPassword, passwordOtpCode.trim())
                                currentPassword = ""
                                newPassword = ""
                                confirmPassword = ""
                                passwordOtpCode = ""
                            }
                        },
                        enabled = !state.passwordBusy && !pwInvalid,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(44.dp),
                        shape = RoundedCornerShape(12.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = c.primary,
                            contentColor = c.onPrimary,
                        ),
                    ) {
                        if (state.passwordBusy) {
                            CircularProgressIndicator(
                                color = c.onPrimary,
                                strokeWidth = 2.dp,
                                modifier = Modifier.size(16.dp),
                            )
                            Spacer(Modifier.width(8.dp))
                        }
                        Text(
                            text = if (state.passwordBusy) str.credentialsUpdating else str.passwordChangeBtn,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                    }
                }
            }
        }
    }
}

@Composable
private fun ListeningActivityChartCard(
    period: String,
    metric: String,
    series: List<ListeningChartPoint>,
    loading: Boolean,
    errorMsg: String?,
    isEn: Boolean,
    onSelectPeriod: (String) -> Unit,
    onSelectMetric: (String) -> Unit,
) {
    val c = BanksalTheme.colors
    val values = remember(series, metric) {
        series.map { pt ->
            if (metric == "time") pt.listenMs.coerceAtLeast(0L) / 60_000f
            else pt.plays.coerceAtLeast(0L).toFloat()
        }
    }
    val maxVal = values.maxOrNull() ?: 0f
    val defaultIdx = remember(values) {
        var best = -1
        var bestVal = 0f
        values.forEachIndexed { idx, v ->
            if (v > 0f && v >= bestVal) {
                bestVal = v
                best = idx
            }
        }
        if (best >= 0) best else (values.size - 1).coerceAtLeast(0)
    }
    var selectedIdx by remember(period, series.size) { mutableIntStateOf(-1) }
    val activeIdx = if (selectedIdx in series.indices) selectedIdx else defaultIdx

    val totalHires = series.sumOf { it.hiresPlays.coerceAtLeast(0L) }
    val totalHiresMs = series.sumOf { it.hiresListenMs.coerceAtLeast(0L) }
    val timeSplitSupported = metric != "time" || totalHires == 0L || totalHiresMs > 0L

    val periodOpts = listOf(
        "day" to if (isEn) "Daily" else "Harian",
        "week" to if (isEn) "Weekly" else "Mingguan",
        "month" to if (isEn) "Monthly" else "Bulanan",
        "year" to if (isEn) "Yearly" else "Tahunan",
    )

    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = if (isEn) "Listening Activity" else "Aktivitas Mendengar",
                    color = c.ink,
                    fontSize = 15.sp,
                    fontWeight = FontWeight.ExtraBold,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("plays" to if (isEn) "Plays" else "Putar", "time" to if (isEn) "Time" else "Durasi").forEach { (k, lbl) ->
                        val active = metric == k
                        Surface(
                            shape = RoundedCornerShape(999.dp),
                            color = if (active) c.accentSoft else c.base,
                            border = BorderStroke(1.dp, if (active) c.accentBorder else c.borderSolid),
                            modifier = Modifier.clickable { onSelectMetric(k) },
                        ) {
                            Text(
                                text = lbl,
                                color = if (active) c.accent else c.soft,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.Bold,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                            )
                        }
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                periodOpts.forEach { (k, lbl) ->
                    val active = period == k
                    Surface(
                        shape = RoundedCornerShape(10.dp),
                        color = if (active) c.accentSoft else c.base,
                        border = BorderStroke(1.dp, if (active) c.accentBorder else c.borderSolid),
                        modifier = Modifier
                            .weight(1f)
                            .clickable { onSelectPeriod(k) },
                    ) {
                        Text(
                            text = lbl,
                            color = if (active) c.accent else c.soft,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                            textAlign = TextAlign.Center,
                            maxLines = 1,
                            modifier = Modifier.padding(vertical = 7.dp),
                        )
                    }
                }
            }

            if (loading && series.isEmpty()) {
                Box(
                    modifier = Modifier.fillMaxWidth().height(160.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator(color = c.accent, strokeWidth = 2.dp, modifier = Modifier.size(22.dp))
                }
            } else if (series.isEmpty()) {
                Text(
                    text = errorMsg ?: if (isEn) "No activity data for this period." else "Belum ada aktivitas untuk periode ini.",
                    color = c.soft,
                    fontSize = 12.sp,
                )
            } else {
                val activePt = series.getOrNull(activeIdx)
                if (activePt != null) {
                    val activeValText = if (metric == "time") {
                        formatListenDuration(activePt.listenMs, isEn)
                    } else {
                        "${activePt.plays}x"
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = activePt.label.ifBlank { activePt.key },
                            color = c.soft,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = activeValText,
                            color = c.accent,
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                    }
                }

                // Stacked bar chart (Hi-Res = accent, Standard = vault) matching Desktop
                val barGap = when (period) {
                    "week" -> 8.dp
                    "year" -> 5.dp
                    else -> 2.dp
                }
                val topAxis = if (metric == "time") {
                    val mins = maxVal.coerceAtLeast(1f)
                    if (mins >= 60f) String.format(java.util.Locale.US, "%.1f%s", mins / 60f, if (isEn) "h" else "j")
                    else "${kotlin.math.ceil(mins.toDouble()).toInt()}m"
                } else {
                    "${kotlin.math.ceil(maxVal.coerceAtLeast(1f).toDouble()).toInt()}"
                }
                Row(
                    modifier = Modifier.fillMaxWidth().height(148.dp),
                    verticalAlignment = Alignment.Bottom,
                ) {
                    Column(
                        modifier = Modifier.width(34.dp).fillMaxSize().padding(bottom = 20.dp),
                        verticalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(topAxis, color = c.placeholder, fontSize = 9.5.sp, maxLines = 1)
                        Text("0", color = c.placeholder, fontSize = 9.5.sp, maxLines = 1)
                    }
                    Column(modifier = Modifier.weight(1f).fillMaxSize()) {
                        Row(
                            modifier = Modifier.fillMaxWidth().weight(1f),
                            verticalAlignment = Alignment.Bottom,
                            horizontalArrangement = Arrangement.spacedBy(barGap),
                        ) {
                            series.forEachIndexed { idx, pt ->
                                val v = values[idx]
                                val hasVal = v > 0f && maxVal > 0f
                                val ratio = if (hasVal) (v / maxVal).coerceIn(0.05f, 1f) else 0f
                                val isSel = idx == activeIdx
                                val hiresFrac = if (metric == "time") {
                                    if (!timeSplitSupported) 1f
                                    else if (pt.listenMs > 0L) (pt.hiresListenMs.coerceIn(0L, pt.listenMs).toFloat() / pt.listenMs.toFloat())
                                    else 0f
                                } else {
                                    if (pt.plays > 0L) (pt.hiresPlays.coerceIn(0L, pt.plays).toFloat() / pt.plays.toFloat())
                                    else 0f
                                }
                                Box(
                                    modifier = Modifier
                                        .weight(1f)
                                        .fillMaxSize()
                                        .clickable { selectedIdx = idx },
                                    contentAlignment = Alignment.BottomCenter,
                                ) {
                                    if (hasVal) {
                                        val barH = (122f * ratio).coerceAtLeast(6f).dp
                                        val hiH = barH * hiresFrac
                                        val stdH = (barH - hiH).coerceAtLeast(0.dp)
                                        Column(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .clip(RoundedCornerShape(topStart = 4.dp, topEnd = 4.dp)),
                                        ) {
                                            if (stdH > 0.5.dp) {
                                                Box(
                                                    modifier = Modifier
                                                        .fillMaxWidth()
                                                        .height(stdH)
                                                        .background(c.vault.copy(alpha = if (isSel) 1f else 0.65f)),
                                                )
                                            }
                                            if (hiH > 0.5.dp) {
                                                Box(
                                                    modifier = Modifier
                                                        .fillMaxWidth()
                                                        .height(hiH)
                                                        .background(c.accent.copy(alpha = if (isSel) 1f else 0.82f)),
                                                )
                                            }
                                        }
                                    } else {
                                        Box(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .height(2.dp)
                                                .background(c.borderSolid.copy(alpha = if (isSel) 0.95f else 0.45f)),
                                        )
                                    }
                                }
                            }
                        }
                        Spacer(Modifier.height(4.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth().height(16.dp),
                            horizontalArrangement = Arrangement.spacedBy(barGap),
                        ) {
                            series.forEachIndexed { idx, pt ->
                                val showTick = when (period) {
                                    "week" -> true
                                    "year" -> idx % 2 == 0 || idx == series.lastIndex
                                    "day" -> idx % 4 == 0 || idx == series.lastIndex
                                    else -> idx == 0 || idx % 6 == 0 || idx == series.lastIndex
                                }
                                Box(modifier = Modifier.weight(1f), contentAlignment = Alignment.Center) {
                                    if (showTick) {
                                        Text(
                                            text = pt.label.ifBlank { pt.key.takeLast(2) }.take(4),
                                            color = if (idx == activeIdx) c.accent else c.placeholder,
                                            fontSize = 8.5.sp,
                                            maxLines = 1,
                                            softWrap = false,
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
                Row(
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        Box(Modifier.size(8.dp).clip(CircleShape).background(c.accent))
                        Text("Hi-Res", color = c.soft, fontSize = 10.5.sp)
                    }
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        Box(Modifier.size(8.dp).clip(CircleShape).background(c.vault))
                        Text(if (isEn) "Standard" else "Standar", color = c.soft, fontSize = 10.5.sp)
                    }
                }
            }
        }
    }
}

@Composable
private fun ProfileTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    maxLength: Int,
    modifier: Modifier = Modifier,
    singleLine: Boolean = true,
    minLines: Int = 1,
    keyboardType: KeyboardType = KeyboardType.Text,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    isError: Boolean = false,
    errorText: String? = null,
) {
    val c = BanksalTheme.colors
    val isPassword = keyboardType == KeyboardType.Password
    var revealed by remember { mutableStateOf(false) }
    val effectiveVisual = if (isPassword) {
        if (revealed) VisualTransformation.None else PasswordVisualTransformation()
    } else {
        visualTransformation
    }
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(3.dp)) {
        OutlinedTextField(
            value = value,
            onValueChange = { next -> if (next.length <= maxLength) onValueChange(next) },
            label = { Text(label) },
            singleLine = singleLine,
            minLines = if (singleLine) 1 else minLines,
            keyboardOptions = KeyboardOptions(keyboardType = keyboardType),
            visualTransformation = effectiveVisual,
            isError = isError,
            trailingIcon = if (isPassword) {
                {
                    IconButton(onClick = { revealed = !revealed }) {
                        Icon(
                            imageVector = if (revealed) Icons.Rounded.VisibilityOff else Icons.Rounded.Visibility,
                            contentDescription = if (revealed) "Hide password" else "Show password",
                            tint = if (revealed) c.accent else c.soft,
                        )
                    }
                }
            } else null,
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = if (isError) c.error else c.accent,
                unfocusedBorderColor = if (isError) c.error else c.borderSolid,
                errorBorderColor = c.error,
                errorLabelColor = c.error,
                focusedTextColor = c.ink,
                unfocusedTextColor = c.ink,
                focusedLabelColor = if (isError) c.error else c.accent,
                unfocusedLabelColor = if (isError) c.error else c.soft,
                cursorColor = c.accent,
            ),
            modifier = Modifier.fillMaxWidth(),
        )
        if (!errorText.isNullOrBlank()) {
            Text(
                text = errorText,
                color = c.error,
                fontSize = 11.sp,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }
}

@Composable
private fun VaultManagerContent(
    state: MainUiState,
    isEn: Boolean,
    quotaRatio: Float,
    onPickVaultFiles: () -> Unit,
    onDismissUpload: (String) -> Unit,
    onRetryUpload: (String) -> Unit,
    onDeleteVaultTracks: (List<PlayerTrack>) -> Unit,
    onUpdateVaultVisibility: (List<PlayerTrack>, String) -> Unit,
    onEditVaultMetadata: (PlayerTrack, String, String, String, Int) -> Unit,
    onDeleteVaultTrack: (PlayerTrack) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val quota = state.vaultQuota
    val tracks = state.vaultTracks
    val unknownArtist = if (isEn) "Unknown Artist" else "Artis Tidak Dikenal"
    val groups = remember(tracks, isEn) {
        groupVaultTracks(tracks, unknownArtist, str.singleNoAlbumLabel)
    }

    var selectedIds by remember { mutableStateOf(setOf<String>()) }
    var expandedArtists by remember { mutableStateOf(setOf<String>()) }
    var expandedAlbums by remember { mutableStateOf(setOf<String>()) }
    var bulkVisibility by remember { mutableStateOf("private") }
    var showDeleteConfirm by remember { mutableStateOf(false) }
    var editTrack by remember { mutableStateOf<PlayerTrack?>(null) }

    LaunchedEffect(tracks) {
        val validIds = tracks.mapTo(HashSet()) { it.id }
        selectedIds = selectedIds.intersect(validIds)
    }

    val selectedTracks = remember(tracks, selectedIds) { tracks.filter { it.id in selectedIds } }
    val allSelected = tracks.isNotEmpty() && selectedIds.size == tracks.size

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 28.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        item(key = "vault_quota_card") {
            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    val isQuotaUnlimited = quota.quotaUnlimited || state.profileUser?.role.equals("owner", ignoreCase = true)
                    BanksalMeterBar(
                        label = if (isEn) "Personal Vault Storage" else "Penyimpanan Vault Pribadi",
                        valueText = if (isQuotaUnlimited) {
                            "${formatBytesPrecise(quota.usedBytes)} / ${if (isEn) "Unlimited" else "Tanpa batas"}"
                        } else if (quota.quotaBytes > 0L) {
                            "${formatBytesPrecise(quota.usedBytes)} / ${formatBytes(quota.quotaBytes)}"
                        } else {
                            formatBytesPrecise(quota.usedBytes)
                        },
                        ratio = if (isQuotaUnlimited) 0f else quotaRatio,
                        fillColor = c.vault,
                    )
                    Text(
                        text = "${tierDisplayLabel(state.userTier, str, quota.tierName)} · ${str.vaultTrackCount(tracks.size)}",
                        color = c.soft,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Button(
                        onClick = onPickVaultFiles,
                        enabled = !state.vaultBulkBusy,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(40.dp),
                        shape = RoundedCornerShape(13.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = c.primary,
                            contentColor = c.onPrimary,
                        ),
                    ) {
                        Icon(Icons.Rounded.CloudUpload, contentDescription = null, modifier = Modifier.size(18.dp))
                        Spacer(Modifier.width(8.dp))
                        Text(
                            text = str.uploadDropzoneBtn,
                            fontSize = 12.5.sp,
                            fontWeight = FontWeight.Bold,
                        )
                    }
                    Text(
                        text = str.vaultUploadNote,
                        color = c.soft,
                        fontSize = 11.sp,
                        lineHeight = 15.sp,
                    )
                }
            }
        }

        if (state.vaultUploads.isNotEmpty()) {
            item(key = "vault_uploads_list") {
                BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = str.uploadQueueTitle,
                            color = c.ink,
                            fontSize = 14.5.sp,
                            fontWeight = FontWeight.ExtraBold,
                        )
                        state.vaultUploads.forEach { task ->
                            VaultUploadProgressRow(
                                task = task,
                                isEnglish = isEn,
                                onDismiss = { onDismissUpload(task.id) },
                                onRetry = { onRetryUpload(task.id) },
                            )
                        }
                    }
                }
            }
        }

        item(key = "vault_manager_header") {
            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 16.dp) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "${str.vaultManagerTitle} (${tracks.size})",
                                color = c.ink,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                            Text(
                                text = str.vaultManagerSub,
                                color = c.soft,
                                fontSize = 11.5.sp,
                                lineHeight = 16.sp,
                            )
                        }
                    }
                    if (tracks.isNotEmpty()) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(RoundedCornerShape(10.dp))
                                .clickable(enabled = !state.vaultBulkBusy) {
                                    selectedIds = if (allSelected) emptySet() else tracks.mapTo(HashSet()) { it.id }
                                }
                                .padding(vertical = 0.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(2.dp),
                        ) {
                            VaultSelectionBox(
                                checked = allSelected,
                                enabled = !state.vaultBulkBusy,
                                tint = c.accent,
                                onToggle = {
                                    selectedIds = if (allSelected) emptySet() else tracks.mapTo(HashSet()) { it.id }
                                },
                            )
                            Text(
                                text = str.vaultSelectAll,
                                color = c.ink,
                                fontSize = 12.5.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                    }
                }
            }
        }

        if (selectedIds.isNotEmpty()) {
            item(key = "vault_bulk_toolbar") {
                BanksalCard(
                    modifier = Modifier.fillMaxWidth(),
                    radius = 18.dp,
                    borderColor = c.accentBorder,
                    backgroundColor = c.accentSoft,
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                text = str.vaultSelectedCount(selectedIds.size),
                                color = c.accent,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                            if (state.vaultBulkBusy) {
                                CircularProgressIndicator(
                                    color = c.accent,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }
                        Text(
                            text = str.vaultVisibilityLabel,
                            color = c.soft,
                            fontSize = 11.sp,
                            fontWeight = FontWeight.Bold,
                        )
                        listOf(
                            "private" to str.vaultVisibilityPrivate,
                            "public_stream" to str.vaultVisibilityPublicStream,
                            "public_download" to str.vaultVisibilityPublicDownload,
                        ).forEach { (key, label) ->
                            val active = bulkVisibility == key
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(10.dp))
                                    .background(if (active) c.surface else Color.Transparent)
                                    .border(
                                        1.dp,
                                        if (active) c.accentBorder else c.border,
                                        RoundedCornerShape(10.dp),
                                    )
                                    .clickable(enabled = !state.vaultBulkBusy) { bulkVisibility = key }
                                    .padding(horizontal = 10.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(16.dp)
                                        .clip(CircleShape)
                                        .background(if (active) c.accent else c.lowest)
                                        .border(1.dp, if (active) c.accent else c.borderSolid, CircleShape),
                                    contentAlignment = Alignment.Center,
                                ) {
                                    if (active) {
                                        Icon(
                                            imageVector = Icons.Rounded.Check,
                                            contentDescription = null,
                                            tint = c.onPrimary,
                                            modifier = Modifier.size(12.dp),
                                        )
                                    }
                                }
                                Text(
                                    text = label,
                                    color = if (active) c.accent else c.ink,
                                    fontSize = 12.sp,
                                    fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                        }
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Button(
                                onClick = {
                                    onUpdateVaultVisibility(selectedTracks, bulkVisibility)
                                    selectedIds = emptySet()
                                },
                                enabled = !state.vaultBulkBusy && selectedTracks.isNotEmpty(),
                                modifier = Modifier
                                    .weight(1f)
                                    .height(40.dp),
                                shape = RoundedCornerShape(11.dp),
                                colors = ButtonDefaults.buttonColors(
                                    containerColor = c.accent,
                                    contentColor = c.onPrimary,
                                ),
                            ) {
                                Text(str.vaultApplyBtn, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                            }
                            OutlinedButton(
                                onClick = { showDeleteConfirm = true },
                                enabled = !state.vaultBulkBusy && selectedTracks.isNotEmpty(),
                                modifier = Modifier
                                    .weight(1f)
                                    .height(40.dp),
                                shape = RoundedCornerShape(11.dp),
                                border = BorderStroke(1.dp, c.error.copy(alpha = 0.55f)),
                                colors = ButtonDefaults.outlinedButtonColors(contentColor = c.error),
                            ) {
                                Icon(Icons.Rounded.DeleteOutline, contentDescription = null, modifier = Modifier.size(15.dp))
                                Spacer(Modifier.width(4.dp))
                                Text(str.vaultDeleteSelectedBtn, fontSize = 11.5.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                            }
                        }
                        TextButton(
                            onClick = { selectedIds = emptySet() },
                            enabled = !state.vaultBulkBusy,
                            modifier = Modifier.align(Alignment.End),
                            contentPadding = PaddingValues(horizontal = 6.dp, vertical = 2.dp),
                        ) {
                            Text(str.vaultClearSelection, color = c.soft, fontSize = 11.5.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }
            }
        }

        if (tracks.isEmpty()) {
            item(key = "vault_empty") {
                BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                    Text(
                        text = str.vaultEmptyState,
                        color = c.soft,
                        fontSize = 12.5.sp,
                        lineHeight = 18.sp,
                        modifier = Modifier.padding(16.dp),
                    )
                }
            }
        } else {
            groups.forEach { artistGroup ->
                val artistExpanded = artistGroup.artist in expandedArtists
                val artistIds = artistGroup.tracks.map { it.id }
                val artistAllSelected = artistIds.isNotEmpty() && artistIds.all { it in selectedIds }
                val singleAlbum = artistGroup.albums.singleOrNull()
                val artistSummary = if (singleAlbum != null) {
                    val albumPrefix = singleAlbum.album.takeIf {
                        !it.equals(artistGroup.artist, ignoreCase = true)
                    }
                    if (albumPrefix != null) {
                        "$albumPrefix · ${str.vaultTrackCount(artistGroup.tracks.size)}"
                    } else {
                        str.vaultTrackCount(artistGroup.tracks.size)
                    }
                } else {
                    str.vaultFolderSummary(artistGroup.albums.size, artistGroup.tracks.size)
                }
                item(key = "vault_artist_${artistGroup.artist}") {
                    VaultGroupHeaderRow(
                        label = artistGroup.artist,
                        summary = artistSummary,
                        expanded = artistExpanded,
                        checked = artistAllSelected,
                        enabled = !state.vaultBulkBusy,
                        indent = 0.dp,
                        primary = true,
                        tint = c.accent,
                        onToggleCheck = {
                            selectedIds = if (artistAllSelected) {
                                selectedIds - artistIds.toSet()
                            } else {
                                selectedIds + artistIds
                            }
                        },
                        onToggleExpand = {
                            expandedArtists = if (artistExpanded) {
                                expandedArtists - artistGroup.artist
                            } else {
                                expandedArtists + artistGroup.artist
                            }
                        },
                    )
                }
                if (artistExpanded) {
                    val showAlbumHeaders = artistGroup.albums.size > 1
                    artistGroup.albums.forEach { albumGroup ->
                        val albumKey = "${artistGroup.artist}\u0000${albumGroup.album}"
                        val albumExpanded = !showAlbumHeaders || albumKey in expandedAlbums
                        val albumIds = albumGroup.tracks.map { it.id }
                        val albumAllSelected = albumIds.isNotEmpty() && albumIds.all { it in selectedIds }
                        if (showAlbumHeaders) {
                            item(key = "vault_album_$albumKey") {
                                VaultGroupHeaderRow(
                                    label = albumGroup.album,
                                    summary = str.vaultTrackCount(albumGroup.tracks.size),
                                    expanded = albumExpanded,
                                    checked = albumAllSelected,
                                    enabled = !state.vaultBulkBusy,
                                    indent = 14.dp,
                                    primary = false,
                                    tint = c.vault,
                                    onToggleCheck = {
                                        selectedIds = if (albumAllSelected) {
                                            selectedIds - albumIds.toSet()
                                        } else {
                                            selectedIds + albumIds
                                        }
                                    },
                                    onToggleExpand = {
                                        expandedAlbums = if (albumExpanded) {
                                            expandedAlbums - albumKey
                                        } else {
                                            expandedAlbums + albumKey
                                        }
                                    },
                                )
                            }
                        }
                        if (albumExpanded) {
                            val trackIndent = if (showAlbumHeaders) 26.dp else 10.dp
                            items(albumGroup.tracks, key = { "vault_track_${it.id}" }) { track ->
                                val checked = track.id in selectedIds
                                VaultTrackManagerRow(
                                    track = track,
                                    checked = checked,
                                    str = str,
                                    indent = trackIndent,
                                    onToggle = {
                                        selectedIds = if (checked) selectedIds - track.id else selectedIds + track.id
                                    },
                                    onEdit = { editTrack = track },
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    if (showDeleteConfirm) {
        AlertDialog(
            onDismissRequest = { showDeleteConfirm = false },
            containerColor = c.surface,
            title = {
                Text(
                    text = str.vaultDeleteConfirmTitle,
                    color = c.ink,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 16.sp,
                )
            },
            text = {
                Text(
                    text = str.vaultDeleteConfirmBody(selectedTracks.size),
                    color = c.soft,
                    fontSize = 13.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        showDeleteConfirm = false
                        val target = selectedTracks
                        selectedIds = emptySet()
                        onDeleteVaultTracks(target)
                    },
                ) {
                    Text(str.vaultDeleteConfirmBtn, color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showDeleteConfirm = false }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }

    val pendingEdit = editTrack
    if (pendingEdit != null) {
        VaultMetadataEditDialog(
            track = pendingEdit,
            isEnglish = isEn,
            onDismiss = { editTrack = null },
            onSave = { title, artist, album, trackNo ->
                editTrack = null
                onEditVaultMetadata(pendingEdit, title, artist, album, trackNo)
            },
        )
    }
}

@Composable
private fun VaultSelectionBox(
    checked: Boolean,
    enabled: Boolean,
    tint: Color,
    onToggle: () -> Unit,
) {
    val c = BanksalTheme.colors
    Box(
        modifier = Modifier
            .size(34.dp)
            .clip(CircleShape)
            .clickable(enabled = enabled, onClick = onToggle),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .size(17.dp)
                .clip(RoundedCornerShape(5.dp))
                .background(if (checked) tint else Color.Transparent)
                .border(1.5.dp, if (checked) tint else c.soft, RoundedCornerShape(5.dp)),
            contentAlignment = Alignment.Center,
        ) {
            if (checked) {
                Icon(
                    imageVector = Icons.Rounded.Check,
                    contentDescription = null,
                    tint = c.onPrimary,
                    modifier = Modifier.size(12.dp),
                )
            }
        }
    }
}

@Composable
private fun VaultGroupHeaderRow(
    label: String,
    summary: String,
    expanded: Boolean,
    checked: Boolean,
    enabled: Boolean,
    indent: Dp,
    primary: Boolean,
    tint: Color,
    onToggleCheck: () -> Unit,
    onToggleExpand: () -> Unit,
) {
    val c = BanksalTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = indent)
            .clip(RoundedCornerShape(10.dp))
            .background(if (primary) c.base else Color.Transparent)
            .padding(horizontal = if (primary) 2.dp else 0.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        VaultSelectionBox(
            checked = checked,
            enabled = enabled,
            tint = tint,
            onToggle = onToggleCheck,
        )
        Row(
            modifier = Modifier
                .weight(1f)
                .clip(RoundedCornerShape(8.dp))
                .clickable(enabled = enabled, onClick = onToggleExpand),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Icon(
                imageVector = Icons.Rounded.ChevronRight,
                contentDescription = null,
                tint = tint,
                modifier = Modifier
                    .size(if (primary) 16.dp else 15.dp)
                    .rotate(if (expanded) 90f else 0f),
            )
            if (primary) {
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .padding(vertical = 2.dp),
                ) {
                    Text(
                        text = label,
                        color = c.ink,
                        fontSize = 13.sp,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = summary,
                        color = c.soft,
                        fontSize = 10.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            } else {
                Text(
                    text = label,
                    color = c.ink,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = summary,
                    color = c.soft,
                    fontSize = 10.sp,
                    maxLines = 1,
                )
            }
        }
    }
}

@Composable
private fun VaultTrackManagerRow(
    track: PlayerTrack,
    checked: Boolean,
    str: BanksalStrings,
    indent: Dp,
    onToggle: () -> Unit,
    onEdit: () -> Unit,
) {
    val c = BanksalTheme.colors
    val vis = visibilityShortLabel(track.visibility, str)
    val (badgeBg, badgeFg) = when (track.visibility) {
        "public_stream" -> c.accentSoft to c.accent
        "public_download" -> c.vaultSoft to c.vault
        else -> c.lowest to c.soft
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(start = indent)
            .clip(RoundedCornerShape(8.dp))
            .padding(horizontal = 2.dp, vertical = 1.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(2.dp),
    ) {
        VaultSelectionBox(
            checked = checked,
            enabled = true,
            tint = c.accent,
            onToggle = onToggle,
        )
        Column(
            modifier = Modifier
                .weight(1f)
                .clip(RoundedCornerShape(8.dp))
                .clickable(onClick = onToggle)
                .padding(vertical = 2.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                text = track.title,
                color = c.ink,
                fontSize = 12.5.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = "${track.artist.ifBlank { "—" }} · ${if (track.sizeBytes > 0L) formatBytes(track.sizeBytes) else track.shortSpec}",
                    color = c.soft,
                    fontSize = 10.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Box(
                    modifier = Modifier
                        .clip(RoundedCornerShape(5.dp))
                        .background(badgeBg)
                        .padding(horizontal = 5.dp, vertical = 1.dp),
                ) {
                    Text(
                        text = vis,
                        color = badgeFg,
                        fontSize = 9.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                    )
                }
            }
        }
        IconButton(onClick = onEdit, modifier = Modifier.size(30.dp)) {
            Icon(
                imageVector = Icons.Rounded.Edit,
                contentDescription = str.editMetadataBtn,
                tint = c.soft,
                modifier = Modifier.size(15.dp),
            )
        }
    }
}

@Composable
private fun ProfileMenuRow(
    icon: ImageVector,
    label: String,
    trailingValue: String = "",
    tint: Color? = null,
    showChevron: Boolean = true,
    onClick: () -> Unit,
) {
    val c = BanksalTheme.colors
    val iconAndTextColor = tint ?: c.ink
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 15.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint ?: c.soft,
            modifier = Modifier.size(21.dp),
        )
        Text(
            text = label,
            color = iconAndTextColor,
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.weight(1f),
        )
        if (trailingValue.isNotBlank()) {
            Text(
                text = trailingValue,
                color = c.placeholder,
                fontSize = 12.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (showChevron) {
            Icon(
                imageVector = Icons.Rounded.ChevronRight,
                contentDescription = null,
                tint = c.placeholder,
                modifier = Modifier.size(20.dp),
            )
        }
    }
}

@Composable
private fun StatKpiTile(
    label: String,
    value: String,
    sub: String,
    modifier: Modifier = Modifier,
    accent: Boolean = false,
    highlightVault: Boolean = false,
    compactValue: Boolean = false,
) {
    val c = BanksalTheme.colors
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(c.base)
            .border(1.dp, c.border, RoundedCornerShape(14.dp))
            .padding(12.dp),
        verticalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        Text(
            text = label,
            color = c.soft,
            fontSize = 10.5.sp,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
        )
        Text(
            text = value,
            color = when {
                highlightVault -> c.vault
                accent -> c.accent
                else -> c.ink
            },
            fontSize = if (compactValue) 14.sp else 20.sp,
            fontWeight = FontWeight.ExtraBold,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = sub,
            color = c.placeholder,
            fontSize = 10.5.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun VaultUploadProgressRow(
    task: VaultUploadTask,
    isEnglish: Boolean,
    onDismiss: () -> Unit,
    onRetry: () -> Unit = {},
) {
    val c = BanksalTheme.colors
    val frac = task.progressFraction
    val pct = frac?.let { (it * 100f).toInt().coerceIn(0, 100) }
    val statusText = when (task.stage) {
        UploadStage.QUEUED -> if (isEnglish) "Queued..." else "Menunggu antrean..."
        UploadStage.PREPARING -> if (isEnglish) "Reading file..." else "Menyiapkan berkas..."
        UploadStage.UPLOADING -> buildString {
            if (pct != null && task.totalBytes > 0L) {
                append("$pct% · ${formatBytesPrecise(task.uploadedBytes)} / ${formatBytesPrecise(task.totalBytes)}")
            } else {
                append(if (isEnglish) "Uploading..." else "Mengunggah...")
            }
            if (task.bytesPerSec > 1024L) {
                append(" · ${formatBytesPrecise(task.bytesPerSec)}/s")
            }
        }
        UploadStage.PROCESSING -> if (isEnglish) "Indexing lossless metadata..." else "Memproses & mengindeks di server..."
        UploadStage.DONE -> if (isEnglish) "Uploaded to Vault" else "Tersimpan di Vault"
        UploadStage.FAILED -> task.errorMessage ?: if (isEnglish) "Upload failed" else "Gagal mengunggah"
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(12.dp))
            .background(c.base)
            .border(
                width = 1.dp,
                color = when (task.stage) {
                    UploadStage.FAILED -> c.error.copy(alpha = 0.5f)
                    UploadStage.DONE -> c.vaultBorder
                    else -> c.border
                },
                shape = RoundedCornerShape(12.dp),
            )
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = task.filename,
                    color = c.ink,
                    fontSize = 12.5.sp,
                    fontWeight = FontWeight.Bold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = statusText,
                    color = when (task.stage) {
                        UploadStage.FAILED -> c.error
                        UploadStage.DONE -> c.vault
                        UploadStage.PROCESSING -> c.accent
                        else -> c.soft
                    },
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (task.stage == UploadStage.FAILED && task.localPath.isNotBlank()) {
                IconButton(onClick = onRetry, modifier = Modifier.size(28.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.Refresh,
                        contentDescription = if (isEnglish) "Retry upload" else "Ulangi unggah",
                        tint = c.accent,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
            if (task.stage == UploadStage.DONE || task.stage == UploadStage.FAILED) {
                IconButton(onClick = onDismiss, modifier = Modifier.size(28.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = if (isEnglish) "Dismiss" else "Tutup",
                        tint = c.soft,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
        }
        if (task.stage == UploadStage.UPLOADING || task.stage == UploadStage.PROCESSING || task.stage == UploadStage.PREPARING) {
            if (frac != null && task.stage == UploadStage.UPLOADING) {
                LinearProgressIndicator(
                    progress = { frac },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(4.dp)
                        .clip(RoundedCornerShape(999.dp)),
                    color = c.vault,
                    trackColor = c.lowest,
                    strokeCap = StrokeCap.Round,
                )
            } else {
                LinearProgressIndicator(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(4.dp)
                        .clip(RoundedCornerShape(999.dp)),
                    color = if (task.stage == UploadStage.PROCESSING) c.accent else c.vault,
                    trackColor = c.lowest,
                    strokeCap = StrokeCap.Round,
                )
            }
        }
    }
}
