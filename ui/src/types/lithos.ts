export type DiskKind = "ssd" | "hdd" | "removable" | "network" | "unknown";

export interface VolumeInfo {
  mount_point: string;
  name: string;
  fs_type: string;
  kind: DiskKind;
  total_bytes: number;
  available_bytes: number;
  used_bytes: number;
  is_removable: boolean;
}

export interface QuickTarget {
  id: string;
  label: string;
  path: string;
  category: string;
  exists: boolean;
}

export interface VolumesAndTargets {
  volumes: VolumeInfo[];
  targets: QuickTarget[];
}

export interface ScanOptions {
  dedupe_hardlinks: boolean;
  stay_on_filesystem: boolean;
  skip_virtual_fs: boolean;
}

export interface TopEntrySnapshot {
  name: string;
  allocated_bytes: number;
  is_dir: boolean;
}

export interface ScanProgress {
  scanned_files: number;
  scanned_dirs: number;
  allocated_bytes: number;
  logical_bytes: number;
  hidden_bytes: number;
  access_denied: number;
  current_path: string;
  elapsed_ms: number;
  top_entries: TopEntrySnapshot[];
}

export interface ScanSummary {
  root_path: string;
  total_allocated: number;
  total_logical: number;
  hidden_allocated: number;
  file_count: number;
  dir_count: number;
  access_denied_count: number;
  hardlink_deduped_bytes: number;
  cloud_placeholder_count: number;
  cloud_logical_bytes: number;
  scan_duration_ms: number;
}

export type SortField =
  | "allocated_size"
  | "logical_size"
  | "name"
  | "file_count"
  | "modified_at";

export type FilterKind =
  | "all"
  | "hidden_or_system"
  | "heavy_folders"
  | "installers_and_archives"
  | "local_only"
  | "access_denied"
  | "dev_caches";

export interface BreadcrumbItem {
  id: number;
  name: string;
  path: string;
}

export interface NodeEntryDto {
  id: number;
  parent_id: number | null;
  name: string;
  full_path: string;
  is_dir: boolean;
  allocated_size: number;
  logical_size: number;
  hidden_allocated_size: number;
  percent_of_parent: number;
  percent_of_root: number;
  file_count: number;
  dir_count: number;
  inaccessible_count: number;
  modified_at: number;
  flags: number;
  labels: string[];
}

export interface DirectoryPage {
  current: NodeEntryDto;
  breadcrumbs: BreadcrumbItem[];
  total_matching: number;
  offset: number;
  limit: number;
  items: NodeEntryDto[];
}

export interface TreemapItem {
  id: number | null;
  name: string;
  full_path: string;
  is_dir: boolean;
  allocated_size: number;
  logical_size: number;
  hidden_allocated_size: number;
  percent_of_parent: number;
  category: string;
  flags: number;
  file_count: number;
  is_aggregate_other: boolean;
}

export interface SearchHit {
  id: number;
  parent_id: number | null;
  name: string;
  full_path: string;
  relative_path: string;
  is_dir: boolean;
  allocated_size: number;
  logical_size: number;
  hidden_allocated_size: number;
  file_count: number;
  modified_at: number;
  flags: number;
  labels: string[];
}

export interface HiddenAuditReport {
  root_id: number;
  root_path: string;
  total_allocated: number;
  total_logical: number;
  hidden_allocated: number;
  cloud_logical_bytes: number;
  cloud_placeholder_count: number;
  hardlink_deduped_bytes: number;
  access_denied_count: number;
  volume_used_bytes: number | null;
  volume_total_bytes: number | null;
  volume_unaccounted_bytes: number | null;
  top_hidden_entries: NodeEntryDto[];
  deep_hotspots: NodeEntryDto[];
  top_archives_installers: NodeEntryDto[];
}

export interface ClusterEntry {
  id: number;
  name: string;
  full_path: string;
  cluster_kind: string;
  allocated_size: number;
  file_count: number;
  dir_count: number;
  percent_of_root: number;
  flags: number;
}

export type AppCategory =
  | "installed_app"
  | "game_library"
  | "virtual_disk"
  | "dev_cache"
  | "ai_model_cache"
  | "app_data_residual";

export interface AppPathFootprint {
  label: string;
  path: string;
  allocated_bytes: number;
  movable: boolean;
  removable_cache: boolean;
}

export interface AppFootprint {
  id: string;
  name: string;
  publisher: string | null;
  version: string | null;
  category: AppCategory;
  install_path: string | null;
  data_paths: AppPathFootprint[];
  total_allocated_bytes: number;
  movable: boolean;
  removable_cache: boolean;
}

export type DuplicateStage =
  | "grouping_by_size"
  | "partial_hash"
  | "full_hash"
  | "completed";

export interface DuplicateProgress {
  stage: DuplicateStage;
  candidates: number;
  processed: number;
  groups_found: number;
  reclaimable_bytes: number;
}

export interface DuplicateFileItem {
  id: number;
  name: string;
  full_path: string;
  allocated_size: number;
  logical_size: number;
  modified_at: number;
}

export interface DuplicateGroup {
  hash: string;
  file_size: number;
  reclaimable_bytes: number;
  files: DuplicateFileItem[];
}

export type TransferMode =
  | "move"
  | "move_with_link"
  | "copy"
  | "trash"
  | "permanent_delete";

export type CollisionPolicy = "skip" | "rename" | "overwrite";

export interface TransferRequest {
  sources: string[];
  destination_dir: string | null;
  mode: TransferMode;
  collision: CollisionPolicy;
  verify_checksum: boolean;
}

export interface PreflightReport {
  can_proceed: boolean;
  total_bytes: number;
  total_files: number;
  source_volume: VolumeInfo | null;
  dest_volume: VolumeInfo | null;
  same_volume: boolean;
  dest_available_before: number;
  dest_available_after: number;
  collisions: string[];
  locked_paths: string[];
  errors: string[];
  warnings: string[];
}

export type TransferState =
  | "running"
  | "paused"
  | "verifying"
  | "completed"
  | "cancelled"
  | "failed";

export interface TransferProgress {
  job_id: string;
  state: TransferState;
  completed_bytes: number;
  total_bytes: number;
  completed_files: number;
  total_files: number;
  bytes_per_sec: number;
  eta_seconds: number | null;
  current_item: string;
  errors: string[];
}

export interface TransferredItemRecord {
  source_path: string;
  dest_path: string | null;
  bytes: number;
  files: number;
  link_created: boolean;
  verified_blake3: boolean;
}

export interface TransferOutcome {
  job_id: string;
  state: TransferState;
  completed_bytes: number;
  completed_files: number;
  items: TransferredItemRecord[];
  errors: string[];
}

export interface JournalEntry {
  job_id: string;
  timestamp: string;
  mode: TransferMode;
  destination_dir: string | null;
  verify_checksum: boolean;
  total_bytes: number;
  total_files: number;
  state: TransferState;
  items: TransferredItemRecord[];
  reverted: boolean;
}

export interface StagedItem {
  path: string;
  name: string;
  allocated_size: number;
  is_dir: boolean;
}

export type NavPage =
  | "volumes"
  | "explorer"
  | "hidden_audit"
  | "apps"
  | "duplicates"
  | "journal";
