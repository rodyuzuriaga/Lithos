pub mod apps;
pub mod duplicates;

pub use apps::{AppCategory, AppFootprint, AppPathFootprint, scan_installed_apps};
pub use duplicates::{
    DuplicateError, DuplicateFileItem, DuplicateGroup, DuplicateProgress, DuplicateStage,
    find_duplicates,
};

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::io::Write;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;

    use lithos_scanner::{ScanOptions, scan_path};
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn finds_exact_duplicates_and_rejects_same_size_false_positives() {
        let tmp = TempDir::new().unwrap();

        let mut payload_a = vec![0xAAu8; 256 * 1024];
        payload_a[100_000] = 0x11;
        let mut payload_b = vec![0xAAu8; 256 * 1024];
        payload_b[100_000] = 0x22; // Same head & tail, different middle!

        File::create(tmp.path().join("copy1.bin"))
            .unwrap()
            .write_all(&payload_a)
            .unwrap();
        File::create(tmp.path().join("copy2.bin"))
            .unwrap()
            .write_all(&payload_a)
            .unwrap();
        File::create(tmp.path().join("diff_mid.bin"))
            .unwrap()
            .write_all(&payload_b)
            .unwrap();

        let cancel = Arc::new(AtomicBool::new(false));
        let arena = scan_path(tmp.path(), &ScanOptions::default(), Arc::clone(&cancel), |_| {})
            .unwrap();

        let groups = find_duplicates(&arena, 1024, &cancel, |_| {}).unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].files.len(), 2);
        let names: Vec<&str> = groups[0].files.iter().map(|f| f.name.as_str()).collect();
        assert!(names.contains(&"copy1.bin"));
        assert!(names.contains(&"copy2.bin"));
        assert!(!names.contains(&"diff_mid.bin"));
    }

    #[test]
    fn duplicate_search_respects_cancellation() {
        let tmp = TempDir::new().unwrap();
        let data = vec![5u8; 64 * 1024];
        File::create(tmp.path().join("a.bin"))
            .unwrap()
            .write_all(&data)
            .unwrap();
        File::create(tmp.path().join("b.bin"))
            .unwrap()
            .write_all(&data)
            .unwrap();

        let arena = scan_path(
            tmp.path(),
            &ScanOptions::default(),
            Arc::new(AtomicBool::new(false)),
            |_| {},
        )
        .unwrap();

        let cancel = AtomicBool::new(true);
        let res = find_duplicates(&arena, 1024, &cancel, |_| {});
        assert!(matches!(res, Err(DuplicateError::Cancelled)));
    }
}
