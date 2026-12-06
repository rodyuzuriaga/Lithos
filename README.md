<p align="center">
    <a href="https://github.com/rodyuzuriaga/Lithos" target="_blank">
        <img width="88" src="./Lithos.svg" alt="Lithos Logo">
    </a>
</p>

<h1 align="center">Lithos</h1>

<p align="center">
    Storage forensics, true physical byte accounting, hidden footprint attribution, and verified cross volume migration built in Rust and Tauri.
</p>

<p align="center">
    <a href="https://github.com/rodyuzuriaga/Lithos/releases"><img src="https://img.shields.io/github/v/release/rodyuzuriaga/Lithos?color=0066ff&include_prereleases&label=release&style=flat-square" alt="Release"></a>
    &nbsp;
    <a href="https://www.rust-lang.org"><img src="https://img.shields.io/badge/rust-2024%20edition-dca282?style=flat-square" alt="Rust"></a>
    &nbsp;
    <a href="https://v2.tauri.app"><img src="https://img.shields.io/badge/tauri-v2-47b3d9?style=flat-square" alt="Tauri v2"></a>
    &nbsp;
    <a href="https://github.com/rodyuzuriaga/Lithos/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/rodyuzuriaga/Lithos/ci.yml?branch=main&style=flat-square&label=ci" alt="CI Status"></a>
    &nbsp;
    <a href="./LICENSE"><img src="https://img.shields.io/badge/license-MIT-8effb4?style=flat-square" alt="MIT License"></a>
</p>

<p align="center">
    <img src="./Banner.png" alt="Lithos Storage Architecture Banner" width="100%">
</p>

<br>

## Overview

Lithos is a systems engineering tool designed to explain where disk capacity physically resides and to relocate large directory trees safely between storage devices. Standard file managers often display logical stream sizes, miss hidden or sparse allocations, or fail silently mid transfer when moving tens of gigabytes across physical drives. Lithos separates physical allocation accounting from logical size, attributes hidden storage consumption to concrete directories and installed runtimes, and executes cross drive relocations under cryptographic verification.

## Core Capabilities

| Subsystem | How it Works |
| :--- | :--- |
| Physical Accounting | Queries allocated bytes on disk via Win32 compressed size and NTFS cluster alignment on Windows, and `st_blocks * 512` on Unix systems, exposing sparse files and actual storage consumption. |
| Hardlink Deduplication | Tracks unique filesystem identities by `(volume_serial, file_id)` on Windows and `(st_dev, st_ino)` on Unix so hardlinked artifacts such as WinSxS or package caches are counted once. |
| Hidden Footprint Audit | Surfaces hidden system folders, hidden attributes, virtual machine images, container layers, and dense nested hotspots whose collective children consume significant capacity. |
| Installed Software Discovery | Aggregates application footprints from Windows Uninstall registry hives, MSIX packages, WSL2 `ext4.vhdx` virtual disks, Steam libraries, and heavy `AppData` directories. |
| Incremental Duplicate Finder | Groups identical sizes first, filters by partial 64 KB BLAKE3 head and tail digests, and promotes matches only after full file BLAKE3 verification. |
| Transactional Migration | Runs preflight checks for free space, protected OS paths, file locks, and cyclic nesting before performing atomic same volume renames or staged BLAKE3 verified cross volume copies recorded in a JSONL rollback journal. |

## Architecture

Lithos is structured as a modular Rust workspace paired with a Tauri v2 desktop shell and a React TypeScript interface backed by flat arena memory layouts. Rather than allocating recursive heap trees for millions of inodes, the scanner writes nodes into a contiguous vector arena (`ArenaTree`) and performs iterative bottom up rollups to prevent stack exhaustion on deep paths.

```mermaid
flowchart TB
    UI["React 19 + TypeScript Interface<br/>Virtualized Explorer, Treemap, Operations Batch"]
    IPC["Tauri v2 Typed IPC Bridge (18 Commands)"]
    CORE["lithos-core<br/>ArenaTree & SearchIndex"]
    SCAN["lithos-scanner<br/>Rayon Walker & Hardlinks"]
    VOL["lithos-volumes<br/>Volume & Mount Telemetry"]
    CLASS["lithos-classifier<br/>Hidden Audit, Apps, BLAKE3"]
    XFER["lithos-transfer<br/>Preflight & Undo Journal"]

    UI --> IPC
    IPC --> CORE
    IPC --> SCAN
    IPC --> VOL
    IPC --> CLASS
    IPC --> XFER
```

| Crate | Responsibility |
| :--- | :--- |
| `crates/lithos-core` | Contiguous `ArenaTree` storage, iterative subtree rollups, normalized search index, hidden audit aggregation, and dense cluster detection. |
| `crates/lithos-volumes` | Physical volume enumeration, filesystem classification, free space telemetry, and mount point boundary inspection. |
| `crates/lithos-scanner` | Multi threaded Rayon traversal with OS metadata extraction, hardlink identity sets, and non blocking progress snapshots. |
| `crates/lithos-classifier` | Application footprint discovery, directory category heuristics, and two stage partial plus full BLAKE3 deduplication. |
| `crates/lithos-transfer` | Pre execution safety guards, Restart Manager lock detection, atomic staging, BLAKE3 verification, OS Trash integration, and undo journal. |
| `crates/lithos-setup` | Native Win32 dark bootstrapper installer (`LithosSetup.exe`) using WinHTTP streaming download, Start Menu shortcuts, and Uninstall registration. |

<details>
<summary>IPC Command Surface</summary>

| Command Group | Exposed Commands |
| :--- | :--- |
| Volume Discovery | `get_volumes_and_targets` |
| Parallel Scanning | `start_scan`, `cancel_scan` |
| Exploration & Search | `get_directory_page`, `get_treemap`, `get_hidden_audit`, `get_heavy_clusters`, `search_arena` |
| Attribution & Deduplication | `scan_installed_apps`, `find_duplicates`, `cancel_duplicates` |
| Verified Transfers & Shell | `preflight_transfer`, `execute_transfer`, `pause_transfer`, `cancel_transfer`, `get_transfer_journal`, `undo_transfer`, `reveal_in_file_manager` |

</details>

## Installation

### Windows Installer

Download `LithosSetup.exe` from the [GitHub Releases](https://github.com/rodyuzuriaga/Lithos/releases/latest) page and run it directly. The native installer fetches the latest verified Windows binary into `%LOCALAPPDATA%\Lithos`, registers Start Menu shortcuts, and adds an entry under Windows Installed Apps. You can also download the standalone portable `Lithos-windows-x64.exe` or `.msi` package from Releases.

### Linux and macOS

Prebuilt `.AppImage`, `.deb`, and macOS `.dmg` packages are published automatically on each tagged release under [Releases](https://github.com/rodyuzuriaga/Lithos/releases).

## Building from Source

Lithos targets Rust Edition 2024 and Node.js 20 or newer. On Windows, ensure the Visual Studio C++ build tools and WebView2 runtime are installed.

```bash
git clone https://github.com/rodyuzuriaga/Lithos.git
cd Lithos
npm --prefix ui ci
npm --prefix ui run build
cargo build --release --manifest-path src-tauri/Cargo.toml
```

To build the native Windows bootstrapper executable:

```bash
cargo build --release -p lithos-setup
```

## Verification & Navigation Shortcuts

| Shortcut or Input | Action |
| :--- | :--- |
| `Mouse 4` / `Alt + Left` | Navigate backward in directory history |
| `Mouse 5` / `Alt + Right` | Navigate forward in directory history |
| `Backspace` / `Alt + Up` | Ascend to parent directory |
| `Ctrl + K` | Open global arena search palette |
| `Ctrl + F` | Filter current directory listing |
| `Space` | Select or deselect focused item for migration |
| `Ctrl + X` | Stage selected items in Operations Batch |

## License

Lithos is distributed under the terms of the [MIT License](./LICENSE).
