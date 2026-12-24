package id.banksal.player.ui.screens

import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.Typeface
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.HourglassTop
import androidx.compose.material.icons.rounded.OpenInBrowser
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import id.banksal.player.core.*
import id.banksal.player.ui.theme.BanksalStrings
import id.banksal.player.ui.theme.BanksalTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.io.FileOutputStream
import java.text.NumberFormat
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private val ALLOWED_PAYMENT_SCHEMES = setOf(
    "https", "gopay", "dana", "linkaja", "shopeepay", "ovo", "jeniuspay",
)

private fun safePaymentUri(raw: String): Uri? {
    val trimmed = raw.trim()
    if (trimmed.isEmpty()) return null
    val uri = Uri.parse(trimmed)
    val scheme = uri.scheme?.lowercase(Locale.ROOT) ?: return null
    return if (scheme in ALLOWED_PAYMENT_SCHEMES) uri else null
}

private fun formatIdr(amount: Long): String {
    val fmt = NumberFormat.getCurrencyInstance(Locale("id", "ID"))
    fmt.maximumFractionDigits = 0
    return fmt.format(amount)
}

private fun formatEpochDate(epochSec: Long): String {
    if (epochSec <= 0L) return "-"
    val sdf = SimpleDateFormat("dd MMM yyyy", Locale.getDefault())
    return sdf.format(Date(epochSec * 1000L))
}

private fun billingStatusLabel(status: String, str: BanksalStrings): String = when (status) {
    "creating" -> str.billingStatusCreating
    "pending" -> str.billingStatusPending
    "awaiting_verification" -> str.billingStatusAwaiting
    "paid" -> str.billingStatusPaid
    "expired" -> str.billingStatusExpired
    "failed" -> str.billingStatusFailed
    "cancelled" -> str.billingStatusCancelled
    else -> status
}

private fun billingProviderLabel(ord: BillingOrder): String = when {
    ord.provider == "qris_manual" || ord.channelCode == "qris_manual" -> "QRIS Mandiri"
    ord.channelCode.isNotBlank() -> ord.channelCode.uppercase(Locale.ROOT)
    else -> "Mayar"
}

private fun isOrderActive(ord: BillingOrder): Boolean =
    ord.status == "creating" || ord.status == "pending" || ord.status == "awaiting_verification"

private fun planRelation(
    plan: BillingPlan,
    sub: BillingSubscriptionPayload?,
    plans: List<BillingPlan>,
): String {
    if (sub == null || sub.isOwner || sub.subscription == null) return "new"
    val s = sub.subscription
    val nowSec = System.currentTimeMillis() / 1000L
    val activePaid = (s.status == "active" || s.status == "grace") && s.graceUntil > nowSec
    if (!activePaid) return "new"
    val curSlug = s.tierSlug.lowercase(Locale.ROOT)
    if (plan.slug.lowercase(Locale.ROOT) == curSlug) return "renew"
    val curSort = sub.tierSortOrder
    val curMonthly = if (sub.tierPriceMonthlyIdr > 0L) {
        sub.tierPriceMonthlyIdr
    } else {
        plans.firstOrNull { it.slug.equals(curSlug, ignoreCase = true) }?.priceMonthlyIdr
    }
    val isLower = plan.sortOrder < curSort ||
        (plan.sortOrder == curSort && curMonthly != null && plan.priceMonthlyIdr < curMonthly)
    return if (isLower) "blocked_downgrade" else "upgrade"
}

private fun renderQrBitmap(mat: QrMatrixPayload, targetPx: Int): Bitmap? {
    val w = mat.width
    if (w <= 0 || mat.modules.length != w * w) return null
    val quiet = 4
    val total = w + quiet * 2
    val scale = (targetPx / total).coerceAtLeast(2)
    val dim = total * scale
    val bmp = Bitmap.createBitmap(dim, dim, Bitmap.Config.ARGB_8888)
    bmp.eraseColor(Color.WHITE)
    val dark = Color.BLACK
    val pixels = IntArray(dim * dim) { Color.WHITE }
    for (y in 0 until w) {
        for (x in 0 until w) {
            if (mat.modules[y * w + x] != '1') continue
            val px0 = (x + quiet) * scale
            val py0 = (y + quiet) * scale
            for (sy in 0 until scale) {
                val rowOff = (py0 + sy) * dim
                for (sx in 0 until scale) {
                    pixels[rowOff + px0 + sx] = dark
                }
            }
        }
    }
    bmp.setPixels(pixels, 0, dim, 0, 0, dim, dim)
    return bmp
}

private fun saveQrisCardToDevice(
    context: Context,
    ord: BillingOrder,
    qrBmp: Bitmap,
    str: BanksalStrings,
): Boolean {
    val w = 720
    val h = 960
    val card = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(card)
    canvas.drawColor(Color.parseColor("#14131A"))

    val titlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#E6B86A")
        textSize = 36f
        typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        textAlign = Paint.Align.CENTER
    }
    val subPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#D8D6DE")
        textSize = 24f
        textAlign = Paint.Align.CENTER
    }
    val amtPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        textSize = 46f
        typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        textAlign = Paint.Align.CENTER
    }
    val mutedPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.parseColor("#9B97A6")
        textSize = 20f
        textAlign = Paint.Align.CENTER
    }

    canvas.drawText("BANKSAL · QRIS Mandiri", w / 2f, 76f, titlePaint)
    val merchant = ord.instrument?.let { inst ->
        listOf(inst.merchantName.trim(), inst.merchantCity.trim())
            .filter { it.isNotEmpty() }
            .joinToString(" · ")
    }.orEmpty()
    if (merchant.isNotBlank()) {
        canvas.drawText(merchant, w / 2f, 118f, subPaint)
    }

    val boxPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }
    val qrSize = 520
    val left = (w - qrSize) / 2
    val top = 160
    canvas.drawRoundRect(
        (left - 24).toFloat(),
        (top - 24).toFloat(),
        (left + qrSize + 24).toFloat(),
        (top + qrSize + 24).toFloat(),
        28f,
        28f,
        boxPaint,
    )
    canvas.drawBitmap(qrBmp, null, Rect(left, top, left + qrSize, top + qrSize), null)

    canvas.drawText(str.billingTotalPayExact, w / 2f, 770f, mutedPaint)
    canvas.drawText(formatIdr(ord.amountIdr), w / 2f, 826f, amtPaint)
    if (ord.uniqueCode > 0 && ord.baseAmountIdr > 0L) {
        canvas.drawText(
            "${str.billingBaseAmount}: ${formatIdr(ord.baseAmountIdr)}  •  ${str.billingUniqueCode}: +${ord.uniqueCode}",
            w / 2f,
            870f,
            subPaint,
        )
    }
    canvas.drawText("Order ${ord.id}", w / 2f, 916f, mutedPaint)

    val safeId = ord.id.filter { it.isLetterOrDigit() || it == '_' || it == '-' }
    val fileName = "banksal-qris-$safeId.png"
    return runCatching {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val values = ContentValues().apply {
                put(MediaStore.Images.Media.DISPLAY_NAME, fileName)
                put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/BANKSAL")
                put(MediaStore.Images.Media.IS_PENDING, 1)
            }
            val resolver = context.contentResolver
            val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                ?: return@runCatching false
            resolver.openOutputStream(uri)?.use { out ->
                card.compress(Bitmap.CompressFormat.PNG, 100, out)
            } ?: return@runCatching false
            values.clear()
            values.put(MediaStore.Images.Media.IS_PENDING, 0)
            resolver.update(uri, values, null, null)
            true
        } else {
            val dir = context.getExternalFilesDir(Environment.DIRECTORY_PICTURES) ?: return@runCatching false
            if (!dir.exists()) dir.mkdirs()
            val outFile = File(dir, fileName)
            FileOutputStream(outFile).use { out ->
                card.compress(Bitmap.CompressFormat.PNG, 100, out)
            }
            true
        }
    }.getOrDefault(false)
}

private data class MobileCheckoutTarget(
    val kind: String,
    val title: String,
    val tierSlug: String? = null,
    val billingPeriod: String? = null,
    val amountIdr: Long,
)

@Composable
fun BillingDialog(
    accountId: String,
    initialEmail: String,
    onDismiss: () -> Unit,
    onSettled: () -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val isEn = !str.isIndonesian
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val clipboard = LocalClipboardManager.current
    val prefs = remember(context) {
        context.getSharedPreferences("banksal_billing_pending", Context.MODE_PRIVATE)
    }
    val pendingKey = remember(accountId) { "pending_order_${accountId.ifBlank { "default" }}" }

    var loading by remember { mutableStateOf(true) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var infoMsg by remember { mutableStateOf<String?>(null) }
    var channelsError by remember { mutableStateOf<String?>(null) }
    var plansPayload by remember { mutableStateOf(BillingPlansPayload()) }
    var channels by remember { mutableStateOf<List<BillingChannel>>(emptyList()) }
    var subPayload by remember { mutableStateOf<BillingSubscriptionPayload?>(null) }
    var orders by remember { mutableStateOf<List<BillingOrder>>(emptyList()) }

    var yearly by remember { mutableStateOf(false) }
    var donationText by remember { mutableStateOf("50000") }
    var target by remember { mutableStateOf<MobileCheckoutTarget?>(null) }
    var selectedChannel by remember { mutableStateOf("") }
    var mobile by remember { mutableStateOf("") }
    var email by remember { mutableStateOf(initialEmail) }
    var cashtag by remember { mutableStateOf("") }
    var payerNote by remember { mutableStateOf("") }
    var submitting by remember { mutableStateOf(false) }
    var showCancelConfirm by remember { mutableStateOf(false) }
    var activeOrder by remember { mutableStateOf<BillingOrder?>(null) }
    var qrBitmap by remember { mutableStateOf<Bitmap?>(null) }
    var qrPayloadCached by remember { mutableStateOf("") }
    var pollSeq by remember { mutableLongStateOf(0L) }
    var settledOrderIds by remember { mutableStateOf(setOf<String>()) }
    var nowMs by remember { mutableStateOf(System.currentTimeMillis()) }

    fun savePendingOrderId(id: String?) {
        if (id.isNullOrBlank()) {
            prefs.edit().remove(pendingKey).apply()
        } else {
            prefs.edit().putString(pendingKey, id).apply()
        }
    }

    fun upsertOrder(ord: BillingOrder) {
        orders = if (orders.any { it.id == ord.id }) {
            orders.map { if (it.id == ord.id) ord else it }
        } else {
            listOf(ord) + orders
        }
    }

    fun applyOrderUpdate(
        updated: BillingOrder,
        expectedOrderId: String? = null,
        expectedSeq: Long? = null,
    ) {
        if (expectedSeq != null && expectedSeq != pollSeq) return
        val cur = activeOrder
        if (expectedOrderId != null && cur?.id != expectedOrderId) return
        if (cur != null && cur.id == updated.id && cur.status == "paid" && updated.status != "paid") {
            return
        }
        pollSeq += 1L
        activeOrder = updated
        payerNote = updated.payerNote
        showCancelConfirm = false
        upsertOrder(updated)
        when (updated.status) {
            "creating", "pending", "awaiting_verification" -> savePendingOrderId(updated.id)
            "paid" -> {
                savePendingOrderId(null)
                if (updated.id !in settledOrderIds) {
                    settledOrderIds = settledOrderIds + updated.id
                    onSettled()
                }
            }
            "expired", "failed", "cancelled" -> savePendingOrderId(null)
        }
    }

    fun loadData() {
        loading = true
        errorMsg = null
        infoMsg = null
        channelsError = null
        scope.launch {
            val plansRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingPlans() }
            val chRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingChannels() }
            val subRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingSubscription() }
            val ordListRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingOrders() }
            plansRes.onSuccess { plansPayload = it }.onFailure { errorMsg = it.message }
            chRes.onSuccess { payload ->
                channels = payload.channels
                if (selectedChannel.isBlank() || payload.channels.none { it.code == selectedChannel }) {
                    selectedChannel = payload.channels.firstOrNull()?.code.orEmpty()
                }
                channelsError = null
            }.onFailure { err ->
                channels = emptyList()
                selectedChannel = ""
                channelsError = err.message ?: str.billingNoChannels
            }
            subRes.onSuccess { subPayload = it }
            ordListRes.onSuccess { orders = it }

            // Pulihkan order pending / awaiting_verification tersimpan untuk akun ini bila ada.
            val savedOrderId = prefs.getString(pendingKey, null)
            if (!savedOrderId.isNullOrBlank() && activeOrder == null) {
                val ordRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingOrder(savedOrderId) }
                ordRes.onSuccess { restored ->
                    if (isOrderActive(restored) || restored.status == "paid") {
                        applyOrderUpdate(restored)
                    } else {
                        savePendingOrderId(null)
                    }
                }.onFailure {
                    savePendingOrderId(null)
                }
            }
            loading = false
        }
    }

    LaunchedEffect(accountId) { loadData() }

    // Generate QR bitmap off the main thread whenever the active order's qrString changes.
    val activeQrString = activeOrder?.instrument?.takeIf { it.kind == "qris" }?.qrString.orEmpty()
    LaunchedEffect(activeQrString) {
        if (activeQrString.isBlank()) {
            qrPayloadCached = ""
            qrBitmap = null
            return@LaunchedEffect
        }
        if (activeQrString == qrPayloadCached && qrBitmap != null) return@LaunchedEffect
        val bmp = withContext(Dispatchers.IO) {
            BanksalNativeBridge.encodeQrMatrix(activeQrString)
                .getOrNull()
                ?.let { renderQrBitmap(it, 520) }
        }
        qrPayloadCached = activeQrString
        qrBitmap = bmp
    }

    // Countdown + polling hemat rate-limit (pending: 15s 2 menit pertama lalu 60s; awaiting_verification: 30s).
    LaunchedEffect(activeOrder?.id, activeOrder?.status) {
        val ord = activeOrder ?: return@LaunchedEffect
        if (ord.status != "pending" && ord.status != "awaiting_verification") return@LaunchedEffect
        val createdMs = ord.createdAt * 1000L
        var elapsedTicks = 0
        while (activeOrder?.id == ord.id && (activeOrder?.status == "pending" || activeOrder?.status == "awaiting_verification")) {
            delay(1000L)
            nowMs = System.currentTimeMillis()
            elapsedTicks++
            val ageSec = (nowMs - createdMs) / 1000L
            val interval = if (activeOrder?.status == "awaiting_verification") {
                30
            } else if (ageSec < 120L) {
                15
            } else {
                60
            }
            if (elapsedTicks >= interval) {
                elapsedTicks = 0
                val seq = ++pollSeq
                val res = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingOrder(ord.id) }
                res.onSuccess { updated ->
                    applyOrderUpdate(updated, expectedOrderId = ord.id, expectedSeq = seq)
                }
            }
        }
    }

    if (showCancelConfirm) {
        val ord = activeOrder
        AlertDialog(
            onDismissRequest = { if (!submitting) showCancelConfirm = false },
            title = { Text(str.billingCancelConfirmTitle, fontWeight = FontWeight.Bold) },
            text = { Text(str.billingCancelConfirmMsg) },
            confirmButton = {
                Button(
                    enabled = !submitting && ord != null,
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MaterialTheme.colorScheme.error,
                        contentColor = MaterialTheme.colorScheme.onError,
                    ),
                    onClick = {
                        val orderId = ord?.id ?: return@Button
                        submitting = true
                        errorMsg = null
                        scope.launch {
                            val res = withContext(Dispatchers.IO) { BanksalNativeBridge.cancelBillingOrder(orderId) }
                            res.onSuccess { applyOrderUpdate(it) }
                                .onFailure { errorMsg = it.message }
                            submitting = false
                            showCancelConfirm = false
                        }
                    },
                ) {
                    Text(str.billingCancelConfirmYes)
                }
            },
            dismissButton = {
                TextButton(enabled = !submitting, onClick = { showCancelConfirm = false }) {
                    Text(str.billingCancelConfirmNo)
                }
            },
        )
    }

    Dialog(
        onDismissRequest = { if (!submitting) onDismiss() },
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth(0.94f)
                .fillMaxHeight(0.86f),
            shape = RoundedCornerShape(22.dp),
            color = c.surface,
            tonalElevation = 6.dp,
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(18.dp)
                    .verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = when {
                            activeOrder?.status == "paid" -> str.billingPaidTitle
                            target != null -> target!!.title
                            else -> str.billingPlansMenu
                        },
                        color = c.ink,
                        fontSize = 18.sp,
                        fontWeight = FontWeight.Bold,
                    )
                    TextButton(onClick = { if (!submitting) onDismiss() }) {
                        Text(if (isEn) "Close" else "Tutup", color = c.soft)
                    }
                }

                errorMsg?.let { msg ->
                    Text(msg, color = MaterialTheme.colorScheme.error, fontSize = 12.5.sp)
                }
                infoMsg?.let { msg ->
                    Text(msg, color = c.accent, fontSize = 12.5.sp)
                }

                val ord = activeOrder
                when {
                    ord != null && ord.status == "paid" -> {
                        Column(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 12.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                            verticalArrangement = Arrangement.spacedBy(10.dp),
                        ) {
                            Icon(Icons.Rounded.CheckCircle, contentDescription = null, tint = c.accent, modifier = Modifier.size(48.dp))
                            Text(
                                str.billingPaidHeadline,
                                color = c.ink,
                                fontSize = 17.sp,
                                fontWeight = FontWeight.Bold,
                            )
                            Text("${str.billingAmount}: ${formatIdr(ord.amountIdr)}", color = c.ink)
                            Text("${billingProviderLabel(ord)} · ID: ${ord.mayarTransactionId.ifBlank { ord.id }}", color = c.soft, fontSize = 12.sp)
                            if (ord.kind == "subscription") {
                                Text(
                                    "${str.billingActiveRange}: ${formatEpochDate(ord.periodStart)} — ${formatEpochDate(ord.periodEnd)}",
                                    color = c.soft,
                                    fontSize = 12.5.sp,
                                )
                            }
                            Text(str.billingPaidSubtitle, color = c.soft, fontSize = 12.sp)
                            Button(
                                onClick = onDismiss,
                                colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                            ) {
                                Text(str.billingDone)
                            }
                        }
                    }

                    ord != null -> {
                        val isQrisManual = ord.provider == "qris_manual" || ord.channelCode == "qris_manual"
                        val expMs = if (ord.instrumentExpiresAt > 0L) ord.instrumentExpiresAt else ord.invoiceExpiresAt
                        val remSec = ((expMs - nowMs) / 1000L).coerceAtLeast(0L)

                        Text(
                            "${billingProviderLabel(ord)} · ${str.billingStatus}: ${billingStatusLabel(ord.status, str)}",
                            color = c.soft,
                            fontSize = 12.5.sp,
                        )
                        Text("ID: ${ord.id}", color = c.soft, fontSize = 11.sp)

                        Surface(
                            shape = RoundedCornerShape(14.dp),
                            color = c.canvas,
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column {
                                        Text(str.billingTotalPayExact, color = c.soft, fontSize = 11.5.sp)
                                        Text(
                                            formatIdr(ord.amountIdr),
                                            color = c.accent,
                                            fontSize = 22.sp,
                                            fontWeight = FontWeight.ExtraBold,
                                        )
                                    }
                                    TextButton(
                                        onClick = {
                                            clipboard.setText(AnnotatedString(ord.amountIdr.toString()))
                                            infoMsg = str.billingAmountCopied
                                        },
                                    ) {
                                        Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
                                        Spacer(Modifier.width(4.dp))
                                        Text(str.billingCopyAmount)
                                    }
                                }
                                if (ord.uniqueCode > 0 && ord.baseAmountIdr > 0L) {
                                    Text(
                                        "${str.billingBaseAmount}: ${formatIdr(ord.baseAmountIdr)} · ${str.billingUniqueCode}: +${ord.uniqueCode}",
                                        color = c.soft,
                                        fontSize = 12.sp,
                                    )
                                    Text(str.billingUniqueCodeHint, color = c.soft, fontSize = 11.5.sp)
                                }
                            }
                        }

                        if (expMs > 0L && ord.status == "pending") {
                            val h = remSec / 3600
                            val m = (remSec % 3600) / 60
                            val s = remSec % 60
                            Text(
                                "${str.billingExpiresIn}: %02d:%02d:%02d".format(h, m, s),
                                color = c.accent,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }

                        if (isQrisManual && (ord.status == "cancelled" || ord.status == "expired") && ord.lastError.isNotBlank()) {
                            Surface(
                                shape = RoundedCornerShape(10.dp),
                                color = MaterialTheme.colorScheme.errorContainer,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text(
                                    ord.lastError,
                                    color = MaterialTheme.colorScheme.onErrorContainer,
                                    fontSize = 12.5.sp,
                                    modifier = Modifier.padding(12.dp),
                                )
                            }
                        }

                        if (ord.status == "awaiting_verification") {
                            Surface(
                                shape = RoundedCornerShape(14.dp),
                                color = c.accent.copy(alpha = 0.12f),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(
                                    modifier = Modifier.padding(14.dp),
                                    verticalArrangement = Arrangement.spacedBy(6.dp),
                                ) {
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Icon(Icons.Rounded.HourglassTop, contentDescription = null, tint = c.accent)
                                        Text(str.billingAwaitingTitle, color = c.ink, fontWeight = FontWeight.Bold)
                                    }
                                    Text(str.billingAwaitingDesc, color = c.soft, fontSize = 12.5.sp)
                                    if (ord.payerNote.isNotBlank()) {
                                        Text(ord.payerNote, color = c.ink, fontSize = 12.sp)
                                    }
                                }
                            }
                        }

                        val inst = ord.instrument
                        if (inst != null && ord.status == "pending") {
                            when (inst.kind) {
                                "va" -> if (inst.vaNumber.isNotBlank()) {
                                    Text("VA ${inst.bankCode}", color = c.soft, fontSize = 12.sp)
                                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        Text(inst.vaNumber, color = c.ink, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                                        IconButton(onClick = { clipboard.setText(AnnotatedString(inst.vaNumber)) }) {
                                            Icon(Icons.Rounded.ContentCopy, contentDescription = "Copy", tint = c.accent)
                                        }
                                    }
                                }
                                "retail" -> if (inst.paymentCode.isNotBlank()) {
                                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        Text(inst.paymentCode, color = c.ink, fontSize = 18.sp, fontWeight = FontWeight.Bold)
                                        IconButton(onClick = { clipboard.setText(AnnotatedString(inst.paymentCode)) }) {
                                            Icon(Icons.Rounded.ContentCopy, contentDescription = "Copy", tint = c.accent)
                                        }
                                    }
                                }
                                "qris" -> if (inst.qrString.isNotBlank()) {
                                    val merchant = listOf(inst.merchantName.trim(), inst.merchantCity.trim())
                                        .filter { it.isNotEmpty() }
                                        .joinToString(" · ")
                                    if (merchant.isNotBlank()) {
                                        Text("${str.billingMerchant}: $merchant", color = c.soft, fontSize = 12.5.sp)
                                    }
                                    Column(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalAlignment = Alignment.CenterHorizontally,
                                        verticalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        val bmp = qrBitmap
                                        if (bmp != null) {
                                            Box(
                                                modifier = Modifier
                                                    .clip(RoundedCornerShape(16.dp))
                                                    .background(androidx.compose.ui.graphics.Color.White)
                                                    .padding(12.dp),
                                            ) {
                                                Image(
                                                    bitmap = bmp.asImageBitmap(),
                                                    contentDescription = "QRIS",
                                                    modifier = Modifier.size(220.dp),
                                                    contentScale = ContentScale.Fit,
                                                )
                                            }
                                            OutlinedButton(
                                                onClick = {
                                                    scope.launch {
                                                        val saved = withContext(Dispatchers.IO) {
                                                            saveQrisCardToDevice(context, ord, bmp, str)
                                                        }
                                                        if (saved) {
                                                            infoMsg = str.billingQrisSaved
                                                        } else {
                                                            errorMsg = str.billingQrisSaveFailed
                                                        }
                                                    }
                                                },
                                            ) {
                                                Icon(Icons.Rounded.Download, contentDescription = null, modifier = Modifier.size(16.dp))
                                                Spacer(Modifier.width(6.dp))
                                                Text(str.billingSaveQris)
                                            }
                                        } else {
                                            Text(str.billingQrUnavailable, color = c.soft, fontSize = 12.5.sp)
                                        }
                                    }
                                }
                                "ewallet" -> safePaymentUri(inst.actionUrl)?.let { uri ->
                                    Button(
                                        onClick = { context.startActivity(Intent(Intent.ACTION_VIEW, uri)) },
                                        colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                                    ) {
                                        Text(str.billingOpenEwallet)
                                    }
                                }
                            }
                        } else if (inst == null && !isQrisManual) {
                            Text(str.billingDirectUnavailable, color = c.soft, fontSize = 12.5.sp)
                        }

                        if (isQrisManual && ord.status == "pending") {
                            OutlinedTextField(
                                value = payerNote,
                                onValueChange = { payerNote = it },
                                label = { Text(str.billingPayerNoteLabel) },
                                placeholder = { Text(str.billingPayerNoteHint) },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                            Button(
                                enabled = !submitting,
                                onClick = {
                                    submitting = true
                                    errorMsg = null
                                    infoMsg = null
                                    scope.launch {
                                        val res = withContext(Dispatchers.IO) {
                                            BanksalNativeBridge.confirmBillingOrder(ord.id, payerNote.trim())
                                        }
                                        res.onSuccess { applyOrderUpdate(it) }
                                            .onFailure { errorMsg = it.message }
                                        submitting = false
                                    }
                                },
                                colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text(if (submitting) "..." else str.billingConfirmPaid)
                            }
                            OutlinedButton(
                                enabled = !submitting,
                                onClick = { showCancelConfirm = true },
                                colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text(str.billingCancelTx)
                            }
                        }

                        safePaymentUri(ord.paymentLink)?.let { uri ->
                            OutlinedButton(
                                onClick = { context.startActivity(Intent(Intent.ACTION_VIEW, uri)) },
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Icon(Icons.Rounded.OpenInBrowser, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(6.dp))
                                Text(str.billingOpenPaymentPage)
                            }
                        }

                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                            if (!(isQrisManual && (ord.status == "pending" || ord.status == "awaiting_verification"))) {
                                OutlinedButton(
                                    onClick = {
                                        pollSeq += 1L
                                        if (!isOrderActive(ord)) {
                                            savePendingOrderId(null)
                                        }
                                        activeOrder = null
                                    },
                                    modifier = Modifier.weight(1f),
                                ) {
                                    Text(
                                        if (ord.status == "cancelled" || ord.status == "expired" || ord.status == "failed") {
                                            str.billingBack
                                        } else {
                                            str.billingChangeMethod
                                        },
                                    )
                                }
                            }
                            Button(
                                onClick = {
                                    scope.launch {
                                        val seq = ++pollSeq
                                        val res = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingOrder(ord.id) }
                                        res.onSuccess {
                                            applyOrderUpdate(it, expectedOrderId = ord.id, expectedSeq = seq)
                                        }.onFailure { errorMsg = it.message }
                                    }
                                },
                                modifier = Modifier.weight(1f),
                            ) {
                                Icon(Icons.Rounded.Refresh, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(6.dp))
                                Text(str.billingCheckStatus)
                            }
                        }
                    }

                    target != null -> {
                        val t = target!!
                        val isQrisManualSelected = selectedChannel == "qris_manual"
                        Text(formatIdr(t.amountIdr), color = c.accent, fontSize = 20.sp, fontWeight = FontWeight.ExtraBold)
                        Text(str.billingPaymentMethod, color = c.soft, fontSize = 12.sp)
                        if (channels.isEmpty()) {
                            Text(
                                channelsError ?: str.billingNoChannels,
                                color = MaterialTheme.colorScheme.error,
                                fontSize = 12.5.sp,
                            )
                            OutlinedButton(onClick = { loadData() }) {
                                Text(str.billingRetry)
                            }
                        } else {
                            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                channels.forEach { ch ->
                                    OutlinedButton(
                                        onClick = { selectedChannel = ch.code },
                                        modifier = Modifier.fillMaxWidth(),
                                        colors = ButtonDefaults.outlinedButtonColors(
                                            containerColor = if (selectedChannel == ch.code) c.accent.copy(alpha = 0.16f) else c.canvas,
                                            contentColor = c.ink,
                                        ),
                                    ) {
                                        Text(ch.name.ifBlank { ch.code })
                                    }
                                }
                            }
                        }
                        OutlinedTextField(
                            value = mobile,
                            onValueChange = { mobile = it },
                            label = {
                                Text(if (isQrisManualSelected) str.billingPhoneOptional else str.billingPhoneRequired)
                            },
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Phone),
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                        )
                        OutlinedTextField(
                            value = email,
                            onValueChange = { email = it },
                            label = { Text("Email") },
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                        )
                        if (selectedChannel == "ewallet/jenius") {
                            OutlinedTextField(
                                value = cashtag,
                                onValueChange = { cashtag = it },
                                label = { Text("Cashtag Jenius") },
                                modifier = Modifier.fillMaxWidth(),
                                singleLine = true,
                            )
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                            OutlinedButton(onClick = { target = null }, enabled = !submitting, modifier = Modifier.weight(1f)) {
                                Text(str.billingBack)
                            }
                            Button(
                                enabled = !submitting && selectedChannel.isNotBlank() && (isQrisManualSelected || mobile.isNotBlank()),
                                onClick = {
                                    submitting = true
                                    errorMsg = null
                                    scope.launch {
                                        val res = withContext(Dispatchers.IO) {
                                            BanksalNativeBridge.createBillingCheckout(
                                                kind = t.kind,
                                                channelCode = selectedChannel,
                                                mobile = mobile.trim().ifBlank { null },
                                                email = email.trim().ifBlank { null },
                                                tierSlug = t.tierSlug,
                                                billingPeriod = t.billingPeriod,
                                                amountIdr = t.amountIdr,
                                                cashtag = if (selectedChannel == "ewallet/jenius") cashtag.trim() else null,
                                            )
                                        }
                                        res.onSuccess { applyOrderUpdate(it) }
                                            .onFailure { err ->
                                                errorMsg = err.message
                                                // Bila server menolak karena masih ada order aktif, tarik ulang daftar order.
                                                val listRes = withContext(Dispatchers.IO) {
                                                    BanksalNativeBridge.getBillingOrders()
                                                }
                                                listRes.onSuccess { list ->
                                                    orders = list
                                                    val existing = list.firstOrNull { isOrderActive(it) }
                                                    if (existing != null && (err.message?.contains("aktif", ignoreCase = true) == true || err.message?.contains("active order", ignoreCase = true) == true)) {
                                                        target = null
                                                        applyOrderUpdate(existing)
                                                    }
                                                }
                                            }
                                        submitting = false
                                    }
                                },
                                colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                                modifier = Modifier.weight(1f),
                            ) {
                                Text(if (submitting) "..." else str.billingPayNow)
                            }
                        }
                    }

                    loading -> {
                        Box(modifier = Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                            CircularProgressIndicator(color = c.accent)
                        }
                    }

                    else -> {
                        val existingActive = orders.firstOrNull { isOrderActive(it) }
                        if (existingActive != null) {
                            Surface(
                                shape = RoundedCornerShape(14.dp),
                                color = c.accent.copy(alpha = 0.14f),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(
                                    modifier = Modifier.padding(14.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Text(str.billingActiveOrderBanner, color = c.ink, fontSize = 12.5.sp)
                                    Button(
                                        onClick = { applyOrderUpdate(existingActive) },
                                        colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                                        modifier = Modifier.fillMaxWidth(),
                                    ) {
                                        Text(str.billingViewActiveOrder)
                                    }
                                }
                            }
                        }

                        if (!plansPayload.billingEnabled) {
                            Text(str.billingDisabledMsg, color = c.soft, fontSize = 13.sp)
                        }
                        subPayload?.let { s ->
                            val statusText = when {
                                s.isOwner -> str.billingOwnerUnlimited
                                s.tierSource == "manual" -> str.billingAssignedByAdmin
                                s.inGrace -> "${str.billingGraceUntil} ${formatEpochDate(s.subscription?.graceUntil ?: 0L)}"
                                s.subscription?.status == "active" -> "${str.billingActiveUntil} ${formatEpochDate(s.subscription.currentPeriodEnd)}"
                                else -> s.tierName
                            }
                            Text("${str.billingCurrentTier}: ${s.tierName} · $statusText", color = c.soft, fontSize = 12.5.sp)
                        }

                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilterChip(
                                selected = !yearly,
                                onClick = { yearly = false },
                                label = { Text(str.billingMonthly) },
                            )
                            FilterChip(
                                selected = yearly,
                                onClick = { yearly = true },
                                label = { Text(str.billingYearly) },
                            )
                        }

                        val hasActiveOrder = existingActive != null
                        plansPayload.plans.forEach { plan ->
                            val price = if (yearly) plan.priceYearlyIdr else plan.priceMonthlyIdr
                            val rel = planRelation(plan, subPayload, plansPayload.plans)
                            val btnText = when (rel) {
                                "renew" -> str.billingRenewPlan
                                "upgrade" -> "${str.billingUpgradeTo} ${plan.name}"
                                "blocked_downgrade" -> str.billingDowngradeBlocked
                                else -> "${str.billingChoosePlan} · ${plan.name}"
                            }
                            Surface(
                                shape = RoundedCornerShape(14.dp),
                                color = c.canvas,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                                    Text(plan.name, color = c.ink, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                                    Text(if (price > 0L) formatIdr(price) else "-", color = c.accent, fontSize = 18.sp, fontWeight = FontWeight.ExtraBold)
                                    if (plan.description.isNotBlank()) {
                                        Text(plan.description, color = c.soft, fontSize = 12.sp)
                                    }
                                    val vault = if (plan.vaultUnlimited) "Unlimited" else "${plan.vaultQuotaGb} GB"
                                    Text("Vault $vault · BYO R2: ${if (plan.byoEnabled) "ON" else "OFF"} · Offline: ${if (plan.canDownload) "ON" else "OFF"}", color = c.soft, fontSize = 12.sp)
                                    Button(
                                        enabled = plansPayload.billingEnabled && price > 0L && !hasActiveOrder && rel != "blocked_downgrade",
                                        onClick = {
                                            target = MobileCheckoutTarget(
                                                kind = "subscription",
                                                title = "${plan.name} (${if (yearly) str.billingYearly else str.billingMonthly})",
                                                tierSlug = plan.slug,
                                                billingPeriod = if (yearly) "yearly" else "monthly",
                                                amountIdr = price,
                                            )
                                        },
                                        colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                                        modifier = Modifier.fillMaxWidth(),
                                    ) {
                                        Text(btnText)
                                    }
                                }
                            }
                        }

                        HorizontalDivider(color = c.border)
                        Text(str.billingDonationTitle, color = c.ink, fontWeight = FontWeight.Bold)
                        OutlinedTextField(
                            value = donationText,
                            onValueChange = { donationText = it.filter { ch -> ch.isDigit() } },
                            label = { Text("Nominal (IDR)") },
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                        )
                        OutlinedButton(
                            enabled = plansPayload.billingEnabled && !hasActiveOrder,
                            onClick = {
                                val amt = donationText.toLongOrNull() ?: 0L
                                if (amt < plansPayload.donationMinIdr || amt > plansPayload.donationMaxIdr) {
                                    errorMsg = "${formatIdr(plansPayload.donationMinIdr)} - ${formatIdr(plansPayload.donationMaxIdr)}"
                                } else {
                                    errorMsg = null
                                    target = MobileCheckoutTarget(
                                        kind = "donation",
                                        title = if (isEn) "Voluntary Donation" else "Donatur Sukarela",
                                        billingPeriod = "once",
                                        amountIdr = amt,
                                    )
                                }
                            },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Icon(Icons.Rounded.Favorite, contentDescription = null, modifier = Modifier.size(16.dp))
                            Spacer(Modifier.width(6.dp))
                            Text(str.billingSendDonation)
                        }
                    }
                }
            }
        }
    }
}
