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
import androidx.compose.material3.ExperimentalMaterial3Api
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
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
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

private enum class ProfileSubpage { ROOT, EDIT, STATS, ACCOUNTS }


/**
 * Halaman Profil mengikuti layout hero terpusat + daftar menu berkelompok:
 * - Kartu Hero Profil terpusat (avatar/initials, username, server, tier, tombol pill utama).
 * - Sub-halaman Edit Profil (avatar, nama tampilan, bio, email, ganti kata sandi).
 * - Sub-halaman Statistik Mendengar, Manajer Vault Pribadi, dan Kelola Akun.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ProfileScreen(
    state: MainUiState,
    onClose: () -> Unit,
    onRefresh: () -> Unit,
    onOpenVault: () -> Unit = {},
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
    onPlayTracks: (List<PlayerTrack>, Int) -> Unit,
    onAddAccount: () -> Unit,
    onSwitchAccount: (String) -> Unit,
    onRemoveAccount: (String) -> Unit,
    onLogout: () -> Unit,
    onSelectStatsPeriod: (String) -> Unit = {},
    onSelectStatsMetric: (String) -> Unit = {},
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
    var isPullRefreshing by remember { mutableStateOf(false) }
    val refreshScope = rememberCoroutineScope()
    val headerTitle = when (subpage) {
        ProfileSubpage.ROOT -> str.profileTitle
        ProfileSubpage.EDIT -> str.editProfileTitle
        ProfileSubpage.STATS -> str.listeningStatsTitle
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
                }
                Text(
                    text = headerTitle,
                    color = c.ink,
                    fontSize = 26.sp,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 1,
                )
            }

            PullToRefreshBox(
                isRefreshing = isPullRefreshing,
                onRefresh = {
                    isPullRefreshing = true
                    onRefresh()
                    refreshScope.launch {
                        delay(750)
                        isPullRefreshing = false
                    }
                },
                modifier = Modifier.weight(1f),
            ) {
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
                                        onClick = onOpenVault,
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
                                            text = if (isEn) "Open Vault" else "Buka Vault",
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
                    val periodStats = state.statsPeriodPayload?.takeIf { it.period == state.statsPeriod }
                    val activeStats = periodStats ?: if (!state.statsChartLoading && state.statsChartError == null) {
                        stats
                    } else {
                        id.banksal.player.core.ProfileStatsPayload()
                    }
                    val periodLabel = if (periodStats != null || state.statsChartLoading || state.statsChartError != null) {
                        when (state.statsPeriod) {
                            "day" -> if (isEn) "Today" else "Hari ini"
                            "week" -> if (isEn) "Last 7 days" else "7 hari terakhir"
                            "month" -> if (isEn) "Last 30 days" else "30 hari terakhir"
                            "year" -> if (isEn) "Last 12 months" else "12 bulan terakhir"
                            else -> if (isEn) "Selected period" else "Periode dipilih"
                        }
                    } else {
                        if (isEn) "All time" else "Sepanjang waktu"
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
                                series = periodStats?.series.orEmpty(),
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
                                    if (!timeSplitSupported) 0f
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
                    if (timeSplitSupported) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            Box(Modifier.size(8.dp).clip(CircleShape).background(c.accent))
                            Text("Hi-Res", color = c.soft, fontSize = 10.5.sp)
                        }
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            Box(Modifier.size(8.dp).clip(CircleShape).background(c.vault))
                            Text(if (isEn) "Standard" else "Standar", color = c.soft, fontSize = 10.5.sp)
                        }
                    } else {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                            Box(Modifier.size(8.dp).clip(CircleShape).background(c.vault))
                            Text(if (isEn) "Total listening time" else "Total durasi dengar", color = c.soft, fontSize = 10.5.sp)
                        }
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

