#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg_attr(not(windows), allow(dead_code))]
const DOWNLOAD_URL: &str =
    "https://github.com/rodyuzuriaga/Lithos/releases/latest/download/Lithos-windows-x64.exe";
#[cfg_attr(not(windows), allow(dead_code))]
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum SetupMode {
    DownloadAndInstall { launch: bool },
    LocalInstall { source: std::path::PathBuf, launch: bool },
    Uninstall,
}

fn parse_args<I>(args: I) -> Result<SetupMode, String>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let _exe = iter.next();
    let mut local: Option<std::path::PathBuf> = None;
    let mut uninstall = false;
    let mut launch = true;

    while let Some(arg) = iter.next() {
        if arg == "--uninstall" {
            uninstall = true;
        } else if arg == "--no-launch" {
            launch = false;
        } else if arg == "--local" {
            let path = iter
                .next()
                .ok_or_else(|| "Missing path after --local".to_string())?;
            local = Some(std::path::PathBuf::from(path));
        } else if let Some(rest) = arg.strip_prefix("--local=") {
            if rest.is_empty() {
                return Err("Missing path after --local=".to_string());
            }
            local = Some(std::path::PathBuf::from(rest));
        } else {
            return Err(format!("Unsupported argument: {arg}"));
        }
    }

    if uninstall {
        return Ok(SetupMode::Uninstall);
    }

    match local {
        Some(source) => Ok(SetupMode::LocalInstall { source, launch }),
        None => Ok(SetupMode::DownloadAndInstall { launch }),
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn format_mb(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    format!("{mb:.1} MB")
}

#[cfg_attr(not(windows), allow(dead_code))]
fn format_progress_bytes(downloaded: u64, total: Option<u64>) -> String {
    match total {
        Some(t) if t > 0 => format!("{} / {}", format_mb(downloaded), format_mb(t)),
        _ => format_mb(downloaded),
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
fn compute_percent(downloaded: u64, total: Option<u64>) -> u32 {
    match total {
        Some(t) if t > 0 => ((downloaded.saturating_mul(100)) / t).min(100) as u32,
        _ => 0,
    }
}

#[cfg(windows)]
mod win {
    use super::{APP_VERSION, DOWNLOAD_URL, SetupMode, compute_percent, format_progress_bytes};
    use std::ffi::c_void;
    use std::fs::{self, File};
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
        DwmSetWindowAttribute,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateCompatibleBitmap,
        CreateCompatibleDC, CreateFontW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET,
        DEFAULT_PITCH, DT_LEFT, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject,
        DrawTextW, EndPaint, FF_SWISS, FillRect, HFONT, InvalidateRect, OUT_DEFAULT_PRECIS,
        PAINTSTRUCT, PS_SOLID, RoundRect, SRCCOPY, SelectObject, SetBkMode, SetTextColor,
        TRANSPARENT, UpdateWindow,
    };
    use windows_sys::Win32::Networking::WinHttp::{
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_REFRESH, WINHTTP_FLAG_SECURE,
        WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS,
        WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
        WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders,
        WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CS_HREDRAW, CS_VREDRAW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
        GetClientRect, GetMessageW, GetSystemMetrics, IDC_ARROW, IDC_HAND, IDI_APPLICATION,
        IMAGE_ICON, LR_DEFAULTCOLOR, LoadCursorW, LoadIconW, LoadImageW, MB_ICONERROR, MB_OK, MSG,
        MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN,
        SW_SHOW, ShowWindow, TranslateMessage, WM_APP, WM_CLOSE,
        WM_CREATE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
        WM_MOUSEMOVE, WM_PAINT, WM_SETCURSOR, WNDCLASSEXW, WS_CAPTION, WS_CLIPCHILDREN,
        WS_MINIMIZEBOX, WS_SYSMENU,
    };
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    const WM_PROGRESS: u32 = WM_APP + 1;
    const WM_DONE: u32 = WM_APP + 2;
    const WM_FAILED: u32 = WM_APP + 3;
    const VK_ESCAPE: u16 = 0x1B;

    const WIN_WIDTH: i32 = 460;
    const WIN_HEIGHT: i32 = 228;
    const CANCEL_RECT: (i32, i32, i32, i32) = (330, 146, 434, 180);

    const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    const COLOR_BG: COLORREF = rgb(18, 20, 24);
    const COLOR_TITLE: COLORREF = rgb(244, 246, 250);
    const COLOR_SUBTITLE: COLORREF = rgb(146, 152, 164);
    const COLOR_STATUS: COLORREF = rgb(224, 228, 236);
    const COLOR_TRACK: COLORREF = rgb(36, 40, 48);
    const COLOR_BTN: COLORREF = rgb(38, 42, 50);
    const COLOR_BTN_HOVER: COLORREF = rgb(52, 57, 68);
    const COLOR_BTN_BORDER: COLORREF = rgb(58, 64, 76);

    #[derive(Clone)]
    struct UiProgress {
        status: String,
        downloaded: u64,
        total: Option<u64>,
        percent: u32,
        finished: bool,
        error: Option<String>,
    }

    struct WindowState {
        progress: Arc<Mutex<UiProgress>>,
        cancel: Arc<AtomicBool>,
        hover_cancel: bool,
        pressed_cancel: bool,
        font_title: HFONT,
        font_sub: HFONT,
        font_body: HFONT,
        font_btn: HFONT,
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn install_dir() -> Result<PathBuf, String> {
        let local_app_data = dirs::data_local_dir()
            .ok_or_else(|| "Unable to resolve LOCALAPPDATA directory".to_string())?;
        Ok(local_app_data.join("Lithos"))
    }

    fn shortcut_path() -> Result<PathBuf, String> {
        let roaming = dirs::config_dir()
            .ok_or_else(|| "Unable to resolve APPDATA directory".to_string())?;
        Ok(roaming
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Lithos.lnk"))
    }

    fn create_start_menu_shortcut(target_exe: &Path, shortcut: &Path) -> Result<(), String> {
        if let Some(parent) = shortcut.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed creating Start Menu dir: {e}"))?;
        }
        let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
        let work_dir = target_exe.parent().unwrap_or(target_exe);
        let ps_cmd = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Description='Lithos Storage Analyzer';$s.Save()",
            esc(shortcut),
            esc(target_exe),
            esc(work_dir),
            esc(target_exe)
        );
        let status = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &ps_cmd,
            ])
            .status()
            .map_err(|e| format!("Failed invoking powershell for shortcut: {e}"))?;
        if !status.success() {
            return Err("Shortcut creation exited with non-zero status".to_string());
        }
        Ok(())
    }

    fn register_uninstall_entry(
        install_root: &Path,
        exe_path: &Path,
        setup_copy: &Path,
    ) -> Result<(), String> {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Lithos")
            .map_err(|e| format!("Failed creating Uninstall registry key: {e}"))?;

        let uninstall_cmd = format!("\"{}\" --uninstall", setup_copy.display());
        let icon_val = format!("{},0", exe_path.display());

        key.set_value("DisplayName", &"Lithos")
            .map_err(|e| e.to_string())?;
        key.set_value("DisplayVersion", &APP_VERSION)
            .map_err(|e| e.to_string())?;
        key.set_value("Publisher", &"Rody Uzuriaga")
            .map_err(|e| e.to_string())?;
        key.set_value("InstallLocation", &install_root.to_string_lossy().as_ref())
            .map_err(|e| e.to_string())?;
        key.set_value("DisplayIcon", &icon_val)
            .map_err(|e| e.to_string())?;
        key.set_value("UninstallString", &uninstall_cmd)
            .map_err(|e| e.to_string())?;
        key.set_value("NoModify", &1u32).map_err(|e| e.to_string())?;
        key.set_value("NoRepair", &1u32).map_err(|e| e.to_string())?;
        Ok(())
    }

    fn perform_uninstall() -> Result<(), String> {
        if let Ok(lnk) = shortcut_path() {
            let _ = fs::remove_file(lnk);
        }
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(
            "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Lithos",
        );

        let dir = install_dir()?;
        if dir.exists() {
            let current_exe = std::env::current_exe().ok();
            let inside_install_dir = current_exe
                .as_ref()
                .map(|p| p.starts_with(&dir))
                .unwrap_or(false);
            if inside_install_dir {
                // Schedule deferred directory removal after the uninstaller exits.
                let dir_arg = dir.to_string_lossy().replace('"', "");
                let _ = Command::new("cmd.exe")
                    .args([
                        "/C",
                        &format!("ping 127.0.0.1 -n 2 > nul & rmdir /S /Q \"{dir_arg}\""),
                    ])
                    .spawn();
            } else {
                let _ = fs::remove_dir_all(&dir);
            }
        }
        Ok(())
    }

    fn parse_https_url(url: &str) -> Result<(String, String), String> {
        let stripped = url
            .strip_prefix("https://")
            .ok_or_else(|| "Download URL must use HTTPS".to_string())?;
        let (host, path) = match stripped.find('/') {
            Some(idx) => (&stripped[..idx], &stripped[idx..]),
            None => (stripped, "/"),
        };
        Ok((host.to_string(), path.to_string()))
    }

    fn download_via_winhttp(
        url: &str,
        dest_part: &Path,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<(), String> {
        let (host, path) = parse_https_url(url)?;
        let ua_w = to_wide("LithosSetup/0.1");
        let host_w = to_wide(&host);
        let path_w = to_wide(&path);
        let verb_w = to_wide("GET");

        unsafe {
            let session = WinHttpOpen(
                ua_w.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            );
            if session.is_null() {
                return Err("WinHttpOpen failed".to_string());
            }

            let policy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
            let _ = WinHttpSetOption(
                session,
                WINHTTP_OPTION_REDIRECT_POLICY,
                (&policy as *const u32) as *const c_void,
                std::mem::size_of::<u32>() as u32,
            );

            let connect = WinHttpConnect(session, host_w.as_ptr(), 443, 0);
            if connect.is_null() {
                WinHttpCloseHandle(session);
                return Err("WinHttpConnect failed".to_string());
            }

            let request = WinHttpOpenRequest(
                connect,
                verb_w.as_ptr(),
                path_w.as_ptr(),
                null(),
                null(),
                null_mut(),
                WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
            );
            if request.is_null() {
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
                return Err("WinHttpOpenRequest failed".to_string());
            }

            let sent = WinHttpSendRequest(
                request,
                null(),
                0,
                null(),
                0,
                0,
                0,
            );
            if sent == 0 || WinHttpReceiveResponse(request, null_mut()) == 0 {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
                return Err("Failed contacting GitHub release endpoint".to_string());
            }

            let mut status_code: u32 = 0;
            let mut status_len = std::mem::size_of::<u32>() as u32;
            let _ = WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut status_code as *mut u32) as *mut c_void,
                &mut status_len,
                null_mut(),
            );
            if status_code >= 400 {
                WinHttpCloseHandle(request);
                WinHttpCloseHandle(connect);
                WinHttpCloseHandle(session);
                return Err(format!("HTTP status {status_code} while downloading Lithos"));
            }

            let mut len_buf = [0u16; 64];
            let mut len_buf_bytes = (len_buf.len() * 2) as u32;
            let total_size = if WinHttpQueryHeaders(
                request,
                WINHTTP_QUERY_CONTENT_LENGTH,
                null(),
                len_buf.as_mut_ptr() as *mut c_void,
                &mut len_buf_bytes,
                null_mut(),
            ) != 0
            {
                let chars = (len_buf_bytes as usize) / 2;
                String::from_utf16_lossy(&len_buf[..chars])
                    .trim_matches('\0')
                    .parse::<u64>()
                    .ok()
            } else {
                None
            };

            let mut file = File::create(dest_part)
                .map_err(|e| format!("Cannot write {}: {e}", dest_part.display()))?;

            let mut downloaded: u64 = 0;
            let mut chunk = vec![0u8; 64 * 1024];

            loop {
                if cancel.load(Ordering::Relaxed) {
                    drop(file);
                    let _ = fs::remove_file(dest_part);
                    WinHttpCloseHandle(request);
                    WinHttpCloseHandle(connect);
                    WinHttpCloseHandle(session);
                    return Err("Installation cancelled".to_string());
                }

                let mut bytes_read: u32 = 0;
                let ok = WinHttpReadData(
                    request,
                    chunk.as_mut_ptr() as *mut c_void,
                    chunk.len() as u32,
                    &mut bytes_read,
                );
                if ok == 0 {
                    drop(file);
                    let _ = fs::remove_file(dest_part);
                    WinHttpCloseHandle(request);
                    WinHttpCloseHandle(connect);
                    WinHttpCloseHandle(session);
                    return Err("Connection interrupted during download".to_string());
                }
                if bytes_read == 0 {
                    break;
                }

                file.write_all(&chunk[..bytes_read as usize])
                    .map_err(|e| format!("Disk write error: {e}"))?;
                downloaded += bytes_read as u64;
                on_progress(downloaded, total_size);
            }

            file.flush().map_err(|e| format!("Flush failed: {e}"))?;
            WinHttpCloseHandle(request);
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
        }

        Ok(())
    }

    fn copy_local_binary(
        src: &Path,
        dest_part: &Path,
        cancel: &AtomicBool,
        on_progress: &mut dyn FnMut(u64, Option<u64>),
    ) -> Result<(), String> {
        let meta = fs::metadata(src)
            .map_err(|e| format!("Cannot read local binary {}: {e}", src.display()))?;
        let total = meta.len();
        let mut reader = File::open(src).map_err(|e| format!("Open failed: {e}"))?;
        let mut writer = File::create(dest_part).map_err(|e| format!("Create failed: {e}"))?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut copied = 0u64;

        loop {
            if cancel.load(Ordering::Relaxed) {
                drop(writer);
                let _ = fs::remove_file(dest_part);
                return Err("Installation cancelled".to_string());
            }
            let n = reader.read(&mut buf).map_err(|e| format!("Read failed: {e}"))?;
            if n == 0 {
                break;
            }
            writer
                .write_all(&buf[..n])
                .map_err(|e| format!("Write failed: {e}"))?;
            copied += n as u64;
            on_progress(copied, Some(total));
        }

        writer.flush().map_err(|e| format!("Flush failed: {e}"))?;
        Ok(())
    }

    fn run_install_pipeline(
        hwnd_raw: usize,
        mode: SetupMode,
        progress: Arc<Mutex<UiProgress>>,
        cancel: Arc<AtomicBool>,
    ) {
        let hwnd = hwnd_raw as HWND;
        let result: Result<(PathBuf, bool), String> = (|| {
            let root = install_dir()?;
            fs::create_dir_all(&root)
                .map_err(|e| format!("Failed creating {}: {e}", root.display()))?;

            let target_exe = root.join("Lithos.exe");
            let temp_part = root.join("Lithos.exe.part");
            let setup_copy = root.join("LithosSetup.exe");

            let update_ui = |status: &str, downloaded: u64, total: Option<u64>| {
                if let Ok(mut guard) = progress.lock() {
                    guard.status = status.to_string();
                    guard.downloaded = downloaded;
                    guard.total = total;
                    guard.percent = compute_percent(downloaded, total);
                }
                unsafe {
                    PostMessageW(hwnd, WM_PROGRESS, 0, 0);
                }
            };

            let launch = match &mode {
                SetupMode::DownloadAndInstall { launch } => {
                    update_ui("Downloading Lithos", 0, None);
                    download_via_winhttp(DOWNLOAD_URL, &temp_part, &cancel, &mut |dl, tot| {
                        update_ui("Downloading Lithos", dl, tot);
                    })?;
                    *launch
                }
                SetupMode::LocalInstall { source, launch } => {
                    update_ui("Installing Lithos", 0, None);
                    copy_local_binary(source, &temp_part, &cancel, &mut |dl, tot| {
                        update_ui("Installing Lithos", dl, tot);
                    })?;
                    *launch
                }
                SetupMode::Uninstall => unreachable!(),
            };

            if target_exe.exists() {
                let _ = fs::remove_file(&target_exe);
            }
            fs::rename(&temp_part, &target_exe)
                .map_err(|e| format!("Failed finalizing {}: {e}", target_exe.display()))?;

            if let Ok(current_exe) = std::env::current_exe()
                && current_exe != setup_copy
            {
                let _ = fs::copy(&current_exe, &setup_copy);
            }

            if let Ok(lnk) = shortcut_path() {
                let _ = create_start_menu_shortcut(&target_exe, &lnk);
            }
            let _ = register_uninstall_entry(&root, &target_exe, &setup_copy);

            if let Ok(mut guard) = progress.lock() {
                guard.status = if launch {
                    "Launching Lithos".to_string()
                } else {
                    "Installed Lithos".to_string()
                };
                guard.percent = 100;
                guard.finished = true;
            }
            unsafe {
                PostMessageW(hwnd, WM_PROGRESS, 0, 0);
            }
            Ok((target_exe, launch))
        })();

        match result {
            Ok((target_exe, launch)) => {
                if launch {
                    let _ = Command::new(&target_exe).spawn();
                }
                unsafe {
                    PostMessageW(hwnd, WM_DONE, 0, 0);
                }
            }
            Err(err) => {
                if let Ok(mut guard) = progress.lock() {
                    guard.error = Some(err);
                }
                unsafe {
                    PostMessageW(hwnd, WM_FAILED, 0, 0);
                }
            }
        }
    }

    fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
        ((a as f32) + ((b as f32) - (a as f32)) * t).round() as u8
    }

    fn gradient_accent(t: f32) -> COLORREF {
        let t = t.clamp(0.0, 1.0);
        if t < 0.5 {
            let local = t * 2.0;
            rgb(
                lerp_u8(0x00, 0x47, local),
                lerp_u8(0x66, 0xB3, local),
                lerp_u8(0xFF, 0xD9, local),
            )
        } else {
            let local = (t - 0.5) * 2.0;
            rgb(
                lerp_u8(0x47, 0x8E, local),
                lerp_u8(0xB3, 0xFF, local),
                lerp_u8(0xD9, 0xB4, local),
            )
        }
    }

    fn point_in_cancel(x: i32, y: i32) -> bool {
        x >= CANCEL_RECT.0 && x <= CANCEL_RECT.2 && y >= CANCEL_RECT.1 && y <= CANCEL_RECT.3
    }

    fn draw_text(hdc: *mut c_void, text: &str, rect: &mut RECT, format: u32) {
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            DrawTextW(hdc, wide.as_ptr(), wide.len() as i32, rect, format);
        }
    }

    fn paint_window(hwnd: HWND, state: &WindowState) {
        let mut ps: PAINTSTRUCT = unsafe { std::mem::zeroed() };
        let hdc = unsafe { BeginPaint(hwnd, &mut ps) };
        let mut client: RECT = unsafe { std::mem::zeroed() };
        unsafe { GetClientRect(hwnd, &mut client) };
        let width = client.right - client.left;
        let height = client.bottom - client.top;

        let mem_dc = unsafe { CreateCompatibleDC(hdc) };
        let mem_bmp = unsafe { CreateCompatibleBitmap(hdc, width, height) };
        let old_bmp = unsafe { SelectObject(mem_dc, mem_bmp) };

        unsafe {
            let bg_brush = CreateSolidBrush(COLOR_BG);
            FillRect(mem_dc, &client, bg_brush);
            DeleteObject(bg_brush);
            SetBkMode(mem_dc, TRANSPARENT as i32);
        }

        let snap = state
            .progress
            .lock()
            .map(|g| g.clone())
            .unwrap_or(UiProgress {
                status: "Installing Lithos".to_string(),
                downloaded: 0,
                total: None,
                percent: 0,
                finished: false,
                error: None,
            });

        unsafe {
            SelectObject(mem_dc, state.font_title);
            SetTextColor(mem_dc, COLOR_TITLE);
            let mut r = RECT {
                left: 26,
                top: 18,
                right: width - 26,
                bottom: 56,
            };
            draw_text(mem_dc, "Lithos", &mut r, DT_LEFT | DT_SINGLELINE);

            SelectObject(mem_dc, state.font_sub);
            SetTextColor(mem_dc, COLOR_SUBTITLE);
            let mut r = RECT {
                left: 26,
                top: 56,
                right: width - 26,
                bottom: 78,
            };
            draw_text(mem_dc, "Installing Lithos", &mut r, DT_LEFT | DT_SINGLELINE);

            SelectObject(mem_dc, state.font_body);
            SetTextColor(mem_dc, COLOR_STATUS);
            let mut r = RECT {
                left: 26,
                top: 96,
                right: width - 160,
                bottom: 118,
            };
            draw_text(mem_dc, &snap.status, &mut r, DT_LEFT | DT_SINGLELINE);

            SetTextColor(mem_dc, COLOR_SUBTITLE);
            let bytes_label = format_progress_bytes(snap.downloaded, snap.total);
            let mut r = RECT {
                left: width - 220,
                top: 96,
                right: width - 26,
                bottom: 118,
            };
            draw_text(mem_dc, &bytes_label, &mut r, DT_RIGHT | DT_SINGLELINE);
        }

        let bar_left = 26;
        let bar_top = 122;
        let bar_right = width - 26;
        let bar_bottom = 128;
        let bar_w = bar_right - bar_left;

        unsafe {
            let track_pen = CreatePen(PS_SOLID, 1, COLOR_TRACK);
            let track_brush = CreateSolidBrush(COLOR_TRACK);
            let old_pen = SelectObject(mem_dc, track_pen);
            let old_brush = SelectObject(mem_dc, track_brush);
            RoundRect(mem_dc, bar_left, bar_top, bar_right, bar_bottom, 6, 6);
            SelectObject(mem_dc, old_pen);
            SelectObject(mem_dc, old_brush);
            DeleteObject(track_pen);
            DeleteObject(track_brush);
        }

        let fill_w = if snap.percent > 0 {
            ((bar_w as u64 * snap.percent as u64) / 100).max(8) as i32
        } else {
            0
        };
        if fill_w > 0 {
            for dx in 0..fill_w {
                let t = dx as f32 / (bar_w.max(1) as f32);
                let col = gradient_accent(t);
                let slice_top = if dx < 2 || dx > fill_w - 3 {
                    bar_top + 1
                } else {
                    bar_top
                };
                let slice_bottom = if dx < 2 || dx > fill_w - 3 {
                    bar_bottom - 1
                } else {
                    bar_bottom
                };
                let slice_rect = RECT {
                    left: bar_left + dx,
                    top: slice_top,
                    right: bar_left + dx + 1,
                    bottom: slice_bottom,
                };
                unsafe {
                    let b = CreateSolidBrush(col);
                    FillRect(mem_dc, &slice_rect, b);
                    DeleteObject(b);
                }
            }
        }

        unsafe {
            SelectObject(mem_dc, state.font_sub);
            SetTextColor(mem_dc, COLOR_SUBTITLE);
            let pct_label = format!("{}%", snap.percent);
            let mut r = RECT {
                left: 26,
                top: 138,
                right: 120,
                bottom: 162,
            };
            draw_text(mem_dc, &pct_label, &mut r, DT_LEFT | DT_SINGLELINE);

            let btn_fill = if state.hover_cancel {
                COLOR_BTN_HOVER
            } else {
                COLOR_BTN
            };
            let btn_pen = CreatePen(PS_SOLID, 1, COLOR_BTN_BORDER);
            let btn_brush = CreateSolidBrush(btn_fill);
            let old_pen = SelectObject(mem_dc, btn_pen);
            let old_brush = SelectObject(mem_dc, btn_brush);
            RoundRect(
                mem_dc,
                CANCEL_RECT.0,
                CANCEL_RECT.1,
                CANCEL_RECT.2,
                CANCEL_RECT.3,
                8,
                8,
            );
            SelectObject(mem_dc, old_pen);
            SelectObject(mem_dc, old_brush);
            DeleteObject(btn_pen);
            DeleteObject(btn_brush);

            SelectObject(mem_dc, state.font_btn);
            SetTextColor(mem_dc, COLOR_TITLE);
            let mut btn_rect = RECT {
                left: CANCEL_RECT.0,
                top: CANCEL_RECT.1,
                right: CANCEL_RECT.2,
                bottom: CANCEL_RECT.3,
            };
            draw_text(
                mem_dc,
                "Cancel",
                &mut btn_rect,
                DT_SINGLELINE | DT_VCENTER | 1,
            );

            BitBlt(hdc, 0, 0, width, height, mem_dc, 0, 0, SRCCOPY);
            SelectObject(mem_dc, old_bmp);
            DeleteObject(mem_bmp);
            DeleteDC(mem_dc);
            EndPaint(hwnd, &ps);
        }
    }

    fn make_font(height: i32, weight: i32) -> HFONT {
        let face = to_wide("Segoe UI");
        unsafe {
            CreateFontW(
                height,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32,
                face.as_ptr(),
            )
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let state_ptr = unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::GetWindowLongPtrW(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
            )
        } as *mut WindowState;

        match msg {
            WM_CREATE => {
                let cs = unsafe {
                    &*(lparam as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW)
                };
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::SetWindowLongPtrW(
                        hwnd,
                        windows_sys::Win32::UI::WindowsAndMessaging::GWLP_USERDATA,
                        cs.lpCreateParams as isize,
                    );
                }
                0
            }
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    paint_window(hwnd, state);
                    return 0;
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_MOUSEMOVE => {
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let x = (lparam & 0xFFFF) as i16 as i32;
                    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                    let hovering = point_in_cancel(x, y);
                    if hovering != state.hover_cancel {
                        state.hover_cancel = hovering;
                        unsafe {
                            InvalidateRect(hwnd, null(), 0);
                        }
                    }
                }
                0
            }
            WM_SETCURSOR => {
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    let cursor = if state.hover_cancel { IDC_HAND } else { IDC_ARROW };
                    unsafe {
                        windows_sys::Win32::UI::WindowsAndMessaging::SetCursor(LoadCursorW(
                            null_mut(),
                            cursor,
                        ));
                    }
                    return 1;
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_LBUTTONDOWN => {
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let x = (lparam & 0xFFFF) as i16 as i32;
                    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                    if point_in_cancel(x, y) {
                        state.pressed_cancel = true;
                    }
                }
                0
            }
            WM_LBUTTONUP => {
                if !state_ptr.is_null() {
                    let state = unsafe { &mut *state_ptr };
                    let x = (lparam & 0xFFFF) as i16 as i32;
                    let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
                    if state.pressed_cancel && point_in_cancel(x, y) {
                        state.cancel.store(true, Ordering::Relaxed);
                        unsafe {
                            DestroyWindow(hwnd);
                        }
                    }
                    state.pressed_cancel = false;
                }
                0
            }
            WM_KEYDOWN => {
                if wparam as u16 == VK_ESCAPE && !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    state.cancel.store(true, Ordering::Relaxed);
                    unsafe {
                        DestroyWindow(hwnd);
                    }
                    return 0;
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_CLOSE => {
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    state.cancel.store(true, Ordering::Relaxed);
                }
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_PROGRESS => {
                unsafe {
                    InvalidateRect(hwnd, null(), 0);
                }
                0
            }
            WM_DONE => {
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_FAILED => {
                if !state_ptr.is_null() {
                    let state = unsafe { &*state_ptr };
                    let err_msg = state
                        .progress
                        .lock()
                        .ok()
                        .and_then(|g| g.error.clone())
                        .unwrap_or_else(|| "Installation failed".to_string());
                    if !state.cancel.load(Ordering::Relaxed) {
                        let title_w = to_wide("Lithos Setup");
                        let msg_w = to_wide(&err_msg);
                        unsafe {
                            MessageBoxW(hwnd, msg_w.as_ptr(), title_w.as_ptr(), MB_OK | MB_ICONERROR);
                        }
                    }
                }
                unsafe {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                unsafe {
                    PostQuitMessage(0);
                }
                0
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    pub fn run(mode: SetupMode) -> i32 {
        if matches!(mode, SetupMode::Uninstall) {
            return match perform_uninstall() {
                Ok(()) => 0,
                Err(err) => {
                    let t = to_wide("Lithos Uninstall");
                    let m = to_wide(&err);
                    unsafe {
                        MessageBoxW(null_mut(), m.as_ptr(), t.as_ptr(), MB_OK | MB_ICONERROR);
                    }
                    1
                }
            };
        }

        let hinstance = unsafe { GetModuleHandleW(null()) };
        let class_name = to_wide("LithosSetupWindow");
        let title = to_wide("Lithos");

        let icon_big = unsafe {
            let ic = LoadImageW(
                hinstance,
                std::ptr::without_provenance::<u16>(1),
                IMAGE_ICON,
                32,
                32,
                LR_DEFAULTCOLOR,
            );
            if ic.is_null() {
                LoadIconW(null_mut(), IDI_APPLICATION)
            } else {
                ic
            }
        };
        let icon_small = unsafe {
            let ic = LoadImageW(
                hinstance,
                std::ptr::without_provenance::<u16>(1),
                IMAGE_ICON,
                16,
                16,
                LR_DEFAULTCOLOR,
            );
            if ic.is_null() {
                LoadIconW(null_mut(), IDI_APPLICATION)
            } else {
                ic
            }
        };

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: icon_big,
            hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: icon_small,
        };

        if unsafe { RegisterClassExW(&wc) } == 0 {
            return 1;
        }

        let progress = Arc::new(Mutex::new(UiProgress {
            status: "Preparing installation".to_string(),
            downloaded: 0,
            total: None,
            percent: 0,
            finished: false,
            error: None,
        }));
        let cancel = Arc::new(AtomicBool::new(false));

        let mut state = Box::new(WindowState {
            progress: Arc::clone(&progress),
            cancel: Arc::clone(&cancel),
            hover_cancel: false,
            pressed_cancel: false,
            font_title: make_font(-30, 600),
            font_sub: make_font(-14, 400),
            font_body: make_font(-15, 500),
            font_btn: make_font(-14, 500),
        });

        let screen_w = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        let x = (screen_w - WIN_WIDTH) / 2;
        let y = (screen_h - WIN_HEIGHT) / 2;

        let state_ptr = (&mut *state) as *mut WindowState as *mut c_void;
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                title.as_ptr(),
                WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN,
                x,
                y,
                WIN_WIDTH,
                WIN_HEIGHT,
                null_mut(),
                null_mut(),
                hinstance,
                state_ptr,
            )
        };
        if hwnd.is_null() {
            return 1;
        }

        unsafe {
            let dark_mode: i32 = 1;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
                (&dark_mode as *const i32) as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );
            let caption_color = COLOR_BG;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_CAPTION_COLOR as u32,
                (&caption_color as *const COLORREF) as *const c_void,
                std::mem::size_of::<COLORREF>() as u32,
            );
            let border_color = rgb(44, 48, 56);
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_BORDER_COLOR as u32,
                (&border_color as *const COLORREF) as *const c_void,
                std::mem::size_of::<COLORREF>() as u32,
            );

            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
        }

        let hwnd_raw = hwnd as usize;
        let worker_progress = Arc::clone(&progress);
        let worker_cancel = Arc::clone(&cancel);
        let worker = thread::spawn(move || {
            run_install_pipeline(hwnd_raw, mode, worker_progress, worker_cancel);
        });

        let mut msg: MSG = unsafe { std::mem::zeroed() };
        unsafe {
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        let _ = worker.join();
        unsafe {
            DeleteObject(state.font_title);
            DeleteObject(state.font_sub);
            DeleteObject(state.font_body);
            DeleteObject(state.font_btn);
        }

        let failed = progress
            .lock()
            .ok()
            .and_then(|g| g.error.as_ref().map(|_| true))
            .unwrap_or(false);
        if failed { 1 } else { 0 }
    }
}

#[cfg(not(windows))]
mod non_win {
    use super::SetupMode;

    pub fn run(_mode: SetupMode) -> i32 {
        eprintln!("lithos-setup is intended for Windows installations.");
        1
    }
}

fn main() {
    let mode = match parse_args(std::env::args()) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(2);
        }
    };

    #[cfg(windows)]
    let code = win::run(mode);
    #[cfg(not(windows))]
    let code = non_win::run(mode);

    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_and_flags() {
        assert_eq!(
            parse_args(["LithosSetup.exe".to_string()]).unwrap(),
            SetupMode::DownloadAndInstall { launch: true }
        );
        assert_eq!(
            parse_args(["LithosSetup.exe".into(), "--uninstall".into()]).unwrap(),
            SetupMode::Uninstall
        );
        assert_eq!(
            parse_args([
                "LithosSetup.exe".into(),
                "--local".into(),
                "C:\\Lithos.exe".into(),
                "--no-launch".into(),
            ])
            .unwrap(),
            SetupMode::LocalInstall {
                source: std::path::PathBuf::from("C:\\Lithos.exe"),
                launch: false,
            }
        );
    }

    #[test]
    fn formats_sizes_and_percent() {
        assert_eq!(format_mb(10 * 1024 * 1024), "10.0 MB");
        assert_eq!(
            format_progress_bytes(5 * 1024 * 1024, Some(20 * 1024 * 1024)),
            "5.0 MB / 20.0 MB"
        );
        assert_eq!(compute_percent(50, Some(200)), 25);
        assert_eq!(compute_percent(250, Some(200)), 100);
    }
}
