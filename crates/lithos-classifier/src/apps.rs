use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppCategory {
    InstalledApp,
    GameLibrary,
    VirtualDisk,
    DevCache,
    AiModelCache,
    AppDataResidual,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPathFootprint {
    pub label: String,
    pub path: String,
    pub allocated_bytes: u64,
    pub movable: bool,
    pub removable_cache: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppFootprint {
    pub id: String,
    pub name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub category: AppCategory,
    pub install_path: Option<String>,
    pub data_paths: Vec<AppPathFootprint>,
    pub total_allocated_bytes: u64,
    pub movable: bool,
    pub removable_cache: bool,
}

struct CandidateApp {
    id: String,
    name: String,
    publisher: Option<String>,
    version: Option<String>,
    category: AppCategory,
    install_path: Option<PathBuf>,
    paths: Vec<(String, PathBuf, bool, bool)>,
    movable: bool,
    removable_cache: bool,
}

pub fn scan_installed_apps(cancel: &AtomicBool) -> Vec<AppFootprint> {
    let mut candidates = Vec::new();
    let mut covered_paths: HashSet<String> = HashSet::new();

    collect_ecosystem_candidates(&mut candidates, &mut covered_paths);

    #[cfg(windows)]
    collect_windows_apps(&mut candidates, &mut covered_paths);

    #[cfg(target_os = "macos")]
    collect_macos_apps(&mut candidates, &mut covered_paths);

    #[cfg(target_os = "linux")]
    collect_linux_apps(&mut candidates, &mut covered_paths);

    let mut results: Vec<AppFootprint> = candidates
        .into_par_iter()
        .filter_map(|cand| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            let mut data_paths = Vec::new();
            let mut total = 0u64;
            for (label, path, movable, removable) in cand.paths {
                if !path.exists() {
                    continue;
                }
                let size = fast_path_size(&path, cancel);
                if size == 0 {
                    continue;
                }
                total = total.saturating_add(size);
                data_paths.push(AppPathFootprint {
                    label,
                    path: path.to_string_lossy().into_owned(),
                    allocated_bytes: size,
                    movable,
                    removable_cache: removable,
                });
            }
            if total < 1024 * 1024 {
                return None;
            }
            data_paths.sort_by_key(|a| std::cmp::Reverse(a.allocated_bytes));
            Some(AppFootprint {
                id: cand.id,
                name: cand.name,
                publisher: cand.publisher,
                version: cand.version,
                category: cand.category,
                install_path: cand.install_path.map(|p| p.to_string_lossy().into_owned()),
                data_paths,
                total_allocated_bytes: total,
                movable: cand.movable,
                removable_cache: cand.removable_cache,
            })
        })
        .collect();

    results.sort_by_key(|a| std::cmp::Reverse(a.total_allocated_bytes));
    results
}

fn norm_key(path: &Path) -> String {
    path.to_string_lossy()
        .trim_end_matches(['\\', '/'])
        .to_ascii_lowercase()
}

struct CandidateSpec {
    id: String,
    name: String,
    publisher: Option<String>,
    category: AppCategory,
    path: PathBuf,
    label: &'static str,
    movable: bool,
    removable_cache: bool,
}

fn add_candidate_if_exists(
    candidates: &mut Vec<CandidateApp>,
    covered: &mut HashSet<String>,
    spec: CandidateSpec,
) {
    if !spec.path.exists() {
        return;
    }
    let key = norm_key(&spec.path);
    if !covered.insert(key) {
        return;
    }
    candidates.push(CandidateApp {
        id: spec.id,
        name: spec.name,
        publisher: spec.publisher,
        version: None,
        category: spec.category,
        install_path: Some(spec.path.clone()),
        paths: vec![(
            spec.label.to_string(),
            spec.path,
            spec.movable,
            spec.removable_cache,
        )],
        movable: spec.movable,
        removable_cache: spec.removable_cache,
    });
}

fn collect_ecosystem_candidates(
    candidates: &mut Vec<CandidateApp>,
    covered: &mut HashSet<String>,
) {
    if let Some(home) = dirs::home_dir() {
        let home_specs = [
            CandidateSpec {
                id: "ai:ollama".into(),
                name: "Ollama (Modelos IA)".into(),
                publisher: Some("Ollama".into()),
                category: AppCategory::AiModelCache,
                path: home.join(".ollama").join("models"),
                label: "Modelos descargados",
                movable: true,
                removable_cache: true,
            },
            CandidateSpec {
                id: "ai:huggingface".into(),
                name: "Hugging Face Hub (Cache de modelos)".into(),
                publisher: Some("Hugging Face".into()),
                category: AppCategory::AiModelCache,
                path: home.join(".cache").join("huggingface"),
                label: "Cache de modelos y pesos",
                movable: true,
                removable_cache: true,
            },
            CandidateSpec {
                id: "dev:cargo".into(),
                name: "Rust Cargo (Registro y cache)".into(),
                publisher: Some("Rust".into()),
                category: AppCategory::DevCache,
                path: home.join(".cargo"),
                label: "Crates y binarios compilados",
                movable: false,
                removable_cache: true,
            },
            CandidateSpec {
                id: "dev:rustup".into(),
                name: "Rustup Toolchains".into(),
                publisher: Some("Rust".into()),
                category: AppCategory::DevCache,
                path: home.join(".rustup"),
                label: "Toolchains instalados",
                movable: false,
                removable_cache: false,
            },
            CandidateSpec {
                id: "dev:nuget".into(),
                name: "NuGet Packages".into(),
                publisher: Some(".NET".into()),
                category: AppCategory::DevCache,
                path: home.join(".nuget").join("packages"),
                label: "Cache de paquetes NuGet",
                movable: false,
                removable_cache: true,
            },
            CandidateSpec {
                id: "dev:gradle".into(),
                name: "Gradle Cache".into(),
                publisher: Some("Gradle".into()),
                category: AppCategory::DevCache,
                path: home.join(".gradle").join("caches"),
                label: "Dependencias y cache de compilacion",
                movable: false,
                removable_cache: true,
            },
            CandidateSpec {
                id: "dev:android".into(),
                name: "Android SDK / AVDs (.android)".into(),
                publisher: Some("Android".into()),
                category: AppCategory::VirtualDisk,
                path: home.join(".android").join("avd"),
                label: "Imagenes de emuladores AVD",
                movable: true,
                removable_cache: false,
            },
        ];
        for spec in home_specs {
            add_candidate_if_exists(candidates, covered, spec);
        }
    }

    if let Some(local_data) = dirs::data_local_dir() {
        let local_specs = [
            CandidateSpec {
                id: "dev:npm-cache".into(),
                name: "npm Cache".into(),
                publisher: Some("Node.js".into()),
                category: AppCategory::DevCache,
                path: local_data.join("npm-cache"),
                label: "Cache local de npm",
                movable: false,
                removable_cache: true,
            },
            CandidateSpec {
                id: "dev:pnpm-store".into(),
                name: "pnpm Store".into(),
                publisher: Some("pnpm".into()),
                category: AppCategory::DevCache,
                path: local_data.join("pnpm").join("store"),
                label: "Almacen global de paquetes",
                movable: false,
                removable_cache: true,
            },
            CandidateSpec {
                id: "dev:pip-cache".into(),
                name: "pip Cache".into(),
                publisher: Some("Python".into()),
                category: AppCategory::DevCache,
                path: local_data.join("pip").join("Cache"),
                label: "Paquetes descargados de pip",
                movable: false,
                removable_cache: true,
            },
            CandidateSpec {
                id: "dev:uv-cache".into(),
                name: "uv Python Cache".into(),
                publisher: Some("Astral uv".into()),
                category: AppCategory::DevCache,
                path: local_data.join("uv").join("cache"),
                label: "Cache de paquetes Python",
                movable: false,
                removable_cache: true,
            },
            CandidateSpec {
                id: "vm:docker".into(),
                name: "Docker Desktop (Discos virtuales)".into(),
                publisher: Some("Docker".into()),
                category: AppCategory::VirtualDisk,
                path: local_data.join("Docker"),
                label: "Imagenes y volumenes virtuales",
                movable: false,
                removable_cache: false,
            },
        ];
        for spec in local_specs {
            add_candidate_if_exists(candidates, covered, spec);
        }
    }
}

#[cfg(windows)]
fn collect_windows_apps(candidates: &mut Vec<CandidateApp>, covered: &mut HashSet<String>) {
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};

    let uninstall_roots = [
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
        (
            HKEY_CURRENT_USER,
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
        ),
    ];

    let blocked_install_roots = [
        "c:\\",
        "c:\\windows",
        "c:\\program files",
        "c:\\program files (x86)",
        "c:\\programdata",
    ];

    for (hive, subkey) in uninstall_roots {
        let Ok(root_key) = RegKey::predef(hive).open_subkey_with_flags(subkey, KEY_READ) else {
            continue;
        };

        for name_res in root_key.enum_keys() {
            let Ok(key_name) = name_res else {
                continue;
            };
            let Ok(app_key) = root_key.open_subkey_with_flags(&key_name, KEY_READ) else {
                continue;
            };

            let display_name: String = app_key.get_value("DisplayName").unwrap_or_default();
            if display_name.trim().is_empty() {
                continue;
            }
            let install_loc: String = app_key.get_value("InstallLocation").unwrap_or_default();
            let clean_loc = install_loc.trim().trim_matches('"');
            if clean_loc.is_empty() {
                continue;
            }
            let path = PathBuf::from(clean_loc);
            if !path.is_dir() {
                continue;
            }
            let key = norm_key(&path);
            if blocked_install_roots.contains(&key.as_str()) {
                continue;
            }
            if !covered.insert(key) {
                continue;
            }

            let publisher: Option<String> = app_key
                .get_value::<String, _>("Publisher")
                .ok()
                .filter(|s| !s.trim().is_empty());
            let version: Option<String> = app_key
                .get_value::<String, _>("DisplayVersion")
                .ok()
                .filter(|s| !s.trim().is_empty());

            candidates.push(CandidateApp {
                id: format!("reg:{key_name}"),
                name: display_name,
                publisher,
                version,
                category: AppCategory::InstalledApp,
                install_path: Some(path.clone()),
                paths: vec![("Directorio de instalacion".into(), path, false, false)],
                movable: false,
                removable_cache: false,
            });
        }
    }

    // Detect WSL2 virtual disks inside LocalState/ext4.vhdx
    if let Some(local_data) = dirs::data_local_dir() {
        let pkgs = local_data.join("Packages");
        if let Ok(rd) = std::fs::read_dir(&pkgs) {
            for entry in rd.flatten() {
                let vhdx = entry.path().join("LocalState").join("ext4.vhdx");
                if vhdx.is_file() {
                    let pkg_name = entry.file_name().to_string_lossy().into_owned();
                    add_candidate_if_exists(
                        candidates,
                        covered,
                        CandidateSpec {
                            id: format!("wsl:{pkg_name}"),
                            name: format!("WSL2 Disco virtual ({pkg_name})"),
                            publisher: Some("Microsoft WSL".into()),
                            category: AppCategory::VirtualDisk,
                            path: vhdx,
                            label: "Disco virtual ext4.vhdx",
                            movable: false,
                            removable_cache: false,
                        },
                    );
                }
            }
        }

        // Heavy AppData\Local subdirectories not already claimed
        if let Ok(rd) = std::fs::read_dir(&local_data) {
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let fname = entry.file_name().to_string_lossy().into_owned();
                if matches!(
                    fname.as_str(),
                    "Temp" | "Microsoft" | "Packages" | "Programs" | "D3DSCache"
                ) {
                    continue;
                }
                add_candidate_if_exists(
                    candidates,
                    covered,
                    CandidateSpec {
                        id: format!("appdata_local:{fname}"),
                        name: format!("{fname} (AppData Local)"),
                        publisher: None,
                        category: AppCategory::AppDataResidual,
                        path: p,
                        label: "Datos locales de aplicacion",
                        movable: true,
                        removable_cache: false,
                    },
                );
            }
        }
    }

    // Steam libraries
    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
        let steam_common = PathBuf::from(&pf86)
            .join("Steam")
            .join("steamapps")
            .join("common");
        scan_game_subdirs(candidates, covered, &steam_common, "Steam");

        let vdf = PathBuf::from(&pf86)
            .join("Steam")
            .join("steamapps")
            .join("libraryfolders.vdf");
        if let Ok(text) = std::fs::read_to_string(vdf) {
            for line in text.lines() {
                let trimmed = line.trim();
                if let Some(rest) = trimmed.strip_prefix("\"path\"") {
                    let val = rest.trim().trim_matches('"').replace("\\\\", "\\");
                    if !val.is_empty() {
                        let lib_common = PathBuf::from(val).join("steamapps").join("common");
                        scan_game_subdirs(candidates, covered, &lib_common, "Steam");
                    }
                }
            }
        }
    }

    if let Ok(pf) = std::env::var("ProgramFiles") {
        let epic = PathBuf::from(pf).join("Epic Games");
        scan_game_subdirs(candidates, covered, &epic, "Epic Games");
    }
}

#[cfg(windows)]
fn scan_game_subdirs(
    candidates: &mut Vec<CandidateApp>,
    covered: &mut HashSet<String>,
    root: &Path,
    launcher: &str,
) {
    let Ok(rd) = std::fs::read_dir(root) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        add_candidate_if_exists(
            candidates,
            covered,
            CandidateSpec {
                id: format!("game:{launcher}:{name}"),
                name,
                publisher: Some(launcher.into()),
                category: AppCategory::GameLibrary,
                path: p,
                label: "Archivos del juego",
                movable: true,
                removable_cache: false,
            },
        );
    }
}

#[cfg(target_os = "macos")]
fn collect_macos_apps(candidates: &mut Vec<CandidateApp>, covered: &mut HashSet<String>) {
    if let Ok(rd) = std::fs::read_dir("/Applications") {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("app") {
                let name = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                add_candidate_if_exists(
                    candidates,
                    covered,
                    CandidateSpec {
                        id: format!("macos:{name}"),
                        name,
                        publisher: None,
                        category: AppCategory::InstalledApp,
                        path: p,
                        label: "Paquete .app",
                        movable: true,
                        removable_cache: false,
                    },
                );
            }
        }
    }
    if let Some(home) = dirs::home_dir() {
        let app_sup = home.join("Library").join("Application Support");
        if let Ok(rd) = std::fs::read_dir(&app_sup) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    add_candidate_if_exists(
                        candidates,
                        covered,
                        CandidateSpec {
                            id: format!("macos_sup:{name}"),
                            name: format!("{name} (Application Support)"),
                            publisher: None,
                            category: AppCategory::AppDataResidual,
                            path: p,
                            label: "Datos de soporte",
                            movable: true,
                            removable_cache: false,
                        },
                    );
                }
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn collect_linux_apps(candidates: &mut Vec<CandidateApp>, covered: &mut HashSet<String>) {
    if let Some(home) = dirs::home_dir() {
        let flatpak = home.join(".var").join("app");
        if let Ok(rd) = std::fs::read_dir(&flatpak) {
            for entry in rd.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    let name = entry.file_name().to_string_lossy().into_owned();
                    add_candidate_if_exists(
                        candidates,
                        covered,
                        CandidateSpec {
                            id: format!("flatpak:{name}"),
                            name,
                            publisher: Some("Flatpak".into()),
                            category: AppCategory::InstalledApp,
                            path: p,
                            label: "Datos de Flatpak",
                            movable: false,
                            removable_cache: false,
                        },
                    );
                }
            }
        }
    }
    if let Some(cache) = dirs::cache_dir()
        && let Ok(rd) = std::fs::read_dir(&cache)
    {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let name = entry.file_name().to_string_lossy().into_owned();
                add_candidate_if_exists(
                    candidates,
                    covered,
                    CandidateSpec {
                        id: format!("linux_cache:{name}"),
                        name: format!("{name} (.cache)"),
                        publisher: None,
                        category: AppCategory::DevCache,
                        path: p,
                        label: "Cache de usuario",
                        movable: false,
                        removable_cache: true,
                    },
                );
            }
        }
    }
}

fn fast_path_size(root: &Path, cancel: &AtomicBool) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(root) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }

    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(m) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            let ft = m.file_type();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(p);
            } else {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}
