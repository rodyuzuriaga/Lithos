use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use lithos_core::NodeFlags;
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_NO_MORE_FILES, FILETIME, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE, NO_ERROR,
};
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, CreateFileW, FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_ATTRIBUTE_SPARSE_FILE, FILE_ATTRIBUTE_SYSTEM, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FIND_FIRST_EX_LARGE_FETCH,
    FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW,
    GetCompressedFileSizeW, GetFileInformationByHandle, INVALID_FILE_SIZE, OPEN_EXISTING,
    WIN32_FIND_DATAW,
};

use crate::{DirReadResult, RawEntry, ShardedHardlinkSet};

const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
const HARDLINK_PROBE_THRESHOLD: u64 = 65_536;

fn to_extended_wide(path: &Path, append_wildcard: bool) -> Vec<u16> {
    let raw = path.to_string_lossy();
    let mut prefixed = if raw.starts_with("\\\\?\\") {
        raw.into_owned()
    } else if let Some(unc) = raw.strip_prefix("\\\\") {
        format!("\\\\?\\UNC\\{unc}")
    } else {
        format!("\\\\?\\{raw}")
    };

    if append_wildcard {
        if !prefixed.ends_with('\\') {
            prefixed.push('\\');
        }
        prefixed.push('*');
    }

    prefixed.encode_utf16().chain(std::iter::once(0)).collect()
}

fn to_extended_file_wide(path: &Path) -> Vec<u16> {
    to_extended_wide(path, false)
}

#[inline]
fn filetime_to_unix_secs(ft: FILETIME) -> i64 {
    let ticks = (u64::from(ft.dwHighDateTime) << 32) | u64::from(ft.dwLowDateTime);
    let secs = ticks / 10_000_000;
    secs.saturating_sub(11_644_473_600) as i64
}

#[inline]
fn align_to_cluster(size: u64, cluster_size: u64) -> u64 {
    if size == 0 {
        return 0;
    }
    let cs = cluster_size.max(512);
    size.div_ceil(cs) * cs
}

fn compressed_file_size_win(path: &Path, fallback: u64) -> u64 {
    let wide = to_extended_file_wide(path);
    let mut high: u32 = 0;
    let low = unsafe { GetCompressedFileSizeW(wide.as_ptr(), &mut high) };
    if low == INVALID_FILE_SIZE {
        let err = unsafe { GetLastError() };
        if err != NO_ERROR {
            return fallback;
        }
    }
    (u64::from(high) << 32) | u64::from(low)
}

fn query_hardlink_identity(path: &Path) -> Option<(u64, u64, u32)> {
    let wide = to_extended_file_wide(path);
    let handle: HANDLE = unsafe {
        CreateFileW(
            wide.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(handle, &mut info) };
    unsafe {
        CloseHandle(handle);
    }
    if ok == 0 {
        return None;
    }
    let file_id = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Some((u64::from(info.dwVolumeSerialNumber), file_id, info.nNumberOfLinks))
}

fn build_entry(
    full_path: PathBuf,
    name: String,
    data: &WIN32_FIND_DATAW,
    cluster_size: u64,
    dedupe_hardlinks: bool,
    hardlink_seen: &ShardedHardlinkSet,
) -> RawEntry {
    let attrs = data.dwFileAttributes;
    let is_dir = (attrs & FILE_ATTRIBUTE_DIRECTORY) != 0;
    let is_reparse = (attrs & FILE_ATTRIBUTE_REPARSE_POINT) != 0;
    let is_hidden = (attrs & FILE_ATTRIBUTE_HIDDEN) != 0;
    let is_system = (attrs & FILE_ATTRIBUTE_SYSTEM) != 0;
    let is_cloud = (attrs & FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS) != 0
        || (attrs & FILE_ATTRIBUTE_RECALL_ON_OPEN) != 0
        || ((attrs & FILE_ATTRIBUTE_OFFLINE) != 0 && is_reparse);

    let mut flags = NodeFlags::empty();
    if is_dir {
        flags |= NodeFlags::DIR;
    }
    if is_hidden {
        flags |= NodeFlags::HIDDEN;
    }
    if is_system {
        flags |= NodeFlags::SYSTEM;
    }
    if is_reparse {
        flags |= NodeFlags::REPARSE_POINT;
    }
    if is_cloud {
        flags |= NodeFlags::CLOUD_PLACEHOLDER;
    }

    let modified_at = filetime_to_unix_secs(data.ftLastWriteTime);

    if is_dir {
        return RawEntry {
            name,
            path: full_path,
            logical_size: 0,
            allocated_size: 0,
            modified_at,
            flags,
            should_recurse: !is_reparse,
            hardlink_deduped_bytes: 0,
            cloud_logical_bytes: 0,
        };
    }

    let logical_size = (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow);
    let mut allocated_size;
    let mut cloud_logical_bytes = 0u64;
    let mut hardlink_deduped_bytes = 0u64;

    if is_cloud {
        allocated_size = 0;
        cloud_logical_bytes = logical_size;
    } else if (attrs & (FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_SPARSE_FILE)) != 0 {
        let fallback = align_to_cluster(logical_size, cluster_size);
        allocated_size = compressed_file_size_win(&full_path, fallback);
    } else {
        allocated_size = align_to_cluster(logical_size, cluster_size);
    }

    if dedupe_hardlinks
        && !is_cloud
        && logical_size >= HARDLINK_PROBE_THRESHOLD
        && let Some((vol, fid, nlinks)) = query_hardlink_identity(&full_path)
        && nlinks > 1
        && hardlink_seen.insert_and_check_dup(vol, fid)
    {
        flags |= NodeFlags::HARDLINK_DUP;
        hardlink_deduped_bytes = allocated_size;
        allocated_size = 0;
    }

    RawEntry {
        name,
        path: full_path,
        logical_size,
        allocated_size,
        modified_at,
        flags,
        should_recurse: false,
        hardlink_deduped_bytes,
        cloud_logical_bytes,
    }
}

pub(crate) fn read_directory_win(
    dir: &Path,
    cluster_size: u64,
    dedupe_hardlinks: bool,
    hardlink_seen: &ShardedHardlinkSet,
) -> DirReadResult {
    let pattern = to_extended_wide(dir, true);
    let mut find_data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let handle: HANDLE = unsafe {
        FindFirstFileExW(
            pattern.as_ptr(),
            FindExInfoBasic,
            &mut find_data as *mut _ as *mut core::ffi::c_void,
            FindExSearchNameMatch,
            std::ptr::null_mut(),
            FIND_FIRST_EX_LARGE_FETCH,
        )
    };

    if handle == INVALID_HANDLE_VALUE {
        let err = unsafe { GetLastError() };
        return DirReadResult {
            entries: Vec::new(),
            access_denied: err == ERROR_ACCESS_DENIED,
        };
    }

    let mut entries = Vec::new();
    loop {
        let name_len = find_data
            .cFileName
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(find_data.cFileName.len());
        let name_os = std::ffi::OsString::from_wide(&find_data.cFileName[..name_len]);
        let name = name_os.to_string_lossy().into_owned();

        if name != "." && name != ".." {
            let full_path = dir.join(&name);
            entries.push(build_entry(
                full_path,
                name,
                &find_data,
                cluster_size,
                dedupe_hardlinks,
                hardlink_seen,
            ));
        }

        let has_next = unsafe { FindNextFileW(handle, &mut find_data) };
        if has_next == 0 {
            let err = unsafe { GetLastError() };
            if err != ERROR_NO_MORE_FILES && err == ERROR_ACCESS_DENIED {
                unsafe { FindClose(handle) };
                return DirReadResult {
                    entries,
                    access_denied: true,
                };
            }
            break;
        }
    }

    unsafe {
        FindClose(handle);
    }

    DirReadResult {
        entries,
        access_denied: false,
    }
}

pub(crate) fn inspect_file_win(
    path: &Path,
    cluster_size: u64,
    dedupe_hardlinks: bool,
) -> Option<RawEntry> {
    let wide = to_extended_file_wide(path);
    let mut find_data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let handle: HANDLE = unsafe {
        FindFirstFileExW(
            wide.as_ptr(),
            FindExInfoBasic,
            &mut find_data as *mut _ as *mut core::ffi::c_void,
            FindExSearchNameMatch,
            std::ptr::null_mut(),
            0,
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return None;
    }
    unsafe {
        FindClose(handle);
    }
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let seen = ShardedHardlinkSet::new();
    Some(build_entry(
        path.to_path_buf(),
        name,
        &find_data,
        cluster_size,
        dedupe_hardlinks,
        &seen,
    ))
}
