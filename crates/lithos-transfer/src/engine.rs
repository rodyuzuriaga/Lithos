use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::preflight::{CollisionPolicy, TransferMode, TransferRequest, run_preflight};
use crate::safety::{to_fs_path, validate_not_protected};

const COPY_BUF_SIZE: usize = 1024 * 1024;

#[derive(Debug, Error)]
pub enum TransferError {
    #[error("Validacion previa fallida: {0}")]
    PreflightFailed(String),
    #[error("Operacion cancelada por el usuario")]
    Cancelled,
    #[error("Error de verificacion de integridad BLAKE3 en {0}")]
    ChecksumMismatch(String),
    #[error("Error de entrada/salida: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct TransferControl {
    pub pause: Arc<AtomicBool>,
    pub cancel: Arc<AtomicBool>,
}

impl Default for TransferControl {
    fn default() -> Self {
        Self {
            pause: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferState {
    Running,
    Paused,
    Verifying,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferProgress {
    pub job_id: String,
    pub state: TransferState,
    pub completed_bytes: u64,
    pub total_bytes: u64,
    pub completed_files: u64,
    pub total_files: u64,
    pub bytes_per_sec: f64,
    pub eta_seconds: Option<u64>,
    pub current_item: String,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferredItemRecord {
    pub source_path: String,
    pub dest_path: Option<String>,
    pub bytes: u64,
    pub files: u64,
    pub link_created: bool,
    pub verified_blake3: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferOutcome {
    pub job_id: String,
    pub state: TransferState,
    pub completed_bytes: u64,
    pub completed_files: u64,
    pub items: Vec<TransferredItemRecord>,
    pub errors: Vec<String>,
}

pub fn execute_transfer<F>(
    request: &TransferRequest,
    control: &TransferControl,
    on_progress: F,
) -> Result<TransferOutcome, TransferError>
where
    F: Fn(TransferProgress) + Send + Sync,
{
    execute_transfer_with_cross_volume_override(request, control, false, on_progress)
}

pub fn execute_transfer_with_cross_volume_override<F>(
    request: &TransferRequest,
    control: &TransferControl,
    force_cross_volume: bool,
    on_progress: F,
) -> Result<TransferOutcome, TransferError>
where
    F: Fn(TransferProgress) + Send + Sync,
{
    let preflight = run_preflight(request);
    if !preflight.can_proceed {
        return Err(TransferError::PreflightFailed(preflight.errors.join(" | ")));
    }

    let job_id = uuid::Uuid::new_v4().to_string();
    let started = Instant::now();
    let mut completed_bytes = 0u64;
    let mut completed_files = 0u64;
    let mut items = Vec::new();
    let mut errors = Vec::new();

    match request.mode {
        TransferMode::Trash => {
            for src_str in &request.sources {
                if control.cancel.load(Ordering::Relaxed) {
                    return Ok(cancelled_outcome(
                        job_id,
                        completed_bytes,
                        completed_files,
                        items,
                        errors,
                    ));
                }
                let src = PathBuf::from(src_str);
                validate_not_protected(&src)
                    .map_err(|e| TransferError::PreflightFailed(e.to_string()))?;
                let (b, f) = count_item(&to_fs_path(&src));
                emit_progress(
                    &on_progress,
                    &job_id,
                    TransferState::Running,
                    completed_bytes,
                    preflight.total_bytes,
                    completed_files,
                    preflight.total_files,
                    started,
                    src_str,
                    &errors,
                );
                if let Err(e) = trash::delete(&src) {
                    errors.push(format!("{src_str}: {e}"));
                } else {
                    completed_bytes = completed_bytes.saturating_add(b);
                    completed_files = completed_files.saturating_add(f);
                    items.push(TransferredItemRecord {
                        source_path: src_str.clone(),
                        dest_path: None,
                        bytes: b,
                        files: f,
                        link_created: false,
                        verified_blake3: false,
                    });
                }
            }
        }
        TransferMode::PermanentDelete => {
            for src_str in &request.sources {
                if control.cancel.load(Ordering::Relaxed) {
                    return Ok(cancelled_outcome(
                        job_id,
                        completed_bytes,
                        completed_files,
                        items,
                        errors,
                    ));
                }
                let src = PathBuf::from(src_str);
                validate_not_protected(&src)
                    .map_err(|e| TransferError::PreflightFailed(e.to_string()))?;
                let fs_src = to_fs_path(&src);
                let (b, f) = count_item(&fs_src);
                emit_progress(
                    &on_progress,
                    &job_id,
                    TransferState::Running,
                    completed_bytes,
                    preflight.total_bytes,
                    completed_files,
                    preflight.total_files,
                    started,
                    src_str,
                    &errors,
                );
                let res = if fs_src.is_dir() {
                    fs::remove_dir_all(&fs_src)
                } else {
                    fs::remove_file(&fs_src)
                };
                if let Err(e) = res {
                    errors.push(format!("{src_str}: {e}"));
                } else {
                    completed_bytes = completed_bytes.saturating_add(b);
                    completed_files = completed_files.saturating_add(f);
                    items.push(TransferredItemRecord {
                        source_path: src_str.clone(),
                        dest_path: None,
                        bytes: b,
                        files: f,
                        link_created: false,
                        verified_blake3: false,
                    });
                }
            }
        }
        TransferMode::Move | TransferMode::MoveWithLink | TransferMode::Copy => {
            let dest_root = PathBuf::from(
                request
                    .destination_dir
                    .as_deref()
                    .ok_or_else(|| TransferError::PreflightFailed("Falta destino".into()))?,
            );
            fs::create_dir_all(to_fs_path(&dest_root))?;

            for src_str in &request.sources {
                if control.cancel.load(Ordering::Relaxed) {
                    return Ok(cancelled_outcome(
                        job_id,
                        completed_bytes,
                        completed_files,
                        items,
                        errors,
                    ));
                }

                let src = PathBuf::from(src_str);
                validate_not_protected(&src)
                    .map_err(|e| TransferError::PreflightFailed(e.to_string()))?;

                let Some(file_name) = src.file_name() else {
                    errors.push(format!("Nombre invalido para {src_str}"));
                    continue;
                };

                let initial_target = dest_root.join(file_name);
                let Some(final_target) = resolve_collision(&initial_target, request.collision)?
                else {
                    continue;
                };

                let same_vol = !force_cross_volume
                    && lithos_volumes::same_volume(&src, &dest_root);
                let is_move = matches!(
                    request.mode,
                    TransferMode::Move | TransferMode::MoveWithLink
                );
                let create_link = request.mode == TransferMode::MoveWithLink && src.is_dir();

                if same_vol && is_move {
                    let (b, f) = count_item(&to_fs_path(&src));
                    emit_progress(
                        &on_progress,
                        &job_id,
                        TransferState::Running,
                        completed_bytes,
                        preflight.total_bytes,
                        completed_files,
                        preflight.total_files,
                        started,
                        src_str,
                        &errors,
                    );

                    if final_target.exists() && request.collision == CollisionPolicy::Overwrite {
                        let fs_target = to_fs_path(&final_target);
                        if fs_target.is_dir() {
                            fs::remove_dir_all(&fs_target)?;
                        } else {
                            fs::remove_file(&fs_target)?;
                        }
                    }

                    fs::rename(to_fs_path(&src), to_fs_path(&final_target))?;
                    let mut link_created = false;
                    if create_link {
                        create_directory_link(&final_target, &src)?;
                        link_created = true;
                    }
                    completed_bytes = completed_bytes.saturating_add(b);
                    completed_files = completed_files.saturating_add(f);
                    items.push(TransferredItemRecord {
                        source_path: src_str.clone(),
                        dest_path: Some(final_target.to_string_lossy().into_owned()),
                        bytes: b,
                        files: f,
                        link_created,
                        verified_blake3: false,
                    });
                } else {
                    let mut ctx = CopyContext {
                        job_id: &job_id,
                        total_bytes: preflight.total_bytes,
                        total_files: preflight.total_files,
                        completed_bytes: &mut completed_bytes,
                        completed_files: &mut completed_files,
                        started,
                        verify_checksum: request.verify_checksum,
                        collision: request.collision,
                        control,
                        errors: &mut errors,
                        on_progress: &on_progress,
                    };

                    let res = copy_tree_transactional(&src, &final_target, &mut ctx);
                    match res {
                        Ok((item_bytes, item_files)) => {
                            let mut link_created = false;
                            if is_move {
                                let fs_src = to_fs_path(&src);
                                if fs_src.is_dir() {
                                    fs::remove_dir_all(&fs_src)?;
                                } else {
                                    fs::remove_file(&fs_src)?;
                                }
                                if create_link {
                                    create_directory_link(&final_target, &src)?;
                                    link_created = true;
                                }
                            }
                            items.push(TransferredItemRecord {
                                source_path: src_str.clone(),
                                dest_path: Some(final_target.to_string_lossy().into_owned()),
                                bytes: item_bytes,
                                files: item_files,
                                link_created,
                                verified_blake3: request.verify_checksum,
                            });
                        }
                        Err(TransferError::Cancelled) => {
                            return Ok(cancelled_outcome(
                                job_id,
                                completed_bytes,
                                completed_files,
                                items,
                                errors,
                            ));
                        }
                        Err(e) => {
                            errors.push(format!("{src_str}: {e}"));
                        }
                    }
                }
            }
        }
    }

    let final_state = if errors.is_empty() {
        TransferState::Completed
    } else {
        TransferState::Failed
    };

    emit_progress(
        &on_progress,
        &job_id,
        final_state,
        completed_bytes,
        preflight.total_bytes,
        completed_files,
        preflight.total_files,
        started,
        "",
        &errors,
    );

    Ok(TransferOutcome {
        job_id,
        state: final_state,
        completed_bytes,
        completed_files,
        items,
        errors,
    })
}

struct CopyContext<'a, F>
where
    F: Fn(TransferProgress),
{
    job_id: &'a str,
    total_bytes: u64,
    total_files: u64,
    completed_bytes: &'a mut u64,
    completed_files: &'a mut u64,
    started: Instant,
    verify_checksum: bool,
    collision: CollisionPolicy,
    control: &'a TransferControl,
    errors: &'a mut Vec<String>,
    on_progress: &'a F,
}

fn copy_tree_transactional<F>(
    src: &Path,
    dest: &Path,
    ctx: &mut CopyContext<'_, F>,
) -> Result<(u64, u64), TransferError>
where
    F: Fn(TransferProgress),
{
    let fs_src = to_fs_path(src);
    let meta = fs::symlink_metadata(&fs_src)?;
    if meta.file_type().is_symlink() {
        return Ok((0, 0));
    }

    if meta.is_file() {
        let len = copy_single_file(src, dest, ctx)?;
        return Ok((len, 1));
    }

    fs::create_dir_all(to_fs_path(dest))?;
    let mut item_bytes = 0u64;
    let mut item_files = 0u64;

    let mut stack = vec![(src.to_path_buf(), dest.to_path_buf())];
    while let Some((cur_src, cur_dest)) = stack.pop() {
        if ctx.control.cancel.load(Ordering::Relaxed) {
            return Err(TransferError::Cancelled);
        }
        for entry in fs::read_dir(to_fs_path(&cur_src))? {
            let entry = entry?;
            let child_src = cur_src.join(entry.file_name());
            let child_dest = cur_dest.join(entry.file_name());
            let m = fs::symlink_metadata(to_fs_path(&child_src))?;
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                fs::create_dir_all(to_fs_path(&child_dest))?;
                stack.push((child_src, child_dest));
            } else {
                let target_file = match resolve_collision(&child_dest, ctx.collision)? {
                    Some(p) => p,
                    None => continue,
                };
                let b = copy_single_file(&child_src, &target_file, ctx)?;
                item_bytes = item_bytes.saturating_add(b);
                item_files = item_files.saturating_add(1);
            }
        }
    }

    Ok((item_bytes, item_files))
}

fn copy_single_file<F>(
    src: &Path,
    dest: &Path,
    ctx: &mut CopyContext<'_, F>,
) -> Result<u64, TransferError>
where
    F: Fn(TransferProgress),
{
    let fs_src = to_fs_path(src);
    let src_meta = fs::metadata(&fs_src)?;
    let file_size = src_meta.len();
    let mtime = src_meta.modified().ok();

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(to_fs_path(parent))?;
    }

    let part_path = part_file_path(dest);
    let fs_part = to_fs_path(&part_path);
    let fs_dest = to_fs_path(dest);

    let mut src_file = File::open(&fs_src)?;
    let mut part_file = File::create(&fs_part)?;
    let mut src_hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; COPY_BUF_SIZE];
    let mut last_emit = Instant::now();

    let copy_result = (|| -> Result<(), TransferError> {
        loop {
            while ctx.control.pause.load(Ordering::Relaxed) {
                if ctx.control.cancel.load(Ordering::Relaxed) {
                    return Err(TransferError::Cancelled);
                }
                emit_progress(
                    ctx.on_progress,
                    ctx.job_id,
                    TransferState::Paused,
                    *ctx.completed_bytes,
                    ctx.total_bytes,
                    *ctx.completed_files,
                    ctx.total_files,
                    ctx.started,
                    &src.to_string_lossy(),
                    ctx.errors,
                );
                std::thread::sleep(Duration::from_millis(120));
            }

            if ctx.control.cancel.load(Ordering::Relaxed) {
                return Err(TransferError::Cancelled);
            }

            let n = src_file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            part_file.write_all(&buf[..n])?;
            if ctx.verify_checksum {
                src_hasher.update(&buf[..n]);
            }
            *ctx.completed_bytes = ctx.completed_bytes.saturating_add(n as u64);

            if last_emit.elapsed() >= Duration::from_millis(80) {
                emit_progress(
                    ctx.on_progress,
                    ctx.job_id,
                    TransferState::Running,
                    *ctx.completed_bytes,
                    ctx.total_bytes,
                    *ctx.completed_files,
                    ctx.total_files,
                    ctx.started,
                    &src.to_string_lossy(),
                    ctx.errors,
                );
                last_emit = Instant::now();
            }
        }
        part_file.sync_all()?;
        Ok(())
    })();

    drop(part_file);
    drop(src_file);

    if let Err(err) = copy_result {
        let _ = fs::remove_file(&fs_part);
        return Err(err);
    }

    if ctx.verify_checksum {
        emit_progress(
            ctx.on_progress,
            ctx.job_id,
            TransferState::Verifying,
            *ctx.completed_bytes,
            ctx.total_bytes,
            *ctx.completed_files,
            ctx.total_files,
            ctx.started,
            &dest.to_string_lossy(),
            ctx.errors,
        );

        let expected = src_hasher.finalize();
        let actual = hash_file(&fs_part, ctx.control)?;
        if actual != expected {
            let _ = fs::remove_file(&fs_part);
            return Err(TransferError::ChecksumMismatch(
                dest.to_string_lossy().into_owned(),
            ));
        }
    }

    if let Some(mt) = mtime
        && let Ok(f) = fs::OpenOptions::new().write(true).open(&fs_part)
    {
        let _ = f.set_times(fs::FileTimes::new().set_modified(mt));
    }

    if fs_dest.exists() && ctx.collision == CollisionPolicy::Overwrite {
        let _ = fs::remove_file(&fs_dest);
    }
    fs::rename(&fs_part, &fs_dest)?;

    *ctx.completed_files = ctx.completed_files.saturating_add(1);
    emit_progress(
        ctx.on_progress,
        ctx.job_id,
        TransferState::Running,
        *ctx.completed_bytes,
        ctx.total_bytes,
        *ctx.completed_files,
        ctx.total_files,
        ctx.started,
        &dest.to_string_lossy(),
        ctx.errors,
    );

    Ok(file_size)
}

fn hash_file(path: &Path, control: &TransferControl) -> Result<blake3::Hash, TransferError> {
    let mut f = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; COPY_BUF_SIZE];
    loop {
        if control.cancel.load(Ordering::Relaxed) {
            return Err(TransferError::Cancelled);
        }
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize())
}

fn part_file_path(dest: &Path) -> PathBuf {
    let mut os = dest.as_os_str().to_os_string();
    os.push(".lithos-part");
    PathBuf::from(os)
}

fn resolve_collision(
    target: &Path,
    policy: CollisionPolicy,
) -> Result<Option<PathBuf>, TransferError> {
    if !to_fs_path(target).exists() {
        return Ok(Some(target.to_path_buf()));
    }
    match policy {
        CollisionPolicy::Skip => Ok(None),
        CollisionPolicy::Overwrite => Ok(Some(target.to_path_buf())),
        CollisionPolicy::Rename => {
            let parent = target.parent().unwrap_or_else(|| Path::new("."));
            let stem = target
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "item".into());
            let ext = target
                .extension()
                .map(|s| format!(".{}", s.to_string_lossy()))
                .unwrap_or_default();
            for i in 1..10_000 {
                let candidate = parent.join(format!("{stem} ({i}){ext}"));
                if !to_fs_path(&candidate).exists() {
                    return Ok(Some(candidate));
                }
            }
            Err(TransferError::PreflightFailed(format!(
                "Demasiadas colisiones al renombrar {}",
                target.to_string_lossy()
            )))
        }
    }
}

pub(crate) fn create_directory_link(target_dir: &Path, link_path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        junction::create(target_dir, link_path)
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target_dir, link_path)
    }
}

fn count_item(path: &Path) -> (u64, u64) {
    let Ok(m) = fs::symlink_metadata(path) else {
        return (0, 0);
    };
    if m.is_file() {
        return (m.len(), 1);
    }
    let mut b = 0u64;
    let mut f = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if let Ok(cm) = fs::symlink_metadata(&p) {
                if cm.is_dir() && !cm.file_type().is_symlink() {
                    stack.push(p);
                } else if cm.is_file() {
                    b = b.saturating_add(cm.len());
                    f += 1;
                }
            }
        }
    }
    (b, f)
}

#[allow(clippy::too_many_arguments)]
fn emit_progress<F>(
    on_progress: &F,
    job_id: &str,
    state: TransferState,
    completed_bytes: u64,
    total_bytes: u64,
    completed_files: u64,
    total_files: u64,
    started: Instant,
    current_item: &str,
    errors: &[String],
) where
    F: Fn(TransferProgress),
{
    let secs = started.elapsed().as_secs_f64();
    let bytes_per_sec = if secs > 0.05 {
        completed_bytes as f64 / secs
    } else {
        0.0
    };
    let eta_seconds = if bytes_per_sec > 1.0 && total_bytes > completed_bytes {
        Some(((total_bytes - completed_bytes) as f64 / bytes_per_sec) as u64)
    } else {
        None
    };

    on_progress(TransferProgress {
        job_id: job_id.to_string(),
        state,
        completed_bytes,
        total_bytes,
        completed_files,
        total_files,
        bytes_per_sec,
        eta_seconds,
        current_item: current_item.to_string(),
        errors: errors.to_vec(),
    });
}

fn cancelled_outcome(
    job_id: String,
    completed_bytes: u64,
    completed_files: u64,
    items: Vec<TransferredItemRecord>,
    errors: Vec<String>,
) -> TransferOutcome {
    TransferOutcome {
        job_id,
        state: TransferState::Cancelled,
        completed_bytes,
        completed_files,
        items,
        errors,
    }
}
