package id.banksal.player.ui.components

import android.content.Intent
import android.net.Uri
import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import id.banksal.player.core.AnnouncementDto
import id.banksal.player.core.AppSettings
import id.banksal.player.ui.theme.AvailableAppThemes
import id.banksal.player.ui.theme.BanksalTheme

const val CURRENT_ANDROID_GUIDE_VERSION = 1

@Composable
fun AnnouncementBannerBar(
    announcements: List<AnnouncementDto>,
    onDismiss: (Long) -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = BanksalTheme.colors
    val en = !BanksalTheme.strings.isIndonesian
    val ctx = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val ann = announcements.firstOrNull { !it.isDismissed && (it.pinned || it.severity == "critical") } ?: return
    val sevColor = when (ann.severity) {
        "critical" -> c.error
        "warning" -> Color(0xFFF5B942)
        else -> c.accent
    }
    val migrationUrl = ann.safeNewServerUrl()
    val actionUrl = ann.safeActionUrl()

    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(if (ann.severity == "critical") c.errorBg else c.accentSoft)
            .border(1.dp, sevColor.copy(alpha = 0.55f), RoundedCornerShape(14.dp))
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = ann.localizedTitle(en),
                color = c.ink,
                fontSize = 13.sp,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            if (ann.dismissible) {
                Text(
                    text = if (en) "Got it" else "Mengerti",
                    color = sevColor,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier
                        .clip(RoundedCornerShape(8.dp))
                        .clickable { onDismiss(ann.id) }
                        .padding(horizontal = 8.dp, vertical = 4.dp),
                )
            }
        }
        Text(
            text = ann.localizedBody(en),
            color = c.soft,
            fontSize = 12.sp,
            maxLines = 3,
            overflow = TextOverflow.Ellipsis,
        )
        if (migrationUrl != null || actionUrl != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (migrationUrl != null) {
                    OutlinedButton(onClick = {
                        clipboard.setText(AnnotatedString(migrationUrl))
                        Toast.makeText(
                            ctx,
                            if (en) "New server URL copied. Update manually after verifying."
                            else "URL server baru disalin. Ganti manual setelah diverifikasi.",
                            Toast.LENGTH_SHORT,
                        ).show()
                    }) {
                        Text(if (en) "Copy Server URL" else "Salin URL Server", fontSize = 11.5.sp)
                    }
                }
                if (actionUrl != null) {
                    OutlinedButton(onClick = {
                        runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(actionUrl))) }
                    }) {
                        Text(
                            ann.actionLabel.ifBlank { if (en) "Open Link" else "Buka Tautan" },
                            fontSize = 11.5.sp,
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun WelcomeOnboardingDialog(
    settings: AppSettings,
    onUpdateSettings: ((AppSettings) -> AppSettings) -> Unit,
    onComplete: (startTour: Boolean) -> Unit,
) {
    val c = BanksalTheme.colors
    val en = !BanksalTheme.strings.isIndonesian
    var step by remember { mutableIntStateOf(0) }
    val (title, body) = when (step) {
        0 -> if (en) {
            "Welcome to BANKSAL Player" to "Stream lossless and Hi-Res audio, manage your private Vault, save tracks offline, and drive USB DACs bit-perfectly."
        } else {
            "Selamat Datang di BANKSAL Player" to "Putar audio lossless & Hi-Res, kelola Vault pribadi, simpan lagu offline, dan gunakan USB DAC secara bit-perfect."
        }
        1 -> if (en) {
            "Pick Your Look" to "Choose language and app theme (Default, Chroma cover-synced dark, or Airwave clean light). Default also supports Neumorphism and Brutalism styles."
        } else {
            "Pilih Tampilan Awal" to "Pilih bahasa dan tema (Default, Chroma gelap mengikuti cover, atau Airwave terang bersih). Tema Default juga mendukung Neumorphism & Brutalism."
        }
        else -> if (en) {
            "Guides & Notices" to "Tap ? anytime for quick page tips and check the bell icon for server announcements such as maintenance or migration notices."
        } else {
            "Panduan & Pengumuman" to "Ketuk ikon ? kapan saja untuk panduan halaman, dan cek ikon lonceng untuk pengumuman penting dari server seperti maintenance atau migrasi."
        }
    }

    Dialog(onDismissRequest = { onComplete(false) }) {
        Surface(
            color = c.surface,
            shape = RoundedCornerShape(20.dp),
            tonalElevation = 6.dp,
            modifier = Modifier
                .fillMaxWidth()
                .border(1.dp, c.borderSolid, RoundedCornerShape(20.dp)),
        ) {
            Column(
                modifier = Modifier.padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("${step + 1} / 3", color = c.accent, fontSize = 12.sp, fontWeight = FontWeight.Bold)
                    Text(
                        text = if (en) "Skip" else "Lewati",
                        color = c.soft,
                        fontSize = 12.sp,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { onComplete(false) }
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                    )
                }
                Text(title, color = c.ink, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                Text(body, color = c.soft, fontSize = 13.sp, lineHeight = 19.sp)
                if (step == 1) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf("id" to "Indonesia", "en" to "English").forEach { (code, lbl) ->
                            val active = settings.language.equals(code, true)
                            PillChip(
                                label = lbl,
                                active = active,
                                onClick = { onUpdateSettings { it.copy(language = code) } },
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        AvailableAppThemes.forEach { t ->
                            val active = settings.appTheme.equals(t.id, true)
                            PillChip(
                                label = if (en) t.labelEn else t.labelId,
                                active = active,
                                onClick = { onUpdateSettings { it.copy(appTheme = t.id) } },
                            )
                        }
                    }
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    if (step > 0) {
                        OutlinedButton(onClick = { step -= 1 }) {
                            Text(if (en) "Back" else "Kembali")
                        }
                    } else {
                        Spacer(modifier = Modifier.size(1.dp))
                    }
                    Button(
                        onClick = { if (step < 2) step += 1 else onComplete(true) },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = c.accent,
                            contentColor = c.onPrimary,
                        ),
                    ) {
                        Text(
                            if (step < 2) {
                                if (en) "Next" else "Lanjut"
                            } else {
                                if (en) "Start Guide" else "Mulai Panduan"
                            },
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun PageGuideDialog(
    pageKey: String,
    onDismiss: () -> Unit,
) {
    val c = BanksalTheme.colors
    val en = !BanksalTheme.strings.isIndonesian
    val (title, body) = when (pageKey) {
        "home" -> if (en) {
            "Home" to "View real listening stats, resume playback, access favorites, and play true Hi-Res picks from your catalog."
        } else {
            "Beranda" to "Lihat statistik asli, lanjutkan lagu terakhir, akses cepat favorit, dan putar pilihan Hi-Res dari katalog Anda."
        }
        "browse" -> if (en) {
            "Browse & Filters" to "Use Search and Filter & Sort to switch between All, Local, Global, Vault, and Collections."
        } else {
            "Jelajah & Filter" to "Gunakan Cari dan Filter & Urutkan untuk berpindah antara Semua, Lokal, Global, Vault, dan Koleksi."
        }
        "offline" -> if (en) {
            "Offline" to "Access tracks saved to Music/banksal/ and manage Auto-Sync safely without deleting manual offline downloads."
        } else {
            "Offline" to "Akses lagu yang disimpan ke Music/banksal/ dan kelola Auto-Sync dengan aman tanpa menghapus unduhan manual."
        }
        "settings" -> if (en) {
            "Settings" to "Switch themes (Default, Chroma, Airwave), surface styles (incl. Brutalism), USB DAC mode, EQ/DSP, Updates, and replay this guide anytime."
        } else {
            "Setelan" to "Ganti tema (Default, Chroma, Airwave), style permukaan (termasuk Brutalism), mode USB DAC, EQ/DSP, Pembaruan, dan ulangi panduan."
        }
        else -> if (en) {
            "Quick Guide" to "Use the 4-tab bar to navigate Home, Browse, Offline, and Settings. Tap ? anytime for contextual help."
        } else {
            "Panduan Singkat" to "Gunakan 4 tab utama untuk berpindah antara Beranda, Jelajah, Offline, dan Setelan. Ketuk ? kapan saja untuk bantuan."
        }
    }
    Dialog(onDismissRequest = onDismiss) {
        Surface(
            color = c.surface,
            shape = RoundedCornerShape(18.dp),
            modifier = Modifier
                .fillMaxWidth()
                .border(1.dp, c.borderSolid, RoundedCornerShape(18.dp)),
        ) {
            Column(
                modifier = Modifier.padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    if (en) "PAGE GUIDE" else "PANDUAN HALAMAN",
                    color = c.accent,
                    fontSize = 11.sp,
                    fontWeight = FontWeight.Bold,
                )
                Text(title, color = c.ink, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                Text(body, color = c.soft, fontSize = 13.sp, lineHeight = 19.sp)
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    Button(
                        onClick = onDismiss,
                        colors = ButtonDefaults.buttonColors(
                            containerColor = c.accent,
                            contentColor = c.onPrimary,
                        ),
                    ) {
                        Text(if (en) "Got it" else "Mengerti")
                    }
                }
            }
        }
    }
}

@Composable
fun AnnouncementsInboxDialog(
    announcements: List<AnnouncementDto>,
    onRefresh: () -> Unit,
    onMarkRead: (Long) -> Unit,
    onDismiss: () -> Unit,
) {
    val c = BanksalTheme.colors
    val en = !BanksalTheme.strings.isIndonesian
    val ctx = LocalContext.current
    val clipboard = LocalClipboardManager.current

    Dialog(onDismissRequest = onDismiss) {
        Surface(
            color = c.surface,
            shape = RoundedCornerShape(20.dp),
            modifier = Modifier
                .fillMaxWidth()
                .border(1.dp, c.borderSolid, RoundedCornerShape(20.dp)),
        ) {
            Column(
                modifier = Modifier.padding(18.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        if (en) "Server Announcements" else "Pengumuman Server",
                        color = c.ink,
                        fontSize = 17.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = if (en) "Refresh" else "Muat ulang",
                        color = c.accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier
                            .clip(RoundedCornerShape(8.dp))
                            .clickable { onRefresh() }
                            .padding(horizontal = 8.dp, vertical = 4.dp),
                    )
                }
                if (announcements.isEmpty()) {
                    Text(
                        text = if (en) "No active announcements from your server."
                        else "Belum ada pengumuman aktif dari server Anda.",
                        color = c.soft,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(vertical = 20.dp),
                    )
                } else {
                    LazyColumn(
                        modifier = Modifier.fillMaxWidth().height(300.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        items(announcements, key = { it.id }) { ann ->
                            val sevColor = when (ann.severity) {
                                "critical" -> c.error
                                "warning" -> Color(0xFFF5B942)
                                else -> c.accent
                            }
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clip(RoundedCornerShape(12.dp))
                                    .background(c.low)
                                    .border(1.dp, if (!ann.isRead) sevColor else c.border, RoundedCornerShape(12.dp))
                                    .padding(12.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    Text(
                                        ann.localizedTitle(en),
                                        color = c.ink,
                                        fontSize = 13.5.sp,
                                        fontWeight = FontWeight.Bold,
                                        modifier = Modifier.weight(1f),
                                    )
                                    if (!ann.isRead) {
                                        Box(
                                            modifier = Modifier
                                                .size(8.dp)
                                                .background(sevColor, CircleShape),
                                        )
                                    }
                                }
                                Text(ann.localizedBody(en), color = c.soft, fontSize = 12.sp)
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    val newUrl = ann.safeNewServerUrl()
                                    if (newUrl != null) {
                                        Text(
                                            text = if (en) "Copy URL" else "Salin URL",
                                            color = c.accent,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Bold,
                                            modifier = Modifier.clickable {
                                                clipboard.setText(AnnotatedString(newUrl))
                                                Toast.makeText(
                                                    ctx,
                                                    if (en) "Copied new server URL" else "URL server baru disalin",
                                                    Toast.LENGTH_SHORT,
                                                ).show()
                                            },
                                        )
                                    }
                                    val link = ann.safeActionUrl()
                                    if (link != null) {
                                        Text(
                                            text = ann.actionLabel.ifBlank { if (en) "Open Link" else "Buka Tautan" },
                                            color = c.accent,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.SemiBold,
                                            modifier = Modifier.clickable {
                                                runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(link))) }
                                            },
                                        )
                                    }
                                    if (!ann.isRead) {
                                        Text(
                                            text = if (en) "Mark read" else "Tandai dibaca",
                                            color = c.soft,
                                            fontSize = 12.sp,
                                            modifier = Modifier.clickable { onMarkRead(ann.id) },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
                Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    OutlinedButton(onClick = onDismiss) {
                        Text(if (en) "Close" else "Tutup")
                    }
                }
            }
        }
    }
}
