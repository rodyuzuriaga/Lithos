import { useCallback, useEffect, useRef, useState } from "react";
import {
  cancelDuplicates,
  cancelScan,
  cancelTransfer,
  executeTransfer,
  findDuplicates,
  getDirectoryPage,
  getHiddenAudit,
  getTransferJournal,
  getTreemap,
  getVolumesAndTargets,
  pauseTransfer,
  pickFolder,
  preflightTransfer,
  revealInFileManager,
  scanInstalledApps,
  startScan,
  undoTransfer,
} from "./api/lithos";
import { AppsView } from "./components/AppsView";
import { CommandPalette } from "./components/CommandPalette";
import { DuplicatesView } from "./components/DuplicatesView";
import { ExplorerView } from "./components/ExplorerView";
import { HiddenAuditView } from "./components/HiddenAuditView";
import { JournalView } from "./components/JournalView";
import { ShortcutsModal } from "./components/ShortcutsModal";
import { Sidebar } from "./components/Sidebar";
import { StagingDrawer } from "./components/StagingDrawer";
import { StatusBar } from "./components/StatusBar";
import { TitleBar } from "./components/TitleBar";
import { VolumesView } from "./components/VolumesView";
import type {
  AppFootprint,
  CollisionPolicy,
  DirectoryPage,
  DuplicateGroup,
  DuplicateProgress,
  FilterKind,
  HiddenAuditReport,
  JournalEntry,
  NavPage,
  PreflightReport,
  QuickTarget,
  ScanOptions,
  ScanProgress,
  ScanSummary,
  SortField,
  StagedItem,
  TransferMode,
  TransferProgress,
  TreemapItem,
  VolumeInfo,
} from "./types/lithos";

interface NavEntry {
  page: NavPage;
  nodeId: number;
}

export function App() {
  const [navHistory, setNavHistory] = useState<NavEntry[]>([{ page: "volumes", nodeId: 0 }]);
  const [navIndex, setNavIndex] = useState(0);

  const [currentPage, setCurrentPage] = useState<NavPage>("volumes");
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);

  const [volumes, setVolumes] = useState<VolumeInfo[]>([]);
  const [targets, setTargets] = useState<QuickTarget[]>([]);
  const [volumesLoading, setVolumesLoading] = useState(false);

  const [scanOptions, setScanOptions] = useState<ScanOptions>({
    dedupe_hardlinks: true,
    stay_on_filesystem: true,
    skip_virtual_fs: true,
  });
  const [scanPathLabel, setScanPathLabel] = useState<string | null>(null);
  const [scanning, setScanning] = useState(false);
  const [scanProgress, setScanProgress] = useState<ScanProgress | null>(null);
  const [scanSummary, setScanSummary] = useState<ScanSummary | null>(null);

  const [currentNodeId, setCurrentNodeId] = useState<number>(0);
  const [sortField, setSortField] = useState<SortField>("allocated_size");
  const [sortDesc, setSortDesc] = useState(true);
  const [filterKind, setFilterKind] = useState<FilterKind>("all");
  const [dirPage, setDirPage] = useState<DirectoryPage | null>(null);
  const [treemapItems, setTreemapItems] = useState<TreemapItem[]>([]);
  const [hiddenAudit, setHiddenAudit] = useState<HiddenAuditReport | null>(null);

  const [apps, setApps] = useState<AppFootprint[]>([]);
  const [appsLoading, setAppsLoading] = useState(false);

  const [dupRunning, setDupRunning] = useState(false);
  const [dupProgress, setDupProgress] = useState<DuplicateProgress | null>(null);
  const [dupGroups, setDupGroups] = useState<DuplicateGroup[]>([]);

  const [staged, setStaged] = useState<StagedItem[]>([]);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [destinationDir, setDestinationDir] = useState("");
  const [transferMode, setTransferMode] = useState<TransferMode>("move");
  const [collisionPolicy, setCollisionPolicy] = useState<CollisionPolicy>("rename");
  const [verifyChecksum, setVerifyChecksum] = useState(true);
  const [preflight, setPreflight] = useState<PreflightReport | null>(null);
  const [preflightLoading, setPreflightLoading] = useState(false);
  const [transferRunning, setTransferRunning] = useState(false);
  const [transferPaused, setTransferPaused] = useState(false);
  const [transferProgress, setTransferProgress] = useState<TransferProgress | null>(null);

  const [journal, setJournal] = useState<JournalEntry[]>([]);
  const [journalLoading, setJournalLoading] = useState(false);

  const [paletteOpen, setPaletteOpen] = useState(false);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [hoveredPath, setHoveredPath] = useState<string | null>(null);
  const [errorBanner, setErrorBanner] = useState<string | null>(null);

  const statusTimerRef = useRef<number | null>(null);
  const flashStatus = useCallback((msg: string) => {
    setStatusMessage(msg);
    if (statusTimerRef.current !== null) {
      window.clearTimeout(statusTimerRef.current);
    }
    statusTimerRef.current = window.setTimeout(() => setStatusMessage(null), 2600);
  }, []);

  const loadVolumes = useCallback(async () => {
    setVolumesLoading(true);
    try {
      const data = await getVolumesAndTargets();
      setVolumes(data.volumes);
      setTargets(data.targets);
    } catch (e) {
      setErrorBanner(String(e));
    } finally {
      setVolumesLoading(false);
    }
  }, []);

  const loadJournal = useCallback(async () => {
    setJournalLoading(true);
    try {
      const entries = await getTransferJournal(60);
      setJournal(entries);
    } catch (e) {
      setErrorBanner(String(e));
    } finally {
      setJournalLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadVolumes();
    void loadJournal();
  }, [loadVolumes, loadJournal]);

  const loadExplorerNode = useCallback(
    async (nodeId: number, sort: SortField, desc: boolean, filter: FilterKind) => {
      try {
        const [page, tm] = await Promise.all([
          getDirectoryPage({ nodeId, sort, desc, filter, offset: 0, limit: 20000 }),
          getTreemap(nodeId, 48),
        ]);
        setCurrentNodeId(nodeId);
        setDirPage(page);
        setTreemapItems(tm);
      } catch (e) {
        setErrorBanner(String(e));
      }
    },
    []
  );

  const pushHistory = useCallback(
    (page: NavPage, nodeId: number) => {
      setNavHistory((prev) => {
        const current = prev[navIndex];
        if (current && current.page === page && current.nodeId === nodeId) {
          return prev;
        }
        const truncated = prev.slice(0, navIndex + 1);
        const next = [...truncated, { page, nodeId }];
        if (next.length > 100) next.shift();
        setNavIndex(next.length - 1);
        return next;
      });
    },
    [navIndex]
  );

  const applyNavEntry = useCallback(
    (entry: NavEntry) => {
      setCurrentPage(entry.page);
      if (entry.page === "explorer" && scanSummary) {
        void loadExplorerNode(entry.nodeId, sortField, sortDesc, filterKind);
      }
    },
    [scanSummary, loadExplorerNode, sortField, sortDesc, filterKind]
  );

  const canGoBack = navIndex > 0;
  const canGoForward = navIndex < navHistory.length - 1;
  const canGoUp =
    currentPage === "explorer" &&
    dirPage !== null &&
    dirPage.current.parent_id !== null;

  const goBack = useCallback(() => {
    if (navIndex <= 0) return;
    const nextIdx = navIndex - 1;
    const entry = navHistory[nextIdx];
    setNavIndex(nextIdx);
    applyNavEntry(entry);
  }, [navIndex, navHistory, applyNavEntry]);

  const goForward = useCallback(() => {
    if (navIndex >= navHistory.length - 1) return;
    const nextIdx = navIndex + 1;
    const entry = navHistory[nextIdx];
    setNavIndex(nextIdx);
    applyNavEntry(entry);
  }, [navIndex, navHistory, applyNavEntry]);

  const navigatePage = useCallback(
    (page: NavPage) => {
      if (
        (page === "explorer" || page === "hidden_audit" || page === "duplicates") &&
        !scanSummary &&
        !scanning
      ) {
        return;
      }
      setCurrentPage(page);
      const nodeForPage = page === "explorer" ? currentNodeId : 0;
      pushHistory(page, nodeForPage);
    },
    [scanSummary, scanning, currentNodeId, pushHistory]
  );

  const handleNavigateNode = useCallback(
    (nodeId: number) => {
      setCurrentPage("explorer");
      pushHistory("explorer", nodeId);
      void loadExplorerNode(nodeId, sortField, sortDesc, filterKind);
    },
    [pushHistory, loadExplorerNode, sortField, sortDesc, filterKind]
  );

  const goUp = useCallback(() => {
    if (currentPage === "explorer" && dirPage && dirPage.current.parent_id !== null) {
      handleNavigateNode(dirPage.current.parent_id);
    }
  }, [currentPage, dirPage, handleNavigateNode]);

  const handleScanPath = useCallback(
    async (path: string) => {
      setErrorBanner(null);
      setScanPathLabel(path);
      setScanning(true);
      setScanProgress(null);
      setDupGroups([]);
      try {
        const summary = await startScan(path, scanOptions, (p) => {
          setScanProgress(p);
        });
        setScanSummary(summary);
        setSortField("allocated_size");
        setSortDesc(true);
        setFilterKind("all");
        await loadExplorerNode(0, "allocated_size", true, "all");
        const audit = await getHiddenAudit(0, 40);
        setHiddenAudit(audit);
        setCurrentPage("explorer");
        pushHistory("explorer", 0);
        flashStatus(`Escaneo completado: ${summary.root_path}`);
      } catch (e) {
        const msg = String(e);
        if (!msg.toLowerCase().includes("cancelado")) {
          setErrorBanner(msg);
        }
      } finally {
        setScanning(false);
      }
    },
    [scanOptions, loadExplorerNode, pushHistory, flashStatus]
  );

  const globalActionsRef = useRef({
    goBack,
    goForward,
    goUp,
    navigatePage,
    rescan: () => {
      if (scanSummary && !scanning) void handleScanPath(scanSummary.root_path);
      else void loadVolumes();
    },
    hasScan: Boolean(scanSummary),
    paletteOpen,
    shortcutsOpen,
  });

  globalActionsRef.current = {
    goBack,
    goForward,
    goUp,
    navigatePage,
    rescan: () => {
      if (scanSummary && !scanning) void handleScanPath(scanSummary.root_path);
      else void loadVolumes();
    },
    hasScan: Boolean(scanSummary),
    paletteOpen,
    shortcutsOpen,
  };

  useEffect(() => {
    const onMouseDown = (e: MouseEvent) => {
      if (e.button === 3 || e.button === 4) {
        e.preventDefault();
        e.stopPropagation();
      }
    };
    const onMouseUp = (e: MouseEvent) => {
      if (e.button === 3) {
        e.preventDefault();
        e.stopPropagation();
        globalActionsRef.current.goBack();
      } else if (e.button === 4) {
        e.preventDefault();
        e.stopPropagation();
        globalActionsRef.current.goForward();
      }
    };
    const onAuxClick = (e: MouseEvent) => {
      if (e.button === 3 || e.button === 4) {
        e.preventDefault();
        e.stopPropagation();
      }
    };
    const onContextMenu = (e: MouseEvent) => {
      const el = e.target as HTMLElement | null;
      if (
        el &&
        (el.tagName === "INPUT" ||
          el.tagName === "TEXTAREA" ||
          el.closest(".selectable-text"))
      ) {
        return;
      }
      e.preventDefault();
    };
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const inInput =
        target?.tagName === "INPUT" ||
        target?.tagName === "TEXTAREA" ||
        target?.tagName === "SELECT";

      if (e.altKey && e.key === "ArrowLeft") {
        e.preventDefault();
        globalActionsRef.current.goBack();
        return;
      }
      if (e.altKey && e.key === "ArrowRight") {
        e.preventDefault();
        globalActionsRef.current.goForward();
        return;
      }
      if (e.altKey && e.key === "ArrowUp") {
        e.preventDefault();
        globalActionsRef.current.goUp();
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        if (globalActionsRef.current.hasScan) {
          e.preventDefault();
          setPaletteOpen((v) => !v);
        }
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setSidebarCollapsed((v) => !v);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "j") {
        e.preventDefault();
        setDrawerOpen((v) => !v);
        return;
      }
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r") {
        e.preventDefault();
        globalActionsRef.current.rescan();
        return;
      }
      if (e.key === "F5") {
        e.preventDefault();
        globalActionsRef.current.rescan();
        return;
      }
      if (((e.ctrlKey || e.metaKey) && e.key === "/") || (!inInput && e.key === "?")) {
        e.preventDefault();
        setShortcutsOpen((v) => !v);
        return;
      }
      if (e.key === "Escape") {
        if (globalActionsRef.current.paletteOpen) setPaletteOpen(false);
        if (globalActionsRef.current.shortcutsOpen) setShortcutsOpen(false);
        return;
      }
      if (e.ctrlKey || e.metaKey) {
        const map: Record<string, NavPage> = {
          "1": "volumes",
          "2": "explorer",
          "3": "hidden_audit",
          "4": "apps",
          "5": "duplicates",
          "6": "journal",
        };
        const targetPage = map[e.key];
        if (targetPage) {
          e.preventDefault();
          globalActionsRef.current.navigatePage(targetPage);
        }
      }
    };

    window.addEventListener("mousedown", onMouseDown, true);
    window.addEventListener("mouseup", onMouseUp, true);
    window.addEventListener("auxclick", onAuxClick, true);
    window.addEventListener("contextmenu", onContextMenu);
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("mousedown", onMouseDown, true);
      window.removeEventListener("mouseup", onMouseUp, true);
      window.removeEventListener("auxclick", onAuxClick, true);
      window.removeEventListener("contextmenu", onContextMenu);
      window.removeEventListener("keydown", onKeyDown);
    };
  }, []);

  const handlePickFolderToScan = async () => {
    const selected = await pickFolder("Seleccionar carpeta para analizar");
    if (selected) {
      await handleScanPath(selected);
    }
  };

  const handleChangeSort = (field: SortField) => {
    const nextDesc = field === sortField ? !sortDesc : field !== "name";
    setSortField(field);
    setSortDesc(nextDesc);
    void loadExplorerNode(currentNodeId, field, nextDesc, filterKind);
  };

  const handleChangeFilter = (nextFilter: FilterKind) => {
    setFilterKind(nextFilter);
    void loadExplorerNode(currentNodeId, sortField, sortDesc, nextFilter);
  };

  const handleStageItems = useCallback(
    (incoming: StagedItem[], openForMove = false) => {
      setStaged((prev) => {
        const seen = new Set(prev.map((i) => i.path));
        const merged = [...prev];
        for (const item of incoming) {
          if (!seen.has(item.path)) {
            seen.add(item.path);
            merged.push(item);
          }
        }
        return merged;
      });
      if (openForMove) {
        setTransferMode("move");
      }
      setPreflight(null);
      setDrawerOpen(true);
      flashStatus(`${incoming.length} elemento(s) en el lote`);
    },
    [flashStatus]
  );

  const handleQuickTrash = useCallback((incoming: StagedItem[]) => {
    if (incoming.length === 0) return;
    setStaged(incoming);
    setTransferMode("trash");
    setDrawerOpen(true);
    setPreflight(null);
  }, []);

  const handleCopyPath = useCallback(
    (path: string) => {
      void navigator.clipboard.writeText(path);
      flashStatus(`Ruta copiada: ${path}`);
    },
    [flashStatus]
  );

  const buildTransferRequest = () => ({
    sources: staged.map((i) => i.path),
    destination_dir: destinationDir.trim() || null,
    mode: transferMode,
    collision: collisionPolicy,
    verify_checksum: verifyChecksum,
  });

  const handleRunPreflight = async () => {
    setPreflightLoading(true);
    setErrorBanner(null);
    try {
      const rep = await preflightTransfer(buildTransferRequest());
      setPreflight(rep);
    } catch (e) {
      setErrorBanner(String(e));
    } finally {
      setPreflightLoading(false);
    }
  };

  const handleExecuteTransfer = async () => {
    setTransferRunning(true);
    setTransferPaused(false);
    setTransferProgress(null);
    setErrorBanner(null);
    try {
      const outcome = await executeTransfer(buildTransferRequest(), (p) => {
        setTransferProgress(p);
      });
      await loadVolumes();
      await loadJournal();
      if (outcome.state === "completed") {
        setStaged([]);
        setPreflight(null);
        flashStatus("Operacion completada correctamente");
        if (scanSummary) {
          await handleScanPath(scanSummary.root_path);
        }
      }
    } catch (e) {
      setErrorBanner(String(e));
    } finally {
      setTransferRunning(false);
      setTransferPaused(false);
    }
  };

  const handleTogglePause = async () => {
    const next = !transferPaused;
    setTransferPaused(next);
    await pauseTransfer(next);
  };

  const handleUndoJob = async (jobId: string) => {
    setDrawerOpen(true);
    setTransferRunning(true);
    setErrorBanner(null);
    try {
      await undoTransfer(jobId, (p) => setTransferProgress(p));
      await loadVolumes();
      await loadJournal();
      flashStatus("Operacion revertida correctamente");
      if (scanSummary) {
        await handleScanPath(scanSummary.root_path);
      }
    } catch (e) {
      setErrorBanner(String(e));
    } finally {
      setTransferRunning(false);
    }
  };

  const handleScanApps = async () => {
    setAppsLoading(true);
    setErrorBanner(null);
    try {
      const list = await scanInstalledApps();
      setApps(list);
      flashStatus(`${list.length} aplicaciones y caches medidos`);
    } catch (e) {
      setErrorBanner(String(e));
    } finally {
      setAppsLoading(false);
    }
  };

  const handleStartDuplicates = async (minBytes: number) => {
    setDupRunning(true);
    setDupProgress(null);
    setErrorBanner(null);
    try {
      const groups = await findDuplicates(minBytes, (p) => setDupProgress(p));
      setDupGroups(groups);
      flashStatus(`${groups.length} grupos de duplicados encontrados`);
    } catch (e) {
      const msg = String(e);
      if (!msg.toLowerCase().includes("cancelada")) {
        setErrorBanner(msg);
      }
    } finally {
      setDupRunning(false);
    }
  };

  const stagedBytes = staged.reduce((s, i) => s + i.allocated_size, 0);

  return (
    <div className="h-screen w-screen flex flex-col lithos-backdrop text-[#eceef0] overflow-hidden">
      <TitleBar
        scanning={scanning}
        scanPathLabel={scanPathLabel}
        summary={scanSummary}
        scanOptions={scanOptions}
        onChangeScanOptions={setScanOptions}
        canGoBack={canGoBack}
        canGoForward={canGoForward}
        canGoUp={canGoUp}
        onGoBack={goBack}
        onGoForward={goForward}
        onGoUp={goUp}
        onRescan={() => {
          if (scanSummary) void handleScanPath(scanSummary.root_path);
        }}
        onOpenSearch={() => setPaletteOpen(true)}
        onOpenShortcuts={() => setShortcutsOpen(true)}
        stagedCount={staged.length}
        drawerOpen={drawerOpen}
        onToggleDrawer={() => setDrawerOpen((v) => !v)}
      />

      {errorBanner && (
        <div className="px-4 py-1.5 bg-[#ef4444]/15 border-b border-[#ef4444]/30 text-[12px] text-[#fca5a5] flex items-center justify-between gap-4 shrink-0">
          <span className="truncate">{errorBanner}</span>
          <button
            type="button"
            onClick={() => setErrorBanner(null)}
            className="text-[11px] underline shrink-0"
          >
            Cerrar
          </button>
        </div>
      )}

      <div className="flex-1 flex min-h-0 p-1.5 gap-1.5 overflow-hidden">
        <Sidebar
          currentPage={currentPage}
          onNavigate={navigatePage}
          collapsed={sidebarCollapsed}
          onToggleCollapse={() => setSidebarCollapsed((v) => !v)}
          hasScan={scanSummary !== null}
          scanning={scanning}
          stagedCount={staged.length}
          stagedBytes={stagedBytes}
          drawerOpen={drawerOpen}
          onToggleDrawer={() => setDrawerOpen((v) => !v)}
        />

        <main className="flex-1 min-w-0 h-full rounded-xl glass-panel overflow-hidden">
          {currentPage === "volumes" && (
            <VolumesView
              volumes={volumes}
              targets={targets}
              loading={volumesLoading}
              scanning={scanning}
              scanProgress={scanProgress}
              onRefresh={() => void loadVolumes()}
              onScanPath={(p) => void handleScanPath(p)}
              onCancelScan={() => void cancelScan()}
              onPickFolder={() => void handlePickFolderToScan()}
            />
          )}

          {currentPage === "explorer" && (
            <ExplorerView
              page={dirPage}
              treemapItems={treemapItems}
              sort={sortField}
              desc={sortDesc}
              filter={filterKind}
              onNavigateNode={handleNavigateNode}
              onChangeSort={handleChangeSort}
              onChangeFilter={handleChangeFilter}
              onStageItems={handleStageItems}
              onQuickTrash={handleQuickTrash}
              onRevealPath={(p) => void revealInFileManager(p)}
              onCopyPath={handleCopyPath}
              onHoverPath={setHoveredPath}
            />
          )}

          {currentPage === "hidden_audit" && (
            <HiddenAuditView
              report={hiddenAudit}
              onInspectInExplorer={handleNavigateNode}
              onStageItems={handleStageItems}
              onQuickTrash={handleQuickTrash}
              onRevealPath={(p) => void revealInFileManager(p)}
            />
          )}

          {currentPage === "apps" && (
            <AppsView
              apps={apps}
              loading={appsLoading}
              onScanApps={() => void handleScanApps()}
              onStageItems={handleStageItems}
              onQuickTrash={handleQuickTrash}
              onRevealPath={(p) => void revealInFileManager(p)}
            />
          )}

          {currentPage === "duplicates" && (
            <DuplicatesView
              hasScan={scanSummary !== null}
              running={dupRunning}
              progress={dupProgress}
              groups={dupGroups}
              onStart={(m) => void handleStartDuplicates(m)}
              onCancel={() => void cancelDuplicates()}
              onStageItems={handleStageItems}
              onQuickTrash={handleQuickTrash}
              onRevealPath={(p) => void revealInFileManager(p)}
            />
          )}

          {currentPage === "journal" && (
            <JournalView
              entries={journal}
              loading={journalLoading}
              onRefresh={() => void loadJournal()}
              onUndo={(id) => void handleUndoJob(id)}
            />
          )}
        </main>

        <StagingDrawer
          open={drawerOpen}
          onClose={() => setDrawerOpen(false)}
          items={staged}
          volumes={volumes}
          onRemoveItem={(p) => {
            setStaged((prev) => prev.filter((i) => i.path !== p));
            setPreflight(null);
          }}
          onClear={() => {
            setStaged([]);
            setPreflight(null);
          }}
          destinationDir={destinationDir}
          onChangeDestination={(d) => {
            setDestinationDir(d);
            setPreflight(null);
          }}
          onPickDestination={async () => {
            const p = await pickFolder("Seleccionar destino de transferencia");
            if (p) {
              setDestinationDir(p);
              setPreflight(null);
            }
          }}
          mode={transferMode}
          onChangeMode={(m) => {
            setTransferMode(m);
            setPreflight(null);
          }}
          collision={collisionPolicy}
          onChangeCollision={(c) => {
            setCollisionPolicy(c);
            setPreflight(null);
          }}
          verifyChecksum={verifyChecksum}
          onChangeVerifyChecksum={setVerifyChecksum}
          preflight={preflight}
          preflightLoading={preflightLoading}
          onRunPreflight={() => void handleRunPreflight()}
          running={transferRunning}
          paused={transferPaused}
          progress={transferProgress}
          onExecute={() => void handleExecuteTransfer()}
          onTogglePause={() => void handleTogglePause()}
          onCancelTransfer={() => void cancelTransfer()}
        />
      </div>

      <StatusBar
        statusMessage={statusMessage}
        hoveredPath={hoveredPath}
        scanning={scanning}
        scanProgress={scanProgress}
        onCancelScan={() => void cancelScan()}
        summary={scanSummary}
        stagedCount={staged.length}
        stagedBytes={stagedBytes}
      />

      <CommandPalette
        open={paletteOpen}
        onClose={() => setPaletteOpen(false)}
        onJumpToNode={handleNavigateNode}
      />

      <ShortcutsModal
        open={shortcutsOpen}
        onClose={() => setShortcutsOpen(false)}
      />
    </div>
  );
}

export default App;
