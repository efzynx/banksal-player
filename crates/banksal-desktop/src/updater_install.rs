use std::path::{Path, PathBuf};
use std::process::Command;

use banksal_core::updater::PlatformTarget;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopInstallKind {
    AppImage,
    TarGz,
    Deb,
    Rpm,
    WindowsExe,
    WindowsZip,
}

impl DesktopInstallKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::AppImage => "AppImage",
            Self::TarGz => "Portable (.tar.gz)",
            Self::Deb => "Package (.deb)",
            Self::Rpm => "Package (.rpm)",
            Self::WindowsExe => "Windows (.exe)",
            Self::WindowsZip => "Windows Portable (.zip)",
        }
    }

    pub fn to_platform_target(self) -> PlatformTarget {
        match self {
            Self::AppImage => PlatformTarget::LinuxAppImage,
            Self::TarGz => PlatformTarget::LinuxTarGz,
            Self::Deb => PlatformTarget::LinuxDeb,
            Self::Rpm => PlatformTarget::LinuxRpm,
            Self::WindowsExe => PlatformTarget::WindowsExe,
            Self::WindowsZip => PlatformTarget::WindowsZip,
        }
    }
}

#[derive(Debug, Clone)]
pub enum InstallOutcome {
    RestartRequested,
    ExternalPackageReady { command: String },
}

pub fn detect_install_kind() -> DesktopInstallKind {
    #[cfg(target_os = "windows")]
    {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if dir.join("portable.txt").exists() {
                    return DesktopInstallKind::WindowsZip;
                }
            }
        }
        return DesktopInstallKind::WindowsExe;
    }

    #[cfg(not(target_os = "windows"))]
    {
        if std::env::var_os("APPIMAGE").is_some() {
            return DesktopInstallKind::AppImage;
        }
        if let Ok(exe) = std::env::current_exe() {
            let exe_str = exe.to_string_lossy();
            if exe_str.starts_with("/usr/") {
                if let Ok(out) = Command::new("dpkg-query").args(["-S", &exe_str]).output() {
                    if out.status.success() {
                        return DesktopInstallKind::Deb;
                    }
                }
                if let Ok(out) = Command::new("rpm").args(["-qf", &exe_str]).output() {
                    if out.status.success() {
                        return DesktopInstallKind::Rpm;
                    }
                }
            }
        }
        DesktopInstallKind::TarGz
    }
}

pub fn update_cache_dir() -> PathBuf {
    let base = directories::ProjectDirs::from("id", "banksal", "banksal-player")
        .map(|p| p.cache_dir().to_path_buf())
        .unwrap_or_else(std::env::temp_dir);
    base.join("updates")
}

fn owned_backup_manifest_path() -> PathBuf {
    update_cache_dir().join("owned-backups.txt")
}

fn record_owned_backup(path: &Path) {
    let dir = update_cache_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(owned_backup_manifest_path(), path.to_string_lossy().as_bytes());
}

fn sh_quote(raw: &str) -> String {
    format!("'{}'", raw.replace('\'', "'\"'\"'"))
}

pub fn cleanup_stale_update_artifacts() {
    let dir = update_cache_dir();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".part") || name.ends_with(".update.tmp") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    let manifest = owned_backup_manifest_path();
    if let Ok(raw) = std::fs::read_to_string(&manifest) {
        for line in raw.lines() {
            let p = PathBuf::from(line.trim());
            if !line.trim().is_empty() && p.is_file() {
                let _ = std::fs::remove_file(p);
            }
        }
        let _ = std::fs::remove_file(&manifest);
    }
}

pub fn apply_verified_update(
    kind: DesktopInstallKind,
    verified_path: &Path,
) -> Result<InstallOutcome, String> {
    match kind {
        DesktopInstallKind::Deb => {
            let command = format!("sudo apt install {}", sh_quote(&verified_path.to_string_lossy()));
            Ok(InstallOutcome::ExternalPackageReady { command })
        }
        DesktopInstallKind::Rpm => {
            let command = format!("sudo dnf install {}", sh_quote(&verified_path.to_string_lossy()));
            Ok(InstallOutcome::ExternalPackageReady { command })
        }
        DesktopInstallKind::AppImage => apply_appimage_update(verified_path),
        DesktopInstallKind::TarGz => apply_targz_update(verified_path),
        DesktopInstallKind::WindowsExe => apply_windows_update(verified_path, false),
        DesktopInstallKind::WindowsZip => apply_windows_update(verified_path, true),
    }
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = std::fs::metadata(path)
        .map_err(|e| format!("Failed reading file metadata: {e}"))?
        .permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms)
        .map_err(|e| format!("Failed marking updated binary executable: {e}"))
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(unix)]
fn spawn_after_exit(old_pid: u32, target: &Path) -> Result<(), String> {
    Command::new("/bin/sh")
        .args([
            "-c",
            "pid=\"$1\"; tgt=\"$2\"; i=0; while kill -0 \"$pid\" 2>/dev/null && [ $i -lt 100 ]; do sleep 0.2; i=$((i+1)); done; exec \"$tgt\"",
            "_",
            &old_pid.to_string(),
        ])
        .arg(target)
        .spawn()
        .map_err(|e| format!("Updated binary swapped but relaunch failed: {e}"))?;
    Ok(())
}

#[cfg(not(unix))]
fn spawn_after_exit(_old_pid: u32, target: &Path) -> Result<(), String> {
    Command::new(target)
        .spawn()
        .map_err(|e| format!("Updated binary swapped but relaunch failed: {e}"))?;
    Ok(())
}

fn atomic_swap_unix(target: &Path, tmp: &Path, bak: &Path) -> Result<(), String> {
    // Copy the live executable to the backup path without removing `target`,
    // then atomically rename `tmp` over `target` in one operation.
    std::fs::copy(target, bak)
        .map_err(|e| format!("Cannot back up current executable: {e}"))?;
    if let Ok(f) = std::fs::File::open(bak) {
        let _ = f.sync_all();
    }
    record_owned_backup(bak);
    if let Ok(f) = std::fs::File::open(tmp) {
        let _ = f.sync_all();
    }
    if let Err(e) = std::fs::rename(tmp, target) {
        let _ = std::fs::remove_file(tmp);
        return Err(format!("Cannot swap updated binary: {e}"));
    }
    if let Some(parent) = target.parent() {
        if let Ok(d) = std::fs::File::open(parent) {
            let _ = d.sync_all();
        }
    }
    if let Err(e) = spawn_after_exit(std::process::id(), target) {
        let _ = std::fs::rename(bak, target);
        return Err(e);
    }
    Ok(())
}

fn apply_appimage_update(verified_path: &Path) -> Result<InstallOutcome, String> {
    let target = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .ok_or_else(|| "APPIMAGE environment variable is not set".to_string())?;
    let parent = target
        .parent()
        .ok_or_else(|| "Invalid AppImage path".to_string())?;
    let tmp = parent.join(".banksal-player.update.tmp");
    let bak = parent.join(".banksal-player.AppImage.bak");

    std::fs::copy(verified_path, &tmp)
        .map_err(|e| format!("Cannot write update beside AppImage: {e}"))?;
    set_executable(&tmp)?;
    atomic_swap_unix(&target, &tmp, &bak)?;
    Ok(InstallOutcome::RestartRequested)
}

fn apply_targz_update(verified_path: &Path) -> Result<InstallOutcome, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Cannot resolve current executable path: {e}"))?;
    let parent = exe
        .parent()
        .ok_or_else(|| "Invalid executable directory".to_string())?;
    let extract_dir = update_cache_dir().join("extract-tmp");
    let _ = std::fs::remove_dir_all(&extract_dir);
    std::fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Cannot create staging directory: {e}"))?;

    let status = Command::new("tar")
        .args(["-xzf"])
        .arg(verified_path)
        .arg("-C")
        .arg(&extract_dir)
        .status()
        .map_err(|e| format!("Failed invoking tar: {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_dir_all(&extract_dir);
        return Err("Archive extraction failed".to_string());
    }

    let extracted_bin = find_binary_named(&extract_dir, "banksal-player")
        .ok_or_else(|| "Updated archive does not contain banksal-player binary".to_string())?;
    let tmp = parent.join(".banksal-player.update.tmp");
    let bak = parent.join(".banksal-player.bak");

    std::fs::copy(&extracted_bin, &tmp)
        .map_err(|e| format!("Cannot copy updated binary beside current executable: {e}"))?;
    let _ = std::fs::remove_dir_all(&extract_dir);
    set_executable(&tmp)?;
    atomic_swap_unix(&exe, &tmp, &bak)?;
    Ok(InstallOutcome::RestartRequested)
}

fn find_binary_named(dir: &Path, target_name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(found) = find_binary_named(&path, target_name) {
                return Some(found);
            }
        } else if path.file_name().and_then(|n| n.to_str()) == Some(target_name) {
            return Some(path);
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn apply_windows_update(verified_path: &Path, is_zip: bool) -> Result<InstallOutcome, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Cannot resolve current executable path: {e}"))?;
    let bak = exe.with_extension("bak");
    let script_path = update_cache_dir().join("apply-update.ps1");
    record_owned_backup(&bak);

    // Read all paths and PID from environment variables so untrusted characters cannot break script syntax.
    let script = if is_zip {
        "$ErrorActionPreference='Stop'\n\
         $pidVal=[int]$env:BANKSAL_OLD_PID\n\
         try { Wait-Process -Id $pidVal -Timeout 20 } catch {}\n\
         Start-Sleep -Milliseconds 400\n\
         $stage=Join-Path $env:BANKSAL_STAGE_DIR 'zip-stage'\n\
         if (Test-Path -LiteralPath $stage) { Remove-Item -Recurse -Force -LiteralPath $stage }\n\
         Expand-Archive -LiteralPath $env:BANKSAL_NEW_PATH -DestinationPath $stage -Force\n\
         $newExe=Get-ChildItem -Path $stage -Filter 'banksal-player.exe' -Recurse | Select-Object -First 1\n\
         if (-not $newExe) { throw 'Updated zip does not contain banksal-player.exe' }\n\
         if (Test-Path -LiteralPath $env:BANKSAL_BAK_PATH) { Remove-Item -Force -LiteralPath $env:BANKSAL_BAK_PATH }\n\
         Move-Item -Force -LiteralPath $env:BANKSAL_EXE_PATH -Destination $env:BANKSAL_BAK_PATH\n\
         try {\n\
           Copy-Item -Force -LiteralPath $newExe.FullName -Destination $env:BANKSAL_EXE_PATH\n\
         } catch {\n\
           Move-Item -Force -LiteralPath $env:BANKSAL_BAK_PATH -Destination $env:BANKSAL_EXE_PATH\n\
           throw\n\
         }\n\
         Start-Process -FilePath $env:BANKSAL_EXE_PATH\n"
    } else {
        "$ErrorActionPreference='Stop'\n\
         $pidVal=[int]$env:BANKSAL_OLD_PID\n\
         try { Wait-Process -Id $pidVal -Timeout 20 } catch {}\n\
         Start-Sleep -Milliseconds 400\n\
         if (Test-Path -LiteralPath $env:BANKSAL_BAK_PATH) { Remove-Item -Force -LiteralPath $env:BANKSAL_BAK_PATH }\n\
         Move-Item -Force -LiteralPath $env:BANKSAL_EXE_PATH -Destination $env:BANKSAL_BAK_PATH\n\
         try {\n\
           Copy-Item -Force -LiteralPath $env:BANKSAL_NEW_PATH -Destination $env:BANKSAL_EXE_PATH\n\
         } catch {\n\
           Move-Item -Force -LiteralPath $env:BANKSAL_BAK_PATH -Destination $env:BANKSAL_EXE_PATH\n\
           throw\n\
         }\n\
         Start-Process -FilePath $env:BANKSAL_EXE_PATH\n"
    };
    let _ = std::fs::create_dir_all(update_cache_dir());
    std::fs::write(&script_path, script)
        .map_err(|e| format!("Cannot write Windows update helper: {e}"))?;

    Command::new("powershell")
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .env("BANKSAL_OLD_PID", std::process::id().to_string())
        .env("BANKSAL_EXE_PATH", &exe)
        .env("BANKSAL_BAK_PATH", &bak)
        .env("BANKSAL_NEW_PATH", verified_path)
        .env("BANKSAL_STAGE_DIR", update_cache_dir())
        .spawn()
        .map_err(|e| format!("Cannot launch Windows update helper: {e}"))?;
    Ok(InstallOutcome::RestartRequested)
}

#[cfg(not(target_os = "windows"))]
fn apply_windows_update(_verified_path: &Path, _is_zip: bool) -> Result<InstallOutcome, String> {
    Err("Windows updater is only available on Windows".to_string())
}

/// Sends a best-effort non-blocking native desktop notification; returns true if spawned.
pub fn send_os_notification(title: &str, body: &str) -> bool {
    let clean_title = title.trim().chars().take(120).collect::<String>();
    let clean_body = body.trim().chars().take(280).collect::<String>();
    if clean_title.is_empty() && clean_body.is_empty() {
        return false;
    }

    #[cfg(target_os = "linux")]
    {
        return Command::new("notify-send")
            .args(["--app-name=BANKSAL Player", "--", &clean_title, &clean_body])
            .spawn()
            .is_ok();
    }

    #[cfg(target_os = "windows")]
    {
        // Pass untrusted text through environment variables instead of interpolating into PowerShell source.
        const PS: &str =
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null;\
             $xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02);\
             $nodes = $xml.GetElementsByTagName('text');\
             $nodes.Item(0).AppendChild($xml.CreateTextNode($env:BANKSAL_TOAST_TITLE)) > $null;\
             $nodes.Item(1).AppendChild($xml.CreateTextNode($env:BANKSAL_TOAST_BODY)) > $null;\
             $toast = [Windows.UI.Notifications.ToastNotification]::new($xml);\
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('BANKSAL Player').Show($toast)";
        return Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", PS])
            .env("BANKSAL_TOAST_TITLE", &clean_title)
            .env("BANKSAL_TOAST_BODY", &clean_body)
            .spawn()
            .is_ok();
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_kind_maps_to_expected_platform_target() {
        assert_eq!(
            DesktopInstallKind::AppImage.to_platform_target(),
            PlatformTarget::LinuxAppImage
        );
        assert_eq!(
            DesktopInstallKind::Deb.to_platform_target(),
            PlatformTarget::LinuxDeb
        );
        assert_eq!(
            DesktopInstallKind::Rpm.to_platform_target(),
            PlatformTarget::LinuxRpm
        );
        assert_eq!(
            DesktopInstallKind::WindowsExe.to_platform_target(),
            PlatformTarget::WindowsExe
        );
    }

    #[test]
    fn deb_and_rpm_return_external_package_command_without_overwriting_system() {
        let deb = apply_verified_update(
            DesktopInstallKind::Deb,
            Path::new("/tmp/banksal's $dir/banksal-player-1.0.1-linux-amd64.deb"),
        )
        .unwrap();
        match deb {
            InstallOutcome::ExternalPackageReady { command } => {
                assert_eq!(
                    command,
                    "sudo apt install '/tmp/banksal'\"'\"'s $dir/banksal-player-1.0.1-linux-amd64.deb'"
                );
            }
            _ => panic!("expected external package outcome"),
        }
        let rpm = apply_verified_update(
            DesktopInstallKind::Rpm,
            Path::new("/tmp/banksal-player-1.0.1-linux-x86_64.rpm"),
        )
        .unwrap();
        match rpm {
            InstallOutcome::ExternalPackageReady { command } => {
                assert_eq!(
                    command,
                    "sudo dnf install '/tmp/banksal-player-1.0.1-linux-x86_64.rpm'"
                );
            }
            _ => panic!("expected external package outcome"),
        }
    }
}
