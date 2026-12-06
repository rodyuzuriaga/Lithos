use std::path::Path;

use serde::{Deserialize, Serialize};
use sysinfo::{DiskKind as SysDiskKind, Disks};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiskKind {
    Ssd,
    Hdd,
    Removable,
    Network,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VolumeInfo {
    pub mount_point: String,
    pub name: String,
    pub fs_type: String,
    pub kind: DiskKind,
    pub total_bytes: u64,
    pub available_bytes: u64,
    pub used_bytes: u64,
    pub is_removable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuickTarget {
    pub id: String,
    pub label: String,
    pub path: String,
    pub category: String,
    pub exists: bool,
}

pub fn list_volumes() -> Vec<VolumeInfo> {
    let disks = Disks::new_with_refreshed_list();
    let mut volumes: Vec<VolumeInfo> = disks
        .iter()
        .map(|d| {
            let total = d.total_space();
            let available = d.available_space();
            let used = total.saturating_sub(available);
            let mount_point = d.mount_point().to_string_lossy().into_owned();
            let raw_name = d.name().to_string_lossy().into_owned();
            let name = if raw_name.trim().is_empty() {
                mount_point.clone()
            } else {
                raw_name
            };
            let kind = if d.is_removable() {
                DiskKind::Removable
            } else {
                match d.kind() {
                    SysDiskKind::SSD => DiskKind::Ssd,
                    SysDiskKind::HDD => DiskKind::Hdd,
                    SysDiskKind::Unknown(_) => DiskKind::Unknown,
                }
            };
            VolumeInfo {
                mount_point,
                name,
                fs_type: d.file_system().to_string_lossy().into_owned(),
                kind,
                total_bytes: total,
                available_bytes: available,
                used_bytes: used,
                is_removable: d.is_removable(),
            }
        })
        .collect();

    volumes.sort_by(|a, b| a.mount_point.cmp(&b.mount_point));
    volumes
}

pub fn list_quick_targets() -> Vec<QuickTarget> {
    let mut targets = Vec::new();

    let mut push_if_exists = |id: &str, label: &str, path_opt: Option<std::path::PathBuf>, cat: &str| {
        if let Some(p) = path_opt
            && p.exists()
        {
            targets.push(QuickTarget {
                id: id.to_string(),
                label: label.to_string(),
                path: p.to_string_lossy().into_owned(),
                category: cat.to_string(),
                exists: true,
            });
        }
    };

    push_if_exists("downloads", "Descargas", dirs::download_dir(), "usuario");
    push_if_exists("home", "Perfil de usuario", dirs::home_dir(), "usuario");
    push_if_exists("desktop", "Escritorio", dirs::desktop_dir(), "usuario");
    push_if_exists("documents", "Documentos", dirs::document_dir(), "usuario");

    #[cfg(windows)]
    {
        push_if_exists("appdata_local", "AppData Local", dirs::data_local_dir(), "aplicaciones");
        push_if_exists("appdata_roaming", "AppData Roaming", dirs::data_dir(), "aplicaciones");
        if let Ok(pf) = std::env::var("ProgramFiles") {
            push_if_exists(
                "program_files",
                "Archivos de programa",
                Some(std::path::PathBuf::from(pf)),
                "aplicaciones",
            );
        }
        if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
            push_if_exists(
                "program_files_x86",
                "Archivos de programa (x86)",
                Some(std::path::PathBuf::from(pf86)),
                "aplicaciones",
            );
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = dirs::home_dir() {
            push_if_exists("library", "Biblioteca (Library)", Some(home.join("Library")), "aplicaciones");
        }
        push_if_exists(
            "applications",
            "Aplicaciones",
            Some(std::path::PathBuf::from("/Applications")),
            "aplicaciones",
        );
    }

    #[cfg(target_os = "linux")]
    {
        push_if_exists("local_share", "Datos locales (.local/share)", dirs::data_local_dir(), "aplicaciones");
        push_if_exists("cache_dir", "Cache de usuario (.cache)", dirs::cache_dir(), "aplicaciones");
    }

    targets
}

pub fn find_volume_for_path(path: &Path) -> Option<VolumeInfo> {
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let abs_str = strip_win_prefix(&abs.to_string_lossy()).to_ascii_lowercase();

    let volumes = list_volumes();
    let mut best: Option<VolumeInfo> = None;
    let mut best_len = 0usize;

    for vol in volumes {
        let mount_norm = vol.mount_point.to_ascii_lowercase();
        if abs_str.starts_with(&mount_norm) && mount_norm.len() > best_len {
            best_len = mount_norm.len();
            best = Some(vol);
        }
    }

    best
}

pub fn same_volume(a: &Path, b: &Path) -> bool {
    #[cfg(windows)]
    {
        windows_impl::same_volume_win(a, b)
    }
    #[cfg(unix)]
    {
        unix_impl::same_volume_unix(a, b)
    }
}

pub fn cluster_size_for_path(path: &Path) -> u64 {
    #[cfg(windows)]
    {
        windows_impl::cluster_size_win(path)
    }
    #[cfg(unix)]
    {
        let _ = path;
        4096
    }
}

fn strip_win_prefix(s: &str) -> &str {
    s.strip_prefix("\\\\?\\").unwrap_or(s)
}

#[cfg(windows)]
mod windows_impl {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceW, GetVolumePathNameW};

    fn resolve_existing_or_ancestor(path: &Path) -> std::path::PathBuf {
        let mut cur = path.to_path_buf();
        while !cur.exists() {
            let Some(parent) = cur.parent() else {
                break;
            };
            cur = parent.to_path_buf();
        }
        std::fs::canonicalize(&cur).unwrap_or(cur)
    }

    fn volume_root_for(path: &Path) -> Option<String> {
        let target = resolve_existing_or_ancestor(path);
        let wide: Vec<u16> = target
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mut buf = vec![0u16; 512];
        let ok = unsafe { GetVolumePathNameW(wide.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) };
        if ok == 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]).to_ascii_lowercase())
    }

    pub fn same_volume_win(a: &Path, b: &Path) -> bool {
        match (volume_root_for(a), volume_root_for(b)) {
            (Some(va), Some(vb)) => va == vb,
            _ => false,
        }
    }

    pub fn cluster_size_win(path: &Path) -> u64 {
        let Some(root) = volume_root_for(path) else {
            return 4096;
        };
        let wide: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        let mut sectors_per_cluster: u32 = 0;
        let mut bytes_per_sector: u32 = 0;
        let mut free_clusters: u32 = 0;
        let mut total_clusters: u32 = 0;
        let ok = unsafe {
            GetDiskFreeSpaceW(
                wide.as_ptr(),
                &mut sectors_per_cluster,
                &mut bytes_per_sector,
                &mut free_clusters,
                &mut total_clusters,
            )
        };
        if ok == 0 || sectors_per_cluster == 0 || bytes_per_sector == 0 {
            return 4096;
        }
        u64::from(sectors_per_cluster) * u64::from(bytes_per_sector)
    }
}

#[cfg(unix)]
mod unix_impl {
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;

    fn dev_id(path: &Path) -> Option<u64> {
        let mut cur = path.to_path_buf();
        while !cur.exists() {
            cur = cur.parent()?.to_path_buf();
        }
        std::fs::metadata(&cur).ok().map(|m| m.dev())
    }

    pub fn same_volume_unix(a: &Path, b: &Path) -> bool {
        match (dev_id(a), dev_id(b)) {
            (Some(da), Some(db)) => da == db,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_volumes_returns_at_least_one_mounted_volume() {
        let vols = list_volumes();
        assert!(!vols.is_empty());
    }

    #[test]
    fn same_volume_detects_shared_temp_root() {
        let tmp = std::env::temp_dir();
        let a = tmp.join("lithos_vol_a");
        let b = tmp.join("lithos_vol_b");
        assert!(same_volume(&a, &b));
    }

    #[test]
    fn cluster_size_is_power_of_two_and_reasonable() {
        let tmp = std::env::temp_dir();
        let cs = cluster_size_for_path(&tmp);
        assert!(cs >= 512 && cs.is_power_of_two());
    }
}
