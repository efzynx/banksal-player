package id.banksal.player.core

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbManager
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.os.Build
import java.util.Locale

data class DetectedOutputRoute(
    val profileKey: String,
    val displayName: String,
    val outputKind: String, // "usb_dac" | "bluetooth" | "wired" | "speaker"
    val directHwId: String = "",
    val hasUsbPermission: Boolean = true,
    val usbDevice: UsbDevice? = null,
)

/**
 * Detektor hotplug USB DAC UAC1/UAC2 & rute output aktif (Bluetooth TWS / Kabel / Speaker)
 * untuk otomatisasi Bit-Perfect & profil aman per perangkat (Fase 9).
 */
object UsbDacHotplugManager {
    const val ACTION_USB_PERMISSION = "id.banksal.player.USB_PERMISSION"

    fun isUacAudioDevice(device: UsbDevice?): Boolean {
        if (device == null) return false
        for (i in 0 until device.interfaceCount) {
            val iface = device.getInterface(i)
            // USB Audio Class (1) + AudioStreaming Subclass (2)
            if (iface.interfaceClass == 1 && iface.interfaceSubclass == 2) {
                return true
            }
        }
        return false
    }

    fun inspectUsbDevice(usbManager: UsbManager, device: UsbDevice): DetectedOutputRoute? {
        if (!isUacAudioDevice(device)) return null
        val vid = String.format(Locale.US, "%04x", device.vendorId and 0xFFFF)
        val pid = String.format(Locale.US, "%04x", device.productId and 0xFFFF)
        val name = device.productName?.trim()?.takeIf { it.isNotEmpty() }
            ?: device.manufacturerName?.trim()?.takeIf { it.isNotEmpty() }
            ?: "USB Audio DAC ($vid:$pid)"
        return DetectedOutputRoute(
            profileKey = "usb:$vid:$pid",
            displayName = name,
            outputKind = "usb_dac",
            directHwId = "usb_direct:${device.deviceName}",
            hasUsbPermission = usbManager.hasPermission(device),
            usbDevice = device,
        )
    }

    fun inspectConnectedUsbDac(context: Context): DetectedOutputRoute? {
        val usbMgr = context.getSystemService(Context.USB_SERVICE) as? UsbManager ?: return null
        val list = try {
            usbMgr.deviceList.values
        } catch (_: Throwable) {
            return null
        }
        for (dev in list) {
            val route = inspectUsbDevice(usbMgr, dev)
            if (route != null) return route
        }
        return null
    }

    fun detectCurrentOutputRoute(context: Context): DetectedOutputRoute {
        val usbRoute = inspectConnectedUsbDac(context)
        if (usbRoute != null && usbRoute.hasUsbPermission) {
            return usbRoute
        }
        val am = context.getSystemService(Context.AUDIO_SERVICE) as? AudioManager
        val outputs = try {
            am?.getDevices(AudioManager.GET_DEVICES_OUTPUTS).orEmpty()
        } catch (_: Throwable) {
            emptyArray()
        }
        val bt = outputs.firstOrNull { d ->
            d.type == AudioDeviceInfo.TYPE_BLUETOOTH_A2DP ||
                (Build.VERSION.SDK_INT >= 31 && (d.type == AudioDeviceInfo.TYPE_BLE_HEADSET || d.type == AudioDeviceInfo.TYPE_BLE_SPEAKER)) ||
                d.type == AudioDeviceInfo.TYPE_HEARING_AID
        }
        if (bt != null) {
            val rawName = bt.productName?.toString()?.trim()?.takeIf { it.isNotEmpty() } ?: "Bluetooth Audio"
            val normKey = rawName.lowercase(Locale.US).replace(Regex("[^a-z0-9]+"), "_").trim('_').ifEmpty { "default" }
            return DetectedOutputRoute(
                profileKey = "bt:$normKey",
                displayName = rawName,
                outputKind = "bluetooth",
                directHwId = "auto",
            )
        }
        val wired = outputs.firstOrNull { d ->
            d.type == AudioDeviceInfo.TYPE_WIRED_HEADSET || d.type == AudioDeviceInfo.TYPE_WIRED_HEADPHONES
        }
        if (wired != null) {
            return DetectedOutputRoute(
                profileKey = "wired:headset",
                displayName = "Headphone Kabel",
                outputKind = "wired",
                directHwId = "auto",
            )
        }
        return DetectedOutputRoute(
            profileKey = "speaker:builtin",
            displayName = "Speaker Perangkat",
            outputKind = "speaker",
            directHwId = "auto",
        )
    }

    fun requestUsbPermission(context: Context, device: UsbDevice) {
        val usbMgr = context.getSystemService(Context.USB_SERVICE) as? UsbManager ?: return
        if (usbMgr.hasPermission(device)) return
        val intent = Intent(ACTION_USB_PERMISSION).apply {
            setPackage(context.packageName)
        }
        val flags = if (Build.VERSION.SDK_INT >= 31) {
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE
        } else {
            PendingIntent.FLAG_UPDATE_CURRENT
        }
        val pi = PendingIntent.getBroadcast(context, 4901, intent, flags)
        try {
            usbMgr.requestPermission(device, pi)
        } catch (_: Throwable) {
        }
    }
}
