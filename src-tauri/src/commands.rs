use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use lithos_classifier::{AppFootprint, DuplicateGroup, DuplicateProgress};
use lithos_core::{
    ClusterEntry, DirectoryPage, FilterKind, FsArena, HiddenAuditReport, NodeId, SearchHit,
    SortField, TreemapItem,
};
use lithos_scanner::{ScanOptions, ScanProgress};
use lithos_transfer::{
    JournalEntry, PreflightReport, TransferControl, TransferOutcome, TransferProgress,
    TransferRequest, append_entry, default_journal_path, execute_transfer as run_transfer_engine,
    read_journal, run_preflight, undo_job,
};
use lithos_volumes::{QuickTarget, VolumeInfo};
use serde::Serialize;
use tauri::State;
use tauri::ipc::Channel;

#[derive(Default)]
pub struct AppState {
    pub arena: Arc<RwLock<Option<Arc<FsArena>>>>,
    pub scan_cancel: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    pub dup_cancel: Arc<Mutex<Option<Arc<AtomicBool>>>>,
    pub transfer_control: Arc<Mutex<Option<TransferControl>>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct VolumesAndTargetsDto {
    pub volumes: Vec<VolumeInfo>,
    pub targets: Vec<QuickTarget>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanSummaryDto {
    pub root_path: String,
    pub total_allocated: u64,
    pub total_logical: u64,
    pub hidden_allocated: u64,
    pub file_count: u32,
    pub dir_count: u32,
    pub access_denied_count: u32,
    pub hardlink_deduped_bytes: u64,
    pub cloud_placeholder_count: u64,
    pub cloud_logical_bytes: u64,
    pub scan_duration_ms: u64,
}

#[tauri::command]
pub async fn get_volumes_and_targets() -> Result<VolumesAndTargetsDto, String> {
    tokio::task::spawn_blocking(|| VolumesAndTargetsDto {
        volumes: lithos_volumes::list_volumes(),
        targets: lithos_volumes::list_quick_targets(),
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_scan(
    path: String,
    options: ScanOptions,
    on_progress: Channel<ScanProgress>,
    state: State<'_, AppState>,
) -> Result<ScanSummaryDto, String> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut guard = state.scan_cancel.lock().map_err(|e| e.to_string())?;
        if let Some(prev) = guard.as_ref() {
            prev.store(true, Ordering::Relaxed);
        }
        *guard = Some(Arc::clone(&cancel));
    }

    let arena_slot = Arc::clone(&state.arena);
    let cancel_for_scan = Arc::clone(&cancel);

    let result = tokio::task::spawn_blocking(move || {
        let arena = lithos_scanner::scan_path(
            PathBuf::from(&path).as_path(),
            &options,
            cancel_for_scan,
            move |progress| {
                let _ = on_progress.send(progress);
            },
        )
        .map_err(|e| e.to_string())?;

        let root = arena.get(NodeId(0)).ok_or("Nodo raiz no disponible")?;
        let summary = ScanSummaryDto {
            root_path: arena.root_path.to_string_lossy().into_owned(),
            total_allocated: root.allocated_size,
            total_logical: root.logical_size,
            hidden_allocated: root.hidden_allocated_size,
            file_count: root.file_count,
            dir_count: root.dir_count,
            access_denied_count: root.inaccessible_count,
            hardlink_deduped_bytes: arena.hardlink_deduped_bytes,
            cloud_placeholder_count: arena.cloud_placeholder_count,
            cloud_logical_bytes: arena.cloud_logical_bytes,
            scan_duration_ms: arena.scan_duration_ms,
        };

        let mut slot = arena_slot.write().map_err(|e| e.to_string())?;
        *slot = Some(Arc::new(arena));
        Ok::<ScanSummaryDto, String>(summary)
    })
    .await
    .map_err(|e| e.to_string())??;

    Ok(result)
}

#[tauri::command]
pub fn cancel_scan(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state.scan_cancel.lock().map_err(|e| e.to_string())?;
    if let Some(flag) = guard.as_ref() {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

fn current_arena(state: &State<'_, AppState>) -> Result<Arc<FsArena>, String> {
    let guard = state.arena.read().map_err(|e| e.to_string())?;
    guard
        .as_ref()
        .map(Arc::clone)
        .ok_or_else(|| "No hay ningun escaneo cargado en memoria.".to_string())
}

#[tauri::command]
pub fn get_directory_page(
    node_id: u32,
    sort: SortField,
    desc: bool,
    filter: FilterKind,
    offset: usize,
    limit: usize,
    state: State<'_, AppState>,
) -> Result<DirectoryPage, String> {
    let arena = current_arena(&state)?;
    arena
        .directory_page(NodeId(node_id), sort, desc, filter, offset, limit)
        .ok_or_else(|| "Directorio no encontrado en el indice.".to_string())
}

#[tauri::command]
pub fn get_treemap(
    node_id: u32,
    max_items: usize,
    state: State<'_, AppState>,
) -> Result<Vec<TreemapItem>, String> {
    let arena = current_arena(&state)?;
    Ok(arena.treemap_items(NodeId(node_id), max_items))
}

#[tauri::command]
pub fn get_hidden_audit(
    node_id: u32,
    limit: usize,
    state: State<'_, AppState>,
) -> Result<HiddenAuditReport, String> {
    let arena = current_arena(&state)?;
    arena
        .hidden_audit(NodeId(node_id), limit)
        .ok_or_else(|| "Nodo no encontrado.".to_string())
}

#[tauri::command]
pub fn get_heavy_clusters(
    min_bytes: u64,
    limit: usize,
    state: State<'_, AppState>,
) -> Result<Vec<ClusterEntry>, String> {
    let arena = current_arena(&state)?;
    Ok(arena.heavy_clusters(min_bytes, limit))
}

#[tauri::command]
pub fn search_arena(
    query: String,
    min_bytes: Option<u64>,
    ext: Option<String>,
    only_hidden: bool,
    limit: usize,
    state: State<'_, AppState>,
) -> Result<Vec<SearchHit>, String> {
    let arena = current_arena(&state)?;
    Ok(arena.search(&query, min_bytes, ext.as_deref(), only_hidden, limit))
}

#[tauri::command]
pub async fn scan_installed_apps() -> Result<Vec<AppFootprint>, String> {
    tokio::task::spawn_blocking(|| {
        let cancel = AtomicBool::new(false);
        lithos_classifier::scan_installed_apps(&cancel)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn find_duplicates(
    min_bytes: u64,
    on_progress: Channel<DuplicateProgress>,
    state: State<'_, AppState>,
) -> Result<Vec<DuplicateGroup>, String> {
    let arena = current_arena(&state)?;
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut guard = state.dup_cancel.lock().map_err(|e| e.to_string())?;
        if let Some(prev) = guard.as_ref() {
            prev.store(true, Ordering::Relaxed);
        }
        *guard = Some(Arc::clone(&cancel));
    }

    tokio::task::spawn_blocking(move || {
        lithos_classifier::find_duplicates(&arena, min_bytes, &cancel, move |p| {
            let _ = on_progress.send(p);
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn cancel_duplicates(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state.dup_cancel.lock().map_err(|e| e.to_string())?;
    if let Some(flag) = guard.as_ref() {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub async fn preflight_transfer(request: TransferRequest) -> Result<PreflightReport, String> {
    tokio::task::spawn_blocking(move || run_preflight(&request))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn execute_transfer(
    request: TransferRequest,
    on_progress: Channel<TransferProgress>,
    state: State<'_, AppState>,
) -> Result<TransferOutcome, String> {
    let control = TransferControl::default();
    {
        let mut guard = state.transfer_control.lock().map_err(|e| e.to_string())?;
        *guard = Some(control.clone());
    }

    tokio::task::spawn_blocking(move || {
        let outcome = run_transfer_engine(&request, &control, move |p| {
            let _ = on_progress.send(p);
        })
        .map_err(|e| e.to_string())?;

        let entry = JournalEntry {
            job_id: outcome.job_id.clone(),
            timestamp: chrono::Utc::now().to_rfc3339(),
            mode: request.mode,
            destination_dir: request.destination_dir.clone(),
            verify_checksum: request.verify_checksum,
            total_bytes: outcome.completed_bytes,
            total_files: outcome.completed_files,
            state: outcome.state,
            items: outcome.items.clone(),
            reverted: false,
        };
        let _ = append_entry(&default_journal_path(), &entry);
        Ok::<TransferOutcome, String>(outcome)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn pause_transfer(paused: bool, state: State<'_, AppState>) -> Result<(), String> {
    let guard = state.transfer_control.lock().map_err(|e| e.to_string())?;
    if let Some(ctrl) = guard.as_ref() {
        ctrl.pause.store(paused, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn cancel_transfer(state: State<'_, AppState>) -> Result<(), String> {
    let guard = state.transfer_control.lock().map_err(|e| e.to_string())?;
    if let Some(ctrl) = guard.as_ref() {
        ctrl.cancel.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub async fn get_transfer_journal(limit: usize) -> Result<Vec<JournalEntry>, String> {
    tokio::task::spawn_blocking(move || read_journal(&default_journal_path(), limit))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn undo_transfer(
    job_id: String,
    on_progress: Channel<TransferProgress>,
    state: State<'_, AppState>,
) -> Result<TransferOutcome, String> {
    let control = TransferControl::default();
    {
        let mut guard = state.transfer_control.lock().map_err(|e| e.to_string())?;
        *guard = Some(control.clone());
    }

    tokio::task::spawn_blocking(move || {
        undo_job(&default_journal_path(), &job_id, &control, move |p| {
            let _ = on_progress.send(p);
        })
        .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn reveal_in_file_manager(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    #[cfg(windows)]
    {
        std::process::Command::new("explorer.exe")
            .arg(format!("/select,{}", target.to_string_lossy()))
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(&target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        let open_target = if target.is_dir() {
            target
        } else {
            target.parent().unwrap_or(&target).to_path_buf()
        };
        std::process::Command::new("xdg-open")
            .arg(open_target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}
