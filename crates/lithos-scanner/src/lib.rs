use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossbeam_channel::{RecvTimeoutError, unbounded};
use lithos_core::{FsArena, NodeFlags, NodeId};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[derive(Debug, Error)]
pub enum ScanError {
    #[error("La ruta de escaneo no existe o no es accesible: {0}")]
    InvalidRoot(String),
    #[error("Escaneo cancelado por el usuario")]
    Cancelled,
    #[error("Error de entrada/salida: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanOptions {
    pub dedupe_hardlinks: bool,
    pub stay_on_filesystem: bool,
    pub skip_virtual_fs: bool,
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            dedupe_hardlinks: true,
            stay_on_filesystem: true,
            skip_virtual_fs: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopEntrySnapshot {
    pub name: String,
    pub allocated_bytes: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanProgress {
    pub scanned_files: u64,
    pub scanned_dirs: u64,
    pub allocated_bytes: u64,
    pub logical_bytes: u64,
    pub hidden_bytes: u64,
    pub access_denied: u64,
    pub current_path: String,
    pub elapsed_ms: u64,
    pub top_entries: Vec<TopEntrySnapshot>,
}

pub(crate) struct RawEntry {
    pub name: String,
    pub path: PathBuf,
    pub logical_size: u64,
    pub allocated_size: u64,
    pub modified_at: i64,
    pub flags: NodeFlags,
    pub should_recurse: bool,
    pub hardlink_deduped_bytes: u64,
    pub cloud_logical_bytes: u64,
}

pub(crate) struct DirReadResult {
    pub entries: Vec<RawEntry>,
    pub access_denied: bool,
}

struct DirTask {
    path: PathBuf,
    parent_id: NodeId,
    top_bucket: Option<usize>,
}

struct TopBucket {
    name: String,
    is_dir: bool,
    bytes: AtomicU64,
}

pub fn scan_path<F>(
    root: &Path,
    options: &ScanOptions,
    cancel: Arc<AtomicBool>,
    on_progress: F,
) -> Result<FsArena, ScanError>
where
    F: Fn(ScanProgress) + Send + Sync + 'static,
{
    if !root.exists() {
        return Err(ScanError::InvalidRoot(root.to_string_lossy().into_owned()));
    }

    let root_canon = canonical_clean(root);
    let started = Instant::now();

    if root_canon.is_file() {
        let mut arena = FsArena::new(root_canon.clone());
        let entry = inspect_single_file(&root_canon, options);
        if let Some(e) = entry {
            arena.add_node(
                NodeId(0),
                &e.name,
                e.logical_size,
                e.allocated_size,
                e.modified_at,
                e.flags,
            );
        }
        arena.rollup();
        arena.scan_duration_ms = started.elapsed().as_millis() as u64;
        return Ok(arena);
    }

    let cluster_size = lithos_volumes::cluster_size_for_path(&root_canon);
    let root_dev = platform_root_dev(&root_canon);

    let arena = Arc::new(Mutex::new(FsArena::new(root_canon.clone())));
    let hardlink_seen = Arc::new(ShardedHardlinkSet::new());

    let scanned_files = Arc::new(AtomicU64::new(0));
    let scanned_dirs = Arc::new(AtomicU64::new(0));
    let allocated_bytes = Arc::new(AtomicU64::new(0));
    let logical_bytes = Arc::new(AtomicU64::new(0));
    let hidden_bytes = Arc::new(AtomicU64::new(0));
    let access_denied = Arc::new(AtomicU64::new(0));
    let current_path = Arc::new(Mutex::new(root_canon.to_string_lossy().into_owned()));

    let first_read = read_directory(
        &root_canon,
        cluster_size,
        root_dev,
        options,
        &hardlink_seen,
    );

    if first_read.access_denied {
        return Err(ScanError::InvalidRoot(root_canon.to_string_lossy().into_owned()));
    }

    let (tx, rx) = unbounded::<DirTask>();
    let active_tasks = Arc::new(AtomicUsize::new(0));
    let done = Arc::new(AtomicBool::new(false));
    let mut top_buckets_vec: Vec<TopBucket> = Vec::new();

    {
        let mut arena_guard = arena.lock().expect("arena mutex poisoned");
        for entry in first_read.entries {
            if entry.hardlink_deduped_bytes > 0 {
                arena_guard.hardlink_deduped_bytes = arena_guard
                    .hardlink_deduped_bytes
                    .saturating_add(entry.hardlink_deduped_bytes);
            }
            if entry.cloud_logical_bytes > 0 {
                arena_guard.cloud_placeholder_count += 1;
                arena_guard.cloud_logical_bytes = arena_guard
                    .cloud_logical_bytes
                    .saturating_add(entry.cloud_logical_bytes);
            }

            let is_dir = entry.flags.contains(NodeFlags::DIR);
            let is_hidden = entry.flags.intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM);
            let bucket_idx = top_buckets_vec.len();
            top_buckets_vec.push(TopBucket {
                name: entry.name.clone(),
                is_dir,
                bytes: AtomicU64::new(entry.allocated_size),
            });

            if !is_dir {
                scanned_files.fetch_add(1, Ordering::Relaxed);
                allocated_bytes.fetch_add(entry.allocated_size, Ordering::Relaxed);
                logical_bytes.fetch_add(entry.logical_size, Ordering::Relaxed);
                if is_hidden {
                    hidden_bytes.fetch_add(entry.allocated_size, Ordering::Relaxed);
                }
            } else {
                scanned_dirs.fetch_add(1, Ordering::Relaxed);
            }
            if entry.flags.contains(NodeFlags::ACCESS_DENIED) {
                access_denied.fetch_add(1, Ordering::Relaxed);
            }

            let child_id = arena_guard.add_node(
                NodeId(0),
                &entry.name,
                entry.logical_size,
                entry.allocated_size,
                entry.modified_at,
                entry.flags,
            );

            if entry.should_recurse {
                active_tasks.fetch_add(1, Ordering::AcqRel);
                let _ = tx.send(DirTask {
                    path: entry.path,
                    parent_id: child_id,
                    top_bucket: Some(bucket_idx),
                });
            }
        }
    }

    let top_buckets = Arc::new(top_buckets_vec);

    if active_tasks.load(Ordering::Acquire) == 0 {
        done.store(true, Ordering::Release);
    }

    let worker_count = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 12))
        .unwrap_or(4);

    std::thread::scope(|scope| {
        if !done.load(Ordering::Acquire) {
            for _ in 0..worker_count {
                let rx = rx.clone();
                let tx = tx.clone();
                let active_tasks = Arc::clone(&active_tasks);
                let done = Arc::clone(&done);
                let cancel = Arc::clone(&cancel);
                let arena = Arc::clone(&arena);
                let hardlink_seen = Arc::clone(&hardlink_seen);
                let scanned_files = Arc::clone(&scanned_files);
                let scanned_dirs = Arc::clone(&scanned_dirs);
                let allocated_bytes = Arc::clone(&allocated_bytes);
                let logical_bytes = Arc::clone(&logical_bytes);
                let hidden_bytes = Arc::clone(&hidden_bytes);
                let access_denied = Arc::clone(&access_denied);
                let current_path = Arc::clone(&current_path);
                let top_buckets = Arc::clone(&top_buckets);

                scope.spawn(move || {
                    while !done.load(Ordering::Acquire) && !cancel.load(Ordering::Relaxed) {
                        let task = match rx.recv_timeout(Duration::from_millis(15)) {
                            Ok(t) => t,
                            Err(RecvTimeoutError::Timeout) => {
                                if active_tasks.load(Ordering::Acquire) == 0 {
                                    done.store(true, Ordering::Release);
                                    break;
                                }
                                continue;
                            }
                            Err(RecvTimeoutError::Disconnected) => break,
                        };

                        if cancel.load(Ordering::Relaxed) {
                            if active_tasks.fetch_sub(1, Ordering::AcqRel) == 1 {
                                done.store(true, Ordering::Release);
                            }
                            break;
                        }

                        if let Ok(mut guard) = current_path.try_lock() {
                            *guard = task.path.to_string_lossy().into_owned();
                        }

                        let res = read_directory(
                            &task.path,
                            cluster_size,
                            root_dev,
                            options,
                            &hardlink_seen,
                        );

                        if res.access_denied {
                            access_denied.fetch_add(1, Ordering::Relaxed);
                            if let Ok(mut arena_guard) = arena.lock()
                                && let Some(node) = arena_guard.nodes.get_mut(task.parent_id.0 as usize)
                            {
                                node.flags |= NodeFlags::ACCESS_DENIED;
                                node.inaccessible_count = node.inaccessible_count.saturating_add(1);
                            }
                        } else if !res.entries.is_empty() {
                            let mut sub_tasks = Vec::new();
                            let mut local_files = 0u64;
                            let mut local_dirs = 0u64;
                            let mut local_alloc = 0u64;
                            let mut local_logical = 0u64;
                            let mut local_hidden = 0u64;
                            let mut local_denied = 0u64;

                            {
                                let mut arena_guard = arena.lock().expect("arena mutex poisoned");
                                for entry in res.entries {
                                    if entry.hardlink_deduped_bytes > 0 {
                                        arena_guard.hardlink_deduped_bytes = arena_guard
                                            .hardlink_deduped_bytes
                                            .saturating_add(entry.hardlink_deduped_bytes);
                                    }
                                    if entry.cloud_logical_bytes > 0 {
                                        arena_guard.cloud_placeholder_count += 1;
                                        arena_guard.cloud_logical_bytes = arena_guard
                                            .cloud_logical_bytes
                                            .saturating_add(entry.cloud_logical_bytes);
                                    }

                                    let is_dir = entry.flags.contains(NodeFlags::DIR);
                                    let is_hidden =
                                        entry.flags.intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM);

                                    if is_dir {
                                        local_dirs += 1;
                                    } else {
                                        local_files += 1;
                                        local_alloc = local_alloc.saturating_add(entry.allocated_size);
                                        local_logical =
                                            local_logical.saturating_add(entry.logical_size);
                                        if is_hidden {
                                            local_hidden =
                                                local_hidden.saturating_add(entry.allocated_size);
                                        }
                                    }
                                    if entry.flags.contains(NodeFlags::ACCESS_DENIED) {
                                        local_denied += 1;
                                    }

                                    let child_id = arena_guard.add_node(
                                        task.parent_id,
                                        &entry.name,
                                        entry.logical_size,
                                        entry.allocated_size,
                                        entry.modified_at,
                                        entry.flags,
                                    );

                                    if entry.should_recurse {
                                        sub_tasks.push(DirTask {
                                            path: entry.path,
                                            parent_id: child_id,
                                            top_bucket: task.top_bucket,
                                        });
                                    }
                                }
                            }

                            if local_files > 0 {
                                scanned_files.fetch_add(local_files, Ordering::Relaxed);
                            }
                            if local_dirs > 0 {
                                scanned_dirs.fetch_add(local_dirs, Ordering::Relaxed);
                            }
                            if local_alloc > 0 {
                                allocated_bytes.fetch_add(local_alloc, Ordering::Relaxed);
                                if let Some(bidx) = task.top_bucket {
                                    top_buckets[bidx]
                                        .bytes
                                        .fetch_add(local_alloc, Ordering::Relaxed);
                                }
                            }
                            if local_logical > 0 {
                                logical_bytes.fetch_add(local_logical, Ordering::Relaxed);
                            }
                            if local_hidden > 0 {
                                hidden_bytes.fetch_add(local_hidden, Ordering::Relaxed);
                            }
                            if local_denied > 0 {
                                access_denied.fetch_add(local_denied, Ordering::Relaxed);
                            }

                            if !sub_tasks.is_empty() {
                                active_tasks.fetch_add(sub_tasks.len(), Ordering::AcqRel);
                                for st in sub_tasks {
                                    let _ = tx.send(st);
                                }
                            }
                        }

                        if active_tasks.fetch_sub(1, Ordering::AcqRel) == 1 {
                            done.store(true, Ordering::Release);
                        }
                    }
                });
            }
        }

        // Progress reporter loop on the coordinating thread.
        while !done.load(Ordering::Acquire) && !cancel.load(Ordering::Relaxed) {
            emit_progress(
                &on_progress,
                &scanned_files,
                &scanned_dirs,
                &allocated_bytes,
                &logical_bytes,
                &hidden_bytes,
                &access_denied,
                &current_path,
                &top_buckets,
                started,
            );
            std::thread::sleep(Duration::from_millis(100));
        }
    });

    if cancel.load(Ordering::Relaxed) {
        return Err(ScanError::Cancelled);
    }

    emit_progress(
        &on_progress,
        &scanned_files,
        &scanned_dirs,
        &allocated_bytes,
        &logical_bytes,
        &hidden_bytes,
        &access_denied,
        &current_path,
        &top_buckets,
        started,
    );

    let mut final_arena = Arc::try_unwrap(arena)
        .expect("all worker threads joined")
        .into_inner()
        .expect("arena mutex poisoned");
    final_arena.rollup();
    final_arena.scan_duration_ms = started.elapsed().as_millis() as u64;

    if let Some(vol) = lithos_volumes::find_volume_for_path(&root_canon)
        && paths_equal_root(&root_canon, Path::new(&vol.mount_point))
    {
        final_arena.volume_used_bytes = Some(vol.used_bytes);
        final_arena.volume_total_bytes = Some(vol.total_bytes);
    }

    Ok(final_arena)
}

#[allow(clippy::too_many_arguments)]
fn emit_progress<F>(
    on_progress: &F,
    scanned_files: &AtomicU64,
    scanned_dirs: &AtomicU64,
    allocated_bytes: &AtomicU64,
    logical_bytes: &AtomicU64,
    hidden_bytes: &AtomicU64,
    access_denied: &AtomicU64,
    current_path: &Mutex<String>,
    top_buckets: &[TopBucket],
    started: Instant,
) where
    F: Fn(ScanProgress),
{
    let mut top_entries: Vec<TopEntrySnapshot> = top_buckets
        .iter()
        .map(|b| TopEntrySnapshot {
            name: b.name.clone(),
            allocated_bytes: b.bytes.load(Ordering::Relaxed),
            is_dir: b.is_dir,
        })
        .collect();
    top_entries.sort_by_key(|a| std::cmp::Reverse(a.allocated_bytes));
    top_entries.truncate(8);

    let cur = current_path
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();

    on_progress(ScanProgress {
        scanned_files: scanned_files.load(Ordering::Relaxed),
        scanned_dirs: scanned_dirs.load(Ordering::Relaxed),
        allocated_bytes: allocated_bytes.load(Ordering::Relaxed),
        logical_bytes: logical_bytes.load(Ordering::Relaxed),
        hidden_bytes: hidden_bytes.load(Ordering::Relaxed),
        access_denied: access_denied.load(Ordering::Relaxed),
        current_path: cur,
        elapsed_ms: started.elapsed().as_millis() as u64,
        top_entries,
    });
}

fn canonical_clean(path: &Path) -> PathBuf {
    let canon = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    #[cfg(windows)]
    {
        let s = canon.to_string_lossy();
        if let Some(stripped) = s.strip_prefix("\\\\?\\UNC\\") {
            return PathBuf::from(format!("\\\\{stripped}"));
        }
        if let Some(stripped) = s.strip_prefix("\\\\?\\") {
            return PathBuf::from(stripped);
        }
        canon
    }
    #[cfg(not(windows))]
    {
        canon
    }
}

fn paths_equal_root(a: &Path, b: &Path) -> bool {
    let sa = a.to_string_lossy().trim_end_matches(['\\', '/']).to_ascii_lowercase();
    let sb = b.to_string_lossy().trim_end_matches(['\\', '/']).to_ascii_lowercase();
    sa == sb
}

pub(crate) struct ShardedHardlinkSet {
    shards: [Mutex<std::collections::HashSet<(u64, u64)>>; 16],
}

impl ShardedHardlinkSet {
    pub fn new() -> Self {
        Self {
            shards: std::array::from_fn(|_| Mutex::new(std::collections::HashSet::new())),
        }
    }

    /// Returns `true` if the inode/file-id was already seen (i.e. this is a duplicate hardlink).
    pub fn insert_and_check_dup(&self, vol: u64, file_id: u64) -> bool {
        let idx = ((file_id ^ vol) as usize) & 15;
        let mut set = self.shards[idx].lock().expect("hardlink shard poisoned");
        !set.insert((vol, file_id))
    }
}

fn read_directory(
    dir: &Path,
    cluster_size: u64,
    root_dev: u64,
    options: &ScanOptions,
    hardlink_seen: &ShardedHardlinkSet,
) -> DirReadResult {
    #[cfg(windows)]
    {
        let _ = (root_dev, options.skip_virtual_fs);
        windows::read_directory_win(dir, cluster_size, options.dedupe_hardlinks, hardlink_seen)
    }
    #[cfg(unix)]
    {
        let _ = cluster_size;
        unix::read_directory_unix(dir, root_dev, options, hardlink_seen)
    }
}

fn inspect_single_file(path: &Path, options: &ScanOptions) -> Option<RawEntry> {
    #[cfg(windows)]
    {
        let cluster = lithos_volumes::cluster_size_for_path(path);
        windows::inspect_file_win(path, cluster, options.dedupe_hardlinks)
    }
    #[cfg(unix)]
    {
        let _ = options;
        unix::inspect_file_unix(path)
    }
}

fn platform_root_dev(path: &Path) -> u64 {
    #[cfg(windows)]
    {
        let _ = path;
        0
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(path).map(|m| m.dev()).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn scans_nested_directories_and_hidden_files() {
        let tmp = TempDir::new().unwrap();
        let sub = tmp.path().join("sub");
        fs::create_dir_all(&sub).unwrap();

        {
            let mut f1 = File::create(tmp.path().join("visible.bin")).unwrap();
            f1.write_all(&vec![1u8; 8192]).unwrap();
        }

        let hidden_path = sub.join(".hidden_blob");
        {
            let mut f2 = File::create(&hidden_path).unwrap();
            f2.write_all(&vec![2u8; 16384]).unwrap();
        }

        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            use windows_sys::Win32::Storage::FileSystem::{
                FILE_ATTRIBUTE_HIDDEN, SetFileAttributesW,
            };
            let wide: Vec<u16> = hidden_path
                .as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_HIDDEN);
            }
        }

        let cancel = Arc::new(AtomicBool::new(false));
        let arena = scan_path(tmp.path(), &ScanOptions::default(), cancel, |_| {}).unwrap();
        let root = arena.get(NodeId(0)).unwrap();
        assert_eq!(root.file_count, 2);
        assert_eq!(root.dir_count, 1);
        assert!(root.logical_size >= 8192 + 16384);
        assert!(root.allocated_size >= 8192 + 16384);
        assert!(root.hidden_allocated_size >= 16384);
    }

    #[test]
    fn deduplicates_hardlinks() {
        let tmp = TempDir::new().unwrap();
        let p1 = tmp.path().join("original.dat");
        let p2 = tmp.path().join("hardlink.dat");
        {
            let mut f = File::create(&p1).unwrap();
            f.write_all(&vec![7u8; 128 * 1024]).unwrap();
        }
        fs::hard_link(&p1, &p2).unwrap();

        let cancel = Arc::new(AtomicBool::new(false));
        let arena = scan_path(tmp.path(), &ScanOptions::default(), cancel, |_| {}).unwrap();
        let root = arena.get(NodeId(0)).unwrap();
        assert_eq!(root.file_count, 2);
        // Only one copy's allocated size should count towards total allocated size.
        assert!(root.allocated_size < 200 * 1024);
        assert!(arena.hardlink_deduped_bytes >= 128 * 1024);
    }

    #[test]
    fn respects_cancellation_flag() {
        let tmp = TempDir::new().unwrap();
        let sub = tmp.path().join("a").join("b");
        fs::create_dir_all(&sub).unwrap();
        File::create(sub.join("f.txt")).unwrap();

        let cancel = Arc::new(AtomicBool::new(true));
        let res = scan_path(tmp.path(), &ScanOptions::default(), cancel, |_| {});
        assert!(matches!(res, Err(ScanError::Cancelled)));
    }
}
