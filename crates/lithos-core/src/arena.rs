use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::dto::BreadcrumbItem;
use crate::flags::NodeFlags;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub u32);

#[derive(Debug, Clone)]
pub struct FsNode {
    pub parent: Option<NodeId>,
    pub first_child: Option<NodeId>,
    pub next_sibling: Option<NodeId>,
    pub name_offset: u32,
    pub name_len: u32,
    pub logical_size: u64,
    pub allocated_size: u64,
    pub hidden_allocated_size: u64,
    pub file_count: u32,
    pub dir_count: u32,
    pub inaccessible_count: u32,
    pub modified_at: i64,
    pub flags: NodeFlags,
}

impl FsNode {
    #[inline]
    pub fn is_dir(&self) -> bool {
        self.flags.contains(NodeFlags::DIR)
    }
}

#[derive(Debug)]
pub struct FsArena {
    pub root_path: PathBuf,
    pub nodes: Vec<FsNode>,
    pub names: String,
    pub scan_duration_ms: u64,
    pub hardlink_deduped_bytes: u64,
    pub cloud_placeholder_count: u64,
    pub cloud_logical_bytes: u64,
    pub volume_used_bytes: Option<u64>,
    pub volume_total_bytes: Option<u64>,
}

impl FsArena {
    pub fn new(root_path: PathBuf) -> Self {
        let root_name = root_path
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| root_path.to_string_lossy().into_owned());

        let mut arena = Self {
            root_path,
            nodes: Vec::with_capacity(4096),
            names: String::with_capacity(64 * 1024),
            scan_duration_ms: 0,
            hardlink_deduped_bytes: 0,
            cloud_placeholder_count: 0,
            cloud_logical_bytes: 0,
            volume_used_bytes: None,
            volume_total_bytes: None,
        };

        let (name_offset, name_len) = arena.intern_name(&root_name);
        arena.nodes.push(FsNode {
            parent: None,
            first_child: None,
            next_sibling: None,
            name_offset,
            name_len,
            logical_size: 0,
            allocated_size: 0,
            hidden_allocated_size: 0,
            file_count: 0,
            dir_count: 0,
            inaccessible_count: 0,
            modified_at: 0,
            flags: NodeFlags::DIR,
        });

        arena
    }

    #[inline]
    fn intern_name(&mut self, name: &str) -> (u32, u32) {
        let offset = u32::try_from(self.names.len()).unwrap_or(u32::MAX);
        self.names.push_str(name);
        let len = u32::try_from(name.len()).unwrap_or(u32::MAX);
        (offset, len)
    }

    pub fn add_node(
        &mut self,
        parent: NodeId,
        name: &str,
        logical_size: u64,
        allocated_size: u64,
        modified_at: i64,
        mut flags: NodeFlags,
    ) -> NodeId {
        let is_dir = flags.contains(NodeFlags::DIR);
        flags |= Self::classify_extension_and_name(name, is_dir);

        let id = NodeId(u32::try_from(self.nodes.len()).expect("arena node capacity exceeded u32"));
        let (name_offset, name_len) = self.intern_name(name);

        let prev_first = self.nodes[parent.0 as usize].first_child;
        self.nodes[parent.0 as usize].first_child = Some(id);

        let is_hidden_or_sys = flags.intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM);
        let hidden_allocated_size = if !is_dir && is_hidden_or_sys {
            allocated_size
        } else {
            0
        };

        let inaccessible_count = u32::from(flags.contains(NodeFlags::ACCESS_DENIED));

        self.nodes.push(FsNode {
            parent: Some(parent),
            first_child: None,
            next_sibling: prev_first,
            name_offset,
            name_len,
            logical_size,
            allocated_size,
            hidden_allocated_size,
            file_count: u32::from(!is_dir),
            dir_count: 0,
            inaccessible_count,
            modified_at,
            flags,
        });

        id
    }

    #[inline]
    pub fn get(&self, id: NodeId) -> Option<&FsNode> {
        self.nodes.get(id.0 as usize)
    }

    #[inline]
    pub fn name(&self, id: NodeId) -> &str {
        let node = &self.nodes[id.0 as usize];
        let start = node.name_offset as usize;
        let end = start + node.name_len as usize;
        &self.names[start..end]
    }

    pub fn full_path(&self, id: NodeId) -> PathBuf {
        if id.0 == 0 {
            return self.root_path.clone();
        }
        let mut chain = Vec::new();
        let mut cursor = Some(id);
        while let Some(curr) = cursor {
            if curr.0 == 0 {
                break;
            }
            chain.push(curr);
            cursor = self.nodes[curr.0 as usize].parent;
        }
        let mut path = self.root_path.clone();
        for node_id in chain.into_iter().rev() {
            path.push(self.name(node_id));
        }
        path
    }

    pub fn relative_path(&self, id: NodeId) -> String {
        if id.0 == 0 {
            return String::new();
        }
        let mut chain = Vec::new();
        let mut cursor = Some(id);
        while let Some(curr) = cursor {
            if curr.0 == 0 {
                break;
            }
            chain.push(curr);
            cursor = self.nodes[curr.0 as usize].parent;
        }
        let mut rel = String::new();
        for (idx, node_id) in chain.into_iter().rev().enumerate() {
            if idx > 0 {
                rel.push('/');
            }
            rel.push_str(self.name(node_id));
        }
        rel
    }

    pub fn breadcrumbs(&self, id: NodeId) -> Vec<BreadcrumbItem> {
        let mut chain = Vec::new();
        let mut cursor = Some(id);
        while let Some(curr) = cursor {
            chain.push(curr);
            cursor = self.nodes[curr.0 as usize].parent;
        }
        chain.reverse();
        chain
            .into_iter()
            .map(|node_id| BreadcrumbItem {
                id: node_id,
                name: self.name(node_id).to_string(),
                path: self.full_path(node_id).to_string_lossy().into_owned(),
            })
            .collect()
    }

    /// Bottom-up iterative rollup of sizes, hidden attribution, and counts.
    /// Avoids recursion so deeply nested trees never overflow the thread stack.
    pub fn rollup(&mut self) {
        if self.nodes.is_empty() {
            return;
        }

        let mut post_order = Vec::with_capacity(self.nodes.len());
        let mut stack: Vec<(NodeId, bool)> = Vec::with_capacity(256);
        stack.push((NodeId(0), false));

        while let Some((node_id, visited)) = stack.pop() {
            if visited {
                post_order.push(node_id);
                continue;
            }
            let node = &self.nodes[node_id.0 as usize];
            if !node.is_dir() {
                continue;
            }
            stack.push((node_id, true));
            let mut child = node.first_child;
            while let Some(cid) = child {
                if self.nodes[cid.0 as usize].is_dir() {
                    stack.push((cid, false));
                }
                child = self.nodes[cid.0 as usize].next_sibling;
            }
        }

        for dir_id in post_order {
            let mut logical_sum: u64 = 0;
            let mut allocated_sum: u64 = 0;
            let mut hidden_sum: u64 = 0;
            let mut file_sum: u32 = 0;
            let mut dir_sum: u32 = 0;
            let mut inacc_sum: u32 =
                u32::from(self.nodes[dir_id.0 as usize].flags.contains(NodeFlags::ACCESS_DENIED));

            let mut child = self.nodes[dir_id.0 as usize].first_child;
            while let Some(cid) = child {
                let c = &self.nodes[cid.0 as usize];
                logical_sum = logical_sum.saturating_add(c.logical_size);
                allocated_sum = allocated_sum.saturating_add(c.allocated_size);
                if c.is_dir() {
                    file_sum = file_sum.saturating_add(c.file_count);
                    dir_sum = dir_sum.saturating_add(1).saturating_add(c.dir_count);
                    hidden_sum = hidden_sum.saturating_add(c.hidden_allocated_size);
                    inacc_sum = inacc_sum.saturating_add(c.inaccessible_count);
                } else {
                    file_sum = file_sum.saturating_add(1);
                    if c.flags.intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM) {
                        hidden_sum = hidden_sum.saturating_add(c.allocated_size);
                    }
                    if c.flags.contains(NodeFlags::ACCESS_DENIED) {
                        inacc_sum = inacc_sum.saturating_add(1);
                    }
                }
                child = c.next_sibling;
            }

            let dir_node = &mut self.nodes[dir_id.0 as usize];
            dir_node.logical_size = logical_sum;
            dir_node.allocated_size = allocated_sum;
            dir_node.file_count = file_sum;
            dir_node.dir_count = dir_sum;
            dir_node.inaccessible_count = inacc_sum;
            if dir_node.flags.intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM) {
                dir_node.hidden_allocated_size = allocated_sum;
            } else {
                dir_node.hidden_allocated_size = hidden_sum;
            }
        }
    }

    pub fn children_of(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let Some(node) = self.nodes.get(id.0 as usize) else {
            return out;
        };
        let mut cursor = node.first_child;
        while let Some(cid) = cursor {
            out.push(cid);
            cursor = self.nodes[cid.0 as usize].next_sibling;
        }
        out
    }

    pub fn classify_extension_and_name(name: &str, is_dir: bool) -> NodeFlags {
        let lower = name.to_ascii_lowercase();
        let mut flags = NodeFlags::empty();

        if is_dir {
            if lower.ends_with(".app") {
                flags |= NodeFlags::APP_BUNDLE;
            }
            if matches!(
                lower.as_str(),
                "node_modules"
                    | "target"
                    | ".venv"
                    | "venv"
                    | "__pycache__"
                    | ".git"
                    | ".gradle"
                    | ".cargo"
                    | ".npm"
                    | ".pnpm-store"
                    | ".cache"
                    | "obj"
                    | "bin"
                    | ".next"
                    | ".nuxt"
                    | "dist"
                    | "build"
            ) {
                flags |= NodeFlags::DEV_CACHE;
            }
            return flags;
        }

        if let Some((_, ext)) = lower.rsplit_once('.') {
            match ext {
                "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "zst" | "bz2" | "tgz" | "cab" => {
                    flags |= NodeFlags::ARCHIVE;
                }
                "exe" | "msi" | "msix" | "appx" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" => {
                    flags |= NodeFlags::INSTALLER;
                }
                "iso" | "img" | "vhdx" | "vhd" | "vmdk" | "qcow2" | "vdi" => {
                    flags |= NodeFlags::VIRTUAL_DISK;
                }
                _ => {}
            }
        }

        flags
    }
}
