package id.banksal.player

import android.Manifest
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbManager
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.provider.OpenableColumns
import android.view.KeyEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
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
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.automirrored.rounded.Logout
import androidx.compose.material.icons.automirrored.rounded.QueueMusic
import androidx.compose.material.icons.automirrored.rounded.VolumeUp
import androidx.compose.material.icons.rounded.BrightnessAuto
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.CloudUpload
import androidx.compose.material.icons.rounded.DarkMode
import androidx.compose.material.icons.rounded.KeyboardArrowDown
import androidx.compose.material.icons.rounded.KeyboardArrowUp
import androidx.compose.material.icons.rounded.LibraryMusic
import androidx.compose.material.icons.rounded.LightMode
import androidx.compose.material.icons.rounded.ManageAccounts
import androidx.compose.material.icons.rounded.OfflinePin
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.Home
import androidx.compose.material.icons.rounded.PersonAdd
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import coil.compose.AsyncImage
import id.banksal.player.core.AnnouncementDto
import id.banksal.player.core.AppUpdater
import id.banksal.player.core.BanksalNativeBridge
import id.banksal.player.core.OfflineMusicStorage
import id.banksal.player.core.UsbDacHotplugManager
import id.banksal.player.service.AnnouncementPollJobService
import androidx.compose.material.icons.automirrored.rounded.HelpOutline
import androidx.compose.material.icons.rounded.Notifications
import id.banksal.player.ui.components.AnnouncementBannerBar
import id.banksal.player.ui.components.AnnouncementsInboxDialog
import id.banksal.player.ui.components.CURRENT_ANDROID_GUIDE_VERSION
import id.banksal.player.ui.components.PageGuideDialog
import id.banksal.player.ui.components.WelcomeOnboardingDialog
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import id.banksal.player.ui.BrowseTab
import id.banksal.player.ui.CollectionsSubtab
import id.banksal.player.ui.DockTab
import id.banksal.player.ui.DownloadStage
import id.banksal.player.ui.MainUiState
import id.banksal.player.ui.MainViewModel
import id.banksal.player.ui.SettingsSubpage
import id.banksal.player.ui.components.AddToPlaylistDialog
import id.banksal.player.ui.components.CoverThumb
import id.banksal.player.ui.components.RoundIconButton
import id.banksal.player.ui.components.TierBadge
import id.banksal.player.ui.components.tierDisplayLabel
import id.banksal.player.ui.components.tierStyleFor
import id.banksal.player.ui.components.TrackMetadataDialog
import id.banksal.player.ui.screens.BrowseScreen
import id.banksal.player.ui.screens.CollectionsManagerScreen
import id.banksal.player.ui.screens.HomeScreen
import id.banksal.player.ui.screens.LoginScreen
import id.banksal.player.ui.screens.NowPlayingSheet
import id.banksal.player.ui.screens.OfflineScreen
import id.banksal.player.ui.screens.ProfileScreen
import id.banksal.player.ui.screens.VaultScreen
import id.banksal.player.ui.screens.SettingsScreen
import id.banksal.player.ui.theme.AvailableColorSchemes
import id.banksal.player.ui.theme.BanksalPlayerTheme
import id.banksal.player.ui.theme.BanksalTheme
import id.banksal.player.ui.theme.neuRaised
import id.banksal.player.ui.theme.neuRecessed
import java.io.File
import kotlinx.coroutines.delay

class MainActivity : ComponentActivity() {
    companion object {
        const val EXTRA_OPEN_NOW_PLAYING = "id.banksal.player.OPEN_NOW_PLAYING"
    }

    private val vm: MainViewModel by viewModels()
    private var playbackServiceBound = false
    private val openAnnouncementsRequest = mutableStateOf(false)
    private val taskServiceConn = object : ServiceConnection {
        override fun onServiceConnected(name: ComponentName?, service: IBinder?) {
            playbackServiceBound = true
        }

        override fun onServiceDisconnected(name: ComponentName?) {
            playbackServiceBound = false
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        AppUpdater.cleanupStaleFiles(applicationContext)
        AnnouncementPollJobService.schedule(applicationContext)
        try {
            bindService(
                Intent(this, id.banksal.player.service.BanksalPlaybackService::class.java),
                taskServiceConn,
                Context.BIND_AUTO_CREATE,
            )
        } catch (_: Throwable) {
        }
        if (intent?.getBooleanExtra(EXTRA_OPEN_NOW_PLAYING, false) == true) {
            vm.setNowPlayingOpen(true)
        }
        if (intent?.getBooleanExtra(AnnouncementPollJobService.EXTRA_OPEN_ANNOUNCEMENTS, false) == true) {
            openAnnouncementsRequest.value = true
        }
        setContent {
            val state by vm.ui.collectAsState()
            BanksalPlayerTheme(
                themeMode = state.settings.theme,
                colorScheme = state.settings.colorScheme,
                languageMode = state.settings.language,
                uiStyle = state.settings.uiStyle,
                appTheme = state.settings.appTheme,
            ) {
                SystemBarsSync()
                BanksalRootApp(
                    state = state,
                    vm = vm,
                    openAnnouncementsRequest = openAnnouncementsRequest.value,
                    onConsumeAnnouncementsRequest = { openAnnouncementsRequest.value = false },
                )
            }
        }
    }

    override fun onDestroy() {
        val st = vm.ui.value
        val shouldStopOnClose = st.settings.autoEjectDacOnClose ||
            !(st.settings.backgroundPlayback && st.player.snapshot.isPlaying)
        if (!isChangingConfigurations && shouldStopOnClose) {
            val t = Thread {
                try {
                    id.banksal.player.core.BanksalNativeBridge.ejectUsbDac()
                } catch (_: Throwable) {
                }
            }
            t.start()
            try {
                t.join(900)
            } catch (_: Throwable) {
            }
            id.banksal.player.service.BanksalPlaybackService.stop(applicationContext)
        }
        if (playbackServiceBound) {
            try {
                unbindService(taskServiceConn)
            } catch (_: Throwable) {
            }
            playbackServiceBound = false
        }
        super.onDestroy()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (intent.getBooleanExtra(EXTRA_OPEN_NOW_PLAYING, false)) {
            vm.setNowPlayingOpen(true)
        }
        if (intent.getBooleanExtra(AnnouncementPollJobService.EXTRA_OPEN_ANNOUNCEMENTS, false)) {
            openAnnouncementsRequest.value = true
        }
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent?): Boolean {
        val st = vm.ui.value
        val directActive = st.player.snapshot.directExclusiveActive || st.player.snapshot.bitPerfectActive
        if (directActive) {
            when (keyCode) {
                KeyEvent.KEYCODE_VOLUME_UP -> {
                    if (st.settings.bitPerfectAppVolume) {
                        vm.stepVolume(+0.05f)
                        return true
                    }
                }
                KeyEvent.KEYCODE_VOLUME_DOWN -> {
                    // Selalu izinkan Volume Down: bila terkunci 100%, otomatis buka kunci & turunkan ke level aman 45%
                    vm.stepVolume(-0.05f)
                    return true
                }
            }
        }
        return super.onKeyDown(keyCode, event)
    }
}

@Composable
private fun SystemBarsSync() {
    val view = LocalView.current
    val isDark = BanksalTheme.colors.isDark
    SideEffect {
        val window = (view.context as? ComponentActivity)?.window ?: return@SideEffect
        val ctrl = WindowInsetsControllerCompat(window, view)
        ctrl.isAppearanceLightStatusBars = !isDark
        ctrl.isAppearanceLightNavigationBars = !isDark
    }
}

@Composable
private fun ProfileAvatar(
    avatarPath: String?,
    initials: String,
    size: Dp,
    modifier: Modifier = Modifier,
    contentDescription: String? = null,
) {
    val c = BanksalTheme.colors
    Box(
        modifier = modifier
            .size(size)
            .clip(CircleShape)
            .background(c.accentSoft)
            .border(1.5.dp, c.accentBorder, CircleShape),
        contentAlignment = Alignment.Center,
    ) {
        if (!avatarPath.isNullOrBlank()) {
            AsyncImage(
                model = File(avatarPath),
                contentDescription = contentDescription,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .fillMaxSize()
                    .clip(CircleShape),
            )
        } else {
            Text(
                text = initials.ifBlank { "B" },
                color = c.accent,
                fontSize = if (size >= 64.dp) 22.sp else if (size >= 36.dp) 12.sp else 10.sp,
                fontWeight = FontWeight.ExtraBold,
            )
        }
    }
}

@OptIn(ExperimentalFoundationApi::class, ExperimentalMaterial3Api::class)
@Composable
private fun BanksalRootApp(
    state: MainUiState,
    vm: MainViewModel,
    openAnnouncementsRequest: Boolean = false,
    onConsumeAnnouncementsRequest: () -> Unit = {},
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val ctx = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    var batteryOptIgnored by remember { mutableStateOf(OfflineMusicStorage.isIgnoringBatteryOptimizations(ctx)) }
    var profileMenuOpen by remember { mutableStateOf(false) }
    var colorSchemeMenuOpen by remember { mutableStateOf(false) }
    var announcementsOpen by remember { mutableStateOf(false) }
    var activeGuidePage by remember { mutableStateOf<String?>(null) }
    var announcements by remember(state.account?.id) { mutableStateOf<List<AnnouncementDto>>(emptyList()) }
    val annScope = rememberCoroutineScope()
    val refreshAnnouncements = {
        if (state.account != null) {
            annScope.launch {
                val resp = withContext(Dispatchers.IO) {
                    BanksalNativeBridge.listAnnouncements("android").getOrNull()
                }
                if (resp != null) announcements = resp.announcements
            }
        }
    }
    LaunchedEffect(state.account?.id) {
        if (state.account != null) {
            val resp = withContext(Dispatchers.IO) {
                BanksalNativeBridge.listAnnouncements("android").getOrNull()
            }
            if (resp != null) announcements = resp.announcements
        }
    }
    LaunchedEffect(openAnnouncementsRequest) {
        if (openAnnouncementsRequest) {
            announcementsOpen = true
            refreshAnnouncements()
            onConsumeAnnouncementsRequest()
        }
    }
    LaunchedEffect(state.settings.autoCheckUpdates, state.settings.updateChannel) {
        if (!state.settings.autoCheckUpdates) return@LaunchedEffect
        val ch = state.settings.updateChannel
        val res = withContext(Dispatchers.IO) {
            BanksalNativeBridge.checkAppUpdate(ch, false, BuildConfig.VERSION_NAME).getOrNull()
        }
        if (res != null && res.status == "update_available") {
            val tag = res.release?.tagName
            if (!tag.isNullOrBlank() && tag != state.settings.skippedUpdateTag) {
                android.widget.Toast.makeText(
                    ctx,
                    if (str.isIndonesian) "Pembaruan tersedia: $tag" else "Update available: $tag",
                    android.widget.Toast.LENGTH_LONG,
                ).show()
            }
        }
    }
    var overlayStatus by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(state.statusMessage) {
        val msg = state.statusMessage
        if (msg.isNullOrBlank()) {
            overlayStatus = null
        } else {
            overlayStatus = msg
            delay(5000)
            if (overlayStatus == msg) {
                overlayStatus = null
                if (state.player.snapshot.lastError != msg) vm.clearStatus()
            }
        }
    }
    DisposableEffect(lifecycleOwner) {
        val obs = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) {
                batteryOptIgnored = OfflineMusicStorage.isIgnoringBatteryOptimizations(ctx)
            }
        }
        lifecycleOwner.lifecycle.addObserver(obs)
        onDispose { lifecycleOwner.lifecycle.removeObserver(obs) }
    }

    // ── USB Hotplug (ATTACHED / DETACHED / PERMISSION) & Route Callback ───
    DisposableEffect(ctx) {
        val usbReceiver = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                val action = intent?.action ?: return
                @Suppress("DEPRECATION")
                val dev = if (Build.VERSION.SDK_INT >= 33) {
                    intent.getParcelableExtra(UsbManager.EXTRA_DEVICE, UsbDevice::class.java)
                } else {
                    intent.getParcelableExtra(UsbManager.EXTRA_DEVICE)
                } ?: return
                when (action) {
                    UsbManager.ACTION_USB_DEVICE_ATTACHED -> vm.onUsbDeviceAttached(dev)
                    UsbManager.ACTION_USB_DEVICE_DETACHED -> vm.onUsbDeviceDetached(dev)
                    UsbDacHotplugManager.ACTION_USB_PERMISSION -> {
                        val granted = intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false)
                        vm.onUsbPermissionResult(dev, granted)
                    }
                }
            }
        }
        val filter = IntentFilter().apply {
            addAction(UsbManager.ACTION_USB_DEVICE_ATTACHED)
            addAction(UsbManager.ACTION_USB_DEVICE_DETACHED)
            addAction(UsbDacHotplugManager.ACTION_USB_PERMISSION)
        }
        try {
            if (Build.VERSION.SDK_INT >= 33) {
                ctx.registerReceiver(usbReceiver, filter, Context.RECEIVER_EXPORTED)
            } else {
                ctx.registerReceiver(usbReceiver, filter)
            }
        } catch (_: Throwable) {
        }

        val am = ctx.getSystemService(Context.AUDIO_SERVICE) as? AudioManager
        val devCallback = object : AudioDeviceCallback() {
            override fun onAudioDevicesAdded(addedDevices: Array<out AudioDeviceInfo>?) {
                vm.onAudioOutputRouteChanged()
            }

            override fun onAudioDevicesRemoved(removedDevices: Array<out AudioDeviceInfo>?) {
                vm.onAudioOutputRouteChanged()
            }
        }
        try {
            am?.registerAudioDeviceCallback(devCallback, Handler(Looper.getMainLooper()))
        } catch (_: Throwable) {
        }

        onDispose {
            try {
                ctx.unregisterReceiver(usbReceiver)
            } catch (_: Throwable) {
            }
            try {
                am?.unregisterAudioDeviceCallback(devCallback)
            } catch (_: Throwable) {
            }
        }
    }

    val folderPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocumentTree(),
    ) { uri ->
        if (uri != null) vm.onFolderPickedFromSaf(uri)
    }

    val vaultUploadPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenMultipleDocuments(),
    ) { uris ->
        if (uris.isNotEmpty()) vm.uploadVaultUris(uris)
    }

    val avatarPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) vm.uploadAvatarUri(uri)
    }

    val autoeqFilePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri != null) {
            try {
                val displayName = ctx.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                    if (c.moveToFirst()) c.getString(0) else null
                }?.removeSuffix(".txt")?.trim().orEmpty()
                val text = ctx.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }.orEmpty()
                if (text.isNotBlank()) {
                    vm.importAutoEqTxt(text, displayName)
                }
            } catch (_: Throwable) {
            }
        }
    }

    val audioPermLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) vm.scanLocalMusic()
    }

    val notifPermLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { _ -> }

    LaunchedEffect(state.loggedIn) {
        if (state.loggedIn && Build.VERSION.SDK_INT >= 33) {
            val hasNotif = ContextCompat.checkSelfPermission(
                ctx,
                Manifest.permission.POST_NOTIFICATIONS,
            ) == PackageManager.PERMISSION_GRANTED
            if (!hasNotif) {
                notifPermLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
            }
        }
    }

    fun requestAudioPermAndScan() {
        val perm = if (Build.VERSION.SDK_INT >= 33) {
            Manifest.permission.READ_MEDIA_AUDIO
        } else {
            Manifest.permission.READ_EXTERNAL_STORAGE
        }
        if (ContextCompat.checkSelfPermission(ctx, perm) == PackageManager.PERMISSION_GRANTED) {
            vm.scanLocalMusic()
        } else {
            audioPermLauncher.launch(perm)
        }
    }

    fun cycleThemeMode() {
        val nextTheme = when (state.settings.theme) {
            "dark" -> "light"
            "light" -> "system"
            else -> "dark"
        }
        vm.updateSettings { it.copy(theme = nextTheme) }
    }

    BackHandler(
        enabled = !state.addAccountOpen &&
            !state.nowPlayingOpen &&
            !state.profileOpen &&
            !state.vaultOpen &&
            !state.collectionsOpen &&
            state.detailSheet == null &&
            !(state.dockTab == DockTab.SETTINGS && state.settingsSubpage != SettingsSubpage.ROOT) &&
            state.settings.backgroundPlayback &&
            (state.player.snapshot.isPlaying || state.player.snapshot.isLoading),
    ) {
        (ctx as? ComponentActivity)?.moveTaskToBack(true)
    }

    BackHandler(
        enabled = state.addAccountOpen ||
            state.nowPlayingOpen ||
            state.profileOpen ||
            state.vaultOpen ||
            state.collectionsOpen ||
            state.detailSheet != null ||
            (state.dockTab == DockTab.SETTINGS && state.settingsSubpage != SettingsSubpage.ROOT),
    ) {
        when {
            state.addAccountOpen -> vm.setAddAccountOpen(false)
            state.nowPlayingOpen -> vm.setNowPlayingOpen(false)
            state.collectionsOpen && state.managedPlaylist != null -> vm.closeManagedPlaylist()
            state.collectionsOpen -> vm.setCollectionsOpen(false)
            state.vaultOpen -> vm.setVaultOpen(false)
            state.profileOpen -> vm.setProfileOpen(false)
            state.detailSheet != null -> vm.closeDetailSheet()
            state.dockTab == DockTab.SETTINGS && state.settingsSubpage != SettingsSubpage.ROOT ->
                vm.setSettingsSubpage(SettingsSubpage.ROOT)
        }
    }

    if (!state.initialized) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(c.canvas),
            contentAlignment = Alignment.Center,
        ) {
            CircularProgressIndicator(color = c.accent, strokeWidth = 2.5.dp)
        }
        return
    }

    if (!state.loggedIn || state.addAccountOpen) {
        LoginScreen(
            busy = state.busy,
            statusMessage = state.statusMessage,
            statusIsError = state.statusIsError,
            onLogin = vm::login,
            onLoginToken = vm::loginToken,
            canCancel = state.loggedIn && state.addAccountOpen,
            onCancel = { vm.setAddAccountOpen(false) },
            resetBusy = state.resetBusy,
            resetStep = state.resetStep,
            resetInfo = state.resetInfo,
            resetError = state.resetError,
            onStartReset = vm::startPasswordReset,
            onRestartReset = vm::restartPasswordReset,
            onCancelReset = vm::cancelPasswordReset,
            onRequestPasswordReset = vm::requestPasswordReset,
            onConfirmPasswordReset = { srv, em, code, pw ->
                vm.confirmPasswordReset(srv, em, code, pw, logoutOnSuccess = false)
            },
            savedAccounts = state.savedAccounts,
            expiredSession = state.expiredSessionInfo,
            onSwitchAccount = vm::switchAccount,
            onRetryExpired = vm::retryExpiredLogin,
            onDismissExpired = vm::dismissExpiredToOtherLogin,
        )
        return
    }

    val headerTitle = when (state.dockTab) {
        DockTab.HOME -> str.navHome
        DockTab.BROWSE -> str.navBrowse
        DockTab.OFFLINE -> str.navOffline
        DockTab.SETTINGS -> when (state.settingsSubpage) {
            SettingsSubpage.ROOT -> str.navSettings
            SettingsSubpage.AUDIO -> str.settingsAudioTitle
            SettingsSubpage.EQUALIZER -> "Equalizer & DSP Pro"
            SettingsSubpage.PIPELINE -> str.settingsPipelineTitle
            SettingsSubpage.LOCAL -> str.settingsLocalTitle
            SettingsSubpage.APPEARANCE -> str.settingsAppearanceTitle
            SettingsSubpage.PLAYBACK -> str.settingsPlaybackTitle
            SettingsSubpage.CRASH_REPORTS -> str.crashTitle
            SettingsSubpage.ABOUT -> str.settingsAboutTitle
        }
    }
    val activeDisplayName = state.profileUser?.display?.takeIf { it.isNotBlank() }
        ?: state.profileUser?.username?.takeIf { it.isNotBlank() }
        ?: state.account?.username?.takeIf { it.isNotBlank() }
        ?: "BANKSAL"
    val activeInitials = activeDisplayName.take(2).uppercase()
    val activeTier = state.userTier
    val headerSubtitle = when (state.dockTab) {
        DockTab.HOME -> state.account?.username?.takeIf { it.isNotBlank() } ?: activeDisplayName
        DockTab.BROWSE -> "${str.songsCount(state.visibleTracks.size)} · ${str.albumsCount(state.visibleAlbums.size)}"
        DockTab.OFFLINE -> str.savedTracksCount(state.offlineEntries.size)
        DockTab.SETTINGS -> "v${state.appVersion}"
    }
    val showHeaderTierBadge = state.account != null &&
        (state.dockTab == DockTab.HOME || state.dockTab == DockTab.SETTINGS)
    val showBackInHeader = state.dockTab == DockTab.SETTINGS && state.settingsSubpage != SettingsSubpage.ROOT

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(c.canvas),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding(),
        ) {
            // ── Top Bar ─────────────────────────────────────────────────────
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                if (showBackInHeader) {
                    RoundIconButton(
                        icon = Icons.AutoMirrored.Rounded.ArrowBack,
                        contentDescription = "Kembali",
                        onClick = { vm.setSettingsSubpage(SettingsSubpage.ROOT) },
                        size = 38.dp,
                    )
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = headerTitle,
                        color = c.ink,
                        fontSize = 23.sp,
                        fontWeight = FontWeight.ExtraBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Text(
                            text = headerSubtitle,
                            color = c.soft,
                            fontSize = 11.5.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f, fill = false),
                        )
                        if (showHeaderTierBadge) {
                            val headerTierName = state.profileUser?.tierName?.takeIf { it.isNotBlank() }
                                ?: state.vaultQuota.tierName
                            val headerTierColor = state.profileUser?.tierColor?.takeIf { it.isNotBlank() }
                                ?: state.vaultQuota.tierColor
                            TierBadge(
                                label = tierDisplayLabel(activeTier, str, headerTierName),
                                style = tierStyleFor(activeTier, headerTierColor),
                                compact = true,
                            )
                        }
                    }
                }
                // ── Quick Profile Switcher Overlay Button ────────────────────
                Box {
                    Box(
                        modifier = Modifier
                            .clip(CircleShape)
                            .clickable {
                                vm.refreshSavedAccounts()
                                profileMenuOpen = true
                            },
                    ) {
                        ProfileAvatar(
                            avatarPath = state.profileAvatarPath,
                            initials = activeInitials,
                            size = 38.dp,
                            contentDescription = if (str.isIndonesian) "Pilih Profil" else "Switch Profile",
                        )
                    }
                    DropdownMenu(
                        expanded = profileMenuOpen,
                        onDismissRequest = { profileMenuOpen = false },
                        containerColor = c.surface,
                        shape = RoundedCornerShape(16.dp),
                        border = BorderStroke(1.dp, c.borderSolid),
                        modifier = Modifier.widthIn(min = 248.dp, max = 280.dp),
                    ) {
                        var accountsExpanded by remember(profileMenuOpen, state.savedAccounts.size) {
                            mutableStateOf(state.savedAccounts.size <= 1)
                        }
                        val activeAcct = state.account
                        if (activeAcct != null) {
                            Row(
                                modifier = Modifier.padding(horizontal = 14.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                ProfileAvatar(
                                    avatarPath = state.profileAvatarPath,
                                    initials = activeInitials,
                                    size = 32.dp,
                                    contentDescription = activeDisplayName,
                                )
                                Column(
                                    modifier = Modifier.weight(1f),
                                    verticalArrangement = Arrangement.spacedBy(3.dp),
                                ) {
                                    Text(
                                        text = activeAcct.username.ifBlank { "BANKSAL" },
                                        color = c.ink,
                                        fontSize = 14.sp,
                                        fontWeight = FontWeight.ExtraBold,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                                    ) {
                                        val menuTierName = state.profileUser?.tierName?.takeIf { it.isNotBlank() }
                                            ?: state.vaultQuota.tierName
                                        val menuTierColor = state.profileUser?.tierColor?.takeIf { it.isNotBlank() }
                                            ?: state.vaultQuota.tierColor
                                        TierBadge(
                                            label = tierDisplayLabel(activeTier, str, menuTierName),
                                            style = tierStyleFor(activeTier, menuTierColor),
                                            compact = true,
                                        )
                                    }
                                }
                            }
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = if (str.isIndonesian) "Kelola Profil" else "Manage Profile",
                                        color = c.accent,
                                        fontWeight = FontWeight.Bold,
                                        fontSize = 13.sp,
                                    )
                                },
                                leadingIcon = {
                                    Icon(
                                        imageVector = Icons.Rounded.ManageAccounts,
                                        contentDescription = null,
                                        tint = c.accent,
                                        modifier = Modifier.size(19.dp),
                                    )
                                },
                                onClick = {
                                    profileMenuOpen = false
                                    vm.setProfileOpen(true)
                                },
                            )
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = str.vaultStorageTitle,
                                        color = c.vault,
                                        fontWeight = FontWeight.Bold,
                                        fontSize = 13.sp,
                                    )
                                },
                                leadingIcon = {
                                    Icon(
                                        imageVector = Icons.Rounded.CloudUpload,
                                        contentDescription = null,
                                        tint = c.vault,
                                        modifier = Modifier.size(19.dp),
                                    )
                                },
                                onClick = {
                                    profileMenuOpen = false
                                    vm.openVaultManager()
                                },
                            )
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = str.manageCollectionsTitle,
                                        color = c.accent,
                                        fontWeight = FontWeight.Bold,
                                        fontSize = 13.sp,
                                    )
                                },
                                leadingIcon = {
                                    Icon(
                                        imageVector = Icons.AutoMirrored.Rounded.QueueMusic,
                                        contentDescription = null,
                                        tint = c.accent,
                                        modifier = Modifier.size(19.dp),
                                    )
                                },
                                onClick = {
                                    profileMenuOpen = false
                                    vm.openCollectionsManager()
                                },
                            )
                            HorizontalDivider(color = c.border)
                        }

                        if (state.savedAccounts.isNotEmpty()) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { accountsExpanded = !accountsExpanded }
                                    .padding(horizontal = 14.dp, vertical = 8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.SpaceBetween,
                            ) {
                                Text(
                                    text = if (str.isIndonesian) {
                                        "AKUN TERSEDIA (${state.savedAccounts.size})"
                                    } else {
                                        "ACCOUNTS (${state.savedAccounts.size})"
                                    },
                                    color = c.placeholder,
                                    fontSize = 10.sp,
                                    fontWeight = FontWeight.Bold,
                                )
                                Icon(
                                    imageVector = if (accountsExpanded) {
                                        Icons.Rounded.KeyboardArrowUp
                                    } else {
                                        Icons.Rounded.KeyboardArrowDown
                                    },
                                    contentDescription = if (accountsExpanded) {
                                        if (str.isIndonesian) "Tutup daftar akun" else "Collapse accounts"
                                    } else {
                                        if (str.isIndonesian) "Tampilkan daftar akun" else "Expand accounts"
                                    },
                                    tint = c.soft,
                                    modifier = Modifier.size(18.dp),
                                )
                            }
                            if (accountsExpanded) {
                                state.savedAccounts.forEach { acc ->
                                    val isCurrent = acc.id == state.account?.id
                                    DropdownMenuItem(
                                        text = {
                                            Column {
                                                Text(
                                                    text = acc.username.ifBlank { acc.serverUrl },
                                                    color = if (isCurrent) c.vault else c.ink,
                                                    fontWeight = if (isCurrent) FontWeight.Bold else FontWeight.Medium,
                                                    fontSize = 13.sp,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                                Text(
                                                    text = tierDisplayLabel(acc.tier, str),
                                                    color = c.soft,
                                                    fontSize = 10.5.sp,
                                                    maxLines = 1,
                                                    overflow = TextOverflow.Ellipsis,
                                                )
                                            }
                                        },
                                        trailingIcon = if (isCurrent) {
                                            {
                                                Icon(
                                                    imageVector = Icons.Rounded.Check,
                                                    contentDescription = null,
                                                    tint = c.vault,
                                                    modifier = Modifier.size(17.dp),
                                                )
                                            }
                                        } else null,
                                        onClick = {
                                            profileMenuOpen = false
                                            if (!isCurrent) vm.switchAccount(acc.id)
                                        },
                                    )
                                }
                            }
                            HorizontalDivider(color = c.border)
                        }

                        DropdownMenuItem(
                            text = {
                                Text(
                                    text = if (str.isIndonesian) "Tambah Akun Lain" else "Add Account",
                                    color = c.ink,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            },
                            leadingIcon = {
                                Icon(
                                    imageVector = Icons.Rounded.PersonAdd,
                                    contentDescription = null,
                                    tint = c.soft,
                                    modifier = Modifier.size(18.dp),
                                )
                            },
                            onClick = {
                                profileMenuOpen = false
                                vm.setAddAccountOpen(true)
                            },
                        )
                        DropdownMenuItem(
                            text = {
                                Text(
                                    text = if (str.isIndonesian) "Keluar" else "Sign Out",
                                    color = c.error,
                                    fontSize = 13.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                            },
                            leadingIcon = {
                                Icon(
                                    imageVector = Icons.AutoMirrored.Rounded.Logout,
                                    contentDescription = null,
                                    tint = c.error,
                                    modifier = Modifier.size(18.dp),
                                )
                            },
                            onClick = {
                                profileMenuOpen = false
                                vm.logout()
                            },
                        )
                    }
                }

                // ── Theme Switcher (Tap: Dark → Light → Auto A | Long-Press: Skema Warna) ─
                val unreadAnnCount = announcements.count { !it.isRead }
                Surface(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(CircleShape)
                        .clickable {
                            activeGuidePage = when (state.dockTab) {
                                DockTab.HOME -> "home"
                                DockTab.BROWSE -> "browse"
                                DockTab.OFFLINE -> "offline"
                                DockTab.SETTINGS -> "settings"
                            }
                        },
                    shape = CircleShape,
                    color = c.surface,
                    border = BorderStroke(1.dp, c.borderSolid),
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Icon(
                            imageVector = Icons.AutoMirrored.Rounded.HelpOutline,
                            contentDescription = if (str.isIndonesian) "Panduan halaman" else "Page guide",
                            tint = c.ink,
                            modifier = Modifier.size(19.dp),
                        )
                    }
                }
                Box {
                    Surface(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(CircleShape)
                            .clickable {
                                announcementsOpen = true
                                refreshAnnouncements()
                            },
                        shape = CircleShape,
                        color = c.surface,
                        border = BorderStroke(1.dp, c.borderSolid),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = Icons.Rounded.Notifications,
                                contentDescription = if (str.isIndonesian) "Pengumuman server" else "Server announcements",
                                tint = if (unreadAnnCount > 0) c.accent else c.ink,
                                modifier = Modifier.size(19.dp),
                            )
                        }
                    }
                    if (unreadAnnCount > 0) {
                        Box(
                            modifier = Modifier
                                .align(Alignment.TopEnd)
                                .size(9.dp)
                                .background(c.error, CircleShape),
                        )
                    }
                }
                if (announcementsOpen) {
                    AnnouncementsInboxDialog(
                        announcements = announcements,
                        onRefresh = { refreshAnnouncements() },
                        onMarkRead = { id ->
                            announcements = announcements.map { if (it.id == id) it.copy(isRead = true) else it }
                            annScope.launch(Dispatchers.IO) { BanksalNativeBridge.markAnnouncementRead(id) }
                        },
                        onDismiss = { announcementsOpen = false },
                    )
                }
                activeGuidePage?.let { pageKey ->
                    PageGuideDialog(
                        pageKey = pageKey,
                        onDismiss = {
                            vm.updateSettings {
                                val nextSeen = if (it.seenPageGuides.contains(pageKey)) it.seenPageGuides else it.seenPageGuides + pageKey
                                it.copy(seenPageGuides = nextSeen)
                            }
                            activeGuidePage = null
                        },
                    )
                }
                if (!state.settings.onboardingCompleted) {
                    WelcomeOnboardingDialog(
                        settings = state.settings,
                        onUpdateSettings = vm::updateSettings,
                        onComplete = { startTour ->
                            vm.updateSettings {
                                it.copy(
                                    onboardingCompleted = true,
                                    guideVersion = CURRENT_ANDROID_GUIDE_VERSION,
                                )
                            }
                            if (startTour) activeGuidePage = "home"
                        },
                    )
                }
                Box {
                    val themeIcon = when (state.settings.theme) {
                        "dark" -> Icons.Rounded.DarkMode
                        "light" -> Icons.Rounded.LightMode
                        else -> Icons.Rounded.BrightnessAuto
                    }
                    Surface(
                        modifier = Modifier
                            .size(38.dp)
                            .clip(CircleShape)
                            .combinedClickable(
                                onClick = ::cycleThemeMode,
                                onLongClick = { colorSchemeMenuOpen = true },
                            ),
                        shape = CircleShape,
                        color = c.surface,
                        border = BorderStroke(1.dp, c.borderSolid),
                    ) {
                        Box(contentAlignment = Alignment.Center) {
                            Icon(
                                imageVector = themeIcon,
                                contentDescription = if (str.isIndonesian) {
                                    "Ganti tema (tahan untuk skema warna)"
                                } else {
                                    "Switch theme (hold for color scheme)"
                                },
                                tint = if (state.settings.theme == "system") c.accent else c.ink,
                                modifier = Modifier.size(19.dp),
                            )
                        }
                    }
                    DropdownMenu(
                        expanded = colorSchemeMenuOpen,
                        onDismissRequest = { colorSchemeMenuOpen = false },
                        containerColor = c.surface,
                        shape = RoundedCornerShape(16.dp),
                        border = BorderStroke(1.dp, c.borderSolid),
                    ) {
                        Text(
                            text = if (str.isIndonesian) "SKEMA WARNA" else "COLOR SCHEME",
                            color = c.placeholder,
                            fontSize = 10.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp),
                        )
                        AvailableColorSchemes.forEach { scheme ->
                            val active = state.settings.colorScheme.equals(scheme.id, ignoreCase = true) ||
                                (state.settings.colorScheme.isBlank() && scheme.id == "amber")
                            val swatch = if (c.isDark) scheme.swatchDark else scheme.swatchLight
                            DropdownMenuItem(
                                text = {
                                    Text(
                                        text = if (str.isIndonesian) scheme.labelId else scheme.labelEn,
                                        color = if (active) c.accent else c.ink,
                                        fontSize = 13.sp,
                                        fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                                    )
                                },
                                leadingIcon = {
                                    Box(
                                        modifier = Modifier
                                            .size(18.dp)
                                            .clip(CircleShape)
                                            .background(swatch)
                                            .border(1.dp, c.borderSolid, CircleShape),
                                    )
                                },
                                trailingIcon = if (active) {
                                    {
                                        Icon(
                                            imageVector = Icons.Rounded.Check,
                                            contentDescription = null,
                                            tint = c.accent,
                                            modifier = Modifier.size(17.dp),
                                        )
                                    }
                                } else null,
                                onClick = {
                                    colorSchemeMenuOpen = false
                                    vm.updateSettings { it.copy(colorScheme = scheme.id) }
                                },
                            )
                        }
                    }
                }
            }

            // ── Active Tab Content dengan Gestur Tarik-untuk-Muat-Ulang ─────
            if (state.account != null) {
                AnnouncementBannerBar(
                    announcements = announcements,
                    onDismiss = { id ->
                        announcements = announcements.map {
                            if (it.id == id) it.copy(isRead = true, isDismissed = true) else it
                        }
                        annScope.launch(Dispatchers.IO) { BanksalNativeBridge.dismissAnnouncement(id) }
                    },
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 4.dp),
                )
            }
            PullToRefreshBox(
                isRefreshing = state.isPullRefreshing,
                onRefresh = { vm.pullToRefresh(state.dockTab) },
                modifier = Modifier.weight(1f),
            ) {
                when (state.dockTab) {
                    DockTab.HOME -> HomeScreen(
                        state = state,
                        bottomPadding = if (state.player.currentTrack != null) 168.dp else 96.dp,
                        onOpenNowPlaying = { vm.setNowPlayingOpen(true) },
                        onTogglePlay = vm::togglePlay,
                        onOpenFavorites = {
                            vm.openBrowseShortcut(
                                scope = "collections",
                                tab = BrowseTab.TRACKS,
                                subtab = CollectionsSubtab.FAVORITES,
                            )
                        },
                        onOpenOffline = { vm.setDockTab(DockTab.OFFLINE) },
                        onOpenVault = vm::openVaultManager,
                        onOpenLocal = { vm.openBrowseShortcut(scope = "local", tab = BrowseTab.TRACKS) },
                        onOpenPipelineSettings = {
                            vm.setDockTab(DockTab.SETTINGS)
                            vm.setSettingsSubpage(SettingsSubpage.PIPELINE)
                        },
                        onOpenAlbum = { album ->
                            vm.openBrowseShortcut(scope = album.scope.ifBlank { "all" }, tab = BrowseTab.ALBUMS)
                            vm.openAlbum(album)
                        },
                        onPlayTracks = vm::playTracks,
                        onInspectTrack = vm::inspectTrack,
                    )

                    DockTab.BROWSE -> BrowseScreen(
                        state = state,
                        bottomPadding = if (state.player.currentTrack != null) 168.dp else 96.dp,
                        onSearchChanged = vm::onSearchQueryChanged,
                        onScopeChanged = vm::setScope,
                        onBrowseTabChanged = vm::setBrowseTab,
                        onPlayTrack = vm::playTracks,
                        onOpenAlbum = vm::openAlbum,
                        onOpenArtist = vm::openArtist,
                        onCloseDetail = vm::closeDetailSheet,
                        onToggleFavorite = vm::toggleFavorite,
                        onToggleCache = vm::toggleCache,
                        onPlayAll = vm::playAllVisible,
                        onInspectTrack = vm::inspectTrack,
                        onEnqueueNext = vm::enqueueNext,
                        onBatchDownloadOffline = vm::downloadTracksOfflineBatch,
                        onShuffleTracks = vm::playTracksShuffled,
                        onSelectCollectionsSubtab = vm::setCollectionsSubtab,
                        onOpenCollectionsManager = vm::openCollectionsManager,
                        onOpenPlaylist = vm::openPlaylist,
                        onCreatePlaylist = vm::createPlaylist,
                        onUpdatePlaylist = vm::updatePlaylist,
                        onDeletePlaylist = vm::deletePlaylist,
                        onRemoveFromPlaylist = vm::removeTrackFromPlaylist,
                        onAddToPlaylist = vm::openAddToPlaylist,
                        onSortModeChanged = vm::setSortMode,
                        onToggleLosslessOnly = vm::toggleLosslessOnly,
                        onToggleHiResOnly = vm::toggleHiResOnly,
                        onCommitSearchHistory = vm::commitSearchHistory,
                        onRemoveSearchHistory = vm::removeSearchHistoryItem,
                        onClearSearchHistory = vm::clearSearchHistory,
                        onToggleAutoSyncFavorites = vm::toggleAutoSyncFavorites,
                        onToggleAutoSyncPlaylist = vm::toggleAutoSyncPlaylist,
                        onSetAutoSyncWifiOnly = vm::setAutoSyncWifiOnly,
                        onSetAutoSyncCleanupRemoved = vm::setAutoSyncCleanupRemoved,
                        onRunAutoSyncNow = { vm.runAutoSyncIfEligible(force = true) },
                    )

                    DockTab.OFFLINE -> OfflineScreen(
                        state = state,
                        onPlayOfflineList = vm::playTracks,
                        onToggleCacheCurrent = vm::toggleCache,
                        onRemoveOffline = vm::removeOffline,
                        onClearCache = vm::clearCache,
                        onInspectTrack = vm::inspectTrack,
                        onEnqueueNext = vm::enqueueNext,
                        onDismissDownload = vm::dismissDownloadTask,
                        onCancelPendingDownloads = vm::cancelAllPendingDownloads,
                        onAddToPlaylist = vm::openAddToPlaylist,
                    )

                    DockTab.SETTINGS -> SettingsScreen(
                        state = state,
                        onNavigateSubpage = vm::setSettingsSubpage,
                        onUpdateSettings = vm::updateSettings,
                        onSelectDac = vm::selectDacDevice,
                        onRefreshDac = vm::refreshDacDevices,
                        onPickLocalFolder = { folderPicker.launch(null) },
                        onScanLocalMusic = ::requestAudioPermAndScan,
                        onTogglePlay = vm::togglePlay,
                        onStopPlayback = vm::stopPlayback,
                        onClearCache = vm::clearCache,
                        onClearStreamCache = vm::clearStreamCache,
                        onSetEqEnabled = vm::setEqEnabled,
                        onSetEqPreset = vm::setEqPreset,
                        onSetEqPreamp = vm::setEqPreamp,
                        onSetEqBand = vm::setEqBand,
                        onStartSleepMinutes = vm::startSleepTimerMinutes,
                        onStartSleepEndOfTrack = vm::startSleepTimerEndOfTrack,
                        onCancelSleepTimer = vm::cancelSleepTimer,
                        onActivateOutputProfile = vm::activateSavedProfile,
                        onSaveOutputProfile = vm::saveOutputProfile,
                        onDeleteOutputProfile = vm::deleteOutputProfile,
                        onEjectUsbDac = vm::ejectUsbDac,
                        onSetEqMode = vm::setEqMode,
                        onPickAutoEqFile = { autoeqFilePicker.launch(arrayOf("text/plain", "text/*", "*/*")) },
                        onImportAutoEqText = vm::importAutoEqTxt,
                        onTogglePeqFilter = vm::togglePeqFilter,
                        onSetPeqFilterGain = vm::setPeqFilterGain,
                        onSetBalanceLrDb = vm::setBalanceLrDb,
                        onSetCrossfeedEnabled = vm::setCrossfeedEnabled,
                        onSetCrossfeedLevel = vm::setCrossfeedLevel,
                        isBatteryOptimizationIgnored = batteryOptIgnored,
                        onRequestBatteryOptimization = {
                            try {
                                ctx.startActivity(OfflineMusicStorage.createBatteryOptimizationIntent(ctx))
                            } catch (_: Throwable) {
                            }
                        },
                        onBillingSettled = vm::refreshProfileData,
                        onOpenAnnouncements = {
                            announcementsOpen = true
                            refreshAnnouncements()
                        },
                    )
                }
            }
        }

        // ── Floating Mini Player + Floating Keycap Bottom Dock ──────────────
        val isAirwaveShell = BanksalTheme.isAirwave
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(
                    horizontal = if (isAirwaveShell) 0.dp else 14.dp,
                    vertical = if (isAirwaveShell) 0.dp else 10.dp,
                ),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            val curTrack = state.player.currentTrack
            if (curTrack != null) {
                Box(modifier = Modifier.padding(horizontal = if (isAirwaveShell) 14.dp else 0.dp)) {
                    FloatingMiniPlayer(
                        state = state,
                        onOpenNowPlaying = { vm.setNowPlayingOpen(true) },
                        onTogglePlay = vm::togglePlay,
                        onNext = vm::nextTrack,
                    )
                }
            }
            val activeOfflineDownloads = state.offlineDownloads.count { it.stage != DownloadStage.FAILED }
            FloatingBottomDock(
                activeTab = state.dockTab,
                offlineDownloadingCount = activeOfflineDownloads,
                onSelect = vm::setDockTab,
            )
        }

        // ── Full-screen Now Playing Overlay ─────────────────────────────────
        AnimatedVisibility(
            visible = state.nowPlayingOpen,
            enter = slideInVertically(tween(240)) { it / 3 } + fadeIn(tween(200)),
            exit = slideOutVertically(tween(200)) { it / 3 } + fadeOut(tween(180)),
        ) {
            NowPlayingSheet(
                state = state,
                onClose = { vm.setNowPlayingOpen(false) },
                onToggleTheme = ::cycleThemeMode,
                onOpenAudioSettings = {
                    vm.setNowPlayingOpen(false)
                    vm.setDockTab(DockTab.SETTINGS)
                    vm.setSettingsSubpage(SettingsSubpage.AUDIO)
                },
                onOpenEqualizer = {
                    vm.setNowPlayingOpen(false)
                    vm.setDockTab(DockTab.SETTINGS)
                    vm.setSettingsSubpage(SettingsSubpage.EQUALIZER)
                },
                onStartSleepMinutes = vm::startSleepTimerMinutes,
                onStartSleepEndOfTrack = vm::startSleepTimerEndOfTrack,
                onCancelSleepTimer = vm::cancelSleepTimer,
                onTogglePlay = vm::togglePlay,
                onNext = vm::nextTrack,
                onPrev = vm::prevTrack,
                onSeekMs = vm::seekMs,
                onSetVolume = vm::setVolume,
                onToggleMute = vm::toggleMute,
                onUnlockBitPerfectVolume = { vm.unlockBitPerfectVolumeSafe() },
                onToggleShuffle = vm::toggleShuffle,
                onToggleRepeat = vm::toggleRepeat,
                onToggleFavorite = vm::toggleFavorite,
                onToggleCache = vm::toggleCache,
                onPlayQueueIndex = vm::playQueueIndex,
                onRemoveQueueIndex = vm::removeQueueIndex,
                onMoveQueueItem = vm::moveQueueItem,
                onClearUpcomingQueue = vm::clearUpcomingQueue,
                onSaveQueueAsPlaylist = vm::saveQueueAsPlaylist,
                onSwitchLyricsSource = vm::switchLyricsSource,
                onAdjustLyricsOffset = vm::adjustLyricsOffset,
                onResetLyricsOffset = vm::resetLyricsOffset,
                onInspectTrack = vm::inspectTrack,
                onAddToPlaylist = vm::openAddToPlaylist,
                onUpdateColorScheme = { scheme -> vm.updateSettings { it.copy(colorScheme = scheme) } },
            )
        }

        // ── Full-screen Profile, Listening Stats & Multi-Account ────────────
        AnimatedVisibility(
            visible = state.profileOpen,
            enter = slideInVertically(tween(240)) { it / 4 } + fadeIn(tween(200)),
            exit = slideOutVertically(tween(200)) { it / 4 } + fadeOut(tween(180)),
        ) {
            ProfileScreen(
                state = state,
                onClose = { vm.setProfileOpen(false) },
                onRefresh = vm::refreshProfileData,
                onOpenVault = vm::openVaultManager,
                onSaveProfile = vm::saveProfile,
                onUsernameDraftChanged = vm::onUsernameDraftChanged,
                onChangeUsername = vm::changeUsername,
                onSendEmailVerification = vm::sendEmailVerification,
                onConfirmEmailBind = vm::confirmEmailBind,
                onCancelPendingEmail = vm::cancelPendingEmail,
                onSendPasswordChangeCode = vm::sendPasswordChangeCode,
                onChangePassword = vm::changePassword,
                onStartPasswordReset = vm::startPasswordReset,
                onRestartPasswordReset = vm::restartPasswordReset,
                onCancelPasswordReset = vm::cancelPasswordReset,
                onRequestPasswordReset = { em ->
                    val srv = state.account?.serverUrl?.takeIf { it.isNotBlank() } ?: "https://api.banksal.my.id"
                    vm.requestPasswordReset(srv, em)
                },
                onConfirmPasswordReset = { em, code, pw ->
                    val srv = state.account?.serverUrl?.takeIf { it.isNotBlank() } ?: "https://api.banksal.my.id"
                    vm.confirmPasswordReset(srv, em, code, pw, logoutOnSuccess = true)
                },
                onPickAvatar = { avatarPicker.launch(arrayOf("image/jpeg", "image/png", "image/webp")) },
                onDeleteAvatar = vm::deleteAvatar,
                onPlayTracks = { list, idx ->
                    vm.playTracks(list, idx)
                    vm.setProfileOpen(false)
                },
                onAddAccount = { vm.setAddAccountOpen(true) },
                onSwitchAccount = vm::switchAccount,
                onRemoveAccount = vm::removeSavedAccount,
                onLogout = vm::logout,
                onSelectStatsPeriod = vm::setStatsPeriod,
                onSelectStatsMetric = vm::setStatsMetric,
            )
        }

        // ── Standalone Full-screen Personal Vault Screen ────────────────────
        AnimatedVisibility(
            visible = state.vaultOpen,
            enter = slideInVertically(tween(240)) { it / 4 } + fadeIn(tween(200)),
            exit = slideOutVertically(tween(200)) { it / 4 } + fadeOut(tween(180)),
        ) {
            VaultScreen(
                state = state,
                onClose = { vm.setVaultOpen(false) },
                onRefresh = vm::refreshProfileData,
                onPickVaultFiles = {
                    vaultUploadPicker.launch(
                        arrayOf("audio/flac", "audio/mp4", "audio/x-m4a", "audio/*", "application/octet-stream"),
                    )
                },
                onSelectUploadTarget = vm::setVaultUploadTarget,
                onDismissUpload = vm::dismissUploadTask,
                onRetryUpload = vm::retryVaultUpload,
                onPauseUpload = vm::pauseUploadTask,
                onResumeUpload = vm::resumeUploadTask,
                onCancelUpload = vm::cancelUploadTask,
                onPauseAllUploads = vm::pauseAllUploads,
                onResumeAllUploads = vm::resumeAllUploads,
                onCancelAllUploads = vm::cancelAllUploads,
                onClearCompletedUploads = vm::clearCompletedUploads,
                onDeleteVaultTracks = { tracks -> vm.deleteVaultTracks(tracks, deleteFile = true) },
                onUpdateVaultVisibility = vm::updateVaultVisibility,
                onEditVaultMetadata = { t, ti, ar, al, aa, no -> vm.updateVaultTrackMetadata(t, ti, ar, al, aa, no) },
                onPlayTracks = { list, idx ->
                    vm.playTracks(list, idx)
                    vm.setVaultOpen(false)
                },
            )
        }

        // ── Standalone Full-screen Collections Manager Screen ───────────────
        AnimatedVisibility(
            visible = state.collectionsOpen,
            enter = slideInVertically(tween(240)) { it / 4 } + fadeIn(tween(200)),
            exit = slideOutVertically(tween(200)) { it / 4 } + fadeOut(tween(180)),
        ) {
            CollectionsManagerScreen(
                state = state,
                onClose = { vm.setCollectionsOpen(false) },
                onRefresh = vm::refreshCollections,
                onOpenManagedPlaylist = vm::openManagedPlaylist,
                onCloseManagedPlaylist = vm::closeManagedPlaylist,
                onCreatePlaylist = vm::createPlaylist,
                onUpdatePlaylist = vm::updatePlaylist,
                onDeletePlaylist = vm::deletePlaylist,
                onRemovePlaylistTracks = vm::removeTracksFromPlaylist,
                onRemoveFavorites = vm::removeFavorites,
                onBatchDownloadOffline = vm::downloadTracksOfflineBatch,
                onToggleAutoSyncFavorites = vm::toggleAutoSyncFavorites,
                onToggleAutoSyncPlaylist = vm::toggleAutoSyncPlaylist,
                onSetAutoSyncWifiOnly = vm::setAutoSyncWifiOnly,
                onSetAutoSyncCleanupRemoved = vm::setAutoSyncCleanupRemoved,
                onRunAutoSyncNow = { vm.runAutoSyncIfEligible(force = true) },
            )
        }

        // ── Track Metadata Inspector Modal ──────────────────────────────────
        val inspected = state.inspectedTrack
        if (inspected != null) {
            val isOwnVault = state.isOwnVaultTrack(inspected)
            val ownUsername = state.profileUser?.username?.takeIf { it.isNotBlank() }
                ?: state.account?.username.orEmpty()
            TrackMetadataDialog(
                track = inspected,
                coverPath = state.coverPaths[inspected.coverHash],
                localFilePath = state.inspectedLocalPath,
                isCached = state.cachedTrackIds.contains(inspected.id),
                canDownload = state.userCanDownload,
                isOwnVault = isOwnVault,
                ownUsername = ownUsername,
                onDismiss = vm::dismissInspectTrack,
                onEnqueueNext = { vm.enqueueNext(inspected) },
                onToggleOffline = { vm.toggleCache(inspected) },
                onEditVaultMetadata = if (isOwnVault) {
                    { ti, ar, al, aa, no -> vm.updateVaultTrackMetadata(inspected, ti, ar, al, aa, no) }
                } else {
                    null
                },
                onDeleteVaultTrack = if (isOwnVault) {
                    { vm.deleteVaultTrack(inspected, deleteFile = true) }
                } else {
                    null
                },
            )
        }

        // ── Add To Playlist Dialog ──────────────────────────────────────────
        val playlistTarget = state.addToPlaylistTarget
        if (playlistTarget != null) {
            AddToPlaylistDialog(
                track = playlistTarget,
                playlists = state.playlists,
                onDismiss = vm::dismissAddToPlaylist,
                onSelectPlaylist = { pid -> vm.addTrackToPlaylist(pid, playlistTarget) },
                onCreatePlaylist = vm::createPlaylist,
            )
        }

        // ── Top Status Overlay (auto-dismiss in 5 seconds) ────────────────
        AnimatedVisibility(
            visible = !overlayStatus.isNullOrBlank(),
            enter = fadeIn(tween(180)) + slideInVertically(tween(220)) { -it / 2 },
            exit = fadeOut(tween(180)) + slideOutVertically(tween(200)) { -it / 2 },
            modifier = Modifier
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(start = 16.dp, end = 16.dp, top = 68.dp),
        ) {
            Surface(
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(14.dp),
                color = c.glassStrong,
                border = BorderStroke(1.dp, c.accentBorder),
                shadowElevation = 12.dp,
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 13.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        text = overlayStatus.orEmpty(),
                        color = c.ink,
                        fontSize = 12.sp,
                        lineHeight = 16.sp,
                        modifier = Modifier.weight(1f),
                        maxLines = 3,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Icon(
                        imageVector = Icons.Rounded.Close,
                        contentDescription = "Tutup pesan",
                        tint = c.soft,
                        modifier = Modifier
                            .size(18.dp)
                            .clickable {
                                val persistentError = state.player.snapshot.lastError == overlayStatus
                                overlayStatus = null
                                if (!persistentError) vm.clearStatus()
                            },
                    )
                }
            }
        }

        // ── Floating USB DAC Volume HUD (saat menekan tombol fisik volume HP) ─
        AnimatedVisibility(
            visible = state.dacVolumeHudPct != null,
            enter = fadeIn(tween(120)),
            exit = fadeOut(tween(220)),
            modifier = Modifier
                .align(Alignment.TopCenter)
                .statusBarsPadding()
                .padding(top = 12.dp),
        ) {
            val pct = state.dacVolumeHudPct ?: 0
            Surface(
                shape = RoundedCornerShape(22.dp),
                color = c.glassStrong,
                border = BorderStroke(1.dp, c.vaultBorder),
                shadowElevation = 10.dp,
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 14.dp, vertical = 9.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(
                        imageVector = Icons.AutoMirrored.Rounded.VolumeUp,
                        contentDescription = null,
                        tint = c.vault,
                        modifier = Modifier.size(18.dp),
                    )
                    Text(
                        text = if (state.player.snapshot.uacHwVolume) "DAC HW" else "DAC",
                        color = c.vault,
                        fontSize = 11.5.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                    Box(
                        modifier = Modifier
                            .width(104.dp)
                            .height(5.dp)
                            .clip(RoundedCornerShape(3.dp))
                            .background(c.lowest),
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth((pct / 100f).coerceIn(0f, 1f))
                                .height(5.dp)
                                .clip(RoundedCornerShape(3.dp))
                                .background(c.vault),
                        )
                    }
                    Text(
                        text = "$pct%",
                        color = c.ink,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.ExtraBold,
                    )
                }
            }
        }
    }
}

@Composable
private fun FloatingMiniPlayer(
    state: MainUiState,
    onOpenNowPlaying: () -> Unit,
    onTogglePlay: () -> Unit,
    onNext: () -> Unit,
) {
    val c = BanksalTheme.colors
    val player = state.player
    val track = player.currentTrack ?: return
    val snap = player.snapshot
    val str = BanksalTheme.strings
    val buffering = snap.isLoading ||
        (snap.isPlaying && snap.streamRangeSupported && snap.streamBufferedAheadMs in 0..500L)
    val dur = snap.durationMs.coerceAtLeast(track.durationMs).coerceAtLeast(1L)
    val ratio = (snap.positionMs.toFloat() / dur.toFloat()).coerceIn(0f, 1f)
    val coverPath = state.coverPaths[track.coverHash] ?: player.currentCoverPath

    val neu = BanksalTheme.isNeumorphism
    val isChroma = BanksalTheme.isChroma
    if (isChroma) {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClick = onOpenNowPlaying),
            shape = RoundedCornerShape(999.dp),
            color = c.floatingGlass,
            border = BorderStroke(1.dp, c.borderSolid),
            shadowElevation = 10.dp,
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                RoundIconButton(
                    icon = if (snap.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    contentDescription = if (snap.isPlaying) "Pause" else "Play",
                    onClick = onTogglePlay,
                    size = 38.dp,
                    primary = true,
                )
                RoundIconButton(
                    icon = Icons.Rounded.SkipNext,
                    contentDescription = if (str.isIndonesian) "Berikutnya" else "Next",
                    onClick = onNext,
                    size = 34.dp,
                )
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clip(RoundedCornerShape(999.dp))
                        .border(1.dp, c.border, RoundedCornerShape(999.dp))
                        .padding(horizontal = 12.dp, vertical = 5.dp),
                ) {
                    Text(track.title, color = c.ink, fontSize = 12.5.sp, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(track.artist, color = c.soft, fontSize = 10.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
                if (buffering) {
                    CircularProgressIndicator(modifier = Modifier.size(15.dp), strokeWidth = 2.dp, color = c.accent)
                }
                CoverThumb(coverPath = coverPath, size = 40.dp, cornerRadius = 999.dp)
            }
        }
        return
    }
    val miniContent: @Composable () -> Unit = {
        Column(modifier = Modifier.fillMaxWidth()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 10.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                CoverThumb(
                    coverPath = coverPath,
                    size = 42.dp,
                    cornerRadius = 10.dp,
                )
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = track.title,
                        color = c.ink,
                        fontSize = 13.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = buildString {
                            append(track.artist)
                            if (snap.bitPerfectActive) append(" · Bit-Perfect")
                        },
                        color = if (snap.bitPerfectActive) c.vault else c.soft,
                        fontSize = 11.sp,
                        fontWeight = if (snap.bitPerfectActive) FontWeight.SemiBold else FontWeight.Normal,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                if (buffering) {
                    CircularProgressIndicator(
                        modifier = Modifier.size(16.dp),
                        strokeWidth = 2.dp,
                        color = c.accent,
                    )
                }
                RoundIconButton(
                    icon = if (snap.isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                    contentDescription = if (snap.isPlaying) {
                        if (str.isIndonesian) "Jeda" else "Pause"
                    } else {
                        if (str.isIndonesian) "Putar" else "Play"
                    },
                    onClick = onTogglePlay,
                    size = 38.dp,
                    primary = true,
                )
                RoundIconButton(
                    icon = Icons.Rounded.SkipNext,
                    contentDescription = if (str.isIndonesian) "Berikutnya" else "Next",
                    onClick = onNext,
                    size = 34.dp,
                )
            }
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(2.5.dp)
                    .background(c.lowest),
            ) {
                Box(
                    modifier = Modifier
                        .fillMaxWidth(ratio)
                        .height(2.5.dp)
                        .background(if (snap.bitPerfectActive) c.vault else c.accent),
                )
            }
        }
    }

    if (neu) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .neuRaised(
                    cornerRadius = 18.dp,
                    elevation = 7.5.dp,
                    topColor = if (c.isDark) c.base else c.highest,
                    bottomColor = if (c.isDark) c.surface else c.low,
                    shadowColor = c.neuRaiseShadow,
                    highlightColor = c.neuRaiseHighlight,
                    rimColor = c.neuRim,
                    borderColor = if (snap.bitPerfectActive) c.vaultBorder else c.borderSolid,
                )
                .clip(RoundedCornerShape(18.dp))
                .clickable(onClick = onOpenNowPlaying),
        ) {
            miniContent()
        }
    } else {
        Surface(
            modifier = Modifier
                .fillMaxWidth()
                .clickable(onClick = onOpenNowPlaying),
            shape = RoundedCornerShape(18.dp),
            color = c.floatingGlass,
            border = BorderStroke(1.dp, if (snap.bitPerfectActive) c.vaultBorder else c.borderSolid),
            shadowElevation = 10.dp,
        ) {
            miniContent()
        }
    }
}

@Composable
private fun FloatingBottomDock(
    activeTab: DockTab,
    offlineDownloadingCount: Int = 0,
    onSelect: (DockTab) -> Unit,
) {
    val c = BanksalTheme.colors
    val str = BanksalTheme.strings
    val neu = BanksalTheme.isNeumorphism
    if (BanksalTheme.isChroma) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Surface(
                modifier = Modifier.weight(1f),
                shape = RoundedCornerShape(999.dp),
                color = c.floatingGlass,
                border = BorderStroke(1.dp, c.borderSolid),
                shadowElevation = 10.dp,
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 8.dp, vertical = 6.dp),
                    horizontalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    DockKeycapItem(
                        icon = Icons.Rounded.Home,
                        label = str.navHome,
                        active = activeTab == DockTab.HOME,
                        onClick = { onSelect(DockTab.HOME) },
                        modifier = Modifier.weight(1f),
                    )
                    DockKeycapItem(
                        icon = Icons.Rounded.LibraryMusic,
                        label = str.navBrowse,
                        active = activeTab == DockTab.BROWSE,
                        onClick = { onSelect(DockTab.BROWSE) },
                        modifier = Modifier.weight(1f),
                    )
                    DockKeycapItem(
                        icon = Icons.Rounded.OfflinePin,
                        label = if (offlineDownloadingCount > 0) "${str.navOffline} ($offlineDownloadingCount)" else str.navOffline,
                        active = activeTab == DockTab.OFFLINE,
                        showSpinner = offlineDownloadingCount > 0,
                        onClick = { onSelect(DockTab.OFFLINE) },
                        modifier = Modifier.weight(1f),
                    )
                }
            }
            Surface(
                modifier = Modifier
                    .size(54.dp)
                    .clickable { onSelect(DockTab.SETTINGS) },
                shape = CircleShape,
                color = if (activeTab == DockTab.SETTINGS) c.accentSoft else c.floatingGlass,
                border = BorderStroke(1.dp, if (activeTab == DockTab.SETTINGS) c.accentBorder else c.borderSolid),
                shadowElevation = 10.dp,
            ) {
                Box(contentAlignment = Alignment.Center) {
                    Icon(
                        imageVector = Icons.Rounded.Tune,
                        contentDescription = str.navSettings,
                        tint = if (activeTab == DockTab.SETTINGS) c.accent else c.soft,
                        modifier = Modifier.size(21.dp),
                    )
                }
            }
        }
        return
    }
    if (BanksalTheme.isAirwave) {
        Surface(
            modifier = Modifier.fillMaxWidth(),
            color = c.surface,
            border = BorderStroke(0.8.dp, c.border),
            shadowElevation = 8.dp,
        ) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 8.dp, vertical = 8.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                listOf(
                    Triple(DockTab.HOME, Icons.Rounded.Home, str.navHome),
                    Triple(DockTab.BROWSE, Icons.Rounded.LibraryMusic, str.navBrowse),
                    Triple(DockTab.OFFLINE, Icons.Rounded.OfflinePin, str.navOffline),
                    Triple(DockTab.SETTINGS, Icons.Rounded.Tune, str.navSettings),
                ).forEach { (tab, icon, label) ->
                    val active = activeTab == tab
                    Column(
                        modifier = Modifier
                            .weight(1f)
                            .clip(RoundedCornerShape(12.dp))
                            .clickable { onSelect(tab) }
                            .padding(vertical = 4.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(2.dp),
                    ) {
                        Icon(
                            imageVector = icon,
                            contentDescription = label,
                            tint = if (active) c.accent else c.soft,
                            modifier = Modifier.size(21.dp),
                        )
                        Text(
                            text = label,
                            color = if (active) c.accent else c.soft,
                            fontSize = 10.5.sp,
                            fontWeight = if (active) FontWeight.Bold else FontWeight.Medium,
                            maxLines = 1,
                        )
                    }
                }
            }
        }
        return
    }
    val dockContent: @Composable () -> Unit = {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 7.dp),
            horizontalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            DockKeycapItem(
                icon = Icons.Rounded.Home,
                label = str.navHome,
                active = activeTab == DockTab.HOME,
                onClick = { onSelect(DockTab.HOME) },
                modifier = Modifier.weight(1f),
            )
            DockKeycapItem(
                icon = Icons.Rounded.LibraryMusic,
                label = str.navBrowse,
                active = activeTab == DockTab.BROWSE,
                onClick = { onSelect(DockTab.BROWSE) },
                modifier = Modifier.weight(1f),
            )
            DockKeycapItem(
                icon = Icons.Rounded.OfflinePin,
                label = if (offlineDownloadingCount > 0) "${str.navOffline} ($offlineDownloadingCount)" else str.navOffline,
                active = activeTab == DockTab.OFFLINE,
                showSpinner = offlineDownloadingCount > 0,
                onClick = { onSelect(DockTab.OFFLINE) },
                modifier = Modifier.weight(1f),
            )
            DockKeycapItem(
                icon = Icons.Rounded.Tune,
                label = str.navSettings,
                active = activeTab == DockTab.SETTINGS,
                onClick = { onSelect(DockTab.SETTINGS) },
                modifier = Modifier.weight(1f),
            )
        }
    }
    if (neu) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .neuRaised(
                    cornerRadius = 22.dp,
                    elevation = 8.dp,
                    topColor = if (c.isDark) c.base else c.highest,
                    bottomColor = if (c.isDark) c.surface else c.low,
                    shadowColor = c.neuRaiseShadow,
                    highlightColor = c.neuRaiseHighlight,
                    rimColor = c.neuRim,
                    borderColor = c.borderSolid,
                )
                .clip(RoundedCornerShape(22.dp)),
        ) {
            dockContent()
        }
    } else {
        Surface(
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(22.dp),
            color = c.floatingGlass,
            border = BorderStroke(1.dp, c.borderSolid),
            shadowElevation = 12.dp,
        ) {
            dockContent()
        }
    }
}

@Composable
private fun DockKeycapItem(
    icon: ImageVector,
    label: String,
    active: Boolean,
    showSpinner: Boolean = false,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = BanksalTheme.colors
    val neu = BanksalTheme.isNeumorphism
    val itemMod = if (neu && active) {
        modifier
            .height(44.dp)
            .neuRecessed(
                cornerRadius = 15.dp,
                depth = 4.dp,
                backgroundColor = if (c.isDark) c.low else c.lowest,
                tintOverlay = c.accent.copy(alpha = if (c.isDark) 0.08f else 0.06f),
                shadowColor = c.neuRecessShadow,
                highlightColor = c.neuRecessHighlight,
                borderColor = c.accentBorder,
                borderWidth = 1.2.dp,
            )
            .clip(RoundedCornerShape(15.dp))
            .clickable(onClick = onClick)
    } else {
        modifier
            .height(if (neu) 44.dp else 42.dp)
            .clip(RoundedCornerShape(15.dp))
            .background(if (active) c.accentSoft else Color.Transparent)
            .border(
                width = if (active) 1.dp else 0.dp,
                color = if (active) c.accentBorder else Color.Transparent,
                shape = RoundedCornerShape(15.dp),
            )
            .clickable(onClick = onClick)
    }
    Box(
        modifier = itemMod,
        contentAlignment = Alignment.Center,
    ) {
        Row(
            modifier = Modifier.fillMaxSize(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.Center,
        ) {
            if (showSpinner) {
                CircularProgressIndicator(
                    color = if (active) c.accent else c.vault,
                    strokeWidth = 2.dp,
                    modifier = Modifier.size(16.dp),
                )
            } else {
                Icon(
                    imageVector = icon,
                    contentDescription = label,
                    tint = if (active) c.accent else c.soft,
                    modifier = Modifier.size(18.dp),
                )
            }
            Spacer(Modifier.width(6.dp))
            Text(
                text = label,
                color = if (active) c.accent else c.soft,
                fontSize = 12.5.sp,
                fontWeight = if (active) FontWeight.Bold else FontWeight.SemiBold,
                maxLines = 1,
            )
        }
    }
}
