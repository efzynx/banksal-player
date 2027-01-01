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
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.HourglassTop
import androidx.compose.material.icons.rounded.OpenInBrowser
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Star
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
import androidx.compose.ui.text.style.TextOverflow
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
    val activePaid = (s.status == "active" && (s.currentPeriodEnd > nowSec || s.graceUntil > nowSec)) ||
        (s.status == "grace" && s.graceUntil > nowSec)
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

private sealed class SaveQrisResult {
    data object SavedGallery : SaveQrisResult()
    data class SavedAppFolder(val path: String) : SaveQrisResult()
    data object Failed : SaveQrisResult()
}

private fun saveQrisCardToDevice(
    context: Context,
    ord: BillingOrder,
    qrBmp: Bitmap,
    str: BanksalStrings,
): SaveQrisResult {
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
    return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        val resolver = context.contentResolver
        var insertedUri: Uri? = null
        try {
            val values = ContentValues().apply {
                put(MediaStore.Images.Media.DISPLAY_NAME, fileName)
                put(MediaStore.Images.Media.MIME_TYPE, "image/png")
                put(MediaStore.Images.Media.RELATIVE_PATH, "${Environment.DIRECTORY_PICTURES}/BANKSAL")
                put(MediaStore.Images.Media.IS_PENDING, 1)
            }
            val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                ?: return SaveQrisResult.Failed
            insertedUri = uri
            val compressed = resolver.openOutputStream(uri)?.use { out ->
                card.compress(Bitmap.CompressFormat.PNG, 100, out)
            } ?: false
            if (!compressed) {
                resolver.delete(uri, null, null)
                return SaveQrisResult.Failed
            }
            values.clear()
            values.put(MediaStore.Images.Media.IS_PENDING, 0)
            val updatedRows = resolver.update(uri, values, null, null)
            if (updatedRows <= 0) {
                resolver.delete(uri, null, null)
                return SaveQrisResult.Failed
            }
            SaveQrisResult.SavedGallery
        } catch (_: Throwable) {
            insertedUri?.let { runCatching { resolver.delete(it, null, null) } }
            SaveQrisResult.Failed
        }
    } else {
        try {
            val dir = context.getExternalFilesDir(Environment.DIRECTORY_PICTURES)
                ?: return SaveQrisResult.Failed
            if (!dir.exists() && !dir.mkdirs()) return SaveQrisResult.Failed
            val outFile = File(dir, fileName)
            val compressed = FileOutputStream(outFile).use { out ->
                card.compress(Bitmap.CompressFormat.PNG, 100, out)
            }
            if (!compressed) {
                runCatching { outFile.delete() }
                SaveQrisResult.Failed
            } else {
                SaveQrisResult.SavedAppFolder(outFile.absolutePath)
            }
        } catch (_: Throwable) {
            SaveQrisResult.Failed
        }
    }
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
    var subError by remember { mutableStateOf<String?>(null) }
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
    var accountGen by remember { mutableLongStateOf(0L) }
    var settledOrderIds by remember { mutableStateOf(setOf<String>()) }
    var nowMs by remember { mutableStateOf(System.currentTimeMillis()) }

    fun savePendingOrderId(id: String?, key: String = pendingKey) {
        if (id.isNullOrBlank()) {
            prefs.edit().remove(key).apply()
        } else {
            prefs.edit().putString(key, id).apply()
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
        expectedAccountGen: Long? = null,
        expectedOrderId: String? = null,
        expectedSeq: Long? = null,
        fromAction: Boolean = false,
        targetPendingKey: String = pendingKey,
    ) {
        if (expectedAccountGen != null && expectedAccountGen != accountGen) return
        if (expectedSeq != null && expectedSeq != pollSeq) return
        val cur = activeOrder
        if (expectedOrderId != null && cur?.id != expectedOrderId) return
        if (cur != null && cur.id == updated.id && cur.status == "paid" && updated.status != "paid") {
            return
        }
        val orderChanged = cur?.id != updated.id
        val statusChanged = cur?.status != updated.status
        pollSeq += 1L
        activeOrder = updated
        if (fromAction || orderChanged || statusChanged) {
            payerNote = updated.payerNote
            showCancelConfirm = false
        }
        upsertOrder(updated)
        when (updated.status) {
            "creating", "pending", "awaiting_verification" -> savePendingOrderId(updated.id, targetPendingKey)
            "paid" -> {
                savePendingOrderId(null, targetPendingKey)
                if (updated.id !in settledOrderIds) {
                    settledOrderIds = settledOrderIds + updated.id
                    onSettled()
                }
            }
            "expired", "failed", "cancelled" -> savePendingOrderId(null, targetPendingKey)
        }
    }

    fun loadData(opGen: Long = accountGen, opPendingKey: String = pendingKey) {
        loading = true
        errorMsg = null
        infoMsg = null
        channelsError = null
        subError = null
        scope.launch {
            val plansRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingPlans() }
            val chRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingChannels() }
            val subRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingSubscription() }
            val ordListRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingOrders() }
            if (opGen != accountGen) return@launch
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
            subRes.onSuccess {
                subPayload = it
                subError = null
            }.onFailure { err ->
                subPayload = null
                subError = err.message ?: str.billingByoStatusUnknown
            }
            ordListRes.onSuccess { orders = it }

            // Pulihkan order pending / awaiting_verification tersimpan untuk akun ini bila ada.
            val savedOrderId = prefs.getString(opPendingKey, null)
            if (!savedOrderId.isNullOrBlank() && activeOrder == null) {
                val ordRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingOrder(savedOrderId) }
                if (opGen != accountGen) return@launch
                ordRes.onSuccess { restored ->
                    if (isOrderActive(restored) || restored.status == "paid") {
                        applyOrderUpdate(restored, expectedAccountGen = opGen, targetPendingKey = opPendingKey)
                    } else {
                        savePendingOrderId(null, opPendingKey)
                    }
                }.onFailure {
                    savePendingOrderId(null, opPendingKey)
                }
            }
            loading = false
        }
    }

    LaunchedEffect(accountId) {
        accountGen += 1L
        pollSeq += 1L
        val opGen = accountGen
        plansPayload = BillingPlansPayload()
        channels = emptyList()
        subPayload = null
        orders = emptyList()
        target = null
        selectedChannel = ""
        mobile = ""
        email = initialEmail
        cashtag = ""
        payerNote = ""
        submitting = false
        showCancelConfirm = false
        activeOrder = null
        qrBitmap = null
        qrPayloadCached = ""
        settledOrderIds = emptySet()
        errorMsg = null
        infoMsg = null
        channelsError = null
        subError = null
        loadData(opGen = opGen, opPendingKey = pendingKey)
    }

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

    // Countdown + polling hemat rate-limit (creating: 5s; pending: 15s 2 menit pertama lalu 60s; awaiting_verification: 30s).
    LaunchedEffect(accountId, activeOrder?.id, activeOrder?.status) {
        val ord = activeOrder ?: return@LaunchedEffect
        if (!isOrderActive(ord)) return@LaunchedEffect
        val opGen = accountGen
        val opPendingKey = pendingKey
        val createdMs = ord.createdAt * 1000L
        var elapsedTicks = 0
        while (opGen == accountGen && activeOrder?.id == ord.id && activeOrder?.let { isOrderActive(it) } == true) {
            delay(1000L)
            nowMs = System.currentTimeMillis()
            elapsedTicks++
            val ageSec = (nowMs - createdMs) / 1000L
            val interval = when (activeOrder?.status) {
                "creating" -> 5
                "awaiting_verification" -> 30
                else -> if (ageSec < 120L) 15 else 60
            }
            if (elapsedTicks >= interval) {
                elapsedTicks = 0
                val seq = ++pollSeq
                val res = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingOrder(ord.id) }
                res.onSuccess { updated ->
                    applyOrderUpdate(
                        updated,
                        expectedAccountGen = opGen,
                        expectedOrderId = ord.id,
                        expectedSeq = seq,
                        fromAction = false,
                        targetPendingKey = opPendingKey,
                    )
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
                        val opGen = accountGen
                        val opPendingKey = pendingKey
                        val opSeq = ++pollSeq
                        submitting = true
                        errorMsg = null
                        scope.launch {
                            val res = withContext(Dispatchers.IO) { BanksalNativeBridge.cancelBillingOrder(orderId) }
                            if (opGen == accountGen && opSeq == pollSeq) {
                                res.onSuccess {
                                    applyOrderUpdate(
                                        it,
                                        expectedAccountGen = opGen,
                                        expectedOrderId = orderId,
                                        expectedSeq = opSeq,
                                        fromAction = true,
                                        targetPendingKey = opPendingKey,
                                    )
                                }.onFailure { errorMsg = it.message }
                                submitting = false
                                showCancelConfirm = false
                            }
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
        properties = DialogProperties(
            usePlatformDefaultWidth = false,
            decorFitsSystemWindows = false,
        ),
    ) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .imePadding()
                .padding(horizontal = 12.dp, vertical = 20.dp),
            contentAlignment = Alignment.Center,
        ) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.92f),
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
                            } else if (ord.kind == "byo_unlock") {
                                Text(
                                    str.billingByoBadge,
                                    color = c.vault,
                                    fontSize = 12.5.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                            }
                            Text(
                                if (ord.kind == "byo_unlock") str.billingByoPaidSubtitle else str.billingPaidSubtitle,
                                color = c.soft,
                                fontSize = 12.sp,
                            )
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

                        if (isQrisManual && (ord.status == "cancelled" || ord.status == "expired" || ord.status == "failed") && ord.lastError.isNotBlank()) {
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
                                                    val opGen = accountGen
                                                    scope.launch {
                                                        val saved = withContext(Dispatchers.IO) {
                                                            saveQrisCardToDevice(context, ord, bmp, str)
                                                        }
                                                        if (opGen != accountGen) return@launch
                                                        when (saved) {
                                                            is SaveQrisResult.SavedGallery -> {
                                                                infoMsg = str.billingQrisSaved
                                                            }
                                                            is SaveQrisResult.SavedAppFolder -> {
                                                                infoMsg = str.billingQrisSavedAppFolder(saved.path)
                                                            }
                                                            is SaveQrisResult.Failed -> {
                                                                errorMsg = str.billingQrisSaveFailed
                                                            }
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
                                    val opGen = accountGen
                                    val opPendingKey = pendingKey
                                    val opSeq = ++pollSeq
                                    submitting = true
                                    errorMsg = null
                                    infoMsg = null
                                    scope.launch {
                                        val res = withContext(Dispatchers.IO) {
                                            BanksalNativeBridge.confirmBillingOrder(ord.id, payerNote.trim())
                                        }
                                        if (opGen == accountGen && opSeq == pollSeq) {
                                            res.onSuccess {
                                                applyOrderUpdate(
                                                    it,
                                                    expectedAccountGen = opGen,
                                                    expectedOrderId = ord.id,
                                                    expectedSeq = opSeq,
                                                    fromAction = true,
                                                    targetPendingKey = opPendingKey,
                                                )
                                            }.onFailure { errorMsg = it.message }
                                            submitting = false
                                        }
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
                                        submitting = false
                                        if (!isOrderActive(ord)) {
                                            savePendingOrderId(null)
                                        }
                                        activeOrder = null
                                    },
                                    modifier = Modifier.weight(1f),
                                ) {
                                    Text(str.billingBack)
                                }
                            }
                            Button(
                                onClick = {
                                    val opGen = accountGen
                                    val opPendingKey = pendingKey
                                    scope.launch {
                                        val seq = ++pollSeq
                                        val res = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingOrder(ord.id) }
                                        res.onSuccess {
                                            applyOrderUpdate(
                                                it,
                                                expectedAccountGen = opGen,
                                                expectedOrderId = ord.id,
                                                expectedSeq = seq,
                                                fromAction = false,
                                                targetPendingKey = opPendingKey,
                                            )
                                        }.onFailure {
                                            if (opGen == accountGen && seq == pollSeq) {
                                                errorMsg = it.message
                                            }
                                        }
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
                                    val opGen = accountGen
                                    val opPendingKey = pendingKey
                                    val opSeq = ++pollSeq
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
                                        if (opGen != accountGen) return@launch
                                        res.onSuccess {
                                            applyOrderUpdate(
                                                it,
                                                expectedAccountGen = opGen,
                                                fromAction = true,
                                                targetPendingKey = opPendingKey,
                                            )
                                        }.onFailure { err ->
                                            if (opSeq == pollSeq) {
                                                errorMsg = err.message
                                            }
                                            // Bila server menolak karena masih ada order aktif, tarik ulang daftar order.
                                            val listRes = withContext(Dispatchers.IO) {
                                                BanksalNativeBridge.getBillingOrders()
                                            }
                                            if (opGen != accountGen) return@onFailure
                                            listRes.onSuccess { list ->
                                                orders = list
                                                val existing = list.firstOrNull { isOrderActive(it) }
                                                if (existing != null && (err.message?.contains("aktif", ignoreCase = true) == true || err.message?.contains("active order", ignoreCase = true) == true)) {
                                                    target = null
                                                    applyOrderUpdate(
                                                        existing,
                                                        expectedAccountGen = opGen,
                                                        fromAction = true,
                                                        targetPendingKey = opPendingKey,
                                                    )
                                                }
                                            }
                                        }
                                        if (opGen == accountGen) {
                                            submitting = false
                                        }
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

                        val sortedPlans = remember(plansPayload.plans) {
                            plansPayload.plans.sortedWith(compareBy({ it.sortOrder }, { it.priceMonthlyIdr }))
                        }
                        val baseQuotaGb = remember(sortedPlans) {
                            sortedPlans.firstOrNull { !it.vaultUnlimited && it.vaultQuotaGb > 0 }?.vaultQuotaGb
                        }
                        val maxYearlySavePct = remember(sortedPlans) {
                            sortedPlans.mapNotNull { pl ->
                                if (pl.priceMonthlyIdr > 0L && pl.priceYearlyIdr > 0L && pl.priceYearlyIdr < pl.priceMonthlyIdr * 12L) {
                                    (((pl.priceMonthlyIdr * 12L - pl.priceYearlyIdr) * 100L) / (pl.priceMonthlyIdr * 12L)).toInt()
                                } else null
                            }.maxOrNull() ?: 0
                        }
                        val recommendedSlug = remember(sortedPlans) {
                            if (sortedPlans.size >= 2) sortedPlans.last().slug else null
                        }

                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(
                                text = "BANKSAL MEMBERSHIP",
                                color = c.accent,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.ExtraBold,
                                letterSpacing = 1.sp,
                            )
                            Text(
                                text = if (isEn) {
                                    "Compare plans automatically from live tier settings."
                                } else {
                                    "Perbandingan fitur dihitung otomatis dari pengaturan paket."
                                },
                                color = c.soft,
                                fontSize = 12.sp,
                            )
                        }

                        Row(
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            FilterChip(
                                selected = !yearly,
                                onClick = { yearly = false },
                                label = { Text(str.billingMonthly) },
                            )
                            FilterChip(
                                selected = yearly,
                                onClick = { yearly = true },
                                label = {
                                    Text(
                                        if (maxYearlySavePct > 0) {
                                            if (isEn) "${str.billingYearly} · -$maxYearlySavePct%" else "${str.billingYearly} · Hemat $maxYearlySavePct%"
                                        } else {
                                            str.billingYearly
                                        },
                                    )
                                },
                            )
                        }

                        val hasActiveOrder = existingActive != null
                        sortedPlans.forEachIndexed { idx, plan ->
                            val prevPlan = if (idx > 0) sortedPlans[idx - 1] else null
                            val price = if (yearly) plan.priceYearlyIdr else plan.priceMonthlyIdr
                            val rel = planRelation(plan, subPayload, sortedPlans)
                            val isCurrent = rel == "renew"
                            val isRecommended = !isCurrent && recommendedSlug == plan.slug
                            val yearlySavePct = if (yearly && plan.priceMonthlyIdr > 0L && plan.priceYearlyIdr > 0L && plan.priceYearlyIdr < plan.priceMonthlyIdr * 12L) {
                                (((plan.priceMonthlyIdr * 12L - plan.priceYearlyIdr) * 100L) / (plan.priceMonthlyIdr * 12L)).toInt()
                            } else null
                            val storageBadge = when {
                                plan.vaultUnlimited -> "∞"
                                baseQuotaGb != null && idx > 0 && plan.vaultQuotaGb > baseQuotaGb -> {
                                    val ratio = plan.vaultQuotaGb.toDouble() / baseQuotaGb.toDouble()
                                    val mult = if (kotlin.math.abs(ratio - kotlin.math.round(ratio)) < 0.05) {
                                        "${kotlin.math.round(ratio).toInt()}×"
                                    } else {
                                        String.format(Locale.US, "%.1f×", ratio)
                                    }
                                    if (isEn) "$mult storage" else "$mult lipat"
                                }
                                else -> null
                            }
                            val btnText = when (rel) {
                                "renew" -> str.billingRenewPlan
                                "upgrade" -> "${str.billingUpgradeTo} ${plan.name}"
                                "blocked_downgrade" -> str.billingDowngradeBlocked
                                else -> "${str.billingChoosePlan} · ${plan.name}"
                            }
                            val vaultOk = plan.vaultUnlimited || plan.vaultQuotaGb > 0
                            val vaultLabel = when {
                                plan.vaultUnlimited -> if (isEn) "Unlimited Vault Storage" else "Penyimpanan Vault Tanpa Batas"
                                plan.vaultQuotaGb > 0 -> if (isEn) "${plan.vaultQuotaGb} GB Personal Vault" else "Vault Pribadi ${plan.vaultQuotaGb} GB"
                                else -> if (isEn) "Server Vault Storage" else "Penyimpanan Vault Server"
                            }
                            val dlLabel = when {
                                !plan.canDownload && plan.byoEnabled -> if (isEn) "Catalog Offline Download (Vault allowed)" else "Unduh Katalog Offline (Vault tetap bisa)"
                                isEn -> "Offline Download"
                                else -> "Unduh Offline"
                            }
                            val quotaRowLabel = when {
                                plan.exemptStreamQuota -> if (isEn) "Unlimited Daily Streaming" else "Streaming Harian Tanpa Batas"
                                plan.dailyTrackQuota > 0 -> if (isEn) "${plan.dailyTrackQuota} Tracks / Day (Global Catalog)" else "${plan.dailyTrackQuota} Lagu / Hari (Katalog Global)"
                                isEn -> "Standard Daily Quota (Global Catalog)"
                                else -> "Kuota Harian Standar (Katalog Global)"
                            }
                            val borderColor = when {
                                isCurrent -> c.vaultBorder
                                isRecommended -> c.accentBorder
                                else -> c.border
                            }

                            Surface(
                                shape = RoundedCornerShape(18.dp),
                                color = c.canvas,
                                border = BorderStroke(if (isCurrent || isRecommended) 1.5.dp else 1.dp, borderColor),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(
                                    modifier = Modifier.padding(16.dp),
                                    verticalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Row(
                                            verticalAlignment = Alignment.CenterVertically,
                                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            if (isRecommended) {
                                                Icon(
                                                    imageVector = Icons.Rounded.Star,
                                                    contentDescription = null,
                                                    tint = c.accent,
                                                    modifier = Modifier.size(18.dp),
                                                )
                                            }
                                            Text(plan.name, color = c.ink, fontSize = 18.sp, fontWeight = FontWeight.ExtraBold)
                                        }
                                        if (isCurrent || isRecommended) {
                                            Surface(
                                                shape = RoundedCornerShape(999.dp),
                                                color = if (isCurrent) c.vaultSoft else c.accentSoft,
                                                border = BorderStroke(1.dp, if (isCurrent) c.vaultBorder else c.accentBorder),
                                            ) {
                                                Text(
                                                    text = if (isCurrent) {
                                                        if (isEn) "ACTIVE PLAN" else "PAKET AKTIF"
                                                    } else {
                                                        if (isEn) "RECOMMENDED" else "DIREKOMENDASIKAN"
                                                    },
                                                    color = if (isCurrent) c.vault else c.accent,
                                                    fontSize = 9.5.sp,
                                                    fontWeight = FontWeight.ExtraBold,
                                                    modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
                                                )
                                            }
                                        }
                                    }

                                    if (plan.description.isNotBlank()) {
                                        Text(
                                            text = plan.description.trim(),
                                            color = c.soft,
                                            fontSize = 12.sp,
                                            lineHeight = 16.sp,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }

                                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                        Row(
                                            verticalAlignment = Alignment.Bottom,
                                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                                        ) {
                                            Text(
                                                text = if (price > 0L) formatIdr(price) else "-",
                                                color = if (isRecommended) c.accent else c.ink,
                                                fontSize = 24.sp,
                                                fontWeight = FontWeight.ExtraBold,
                                            )
                                            Text(
                                                text = if (yearly) {
                                                    if (isEn) "/ year" else "/ tahun"
                                                } else {
                                                    if (isEn) "/ month" else "/ bulan"
                                                },
                                                color = c.soft,
                                                fontSize = 12.sp,
                                                modifier = Modifier.padding(bottom = 3.dp),
                                            )
                                        }
                                        if (yearlySavePct != null) {
                                            Text(
                                                text = if (isEn) "Save $yearlySavePct% vs monthly" else "Hemat $yearlySavePct% dibanding bulanan",
                                                color = c.vault,
                                                fontSize = 11.sp,
                                                fontWeight = FontWeight.Bold,
                                            )
                                        }
                                    }

                                    HorizontalDivider(color = c.border)

                                    Column(verticalArrangement = Arrangement.spacedBy(7.dp)) {
                                        PlanBenefitRow(vaultOk, vaultLabel, storageBadge)
                                        PlanBenefitRow(
                                            plan.canStream,
                                            if (isEn) "Catalog Streaming Access" else "Akses Streaming Katalog",
                                            null,
                                        )
                                        PlanBenefitRow(plan.canDownload, dlLabel, null)
                                        PlanBenefitRow(
                                            plan.byoEnabled,
                                            if (isEn) "Bring Your Own R2 Storage" else "BYO R2 Storage Pribadi",
                                            null,
                                        )
                                        PlanBenefitRow(plan.canStream, quotaRowLabel, null)
                                    }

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
                                        colors = ButtonDefaults.buttonColors(
                                            containerColor = if (isCurrent) c.vault else c.accent,
                                            contentColor = c.onPrimary,
                                        ),
                                        modifier = Modifier.fillMaxWidth(),
                                    ) {
                                        Text(btnText, fontWeight = FontWeight.Bold)
                                    }
                                }
                            }
                        }

                        if (sortedPlans.size >= 2) {
                            Surface(
                                shape = RoundedCornerShape(16.dp),
                                color = c.canvas,
                                border = BorderStroke(1.dp, c.border),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(
                                    modifier = Modifier.padding(14.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Text(
                                        text = if (isEn) "Automatic Tier Comparison" else "Perbandingan Paket Otomatis",
                                        color = c.ink,
                                        fontSize = 13.5.sp,
                                        fontWeight = FontWeight.Bold,
                                    )
                                    Column(
                                        modifier = Modifier
                                            .fillMaxWidth()
                                            .horizontalScroll(rememberScrollState()),
                                        verticalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        Row(verticalAlignment = Alignment.CenterVertically) {
                                            Text(
                                                text = if (isEn) "FEATURE" else "FITUR",
                                                color = c.soft,
                                                fontSize = 10.5.sp,
                                                fontWeight = FontWeight.Bold,
                                                modifier = Modifier.width(126.dp),
                                            )
                                            sortedPlans.forEach { pl ->
                                                Text(
                                                    text = pl.name,
                                                    color = if (recommendedSlug == pl.slug) c.accent else c.ink,
                                                    fontSize = 11.5.sp,
                                                    fontWeight = FontWeight.ExtraBold,
                                                    modifier = Modifier.width(96.dp),
                                                )
                                            }
                                        }
                                        HorizontalDivider(color = c.border)
                                        PlanMatrixRow(
                                            label = if (isEn) "Vault" else "Vault",
                                            cells = sortedPlans.map { pl ->
                                                when {
                                                    pl.vaultUnlimited -> (if (isEn) "Unlimited" else "Tanpa batas") to true
                                                    pl.vaultQuotaGb <= 0 -> (if (pl.byoEnabled) "BYO" else "—") to pl.byoEnabled
                                                    baseQuotaGb != null && pl.vaultQuotaGb > baseQuotaGb -> {
                                                        val r = pl.vaultQuotaGb.toDouble() / baseQuotaGb.toDouble()
                                                        val m = if (kotlin.math.abs(r - kotlin.math.round(r)) < 0.05) "${kotlin.math.round(r).toInt()}×" else String.format(Locale.US, "%.1f×", r)
                                                        "${pl.vaultQuotaGb} GB ($m)" to true
                                                    }
                                                    else -> "${pl.vaultQuotaGb} GB" to false
                                                }
                                            },
                                        )
                                        PlanMatrixRow(
                                            label = if (isEn) "Offline" else "Offline",
                                            cells = sortedPlans.map { (if (it.canDownload) "✓" else "—") to it.canDownload },
                                        )
                                        PlanMatrixRow(
                                            label = "BYO R2",
                                            cells = sortedPlans.map { (if (it.byoEnabled) "✓" else "—") to it.byoEnabled },
                                        )
                                        PlanMatrixRow(
                                            label = if (isEn) "Quota" else "Kuota",
                                            cells = sortedPlans.map {
                                                when {
                                                    it.exemptStreamQuota -> (if (isEn) "Unlimited" else "Tanpa batas") to true
                                                    it.dailyTrackQuota > 0 -> (if (isEn) "${it.dailyTrackQuota} / day" else "${it.dailyTrackQuota} / hari") to false
                                                    else -> (if (isEn) "Standard" else "Standar") to false
                                                }
                                            },
                                        )
                                    }
                                }
                            }
                        }

                        val byoAddon = plansPayload.byoAddon
                        if (byoAddon != null && byoAddon.enabled && byoAddon.priceIdr > 0L) {
                            val subLoaded = subPayload != null
                            val byoPermanent = subPayload?.let { it.byoPermanent || it.isOwner || it.byoPurchased } == true
                            val byoViaTier = subLoaded && !byoPermanent && subPayload?.byoSource == "tier"
                            HorizontalDivider(color = c.border)
                            Surface(
                                shape = RoundedCornerShape(16.dp),
                                color = c.surface,
                                border = BorderStroke(1.dp, c.vault.copy(alpha = 0.45f)),
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Column(
                                    modifier = Modifier.padding(14.dp),
                                    verticalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Text(str.billingByoTitle, color = c.ink, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                                        Surface(
                                            shape = RoundedCornerShape(999.dp),
                                            color = c.vault.copy(alpha = 0.16f),
                                        ) {
                                            Text(
                                                str.billingByoBadge,
                                                color = c.vault,
                                                fontSize = 10.sp,
                                                fontWeight = FontWeight.Bold,
                                                modifier = Modifier.padding(horizontal = 8.dp, vertical = 3.dp),
                                            )
                                        }
                                    }
                                    Text(
                                        formatIdr(byoAddon.priceIdr),
                                        color = c.ink,
                                        fontSize = 20.sp,
                                        fontWeight = FontWeight.ExtraBold,
                                    )
                                    Text(
                                        when {
                                            !subLoaded -> subError ?: str.billingByoStatusUnknown
                                            byoPermanent -> str.billingByoPermanentHint
                                            byoViaTier -> str.billingByoTierHint
                                            else -> str.billingByoSubtitle
                                        },
                                        color = c.soft,
                                        fontSize = 12.sp,
                                    )
                                    if (!subLoaded) {
                                        OutlinedButton(
                                            enabled = !loading,
                                            onClick = { loadData() },
                                            modifier = Modifier.fillMaxWidth(),
                                        ) {
                                            Text(str.billingByoRetryStatus)
                                        }
                                    } else {
                                        Button(
                                            enabled = plansPayload.billingEnabled && !hasActiveOrder && !byoPermanent,
                                            onClick = {
                                                errorMsg = null
                                                target = MobileCheckoutTarget(
                                                    kind = "byo_unlock",
                                                    title = str.billingByoTitle,
                                                    billingPeriod = "once",
                                                    amountIdr = byoAddon.priceIdr,
                                                )
                                            },
                                            colors = ButtonDefaults.buttonColors(
                                                containerColor = c.accent,
                                                contentColor = c.onPrimary,
                                            ),
                                            modifier = Modifier.fillMaxWidth(),
                                        ) {
                                            Text(
                                                when {
                                                    byoPermanent -> str.billingByoUnlocked
                                                    byoViaTier -> "${str.billingByoKeepForever} — ${formatIdr(byoAddon.priceIdr)}"
                                                    else -> "${str.billingByoUnlock} — ${formatIdr(byoAddon.priceIdr)}"
                                                },
                                            )
                                        }
                                    }
                                }
                            }
                        }

                        HorizontalDivider(color = c.border)
                        Text(str.billingDonationTitle, color = c.ink, fontSize = 15.sp, fontWeight = FontWeight.Bold)
                        Row(
                            modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            listOf(20_000L, 50_000L, 100_000L, 250_000L).forEach { amt ->
                                val selectedAmt = donationText.toLongOrNull() == amt
                                FilterChip(
                                    selected = selectedAmt,
                                    onClick = { donationText = amt.toString() },
                                    label = { Text(formatIdr(amt), fontSize = 11.5.sp) },
                                )
                            }
                        }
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
}

@Composable
private fun PlanBenefitRow(included: Boolean, label: String, badge: String?) {
    val c = BanksalTheme.colors
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            modifier = Modifier
                .size(18.dp)
                .clip(RoundedCornerShape(999.dp))
                .background(if (included) c.vault.copy(alpha = 0.16f) else c.lowest),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = if (included) Icons.Rounded.Check else Icons.Rounded.Close,
                contentDescription = null,
                tint = if (included) c.vault else c.placeholder,
                modifier = Modifier.size(11.dp),
            )
        }
        Text(
            text = label,
            color = if (included) c.ink else c.placeholder,
            fontSize = 12.sp,
            fontWeight = if (included) FontWeight.Medium else FontWeight.Normal,
            modifier = Modifier.weight(1f),
        )
        if (!badge.isNullOrBlank()) {
            Surface(
                shape = RoundedCornerShape(999.dp),
                color = c.accentSoft,
                border = BorderStroke(1.dp, c.accentBorder),
            ) {
                Text(
                    text = badge,
                    color = c.accent,
                    fontSize = 9.5.sp,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier.padding(horizontal = 6.dp, vertical = 2.dp),
                )
            }
        }
    }
}

@Composable
private fun PlanMatrixRow(label: String, cells: List<Pair<String, Boolean>>) {
    val c = BanksalTheme.colors
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = label,
            color = c.soft,
            fontSize = 11.5.sp,
            modifier = Modifier.width(126.dp),
        )
        cells.forEach { (txt, hi) ->
            Text(
                text = txt,
                color = if (hi) c.vault else c.ink,
                fontSize = 11.5.sp,
                fontWeight = if (hi) FontWeight.Bold else FontWeight.Normal,
                modifier = Modifier.width(96.dp),
            )
        }
    }
}
