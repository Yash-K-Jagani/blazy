use crate::catalog;
use crate::model::{InstalledPackage, ProviderId};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize)]
pub struct WhichMatch {
    pub path: String,
    pub active: bool,
    pub shadowed: bool,
    pub likely_provider: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct WhichReport {
    pub command: String,
    pub canonical_package: Option<String>,
    pub matches: Vec<WhichMatch>,
    pub has_shadowing: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateOwner {
    pub provider: ProviderId,
    pub id: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DuplicateGroup {
    pub canonical: String,
    pub owners: Vec<DuplicateOwner>,
    pub recommendation: String,
}

pub fn find_all_on_path(name: &str) -> Vec<String> {
    crate::providers::exec::find_all_executables(name)
}

pub fn infer_provider_from_path(path: &str) -> Option<&'static str> {
    let lower = path.to_ascii_lowercase().replace('/', "\\");
    if lower.contains("\\scoop\\") {
        Some("scoop")
    } else if lower.contains("\\.cargo\\bin\\") {
        Some("cargo")
    } else if lower.contains("\\uv\\") {
        Some("uv")
    } else if lower.contains("\\pnpm\\") {
        Some("pnpm")
    } else if lower.contains("\\nodejs\\") || lower.contains("\\npm\\") {
        Some("npm")
    } else if lower.contains("\\chocolatey\\") {
        Some("choco")
    } else if lower.contains("\\windowsapps\\") {
        Some("winget/msix")
    } else if lower.contains("\\python") && lower.contains("\\scripts\\") {
        Some("pip")
    } else if lower.contains("\\homebrew\\") || lower.contains("\\linuxbrew\\") {
        Some("brew")
    } else {
        None
    }
}

pub fn inspect_which(command: &str) -> WhichReport {
    let raw_paths = find_all_on_path(command);
    // Group by parent directory on Windows so `foo.exe` and `foo.cmd` in the same shim dir don't falsely look shadowed
    let mut seen_dirs = HashSet::new();
    let mut deduped = Vec::new();
    for p in raw_paths {
        let dir_key = PathBuf::from(&p)
            .parent()
            .map(|d| d.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_else(|| p.to_ascii_lowercase());
        if seen_dirs.insert(dir_key) {
            deduped.push(p);
        }
    }

    let has_shadowing = deduped.len() > 1;
    let matches = deduped
        .into_iter()
        .enumerate()
        .map(|(idx, path)| WhichMatch {
            likely_provider: infer_provider_from_path(&path).map(ToString::to_string),
            path,
            active: idx == 0,
            shadowed: idx > 0,
        })
        .collect();

    let canonical_package = catalog::lookup(command).map(|e| e.canonical.to_string());
    WhichReport {
        command: command.to_string(),
        canonical_package,
        matches,
        has_shadowing,
    }
}

pub fn find_duplicates(installed: &[InstalledPackage]) -> Vec<DuplicateGroup> {
    let mut grouped: BTreeMap<String, Vec<DuplicateOwner>> = BTreeMap::new();
    for pkg in installed {
        let catalog_hit = catalog::lookup(&pkg.name).or_else(|| catalog::lookup(&pkg.id));
        let key = if let Some(entry) = catalog_hit {
            entry.canonical.to_string()
        } else {
            let name_l = pkg.name.to_ascii_lowercase();
            // Avoid false-positive collisions between language libraries (e.g. `paint` gem) and OS/GUI apps (e.g. Windows Paint)
            match pkg.provider.category() {
                crate::model::ProviderCategory::Ruby
                | crate::model::ProviderCategory::Php
                | crate::model::ProviderCategory::Lua
                | crate::model::ProviderCategory::Dart => format!("{}:{name_l}", pkg.provider.as_str()),
                _ => name_l,
            }
        };
        let list = grouped.entry(key).or_default();
        if !list.iter().any(|o| o.provider == pkg.provider) {
            list.push(DuplicateOwner {
                provider: pkg.provider,
                id: pkg.id.clone(),
                version: pkg.version.clone(),
            });
        }
    }

    grouped
        .into_iter()
        .filter(|(_, owners)| owners.len() > 1)
        .map(|(canonical, owners)| {
            let providers: Vec<String> = owners
                .iter()
                .map(|o| format!("{}:{}", o.provider, o.id))
                .collect();
            DuplicateGroup {
                canonical: canonical.clone(),
                owners,
                recommendation: format!(
                    "Installed across multiple providers ({}). Consider removing duplicates with `blazy remove <provider>:<pkg>`.",
                    providers.join(", ")
                ),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_cross_provider_duplicates() {
        let installed = vec![
            InstalledPackage {
                provider: ProviderId::Scoop,
                id: "ripgrep".to_string(),
                name: "ripgrep".to_string(),
                version: Some("14.1.1".to_string()),
            },
            InstalledPackage {
                provider: ProviderId::Cargo,
                id: "ripgrep".to_string(),
                name: "ripgrep".to_string(),
                version: Some("14.1.0".to_string()),
            },
            InstalledPackage {
                provider: ProviderId::Uv,
                id: "ruff".to_string(),
                name: "ruff".to_string(),
                version: Some("0.9.0".to_string()),
            },
        ];

        let dups = find_duplicates(&installed);
        assert_eq!(dups.len(), 1);
        assert_eq!(dups[0].canonical, "ripgrep");
        assert_eq!(dups[0].owners.len(), 2);
    }

    #[test]
    fn suppresses_gem_vs_winget_false_positive() {
        let installed = vec![
            InstalledPackage {
                provider: ProviderId::Gem,
                id: "paint".to_string(),
                name: "paint".to_string(),
                version: Some("2.3.0".to_string()),
            },
            InstalledPackage {
                provider: ProviderId::Winget,
                id: "Microsoft.Paint".to_string(),
                name: "Paint".to_string(),
                version: Some("11.2402".to_string()),
            },
        ];
        let dups = find_duplicates(&installed);
        assert!(dups.is_empty());
    }

    #[test]
    fn infers_provider_paths() {
        assert_eq!(
            infer_provider_from_path(r"C:\Users\gamer\scoop\shims\rg.exe"),
            Some("scoop")
        );
        assert_eq!(
            infer_provider_from_path(r"C:\Users\gamer\.cargo\bin\cargo.exe"),
            Some("cargo")
        );
    }
}
