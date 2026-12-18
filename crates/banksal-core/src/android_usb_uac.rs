//! Driver USB-OTG Audio Class (UAC 1.0 & UAC 2.0) murni Rust untuk Android.
//!
//! Membuka USB DAC secara langsung lewat Android `UsbManager` (JNI) -> kernel `usbdevfs`
//! Isochronous OUT + Explicit Feedback IN, sehingga 100% melewati Android AudioFlinger
//! dan menghasilkan Bit-Perfect sejati di Android 8–16 (termasuk ROM yang menolak AAudio MMAP Exclusive).

use std::ffi::c_void;
use std::mem::size_of;
use std::os::fd::RawFd;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{anyhow, Context};
use jni::objects::{GlobalRef, JByteArray, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};

use crate::audio::{PcmQueue, SharedState};
use crate::models::DacDeviceInfo;
use crate::uac_descriptors::{
    decode_uac_feedback, pack_pcm_samples, parse_uac2_sample_rate_ranges, parse_uac2_volume_ranges,
    parse_uac_descriptors, perceptual_software_gain, pick_uac2_rate, select_best_alt,
    snap_uac_q88_to_ranges, volume_linear_to_uac_q88_multi, UacDeviceConfig, UacStreamAlt,
    UacVersion, UacVolumeFeature, UacVolumeRange,
};

// ── Linux uapi/linux/usbdevice_fs.h (64-bit aarch64 ABI) ────────────────────

const IOC_NONE: u32 = 0;
const IOC_WRITE: u32 = 1;
const IOC_READ: u32 = 2;

const fn ioc(dir: u32, typ: u8, nr: u8, size: usize) -> libc::c_int {
    ((dir << 30) | ((size as u32) << 16) | ((typ as u32) << 8) | (nr as u32)) as libc::c_int
}

#[repr(C)]
struct UsbdevfsCtrlTransfer {
    b_request_type: u8,
    b_request: u8,
    w_value: u16,
    w_index: u16,
    w_length: u16,
    timeout: u32,
    _pad: u32,
    data: *mut c_void,
}

#[repr(C)]
struct UsbdevfsSetInterface {
    interface: u32,
    altsetting: u32,
}

#[repr(C)]
struct UsbdevfsIoctl {
    ifno: i32,
    ioctl_code: i32,
    data: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct UsbdevfsIsoPacketDesc {
    length: u32,
    actual_length: u32,
    status: u32,
}

#[repr(C)]
struct UsbdevfsUrbHeader {
    typ: u8,
    endpoint: u8,
    status: i32,
    flags: u32,
    buffer: *mut c_void,
    buffer_length: i32,
    actual_length: i32,
    start_frame: i32,
    number_of_packets: i32,
    error_count: i32,
    signr: u32,
    usercontext: *mut c_void,
}

const MAX_ISO_PACKETS: usize = 32;

#[repr(C)]
struct IsoUrbBlock {
    header: UsbdevfsUrbHeader,
    iso_frame_desc: [UsbdevfsIsoPacketDesc; MAX_ISO_PACKETS],
}

const USBDEVFS_URB_TYPE_ISO: u8 = 0;
const USBDEVFS_URB_ISO_ASAP: u32 = 0x02;

const USBDEVFS_CONTROL: libc::c_int =
    ioc(IOC_READ | IOC_WRITE, b'U', 0, size_of::<UsbdevfsCtrlTransfer>());
const USBDEVFS_SETINTERFACE: libc::c_int =
    ioc(IOC_READ, b'U', 4, size_of::<UsbdevfsSetInterface>());
const USBDEVFS_SUBMITURB: libc::c_int =
    ioc(IOC_READ, b'U', 10, size_of::<UsbdevfsUrbHeader>());
const USBDEVFS_DISCARDURB: libc::c_int = ioc(IOC_NONE, b'U', 11, 0);
const USBDEVFS_REAPURBNDELAY: libc::c_int =
    ioc(IOC_WRITE, b'U', 13, size_of::<*mut c_void>());
const USBDEVFS_IOCTL: libc::c_int =
    ioc(IOC_READ | IOC_WRITE, b'U', 18, size_of::<UsbdevfsIoctl>());
const USBDEVFS_CONNECT: libc::c_int = ioc(IOC_NONE, b'U', 23, 0);
const USBDEVFS_GET_SPEED: libc::c_int = ioc(IOC_NONE, b'U', 31, 0);

static LAST_USB_DIRECT_RELEASE_MS: AtomicU64 = AtomicU64::new(0);

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn mark_usb_direct_released() {
    LAST_USB_DIRECT_RELEASE_MS.store(now_epoch_ms(), Ordering::SeqCst);
}

pub fn ms_since_last_release() -> u64 {
    let last = LAST_USB_DIRECT_RELEASE_MS.load(Ordering::SeqCst);
    if last == 0 {
        return u64::MAX;
    }
    now_epoch_ms().saturating_sub(last)
}

// ── Metadata publik ─────────────────────────────────────────────────────────

pub struct AndroidUsbAudioInfo {
    pub sample_rate: u32,
    pub channels: usize,
    pub bit_depth: u32,
    pub format_label: String,
    pub api_label: String,
    pub device_label: String,
    pub buffer_frames: u32,
    pub uac_version: UacVersion,
}

struct UsbConnectionGuard {
    vm: JavaVM,
    fd: RawFd,
    conn: GlobalRef,
    claimed_ifaces: Vec<GlobalRef>,
    claimed_iface_nums: Vec<u8>,
    stream_iface: u8,
}

impl UsbConnectionGuard {
    fn release_and_close(&mut self, reattach_for_os: bool) {
        // 1. Kembalikan AudioStreaming ke Alternate Setting 0 (zero-bandwidth idle)
        let _ = usb_set_interface(self.fd, self.stream_iface, 0);

        // 2. Lepas seluruh interface dalam urutan terbalik lewat UsbDeviceConnection
        // (mengikuti pola bersih libusb di BitChord — TANPA USBDEVFS_RESET yang merusak snd-usb-audio!)
        if let Ok(mut env) = self.vm.attach_current_thread() {
            for iface in self.claimed_ifaces.iter().rev() {
                let _ = env.call_method(
                    self.conn.as_obj(),
                    "releaseInterface",
                    "(Landroid/hardware/usb/UsbInterface;)Z",
                    &[JValue::Object(iface.as_obj())],
                );
                let _ = env.exception_clear();
            }

            // 3. Re-attach kernel driver `snd-usb-audio` agar audio sistem Android kembali normal
            if reattach_for_os {
                for &ifno in &self.claimed_iface_nums {
                    let mut cmd = UsbdevfsIoctl {
                        ifno: ifno as i32,
                        ioctl_code: USBDEVFS_CONNECT,
                        data: std::ptr::null_mut(),
                    };
                    unsafe {
                        libc::ioctl(self.fd, USBDEVFS_IOCTL, &mut cmd as *mut UsbdevfsIoctl);
                    }
                }
            }

            // 4. Tutup UsbDeviceConnection (menutup fd secara bersih agar AudioService Android
            // segera mendeteksi AUDIO_DEVICE_OUT_USB_HEADSET tanpa mereset port USB)
            let _ = env.call_method(self.conn.as_obj(), "close", "()V", &[]);
            let _ = env.exception_clear();
            if reattach_for_os {
                mark_usb_direct_released();
            }
        }
    }
}

pub struct AndroidUsbUacStream {
    stop_flag: Arc<AtomicBool>,
    reset_on_drop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    guard: Option<UsbConnectionGuard>,
}

impl AndroidUsbUacStream {
    /// Tentukan apakah pelepasan stream ini perlu melakukan soft USB reset untuk mengembalikan
    /// DAC ke Android AudioService (`true` saat stop/matikan Bit-Perfect/pindah app; `false` saat
    /// langsung ganti lagu tetap di mode USB Direct).
    pub fn set_reset_on_drop(&self, reset: bool) {
        self.reset_on_drop.store(reset, Ordering::SeqCst);
    }
}

impl Drop for AndroidUsbUacStream {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        let reset = self.reset_on_drop.load(Ordering::SeqCst);
        if let Some(mut guard) = self.guard.take() {
            guard.release_and_close(reset);
        }
    }
}

// ── JNI Helpers (UsbManager) ────────────────────────────────────────────────

fn get_vm_and_activity() -> anyhow::Result<(JavaVM, *mut c_void)> {
    let ctx = ndk_context::android_context();
    let vm_ptr = ctx.vm();
    let act_ptr = ctx.context();
    if vm_ptr.is_null() || act_ptr.is_null() {
        return Err(anyhow!("Konteks Android JNI belum siap"));
    }
    let vm = unsafe { JavaVM::from_raw(vm_ptr.cast()) }
        .context("Gagal mengikat JavaVM Android")?;
    Ok((vm, act_ptr))
}

fn get_usb_manager<'a>(env: &mut JNIEnv<'a>, activity: &JObject<'a>) -> anyhow::Result<JObject<'a>> {
    let svc = env.new_string("usb")?;
    let mgr = env
        .call_method(
            activity,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[JValue::Object(&svc)],
        )?
        .l()?;
    if mgr.is_null() {
        return Err(anyhow!("Android UsbManager tidak tersedia di perangkat ini"));
    }
    Ok(mgr)
}

fn jstring_opt(env: &mut JNIEnv<'_>, obj: JObject<'_>) -> Option<String> {
    if obj.is_null() {
        return None;
    }
    let s: JString<'_> = obj.into();
    env.get_string(&s)
        .ok()
        .map(|js| js.to_string_lossy().trim().to_string())
        .filter(|v| !v.is_empty())
}

fn is_usb_audio_device(env: &mut JNIEnv<'_>, dev: &JObject<'_>) -> bool {
    let count = match env.call_method(dev, "getInterfaceCount", "()I", &[]) {
        Ok(v) => v.i().unwrap_or(0),
        Err(_) => {
            let _ = env.exception_clear();
            return false;
        }
    };
    for i in 0..count {
        let iface = match env.call_method(
            dev,
            "getInterface",
            "(I)Landroid/hardware/usb/UsbInterface;",
            &[JValue::Int(i)],
        ) {
            Ok(v) => match v.l() {
                Ok(o) if !o.is_null() => o,
                _ => continue,
            },
            Err(_) => {
                let _ = env.exception_clear();
                continue;
            }
        };
        let cls = env
            .call_method(&iface, "getInterfaceClass", "()I", &[])
            .ok()
            .and_then(|v| v.i().ok())
            .unwrap_or(-1);
        let sub = env
            .call_method(&iface, "getInterfaceSubclass", "()I", &[])
            .ok()
            .and_then(|v| v.i().ok())
            .unwrap_or(-1);
        if cls == 1 && sub == 2 {
            return true;
        }
    }
    false
}

/// Memindai seluruh USB Audio DAC yang terhubung ke port USB-C / OTG Android via `UsbManager`.
pub fn list_usb_audio_devices() -> Vec<DacDeviceInfo> {
    let Ok((vm, act_ptr)) = get_vm_and_activity() else {
        return Vec::new();
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return Vec::new();
    };
    let activity = unsafe { JObject::from_raw(act_ptr.cast()) };
    let Ok(usb_mgr) = get_usb_manager(&mut env, &activity) else {
        let _ = env.exception_clear();
        return Vec::new();
    };

    let Ok(dev_map) = env
        .call_method(&usb_mgr, "getDeviceList", "()Ljava/util/HashMap;", &[])
        .and_then(|v| v.l())
    else {
        let _ = env.exception_clear();
        return Vec::new();
    };
    if dev_map.is_null() {
        return Vec::new();
    }

    let Ok(values) = env
        .call_method(&dev_map, "values", "()Ljava/util/Collection;", &[])
        .and_then(|v| v.l())
    else {
        let _ = env.exception_clear();
        return Vec::new();
    };
    let Ok(iter) = env
        .call_method(&values, "iterator", "()Ljava/util/Iterator;", &[])
        .and_then(|v| v.l())
    else {
        let _ = env.exception_clear();
        return Vec::new();
    };

    let mut out = Vec::new();
    while env
        .call_method(&iter, "hasNext", "()Z", &[])
        .ok()
        .and_then(|v| v.z().ok())
        .unwrap_or(false)
    {
        let Ok(dev) = env
            .call_method(&iter, "next", "()Ljava/lang/Object;", &[])
            .and_then(|v| v.l())
        else {
            let _ = env.exception_clear();
            break;
        };
        if dev.is_null() || !is_usb_audio_device(&mut env, &dev) {
            continue;
        }

        let dev_name = env
            .call_method(&dev, "getDeviceName", "()Ljava/lang/String;", &[])
            .ok()
            .and_then(|v| v.l().ok())
            .and_then(|o| jstring_opt(&mut env, o))
            .unwrap_or_default();
        if dev_name.is_empty() {
            continue;
        }
        let prod_name = env
            .call_method(&dev, "getProductName", "()Ljava/lang/String;", &[])
            .ok()
            .and_then(|v| v.l().ok())
            .and_then(|o| jstring_opt(&mut env, o))
            .or_else(|| {
                env.call_method(&dev, "getManufacturerName", "()Ljava/lang/String;", &[])
                    .ok()
                    .and_then(|v| v.l().ok())
                    .and_then(|o| jstring_opt(&mut env, o))
            })
            .unwrap_or_else(|| "USB Audio DAC".to_string());

        let vid = env
            .call_method(&dev, "getVendorId", "()I", &[])
            .ok()
            .and_then(|v| v.i().ok())
            .unwrap_or(0);
        let pid = env
            .call_method(&dev, "getProductId", "()I", &[])
            .ok()
            .and_then(|v| v.i().ok())
            .unwrap_or(0);

        let has_perm = env
            .call_method(
                &usb_mgr,
                "hasPermission",
                "(Landroid/hardware/usb/UsbDevice;)Z",
                &[JValue::Object(&dev)],
            )
            .ok()
            .and_then(|v| v.z().ok())
            .unwrap_or(false);

        let vid_hex = format!("{:04x}", vid & 0xFFFF);
        let pid_hex = format!("{:04x}", pid & 0xFFFF);
        let _ = env.exception_clear();
        out.push(DacDeviceInfo {
            hw_id: format!("usb_direct:{dev_name}"),
            name: format!("USB Direct (UAC) · {prod_name}"),
            subtitle: format!(
                "Bypass AudioFlinger · {vid_hex}:{pid_hex} · {}",
                if has_perm { "Izin USB aktif" } else { "Minta izin USB saat play" }
            ),
            rates_label: "Bit-Perfect UAC".to_string(),
            is_usb: true,
            profile_key: format!("usb:{vid_hex}:{pid_hex}"),
        });
    }

    out
}

fn find_usb_audio_device<'a>(
    env: &mut JNIEnv<'a>,
    usb_mgr: &JObject<'a>,
    target_path: Option<&str>,
) -> anyhow::Result<(JObject<'a>, String)> {
    let dev_map = env
        .call_method(usb_mgr, "getDeviceList", "()Ljava/util/HashMap;", &[])?
        .l()?;
    if dev_map.is_null() {
        return Err(anyhow!("Tidak ada perangkat USB terhubung"));
    }
    let values = env
        .call_method(&dev_map, "values", "()Ljava/util/Collection;", &[])?
        .l()?;
    let iter = env
        .call_method(&values, "iterator", "()Ljava/util/Iterator;", &[])?
        .l()?;

    while env
        .call_method(&iter, "hasNext", "()Z", &[])?
        .z()?
    {
        let dev = env
            .call_method(&iter, "next", "()Ljava/lang/Object;", &[])?
            .l()?;
        if dev.is_null() || !is_usb_audio_device(env, &dev) {
            continue;
        }
        let dev_name = env
            .call_method(&dev, "getDeviceName", "()Ljava/lang/String;", &[])
            .ok()
            .and_then(|v| v.l().ok())
            .and_then(|o| jstring_opt(env, o))
            .unwrap_or_default();

        if let Some(wanted) = target_path {
            if dev_name != wanted {
                continue;
            }
        }

        let prod_name = env
            .call_method(&dev, "getProductName", "()Ljava/lang/String;", &[])
            .ok()
            .and_then(|v| v.l().ok())
            .and_then(|o| jstring_opt(env, o))
            .or_else(|| {
                env.call_method(&dev, "getManufacturerName", "()Ljava/lang/String;", &[])
                    .ok()
                    .and_then(|v| v.l().ok())
                    .and_then(|o| jstring_opt(env, o))
            })
            .unwrap_or_else(|| "USB Audio DAC".to_string());

        return Ok((dev, prod_name));
    }

    Err(anyhow!("USB Audio DAC tidak ditemukan di port OTG"))
}

fn ensure_usb_permission<'a>(
    env: &mut JNIEnv<'a>,
    activity: &JObject<'a>,
    usb_mgr: &JObject<'a>,
    dev: &JObject<'a>,
) -> anyhow::Result<()> {
    let has_perm = env
        .call_method(
            usb_mgr,
            "hasPermission",
            "(Landroid/hardware/usb/UsbDevice;)Z",
            &[JValue::Object(dev)],
        )?
        .z()?;
    if has_perm {
        return Ok(());
    }

    // Minta izin akses USB DAC melalui dialog sistem Android
    let action = env.new_string("id.banksal.player.USB_PERMISSION")?;
    let intent = env.new_object(
        "android/content/Intent",
        "(Ljava/lang/String;)V",
        &[JValue::Object(&action)],
    )?;
    if let Ok(pkg_val) = env.call_method(activity, "getPackageName", "()Ljava/lang/String;", &[]) {
        if let Ok(pkg_obj) = pkg_val.l() {
            let _ = env.call_method(
                &intent,
                "setPackage",
                "(Ljava/lang/String;)Landroid/content/Intent;",
                &[JValue::Object(&pkg_obj)],
            );
        }
    }
    let _ = env.exception_clear();

    let sdk_int = env
        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
        .ok()
        .and_then(|v| v.i().ok())
        .unwrap_or(30);
    // FLAG_MUTABLE (0x0200_0000) wajib pada SDK >= 31 untuk PendingIntent yang dimodifikasi UsbManager
    let pi_flags: i32 = if sdk_int >= 31 { 0x0200_0000 } else { 0 };

    let pi = env
        .call_static_method(
            "android/app/PendingIntent",
            "getBroadcast",
            "(Landroid/content/Context;ILandroid/content/Intent;I)Landroid/app/PendingIntent;",
            &[
                JValue::Object(activity),
                JValue::Int(0),
                JValue::Object(&intent),
                JValue::Int(pi_flags),
            ],
        )?
        .l()?;

    env.call_method(
        usb_mgr,
        "requestPermission",
        "(Landroid/hardware/usb/UsbDevice;Landroid/app/PendingIntent;)V",
        &[JValue::Object(dev), JValue::Object(&pi)],
    )?;

    // Tunggu hingga 12 detik agar pengguna sempat menekan "OK / Izinkan" pada dialog USB Android
    let deadline = Instant::now() + Duration::from_secs(12);
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(220));
        let granted = env
            .call_method(
                usb_mgr,
                "hasPermission",
                "(Landroid/hardware/usb/UsbDevice;)Z",
                &[JValue::Object(dev)],
            )
            .ok()
            .and_then(|v| v.z().ok())
            .unwrap_or(false);
        if granted {
            return Ok(());
        }
    }

    Err(anyhow!(
        "Izin USB DAC belum diberikan — ketuk OK pada dialog izin USB Android lalu putar ulang"
    ))
}

/// Meminta izin USB DAC secara eksplisit (dipanggil saat user memilih perangkat USB Direct di Setelan).
pub fn request_usb_dac_permission(hw_id: &str) -> anyhow::Result<bool> {
    let target = hw_id.strip_prefix("usb_direct:").filter(|s| !s.is_empty());
    let (vm, act_ptr) = get_vm_and_activity()?;
    let mut env = vm.attach_current_thread()?;
    let activity = unsafe { JObject::from_raw(act_ptr.cast()) };
    let usb_mgr = get_usb_manager(&mut env, &activity)?;
    let (dev, _) = find_usb_audio_device(&mut env, &usb_mgr, target)?;
    ensure_usb_permission(&mut env, &activity, &usb_mgr, &dev)?;
    Ok(true)
}

// ── Linux usbdevfs Control & Isochronous Helpers ────────────────────────────

fn usb_control_transfer(
    fd: RawFd,
    req_type: u8,
    request: u8,
    value: u16,
    index: u16,
    data: &mut [u8],
    timeout_ms: u32,
) -> anyhow::Result<usize> {
    let mut ctrl = UsbdevfsCtrlTransfer {
        b_request_type: req_type,
        b_request: request,
        w_value: value,
        w_index: index,
        w_length: data.len() as u16,
        timeout: timeout_ms,
        _pad: 0,
        data: if data.is_empty() {
            std::ptr::null_mut()
        } else {
            data.as_mut_ptr().cast()
        },
    };
    let ret = unsafe { libc::ioctl(fd, USBDEVFS_CONTROL, &mut ctrl as *mut UsbdevfsCtrlTransfer) };
    if ret < 0 {
        let err = std::io::Error::last_os_error();
        return Err(anyhow!(
            "USB control gagal (reqType=0x{req_type:02x} req=0x{request:02x} val=0x{value:04x} idx=0x{index:04x}): {err}"
        ));
    }
    Ok(ret as usize)
}

fn usb_set_interface(fd: RawFd, interface: u8, altsetting: u8) -> anyhow::Result<()> {
    let mut si = UsbdevfsSetInterface {
        interface: interface as u32,
        altsetting: altsetting as u32,
    };
    let ret = unsafe { libc::ioctl(fd, USBDEVFS_SETINTERFACE, &mut si as *mut UsbdevfsSetInterface) };
    if ret < 0 {
        let err = std::io::Error::last_os_error();
        return Err(anyhow!(
            "USB SET_INTERFACE(iface={interface}, alt={altsetting}) gagal: {err}"
        ));
    }
    Ok(())
}

fn usb_get_speed(fd: RawFd) -> i32 {
    let ret = unsafe { libc::ioctl(fd, USBDEVFS_GET_SPEED) };
    if ret <= 0 {
        2 // Default Full-Speed bila kernel tidak mendukung ioctl ini
    } else {
        ret
    }
}

fn configure_sample_rate(
    fd: RawFd,
    cfg: &UacDeviceConfig,
    alt: &UacStreamAlt,
    desired_rate: u32,
) -> anyhow::Result<u32> {
    match alt.uac_version {
        UacVersion::Uac2 => {
            let clock_id = cfg
                .clock_source_id
                .ok_or_else(|| anyhow!("UAC2 Clock Source tidak ditemukan pada deskriptor DAC"))?;
            let w_index = ((clock_id as u16) << 8) | (cfg.ac_interface as u16);

            // 1. Query rentang sample rate yang didukung DAC (CS_SAM_FREQ_CONTROL = 0x01, RANGE = 0x02)
            let mut range_buf = vec![0u8; 258];
            let target_rate = match usb_control_transfer(
                fd,
                0xA1,
                0x02,
                0x0100,
                w_index,
                &mut range_buf,
                500,
            ) {
                Ok(n) if n >= 2 => {
                    let ranges = parse_uac2_sample_rate_ranges(&range_buf[..n]);
                    pick_uac2_rate(&ranges, desired_rate).unwrap_or(desired_rate)
                }
                _ => desired_rate,
            };

            // 2. Kunci clock hardware DAC ke sample rate target (CUR = 0x01)
            let mut rate_bytes = target_rate.to_le_bytes();
            usb_control_transfer(fd, 0x21, 0x01, 0x0100, w_index, &mut rate_bytes, 500)
                .with_context(|| format!("Gagal mengunci UAC2 clock ke {target_rate} Hz"))?;

            // 3. Verifikasi pembacaan clock balik dari DAC (best-effort)
            let mut readback = [0u8; 4];
            if let Ok(4) = usb_control_transfer(fd, 0xA1, 0x01, 0x0100, w_index, &mut readback, 300) {
                let actual = u32::from_le_bytes(readback);
                if actual >= 8000 && actual <= 768_000 {
                    return Ok(actual);
                }
            }
            Ok(target_rate)
        }
        UacVersion::Uac1 => {
            let target_rate = alt.best_uac1_rate(desired_rate).unwrap_or(desired_rate);
            let mut rate3 = [
                (target_rate & 0xFF) as u8,
                ((target_rate >> 8) & 0xFF) as u8,
                ((target_rate >> 16) & 0xFF) as u8,
            ];
            // UAC1 SET_CUR SAMPLING_FREQ_CONTROL ke Isochronous OUT endpoint
            let _ = usb_control_transfer(
                fd,
                0x22,
                0x01,
                0x0100,
                alt.out_ep as u16,
                &mut rate3,
                500,
            );
            Ok(target_rate)
        }
    }
}

/// Pastikan Feature Unit DAC tidak dalam kondisi mute dan berada pada level penuh (0 dB)
/// saat dilepas dari driver kernel Android.
fn ensure_dac_unmuted(fd: RawFd, cfg: &UacDeviceConfig) {
    let Some(fu_id) = cfg.feature_unit_id else {
        return;
    };
    let w_index = ((fu_id as u16) << 8) | (cfg.ac_interface as u16);
    // Unmute master channel 0 (FU_MUTE_CONTROL = 0x01, channel = 0x00 -> wValue = 0x0100)
    let mut unmute = [0u8; 1];
    let _ = usb_control_transfer(fd, 0x21, 0x01, 0x0100, w_index, &mut unmute, 200);
    // Unmute channel 1 & 2 juga (beberapa dongle pakai per-channel mute)
    let _ = usb_control_transfer(fd, 0x21, 0x01, 0x0101, w_index, &mut unmute, 200);
    let _ = usb_control_transfer(fd, 0x21, 0x01, 0x0102, w_index, &mut unmute, 200);
}

#[derive(Clone)]
struct DacHwVolumeSession {
    feature: UacVolumeFeature,
    ranges_per_ch: Vec<Vec<UacVolumeRange>>,
    original_q88: Vec<i16>,
}

/// Membaca rentang volume hardware untuk satu channel menggunakan protokol 2-langkah standar UAC2
/// (2 byte `wNumSubRanges` -> `2 + 6 * count` byte) atau `GET_MIN/GET_MAX/GET_RES` UAC1.
fn query_channel_volume_ranges(
    fd: RawFd,
    uac_version: UacVersion,
    ac_iface: u8,
    fu_id: u8,
    ch: u8,
) -> Option<Vec<UacVolumeRange>> {
    let w_index = ((fu_id as u16) << 8) | (ac_iface as u16);
    let w_val = 0x0200u16 | (ch as u16);
    match uac_version {
        UacVersion::Uac2 => {
            // Langkah 1: minta 2 byte jumlah sub-rentang (banyak DAC USB STALL jika langsung 64 byte!)
            let mut hdr = [0u8; 2];
            if usb_control_transfer(fd, 0xA1, 0x02, w_val, w_index, &mut hdr, 250).ok()? < 2 {
                return None;
            }
            let count = u16::from_le_bytes(hdr) as usize;
            if !(1..=16).contains(&count) {
                return None;
            }
            // Langkah 2: baca tepat `2 + 6 * count` byte
            let mut full = vec![0u8; 2 + 6 * count];
            let n = usb_control_transfer(fd, 0xA1, 0x02, w_val, w_index, &mut full, 250).ok()?;
            let ranges = parse_uac2_volume_ranges(&full[..n]);
            if ranges.is_empty() {
                None
            } else {
                Some(ranges)
            }
        }
        UacVersion::Uac1 => {
            let mut min_b = [0u8; 2];
            let mut max_b = [0u8; 2];
            let mut res_b = [0u8; 2];
            usb_control_transfer(fd, 0xA1, 0x82, w_val, w_index, &mut min_b, 200).ok()?;
            usb_control_transfer(fd, 0xA1, 0x83, w_val, w_index, &mut max_b, 200).ok()?;
            let _ = usb_control_transfer(fd, 0xA1, 0x84, w_val, w_index, &mut res_b, 200);
            let min_q88 = i16::from_le_bytes(min_b);
            let max_q88 = i16::from_le_bytes(max_b);
            let res_q88 = u16::from_le_bytes(res_b).max(1);
            if min_q88 == i16::MIN || max_q88 < min_q88 {
                return None;
            }
            Some(vec![UacVolumeRange {
                min_q88,
                max_q88,
                res_q88,
            }])
        }
    }
}

/// Membaca balik level volume hardware DAC saat ini (`GET_CUR FU_VOLUME_CONTROL`).
fn read_dac_hw_volume_cur(
    fd: RawFd,
    uac_version: UacVersion,
    ac_iface: u8,
    fu_id: u8,
    ch: u8,
) -> Option<i16> {
    let w_index = ((fu_id as u16) << 8) | (ac_iface as u16);
    let w_val = 0x0200u16 | (ch as u16);
    let req = match uac_version {
        UacVersion::Uac2 => 0x01,
        UacVersion::Uac1 => 0x81,
    };
    let mut buf = [0u8; 2];
    match usb_control_transfer(fd, 0xA1, req, w_val, w_index, &mut buf, 180) {
        Ok(2) => Some(i16::from_le_bytes(buf)),
        _ => None,
    }
}

/// Menulis target Q8.8 ke setiap channel terkontrol lalu memverifikasi `GET_CUR` read-back (seperti BitChord/Mornye).
fn write_dac_hw_targets_verified(
    fd: RawFd,
    sess: &DacHwVolumeSession,
    targets: &[i16],
    verify_readback: bool,
) -> Option<i16> {
    let w_index = ((sess.feature.unit_id as u16) << 8) | (sess.feature.ac_interface as u16);
    let mut loudest = i16::MIN;
    for (idx, &ch) in sess.feature.channels.iter().enumerate() {
        let raw_target = *targets.get(idx).or_else(|| targets.first())?;
        let val = if raw_target == i16::MIN {
            raw_target
        } else {
            snap_uac_q88_to_ranges(raw_target, &sess.ranges_per_ch[idx])?
        };
        let w_val = 0x0200u16 | (ch as u16);
        let mut bytes = val.to_le_bytes();
        usb_control_transfer(fd, 0x21, 0x01, w_val, w_index, &mut bytes, 150).ok()?;
        let actual = if verify_readback {
            let rb = read_dac_hw_volume_cur(
                fd,
                sess.feature.uac_version,
                sess.feature.ac_interface,
                sess.feature.unit_id,
                ch,
            )?;
            let step_tol = sess.ranges_per_ch[idx]
                .first()
                .map(|r| (r.res_q88 as i32) * 2 + 64)
                .unwrap_or(256);
            if (rb as i32 - val as i32).abs() > step_tol {
                return None;
            }
            rb
        } else {
            val
        };
        if actual > loudest {
            loudest = actual;
        }
    }
    Some(loudest)
}

/// Menerapkan volume aplikasi (`0.0..=1.0`) + status mute langsung ke chip DAC Feature Unit.
/// Mengembalikan `Some(actual_q88)` bila DAC menerima perubahan dengan sukses.
fn apply_dac_hw_volume_session(
    fd: RawFd,
    sess: &DacHwVolumeSession,
    linear_vol: f32,
    muted: bool,
    verify_readback: bool,
) -> Option<i16> {
    let w_index = ((sess.feature.unit_id as u16) << 8) | (sess.feature.ac_interface as u16);
    let mut mute_byte = [if muted { 1u8 } else { 0u8 }];
    let _ = usb_control_transfer(fd, 0x21, 0x01, 0x0100, w_index, &mut mute_byte, 120);
    for &ch in &sess.feature.channels {
        if ch != 0 {
            let mut mb = [if muted { 1u8 } else { 0u8 }];
            let _ = usb_control_transfer(fd, 0x21, 0x01, 0x0100u16 | (ch as u16), w_index, &mut mb, 120);
        }
    }
    if muted {
        let min_q88 = sess
            .ranges_per_ch
            .first()
            .and_then(|rs| rs.iter().map(|r| r.min_q88).min())
            .unwrap_or(-20480);
        return Some(min_q88);
    }
    let targets: Vec<i16> = sess
        .ranges_per_ch
        .iter()
        .map(|rs| volume_linear_to_uac_q88_multi(linear_vol, rs))
        .collect();
    write_dac_hw_targets_verified(fd, sess, &targets, verify_readback)
}

/// Membuka sesi kontrol volume hardware DAC terverifikasi (membaca range 2-langkah + `GET_CUR` awal
/// + menerapkan level awal + verifikasi read-back `GET_CUR`).
fn open_verified_dac_hw_volume(
    fd: RawFd,
    cfg: &UacDeviceConfig,
    mode: &str,
    init_vol: f32,
    init_muted: bool,
) -> Option<(DacHwVolumeSession, i16)> {
    if mode == "software" {
        return None;
    }
    let mut candidates: Vec<UacVolumeFeature> = Vec::new();
    if let Some(vf) = cfg.volume_feature.clone() {
        candidates.push(vf);
    } else if let Some(fu_id) = cfg.feature_unit_id {
        // Fallback jika bmaControls tidak standar: coba master [0] lalu stereo [1, 2]
        candidates.push(UacVolumeFeature {
            unit_id: fu_id,
            ac_interface: cfg.ac_interface,
            uac_version: cfg.uac_version,
            channels: vec![0],
        });
        candidates.push(UacVolumeFeature {
            unit_id: fu_id,
            ac_interface: cfg.ac_interface,
            uac_version: cfg.uac_version,
            channels: vec![1, 2],
        });
    }

    for feat in candidates {
        let mut ranges_per_ch = Vec::with_capacity(feat.channels.len());
        let mut original_q88 = Vec::with_capacity(feat.channels.len());
        let mut ok = true;
        for &ch in &feat.channels {
            let Some(rs) = query_channel_volume_ranges(
                fd,
                feat.uac_version,
                feat.ac_interface,
                feat.unit_id,
                ch,
            ) else {
                ok = false;
                break;
            };
            let min_q = rs.iter().map(|r| r.min_q88).min().unwrap_or(0);
            let max_q = rs.iter().map(|r| r.max_q88).max().unwrap_or(0).min(0);
            // Wajib punya rentang atenuasi nyata minimal 10 dB
            if (max_q as i32 - min_q as i32) < 10 * 256 {
                ok = false;
                break;
            }
            let cur = read_dac_hw_volume_cur(
                fd,
                feat.uac_version,
                feat.ac_interface,
                feat.unit_id,
                ch,
            )
            .unwrap_or(max_q);
            // Bila DAC tertinggal sangat senyap / bisu di dasar rentang (mis. sisa sesi -50 dB)
            // dan DAC ini tak punya knob eksternal Android, kembalikan ke 0 dB penuh (`max_q`)
            // saat kelak dilepas agar mode Shared / aplikasi lain tidak ikut senyap.
            let safe_restore = if cur <= min_q.saturating_add(512) || cur <= -35 * 256 {
                max_q
            } else {
                cur
            };
            ranges_per_ch.push(rs);
            original_q88.push(safe_restore);
        }
        if !ok || ranges_per_ch.is_empty() {
            continue;
        }
        let sess = DacHwVolumeSession {
            feature: feat,
            ranges_per_ch,
            original_q88,
        };
        let verify = mode != "hardware";
        if let Some(actual_q88) = apply_dac_hw_volume_session(fd, &sess, init_vol, init_muted, verify) {
            return Some((sess, actual_q88));
        }
        // Bila gagal read-back, pulihkan volume asli chip DAC agar tidak tertinggal dalam state aneh
        let _ = write_dac_hw_targets_verified(fd, &sess, &sess.original_q88, false);
    }
    None
}

// ── Membuka & Menjalankan Stream Direct USB-OTG Bit-Perfect ─────────────────

pub fn open_android_usb_uac_stream(
    src_rate: u32,
    src_bit_depth: u32,
    desired_channels: usize,
    dac_pref: &str,
    pcm_fmt_pref: &str,
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
) -> anyhow::Result<(AndroidUsbUacStream, AndroidUsbAudioInfo)> {
    let target_path = dac_pref.strip_prefix("usb_direct:").filter(|s| !s.is_empty());

    let (vm, act_ptr) = get_vm_and_activity()?;
    let mut env = vm.attach_current_thread()?;
    let activity = unsafe { JObject::from_raw(act_ptr.cast()) };
    let usb_mgr = get_usb_manager(&mut env, &activity)?;
    let (dev, prod_name) = find_usb_audio_device(&mut env, &usb_mgr, target_path)?;

    ensure_usb_permission(&mut env, &activity, &usb_mgr, &dev)?;

    let conn_obj = env
        .call_method(
            &usb_mgr,
            "openDevice",
            "(Landroid/hardware/usb/UsbDevice;)Landroid/hardware/usb/UsbDeviceConnection;",
            &[JValue::Object(&dev)],
        )?
        .l()?;
    if conn_obj.is_null() {
        return Err(anyhow!("UsbManager.openDevice() mengembalikan null"));
    }

    let fd = env
        .call_method(&conn_obj, "getFileDescriptor", "()I", &[])?
        .i()?;
    if fd < 0 {
        let _ = env.call_method(&conn_obj, "close", "()V", &[]);
        return Err(anyhow!("File descriptor USB tidak valid ({fd})"));
    }

    let raw_desc_obj = env
        .call_method(&conn_obj, "getRawDescriptors", "()[B", &[])?
        .l()?;
    if raw_desc_obj.is_null() {
        let _ = env.call_method(&conn_obj, "close", "()V", &[]);
        return Err(anyhow!("Gagal membaca raw USB descriptors DAC"));
    }
    let raw_desc = env.convert_byte_array(JByteArray::from(raw_desc_obj))?;

    let cfg = match parse_uac_descriptors(&raw_desc) {
        Some(c) => c,
        None => {
            let _ = env.call_method(&conn_obj, "close", "()V", &[]);
            return Err(anyhow!(
                "DAC USB tidak mengekspos AudioStreaming PCM UAC1/UAC2 standar"
            ));
        }
    };

    let best_alt = match select_best_alt(
        &cfg.playback_alts,
        desired_channels,
        src_bit_depth,
        pcm_fmt_pref,
        src_rate,
    ) {
        Some(a) => a.clone(),
        None => {
            let _ = env.call_method(&conn_obj, "close", "()V", &[]);
            return Err(anyhow!("Tidak ada alternate setting PCM yang cocok pada DAC USB"));
        }
    };

    // Claim seluruh interface audio (Control + Streaming) dengan force=true agar `snd-usb-audio` dilepas
    let want_ifaces = cfg.audio_interfaces();
    let iface_count = env.call_method(&dev, "getInterfaceCount", "()I", &[])?.i()?;
    let mut claimed_ifaces = Vec::new();
    let mut claimed_iface_nums = Vec::new();
    let mut seen_ids = Vec::new();

    for i in 0..iface_count {
        let iface = env
            .call_method(
                &dev,
                "getInterface",
                "(I)Landroid/hardware/usb/UsbInterface;",
                &[JValue::Int(i)],
            )?
            .l()?;
        if iface.is_null() {
            continue;
        }
        let id = env.call_method(&iface, "getId", "()I", &[])?.i()? as u8;
        if !want_ifaces.contains(&id) || seen_ids.contains(&id) {
            continue;
        }
        let ok = env
            .call_method(
                &conn_obj,
                "claimInterface",
                "(Landroid/hardware/usb/UsbInterface;Z)Z",
                &[JValue::Object(&iface), JValue::Bool(1)],
            )?
            .z()?;
        if ok {
            seen_ids.push(id);
            claimed_iface_nums.push(id);
            claimed_ifaces.push(env.new_global_ref(&iface)?);
        }
    }

    let conn_global = env.new_global_ref(&conn_obj)?;
    let mut guard = UsbConnectionGuard {
        vm: unsafe { JavaVM::from_raw(ndk_context::android_context().vm().cast()) }?,
        fd,
        conn: conn_global,
        claimed_ifaces,
        claimed_iface_nums,
        stream_iface: best_alt.interface_num,
    };

    if !guard.claimed_iface_nums.contains(&best_alt.interface_num) {
        guard.release_and_close(true);
        return Err(anyhow!(
            "Gagal mengklaim interface USB AudioStreaming ({}) secara eksklusif",
            best_alt.interface_num
        ));
    }

    // Aktifkan alternate setting PCM terbaik dan kunci clock hardware DAC
    let _ = usb_set_interface(fd, best_alt.interface_num, 0);
    if let Err(err) = usb_set_interface(fd, best_alt.interface_num, best_alt.alt_setting) {
        guard.release_and_close(true);
        return Err(err);
    }

    let actual_rate = match configure_sample_rate(fd, &cfg, &best_alt, src_rate) {
        Ok(r) => r,
        Err(err) => {
            guard.release_and_close(true);
            return Err(err);
        }
    };

    ensure_dac_unmuted(fd, &cfg);
    let vol_mode = shared
        .bit_perfect_volume_mode
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| "auto".to_string());
    let init_vol = if shared.bit_perfect_app_volume.load(Ordering::Relaxed) {
        f32::from_bits(shared.volume_bits.load(Ordering::Relaxed))
    } else {
        1.0
    };
    let init_muted = shared.muted.load(Ordering::Relaxed);
    let hw_vol_res = open_verified_dac_hw_volume(fd, &cfg, &vol_mode, init_vol, init_muted);
    let (hw_vol_sess, init_db_q88) = match hw_vol_res {
        Some((s, q88)) => (Some(s), q88 as i32),
        None => {
            // Bila mode software dipilih, pastikan hardware DAC berada di 0 dB penuh agar tidak double-attenuation
            if vol_mode == "software" {
                if let Some((tmp_sess, _)) = open_verified_dac_hw_volume(fd, &cfg, "hardware", 1.0, false) {
                    let _ = apply_dac_hw_volume_session(fd, &tmp_sess, 1.0, false, false);
                }
            }
            (None, 0)
        }
    };
    shared
        .uac_hw_volume_active
        .store(hw_vol_sess.is_some(), Ordering::Relaxed);
    shared
        .uac_hw_volume_db_q88
        .store(init_db_q88, Ordering::Relaxed);
    if let Some(ref sess) = hw_vol_sess {
        let min_q = sess
            .ranges_per_ch
            .first()
            .and_then(|rs| rs.iter().map(|r| r.min_q88).min())
            .unwrap_or(0);
        let max_q = sess
            .ranges_per_ch
            .first()
            .and_then(|rs| rs.iter().map(|r| r.max_q88).max())
            .unwrap_or(0)
            .min(0);
        let step_q = sess
            .ranges_per_ch
            .first()
            .and_then(|rs| rs.first().map(|r| r.res_q88))
            .unwrap_or(0);
        shared.uac_hw_vol_min_q88.store(min_q as i32, Ordering::Relaxed);
        shared.uac_hw_vol_max_q88.store(max_q as i32, Ordering::Relaxed);
        shared.uac_hw_vol_step_q88.store(step_q as u32, Ordering::Relaxed);
        let ch_label = if sess.feature.channels == vec![0] {
            format!("FU#{} · Master [0]", sess.feature.unit_id)
        } else {
            format!("FU#{} · Stereo {:?}", sess.feature.unit_id, sess.feature.channels)
        };
        if let Ok(mut g) = shared.uac_hw_vol_channels.lock() {
            *g = ch_label;
        }
    } else {
        shared.uac_hw_vol_min_q88.store(0, Ordering::Relaxed);
        shared.uac_hw_vol_max_q88.store(0, Ordering::Relaxed);
        shared.uac_hw_vol_step_q88.store(0, Ordering::Relaxed);
        if let Ok(mut g) = shared.uac_hw_vol_channels.lock() {
            g.clear();
        }
    }

    let speed = usb_get_speed(fd);
    let is_high_speed = speed >= 3;
    if let Ok(mut g) = shared.usb_bus_speed.lock() {
        *g = match speed {
            5 | 6 => "SuperSpeed USB 3.x".to_string(),
            3 => "High-Speed USB 2.0 (480 Mbps)".to_string(),
            2 => "Full-Speed USB 1.1 (12 Mbps)".to_string(),
            _ => "USB Audio Direct".to_string(),
        };
    }
    if let Ok(mut g) = shared.usb_sync_mode.lock() {
        let sync_name = match best_alt.sync_type {
            crate::uac_descriptors::SyncType::Async => {
                if best_alt.feedback_ep.is_some() {
                    "Async + Explicit Feedback EP"
                } else {
                    "Asynchronous Isochronous"
                }
            }
            crate::uac_descriptors::SyncType::Adaptive => "Adaptive Isochronous",
            crate::uac_descriptors::SyncType::Sync => "Synchronous Isochronous",
            crate::uac_descriptors::SyncType::None => "Isochronous OUT",
        };
        *g = sync_name.to_string();
    }
    let base_packets_per_sec: u32 = if is_high_speed { 8000 } else { 1000 };
    let interval_shift = best_alt.out_interval.saturating_sub(1).min(4);
    let packets_per_sec = (base_packets_per_sec >> interval_shift).max(1);
    let pkts_per_urb: usize = if packets_per_sec >= 4000 { 32 } else { 8 };
    let num_out_urbs: usize = 6;
    let approx_buf_frames =
        ((actual_rate as u64 * (pkts_per_urb * num_out_urbs) as u64) / packets_per_sec as u64) as u32;

    if let Ok(mut q) = pcm.0.lock() {
        q.channels = best_alt.channels as usize;
    }

    let stop_flag = Arc::new(AtomicBool::new(false));
    let thread_stop = stop_flag.clone();
    let reset_on_drop = Arc::new(AtomicBool::new(true));
    let thread_reset_on_drop = reset_on_drop.clone();
    let alt_for_thread = best_alt.clone();

    let worker = thread::Builder::new()
        .name("banksal-usb-uac-rt".into())
        .spawn(move || {
            run_iso_streaming_loop(
                fd,
                alt_for_thread,
                hw_vol_sess,
                actual_rate,
                is_high_speed,
                packets_per_sec,
                pkts_per_urb,
                num_out_urbs,
                pcm,
                paused,
                shared,
                thread_stop,
                thread_reset_on_drop,
            );
        })
        .map_err(|e| {
            guard.release_and_close(true);
            anyhow!("Gagal menjalankan thread USB Isochronous: {e}")
        })?;

    let info = AndroidUsbAudioInfo {
        sample_rate: actual_rate,
        channels: best_alt.channels as usize,
        bit_depth: best_alt.bit_resolution as u32,
        format_label: best_alt.format_label(),
        api_label: format!("USB Direct ({})", best_alt.uac_version.label()),
        device_label: format!("USB DAC · {prod_name}"),
        buffer_frames: approx_buf_frames,
        uac_version: best_alt.uac_version,
    };

    Ok((
        AndroidUsbUacStream {
            stop_flag,
            reset_on_drop,
            worker: Some(worker),
            guard: Some(guard),
        },
        info,
    ))
}

// ── Thread Real-Time Isochronous OUT + Feedback IN ──────────────────────────

#[allow(clippy::too_many_arguments)]
fn run_iso_streaming_loop(
    fd: RawFd,
    alt: UacStreamAlt,
    hw_vol_sess: Option<DacHwVolumeSession>,
    sample_rate: u32,
    is_high_speed: bool,
    packets_per_sec: u32,
    pkts_per_urb: usize,
    num_out_urbs: usize,
    pcm: Arc<(Mutex<PcmQueue>, Condvar)>,
    paused: Arc<AtomicBool>,
    shared: Arc<SharedState>,
    stop_flag: Arc<AtomicBool>,
    reset_on_drop: Arc<AtomicBool>,
) {
    // Tingkatkan prioritas thread RT audio agar bebas glitch saat UI di-scroll
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, -16);
    }

    let channels = alt.channels as usize;
    let subslot = alt.subslot_bytes as usize;
    let bytes_per_frame = (channels * subslot).max(2);
    let max_frames_per_pkt = ((alt.out_max_packet as usize) / bytes_per_frame).max(1);
    let nominal_fpp = sample_rate as f64 / packets_per_sec as f64;
    let mut current_fpp = nominal_fpp;
    let mut frac_acc: f64 = 0.0;

    let max_urb_bytes = max_frames_per_pkt * bytes_per_frame * pkts_per_urb;

    let mut out_urbs: Vec<Box<IsoUrbBlock>> = (0..num_out_urbs)
        .map(|_| {
            Box::new(IsoUrbBlock {
                header: UsbdevfsUrbHeader {
                    typ: USBDEVFS_URB_TYPE_ISO,
                    endpoint: alt.out_ep,
                    status: 0,
                    flags: USBDEVFS_URB_ISO_ASAP,
                    buffer: std::ptr::null_mut(),
                    buffer_length: 0,
                    actual_length: 0,
                    start_frame: 0,
                    number_of_packets: pkts_per_urb as i32,
                    error_count: 0,
                    signr: 0,
                    usercontext: std::ptr::null_mut(),
                },
                iso_frame_desc: [UsbdevfsIsoPacketDesc::default(); MAX_ISO_PACKETS],
            })
        })
        .collect();
    let mut out_bufs: Vec<Vec<u8>> = (0..num_out_urbs)
        .map(|_| vec![0u8; max_urb_bytes])
        .collect();
    let mut out_inflight = vec![false; num_out_urbs];

    // Optional Asynchronous Feedback IN URBs (untuk menyinkronkan clock master DAC)
    const NUM_FB_URBS: usize = 2;
    let mut fb_urbs: Vec<Box<IsoUrbBlock>> = Vec::new();
    let mut fb_bufs: Vec<Vec<u8>> = Vec::new();
    let mut fb_inflight: Vec<bool> = Vec::new();

    if let Some(fb) = alt.feedback_ep {
        let fb_len = (fb.max_packet as usize).clamp(3, 8);
        for idx in 0..NUM_FB_URBS {
            let mut buf = vec![0u8; fb_len];
            let mut urb = Box::new(IsoUrbBlock {
                header: UsbdevfsUrbHeader {
                    typ: USBDEVFS_URB_TYPE_ISO,
                    endpoint: fb.ep_addr,
                    status: 0,
                    flags: USBDEVFS_URB_ISO_ASAP,
                    buffer: buf.as_mut_ptr().cast(),
                    buffer_length: fb_len as i32,
                    actual_length: 0,
                    start_frame: 0,
                    number_of_packets: 1,
                    error_count: 0,
                    signr: 0,
                    usercontext: (1000 + idx) as *mut c_void,
                },
                iso_frame_desc: [UsbdevfsIsoPacketDesc::default(); MAX_ISO_PACKETS],
            });
            urb.iso_frame_desc[0].length = fb_len as u32;
            fb_bufs.push(buf);
            fb_urbs.push(urb);
            fb_inflight.push(false);
        }
    }

    let mut sample_scratch: Vec<f32> = Vec::with_capacity(max_frames_per_pkt * pkts_per_urb * channels);
    let mut packed_scratch: Vec<u8> = Vec::with_capacity(max_urb_bytes);

    let fill_and_submit_out = |slot: usize,
                               out_urbs: &mut [Box<IsoUrbBlock>],
                               out_bufs: &mut [Vec<u8>],
                               out_inflight: &mut [bool],
                               frac_acc: &mut f64,
                               current_fpp: f64,
                               sample_scratch: &mut Vec<f32>,
                               packed_scratch: &mut Vec<u8>|
     -> Result<(), i32> {
        let mut total_frames = 0usize;
        let urb = &mut out_urbs[slot];
        for p in 0..pkts_per_urb {
            *frac_acc += current_fpp;
            let mut frames = (*frac_acc).floor() as usize;
            *frac_acc -= frames as f64;
            frames = frames.clamp(1, max_frames_per_pkt);
            urb.iso_frame_desc[p] = UsbdevfsIsoPacketDesc {
                length: (frames * bytes_per_frame) as u32,
                actual_length: 0,
                status: 0,
            };
            total_frames += frames;
        }

        let total_samples = total_frames * channels;
        let total_bytes = total_frames * bytes_per_frame;
        sample_scratch.clear();
        sample_scratch.resize(total_samples, 0.0);

        let is_paused = paused.load(Ordering::Relaxed);
        let gain = if is_paused || shared.muted.load(Ordering::Relaxed) {
            0.0
        } else if shared.bit_perfect_app_volume.load(Ordering::Relaxed) {
            if shared.uac_hw_volume_active.load(Ordering::Relaxed) {
                1.0
            } else {
                perceptual_software_gain(f32::from_bits(shared.volume_bits.load(Ordering::Relaxed)))
            }
        } else {
            // Fixed 0 dB bit-exact bypass (untuk DAC dengan knob volume fisik eksternal)
            1.0
        };

        if !is_paused {
            if let Ok(mut q) = pcm.0.lock() {
                let mut filled = 0usize;
                while filled < total_samples {
                    if let Some(s) = q.samples.pop_front() {
                        sample_scratch[filled] = s;
                        filled += 1;
                    } else {
                        break;
                    }
                }
                let played_frames = (filled / channels) as u64;
                q.played_frames = q.played_frames.saturating_add(played_frames);
                if filled > 0 {
                    pcm.1.notify_one();
                }
            }
        }

        packed_scratch.clear();
        pack_pcm_samples(sample_scratch, gain, alt.subslot_bytes, packed_scratch);
        let buf = &mut out_bufs[slot];
        let copy_len = packed_scratch.len().min(total_bytes).min(buf.len());
        buf[..copy_len].copy_from_slice(&packed_scratch[..copy_len]);
        if copy_len < total_bytes && total_bytes <= buf.len() {
            buf[copy_len..total_bytes].fill(0);
        }

        urb.header.status = 0;
        urb.header.actual_length = 0;
        urb.header.error_count = 0;
        urb.header.buffer = buf.as_mut_ptr().cast();
        urb.header.buffer_length = total_bytes as i32;
        urb.header.number_of_packets = pkts_per_urb as i32;
        urb.header.usercontext = slot as *mut c_void;

        let ret = unsafe {
            libc::ioctl(
                fd,
                USBDEVFS_SUBMITURB,
                (&mut urb.header) as *mut UsbdevfsUrbHeader,
            )
        };
        if ret < 0 {
            let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            out_inflight[slot] = false;
            return Err(errno);
        }
        out_inflight[slot] = true;
        Ok(())
    };

    // Prime seluruh pipa Isochronous OUT + Feedback IN
    for slot in 0..num_out_urbs {
        if let Err(errno) = fill_and_submit_out(
            slot,
            &mut out_urbs,
            &mut out_bufs,
            &mut out_inflight,
            &mut frac_acc,
            current_fpp,
            &mut sample_scratch,
            &mut packed_scratch,
        ) {
            tracing::warn!("USB UAC prime OUT URB gagal (errno={errno})");
            break;
        }
    }

    for idx in 0..fb_urbs.len() {
        fb_urbs[idx].header.buffer = fb_bufs[idx].as_mut_ptr().cast();
        let ret = unsafe {
            libc::ioctl(
                fd,
                USBDEVFS_SUBMITURB,
                (&mut fb_urbs[idx].header) as *mut UsbdevfsUrbHeader,
            )
        };
        if ret == 0 {
            fb_inflight[idx] = true;
        }
    }

    // Main RT poll/reap loop
    let mut last_hw_state: (u32, bool, bool) = (
        shared.volume_bits.load(Ordering::Relaxed),
        shared.muted.load(Ordering::Relaxed),
        shared.bit_perfect_app_volume.load(Ordering::Relaxed),
    );
    while !stop_flag.load(Ordering::Relaxed) {
        if let Some(ref sess) = hw_vol_sess {
            if shared.uac_hw_volume_active.load(Ordering::Relaxed) {
                let cur_state = (
                    shared.volume_bits.load(Ordering::Relaxed),
                    shared.muted.load(Ordering::Relaxed),
                    shared.bit_perfect_app_volume.load(Ordering::Relaxed),
                );
                if cur_state != last_hw_state {
                    last_hw_state = cur_state;
                    let target_v = if cur_state.2 { f32::from_bits(cur_state.0) } else { 1.0 };
                    if let Some(actual_q88) =
                        apply_dac_hw_volume_session(fd, sess, target_v, cur_state.1, true)
                    {
                        shared
                            .uac_hw_volume_db_q88
                            .store(actual_q88 as i32, Ordering::Relaxed);
                    } else {
                        // Jika chip DAC menolak SET_CUR / read-back di tengah jalan, segera fallback ke Software 32-bit!
                        shared.uac_hw_volume_active.store(false, Ordering::Relaxed);
                    }
                }
            }
        }
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLOUT,
            revents: 0,
        };
        let pret = unsafe { libc::poll(&mut pfd, 1, 25) };
        if pret < 0 {
            let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
            if errno == libc::EINTR {
                continue;
            }
            break;
        }
        if (pfd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL)) != 0 {
            tracing::warn!("USB DAC terputus saat streaming (revents={})", pfd.revents);
            break;
        }
        if pret == 0 {
            continue;
        }

        loop {
            let mut reaped_ptr: *mut UsbdevfsUrbHeader = std::ptr::null_mut();
            let ret = unsafe {
                libc::ioctl(
                    fd,
                    USBDEVFS_REAPURBNDELAY,
                    (&mut reaped_ptr) as *mut *mut UsbdevfsUrbHeader,
                )
            };
            if ret < 0 {
                let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                if errno == libc::EAGAIN || errno == libc::EINTR {
                    break;
                }
                tracing::warn!("USB UAC REAPURB error (errno={errno})");
                stop_flag.store(true, Ordering::Relaxed);
                break;
            }
            if reaped_ptr.is_null() {
                break;
            }

            let tag = unsafe { (*reaped_ptr).usercontext as usize };
            if tag < num_out_urbs {
                out_inflight[tag] = false;
                if !stop_flag.load(Ordering::Relaxed) {
                    if let Err(errno) = fill_and_submit_out(
                        tag,
                        &mut out_urbs,
                        &mut out_bufs,
                        &mut out_inflight,
                        &mut frac_acc,
                        current_fpp,
                        &mut sample_scratch,
                        &mut packed_scratch,
                    ) {
                        if errno == libc::ENODEV || errno == libc::ESHUTDOWN {
                            stop_flag.store(true, Ordering::Relaxed);
                            break;
                        }
                    }
                }
            } else if tag >= 1000 && (tag - 1000) < fb_urbs.len() {
                let fidx = tag - 1000;
                fb_inflight[fidx] = false;
                let actual = fb_urbs[fidx].iso_frame_desc[0].actual_length as usize;
                if actual >= 3 && actual <= fb_bufs[fidx].len() {
                    if let Some(fb_fpp) = decode_uac_feedback(&fb_bufs[fidx][..actual], is_high_speed) {
                        // Konversi ke skala interval endpoint OUT bila berbeda
                        let scaled = fb_fpp * (1u32 << alt.out_interval.saturating_sub(1).min(4)) as f64;
                        let candidate = if (fb_fpp - nominal_fpp).abs() < (scaled - nominal_fpp).abs() {
                            fb_fpp
                        } else {
                            scaled
                        };
                        // Hanya terima koreksi clock wajar (±1.2% dari nominal)
                        if (candidate - nominal_fpp).abs() <= nominal_fpp * 0.012 {
                            current_fpp = candidate;
                        }
                    }
                }
                if !stop_flag.load(Ordering::Relaxed) {
                    fb_urbs[fidx].header.status = 0;
                    fb_urbs[fidx].header.actual_length = 0;
                    fb_urbs[fidx].iso_frame_desc[0].actual_length = 0;
                    fb_urbs[fidx].iso_frame_desc[0].status = 0;
                    let r = unsafe {
                        libc::ioctl(
                            fd,
                            USBDEVFS_SUBMITURB,
                            (&mut fb_urbs[fidx].header) as *mut UsbdevfsUrbHeader,
                        )
                    };
                    if r == 0 {
                        fb_inflight[fidx] = true;
                    }
                }
            }
        }
    }

    // Batalkan seluruh URB aktif sebelum keluar agar tidak ada dangling pointer di kernel!
    for slot in 0..num_out_urbs {
        if out_inflight[slot] {
            unsafe {
                libc::ioctl(
                    fd,
                    USBDEVFS_DISCARDURB,
                    (&mut out_urbs[slot].header) as *mut UsbdevfsUrbHeader,
                );
            }
        }
    }
    for idx in 0..fb_urbs.len() {
        if fb_inflight[idx] {
            unsafe {
                libc::ioctl(
                    fd,
                    USBDEVFS_DISCARDURB,
                    (&mut fb_urbs[idx].header) as *mut UsbdevfsUrbHeader,
                );
            }
        }
    }

    let drain_deadline = Instant::now() + Duration::from_millis(250);
    while (out_inflight.iter().any(|&v| v) || fb_inflight.iter().any(|&v| v))
        && Instant::now() < drain_deadline
    {
        let mut reaped_ptr: *mut UsbdevfsUrbHeader = std::ptr::null_mut();
        let ret = unsafe {
            libc::ioctl(
                fd,
                USBDEVFS_REAPURBNDELAY,
                (&mut reaped_ptr) as *mut *mut UsbdevfsUrbHeader,
            )
        };
        if ret == 0 && !reaped_ptr.is_null() {
            let tag = unsafe { (*reaped_ptr).usercontext as usize };
            if tag < num_out_urbs {
                out_inflight[tag] = false;
            } else if tag >= 1000 && (tag - 1000) < fb_inflight.len() {
                fb_inflight[tag - 1000] = false;
            }
        } else {
            thread::sleep(Duration::from_millis(5));
        }
    }

    // Pulihkan volume & status unmute chip DAC saat melepas DAC kembali ke sistem Android
    if reset_on_drop.load(Ordering::Relaxed) {
        if let Some(ref sess) = hw_vol_sess {
            let _ = write_dac_hw_targets_verified(fd, sess, &sess.original_q88, false);
        }
        let mut mute_off = [0u8; 1];
        if let Some(ref sess) = hw_vol_sess {
            let w_index = ((sess.feature.unit_id as u16) << 8) | (sess.feature.ac_interface as u16);
            let _ = usb_control_transfer(fd, 0x21, 0x01, 0x0100, w_index, &mut mute_off, 120);
        }
    }
}
