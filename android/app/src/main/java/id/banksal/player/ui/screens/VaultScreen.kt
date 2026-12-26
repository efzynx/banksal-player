package id.banksal.player.ui.screens

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.ChevronRight
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.DeleteSweep
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Public
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.SelectAll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.PlayerTrack
import id.banksal.player.core.formatBytes
import id.banksal.player.core.formatBytesPrecise
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.UploadStage
import id.banksal.player.ui.VaultUploadTask
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.BanksalMeterBar
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.components.VaultMetadataEditDialog
import id.banksal.player.ui.components.tierDisplayLabel
import id.banksal.player.ui.theme.BanksalStrings
import id.banksal.player.ui.theme.BanksalTheme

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

private fun visibilityShortLabel(visibility: String, str: BanksalStrings): String = when (visibility) {
    "public_stream" -> str.vaultVisibilityPublicStreamShort
    "public_download" -> str.vaultVisibilityPublicDownloadShort
    else -> str.vaultVisibilityPrivateShort
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
fun VaultScreen(
    state: MainUiState,
    onClose: () -> Unit,
    onRefresh: () -> Unit,
    onPickVaultFiles: () -> Unit,
    onSelectUploadTarget: (String) -> Unit = {},
    onSaveByoStorage: (String, String, String, String, String, String) -> Unit = { _, _, _, _, _, _ -> },
    onTestByoStorage: (String) -> Unit = {},
    onSyncByoStorage: (String) -> Unit = {},
    onDeleteByoStorage: (String) -> Unit = {},
    onDismissUpload: (String) -> Unit,
    onRetryUpload: (String) -> Unit,
    onPauseUpload: (String) -> Unit = {},
    onResumeUpload: (String) -> Unit = {},
    onCancelUpload: (String) -> Unit = {},
    onPauseAllUploads: () -> Unit = {},
    onResumeAllUploads: () -> Unit = {},
    onCancelAllUploads: () -> Unit = {},
    onClearCompletedUploads: () -> Unit = {},
    onDeleteVaultTracks: (List<PlayerTrack>) -> Unit,
    onUpdateVaultVisibility: (List<PlayerTrack>, String) -> Unit,
    onEditVaultMetadata: (PlayerTrack, String, String, String, Int) -> Unit,
    onPlayTracks: (List<PlayerTrack>, Int) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    val uriHandler = LocalUriHandler.current
    val quota = state.vaultQuota
    val tracks = state.vaultTracks
    val isOwner = state.profileUser?.role.equals("owner", ignoreCase = true)
    val isQuotaUnlimited = quota.quotaUnlimited || isOwner
    val serverQuotaEmpty = !isQuotaUnlimited && quota.quotaBytes <= 0L
    val quotaRatio = if (!isQuotaUnlimited && quota.quotaBytes > 0L) {
        (quota.usedBytes.toFloat() / quota.quotaBytes.toFloat()).coerceIn(0f, 1f)
    } else 0f

    var section by remember { mutableStateOf("vault") } // "vault" | "byo"
    var sourceFilter by remember { mutableStateOf("all") } // "all" | "server" | "byo"
    var showByoGuide by remember { mutableStateOf(false) }
    var byoLabel by remember { mutableStateOf("") }
    var byoEndpoint by remember { mutableStateOf("") }
    var byoBucket by remember { mutableStateOf("") }
    var byoPrefix by remember { mutableStateOf("") }
    var byoAccessKey by remember { mutableStateOf("") }
    var byoSecretKey by remember { mutableStateOf("") }

    val serverCount = remember(tracks) { tracks.count { it.storageId.isNullOrBlank() } }
    val byoTrackCount = tracks.size - serverCount
    val visibleTracks = remember(tracks, sourceFilter) {
        when (sourceFilter) {
            "server" -> tracks.filter { it.storageId.isNullOrBlank() }
            "byo" -> tracks.filter { !it.storageId.isNullOrBlank() }
            else -> tracks
        }
    }

    val unknownArtist = if (isEn) "Unknown Artist" else "Artis Tidak Dikenal"
    val groups = remember(visibleTracks, isEn) {
        groupVaultTracks(visibleTracks, unknownArtist, str.singleNoAlbumLabel)
    }

    var selectedIds by remember { mutableStateOf(setOf<String>()) }
    var expandedArtists by remember { mutableStateOf(setOf<String>()) }
    var expandedAlbums by remember { mutableStateOf(setOf<String>()) }
    var showVisibilityDialog by remember { mutableStateOf(false) }
    var pendingPublicDownloadTracks by remember { mutableStateOf<List<PlayerTrack>?>(null) }
    var showDeleteConfirm by remember { mutableStateOf(false) }
    var editTrack by remember { mutableStateOf<PlayerTrack?>(null) }

    LaunchedEffect(tracks) {
        val validIds = tracks.mapTo(HashSet()) { it.id }
        selectedIds = selectedIds.intersect(validIds)
    }

    val selectedTracks = remember(tracks, selectedIds) { tracks.filter { it.id in selectedIds } }
    val allSelected = tracks.isNotEmpty() && selectedIds.size == tracks.size
    val selectionMode = selectedIds.isNotEmpty()

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding(),
        ) {
            // Compact Top Header
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                RoundIconButton(
                    icon = Icons.AutoMirrored.Rounded.ArrowBack,
                    contentDescription = str.backDesc,
                    onClick = {
                        if (selectionMode) selectedIds = emptySet() else onClose()
                    },
                    size = 38.dp,
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = str.vaultStorageTitle,
                        color = c.ink,
                        fontSize = 19.sp,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = "${tierDisplayLabel(state.userTier, str, quota.tierName)} · ${str.vaultTrackCount(tracks.size)}",
                        color = c.soft,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                    )
                }
                RoundIconButton(
                    icon = Icons.Rounded.Refresh,
                    contentDescription = str.refreshDesc,
                    onClick = onRefresh,
                    size = 36.dp,
                )
                Button(
                    onClick = onPickVaultFiles,
                    enabled = !state.vaultBulkBusy,
                    shape = RoundedCornerShape(999.dp),
                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp),
                    modifier = Modifier.height(36.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = c.primary,
                        contentColor = c.onPrimary,
                    ),
                ) {
                    Icon(Icons.Rounded.CloudUpload, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(Modifier.width(5.dp))
                    Text(
                        text = if (isEn) "Upload" else "Unggah",
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Bold,
                    )
                }
            }

            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(
                    start = 16.dp,
                    end = 16.dp,
                    top = 4.dp,
                    bottom = if (selectionMode && section == "vault") 96.dp else 28.dp,
                ),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                item(key = "vault_section_tabs") {
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            listOf(
                                "vault" to (if (isEn) "Vault & Files" else "Vault & File"),
                                "byo" to "BYO R2 (${state.byoStorages.size})",
                            ).forEach { (id, label) ->
                                val active = section == id
                                Surface(
                                    onClick = { section = id },
                                    shape = RoundedCornerShape(999.dp),
                                    color = if (active) c.primary else c.base,
                                    border = BorderStroke(1.dp, if (active) c.primary else c.borderSolid),
                                ) {
                                    Text(
                                        text = label,
                                        color = if (active) c.onPrimary else c.ink,
                                        fontSize = 11.5.sp,
                                        fontWeight = FontWeight.Bold,
                                        modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp),
                                    )
                                }
                            }
                        }
                        Text(
                            text = if (isEn) {
                                "Server Vault uses tier quota · BYO R2 uses your own bucket (no quota, Private or Public download)."
                            } else {
                                "Vault Server memakai kuota tier · BYO R2 memakai bucket sendiri (tanpa kuota, Privat atau Publik unduh)."
                            },
                            color = c.soft,
                            fontSize = 11.sp,
                            lineHeight = 15.sp,
                        )
                    }
                }

                if (section == "byo") {
                    if (!state.byoActive) {
                        item(key = "byo_inactive_notice") {
                            BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 16.dp) {
                                Text(
                                    text = if (isEn) {
                                        "BYO R2 is not enabled on this account yet. Ask an admin or upgrade to a BYO plan."
                                    } else {
                                        "Fitur BYO R2 belum aktif pada akun ini. Hubungi admin atau pilih paket BYO."
                                    },
                                    color = c.accent,
                                    fontSize = 12.sp,
                                    lineHeight = 17.sp,
                                    modifier = Modifier.padding(14.dp),
                                )
                            }
                        }
                    }

                    item(key = "byo_connected_list") {
                        BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 16.dp) {
                            Column(
                                modifier = Modifier.fillMaxWidth().padding(14.dp),
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Text(
                                    text = if (isEn) "Connected BYO R2 Buckets" else "Bucket BYO R2 Tersambung",
                                    color = c.ink,
                                    fontSize = 14.sp,
                                    fontWeight = FontWeight.ExtraBold,
                                )
                                if (state.byoStorages.isEmpty()) {
                                    Text(
                                        text = if (isEn) "No BYO R2 buckets connected yet." else "Belum ada bucket BYO R2 terhubung.",
                                        color = c.soft,
                                        fontSize = 12.sp,
                                    )
                                } else {
                                    state.byoStorages.forEach { st ->
                                        val bTracks = tracks.filter { it.storageId == st.id }
                                        val bBytes = bTracks.sumOf { it.sizeBytes.coerceAtLeast(0L) }
                                        Column(
                                            modifier = Modifier
                                                .fillMaxWidth()
                                                .clip(RoundedCornerShape(12.dp))
                                                .background(c.base)
                                                .border(1.dp, c.border, RoundedCornerShape(12.dp))
                                                .padding(12.dp),
                                            verticalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            Row(
                                                modifier = Modifier.fillMaxWidth(),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.SpaceBetween,
                                            ) {
                                                Column(modifier = Modifier.weight(1f)) {
                                                    Text(
                                                        text = st.label.ifBlank { st.bucket },
                                                        color = c.ink,
                                                        fontSize = 13.sp,
                                                        fontWeight = FontWeight.Bold,
                                                        maxLines = 1,
                                                        overflow = TextOverflow.Ellipsis,
                                                    )
                                                    Text(
                                                        text = "${st.bucket}${if (st.prefix.isNotBlank()) " / ${st.prefix}" else ""} · ${bTracks.size} · ${formatBytes(bBytes)}",
                                                        color = c.soft,
                                                        fontSize = 11.sp,
                                                    )
                                                }
                                                Text(
                                                    text = st.status.ifBlank { "active" },
                                                    color = if (st.status == "verified") c.vault else c.soft,
                                                    fontSize = 10.5.sp,
                                                    fontWeight = FontWeight.Bold,
                                                )
                                            }
                                            Row(
                                                modifier = Modifier.horizontalScroll(rememberScrollState()),
                                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                            ) {
                                                Button(
                                                    onClick = {
                                                        onSelectUploadTarget(st.id)
                                                        section = "vault"
                                                        onPickVaultFiles()
                                                    },
                                                    enabled = state.byoActive && !state.byoBusy,
                                                    shape = RoundedCornerShape(999.dp),
                                                    contentPadding = PaddingValues(horizontal = 12.dp, vertical = 0.dp),
                                                    modifier = Modifier.height(32.dp),
                                                ) {
                                                    Text(
                                                        text = if (isEn) "Upload here" else "Unggah",
                                                        fontSize = 11.sp,
                                                        fontWeight = FontWeight.Bold,
                                                    )
                                                }
                                                Surface(
                                                    onClick = { onTestByoStorage(st.id) },
                                                    enabled = state.byoActive && !state.byoBusy,
                                                    shape = RoundedCornerShape(999.dp),
                                                    color = c.lowest,
                                                    border = BorderStroke(1.dp, c.borderSolid),
                                                ) {
                                                    Text(
                                                        text = if (isEn) "Test" else "Uji",
                                                        color = c.ink,
                                                        fontSize = 11.sp,
                                                        fontWeight = FontWeight.Bold,
                                                        modifier = Modifier.padding(horizontal = 11.dp, vertical = 7.dp),
                                                    )
                                                }
                                                Surface(
                                                    onClick = { onSyncByoStorage(st.id) },
                                                    enabled = state.byoActive && !state.byoBusy,
                                                    shape = RoundedCornerShape(999.dp),
                                                    color = c.lowest,
                                                    border = BorderStroke(1.dp, c.borderSolid),
                                                ) {
                                                    Text(
                                                        text = if (isEn) "Index" else "Indeks",
                                                        color = c.ink,
                                                        fontSize = 11.sp,
                                                        fontWeight = FontWeight.Bold,
                                                        modifier = Modifier.padding(horizontal = 11.dp, vertical = 7.dp),
                                                    )
                                                }
                                                Surface(
                                                    onClick = { onDeleteByoStorage(st.id) },
                                                    enabled = !state.byoBusy,
                                                    shape = RoundedCornerShape(999.dp),
                                                    color = c.error.copy(alpha = 0.12f),
                                                    border = BorderStroke(1.dp, c.error.copy(alpha = 0.35f)),
                                                ) {
                                                    Text(
                                                        text = if (isEn) "Remove" else "Hapus",
                                                        color = c.error,
                                                        fontSize = 11.sp,
                                                        fontWeight = FontWeight.Bold,
                                                        modifier = Modifier.padding(horizontal = 11.dp, vertical = 7.dp),
                                                    )
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }

                    item(key = "byo_connect_form") {
                        BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 16.dp) {
                            Column(
                                modifier = Modifier.fillMaxWidth().padding(14.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(
                                        text = if (isEn) "Connect R2 Bucket" else "Hubungkan Bucket R2",
                                        color = c.ink,
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.ExtraBold,
                                    )
                                    Surface(
                                        onClick = { showByoGuide = true },
                                        shape = RoundedCornerShape(999.dp),
                                        color = c.accentSoft,
                                        border = BorderStroke(1.dp, c.accentBorder),
                                    ) {
                                        Text(
                                            text = if (isEn) "Guide" else "Panduan",
                                            color = c.accent,
                                            fontSize = 11.sp,
                                            fontWeight = FontWeight.Bold,
                                            modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                                        )
                                    }
                                }
                                OutlinedTextField(
                                    value = byoLabel,
                                    onValueChange = { byoLabel = it },
                                    label = { Text("Label") },
                                    singleLine = true,
                                    enabled = state.byoActive && !state.byoBusy,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                OutlinedTextField(
                                    value = byoEndpoint,
                                    onValueChange = { byoEndpoint = it },
                                    label = { Text("Endpoint S3 R2 (HTTPS)") },
                                    placeholder = { Text("https://<account_id>.r2.cloudflarestorage.com") },
                                    supportingText = {
                                        Text(
                                            if (isEn) "From R2 → Bucket Settings (no bucket name at the end)."
                                            else "Dari R2 → Settings bucket (tanpa nama bucket di belakang).",
                                        )
                                    },
                                    singleLine = true,
                                    enabled = state.byoActive && !state.byoBusy,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    OutlinedTextField(
                                        value = byoBucket,
                                        onValueChange = { byoBucket = it },
                                        label = { Text(if (isEn) "Bucket" else "Nama bucket") },
                                        singleLine = true,
                                        enabled = state.byoActive && !state.byoBusy,
                                        modifier = Modifier.weight(1f),
                                    )
                                    OutlinedTextField(
                                        value = byoPrefix,
                                        onValueChange = { byoPrefix = it },
                                        label = { Text("Prefix") },
                                        singleLine = true,
                                        enabled = state.byoActive && !state.byoBusy,
                                        modifier = Modifier.weight(1f),
                                    )
                                }
                                OutlinedTextField(
                                    value = byoAccessKey,
                                    onValueChange = { byoAccessKey = it },
                                    label = { Text("Access Key ID") },
                                    supportingText = {
                                        Text("R2 → Manage R2 API Tokens → Create API Token (Object Read & Write).")
                                    },
                                    singleLine = true,
                                    enabled = state.byoActive && !state.byoBusy,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                OutlinedTextField(
                                    value = byoSecretKey,
                                    onValueChange = { byoSecretKey = it },
                                    label = { Text("Secret Access Key") },
                                    supportingText = {
                                        Text(
                                            if (isEn) "Shown once after creation (not REST Token value)."
                                            else "Muncul sekali saat token dibuat (bukan nilai REST Token).",
                                        )
                                    },
                                    visualTransformation = PasswordVisualTransformation(),
                                    singleLine = true,
                                    enabled = state.byoActive && !state.byoBusy,
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                Button(
                                    onClick = {
                                        onSaveByoStorage(byoLabel, byoEndpoint, byoBucket, byoPrefix, byoAccessKey, byoSecretKey)
                                        byoLabel = ""
                                        byoEndpoint = ""
                                        byoBucket = ""
                                        byoPrefix = ""
                                        byoAccessKey = ""
                                        byoSecretKey = ""
                                    },
                                    enabled = state.byoActive && !state.byoBusy && byoEndpoint.isNotBlank() && byoBucket.isNotBlank() && byoAccessKey.isNotBlank() && byoSecretKey.isNotBlank(),
                                    shape = RoundedCornerShape(999.dp),
                                    modifier = Modifier.fillMaxWidth(),
                                ) {
                                    Text(
                                        text = if (state.byoBusy) {
                                            if (isEn) "Saving..." else "Menyimpan..."
                                        } else if (isEn) {
                                            "Save BYO R2 Connection"
                                        } else {
                                            "Simpan Koneksi BYO R2"
                                        },
                                        fontWeight = FontWeight.Bold,
                                    )
                                }
                            }
                        }
                    }
                } else {
                item(key = "vault_quota_compact") {
                    BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 16.dp) {
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 14.dp, vertical = 10.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            BanksalMeterBar(
                                label = if (isEn) "Server Vault Usage" else "Pemakaian Vault Server",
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
                            if (state.byoActive && state.byoStorages.isNotEmpty()) {
                                Row(
                                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Text(
                                        text = if (isEn) "Target:" else "Tujuan:",
                                        color = c.soft,
                                        fontSize = 11.sp,
                                        fontWeight = FontWeight.SemiBold,
                                    )
                                    Surface(
                                        onClick = { onSelectUploadTarget("") },
                                        shape = RoundedCornerShape(999.dp),
                                        color = if (state.vaultUploadTargetId.isEmpty()) c.accentSoft else c.lowest,
                                        border = BorderStroke(1.dp, if (state.vaultUploadTargetId.isEmpty()) c.accentBorder else c.borderSolid),
                                    ) {
                                        Text(
                                            text = if (isEn) "Server" else "Server",
                                            color = if (state.vaultUploadTargetId.isEmpty()) c.accent else c.soft,
                                            fontSize = 10.5.sp,
                                            fontWeight = FontWeight.Bold,
                                            modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp),
                                        )
                                    }
                                    state.byoStorages.forEach { st ->
                                        val selected = state.vaultUploadTargetId == st.id
                                        Surface(
                                            onClick = { onSelectUploadTarget(st.id) },
                                            shape = RoundedCornerShape(999.dp),
                                            color = if (selected) c.vault.copy(alpha = 0.16f) else c.lowest,
                                            border = BorderStroke(1.dp, if (selected) c.vaultBorder else c.borderSolid),
                                        ) {
                                            Text(
                                                text = "BYO · ${st.label.ifBlank { st.bucket }}",
                                                color = if (selected) c.vault else c.soft,
                                                fontSize = 10.5.sp,
                                                fontWeight = FontWeight.Bold,
                                                maxLines = 1,
                                                modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp),
                                            )
                                        }
                                    }
                                }
                            }
                            if (serverQuotaEmpty && state.vaultUploadTargetId.isEmpty()) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(10.dp))
                                        .background(c.accent.copy(alpha = 0.12f))
                                        .border(1.dp, c.accentBorder, RoundedCornerShape(10.dp))
                                        .padding(horizontal = 10.dp, vertical = 8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Text(
                                        text = if (state.byoActive) {
                                            if (isEn) "Server quota is 0 B. Use BYO R2 to upload."
                                            else "Kuota server 0 B. Gunakan BYO R2 untuk mengunggah."
                                        } else {
                                            if (isEn) "Server quota is 0 B. Upgrade plan to upload."
                                            else "Kuota server 0 B. Upgrade paket untuk mengunggah."
                                        },
                                        color = c.ink,
                                        fontSize = 11.sp,
                                        modifier = Modifier.weight(1f),
                                    )
                                    if (state.byoActive) {
                                        TextButton(onClick = { section = "byo" }) {
                                            Text(if (isEn) "Open BYO" else "Buka BYO", fontSize = 11.sp, fontWeight = FontWeight.Bold)
                                        }
                                    }
                                }
                            }
                            if (tracks.isNotEmpty() && !selectionMode) {
                                Text(
                                    text = if (isEn) "Long-press a track or folder to select." else "Tekan lama lagu atau folder untuk memilih.",
                                    color = c.placeholder,
                                    fontSize = 10.5.sp,
                                )
                            }
                        }
                    }
                }

                item(key = "vault_source_filters") {
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        listOf(
                            "all" to (if (isEn) "All (${tracks.size})" else "Semua (${tracks.size})"),
                            "server" to "Server ($serverCount)",
                            "byo" to "BYO R2 ($byoTrackCount)",
                        ).forEach { (id, label) ->
                            val active = sourceFilter == id
                            Surface(
                                onClick = {
                                    if (sourceFilter != id) {
                                        sourceFilter = id
                                        selectedIds = emptySet()
                                    }
                                },
                                shape = RoundedCornerShape(999.dp),
                                color = if (active) c.accentSoft else c.base,
                                border = BorderStroke(1.dp, if (active) c.accentBorder else c.borderSolid),
                            ) {
                                Text(
                                    text = label,
                                    color = if (active) c.accent else c.soft,
                                    fontSize = 10.5.sp,
                                    fontWeight = FontWeight.Bold,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 5.dp),
                                )
                            }
                        }
                    }
                }

                if (state.vaultUploads.isNotEmpty()) {
                    item(key = "vault_uploads_list") {
                        val pausableActive = state.vaultUploads.filter {
                            it.stage == UploadStage.QUEUED ||
                                it.stage == UploadStage.PREPARING ||
                                it.stage == UploadStage.UPLOADING ||
                                it.stage == UploadStage.PAUSED
                        }
                        val hasCancellable = pausableActive.isNotEmpty()
                        val allActivePaused = pausableActive.isNotEmpty() && pausableActive.all { it.stage == UploadStage.PAUSED }
                        val finishedCount = state.vaultUploads.count {
                            it.stage == UploadStage.DONE ||
                                it.stage == UploadStage.FAILED ||
                                it.stage == UploadStage.CANCELLED
                        }
                        BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 16.dp) {
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(12.dp),
                                verticalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Text(
                                        text = str.uploadQueueTitle,
                                        color = c.ink,
                                        fontSize = 13.5.sp,
                                        fontWeight = FontWeight.ExtraBold,
                                        modifier = Modifier.weight(1f),
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    if (pausableActive.isNotEmpty()) {
                                        Surface(
                                            onClick = { if (allActivePaused) onResumeAllUploads() else onPauseAllUploads() },
                                            shape = RoundedCornerShape(999.dp),
                                            color = c.accentSoft,
                                            border = BorderStroke(1.dp, c.accentBorder),
                                        ) {
                                            Row(
                                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(3.dp),
                                            ) {
                                                Icon(
                                                    imageVector = if (allActivePaused) Icons.Rounded.PlayArrow else Icons.Rounded.Pause,
                                                    contentDescription = null,
                                                    tint = c.accent,
                                                    modifier = Modifier.size(13.dp),
                                                )
                                                Text(
                                                    text = if (allActivePaused) {
                                                        if (isEn) "Resume all" else "Lanjutkan"
                                                    } else {
                                                        if (isEn) "Pause all" else "Jeda semua"
                                                    },
                                                    color = c.accent,
                                                    fontSize = 10.5.sp,
                                                    fontWeight = FontWeight.Bold,
                                                    maxLines = 1,
                                                )
                                            }
                                        }
                                    }
                                    if (hasCancellable) {
                                        Surface(
                                            onClick = onCancelAllUploads,
                                            shape = RoundedCornerShape(999.dp),
                                            color = c.error.copy(alpha = 0.12f),
                                            border = BorderStroke(1.dp, c.error.copy(alpha = 0.35f)),
                                        ) {
                                            Text(
                                                text = if (isEn) "Cancel all" else "Batal semua",
                                                color = c.error,
                                                fontSize = 10.5.sp,
                                                fontWeight = FontWeight.Bold,
                                                maxLines = 1,
                                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                                            )
                                        }
                                    }
                                    if (finishedCount > 0) {
                                        Surface(
                                            onClick = onClearCompletedUploads,
                                            shape = RoundedCornerShape(999.dp),
                                            color = c.lowest,
                                            border = BorderStroke(1.dp, c.borderSolid),
                                        ) {
                                            Row(
                                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                                horizontalArrangement = Arrangement.spacedBy(3.dp),
                                            ) {
                                                Icon(
                                                    imageVector = Icons.Rounded.DeleteSweep,
                                                    contentDescription = null,
                                                    tint = c.soft,
                                                    modifier = Modifier.size(13.dp),
                                                )
                                                Text(
                                                    text = if (isEn) "Clear ($finishedCount)" else "Bersihkan ($finishedCount)",
                                                    color = c.soft,
                                                    fontSize = 10.5.sp,
                                                    fontWeight = FontWeight.Bold,
                                                    maxLines = 1,
                                                )
                                            }
                                        }
                                    }
                                }
                                state.vaultUploads.forEach { task ->
                                    VaultUploadProgressRow(
                                        task = task,
                                        isEnglish = isEn,
                                        onDismiss = { onDismissUpload(task.id) },
                                        onRetry = { onRetryUpload(task.id) },
                                        onPause = { onPauseUpload(task.id) },
                                        onResume = { onResumeUpload(task.id) },
                                        onCancel = { onCancelUpload(task.id) },
                                    )
                                }
                            }
                        }
                    }
                }

                if (visibleTracks.isEmpty()) {
                    item(key = "vault_empty") {
                        BanksalCard(modifier = Modifier.fillMaxWidth(), radius = 18.dp) {
                            Text(
                                text = when (sourceFilter) {
                                    "byo" -> if (isEn) "No BYO R2 tracks yet. Upload or index a bucket from the BYO R2 tab." else "Belum ada lagu BYO R2. Unggah atau indeks bucket dari tab BYO R2."
                                    "server" -> if (isEn) "No server Vault tracks yet." else "Belum ada lagu di Vault server."
                                    else -> str.vaultEmptyState
                                },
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
                                selectionMode = selectionMode,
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
                                    if (selectionMode) {
                                        selectedIds = if (artistAllSelected) {
                                            selectedIds - artistIds.toSet()
                                        } else {
                                            selectedIds + artistIds
                                        }
                                    } else {
                                        expandedArtists = if (artistExpanded) {
                                            expandedArtists - artistGroup.artist
                                        } else {
                                            expandedArtists + artistGroup.artist
                                        }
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
                                            selectionMode = selectionMode,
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
                                                if (selectionMode) {
                                                    selectedIds = if (albumAllSelected) {
                                                        selectedIds - albumIds.toSet()
                                                    } else {
                                                        selectedIds + albumIds
                                                    }
                                                } else {
                                                    expandedAlbums = if (albumExpanded) {
                                                        expandedAlbums - albumKey
                                                    } else {
                                                        expandedAlbums + albumKey
                                                    }
                                                }
                                            },
                                        )
                                    }
                                }
                                if (albumExpanded) {
                                    val trackIndent = if (showAlbumHeaders) 26.dp else 10.dp
                                    items(albumGroup.tracks, key = { "vault_track_${it.id}" }) { track ->
                                        val checked = track.id in selectedIds
                                        val trkIdx = tracks.indexOfFirst { it.id == track.id }.coerceAtLeast(0)
                                        VaultTrackManagerRow(
                                            track = track,
                                            checked = checked,
                                            selectionMode = selectionMode,
                                            str = str,
                                            indent = trackIndent,
                                            onToggleSelect = {
                                                selectedIds = if (checked) selectedIds - track.id else selectedIds + track.id
                                            },
                                            onPlay = {
                                                onPlayTracks(tracks, trkIdx)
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
            }
        }

        // Compact Floating Action Bar (1 slim row, 3 actions: All · Visibility · Delete)
        AnimatedVisibility(
            visible = selectionMode && section == "vault",
            enter = slideInVertically(initialOffsetY = { it }) + fadeIn(),
            exit = slideOutVertically(targetOffsetY = { it }) + fadeOut(),
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(horizontal = 16.dp, vertical = 14.dp),
        ) {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(18.dp),
                color = c.surface,
                shadowElevation = 14.dp,
                border = BorderStroke(1.dp, c.accentBorder),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    IconButton(
                        onClick = { selectedIds = emptySet() },
                        enabled = !state.vaultBulkBusy,
                        modifier = Modifier.size(36.dp),
                    ) {
                        Icon(Icons.Rounded.Close, contentDescription = str.vaultClearSelection, tint = c.soft, modifier = Modifier.size(19.dp))
                    }
                    Text(
                        text = "${selectedIds.size}",
                        color = c.accent,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.ExtraBold,
                        modifier = Modifier.weight(1f),
                    )
                    if (state.vaultBulkBusy) {
                        CircularProgressIndicator(
                            color = c.accent,
                            strokeWidth = 2.dp,
                            modifier = Modifier.size(18.dp),
                        )
                        Spacer(Modifier.width(8.dp))
                    } else {
                        IconButton(
                            onClick = {
                                selectedIds = if (allSelected) emptySet() else tracks.mapTo(HashSet()) { it.id }
                            },
                            modifier = Modifier.size(40.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.SelectAll,
                                contentDescription = str.vaultSelectAll,
                                tint = if (allSelected) c.accent else c.ink,
                                modifier = Modifier.size(21.dp),
                            )
                        }
                        IconButton(
                            onClick = { showVisibilityDialog = true },
                            modifier = Modifier.size(40.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.Public,
                                contentDescription = str.vaultVisibilityLabel,
                                tint = c.vault,
                                modifier = Modifier.size(21.dp),
                            )
                        }
                        IconButton(
                            onClick = { showDeleteConfirm = true },
                            modifier = Modifier.size(40.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.DeleteOutline,
                                contentDescription = str.vaultDeleteSelectedBtn,
                                tint = c.error,
                                modifier = Modifier.size(21.dp),
                            )
                        }
                    }
                }
            }
        }
    }

    if (showVisibilityDialog) {
        val hasByoSelection = selectedTracks.any { !it.storageId.isNullOrBlank() }
        val options = buildList {
            add(Triple("private", str.vaultVisibilityPrivate, Icons.Rounded.Lock))
            if (!hasByoSelection) {
                add(Triple("public_stream", str.vaultVisibilityPublicStream, Icons.Rounded.Public))
            }
            add(Triple("public_download", str.vaultVisibilityPublicDownload, Icons.Rounded.Download))
        }
        AlertDialog(
            onDismissRequest = { showVisibilityDialog = false },
            containerColor = c.surface,
            title = {
                Text(
                    text = "${str.vaultVisibilityLabel} (${selectedTracks.size})",
                    color = c.ink,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 16.sp,
                )
            },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    options.forEach { (key, label, ic) ->
                        Surface(
                            shape = RoundedCornerShape(12.dp),
                            color = c.base,
                            border = BorderStroke(1.dp, c.borderSolid),
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    showVisibilityDialog = false
                                    if (key == "public_download") {
                                        pendingPublicDownloadTracks = selectedTracks
                                    } else {
                                        val target = selectedTracks
                                        selectedIds = emptySet()
                                        onUpdateVaultVisibility(target, key)
                                    }
                                },
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Icon(ic, contentDescription = null, tint = c.accent, modifier = Modifier.size(18.dp))
                                Text(label, color = c.ink, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            }
                        }
                    }
                    if (hasByoSelection) {
                        Text(
                            text = str.vaultByoStreamOnlyNote,
                            color = c.soft,
                            fontSize = 11.5.sp,
                            lineHeight = 16.sp,
                            modifier = Modifier.padding(top = 2.dp),
                        )
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { showVisibilityDialog = false }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }

    pendingPublicDownloadTracks?.let { targets ->
        AlertDialog(
            onDismissRequest = { pendingPublicDownloadTracks = null },
            containerColor = c.surface,
            title = {
                Text(
                    text = str.vaultPublicDownloadConfirmTitle,
                    color = c.ink,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 16.sp,
                )
            },
            text = {
                Text(
                    text = str.vaultPublicDownloadConfirmBody(targets.size),
                    color = c.soft,
                    fontSize = 13.sp,
                    lineHeight = 18.sp,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        pendingPublicDownloadTracks = null
                        selectedIds = emptySet()
                        onUpdateVaultVisibility(targets, "public_download")
                    },
                ) {
                    Text(str.vaultPublicDownloadConfirmBtn, color = c.error, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { pendingPublicDownloadTracks = null }) {
                    Text(str.cancelBtn, color = c.soft)
                }
            },
        )
    }

    if (showByoGuide) {
        AlertDialog(
            onDismissRequest = { showByoGuide = false },
            containerColor = c.surface,
            title = {
                Text(
                    text = if (isEn) "Cloudflare R2 Credential Guide" else "Panduan Kredensial Cloudflare R2",
                    color = c.ink,
                    fontWeight = FontWeight.ExtraBold,
                    fontSize = 16.sp,
                )
            },
            text = {
                Column(
                    modifier = Modifier.verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = if (isEn) {
                            "1. Create a bucket: Cloudflare Dashboard → R2 Object Storage → Create bucket. Use that name in Bucket."
                        } else {
                            "1. Buat bucket: Cloudflare Dashboard → R2 Object Storage → Create bucket. Isi namanya ke kolom Nama bucket."
                        },
                        color = c.soft,
                        fontSize = 12.5.sp,
                    )
                    Text(
                        text = if (isEn) {
                            "2. S3 API Endpoint: open bucket Settings (or Account Details) and use https://<account_id>.r2.cloudflarestorage.com (no bucket name at the end)."
                        } else {
                            "2. Endpoint S3 R2: buka Settings bucket (atau Account Details) lalu pakai https://<account_id>.r2.cloudflarestorage.com (tanpa nama bucket di belakang)."
                        },
                        color = c.soft,
                        fontSize = 12.5.sp,
                    )
                    Text(
                        text = if (isEn) {
                            "3. Access Key ID & Secret Access Key: R2 → Manage R2 API Tokens → Create API Token → Object Read & Write → Apply to specific buckets only. Copy both keys shown once (not the REST Token value)."
                        } else {
                            "3. Access Key ID & Secret Access Key: R2 → Manage R2 API Tokens → Create API Token → Object Read & Write → Apply to specific buckets only. Salin kedua key yang muncul sekali (bukan nilai REST API Token)."
                        },
                        color = c.soft,
                        fontSize = 12.5.sp,
                    )
                    Text(
                        text = if (isEn) {
                            "4. Save, tap Test, then tap Upload or Index for existing files."
                        } else {
                            "4. Simpan, tekan Uji, lalu tekan Unggah atau Indeks untuk file yang sudah ada."
                        },
                        color = c.soft,
                        fontSize = 12.5.sp,
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = { uriHandler.openUri("https://dash.cloudflare.com/") }) {
                    Text(if (isEn) "Open Cloudflare" else "Buka Cloudflare", color = c.accent, fontWeight = FontWeight.Bold)
                }
            },
            dismissButton = {
                TextButton(onClick = { showByoGuide = false }) {
                    Text(if (isEn) "Got it" else "Mengerti", color = c.soft)
                }
            },
        )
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
            .size(32.dp)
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

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun VaultGroupHeaderRow(
    label: String,
    summary: String,
    expanded: Boolean,
    checked: Boolean,
    selectionMode: Boolean,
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
            .clip(RoundedCornerShape(12.dp))
            .background(if (checked) c.accentSoft else if (primary) c.base else Color.Transparent)
            .combinedClickable(
                enabled = enabled,
                onClick = onToggleExpand,
                onLongClick = onToggleCheck,
            )
            .padding(horizontal = if (primary) 8.dp else 4.dp, vertical = if (primary) 6.dp else 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        if (selectionMode || checked) {
            VaultSelectionBox(
                checked = checked,
                enabled = enabled,
                tint = tint,
                onToggle = onToggleCheck,
            )
        }
        Icon(
            imageVector = Icons.Rounded.ChevronRight,
            contentDescription = null,
            tint = tint,
            modifier = Modifier
                .size(if (primary) 18.dp else 16.dp)
                .rotate(if (expanded) 90f else 0f),
        )
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = label,
                color = c.ink,
                fontSize = if (primary) 13.5.sp else 12.5.sp,
                fontWeight = if (primary) FontWeight.ExtraBold else FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = summary,
                color = c.soft,
                fontSize = 10.5.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun VaultTrackManagerRow(
    track: PlayerTrack,
    checked: Boolean,
    selectionMode: Boolean,
    str: BanksalStrings,
    indent: Dp,
    onToggleSelect: () -> Unit,
    onPlay: () -> Unit,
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
            .clip(RoundedCornerShape(10.dp))
            .background(if (checked) c.accentSoft else Color.Transparent)
            .combinedClickable(
                onClick = if (selectionMode) onToggleSelect else onPlay,
                onLongClick = onToggleSelect,
            )
            .padding(horizontal = 6.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (selectionMode || checked) {
            VaultSelectionBox(
                checked = checked,
                enabled = true,
                tint = c.accent,
                onToggle = onToggleSelect,
            )
        }
        Column(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                text = track.title,
                color = c.ink,
                fontSize = 13.sp,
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
        if (!selectionMode) {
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
}

@Composable
internal fun VaultUploadProgressRow(
    task: VaultUploadTask,
    isEnglish: Boolean,
    onDismiss: () -> Unit,
    onRetry: () -> Unit = {},
    onPause: () -> Unit = {},
    onResume: () -> Unit = {},
    onCancel: () -> Unit = {},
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
        UploadStage.PAUSED -> buildString {
            append(if (isEnglish) "Paused" else "Dijeda")
            if (pct != null && task.totalBytes > 0L) {
                append(" · $pct% · ${formatBytesPrecise(task.uploadedBytes)} / ${formatBytesPrecise(task.totalBytes)}")
            }
        }
        UploadStage.PROCESSING -> if (isEnglish) "Indexing lossless metadata..." else "Memproses & mengindeks di server..."
        UploadStage.DONE -> if (isEnglish) "Uploaded to Vault" else "Tersimpan di Vault"
        UploadStage.CANCELLED -> if (isEnglish) "Cancelled" else "Dibatalkan"
        UploadStage.FAILED -> task.errorMessage ?: if (isEnglish) "Upload failed" else "Gagal mengunggah"
    }

    val isCancellable = task.stage == UploadStage.QUEUED ||
        task.stage == UploadStage.PREPARING ||
        task.stage == UploadStage.UPLOADING ||
        task.stage == UploadStage.PAUSED
    val isActive = isCancellable || task.stage == UploadStage.PROCESSING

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
                    UploadStage.PAUSED -> c.accentBorder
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
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = if (task.targetLabel.isNotBlank()) "${task.filename} · ${task.targetLabel}" else task.filename,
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
                        UploadStage.PROCESSING, UploadStage.PAUSED -> c.accent
                        UploadStage.CANCELLED -> c.placeholder
                        else -> c.soft
                    },
                    fontSize = 11.sp,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (task.stage == UploadStage.QUEUED || task.stage == UploadStage.PREPARING || task.stage == UploadStage.UPLOADING) {
                IconButton(onClick = onPause, modifier = Modifier.size(28.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.Pause,
                        contentDescription = if (isEnglish) "Pause upload" else "Jeda unggahan",
                        tint = c.accent,
                        modifier = Modifier.size(16.dp),
                    )
                }
            } else if (task.stage == UploadStage.PAUSED) {
                IconButton(onClick = onResume, modifier = Modifier.size(28.dp)) {
                    Icon(
                        imageVector = Icons.Rounded.PlayArrow,
                        contentDescription = if (isEnglish) "Resume upload" else "Lanjutkan unggahan",
                        tint = c.vault,
                        modifier = Modifier.size(17.dp),
                    )
                }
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
            if (isCancellable || !isActive) {
                IconButton(
                    onClick = if (isCancellable) onCancel else onDismiss,
                    modifier = Modifier.size(28.dp),
                ) {
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = if (isCancellable) {
                            if (isEnglish) "Cancel upload" else "Batalkan unggahan"
                        } else {
                            if (isEnglish) "Dismiss" else "Tutup"
                        },
                        tint = if (isCancellable) c.error else c.soft,
                        modifier = Modifier.size(16.dp),
                    )
                }
            }
        }
        if (task.stage == UploadStage.UPLOADING || task.stage == UploadStage.PAUSED || task.stage == UploadStage.PROCESSING || task.stage == UploadStage.PREPARING) {
            if (frac != null && (task.stage == UploadStage.UPLOADING || task.stage == UploadStage.PAUSED)) {
                LinearProgressIndicator(
                    progress = { frac },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(4.dp)
                        .clip(RoundedCornerShape(999.dp)),
                    color = if (task.stage == UploadStage.PAUSED) c.accent.copy(alpha = 0.72f) else c.vault,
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
