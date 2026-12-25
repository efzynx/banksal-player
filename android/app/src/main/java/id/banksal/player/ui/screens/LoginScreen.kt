package id.banksal.player.ui.screens

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material.icons.rounded.VisibilityOff
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import id.banksal.player.core.SavedAccount
import id.banksal.player.ui.ExpiredSessionInfo
import id.banksal.player.ui.components.BanksalCard
import id.banksal.player.ui.components.PillChip
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.theme.BanksalTheme

@Composable
fun LoginScreen(
    busy: Boolean,
    statusMessage: String?,
    statusIsError: Boolean = false,
    onLogin: (server: String, user: String, pass: String) -> Unit,
    onLoginToken: (server: String, token: String) -> Unit,
    canCancel: Boolean = false,
    onCancel: () -> Unit = {},
    resetBusy: Boolean = false,
    resetStep: String = "",
    resetInfo: String? = null,
    resetError: String? = null,
    onStartReset: () -> Unit = {},
    onRestartReset: () -> Unit = {},
    onCancelReset: () -> Unit = {},
    onRequestPasswordReset: (server: String, email: String) -> Unit = { _, _ -> },
    onConfirmPasswordReset: (server: String, email: String, code: String, newPassword: String) -> Unit = { _, _, _, _ -> },
    savedAccounts: List<SavedAccount> = emptyList(),
    expiredSession: ExpiredSessionInfo? = null,
    onSwitchAccount: (String) -> Unit = {},
    onRetryExpired: () -> Unit = {},
    onDismissExpired: () -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    var authMode by rememberSaveable { mutableStateOf("password") }
    var serverUrl by rememberSaveable { mutableStateOf("https://api.banksal.my.id") }
    var showCustomServer by rememberSaveable { mutableStateOf(false) }
    var username by rememberSaveable { mutableStateOf("") }
    var password by rememberSaveable { mutableStateOf("") }
    var token by rememberSaveable { mutableStateOf("") }
    var showSecret by rememberSaveable { mutableStateOf(false) }
    var resetEmail by rememberSaveable { mutableStateOf("") }
    var resetCode by rememberSaveable { mutableStateOf("") }
    var resetNewPw by rememberSaveable { mutableStateOf("") }
    var resetConfirmPw by rememberSaveable { mutableStateOf("") }
    var localResetError by rememberSaveable { mutableStateOf<String?>(null) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas)
            .systemBarsPadding()
            .imePadding()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 24.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        BanksalCard(
            modifier = Modifier.fillMaxWidth(),
            radius = 26.dp,
        ) {
            Column(
                modifier = Modifier.padding(22.dp),
                verticalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    if (canCancel) {
                        RoundIconButton(
                            icon = Icons.Rounded.Close,
                            contentDescription = str.closeDesc,
                            onClick = onCancel,
                            size = 34.dp,
                        )
                    }
                    BanksalDynamicLogo(
                        accent = c.accent,
                        modifier = Modifier.size(48.dp),
                    )
                    Column {
                        Text(
                            text = "BANKSAL",
                            color = c.ink,
                            fontSize = 21.sp,
                            fontWeight = FontWeight.ExtraBold,
                            letterSpacing = 1.4.sp,
                        )
                        Text(
                            text = str.loginSubtitle,
                            color = c.soft,
                            fontSize = 12.sp,
                        )
                    }
                }

                if (expiredSession != null) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(16.dp))
                            .background(c.accent.copy(alpha = 0.12f))
                            .border(1.dp, c.accent.copy(alpha = 0.4f), RoundedCornerShape(16.dp))
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            Icon(
                                imageVector = Icons.Rounded.WarningAmber,
                                contentDescription = null,
                                tint = c.accent,
                                modifier = Modifier.size(18.dp),
                            )
                            Text(
                                text = if (str.isIndonesian) {
                                    "Sesi berakhir · @${expiredSession.username}"
                                } else {
                                    "Session expired · @${expiredSession.username}"
                                },
                                color = c.ink,
                                fontSize = 13.5.sp,
                                fontWeight = FontWeight.Bold,
                            )
                        }
                        Text(
                            text = expiredSession.message,
                            color = c.soft,
                            fontSize = 12.sp,
                            lineHeight = 16.sp,
                        )
                    }

                    if (savedAccounts.isNotEmpty()) {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Text(
                                text = if (str.isIndonesian) "Beralih ke akun tersimpan" else "Switch to a saved account",
                                color = c.soft,
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                            savedAccounts.forEach { acct ->
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .clip(RoundedCornerShape(14.dp))
                                        .background(c.lowest)
                                        .border(1.dp, c.borderSolid, RoundedCornerShape(14.dp))
                                        .clickable { onSwitchAccount(acct.id) }
                                        .padding(horizontal = 12.dp, vertical = 10.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                                ) {
                                    Box(
                                        modifier = Modifier
                                            .size(34.dp)
                                            .clip(CircleShape)
                                            .background(c.accent.copy(alpha = 0.16f)),
                                        contentAlignment = Alignment.Center,
                                    ) {
                                        Text(
                                            text = acct.username.take(2).uppercase().ifEmpty { "BS" },
                                            color = c.accent,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.ExtraBold,
                                        )
                                    }
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = "@${acct.username}",
                                            color = c.ink,
                                            fontSize = 13.5.sp,
                                            fontWeight = FontWeight.Bold,
                                        )
                                        Text(
                                            text = acct.tier.uppercase(),
                                            color = c.soft,
                                            fontSize = 10.5.sp,
                                            fontWeight = FontWeight.SemiBold,
                                        )
                                    }
                                    Box(
                                        modifier = Modifier
                                            .clip(RoundedCornerShape(10.dp))
                                            .background(c.primary)
                                            .padding(horizontal = 12.dp, vertical = 6.dp),
                                    ) {
                                        Text(
                                            text = if (str.isIndonesian) "Pakai" else "Use",
                                            color = c.onPrimary,
                                            fontSize = 12.sp,
                                            fontWeight = FontWeight.Bold,
                                        )
                                    }
                                }
                            }
                        }
                    }

                    Button(
                        onClick = {
                            serverUrl = expiredSession.serverUrl.ifBlank { serverUrl }
                            username = expiredSession.username
                            password = ""
                            authMode = "password"
                            onRetryExpired()
                        },
                        shape = RoundedCornerShape(14.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = c.primary,
                            contentColor = c.onPrimary,
                        ),
                        modifier = Modifier.fillMaxWidth().height(48.dp),
                    ) {
                        Text(
                            text = if (str.isIndonesian) {
                                "Masuk lagi sebagai @${expiredSession.username}"
                            } else {
                                "Sign in again as @${expiredSession.username}"
                            },
                            fontWeight = FontWeight.Bold,
                            fontSize = 13.5.sp,
                        )
                    }

                    Box(
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(44.dp)
                            .clip(RoundedCornerShape(14.dp))
                            .border(1.dp, c.borderSolid, RoundedCornerShape(14.dp))
                            .clickable {
                                username = ""
                                password = ""
                                token = ""
                                authMode = "password"
                                onDismissExpired()
                            },
                        contentAlignment = Alignment.Center,
                    ) {
                        Text(
                            text = if (str.isIndonesian) "Masuk dengan akun lain" else "Sign in with another account",
                            color = c.soft,
                            fontSize = 13.sp,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                } else if (resetStep == "request" || resetStep == "confirm") {
                    Text(
                        text = str.resetPasswordTitle,
                        color = c.ink,
                        fontSize = 16.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    if (showCustomServer) {
                        LoginField(
                            value = serverUrl,
                            onValueChange = { serverUrl = it },
                            label = str.loginServerUrl,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    LoginField(
                        value = resetEmail,
                        onValueChange = { resetEmail = it; localResetError = null },
                        label = str.profileEmailLabel,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
                        modifier = Modifier.fillMaxWidth(),
                    )
                    if (resetStep == "confirm") {
                        if (!resetInfo.isNullOrBlank()) {
                            Text(text = resetInfo, color = c.accent, fontSize = 12.sp)
                        }
                        LoginField(
                            value = resetCode,
                            onValueChange = { if (it.length <= 6) { resetCode = it; localResetError = null } },
                            label = str.otpCodePlaceholder,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        LoginField(
                            value = resetNewPw,
                            onValueChange = { resetNewPw = it; localResetError = null },
                            label = str.passwordNewLabel,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                            visualTransformation = PasswordVisualTransformation(),
                            modifier = Modifier.fillMaxWidth(),
                        )
                        LoginField(
                            value = resetConfirmPw,
                            onValueChange = { resetConfirmPw = it; localResetError = null },
                            label = str.passwordConfirmLabel,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                            visualTransformation = PasswordVisualTransformation(),
                            modifier = Modifier.fillMaxWidth(),
                        )
                    }
                    val shownErr = localResetError ?: resetError
                    if (!shownErr.isNullOrBlank()) {
                        Text(text = shownErr, color = c.error, fontSize = 12.sp)
                    }
                    Button(
                        onClick = {
                            if (resetStep == "confirm") {
                                if (resetNewPw != resetConfirmPw) {
                                    localResetError = str.passwordMismatchMsg
                                } else {
                                    onConfirmPasswordReset(serverUrl, resetEmail, resetCode, resetNewPw)
                                }
                            } else {
                                onRequestPasswordReset(serverUrl, resetEmail)
                            }
                        },
                        enabled = !resetBusy,
                        shape = RoundedCornerShape(14.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = c.primary,
                            contentColor = c.onPrimary,
                        ),
                        modifier = Modifier.fillMaxWidth().height(48.dp),
                    ) {
                        Text(
                            text = if (resetBusy) str.credentialsUpdating else if (resetStep == "confirm") str.resetConfirmBtn else str.resetSendCodeBtn,
                            fontWeight = FontWeight.Bold,
                            fontSize = 14.sp,
                        )
                    }
                    if (resetStep == "confirm") {
                        Text(
                            text = str.emailResendCodeBtn,
                            color = if (resetBusy) c.placeholder else c.accent,
                            fontSize = 12.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier
                                .align(Alignment.CenterHorizontally)
                                .clickable(enabled = !resetBusy) {
                                    resetCode = ""
                                    localResetError = null
                                    onRequestPasswordReset(serverUrl, resetEmail)
                                },
                        )
                    }
                    Text(
                        text = str.resetBackToLoginBtn,
                        color = c.soft,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier
                            .align(Alignment.CenterHorizontally)
                            .clickable {
                                resetCode = ""
                                resetNewPw = ""
                                resetConfirmPw = ""
                                localResetError = null
                                onCancelReset()
                            },
                    )
                } else {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    PillChip(
                        label = str.loginPasswordTab,
                        active = authMode == "password",
                        onClick = { authMode = "password" },
                        modifier = Modifier.weight(1f),
                    )
                    PillChip(
                        label = str.loginTokenTab,
                        active = authMode == "token",
                        onClick = { authMode = "token" },
                        modifier = Modifier.weight(1f),
                    )
                }

                if (showCustomServer) {
                    LoginField(
                        value = serverUrl,
                        onValueChange = { serverUrl = it },
                        label = str.loginServerUrl,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                if (authMode == "password") {
                    LoginField(
                        value = username,
                        onValueChange = { username = it },
                        label = str.loginUsername,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    LoginField(
                        value = password,
                        onValueChange = { password = it },
                        label = str.loginPassword,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                        visualTransformation = if (showSecret) VisualTransformation.None else PasswordVisualTransformation(),
                        trailingIcon = {
                            Box(
                                modifier = Modifier
                                    .size(32.dp)
                                    .clip(CircleShape)
                                    .clickable { showSecret = !showSecret },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = if (showSecret) Icons.Rounded.VisibilityOff else Icons.Rounded.Visibility,
                                    contentDescription = null,
                                    tint = c.accent,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Button(
                        onClick = { onLogin(serverUrl, username, password) },
                        enabled = !busy,
                        shape = RoundedCornerShape(14.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = c.primary,
                            contentColor = c.onPrimary,
                        ),
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(48.dp),
                    ) {
                        Text(
                            text = if (busy) str.loginConnecting else str.loginSubmit,
                            fontWeight = FontWeight.Bold,
                            fontSize = 14.sp,
                        )
                    }
                } else {
                    LoginField(
                        value = token,
                        onValueChange = { token = it },
                        label = str.loginTokenLabel,
                        visualTransformation = if (showSecret) VisualTransformation.None else PasswordVisualTransformation(),
                        trailingIcon = {
                            Box(
                                modifier = Modifier
                                    .size(32.dp)
                                    .clip(CircleShape)
                                    .clickable { showSecret = !showSecret },
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    imageVector = if (showSecret) Icons.Rounded.VisibilityOff else Icons.Rounded.Visibility,
                                    contentDescription = null,
                                    tint = c.accent,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                        },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Text(
                        text = str.loginTokenHint,
                        color = c.placeholder,
                        fontSize = 11.sp,
                        lineHeight = 15.sp,
                    )
                    Button(
                        onClick = { onLoginToken(serverUrl, token) },
                        enabled = !busy,
                        shape = RoundedCornerShape(14.dp),
                        colors = ButtonDefaults.buttonColors(
                            containerColor = c.primary,
                            contentColor = c.onPrimary,
                        ),
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(48.dp),
                    ) {
                        Text(
                            text = if (busy) str.loginVerifyingToken else str.loginUseToken,
                            fontWeight = FontWeight.Bold,
                            fontSize = 14.sp,
                        )
                    }
                }

                if (resetStep.isEmpty() && authMode == "password") {
                    Text(
                        text = str.forgotPasswordLink,
                        color = c.accent,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier
                            .align(Alignment.CenterHorizontally)
                            .clickable {
                                resetCode = ""
                                resetNewPw = ""
                                resetConfirmPw = ""
                                localResetError = null
                                onStartReset()
                            }
                            .padding(vertical = 2.dp),
                    )
                }
                }

                if (expiredSession == null) {
                    Text(
                        text = if (showCustomServer) {
                            if (str.isIndonesian) "Sembunyikan server kustom" else "Hide custom server"
                        } else {
                            if (str.isIndonesian) "Gunakan server kustom (self-hosted)" else "Use custom self-hosted server"
                        },
                        color = c.placeholder,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.SemiBold,
                        modifier = Modifier
                            .align(Alignment.CenterHorizontally)
                            .clickable { showCustomServer = !showCustomServer }
                            .padding(vertical = 2.dp),
                    )
                }

                if (!statusMessage.isNullOrBlank() && (expiredSession == null || statusMessage != expiredSession.message)) {
                    Text(
                        text = statusMessage,
                        color = if (statusIsError && expiredSession == null) c.error else c.soft,
                        fontSize = 12.sp,
                        lineHeight = 16.sp,
                    )
                }
            }
        }

        Spacer(Modifier.height(16.dp))
        Text(
            text = "Hi-Res Lossless · FLAC / ALAC · Bit-Perfect USB DAC",
            color = c.placeholder,
            fontSize = 11.sp,
        )
    }
}

@Composable
private fun BanksalDynamicLogo(
    accent: Color,
    modifier: Modifier = Modifier,
) {
    val bg = Color(0xFF1B1410)
    Canvas(modifier = modifier) {
        val sx = size.width / 200f
        val sy = size.height / 200f
        drawRoundRect(
            color = bg,
            cornerRadius = CornerRadius(46f * sx, 46f * sy),
        )
        fun mx(x: Float) = (17f + x * 0.72f) * sx
        fun my(y: Float) = (5f + y * 0.72f) * sy
        fun mr(r: Float) = r * 0.72f * sx

        // Tonearm stem
        drawRoundRect(
            color = accent,
            topLeft = Offset(mx(44f), my(26f)),
            size = Size(26f * 0.72f * sx, 208f * 0.72f * sy),
            cornerRadius = CornerRadius(mr(13f), mr(13f)),
        )
        drawCircle(color = bg, radius = mr(5f), center = Offset(mx(57f), my(40f)))

        // Upper vinyl disc
        val c1 = Offset(mx(124f), my(82f))
        drawCircle(color = accent, radius = mr(46f), center = c1)
        drawCircle(color = bg.copy(alpha = 0.30f), radius = mr(37f), center = c1, style = Stroke(width = mr(2f)))
        drawCircle(color = bg.copy(alpha = 0.30f), radius = mr(28f), center = c1, style = Stroke(width = mr(2f)))
        drawCircle(color = bg, radius = mr(16f), center = c1)
        drawCircle(color = accent, radius = mr(3f), center = c1)

        // Lower vinyl disc
        val c2 = Offset(mx(132f), my(180f))
        drawCircle(color = accent, radius = mr(54f), center = c2)
        drawCircle(color = bg.copy(alpha = 0.30f), radius = mr(45f), center = c2, style = Stroke(width = mr(2f)))
        drawCircle(color = bg.copy(alpha = 0.30f), radius = mr(36f), center = c2, style = Stroke(width = mr(2f)))
        drawCircle(color = bg, radius = mr(20f), center = c2)
        drawCircle(color = accent, radius = mr(3f), center = c2)
    }
}

@Composable
private fun LoginField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    trailingIcon: (@Composable () -> Unit)? = null,
) {
    val c = BanksalTheme.colors
    var focused by remember { mutableStateOf(false) }
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(
            text = label,
            color = if (focused) c.accent else c.soft,
            fontSize = 11.5.sp,
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(start = 2.dp),
        )
        BasicTextField(
            value = value,
            onValueChange = onValueChange,
            singleLine = true,
            textStyle = TextStyle(
                color = c.ink,
                fontSize = 14.sp,
                fontWeight = FontWeight.Medium,
            ),
            cursorBrush = SolidColor(c.accent),
            visualTransformation = visualTransformation,
            keyboardOptions = keyboardOptions,
            modifier = Modifier
                .fillMaxWidth()
                .onFocusChanged { focused = it.isFocused },
            decorationBox = { innerTextField ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(48.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(c.lowest)
                        .border(1.5.dp, if (focused) c.accent else c.borderSolid, RoundedCornerShape(14.dp))
                        .padding(horizontal = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(modifier = Modifier.weight(1f)) {
                        innerTextField()
                    }
                    if (trailingIcon != null) {
                        trailingIcon()
                    }
                }
            },
        )
    }
}
