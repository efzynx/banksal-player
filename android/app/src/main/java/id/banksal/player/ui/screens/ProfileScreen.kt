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
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.text.font.FontWeight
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
import id.banksal.player.ui.components.VaultMetadataEditDialog
import id.banksal.player.ui.theme.BanksalTheme

/**
 * Halaman Profil, Statistik Mendengar Nyata, Multi-Akun & Vault Manager Pro (Fase 6 & 12).
 */
@Composable
fun ProfileScreen(
    state: MainUiState,
    onClose: () -> Unit,
    onRefresh: () -> Unit,
    onPickVaultFiles: () -> Unit,
    onDismissUpload: (String) -> Unit,
    onRetryUpload: (String) -> Unit = {},
    onDeleteVaultTrack: (PlayerTrack) -> Unit = {},
    onEditVaultMetadata: (PlayerTrack, String, String, String, Int) -> Unit = { _, _, _, _, _ -> },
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
    var editVaultTarget by remember { mutableStateOf<PlayerTrack?>(null) }
    var deleteVaultTarget by remember { mutableStateOf<PlayerTrack?>(null) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .statusBarsPadding()
            .navigationBarsPadding(),
    ) {
        // ── Header ──────────────────────────────────────────────────────────
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            RoundIconButton(
                icon = Icons.AutoMirrored.Rounded.ArrowBack,
                contentDescription = if (isEn) "Back" else "Kembali",
                onClick = onClose,
                size = 38.dp,
            )
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = if (isEn) "Profile & Vault" else "Profil & Vault",
                    color = c.ink,
                    fontSize = 20.sp,
                    fontWeight = FontWeight.ExtraBold,
                    maxLines = 1,
                )
                Text(
                    text = acct?.let { "${it.username} · ${it.tier.uppercase()}" } ?: "—",
                    color = c.soft,
                    fontSize = 11.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            RoundIconButton(
                icon = Icons.Rounded.Refresh,
                contentDescription = if (isEn) "Refresh" else "Segarkan",
                onClick = onRefresh,
                size = 38.dp,
            )
        }

        LazyColumn(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 4.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            // ── Active Account + Personal Vault Upload Card ─────────────────
            item(key = "vault_card") {
                BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            val initials = (acct?.username ?: "BK").take(2).uppercase()
                            Box(
                                modifier = Modifier
                                    .size(48.dp)
                                    .clip(CircleShape)
                                    .background(c.accentSoft)
                                    .border(1.2.dp, c.accentBorder, CircleShape),
                                contentAlignment = Alignment.Center,
                            ) {
                                Text(
                                    text = initials,
                                    color = c.accent,
                                    fontSize = 17.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                )
                            }
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = acct?.username ?: "—",
                                    color = c.ink,
                                    fontSize = 16.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = acct?.serverUrl ?: "—",
                                    color = c.soft,
                                    fontSize = 11.5.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Box(
                                modifier = Modifier
                                    .clip(RoundedCornerShape(8.dp))
                                    .background(c.vaultSoft)
                                    .border(1.dp, c.vaultBorder, RoundedCornerShape(8.dp))
                                    .padding(horizontal = 8.dp, vertical = 4.dp),
                            ) {
                                Text(
                                    text = (acct?.tier ?: "free").uppercase(),
                                    color = c.vault,
                                    fontSize = 10.5.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                )
                            }
                        }

                        HorizontalDivider(color = c.border)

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
                                text = if (isEn) "Upload Audio to Vault (.flac / .m4a)" else "Unggah Audio ke Vault (.flac / .m4a)",
                                fontSize = 12.5.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }

                        if (state.vaultUploads.isNotEmpty()) {
                            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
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

            // ── Vault Manager Pro (Kelola File Personal Vault) ──────────────
            if (state.vaultTracks.isNotEmpty() || state.vaultTracksLoading) {
                item(key = "vault_manager") {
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
                                    text = if (isEn) "Personal Vault Files (${state.vaultTracks.size})" else "Kelola Lagu Vault (${state.vaultTracks.size})",
                                    color = c.ink,
                                    fontSize = 15.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                )
                                if (state.vaultTracksLoading) {
                                    CircularProgressIndicator(
                                        color = c.vault,
                                        strokeWidth = 2.dp,
                                        modifier = Modifier.size(16.dp),
                                    )
                                } else if (state.vaultTracks.isNotEmpty()) {
                                    RoundIconButton(
                                        icon = Icons.Rounded.PlayArrow,
                                        contentDescription = if (isEn) "Play all vault" else "Putar semua vault",
                                        onClick = { onPlayTracks(state.vaultTracks, 0) },
                                        size = 32.dp,
                                        primary = true,
                                    )
                                }
                            }

                            state.vaultTracks.forEachIndexed { idx, vTrack ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(12.dp))
                                        .background(c.base)
                                        .clickable { onPlayTracks(state.vaultTracks, idx) }
                                        .padding(horizontal = 10.dp, vertical = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    CoverThumb(
                                        coverPath = state.coverPaths[vTrack.coverHash],
                                        size = 38.dp,
                                        cornerRadius = 9.dp,
                                    )
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = vTrack.title,
                                            color = c.ink,
                                            fontSize = 12.5.sp,
                                            fontWeight = FontWeight.Bold,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                        Text(
                                            text = "${vTrack.artist.ifBlank { "—" }} · ${vTrack.shortSpec}",
                                            color = c.soft,
                                            fontSize = 11.sp,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                    IconButton(
                                        onClick = { editVaultTarget = vTrack },
                                        modifier = Modifier.size(30.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.Edit,
                                            contentDescription = if (isEn) "Edit metadata" else "Edit metadata",
                                            tint = c.accent,
                                            modifier = Modifier.size(16.dp),
                                        )
                                    }
                                    IconButton(
                                        onClick = { deleteVaultTarget = vTrack },
                                        modifier = Modifier.size(30.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.DeleteOutline,
                                            contentDescription = if (isEn) "Delete from vault" else "Hapus dari vault",
                                            tint = c.error,
                                            modifier = Modifier.size(17.dp),
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // ── Real Listening Statistics KPI Grid ──────────────────────────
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
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            Text(
                                text = if (isEn) "Listening Statistics" else "Statistik Mendengar",
                                color = c.ink,
                                fontSize = 15.5.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                            if (state.profileStatsLoading) {
                                CircularProgressIndicator(
                                    color = c.accent,
                                    strokeWidth = 2.dp,
                                    modifier = Modifier.size(16.dp),
                                )
                            }
                        }

                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            StatKpiTile(
                                label = if (isEn) "Total Plays" else "Total Putar",
                                value = "${stats.totalPlays}x",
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
                                sub = if (isEn) "24-bit / >48 kHz" else "Rasio Hi-Res",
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

            // ── Top Artists ─────────────────────────────────────────────────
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

            // ── Top Songs ───────────────────────────────────────────────────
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
                                    contentDescription = if (isEn) "Play all top songs" else "Putar semua lagu teratas",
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
                                        text = "${idx + 1}.",
                                        color = if (idx == 0) c.accent else c.soft,
                                        fontSize = 12.sp,
                                        fontWeight = FontWeight.ExtraBold,
                                        modifier = Modifier.width(22.dp),
                                    )
                                    CoverThumb(
                                        coverPath = state.coverPaths[item.track.coverHash],
                                        size = 38.dp,
                                        cornerRadius = 8.dp,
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

            // ── Multi-Account Switcher Card ─────────────────────────────────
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
                                text = if (isEn) "Saved Accounts" else "Multi-Akun Tersimpan",
                                color = c.ink,
                                fontSize = 15.sp,
                                fontWeight = FontWeight.ExtraBold,
                            )
                            OutlinedButton(
                                onClick = onAddAccount,
                                shape = RoundedCornerShape(10.dp),
                                border = BorderStroke(1.dp, c.accentBorder),
                                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                                modifier = Modifier.height(32.dp),
                            ) {
                                Icon(Icons.Rounded.Add, contentDescription = null, tint = c.accent, modifier = Modifier.size(15.dp))
                                Spacer(Modifier.width(4.dp))
                                Text(
                                    text = if (isEn) "Add" else "Tambah",
                                    color = c.accent,
                                    fontSize = 11.5.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                        }

                        state.savedAccounts.forEach { saved ->
                            val isCurrent = saved.id == acct?.id || saved.active
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(13.dp))
                                    .background(if (isCurrent) c.accentSoft else c.base)
                                    .border(
                                        width = 1.dp,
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
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${saved.serverUrl} · ${saved.tokenHint}",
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
                                        modifier = Modifier.size(19.dp),
                                    )
                                } else {
                                    IconButton(
                                        onClick = { onRemoveAccount(saved.id) },
                                        modifier = Modifier.size(30.dp),
                                    ) {
                                        Icon(
                                            imageVector = Icons.Rounded.DeleteOutline,
                                            contentDescription = if (isEn) "Remove account" else "Hapus akun",
                                            tint = c.soft,
                                            modifier = Modifier.size(17.dp),
                                        )
                                    }
                                }
                            }
                        }

                        HorizontalDivider(color = c.border)

                        OutlinedButton(
                            onClick = onLogout,
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(42.dp),
                            shape = RoundedCornerShape(12.dp),
                            border = BorderStroke(1.dp, c.error.copy(alpha = 0.5f)),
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

    val editTarget = editVaultTarget
    if (editTarget != null) {
        VaultMetadataEditDialog(
            track = editTarget,
            isEnglish = isEn,
            onDismiss = { editVaultTarget = null },
            onSave = { ti, ar, al, no ->
                editVaultTarget = null
                onEditVaultMetadata(editTarget, ti, ar, al, no)
            },
        )
    }

    val delTarget = deleteVaultTarget
    if (delTarget != null) {
        AlertDialog(
            onDismissRequest = { deleteVaultTarget = null },
            containerColor = c.surface,
            title = {
                Text(
                    text = if (isEn) "Delete from Personal Vault?" else "Hapus dari Vault Pribadi?",
                    color = c.ink,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 16.sp,
                )
            },
            text = {
                Text(
                    text = if (isEn) "\"${delTarget.title}\" will be removed from your Personal Vault and your quota will update automatically."
                    else "\"${delTarget.title}\" akan dihapus dari Personal Vault dan kuota Anda akan diperbarui otomatis.",
                    color = c.soft,
                    fontSize = 13.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        deleteVaultTarget = null
                        onDeleteVaultTrack(delTarget)
                    },
                ) {
                    Text(if (isEn) "Delete" else "Hapus", color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { deleteVaultTarget = null }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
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
