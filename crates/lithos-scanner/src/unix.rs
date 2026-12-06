use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::UNIX_EPOCH;

use lithos_core::NodeFlags;

use crate::{DirReadResult, RawEntry, ScanOptions, ShardedHardlinkSet};

fn is_virtual_mount(path: &Path) -> bool {
    let s = path.to_string_lossy();
    s == "/proc"
        || s == "/sys"
        || s == "/dev"
        || s.starts_with("/proc/")
        || s.starts_with("/sys/")
        || s.starts_with("/dev/")
}

pub(crate) fn read_directory_unix(
    dir: &Path,
    root_dev: u64,
    options: &ScanOptions,
    hardlink_seen: &ShardedHardlinkSet,
) -> DirReadResult {
    if options.skip_virtual_fs && is_virtual_mount(dir) {
        return DirReadResult {
            entries: Vec::new(),
            access_denied: false,
        };
    }

    let Ok(rd) = std::fs::read_dir(dir) else {
        return DirReadResult {
            entries: Vec::new(),
            access_denied: true,
        };
    };

    let mut entries = Vec::new();
    for item in rd {
        let Ok(entry) = item else {
            continue;
        };
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();

        if options.skip_virtual_fs && is_virtual_mount(&path) {
            continue;
        }

        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            entries.push(RawEntry {
                name,
                path,
                logical_size: 0,
                allocated_size: 0,
                modified_at: 0,
                flags: NodeFlags::ACCESS_DENIED,
                should_recurse: false,
                hardlink_deduped_bytes: 0,
                cloud_logical_bytes: 0,
            });
            continue;
        };

        let ft = meta.file_type();
        let is_symlink = ft.is_symlink();
        let is_dir = ft.is_dir();

        let mut flags = NodeFlags::empty();
        if is_dir {
            flags |= NodeFlags::DIR;
        }
        if is_symlink {
            flags |= NodeFlags::SYMLINK;
        }
        if name.starts_with('.') {
            flags |= NodeFlags::HIDDEN;
        }

        let modified_at = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        if is_symlink {
            entries.push(RawEntry {
                name,
                path,
                logical_size: meta.len(),
                allocated_size: 0,
                modified_at,
                flags,
                should_recurse: false,
                hardlink_deduped_bytes: 0,
                cloud_logical_bytes: 0,
            });
            continue;
        }

        if is_dir {
            let same_fs = !options.stay_on_filesystem || root_dev == 0 || meta.dev() == root_dev;
            entries.push(RawEntry {
                name,
                path,
                logical_size: 0,
                allocated_size: 0,
                modified_at,
                flags,
                should_recurse: same_fs,
                hardlink_deduped_bytes: 0,
                cloud_logical_bytes: 0,
            });
            continue;
        }

        let logical_size = meta.len();
        let mut allocated_size = meta.blocks().saturating_mul(512);
        let mut hardlink_deduped_bytes = 0u64;

        if options.dedupe_hardlinks
            && meta.nlink() > 1
            && hardlink_seen.insert_and_check_dup(meta.dev(), meta.ino())
        {
            flags |= NodeFlags::HARDLINK_DUP;
            hardlink_deduped_bytes = allocated_size;
            allocated_size = 0;
        }

        entries.push(RawEntry {
            name,
            path,
            logical_size,
            allocated_size,
            modified_at,
            flags,
            should_recurse: false,
            hardlink_deduped_bytes,
            cloud_logical_bytes: 0,
        });
    }

    DirReadResult {
        entries,
        access_denied: false,
    }
}

pub(crate) fn inspect_file_unix(path: &Path) -> Option<RawEntry> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut flags = NodeFlags::empty();
    if name.starts_with('.') {
        flags |= NodeFlags::HIDDEN;
    }
    if meta.file_type().is_symlink() {
        flags |= NodeFlags::SYMLINK;
    }
    let modified_at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    Some(RawEntry {
        name,
        path: path.to_path_buf(),
        logical_size: meta.len(),
        allocated_size: meta.blocks().saturating_mul(512),
        modified_at,
        flags,
        should_recurse: false,
        hardlink_deduped_bytes: 0,
        cloud_logical_bytes: 0,
    })
}
