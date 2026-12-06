pub mod arena;
pub mod dto;
pub mod flags;
pub mod query;

pub use arena::{FsArena, FsNode, NodeId};
pub use dto::{
    BreadcrumbItem, ClusterEntry, DirectoryPage, FilterKind, HiddenAuditReport, NodeEntryDto,
    SearchHit, SortField, TreemapItem,
};
pub use flags::NodeFlags;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn rollup_computes_sizes_and_hidden_attribution_without_double_counting() {
        let mut arena = FsArena::new(PathBuf::from("C:\\Test"));
        let hidden_dir = arena.add_node(NodeId(0), ".cache_dir", 0, 0, 100, NodeFlags::DIR | NodeFlags::HIDDEN);
        arena.add_node(hidden_dir, "blob.bin", 1000, 4096, 100, NodeFlags::empty());
        arena.add_node(
            hidden_dir,
            "nested_hidden.dat",
            2000,
            4096,
            100,
            NodeFlags::HIDDEN,
        );

        let visible_dir = arena.add_node(NodeId(0), "Downloads", 0, 0, 200, NodeFlags::DIR);
        arena.add_node(visible_dir, "setup.exe", 5000, 8192, 200, NodeFlags::empty());
        arena.add_node(
            visible_dir,
            "secret.iso",
            10000,
            12288,
            200,
            NodeFlags::HIDDEN,
        );

        arena.rollup();

        let root = arena.get(NodeId(0)).unwrap();
        assert_eq!(root.allocated_size, 4096 + 4096 + 8192 + 12288);
        assert_eq!(root.logical_size, 1000 + 2000 + 5000 + 10000);
        // .cache_dir is hidden so all 8192 is hidden; inside Downloads, only secret.iso (12288) is hidden.
        assert_eq!(root.hidden_allocated_size, 8192 + 12288);
        assert_eq!(root.file_count, 4);
        assert_eq!(root.dir_count, 2);
    }

    #[test]
    fn directory_page_sorts_descending_by_default() {
        let mut arena = FsArena::new(PathBuf::from("C:\\Root"));
        arena.add_node(NodeId(0), "small.txt", 10, 4096, 1, NodeFlags::empty());
        arena.add_node(NodeId(0), "large.iso", 1_000_000, 1_048_576, 2, NodeFlags::empty());
        arena.add_node(NodeId(0), "medium.zip", 50_000, 65_536, 3, NodeFlags::empty());
        arena.rollup();

        let page = arena
            .directory_page(NodeId(0), SortField::AllocatedSize, true, FilterKind::All, 0, 50)
            .unwrap();
        assert_eq!(page.items.len(), 3);
        assert_eq!(page.items[0].name, "large.iso");
        assert_eq!(page.items[1].name, "medium.zip");
        assert_eq!(page.items[2].name, "small.txt");
    }

    #[test]
    fn search_parses_size_ext_and_hidden_tokens() {
        let mut arena = FsArena::new(PathBuf::from("C:\\Root"));
        arena.add_node(
            NodeId(0),
            "ubuntu.iso",
            2_000_000_000,
            2_000_000_000,
            1,
            NodeFlags::HIDDEN,
        );
        arena.add_node(
            NodeId(0),
            "tiny.iso",
            1024,
            4096,
            1,
            NodeFlags::HIDDEN,
        );
        arena.add_node(
            NodeId(0),
            "visible.iso",
            2_000_000_000,
            2_000_000_000,
            1,
            NodeFlags::empty(),
        );
        arena.rollup();

        let hits = arena.search(">1gb ext:iso hidden:true", None, None, false, 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].name, "ubuntu.iso");
    }

    #[test]
    fn deep_tree_rollup_is_non_recursive() {
        let mut arena = FsArena::new(PathBuf::from("C:\\Deep"));
        let mut parent = NodeId(0);
        for i in 0..600 {
            parent = arena.add_node(
                parent,
                &format!("d{i}"),
                0,
                0,
                0,
                NodeFlags::DIR,
            );
        }
        arena.add_node(parent, "leaf.bin", 4096, 8192, 0, NodeFlags::empty());
        arena.rollup();

        let root = arena.get(NodeId(0)).unwrap();
        assert_eq!(root.allocated_size, 8192);
        assert_eq!(root.dir_count, 600);
        assert_eq!(root.file_count, 1);
    }

    #[test]
    fn hidden_audit_reports_hidden_and_archives() {
        let mut arena = FsArena::new(PathBuf::from("C:\\Downloads"));
        let hidden_sub = arena.add_node(
            NodeId(0),
            ".installer_cache",
            0,
            0,
            1,
            NodeFlags::DIR | NodeFlags::HIDDEN,
        );
        arena.add_node(
            hidden_sub,
            "bundle.7z",
            70_000_000,
            70_000_000,
            1,
            NodeFlags::empty(),
        );
        arena.rollup();

        let report = arena.hidden_audit(NodeId(0), 10).unwrap();
        assert_eq!(report.hidden_allocated, 70_000_000);
        assert_eq!(report.top_hidden_entries.len(), 1);
        assert_eq!(report.top_archives_installers.len(), 1);
    }
}
