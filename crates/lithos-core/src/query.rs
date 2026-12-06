use std::cmp::Ordering;

use crate::arena::{FsArena, FsNode, NodeId};
use crate::dto::{
    ClusterEntry, DirectoryPage, FilterKind, HiddenAuditReport, NodeEntryDto, SearchHit,
    SortField, TreemapItem,
};
use crate::flags::NodeFlags;

const HEAVY_FOLDER_THRESHOLD: u64 = 500 * 1024 * 1024;
const DEEP_HOTSPOT_MIN_BYTES: u64 = 50 * 1024 * 1024;

impl FsArena {
    pub fn node_dto(&self, id: NodeId, parent_allocated: u64, root_allocated: u64) -> NodeEntryDto {
        let node = &self.nodes[id.0 as usize];
        let percent_of_parent = if parent_allocated > 0 {
            (node.allocated_size as f64 / parent_allocated as f64) * 100.0
        } else {
            0.0
        };
        let percent_of_root = if root_allocated > 0 {
            (node.allocated_size as f64 / root_allocated as f64) * 100.0
        } else {
            0.0
        };
        NodeEntryDto {
            id,
            parent_id: node.parent,
            name: self.name(id).to_string(),
            full_path: self.full_path(id).to_string_lossy().into_owned(),
            is_dir: node.is_dir(),
            allocated_size: node.allocated_size,
            logical_size: node.logical_size,
            hidden_allocated_size: node.hidden_allocated_size,
            percent_of_parent,
            percent_of_root,
            file_count: node.file_count,
            dir_count: node.dir_count,
            inaccessible_count: node.inaccessible_count,
            modified_at: node.modified_at,
            flags: node.flags.bits(),
            labels: node
                .flags
                .to_labels()
                .into_iter()
                .map(ToOwned::to_owned)
                .collect(),
        }
    }

    pub fn directory_page(
        &self,
        id: NodeId,
        sort: SortField,
        desc: bool,
        filter: FilterKind,
        offset: usize,
        limit: usize,
    ) -> Option<DirectoryPage> {
        let current_node = self.get(id)?;
        let root_allocated = self.nodes.first().map(|n| n.allocated_size).unwrap_or(0);
        let parent_allocated = current_node.allocated_size;

        let mut children = self.children_of(id);
        children.retain(|&cid| matches_filter(&self.nodes[cid.0 as usize], filter));

        children.sort_by(|&a, &b| {
            let na = &self.nodes[a.0 as usize];
            let nb = &self.nodes[b.0 as usize];
            let ord = compare_nodes(self, a, na, b, nb, sort);
            if desc { ord.reverse() } else { ord }
        });

        let total_matching = children.len();
        let page_items = children
            .into_iter()
            .skip(offset)
            .take(limit)
            .map(|cid| self.node_dto(cid, parent_allocated, root_allocated))
            .collect();

        let current_parent_alloc = current_node
            .parent
            .and_then(|pid| self.get(pid))
            .map(|p| p.allocated_size)
            .unwrap_or(parent_allocated);

        Some(DirectoryPage {
            current: self.node_dto(id, current_parent_alloc, root_allocated),
            breadcrumbs: self.breadcrumbs(id),
            total_matching,
            offset,
            limit,
            items: page_items,
        })
    }

    pub fn treemap_items(&self, id: NodeId, max_items: usize) -> Vec<TreemapItem> {
        let Some(parent_node) = self.get(id) else {
            return Vec::new();
        };
        let parent_allocated = parent_node.allocated_size;
        if parent_allocated == 0 {
            return Vec::new();
        }

        let mut children = self.children_of(id);
        children.retain(|&cid| self.nodes[cid.0 as usize].allocated_size > 0);
        children.sort_by(|&a, &b| {
            self.nodes[b.0 as usize]
                .allocated_size
                .cmp(&self.nodes[a.0 as usize].allocated_size)
        });

        let limit = max_items.max(1);
        let mut items = Vec::with_capacity(limit + 1);

        for &cid in children.iter().take(limit) {
            let n = &self.nodes[cid.0 as usize];
            items.push(TreemapItem {
                id: Some(cid),
                name: self.name(cid).to_string(),
                full_path: self.full_path(cid).to_string_lossy().into_owned(),
                is_dir: n.is_dir(),
                allocated_size: n.allocated_size,
                logical_size: n.logical_size,
                hidden_allocated_size: n.hidden_allocated_size,
                percent_of_parent: (n.allocated_size as f64 / parent_allocated as f64) * 100.0,
                category: treemap_category(n),
                flags: n.flags.bits(),
                file_count: n.file_count,
                is_aggregate_other: false,
            });
        }

        if children.len() > limit {
            let mut other_alloc: u64 = 0;
            let mut other_logical: u64 = 0;
            let mut other_hidden: u64 = 0;
            let mut other_files: u32 = 0;
            let tail_count = children.len() - limit;
            for &cid in children.iter().skip(limit) {
                let n = &self.nodes[cid.0 as usize];
                other_alloc = other_alloc.saturating_add(n.allocated_size);
                other_logical = other_logical.saturating_add(n.logical_size);
                other_hidden = other_hidden.saturating_add(n.hidden_allocated_size);
                other_files = other_files.saturating_add(n.file_count.max(1));
            }
            if other_alloc > 0 {
                items.push(TreemapItem {
                    id: None,
                    name: format!("Otros ({tail_count} elementos)"),
                    full_path: String::new(),
                    is_dir: false,
                    allocated_size: other_alloc,
                    logical_size: other_logical,
                    hidden_allocated_size: other_hidden,
                    percent_of_parent: (other_alloc as f64 / parent_allocated as f64) * 100.0,
                    category: "other".to_string(),
                    flags: 0,
                    file_count: other_files,
                    is_aggregate_other: true,
                });
            }
        }

        items
    }

    pub fn search(
        &self,
        raw_query: &str,
        min_bytes: Option<u64>,
        ext: Option<&str>,
        only_hidden: bool,
        limit: usize,
    ) -> Vec<SearchHit> {
        let parsed = parse_search_tokens(raw_query);
        let eff_min = min_bytes.or(parsed.min_bytes);
        let eff_ext = ext
            .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
            .or(parsed.ext);
        let eff_hidden = only_hidden || parsed.only_hidden;
        let text_terms = parsed.terms;

        let mut matches: Vec<NodeId> = Vec::new();
        for (idx, node) in self.nodes.iter().enumerate() {
            if idx == 0 {
                continue;
            }
            let id = NodeId(idx as u32);
            if let Some(min_b) = eff_min
                && node.allocated_size < min_b
            {
                continue;
            }
            if eff_hidden
                && !node.flags.intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM)
                && node.hidden_allocated_size == 0
            {
                continue;
            }
            if let Some(ref target_ext) = eff_ext {
                if node.is_dir() {
                    continue;
                }
                let name = self.name(id);
                let Some((_, node_ext)) = name.rsplit_once('.') else {
                    continue;
                };
                if !node_ext.eq_ignore_ascii_case(target_ext) {
                    continue;
                }
            }
            if !text_terms.is_empty() {
                let rel_lower = self.relative_path(id).to_ascii_lowercase();
                if !text_terms.iter().all(|term| rel_lower.contains(term)) {
                    continue;
                }
            }
            matches.push(id);
        }

        matches.sort_by(|&a, &b| {
            self.nodes[b.0 as usize]
                .allocated_size
                .cmp(&self.nodes[a.0 as usize].allocated_size)
        });

        matches
            .into_iter()
            .take(limit.max(1))
            .map(|id| {
                let node = &self.nodes[id.0 as usize];
                SearchHit {
                    id,
                    parent_id: node.parent,
                    name: self.name(id).to_string(),
                    full_path: self.full_path(id).to_string_lossy().into_owned(),
                    relative_path: self.relative_path(id),
                    is_dir: node.is_dir(),
                    allocated_size: node.allocated_size,
                    logical_size: node.logical_size,
                    hidden_allocated_size: node.hidden_allocated_size,
                    file_count: node.file_count,
                    modified_at: node.modified_at,
                    flags: node.flags.bits(),
                    labels: node
                        .flags
                        .to_labels()
                        .into_iter()
                        .map(ToOwned::to_owned)
                        .collect(),
                }
            })
            .collect()
    }

    pub fn hidden_audit(&self, id: NodeId, limit: usize) -> Option<HiddenAuditReport> {
        let root_node = self.get(id)?;
        let root_allocated = self.nodes.first().map(|n| n.allocated_size).unwrap_or(0);
        let scope_allocated = root_node.allocated_size;
        let max_items = limit.max(1);

        let mut subtree_ids = Vec::new();
        let mut stack = vec![id];
        while let Some(curr) = stack.pop() {
            if curr != id {
                subtree_ids.push(curr);
            }
            let mut child = self.nodes[curr.0 as usize].first_child;
            while let Some(cid) = child {
                stack.push(cid);
                child = self.nodes[cid.0 as usize].next_sibling;
            }
        }

        // Hidden or system roots (do not double-list children inside an already-hidden dir).
        let mut top_hidden: Vec<NodeId> = subtree_ids
            .iter()
            .copied()
            .filter(|&nid| {
                let n = &self.nodes[nid.0 as usize];
                if !n.flags.intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM) {
                    return false;
                }
                if n.allocated_size == 0 {
                    return false;
                }
                let parent_is_hidden = n
                    .parent
                    .filter(|&pid| pid != id)
                    .map(|pid| {
                        self.nodes[pid.0 as usize]
                            .flags
                            .intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM)
                    })
                    .unwrap_or(false);
                !parent_is_hidden
            })
            .collect();

        top_hidden.sort_by(|&a, &b| {
            self.nodes[b.0 as usize]
                .allocated_size
                .cmp(&self.nodes[a.0 as usize].allocated_size)
        });

        // Deep hotspots: deepest directories carrying >= max(50 MB, 5% of scope)
        // where no single child dominates >= 85% (meaning the weight lives right in or around that folder).
        let threshold = DEEP_HOTSPOT_MIN_BYTES.max(scope_allocated / 20);
        let mut hotspots: Vec<NodeId> = subtree_ids
            .iter()
            .copied()
            .filter(|&nid| {
                let n = &self.nodes[nid.0 as usize];
                if !n.is_dir() || n.allocated_size < threshold {
                    return false;
                }
                let mut child = n.first_child;
                while let Some(cid) = child {
                    let c = &self.nodes[cid.0 as usize];
                    if c.is_dir() && c.allocated_size * 100 >= n.allocated_size * 85 {
                        return false;
                    }
                    child = c.next_sibling;
                }
                true
            })
            .collect();

        hotspots.sort_by(|&a, &b| {
            self.nodes[b.0 as usize]
                .allocated_size
                .cmp(&self.nodes[a.0 as usize].allocated_size)
        });

        let mut archives_installers: Vec<NodeId> = subtree_ids
            .into_iter()
            .filter(|&nid| {
                let n = &self.nodes[nid.0 as usize];
                !n.is_dir()
                    && n.allocated_size > 0
                    && n.flags.intersects(
                        NodeFlags::ARCHIVE | NodeFlags::INSTALLER | NodeFlags::VIRTUAL_DISK,
                    )
            })
            .collect();

        archives_installers.sort_by(|&a, &b| {
            self.nodes[b.0 as usize]
                .allocated_size
                .cmp(&self.nodes[a.0 as usize].allocated_size)
        });

        let volume_unaccounted_bytes = if id.0 == 0 {
            self.volume_used_bytes
                .map(|used| used.saturating_sub(root_allocated))
        } else {
            None
        };

        Some(HiddenAuditReport {
            root_id: id,
            root_path: self.full_path(id).to_string_lossy().into_owned(),
            total_allocated: root_node.allocated_size,
            total_logical: root_node.logical_size,
            hidden_allocated: root_node.hidden_allocated_size,
            cloud_logical_bytes: self.cloud_logical_bytes,
            cloud_placeholder_count: self.cloud_placeholder_count,
            hardlink_deduped_bytes: self.hardlink_deduped_bytes,
            access_denied_count: u64::from(root_node.inaccessible_count),
            volume_used_bytes: self.volume_used_bytes,
            volume_total_bytes: self.volume_total_bytes,
            volume_unaccounted_bytes,
            top_hidden_entries: top_hidden
                .into_iter()
                .take(max_items)
                .map(|nid| self.node_dto(nid, scope_allocated, root_allocated))
                .collect(),
            deep_hotspots: hotspots
                .into_iter()
                .take(max_items)
                .map(|nid| self.node_dto(nid, scope_allocated, root_allocated))
                .collect(),
            top_archives_installers: archives_installers
                .into_iter()
                .take(max_items)
                .map(|nid| self.node_dto(nid, scope_allocated, root_allocated))
                .collect(),
        })
    }

    pub fn heavy_clusters(&self, min_bytes: u64, limit: usize) -> Vec<ClusterEntry> {
        let root_allocated = self.nodes.first().map(|n| n.allocated_size).unwrap_or(0);
        let mut clusters: Vec<(NodeId, &'static str)> = Vec::new();

        for (idx, node) in self.nodes.iter().enumerate() {
            if idx == 0 || !node.is_dir() || node.allocated_size < min_bytes {
                continue;
            }
            let id = NodeId(idx as u32);
            if node.flags.contains(NodeFlags::DEV_CACHE) {
                clusters.push((id, "Entorno y dependencias"));
                continue;
            }
            if node.flags.contains(NodeFlags::APP_BUNDLE) {
                clusters.push((id, "Paquete de aplicacion"));
                continue;
            }

            // Detect dense multi-file folder units where no single child dominates > 80%.
            let mut max_child_alloc = 0u64;
            let mut child_count = 0usize;
            let mut child = node.first_child;
            while let Some(cid) = child {
                let c = &self.nodes[cid.0 as usize];
                max_child_alloc = max_child_alloc.max(c.allocated_size);
                child_count += 1;
                child = c.next_sibling;
            }

            if child_count >= 2 && max_child_alloc * 100 < node.allocated_size * 80 {
                let kind = if node.file_count >= 500 {
                    "Conjunto denso de archivos"
                } else {
                    "Carpeta compacta movible"
                };
                clusters.push((id, kind));
            }
        }

        clusters.sort_by(|&(a, _), &(b, _)| {
            self.nodes[b.0 as usize]
                .allocated_size
                .cmp(&self.nodes[a.0 as usize].allocated_size)
        });

        clusters
            .into_iter()
            .take(limit.max(1))
            .map(|(id, kind)| {
                let n = &self.nodes[id.0 as usize];
                ClusterEntry {
                    id,
                    name: self.name(id).to_string(),
                    full_path: self.full_path(id).to_string_lossy().into_owned(),
                    cluster_kind: kind.to_string(),
                    allocated_size: n.allocated_size,
                    file_count: n.file_count,
                    dir_count: n.dir_count,
                    percent_of_root: if root_allocated > 0 {
                        (n.allocated_size as f64 / root_allocated as f64) * 100.0
                    } else {
                        0.0
                    },
                    flags: n.flags.bits(),
                }
            })
            .collect()
    }
}

fn matches_filter(node: &FsNode, filter: FilterKind) -> bool {
    match filter {
        FilterKind::All => true,
        FilterKind::HiddenOrSystem => {
            node.flags.intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM)
                || node.hidden_allocated_size > 0
        }
        FilterKind::HeavyFolders => node.is_dir() && node.allocated_size >= HEAVY_FOLDER_THRESHOLD,
        FilterKind::InstallersAndArchives => node
            .flags
            .intersects(NodeFlags::ARCHIVE | NodeFlags::INSTALLER | NodeFlags::VIRTUAL_DISK),
        FilterKind::LocalOnly => {
            !node.flags.contains(NodeFlags::CLOUD_PLACEHOLDER) && node.allocated_size > 0
        }
        FilterKind::AccessDenied => {
            node.flags.contains(NodeFlags::ACCESS_DENIED) || node.inaccessible_count > 0
        }
        FilterKind::DevCaches => node.flags.contains(NodeFlags::DEV_CACHE),
    }
}

fn compare_nodes(
    arena: &FsArena,
    a_id: NodeId,
    a: &FsNode,
    b_id: NodeId,
    b: &FsNode,
    sort: SortField,
) -> Ordering {
    match sort {
        SortField::AllocatedSize => a
            .allocated_size
            .cmp(&b.allocated_size)
            .then_with(|| a.logical_size.cmp(&b.logical_size))
            .then_with(|| arena.name(a_id).cmp(arena.name(b_id))),
        SortField::LogicalSize => a
            .logical_size
            .cmp(&b.logical_size)
            .then_with(|| a.allocated_size.cmp(&b.allocated_size)),
        SortField::Name => arena
            .name(a_id)
            .to_ascii_lowercase()
            .cmp(&arena.name(b_id).to_ascii_lowercase()),
        SortField::FileCount => a
            .file_count
            .cmp(&b.file_count)
            .then_with(|| a.allocated_size.cmp(&b.allocated_size)),
        SortField::ModifiedAt => a
            .modified_at
            .cmp(&b.modified_at)
            .then_with(|| a.allocated_size.cmp(&b.allocated_size)),
    }
}

fn treemap_category(node: &FsNode) -> String {
    if node.flags.intersects(NodeFlags::HIDDEN | NodeFlags::SYSTEM) {
        return "hidden".to_string();
    }
    if node.flags.contains(NodeFlags::VIRTUAL_DISK) {
        return "virtual_disk".to_string();
    }
    if node.flags.contains(NodeFlags::DEV_CACHE) {
        return "dev_cache".to_string();
    }
    if node.flags.intersects(NodeFlags::ARCHIVE | NodeFlags::INSTALLER) {
        return "package".to_string();
    }
    if node.is_dir() {
        return "folder".to_string();
    }
    "file".to_string()
}

struct ParsedSearch {
    min_bytes: Option<u64>,
    ext: Option<String>,
    only_hidden: bool,
    terms: Vec<String>,
}

fn parse_search_tokens(raw: &str) -> ParsedSearch {
    let mut min_bytes = None;
    let mut ext = None;
    let mut only_hidden = false;
    let mut terms = Vec::new();

    for token in raw.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if let Some(size_spec) = lower.strip_prefix('>')
            && let Some(parsed) = parse_size_spec(size_spec)
        {
            min_bytes = Some(min_bytes.map_or(parsed, |cur: u64| cur.max(parsed)));
            continue;
        }
        if let Some(ext_val) = lower.strip_prefix("ext:")
            && !ext_val.is_empty()
        {
            ext = Some(ext_val.trim_start_matches('.').to_string());
            continue;
        }
        if lower == "hidden:true" || lower == "oculto:true" {
            only_hidden = true;
            continue;
        }
        terms.push(lower);
    }

    ParsedSearch {
        min_bytes,
        ext,
        only_hidden,
        terms,
    }
}

fn parse_size_spec(spec: &str) -> Option<u64> {
    let spec = spec.trim();
    if spec.is_empty() {
        return None;
    }
    let split_idx = spec
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(spec.len());
    let num: f64 = spec[..split_idx].parse().ok()?;
    let unit = spec[split_idx..].trim();
    let mult: f64 = match unit {
        "" | "b" => 1.0,
        "k" | "kb" | "kib" => 1024.0,
        "m" | "mb" | "mib" => 1024.0 * 1024.0,
        "g" | "gb" | "gib" => 1024.0 * 1024.0 * 1024.0,
        "t" | "tb" | "tib" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    if num < 0.0 {
        return None;
    }
    Some((num * mult) as u64)
}
