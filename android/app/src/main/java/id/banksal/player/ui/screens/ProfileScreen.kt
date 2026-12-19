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
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Logout
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.BarChart
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Group
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Storage
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.PlayerTrack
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
import id.banksal.player.ui.theme.BanksalTheme

private enum class ProfileSubpage { ROOT, STATS, VAULT, ACCOUNTS }

/**
 * Halaman Profil yang dirancang ulang mengikuti layout hero terpusat + daftar menu berkelompok:
 * - Kartu Hero Profil terpusat (avatar inisial, username, server, tier, tombol pill utama).
 * - Grup menu ringkas menuju sub-halaman Statistik Mendengar, Kuota & Upload Vault, dan Kelola Akun.
 * - Daftar 18+ lagu Vault tidak lagi diduplikasi di sini (sudah tersedia rapi di tab Browse -> Vault).
 */
@Composable
fun ProfileScreen(
    state: MainUiState,
    onClose: () -> Unit,
    onRefresh: () -> Unit,
    onPickVaultFiles: () -> Unit,
    onDismissUpload: (String) -> Unit,
    onRetryUpload: (String) -> Unit = {},
    @Suppress("UNUSED_PARAMETER") onDeleteVaultTrack: (PlayerTrack) -> Unit = {},
    @Suppress("UNUSED_PARAMETER") onEditVaultMetadata: (PlayerTrack, String, String, String, Int) -> Unit = { _, _, _, _, _ -> },
    onPlayTracks: (List<PlayerTrack>, Int) -> Unit,
    onAddAccount: () -> Unit,
    onSwitchAccount: (String) -> Unit,
    onRemoveAccount: (String) -> Unit,
    onLogout: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = str.cancelBtn == "Cancel"
    val acct = state.account
    val stats = state.profileStats
    val quota = state.vaultQuota
    val quotaRatio = if (quota.quotaBytes > 0L) {
        (quota.usedBytes.toFloat() / quota.quotaBytes.toFloat()).coerceIn(0f, 1f)
    } else 0f

    var subpage by remember { mutableStateOf(ProfileSubpage.ROOT) }
    val headerTitle = when (subpage) {
        ProfileSubpage.ROOT -> if (isEn) "Profile" else "Profil"
        ProfileSubpage.STATS -> if (isEn) "Listening Statistics" else "Statistik Mendengar"
        ProfileSubpage.VAULT -> if (isEn) "Vault Storage" else "Penyimpanan Vault"
        ProfileSubpage.ACCOUNTS -> if (isEn) "Saved Accounts" else "Kelola Akun"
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
                        contentDescription = if (isEn) "Back" else "Kembali",
                        onClick = {
                            if (subpage != ProfileSubpage.ROOT) subpage = ProfileSubpage.ROOT
                            else onClose()
                        },
                        size = 38.dp,
                    )
                    RoundIconButton(
                        icon = Icons.Rounded.Refresh,
                        contentDescription = if (isEn) "Refresh" else "Muat ulang",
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
                                    val initials = (acct?.username?.take(2) ?: "BK").uppercase()
                                    Box(
                                        modifier = Modifier
                                            .size(80.dp)
                                            .clip(CircleShape)
                                            .background(c.accentSoft)
                                            .border(2.dp, c.accentBorder, CircleShape),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Text(
                                            text = initials,
                                            color = c.accent,
                                            fontSize = 28.sp,
                                            fontWeight = FontWeight.ExtraBold,
                                        )
                                    }
                                    Spacer(Modifier.height(2.dp))
                                    Text(
                                        text = acct?.username ?: "—",
                                        color = c.ink,
                                        fontSize = 20.sp,
                                        fontWeight = FontWeight.ExtraBold,
                                        textAlign = TextAlign.Center,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = acct?.serverUrl ?: "—",
                                        color = c.soft,
                                        fontSize = 12.5.sp,
                                        textAlign = TextAlign.Center,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${(acct?.tier ?: "free").uppercase()} · ${if (stats.historyCapped) "${stats.totalPlays}+" else "${stats.totalPlays}"} ${if (isEn) "plays" else "putar"}",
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

                        // ── Grup 1: Statistik & Penyimpanan Vault ───────────
                        item(key = "profile_group_1") {
                            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 18.dp) {
                                Column(modifier = Modifier.fillMaxWidth()) {
                                    val playValue = if (stats.historyCapped) "${stats.totalPlays}+" else "${stats.totalPlays}x"
                                    ProfileMenuRow(
                                        icon = Icons.Rounded.BarChart,
                                        label = if (isEn) "Listening Statistics" else "Statistik Mendengar",
                                        trailingValue = playValue,
                                        onClick = { subpage = ProfileSubpage.STATS },
                                    )
                                    HorizontalDivider(color = c.border, modifier = Modifier.padding(horizontal = 16.dp))
                                    val quotaSummary = if (quota.quotaBytes > 0L) {
                                        "${formatBytesPrecise(quota.usedBytes)} / ${formatBytes(quota.quotaBytes)}"
                                    } else {
                                        formatBytesPrecise(quota.usedBytes)
                                    }
                                    ProfileMenuRow(
                                        icon = Icons.Rounded.Storage,
                                        label = if (isEn) "Vault Storage" else "Penyimpanan Vault",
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
                                        label = if (isEn) "Saved Accounts" else "Kelola Akun",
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
                                            text = if (isEn) "Active Uploads" else "Antrean Unggah",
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

                ProfileSubpage.STATS -> {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 4.dp, bottom = 32.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        if (stats.historyCapped) {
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
                                    if (state.profileStatsLoading) {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                                        ) {
                                            CircularProgressIndicator(color = c.accent, strokeWidth = 2.dp, modifier = Modifier.size(16.dp))
                                            Text(
                                                text = if (isEn) "Refreshing real stats..." else "Memperbarui statistik nyata...",
                                                color = c.soft,
                                                fontSize = 12.sp,
                                            )
                                        }
                                    }
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        StatKpiTile(
                                            label = if (isEn) "Total Plays" else "Total Putar",
                                            value = if (stats.historyCapped) "${stats.totalPlays}+" else "${stats.totalPlays}x",
                                            sub = if (isEn) "${stats.uniqueTracks} unique songs" else "${stats.uniqueTracks} lagu unik",
                                            accent = true,
                                            modifier = Modifier.weight(1f),
                                        )
                                        StatKpiTile(
                                            label = if (isEn) "Listen Time" else "Waktu Dengar",
                                            value = formatListenDuration(stats.totalListenMs, isEn),
                                            sub = if (isEn) "${stats.uniqueArtists} artists" else "${stats.uniqueArtists} artis unik",
                                            modifier = Modifier.weight(1f),
                                        )
                                    }
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        StatKpiTile(
                                            label = "Hi-Res Lossless",
                                            value = "${stats.hiresPct}%",
                                            sub = if (isEn) "True >16-bit / >48 kHz" else "Asli >16-bit / >48 kHz",
                                            highlightVault = true,
                                            modifier = Modifier.weight(1f),
                                        )
                                        StatKpiTile(
                                            label = if (isEn) "Top Album" else "Album Terfavorit",
                                            value = stats.topAlbum.ifBlank { "—" },
                                            sub = if (stats.topAlbumPlays > 0L) "${stats.topAlbumPlays}x · ${stats.topAlbumArtist}" else "—",
                                            compactValue = true,
                                            modifier = Modifier.weight(1f),
                                        )
                                    }
                                }
                            }
                        }

                        if (stats.topArtists.isNotEmpty()) {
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
                                        stats.topArtists.forEachIndexed { idx, art ->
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

                        if (stats.topSongs.isNotEmpty()) {
                            item(key = "top_songs") {
                                val topTrackList = stats.topSongs.map { it.track }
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
                                        stats.topSongs.forEachIndexed { idx, item ->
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
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = 18.dp, end = 18.dp, top = 4.dp, bottom = 32.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp),
                    ) {
                        item(key = "vault_quota_card") {
                            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                                Column(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(16.dp),
                                    verticalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    BanksalMeterBar(
                                        label = if (isEn) "Personal Vault Storage" else "Penyimpanan Vault Pribadi",
                                        valueText = if (quota.quotaBytes > 0L) {
                                            "${formatBytesPrecise(quota.usedBytes)} / ${formatBytes(quota.quotaBytes)}"
                                        } else {
                                            formatBytesPrecise(quota.usedBytes)
                                        },
                                        ratio = quotaRatio,
                                        fillColor = c.vault,
                                    )
                                    Text(
                                        text = if (isEn) {
                                            "Browse, play, edit metadata, or delete Vault tracks from Browse → Filter → Vault."
                                        } else {
                                            "Putar, edit metadata, atau hapus lagu Vault langsung dari Jelajah → Filter → Vault."
                                        },
                                        color = c.soft,
                                        fontSize = 11.5.sp,
                                        lineHeight = 16.sp,
                                    )
                                    Button(
                                        onClick = onPickVaultFiles,
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .height(44.dp),
                                        shape = RoundedCornerShape(13.dp),
                                        colors = ButtonDefaults.buttonColors(
                                            containerColor = c.primary,
                                            contentColor = c.onPrimary,
                                        ),
                                    ) {
                                        Icon(Icons.Rounded.CloudUpload, contentDescription = null, modifier = Modifier.size(18.dp))
                                        Spacer(Modifier.width(8.dp))
                                        Text(
                                            text = if (isEn) "Upload Audio (.flac / .m4a)" else "Unggah Audio (.flac / .m4a)",
                                            fontSize = 12.5.sp,
                                            fontWeight = FontWeight.Bold,
                                        )
                                    }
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
                                            text = if (isEn) "Upload Queue" else "Antrean Unggah",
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
                                                    text = "${saved.tier.uppercase()} · ${saved.serverUrl}",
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
