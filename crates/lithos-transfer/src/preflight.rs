use std::path::{Path, PathBuf};

use lithos_volumes::VolumeInfo;
use serde::{Deserialize, Serialize};

use crate::safety::{normalize_for_comparison, to_fs_path, validate_not_protected};

const MIN_DEST_HEADROOM_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferMode {
    Move,
    MoveWithLink,
    Copy,
    Trash,
    PermanentDelete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CollisionPolicy {
    Skip,
    Rename,
    Overwrite,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferRequest {
    pub sources: Vec<String>,
    pub destination_dir: Option<String>,
    pub mode: TransferMode,
    pub collision: CollisionPolicy,
    pub verify_checksum: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreflightReport {
    pub can_proceed: bool,
    pub total_bytes: u64,
    pub total_files: u64,
    pub source_volume: Option<VolumeInfo>,
    pub dest_volume: Option<VolumeInfo>,
    pub same_volume: bool,
    pub dest_available_before: u64,
    pub dest_available_after: i64,
    pub collisions: Vec<String>,
    pub locked_paths: Vec<String>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn run_preflight(request: &TransferRequest) -> PreflightReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut collisions = Vec::new();
    let mut locked_paths = Vec::new();

    if request.sources.is_empty() {
        errors.push("No hay elementos seleccionados en la cola.".into());
    }

    let mut total_bytes: u64 = 0;
    let mut total_files: u64 = 0;
    let mut first_source_path: Option<PathBuf> = None;

    for src_str in &request.sources {
        let src = PathBuf::from(src_str);
        if first_source_path.is_none() {
            first_source_path = Some(src.clone());
        }
        if let Err(e) = validate_not_protected(&src) {
            errors.push(e.to_string());
            continue;
        }
        let fs_src = to_fs_path(&src);
        if !fs_src.exists() {
            errors.push(format!("La ruta de origen no existe: {src_str}"));
            continue;
        }
        let (bytes, files) = measure_path(&fs_src);
        total_bytes = total_bytes.saturating_add(bytes);
        total_files = total_files.saturating_add(files);
    }

    let source_volume = first_source_path
        .as_deref()
        .and_then(lithos_volumes::find_volume_for_path);

    let needs_dest = matches!(
        request.mode,
        TransferMode::Move | TransferMode::MoveWithLink | TransferMode::Copy
    );

    let mut dest_volume: Option<VolumeInfo> = None;
    let mut same_volume = false;
    let mut dest_available_before = 0u64;
    let mut dest_available_after = 0i64;

    if needs_dest {
        let Some(ref dest_str) = request.destination_dir else {
            errors.push("Debe especificar una carpeta de destino.".into());
            return PreflightReport {
                can_proceed: false,
                total_bytes,
                total_files,
                source_volume,
                dest_volume: None,
                same_volume: false,
                dest_available_before: 0,
                dest_available_after: 0,
                collisions,
                locked_paths,
                errors,
                warnings,
            };
        };

        let dest = PathBuf::from(dest_str);
        if let Err(e) = validate_not_protected(&dest) {
            // Allow volume roots or normal folders as destination unless it is an OS protected directory like C:\Windows.
            let norm = normalize_for_comparison(&dest);
            let is_drive_root = cfg!(windows)
                && ((norm.len() == 2 && norm.as_bytes()[1] == b':')
                    || (norm.len() == 3
                        && norm.as_bytes()[1] == b':'
                        && norm.as_bytes()[2] == b'\\'));
            if !is_drive_root {
                errors.push(format!("Destino invalido: {e}"));
            }
        }

        if let Some(ref first_src) = first_source_path {
            same_volume = lithos_volumes::same_volume(first_src, &dest);
            // Verify all sources are on the same volume if claiming same_volume
            for s in &request.sources {
                if !lithos_volumes::same_volume(Path::new(s), &dest) {
                    same_volume = false;
                    break;
                }
            }
        }

        dest_volume = lithos_volumes::find_volume_for_path(&dest);
        if let Some(ref dv) = dest_volume {
            dest_available_before = dv.available_bytes;
        }

        if same_volume && request.mode == TransferMode::Move {
            dest_available_after = dest_available_before as i64;
        } else {
            dest_available_after = (dest_available_before as i64) - (total_bytes as i64);
            if dest_volume.is_some() {
                if total_bytes > dest_available_before {
                    errors.push(
                        "Espacio insuficiente en el volumen de destino para completar la transferencia."
                            .into(),
                    );
                } else if (dest_available_before - total_bytes) < MIN_DEST_HEADROOM_BYTES {
                    errors.push(
                        "El destino quedaria con menos de 512 MB libres tras la operacion.".into(),
                    );
                }
            }
        }

        // Check parent-into-child, collisions, and writeability
        let dest_norm = normalize_for_comparison(&dest);
        for src_str in &request.sources {
            let src = PathBuf::from(src_str);
            let src_norm = normalize_for_comparison(&src);
            if dest_norm == src_norm || dest_norm.starts_with(&(src_norm.clone() + "\\")) || dest_norm.starts_with(&(src_norm + "/")) {
                errors.push(format!(
                    "No se puede mover o copiar una carpeta dentro de si misma: {src_str}"
                ));
            }
            if let Some(name) = src.file_name() {
                let target = dest.join(name);
                if target.exists() {
                    collisions.push(target.to_string_lossy().into_owned());
                }
            }
        }

        if let Err(e) = check_destination_writable(&dest) {
            errors.push(format!("Sin permiso de escritura en destino: {e}"));
        }

        if request.mode == TransferMode::MoveWithLink {
            for src_str in &request.sources {
                if !Path::new(src_str).is_dir() {
                    warnings.push(format!(
                        "El modo con enlace simbolico/junction solo aplica a carpetas ({src_str} es un archivo)."
                    ));
                }
            }
        }
    }

    if !collisions.is_empty() && request.collision == CollisionPolicy::Skip {
        warnings.push(format!(
            "{} ruta(s) ya existen en destino y seran omitidas segun la politica actual.",
            collisions.len()
        ));
    }

    if matches!(
        request.mode,
        TransferMode::Move
            | TransferMode::MoveWithLink
            | TransferMode::Trash
            | TransferMode::PermanentDelete
    ) {
        locked_paths = probe_locked_files(&request.sources);
        if !locked_paths.is_empty() {
            warnings.push(format!(
                "Se detectaron {} archivo(s) posiblemente bloqueados por procesos en ejecucion.",
                locked_paths.len()
            ));
        }
    }

    PreflightReport {
        can_proceed: errors.is_empty(),
        total_bytes,
        total_files,
        source_volume,
        dest_volume,
        same_volume,
        dest_available_before,
        dest_available_after,
        collisions,
        locked_paths,
        errors,
        warnings,
    }
}

fn measure_path(path: &Path) -> (u64, u64) {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return (0, 0);
    };
    if meta.file_type().is_symlink() {
        return (0, 0);
    }
    if meta.is_file() {
        return (meta.len(), 1);
    }
    let mut bytes = 0u64;
    let mut files = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(m) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if m.file_type().is_symlink() {
                continue;
            }
            if m.is_dir() {
                stack.push(p);
            } else {
                bytes = bytes.saturating_add(m.len());
                files = files.saturating_add(1);
            }
        }
    }
    (bytes, files)
}

fn check_destination_writable(dest: &Path) -> std::io::Result<()> {
    let mut probe_dir = dest.to_path_buf();
    while !probe_dir.exists() {
        let Some(parent) = probe_dir.parent() else {
            break;
        };
        probe_dir = parent.to_path_buf();
    }
    let test_file = probe_dir.join(format!(".lithos-write-probe-{}", uuid::Uuid::new_v4()));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&test_file)?;
    let _ = std::fs::remove_file(&test_file);
    Ok(())
}

fn probe_locked_files(sources: &[String]) -> Vec<String> {
    #[cfg(windows)]
    {
        let mut candidates = Vec::new();
        for s in sources {
            let p = Path::new(s);
            if p.is_file() {
                candidates.push(p.to_path_buf());
            } else if p.is_dir() {
                let mut stack = vec![p.to_path_buf()];
                while let Some(dir) = stack.pop() {
                    if candidates.len() >= 128 {
                        break;
                    }
                    let Ok(rd) = std::fs::read_dir(&dir) else {
                        continue;
                    };
                    for e in rd.flatten() {
                        let ep = e.path();
                        let Ok(m) = std::fs::symlink_metadata(&ep) else {
                            continue;
                        };
                        if m.is_file() {
                            candidates.push(ep);
                            if candidates.len() >= 128 {
                                break;
                            }
                        } else if m.is_dir() && !m.file_type().is_symlink() {
                            stack.push(ep);
                        }
                    }
                }
            }
        }
        windows_probe_rm(&candidates)
    }
    #[cfg(not(windows))]
    {
        let _ = sources;
        Vec::new()
    }
}

#[cfg(windows)]
fn windows_probe_rm(files: &[PathBuf]) -> Vec<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::RestartManager::{
        CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
        RmStartSession,
    };

    if files.is_empty() {
        return Vec::new();
    }

    let mut session: u32 = 0;
    let mut session_key = [0u16; (CCH_RM_SESSION_KEY as usize) + 1];
    let rc = unsafe { RmStartSession(&mut session, 0, session_key.as_mut_ptr()) };
    if rc != 0 {
        return Vec::new();
    }

    let wide_paths: Vec<Vec<u16>> = files
        .iter()
        .map(|p| {
            p.as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        })
        .collect();
    let ptrs: Vec<*const u16> = wide_paths.iter().map(|w| w.as_ptr()).collect();

    let reg_rc = unsafe {
        RmRegisterResources(
            session,
            ptrs.len() as u32,
            ptrs.as_ptr(),
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
        )
    };

    let mut locked = Vec::new();
    if reg_rc == 0 {
        let mut needed: u32 = 0;
        let mut count: u32 = 0;
        let mut reason: u32 = 0;
        let list_rc = unsafe {
            RmGetList(
                session,
                &mut needed,
                &mut count,
                std::ptr::null_mut(),
                &mut reason,
            )
        };
        // ERROR_MORE_DATA == 234
        if list_rc == 234 && needed > 0 {
            let mut infos = vec![unsafe { std::mem::zeroed::<RM_PROCESS_INFO>() }; needed as usize];
            count = needed;
            let list_rc2 = unsafe {
                RmGetList(
                    session,
                    &mut needed,
                    &mut count,
                    infos.as_mut_ptr(),
                    &mut reason,
                )
            };
            if list_rc2 == 0 {
                for info in infos.into_iter().take(count as usize) {
                    let len = info
                        .strAppName
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(info.strAppName.len());
                    let app = String::from_utf16_lossy(&info.strAppName[..len]);
                    if !app.is_empty() && !locked.contains(&app) {
                        locked.push(app);
                    }
                }
            }
        }
    }

    unsafe {
        RmEndSession(session);
    }
    locked
}
