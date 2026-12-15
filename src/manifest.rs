use crate::catalog;
use crate::model::{ActionKind, InstalledPackage, PackageTarget, ProviderId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::str::FromStr;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub tools: Vec<String>,
    #[serde(default)]
    pub packages: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncEntry {
    pub provider: Option<ProviderId>,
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

    #[cfg(test)]
    pub fn from_installed_with_pin(installed: &[InstalledPackage], pin: bool) -> Self {
        Self::from_installed_opts(installed, pin, false)
    }

    pub fn from_installed_opts(installed: &[InstalledPackage], pin: bool, portable: bool) -> Self {
        let mut tools: Vec<String> = Vec::new();
        let mut packages: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for pkg in installed {
            if portable {
                if let Some(entry) = catalog::lookup(&pkg.name).or_else(|| catalog::lookup(&pkg.id))
                {
                    tools.push(entry.canonical.to_string());
                    continue;
                }
            }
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
        tools.sort();
        tools.dedup();
        for list in packages.values_mut() {
            list.sort();
            list.dedup();
        }
        Self { tools, packages }
    }

    pub fn for_preset(preset: crate::cli::InitPreset) -> Self {
        use crate::cli::InitPreset;
        let tools = match preset {
            InitPreset::Minimal => vec!["ripgrep", "fd", "jq"],
            InitPreset::Rust => vec!["rust", "just", "ripgrep", "fd", "bat", "hyperfine", "tokei"],
            InitPreset::Python => vec!["python", "uv", "ruff", "ripgrep", "jq"],
            InitPreset::Web => vec!["nodejs", "pnpm", "bun", "typescript", "ripgrep", "jq"],
            InitPreset::Devops => {
                vec!["docker", "kubectl", "terraform", "helm", "gh", "jq", "yq", "lazygit"]
            }
        };
        Self {
            tools: tools.into_iter().map(ToString::to_string).collect(),
            packages: BTreeMap::new(),
        }
    }

    pub fn to_cyclonedx_json(installed: &[InstalledPackage]) -> serde_json::Value {
        let components: Vec<serde_json::Value> = installed
            .iter()
            .map(|p| {
                let mut obj = serde_json::json!({
                    "type": "application",
                    "name": p.name,
                    "bom-ref": format!("{}:{}", p.provider.as_str(), p.id),
                    "properties": [
                        { "name": "blazy:provider", "value": p.provider.as_str() },
                        { "name": "blazy:package_id", "value": p.id }
                    ]
                });
                if let Some(ref v) = p.version {
                    obj["version"] = serde_json::Value::String(v.clone());
                }
                obj
            })
            .collect();
        serde_json::json!({
            "bomFormat": "CycloneDX",
            "specVersion": "1.5",
            "version": 1,
            "metadata": {
                "tools": [{ "vendor": "blazy", "name": "blazy", "version": env!("CARGO_PKG_VERSION") }]
            },
            "components": components
        })
    }

    pub fn to_dockerfile() -> String {
        "FROM ubuntu:24.04\n\
         RUN apt-get update && apt-get install -y curl ca-certificates && rm -rf /var/lib/apt/lists/*\n\
         RUN curl -fsSL https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/install.sh | sh\n\
         ENV PATH=\"/root/.local/bin:${PATH}\"\n\
         WORKDIR /workspace\n\
         COPY blazy.toml /workspace/blazy.toml\n\
         RUN blazy sync --file /workspace/blazy.toml --yes --allow-elevation\n"
            .to_string()
    }

    pub fn to_devcontainer_json() -> serde_json::Value {
        serde_json::json!({
            "name": "blazy-dev-environment",
            "image": "mcr.microsoft.com/devcontainers/base:ubuntu",
            "postCreateCommand": "curl -fsSL https://raw.githubusercontent.com/Yash-K-Jagani/blazy/main/install.sh | sh && export PATH=\"$HOME/.local/bin:$PATH\" && blazy sync --yes --allow-elevation"
        })
    }

    pub fn diff_against_installed(
        &self,
        installed: &[InstalledPackage],
    ) -> Result<Vec<SyncEntry>, String> {
        let mut installed_set: HashSet<(ProviderId, String)> = HashSet::new();
        let mut any_provider_names: HashSet<String> = HashSet::new();

        for pkg in installed {
            let id_l = pkg.id.to_ascii_lowercase();
            let name_l = pkg.name.to_ascii_lowercase();
            installed_set.insert((pkg.provider, id_l.clone()));
            installed_set.insert((pkg.provider, name_l.clone()));
            any_provider_names.insert(id_l.clone());
            any_provider_names.insert(name_l.clone());
            if let Some(entry) = catalog::lookup(&pkg.name).or_else(|| catalog::lookup(&pkg.id)) {
                any_provider_names.insert(entry.canonical.to_string());
                for alias in entry.aliases {
                    any_provider_names.insert((*alias).to_string());
                }
            }
        }

        let mut entries = Vec::new();
        for tool in &self.tools {
            let parsed = PackageTarget::parse(tool)?;
            let name_l = parsed.name.to_ascii_lowercase();
            let canonical_l = catalog::lookup(&name_l)
                .map(|e| e.canonical.to_string())
                .unwrap_or_else(|| name_l.clone());
            let already_installed =
                any_provider_names.contains(&name_l) || any_provider_names.contains(&canonical_l);
            entries.push(SyncEntry {
                provider: parsed.explicit_provider,
                target: tool.clone(),
                action: ActionKind::Add,
                already_installed,
            });
        }

        for (provider_key, specs) in &self.packages {
            let provider = ProviderId::from_str(provider_key)?;
            for spec in specs {
                let parsed = PackageTarget::parse(spec)?;
                let already_installed =
                    installed_set.contains(&(provider, parsed.name.to_ascii_lowercase()));
                entries.push(SyncEntry {
                    provider: Some(provider),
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
        packages.insert("uv".to_string(), vec!["ruff".to_string()]);
        Self {
            tools: vec!["ripgrep".to_string(), "fd".to_string()],
            packages,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manifest_and_computes_diff() {
        let toml_str = r#"
tools = ["ripgrep", "jq"]

[packages]
scoop = ["fd@10.2.0"]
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
        assert_eq!(diff.len(), 4);
        assert!(diff.iter().any(|d| d.target == "ripgrep" && d.already_installed));
        assert!(diff.iter().any(|d| d.target == "jq" && !d.already_installed && d.provider.is_none()));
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
        let m = Manifest::from_installed_with_pin(&installed, true);
        assert_eq!(m.packages.get("uv").unwrap(), &vec!["ruff@0.9.0".to_string()]);
        assert_eq!(m.packages.get("scoop").unwrap(), &vec!["git".to_string()]);
    }

    #[test]
    fn builds_portable_manifest_and_presets() {
        let installed = vec![InstalledPackage {
            provider: ProviderId::Winget,
            id: "BurntSushi.ripgrep.MSVC".to_string(),
            name: "ripgrep".to_string(),
            version: Some("14.1.1".to_string()),
        }];
        let portable = Manifest::from_installed_opts(&installed, false, true);
        assert_eq!(portable.tools, vec!["ripgrep".to_string()]);
        assert!(portable.packages.is_empty());

        let rust_preset = Manifest::for_preset(crate::cli::InitPreset::Rust);
        assert!(rust_preset.tools.contains(&"rust".to_string()));
        assert!(rust_preset.tools.contains(&"just".to_string()));
    }
}
