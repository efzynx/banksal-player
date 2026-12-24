package id.banksal.player.ui.screens

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Favorite
import androidx.compose.material.icons.rounded.OpenInBrowser
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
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
import id.banksal.player.ui.theme.BanksalTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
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
    var channelsError by remember { mutableStateOf<String?>(null) }
    var plansPayload by remember { mutableStateOf(BillingPlansPayload()) }
    var channels by remember { mutableStateOf<List<BillingChannel>>(emptyList()) }
    var subPayload by remember { mutableStateOf<BillingSubscriptionPayload?>(null) }

    var yearly by remember { mutableStateOf(false) }
    var donationText by remember { mutableStateOf("50000") }
    var target by remember { mutableStateOf<MobileCheckoutTarget?>(null) }
    var selectedChannel by remember { mutableStateOf("") }
    var mobile by remember { mutableStateOf("") }
    var email by remember { mutableStateOf(initialEmail) }
    var cashtag by remember { mutableStateOf("") }
    var submitting by remember { mutableStateOf(false) }
    var activeOrder by remember { mutableStateOf<BillingOrder?>(null) }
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
        when (updated.status) {
            "pending" -> savePendingOrderId(updated.id)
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
        channelsError = null
        scope.launch {
            val plansRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingPlans() }
            val chRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingChannels() }
            val subRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingSubscription() }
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
                channelsError = err.message ?: if (isEn) "Failed to load payment methods." else "Gagal memuat metode pembayaran."
            }
            subRes.onSuccess { subPayload = it }

            // Pulihkan order pending yang tersimpan untuk akun ini bila ada.
            val savedOrderId = prefs.getString(pendingKey, null)
            if (!savedOrderId.isNullOrBlank() && activeOrder == null) {
                val ordRes = withContext(Dispatchers.IO) { BanksalNativeBridge.getBillingOrder(savedOrderId) }
                ordRes.onSuccess { restored ->
                    applyOrderUpdate(restored)
                }.onFailure {
                    savePendingOrderId(null)
                }
            }
            loading = false
        }
    }

    LaunchedEffect(accountId) { loadData() }

    // Countdown + polling hemat rate-limit (15s 2 menit pertama, lalu 60s).
    LaunchedEffect(activeOrder?.id, activeOrder?.status) {
        val ord = activeOrder ?: return@LaunchedEffect
        if (ord.status != "pending") return@LaunchedEffect
        val createdMs = ord.createdAt * 1000L
        var elapsedTicks = 0
        while (activeOrder?.id == ord.id && activeOrder?.status == "pending") {
            delay(1000L)
            nowMs = System.currentTimeMillis()
            elapsedTicks++
            val ageSec = (nowMs - createdMs) / 1000L
            val interval = if (ageSec < 120L) 15 else 60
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
                            activeOrder?.status == "paid" -> if (isEn) "Payment Successful" else "Pembayaran Berhasil"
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
                                if (isEn) "Payment verified!" else "Pembayaran terverifikasi!",
                                color = c.ink,
                                fontSize = 17.sp,
                                fontWeight = FontWeight.Bold,
                            )
                            Text("${if (isEn) "Amount" else "Nominal"}: ${formatIdr(ord.amountIdr)}", color = c.ink)
                            Text("ID: ${ord.mayarTransactionId.ifBlank { ord.id }}", color = c.soft, fontSize = 12.sp)
                            if (ord.kind == "subscription") {
                                Text(
                                    "${if (isEn) "Active" else "Aktif"}: ${formatEpochDate(ord.periodStart)} — ${formatEpochDate(ord.periodEnd)}",
                                    color = c.soft,
                                    fontSize = 12.5.sp,
                                )
                            }
                            Button(
                                onClick = onDismiss,
                                colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                            ) {
                                Text(if (isEn) "Done" else "Selesai")
                            }
                        }
                    }

                    ord != null -> {
                        val expMs = if (ord.instrumentExpiresAt > 0L) ord.instrumentExpiresAt else ord.invoiceExpiresAt
                        val remSec = ((expMs - nowMs) / 1000L).coerceAtLeast(0L)
                        Text("${if (isEn) "Total" else "Total"}: ${formatIdr(ord.amountIdr)}", color = c.ink, fontWeight = FontWeight.Bold)
                        Text("${ord.channelCode.uppercase(Locale.ROOT)} · ${if (isEn) "Status" else "Status"}: ${ord.status}", color = c.soft, fontSize = 12.5.sp)
                        if (expMs > 0L && ord.status == "pending") {
                            val h = remSec / 3600
                            val m = (remSec % 3600) / 60
                            val s = remSec % 60
                            Text(
                                "${if (isEn) "Expires in" else "Batas waktu"}: %02d:%02d:%02d".format(h, m, s),
                                color = c.accent,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }

                        val inst = ord.instrument
                        if (inst != null) {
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
                                    Text(if (isEn) "QRIS Payload:" else "Payload QRIS:", color = c.soft, fontSize = 12.sp)
                                    Text(inst.qrString.take(120), color = c.ink, fontSize = 11.sp)
                                    TextButton(onClick = { clipboard.setText(AnnotatedString(inst.qrString)) }) {
                                        Icon(Icons.Rounded.ContentCopy, contentDescription = null, modifier = Modifier.size(16.dp))
                                        Spacer(Modifier.width(6.dp))
                                        Text(if (isEn) "Copy QRIS" else "Salin QRIS")
                                    }
                                }
                                "ewallet" -> safePaymentUri(inst.actionUrl)?.let { uri ->
                                    Button(
                                        onClick = { context.startActivity(Intent(Intent.ACTION_VIEW, uri)) },
                                        colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                                    ) {
                                        Text(if (isEn) "Open E-Wallet App" else "Buka Aplikasi E-Wallet")
                                    }
                                }
                            }
                        } else {
                            Text(
                                if (isEn) "Direct instrument unavailable for this channel. Use the official Mayar link below."
                                else "Instrumen langsung tidak tersedia. Gunakan tautan pembayaran resmi Mayar di bawah.",
                                color = c.soft,
                                fontSize = 12.5.sp,
                            )
                        }

                        safePaymentUri(ord.paymentLink)?.let { uri ->
                            OutlinedButton(
                                onClick = { context.startActivity(Intent(Intent.ACTION_VIEW, uri)) },
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Icon(Icons.Rounded.OpenInBrowser, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(Modifier.width(6.dp))
                                Text(if (isEn) "Open Mayar Payment Page" else "Buka Halaman Pembayaran Mayar")
                            }
                        }

                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
                            OutlinedButton(
                                onClick = {
                                    pollSeq += 1L
                                    savePendingOrderId(null)
                                    activeOrder = null
                                },
                                modifier = Modifier.weight(1f),
                            ) {
                                Text(if (isEn) "Change Method" else "Ganti Metode")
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
                                Text(if (isEn) "Check Status" else "Cek Status")
                            }
                        }
                    }

                    target != null -> {
                        val t = target!!
                        Text("${formatIdr(t.amountIdr)}", color = c.accent, fontSize = 20.sp, fontWeight = FontWeight.ExtraBold)
                        Text(if (isEn) "Payment Method" else "Metode Pembayaran", color = c.soft, fontSize = 12.sp)
                        if (channels.isEmpty()) {
                            Text(
                                channelsError ?: if (isEn) "No active payment channels available." else "Belum ada metode pembayaran aktif.",
                                color = MaterialTheme.colorScheme.error,
                                fontSize = 12.5.sp,
                            )
                            OutlinedButton(onClick = { loadData() }) {
                                Text(if (isEn) "Retry" else "Coba Lagi")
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
                            label = { Text(if (isEn) "Phone / WhatsApp (required)" else "Nomor HP / WhatsApp (wajib)") },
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
                                Text(if (isEn) "Back" else "Kembali")
                            }
                            Button(
                                enabled = !submitting && selectedChannel.isNotBlank() && mobile.isNotBlank(),
                                onClick = {
                                    submitting = true
                                    errorMsg = null
                                    scope.launch {
                                        val res = withContext(Dispatchers.IO) {
                                            BanksalNativeBridge.createBillingCheckout(
                                                kind = t.kind,
                                                channelCode = selectedChannel,
                                                mobile = mobile.trim(),
                                                email = email.trim().ifBlank { null },
                                                tierSlug = t.tierSlug,
                                                billingPeriod = t.billingPeriod,
                                                amountIdr = t.amountIdr,
                                                cashtag = if (selectedChannel == "ewallet/jenius") cashtag.trim() else null,
                                            )
                                        }
                                        res.onSuccess { applyOrderUpdate(it) }
                                            .onFailure { errorMsg = it.message }
                                        submitting = false
                                    }
                                },
                                colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                                modifier = Modifier.weight(1f),
                            ) {
                                Text(if (submitting) "..." else if (isEn) "Pay Now" else "Lanjut Bayar")
                            }
                        }
                    }

                    loading -> {
                        Box(modifier = Modifier.fillMaxWidth().padding(32.dp), contentAlignment = Alignment.Center) {
                            CircularProgressIndicator(color = c.accent)
                        }
                    }

                    else -> {
                        if (!plansPayload.billingEnabled) {
                            Text(
                                if (isEn) "Payments are not enabled on this server yet."
                                else "Pembayaran Mayar V2 belum diaktifkan pada server ini.",
                                color = c.soft,
                                fontSize = 13.sp,
                            )
                        }
                        subPayload?.let { s ->
                            val statusText = when {
                                s.isOwner -> if (isEn) "Owner (unlimited)" else "Owner (tanpa batas)"
                                s.tierSource == "manual" -> if (isEn) "Assigned by admin" else "Ditetapkan admin"
                                s.inGrace -> if (isEn) "Grace period until ${formatEpochDate(s.subscription?.graceUntil ?: 0L)}" else "Masa tenggang s/d ${formatEpochDate(s.subscription?.graceUntil ?: 0L)}"
                                s.subscription?.status == "active" -> if (isEn) "Active until ${formatEpochDate(s.subscription.currentPeriodEnd)}" else "Aktif s/d ${formatEpochDate(s.subscription.currentPeriodEnd)}"
                                else -> s.tierName
                            }
                            Text("${if (isEn) "Current Tier" else "Tier Saat Ini"}: ${s.tierName} · $statusText", color = c.soft, fontSize = 12.5.sp)
                        }

                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            FilterChip(
                                selected = !yearly,
                                onClick = { yearly = false },
                                label = { Text(if (isEn) "Monthly" else "Bulanan") },
                            )
                            FilterChip(
                                selected = yearly,
                                onClick = { yearly = true },
                                label = { Text(if (isEn) "Yearly" else "Tahunan") },
                            )
                        }

                        plansPayload.plans.forEach { plan ->
                            val price = if (yearly) plan.priceYearlyIdr else plan.priceMonthlyIdr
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
                                        enabled = plansPayload.billingEnabled && price > 0L,
                                        onClick = {
                                            target = MobileCheckoutTarget(
                                                kind = "subscription",
                                                title = "${plan.name} (${if (yearly) if (isEn) "Yearly" else "Tahunan" else if (isEn) "Monthly" else "Bulanan"})",
                                                tierSlug = plan.slug,
                                                billingPeriod = if (yearly) "yearly" else "monthly",
                                                amountIdr = price,
                                            )
                                        },
                                        colors = ButtonDefaults.buttonColors(containerColor = c.accent, contentColor = c.onPrimary),
                                        modifier = Modifier.fillMaxWidth(),
                                    ) {
                                        Text(if (isEn) "Choose ${plan.name}" else "Pilih ${plan.name}")
                                    }
                                }
                            }
                        }

                        HorizontalDivider(color = c.border)
                        Text(if (isEn) "Voluntary Donation (One-Time)" else "Donatur Sukarela (Sekali Bayar)", color = c.ink, fontWeight = FontWeight.Bold)
                        OutlinedTextField(
                            value = donationText,
                            onValueChange = { donationText = it.filter { ch -> ch.isDigit() } },
                            label = { Text("Nominal (IDR)") },
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                        )
                        OutlinedButton(
                            enabled = plansPayload.billingEnabled,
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
                            Text(if (isEn) "Send Donation" else "Kirim Donasi")
                        }
                    }
                }
            }
        }
    }
}
