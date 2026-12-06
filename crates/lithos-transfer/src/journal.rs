use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::engine::{
    TransferControl, TransferError, TransferOutcome, TransferProgress, TransferState,
    TransferredItemRecord, execute_transfer,
};
use crate::preflight::{CollisionPolicy, TransferMode, TransferRequest};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub job_id: String,
    pub timestamp: String,
    pub mode: TransferMode,
    pub destination_dir: Option<String>,
    pub verify_checksum: bool,
    pub total_bytes: u64,
    pub total_files: u64,
    pub state: TransferState,
    pub items: Vec<TransferredItemRecord>,
    pub reverted: bool,
}

pub fn default_journal_path() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir);
    base.join("Lithos").join("journal.jsonl")
}

pub fn append_entry(journal_path: &Path, entry: &JournalEntry) -> std::io::Result<()> {
    if let Some(parent) = journal_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(journal_path)?;
    let line = serde_json::to_string(entry)?;
    writeln!(file, "{line}")?;
    Ok(())
}

pub fn read_journal(journal_path: &Path, limit: usize) -> Vec<JournalEntry> {
    let Ok(content) = fs::read_to_string(journal_path) else {
        return Vec::new();
    };
    let mut entries: Vec<JournalEntry> = content
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str::<JournalEntry>(l).ok())
        .collect();
    entries.reverse();
    if limit > 0 {
        entries.truncate(limit);
    }
    entries
}

pub fn mark_reverted(journal_path: &Path, job_id: &str) -> std::io::Result<()> {
    let Ok(content) = fs::read_to_string(journal_path) else {
        return Ok(());
    };
    let mut entries: Vec<JournalEntry> = content
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(|l| serde_json::from_str::<JournalEntry>(l).ok())
        .collect();

    for e in &mut entries {
        if e.job_id == job_id {
            e.reverted = true;
        }
    }

    let mut out = String::new();
    for e in &entries {
        out.push_str(&serde_json::to_string(e)?);
        out.push('\n');
    }
    fs::write(journal_path, out)?;
    Ok(())
}

pub fn undo_job<F>(
    journal_path: &Path,
    job_id: &str,
    control: &TransferControl,
    on_progress: F,
) -> Result<TransferOutcome, TransferError>
where
    F: Fn(TransferProgress) + Send + Sync,
{
    let entries = read_journal(journal_path, 0);
    let Some(entry) = entries.into_iter().find(|e| e.job_id == job_id) else {
        return Err(TransferError::PreflightFailed(format!(
            "Operacion no encontrada en el historial: {job_id}"
        )));
    };

    if entry.reverted {
        return Err(TransferError::PreflightFailed(
            "Esta operacion ya fue revertida anteriormente.".into(),
        ));
    }

    if !matches!(entry.mode, TransferMode::Move | TransferMode::MoveWithLink) {
        return Err(TransferError::PreflightFailed(
            "Solo se pueden revertir operaciones de movimiento.".into(),
        ));
    }

    let mut last_outcome: Option<TransferOutcome> = None;
    for item in &entry.items {
        let Some(ref dest_str) = item.dest_path else {
            continue;
        };
        let orig_src = PathBuf::from(&item.source_path);
        let moved_item = PathBuf::from(dest_str);

        if item.link_created {
            remove_link_if_exists(&orig_src)?;
        }

        let Some(orig_parent) = orig_src.parent() else {
            continue;
        };

        let req = TransferRequest {
            sources: vec![moved_item.to_string_lossy().into_owned()],
            destination_dir: Some(orig_parent.to_string_lossy().into_owned()),
            mode: TransferMode::Move,
            collision: CollisionPolicy::Rename,
            verify_checksum: entry.verify_checksum,
        };
        let outcome = execute_transfer(&req, control, &on_progress)?;
        last_outcome = Some(outcome);
    }

    mark_reverted(journal_path, job_id)?;
    let final_outcome = last_outcome.unwrap_or(TransferOutcome {
        job_id: uuid::Uuid::new_v4().to_string(),
        state: TransferState::Completed,
        completed_bytes: 0,
        completed_files: 0,
        items: Vec::new(),
        errors: Vec::new(),
    });

    let _ = append_entry(
        journal_path,
        &JournalEntry {
            job_id: final_outcome.job_id.clone(),
            timestamp: chrono::Utc::now().to_rfc3339(),
            mode: TransferMode::Move,
            destination_dir: None,
            verify_checksum: entry.verify_checksum,
            total_bytes: final_outcome.completed_bytes,
            total_files: final_outcome.completed_files,
            state: final_outcome.state,
            items: final_outcome.items.clone(),
            reverted: false,
        },
    );

    Ok(final_outcome)
}

fn remove_link_if_exists(link_path: &Path) -> std::io::Result<()> {
    let Ok(meta) = fs::symlink_metadata(link_path) else {
        return Ok(());
    };
    #[cfg(windows)]
    {
        if meta.file_type().is_symlink() || junction::exists(link_path).unwrap_or(false) {
            let _ = junction::delete(link_path);
            if link_path.exists() {
                fs::remove_dir(link_path)?;
            }
        }
    }
    #[cfg(unix)]
    {
        if meta.file_type().is_symlink() {
            fs::remove_file(link_path)?;
        }
    }
    Ok(())
}
