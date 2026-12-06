pub mod engine;
pub mod journal;
pub mod preflight;
pub mod safety;

pub use engine::{
    TransferControl, TransferError, TransferOutcome, TransferProgress, TransferState,
    TransferredItemRecord, execute_transfer,
};
pub use journal::{JournalEntry, append_entry, default_journal_path, read_journal, undo_job};
pub use preflight::{
    CollisionPolicy, PreflightReport, TransferMode, TransferRequest, run_preflight,
};
pub use safety::{SafetyError, validate_not_protected};

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::io::Write;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use tempfile::TempDir;

    use super::*;
    use crate::engine::execute_transfer_with_cross_volume_override;

    #[test]
    fn rejects_protected_system_paths() {
        #[cfg(windows)]
        {
            assert!(validate_not_protected(std::path::Path::new("C:\\Windows")).is_err());
            assert!(validate_not_protected(std::path::Path::new("C:\\")).is_err());
        }
        #[cfg(not(windows))]
        {
            assert!(validate_not_protected(std::path::Path::new("/etc")).is_err());
            assert!(validate_not_protected(std::path::Path::new("/")).is_err());
        }
    }

    #[test]
    fn cross_volume_move_verifies_blake3_and_deletes_source() {
        let tmp = TempDir::new().unwrap();
        let src_dir = tmp.path().join("src_folder");
        let dst_root = tmp.path().join("dst_root");
        fs::create_dir_all(src_dir.join("nested")).unwrap();
        fs::create_dir_all(&dst_root).unwrap();

        let payload = vec![0x5Au8; 256 * 1024];
        File::create(src_dir.join("nested").join("archive.bin"))
            .unwrap()
            .write_all(&payload)
            .unwrap();

        let req = TransferRequest {
            sources: vec![src_dir.to_string_lossy().into_owned()],
            destination_dir: Some(dst_root.to_string_lossy().into_owned()),
            mode: TransferMode::Move,
            collision: CollisionPolicy::Rename,
            verify_checksum: true,
        };

        let control = TransferControl::default();
        let outcome =
            execute_transfer_with_cross_volume_override(&req, &control, true, |_| {}).unwrap();
        assert_eq!(outcome.state, TransferState::Completed);
        assert!(!src_dir.exists());
        let moved_file = dst_root.join("src_folder").join("nested").join("archive.bin");
        assert!(moved_file.exists());
        assert_eq!(fs::read(moved_file).unwrap(), payload);
    }

    #[test]
    fn cancellation_preserves_source_and_cleans_part_files() {
        let tmp = TempDir::new().unwrap();
        let src_file = tmp.path().join("big.bin");
        let dst_dir = tmp.path().join("dst");
        fs::create_dir_all(&dst_dir).unwrap();
        File::create(&src_file)
            .unwrap()
            .write_all(&vec![3u8; 2 * 1024 * 1024])
            .unwrap();

        let req = TransferRequest {
            sources: vec![src_file.to_string_lossy().into_owned()],
            destination_dir: Some(dst_dir.to_string_lossy().into_owned()),
            mode: TransferMode::Move,
            collision: CollisionPolicy::Overwrite,
            verify_checksum: true,
        };

        let control = TransferControl {
            pause: Arc::new(AtomicBool::new(false)),
            cancel: Arc::new(AtomicBool::new(true)),
        };

        let outcome =
            execute_transfer_with_cross_volume_override(&req, &control, true, |_| {}).unwrap();
        assert_eq!(outcome.state, TransferState::Cancelled);
        assert!(src_file.exists());
        assert!(!dst_dir.join("big.bin.lithos-part").exists());
    }

    #[test]
    fn move_with_link_and_undo_round_trip() {
        let tmp = TempDir::new().unwrap();
        let src_dir = tmp.path().join("movable_pkg");
        let dst_dir = tmp.path().join("ssd_target");
        let journal = tmp.path().join("journal.jsonl");
        fs::create_dir_all(&src_dir).unwrap();
        fs::create_dir_all(&dst_dir).unwrap();
        File::create(src_dir.join("data.pak"))
            .unwrap()
            .write_all(b"lithos-payload")
            .unwrap();

        let req = TransferRequest {
            sources: vec![src_dir.to_string_lossy().into_owned()],
            destination_dir: Some(dst_dir.to_string_lossy().into_owned()),
            mode: TransferMode::MoveWithLink,
            collision: CollisionPolicy::Rename,
            verify_checksum: true,
        };

        let control = TransferControl::default();
        let outcome = execute_transfer(&req, &control, |_| {}).unwrap();
        assert_eq!(outcome.state, TransferState::Completed);
        assert!(dst_dir.join("movable_pkg").join("data.pak").exists());
        assert!(src_dir.exists());

        append_entry(
            &journal,
            &JournalEntry {
                job_id: outcome.job_id.clone(),
                timestamp: chrono::Utc::now().to_rfc3339(),
                mode: TransferMode::MoveWithLink,
                destination_dir: req.destination_dir.clone(),
                verify_checksum: true,
                total_bytes: outcome.completed_bytes,
                total_files: outcome.completed_files,
                state: outcome.state,
                items: outcome.items.clone(),
                reverted: false,
            },
        )
        .unwrap();

        let undo_out = undo_job(&journal, &outcome.job_id, &control, |_| {}).unwrap();
        assert_eq!(undo_out.state, TransferState::Completed);
        assert!(src_dir.join("data.pak").exists());
        assert!(!dst_dir.join("movable_pkg").exists());
    }
}
