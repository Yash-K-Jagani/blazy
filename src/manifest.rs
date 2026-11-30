use crate::model::{ActionKind, InstalledPackage, PackageTarget, ProviderId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::str::FromStr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub packages: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncEntry {
    pub provider: ProviderId,
    pub target: String,
    pub action: ActionKind,
    pub already_installed: bool,
}

impl Manifest {
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read manifest {}: {e}", path.display()))?;
        toml::from_str::<Manifest>(&raw)
            .map_err(|e| format!("failed to parse manifest {}: {e}", path.display()))
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let rendered = toml::to_string_pretty(self)
            .map_err(|e| format!("failed to serialize manifest: {e}"))?;
        std::fs::write(path, rendered)
            .map_err(|e| format!("failed to write manifest {}: {e}", path.display()))
    }

    pub fn from_installed(installed: &[InstalledPackage]) -> Self {
        Self::from_installed_with_pin(installed, false)
    }

    pub fn from_installed_with_pin(installed: &[InstalledPackage], pin: bool) -> Self {
        let mut packages: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for pkg in installed {
            let entry = if pin {
                match &pkg.version {
                    Some(v) if !v.trim().is_empty() => format!("{}@{v}", pkg.id),
                    _ => pkg.id.clone(),
                }
            } else {
                pkg.id.clone()
            };
            packages
                .entry(pkg.provider.as_str().to_string())
                .or_default()
                .push(entry);
        }
        for list in packages.values_mut() {
            list.sort();
            list.dedup();
        }
        Self { packages }
    }

    pub fn diff_against_installed(
        &self,
        installed: &[InstalledPackage],
    ) -> Result<Vec<SyncEntry>, String> {
        let mut installed_set: HashSet<(ProviderId, String)> = HashSet::new();
        for pkg in installed {
            installed_set.insert((pkg.provider, pkg.id.to_ascii_lowercase()));
            installed_set.insert((pkg.provider, pkg.name.to_ascii_lowercase()));
        }

        let mut entries = Vec::new();
        for (provider_key, specs) in &self.packages {
            let provider = ProviderId::from_str(provider_key)?;
            for spec in specs {
                let parsed = PackageTarget::parse(spec)?;
                let already_installed =
                    installed_set.contains(&(provider, parsed.name.to_ascii_lowercase()));
                entries.push(SyncEntry {
                    provider,
                    target: spec.clone(),
                    action: ActionKind::Add,
                    already_installed,
                });
            }
        }
        Ok(entries)
    }

    pub fn starter() -> Self {
        let mut packages = BTreeMap::new();
        packages.insert("scoop".to_string(), vec!["ripgrep".to_string(), "fd".to_string()]);
        packages.insert("uv".to_string(), vec!["ruff".to_string()]);
        Self { packages }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manifest_and_computes_diff() {
        let toml_str = r#"
[packages]
scoop = ["ripgrep", "fd@10.2.0"]
uv = ["ruff"]
"#;
        let manifest: Manifest = toml::from_str(toml_str).unwrap();
        let installed = vec![InstalledPackage {
            provider: ProviderId::Scoop,
            id: "ripgrep".to_string(),
            name: "ripgrep".to_string(),
            version: Some("14.1.1".to_string()),
        }];

        let diff = manifest.diff_against_installed(&installed).unwrap();
        assert_eq!(diff.len(), 3);
        assert!(diff.iter().any(|d| d.target == "ripgrep" && d.already_installed));
        assert!(diff.iter().any(|d| d.target == "fd@10.2.0" && !d.already_installed));
        assert!(diff.iter().any(|d| d.target == "ruff" && !d.already_installed));
    }

    #[test]
    fn builds_manifest_from_installed() {
        let installed = vec![
            InstalledPackage {
                provider: ProviderId::Uv,
                id: "ruff".to_string(),
                name: "ruff".to_string(),
                version: Some("0.9.0".to_string()),
            },
            InstalledPackage {
                provider: ProviderId::Scoop,
                id: "git".to_string(),
                name: "git".to_string(),
                version: None,
            },
        ];
        let m = Manifest::from_installed(&installed);
        assert_eq!(m.packages.get("uv").unwrap(), &vec!["ruff".to_string()]);
        assert_eq!(m.packages.get("scoop").unwrap(), &vec!["git".to_string()]);
    }
}
