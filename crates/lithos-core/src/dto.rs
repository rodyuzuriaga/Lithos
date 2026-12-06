use serde::{Deserialize, Serialize};

use crate::arena::NodeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortField {
    AllocatedSize,
    LogicalSize,
    Name,
    FileCount,
    ModifiedAt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FilterKind {
    All,
    HiddenOrSystem,
    HeavyFolders,
    InstallersAndArchives,
    LocalOnly,
    AccessDenied,
    DevCaches,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreadcrumbItem {
    pub id: NodeId,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeEntryDto {
    pub id: NodeId,
    pub parent_id: Option<NodeId>,
    pub name: String,
    pub full_path: String,
    pub is_dir: bool,
    pub allocated_size: u64,
    pub logical_size: u64,
    pub hidden_allocated_size: u64,
    pub percent_of_parent: f64,
    pub percent_of_root: f64,
    pub file_count: u32,
    pub dir_count: u32,
    pub inaccessible_count: u32,
    pub modified_at: i64,
    pub flags: u32,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectoryPage {
    pub current: NodeEntryDto,
    pub breadcrumbs: Vec<BreadcrumbItem>,
    pub total_matching: usize,
    pub offset: usize,
    pub limit: usize,
    pub items: Vec<NodeEntryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreemapItem {
    pub id: Option<NodeId>,
    pub name: String,
    pub full_path: String,
    pub is_dir: bool,
    pub allocated_size: u64,
    pub logical_size: u64,
    pub hidden_allocated_size: u64,
    pub percent_of_parent: f64,
    pub category: String,
    pub flags: u32,
    pub file_count: u32,
    pub is_aggregate_other: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    pub id: NodeId,
    pub parent_id: Option<NodeId>,
    pub name: String,
    pub full_path: String,
    pub relative_path: String,
    pub is_dir: bool,
    pub allocated_size: u64,
    pub logical_size: u64,
    pub hidden_allocated_size: u64,
    pub file_count: u32,
    pub modified_at: i64,
    pub flags: u32,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HiddenAuditReport {
    pub root_id: NodeId,
    pub root_path: String,
    pub total_allocated: u64,
    pub total_logical: u64,
    pub hidden_allocated: u64,
    pub cloud_logical_bytes: u64,
    pub cloud_placeholder_count: u64,
    pub hardlink_deduped_bytes: u64,
    pub access_denied_count: u64,
    pub volume_used_bytes: Option<u64>,
    pub volume_total_bytes: Option<u64>,
    pub volume_unaccounted_bytes: Option<u64>,
    pub top_hidden_entries: Vec<NodeEntryDto>,
    pub deep_hotspots: Vec<NodeEntryDto>,
    pub top_archives_installers: Vec<NodeEntryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterEntry {
    pub id: NodeId,
    pub name: String,
    pub full_path: String,
    pub cluster_kind: String,
    pub allocated_size: u64,
    pub file_count: u32,
    pub dir_count: u32,
    pub percent_of_root: f64,
    pub flags: u32,
}
