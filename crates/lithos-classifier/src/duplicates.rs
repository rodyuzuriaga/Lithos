use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use lithos_core::{FsArena, NodeFlags, NodeId};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use thiserror::Error;

const PARTIAL_CHUNK: usize = 64 * 1024;
const FULL_BUFFER: usize = 256 * 1024;

#[derive(Debug, Error)]
pub enum DuplicateError {
    #[error("Busqueda de duplicados cancelada")]
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateStage {
    GroupingBySize,
    PartialHash,
    FullHash,
    Completed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateProgress {
    pub stage: DuplicateStage,
    pub candidates: usize,
    pub processed: usize,
    pub groups_found: usize,
    pub reclaimable_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateFileItem {
    pub id: NodeId,
    pub name: String,
    pub full_path: String,
    pub allocated_size: u64,
    pub logical_size: u64,
    pub modified_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuplicateGroup {
    pub hash: String,
    pub file_size: u64,
    pub reclaimable_bytes: u64,
    pub files: Vec<DuplicateFileItem>,
}

struct CandidateNode {
    id: NodeId,
    path: PathBuf,
    logical_size: u64,
    allocated_size: u64,
    modified_at: i64,
}

pub fn find_duplicates<F>(
    arena: &FsArena,
    min_bytes: u64,
    cancel: &AtomicBool,
    on_progress: F,
) -> Result<Vec<DuplicateGroup>, DuplicateError>
where
    F: Fn(DuplicateProgress) + Send + Sync,
{
    on_progress(DuplicateProgress {
        stage: DuplicateStage::GroupingBySize,
        candidates: 0,
        processed: 0,
        groups_found: 0,
        reclaimable_bytes: 0,
    });

    let mut by_size: HashMap<u64, Vec<NodeId>> = HashMap::new();
    let excluded = NodeFlags::DIR
        | NodeFlags::CLOUD_PLACEHOLDER
        | NodeFlags::HARDLINK_DUP
        | NodeFlags::SYMLINK
        | NodeFlags::REPARSE_POINT
        | NodeFlags::ACCESS_DENIED;

    for (idx, node) in arena.nodes.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(DuplicateError::Cancelled);
        }
        if idx == 0 || node.flags.intersects(excluded) || node.logical_size < min_bytes {
            continue;
        }
        by_size
            .entry(node.logical_size)
            .or_default()
            .push(NodeId(idx as u32));
    }

    let size_candidates: Vec<CandidateNode> = by_size
        .into_values()
        .filter(|group| group.len() >= 2)
        .flatten()
        .map(|id| {
            let n = &arena.nodes[id.0 as usize];
            CandidateNode {
                id,
                path: arena.full_path(id),
                logical_size: n.logical_size,
                allocated_size: n.allocated_size,
                modified_at: n.modified_at,
            }
        })
        .collect();

    if size_candidates.is_empty() {
        on_progress(DuplicateProgress {
            stage: DuplicateStage::Completed,
            candidates: 0,
            processed: 0,
            groups_found: 0,
            reclaimable_bytes: 0,
        });
        return Ok(Vec::new());
    }

    let total_partial = size_candidates.len();
    let processed_partial = AtomicUsize::new(0);
    on_progress(DuplicateProgress {
        stage: DuplicateStage::PartialHash,
        candidates: total_partial,
        processed: 0,
        groups_found: 0,
        reclaimable_bytes: 0,
    });

    let partial_results: Vec<(CandidateNode, Option<[u8; 32]>)> = size_candidates
        .into_par_iter()
        .map(|cand| {
            if cancel.load(Ordering::Relaxed) {
                return (cand, None);
            }
            let h = partial_blake3(&cand.path, cand.logical_size).ok();
            let done = processed_partial.fetch_add(1, Ordering::Relaxed) + 1;
            if done.is_multiple_of(64) || done == total_partial {
                on_progress(DuplicateProgress {
                    stage: DuplicateStage::PartialHash,
                    candidates: total_partial,
                    processed: done,
                    groups_found: 0,
                    reclaimable_bytes: 0,
                });
            }
            (cand, h)
        })
        .collect();

    if cancel.load(Ordering::Relaxed) {
        return Err(DuplicateError::Cancelled);
    }

    let mut by_partial: HashMap<(u64, [u8; 32]), Vec<CandidateNode>> = HashMap::new();
    for (cand, hash_opt) in partial_results {
        if let Some(h) = hash_opt {
            by_partial
                .entry((cand.logical_size, h))
                .or_default()
                .push(cand);
        }
    }

    let full_candidates: Vec<CandidateNode> = by_partial
        .into_values()
        .filter(|g| g.len() >= 2)
        .flatten()
        .collect();

    let total_full = full_candidates.len();
    let processed_full = AtomicUsize::new(0);
    on_progress(DuplicateProgress {
        stage: DuplicateStage::FullHash,
        candidates: total_full,
        processed: 0,
        groups_found: 0,
        reclaimable_bytes: 0,
    });

    let full_results: Vec<(CandidateNode, Option<String>)> = full_candidates
        .into_par_iter()
        .map(|cand| {
            if cancel.load(Ordering::Relaxed) {
                return (cand, None);
            }
            let h = full_blake3(&cand.path, cancel).ok();
            let done = processed_full.fetch_add(1, Ordering::Relaxed) + 1;
            if done.is_multiple_of(16) || done == total_full {
                on_progress(DuplicateProgress {
                    stage: DuplicateStage::FullHash,
                    candidates: total_full,
                    processed: done,
                    groups_found: 0,
                    reclaimable_bytes: 0,
                });
            }
            (cand, h)
        })
        .collect();

    if cancel.load(Ordering::Relaxed) {
        return Err(DuplicateError::Cancelled);
    }

    let mut by_full: HashMap<(u64, String), Vec<CandidateNode>> = HashMap::new();
    for (cand, hash_opt) in full_results {
        if let Some(h) = hash_opt {
            by_full.entry((cand.logical_size, h)).or_default().push(cand);
        }
    }

    let mut groups: Vec<DuplicateGroup> = by_full
        .into_iter()
        .filter(|(_, items)| items.len() >= 2)
        .map(|((file_size, hash), mut items)| {
            items.sort_by_key(|i| i.modified_at);
            let files: Vec<DuplicateFileItem> = items
                .into_iter()
                .map(|c| DuplicateFileItem {
                    id: c.id,
                    name: arena.name(c.id).to_string(),
                    full_path: c.path.to_string_lossy().into_owned(),
                    allocated_size: c.allocated_size,
                    logical_size: c.logical_size,
                    modified_at: c.modified_at,
                })
                .collect();
            let reclaimable_bytes: u64 = files
                .iter()
                .skip(1)
                .map(|f| f.allocated_size)
                .sum();
            DuplicateGroup {
                hash,
                file_size,
                reclaimable_bytes,
                files,
            }
        })
        .collect();

    groups.sort_by_key(|a| std::cmp::Reverse(a.reclaimable_bytes));

    let total_reclaimable: u64 = groups.iter().map(|g| g.reclaimable_bytes).sum();
    on_progress(DuplicateProgress {
        stage: DuplicateStage::Completed,
        candidates: total_full,
        processed: total_full,
        groups_found: groups.len(),
        reclaimable_bytes: total_reclaimable,
    });

    Ok(groups)
}

fn partial_blake3(path: &PathBuf, size: u64) -> std::io::Result<[u8; 32]> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; PARTIAL_CHUNK];

    let read_head = file.read(&mut buf)?;
    hasher.update(&buf[..read_head]);

    if size > (PARTIAL_CHUNK as u64) * 2 {
        file.seek(SeekFrom::End(-(PARTIAL_CHUNK as i64)))?;
        let read_tail = file.read(&mut buf)?;
        hasher.update(&buf[..read_tail]);
    } else if size > PARTIAL_CHUNK as u64 {
        let remaining = (size - PARTIAL_CHUNK as u64) as usize;
        let to_read = remaining.min(PARTIAL_CHUNK);
        let n = file.read(&mut buf[..to_read])?;
        hasher.update(&buf[..n]);
    }

    Ok(*hasher.finalize().as_bytes())
}

fn full_blake3(path: &PathBuf, cancel: &AtomicBool) -> std::io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; FULL_BUFFER];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "cancelled",
            ));
        }
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}
