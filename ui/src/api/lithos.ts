import { Channel, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppFootprint,
  ClusterEntry,
  DirectoryPage,
  DuplicateGroup,
  DuplicateProgress,
  FilterKind,
  HiddenAuditReport,
  JournalEntry,
  PreflightReport,
  ScanOptions,
  ScanProgress,
  ScanSummary,
  SearchHit,
  SortField,
  TransferOutcome,
  TransferProgress,
  TransferRequest,
  TreemapItem,
  VolumesAndTargets,
} from "../types/lithos";

export async function pickFolder(title: string): Promise<string | null> {
  const selected = await open({
    directory: true,
    multiple: false,
    title,
  });
  if (typeof selected === "string" && selected.length > 0) {
    return selected;
  }
  return null;
}

export async function getVolumesAndTargets(): Promise<VolumesAndTargets> {
  return invoke<VolumesAndTargets>("get_volumes_and_targets");
}

export async function startScan(
  path: string,
  options: ScanOptions,
  onProgress: (p: ScanProgress) => void
): Promise<ScanSummary> {
  const channel = new Channel<ScanProgress>();
  channel.onmessage = onProgress;
  return invoke<ScanSummary>("start_scan", { path, options, onProgress: channel });
}

export async function cancelScan(): Promise<void> {
  return invoke("cancel_scan");
}

export async function getDirectoryPage(params: {
  nodeId: number;
  sort: SortField;
  desc: boolean;
  filter: FilterKind;
  offset: number;
  limit: number;
}): Promise<DirectoryPage> {
  return invoke<DirectoryPage>("get_directory_page", params);
}

export async function getTreemap(nodeId: number, maxItems = 48): Promise<TreemapItem[]> {
  return invoke<TreemapItem[]>("get_treemap", { nodeId, maxItems });
}

export async function getHiddenAudit(nodeId: number, limit = 40): Promise<HiddenAuditReport> {
  return invoke<HiddenAuditReport>("get_hidden_audit", { nodeId, limit });
}

export async function getHeavyClusters(minBytes = 250 * 1024 * 1024, limit = 80): Promise<ClusterEntry[]> {
  return invoke<ClusterEntry[]>("get_heavy_clusters", { minBytes, limit });
}

export async function searchArena(params: {
  query: string;
  minBytes?: number | null;
  ext?: string | null;
  onlyHidden?: boolean;
  limit?: number;
}): Promise<SearchHit[]> {
  return invoke<SearchHit[]>("search_arena", {
    query: params.query,
    minBytes: params.minBytes ?? null,
    ext: params.ext ?? null,
    onlyHidden: params.onlyHidden ?? false,
    limit: params.limit ?? 100,
  });
}

export async function scanInstalledApps(): Promise<AppFootprint[]> {
  return invoke<AppFootprint[]>("scan_installed_apps");
}

export async function findDuplicates(
  minBytes: number,
  onProgress: (p: DuplicateProgress) => void
): Promise<DuplicateGroup[]> {
  const channel = new Channel<DuplicateProgress>();
  channel.onmessage = onProgress;
  return invoke<DuplicateGroup[]>("find_duplicates", { minBytes, onProgress: channel });
}

export async function cancelDuplicates(): Promise<void> {
  return invoke("cancel_duplicates");
}

export async function preflightTransfer(request: TransferRequest): Promise<PreflightReport> {
  return invoke<PreflightReport>("preflight_transfer", { request });
}

export async function executeTransfer(
  request: TransferRequest,
  onProgress: (p: TransferProgress) => void
): Promise<TransferOutcome> {
  const channel = new Channel<TransferProgress>();
  channel.onmessage = onProgress;
  return invoke<TransferOutcome>("execute_transfer", { request, onProgress: channel });
}

export async function pauseTransfer(paused: boolean): Promise<void> {
  return invoke("pause_transfer", { paused });
}

export async function cancelTransfer(): Promise<void> {
  return invoke("cancel_transfer");
}

export async function getTransferJournal(limit = 50): Promise<JournalEntry[]> {
  return invoke<JournalEntry[]>("get_transfer_journal", { limit });
}

export async function undoTransfer(
  jobId: string,
  onProgress: (p: TransferProgress) => void
): Promise<TransferOutcome> {
  const channel = new Channel<TransferProgress>();
  channel.onmessage = onProgress;
  return invoke<TransferOutcome>("undo_transfer", { jobId, onProgress: channel });
}

export async function revealInFileManager(path: string): Promise<void> {
  return invoke("reveal_in_file_manager", { path });
}
