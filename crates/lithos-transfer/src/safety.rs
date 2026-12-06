use std::path::{Path, PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SafetyError {
    #[error("Ruta protegida del sistema bloqueada: {0}")]
    ProtectedPath(String),
    #[error("Ruta invalida: {0}")]
    InvalidPath(String),
}

pub fn normalize_for_comparison(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let stripped = raw
        .strip_prefix("\\\\?\\UNC\\")
        .map(|s| format!("\\\\{s}"))
        .or_else(|| raw.strip_prefix("\\\\?\\").map(ToOwned::to_owned))
        .unwrap_or_else(|| raw.into_owned());

    #[cfg(windows)]
    {
        let mut s = stripped.replace('/', "\\").to_ascii_lowercase();
        if s.len() > 3 && s.ends_with('\\') {
            s.pop();
        }
        s
    }
    #[cfg(not(windows))]
    {
        let mut s = stripped;
        if s.len() > 1 && s.ends_with('/') {
            s.pop();
        }
        s
    }
}

pub fn validate_not_protected(path: &Path) -> Result<(), SafetyError> {
    let raw = path.as_os_str();
    if raw.is_empty() {
        return Err(SafetyError::InvalidPath("ruta vacia".into()));
    }

    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let norm = normalize_for_comparison(&canon);
    let norm_raw = normalize_for_comparison(path);

    for candidate in [&norm, &norm_raw] {
        if is_protected_normalized(candidate) {
            return Err(SafetyError::ProtectedPath(
                path.to_string_lossy().into_owned(),
            ));
        }
    }

    Ok(())
}

fn is_protected_normalized(norm: &str) -> bool {
    #[cfg(windows)]
    {
        // Reject drive roots like "c:\" or "c:"
        let bytes = norm.as_bytes();
        if (bytes.len() == 2 && bytes[1] == b':')
            || (bytes.len() == 3 && bytes[1] == b':' && bytes[2] == b'\\')
        {
            return true;
        }

        let sys_drive = std::env::var("SystemDrive")
            .unwrap_or_else(|_| "C:".to_string())
            .to_ascii_lowercase();
        let win_dir = format!("{sys_drive}\\windows");
        let win_apps = format!("{sys_drive}\\program files\\windowsapps");
        let sys_vol = format!("{sys_drive}\\system volume information");
        let recycle = format!("{sys_drive}\\$recycle.bin");
        let program_files = format!("{sys_drive}\\program files");
        let program_files_x86 = format!("{sys_drive}\\program files (x86)");
        let users_dir = format!("{sys_drive}\\users");

        let exact_protected = [
            win_dir.as_str(),
            win_apps.as_str(),
            sys_vol.as_str(),
            recycle.as_str(),
            program_files.as_str(),
            program_files_x86.as_str(),
            users_dir.as_str(),
        ];

        for p in exact_protected {
            if norm == p {
                return true;
            }
        }
        norm.starts_with(&(win_dir + "\\")) || norm.starts_with(&(win_apps + "\\"))
    }

    #[cfg(not(windows))]
    {
        let protected = [
            "/",
            "/system",
            "/System",
            "/usr",
            "/bin",
            "/sbin",
            "/etc",
            "/boot",
            "/lib",
            "/lib64",
            "/proc",
            "/sys",
            "/dev",
            "/var",
            "/home",
            "/Users",
        ];
        protected.contains(&norm)
            || [
                "/System/", "/usr/", "/bin/", "/sbin/", "/etc/", "/boot/", "/proc/", "/sys/",
                "/dev/",
            ]
            .iter()
            .any(|prefix| norm.starts_with(prefix))
    }
}

pub fn to_fs_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if s.starts_with("\\\\?\\") {
            return path.to_path_buf();
        }
        if let Some(unc) = s.strip_prefix("\\\\") {
            return PathBuf::from(format!("\\\\?\\UNC\\{unc}"));
        }
        if s.len() >= 240 && s.as_bytes().get(1) == Some(&b':') {
            return PathBuf::from(format!("\\\\?\\{s}"));
        }
        path.to_path_buf()
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}
