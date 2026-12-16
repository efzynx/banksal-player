package id.banksal.player.ui.screens

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.OfflinePin
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.formatBytes
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.components.AnimatedEqualizerBars
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.BanksalMeterBar
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.components.SwipeableTrackContainer
import id.banksal.player.ui.theme.BanksalTheme

@Composable
fun OfflineScreen(
    state: MainUiState,
    onPlayOfflineList: (List<PlayerTrack>, Int) -> Unit,
    onToggleCacheCurrent: (PlayerTrack) -> Unit,
    onRemoveOffline: (String) -> Unit,
    onClearCache: () -> Unit,
    onInspectTrack: (PlayerTrack) -> Unit = {},
    onEnqueueNext: (PlayerTrack) -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    var confirmClear by remember { mutableStateOf(false) }

    val curTrack = state.player.currentTrack
    val canCacheCurrent = curTrack != null && !curTrack.id.startsWith("local::")
    val softCapBytes = 2L * 1024L * 1024L * 1024L
    val ratio = (state.offlineTotalBytes.toFloat() / softCapBytes.toFloat()).coerceIn(0f, 1f)
    val offlineTracks = remember(state.offlineEntries) { state.offlineEntries.map { it.track } }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // Cache Summary Card
        BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 20.dp) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                BanksalMeterBar(
                    label = str.offlineCacheLabel(state.offlineEntries.size),
                    valueText = formatBytes(state.offlineTotalBytes),
                    ratio = ratio,
                    fillColor = c.vault,
                )
                if (state.cacheDir.isNotBlank()) {
                    Text(
                        text = state.cacheDir,
                        color = c.placeholder,
                        fontSize = 10.5.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (canCacheCurrent) {
                        Button(
                            onClick = { curTrack?.let(onToggleCacheCurrent) },
                            modifier = Modifier
                                .weight(1f)
                                .height(40.dp),
                            shape = RoundedCornerShape(12.dp),
                            colors = ButtonDefaults.buttonColors(
                                containerColor = if (state.player.currentCached) c.base else c.primary,
                                contentColor = if (state.player.currentCached) c.ink else c.onPrimary,
                            ),
                        ) {
                            Text(
                                text = if (state.player.currentCached) str.removeThisTrack else str.saveThisTrack,
                                fontSize = 12.sp,
                                fontWeight = FontWeight.Bold,
                                maxLines = 1,
                            )
                        }
                    }
                    OutlinedButton(
                        onClick = { if (state.offlineEntries.isNotEmpty()) confirmClear = true },
                        enabled = state.offlineEntries.isNotEmpty(),
                        modifier = Modifier
                            .weight(if (canCacheCurrent) 0.8f else 1f)
                            .height(40.dp),
                        shape = RoundedCornerShape(12.dp),
                        border = BorderStroke(1.dp, c.borderSolid),
                        colors = ButtonDefaults.outlinedButtonColors(contentColor = c.error),
                    ) {
                        Text(str.clearAllBtn, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    }
                }
            }
        }

        if (state.offlineEntries.isEmpty()) {
            Box(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth(),
                contentAlignment = Alignment.Center,
            ) {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.OfflinePin,
                        contentDescription = null,
                        tint = c.placeholder,
                        modifier = Modifier.size(38.dp),
                    )
                    Text(
                        text = str.offlineEmptyTitle,
                        color = c.soft,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Text(
                        text = str.offlineEmptySubtitle,
                        color = c.placeholder,
                        fontSize = 11.5.sp,
                    )
                }
            }
        } else {
            LazyColumn(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(8.dp),
                contentPadding = PaddingValues(bottom = 168.dp),
            ) {
                itemsIndexed(state.offlineEntries, key = { _, e -> e.track.id }) { idx, entry ->
                    val track = entry.track
                    val isPlaying = curTrack?.id == track.id
                    val isAnimating = isPlaying && state.player.snapshot.isPlaying && !state.settings.reduceMotion
                    SwipeableTrackContainer(
                        isLocal = false,
                        isFavorite = track.favorite,
                        isCached = true,
                        onInspect = { onInspectTrack(track) },
                        onEnqueueNext = { onEnqueueNext(track) },
                        onToggleOffline = { onRemoveOffline(track.id) },
                        isOfflineRemoveOnly = true,
                    ) {
                        BanksalCard(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onPlayOfflineList(offlineTracks, idx) },
                            radius = 15.dp,
                            borderColor = if (isPlaying) c.accent else c.border,
                            borderWidth = if (isPlaying) 1.6.dp else 1.dp,
                            backgroundColor = c.surface,
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 10.dp, vertical = 9.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                CoverThumb(
                                    coverPath = state.coverPaths[track.coverHash],
                                    size = 46.dp,
                                    cornerRadius = 11.dp,
                                    isPlayingOverlay = isPlaying,
                                    isAnimating = isAnimating,
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = track.title,
                                        color = if (isPlaying) c.accent else c.ink,
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.Bold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${track.artist} · ${formatBytes(entry.sizeBytes)} · ${track.shortSpec}",
                                        color = c.soft,
                                        fontSize = 11.5.sp,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                }
                                if (isPlaying) {
                                    AnimatedEqualizerBars(
                                        isPlaying = isAnimating,
                                        color = c.accent,
                                        barWidth = 2.6.dp,
                                        maxHeight = 14.dp,
                                    )
                                }
                                Icon(
                                    imageVector = Icons.Rounded.DeleteOutline,
                                    contentDescription = "Hapus cache",
                                    tint = c.soft,
                                    modifier = Modifier
                                        .size(22.dp)
                                        .clickable { onRemoveOffline(track.id) },
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    if (confirmClear) {
        AlertDialog(
            onDismissRequest = { confirmClear = false },
            containerColor = c.surface,
            title = { Text(str.clearCacheDialogTitle, color = c.ink, fontWeight = FontWeight.Bold) },
            text = {
                Text(
                    str.clearCacheDialogBody(state.offlineEntries.size, formatBytes(state.offlineTotalBytes)),
                    color = c.soft,
                    fontSize = 13.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        confirmClear = false
                        onClearCache()
                    }
                ) {
                    Text(str.deleteAllConfirm, color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmClear = false }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }
}
