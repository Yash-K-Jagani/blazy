use crate::config::BlazyConfig;
use crate::model::{PackageTarget, ProviderId};
use crate::providers::exec::find_executable;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct ProjectContext {
    pub markers: Vec<String>,
    pub preferred_providers: Vec<ProviderId>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EphemeralPlan {
    pub runner: String,
    pub command: String,
    pub args: Vec<String>,
    pub notes: Vec<String>,
}

impl EphemeralPlan {
    pub fn command_line(&self) -> String {
        if self.args.is_empty() {
            self.command.clone()
        } else {
            format!("{} {}", self.command, self.args.join(" "))
        }
    }
}

pub fn detect_project_context(dir: &Path) -> ProjectContext {
    let mut markers = Vec::new();
    let mut preferred = Vec::new();

    if dir.join("bun.lock").exists() || dir.join("bun.lockb").exists() {
        markers.push("bun.lock".to_string());
        preferred.push(ProviderId::Bun);
    }
    if dir.join("pnpm-lock.yaml").exists() {
        markers.push("pnpm-lock.yaml".to_string());
        preferred.push(ProviderId::Pnpm);
    }
    if dir.join("yarn.lock").exists() {
        markers.push("yarn.lock".to_string());
        preferred.push(ProviderId::Yarn);
    }
    if dir.join("package.json").exists() {
        markers.push("package.json".to_string());
        if !preferred.iter().any(|p| matches!(p, ProviderId::Bun | ProviderId::Pnpm | ProviderId::Yarn)) {
            preferred.push(ProviderId::Npm);
        }
    }
    if dir.join("pyproject.toml").exists() || dir.join("uv.lock").exists() {
        markers.push("pyproject.toml".to_string());
        preferred.push(ProviderId::Uv);
    } else if dir.join("requirements.txt").exists() {
        markers.push("requirements.txt".to_string());
        preferred.push(ProviderId::Pip);
    }
    if dir.join("deno.json").exists() || dir.join("deno.jsonc").exists() {
        markers.push("deno.json".to_string());
        preferred.push(ProviderId::Deno);
    }
    if dir.join("Cargo.toml").exists() {
        markers.push("Cargo.toml".to_string());
        preferred.push(ProviderId::Cargo);
    }
    if dir.join("go.mod").exists() {
        markers.push("go.mod".to_string());
        preferred.push(ProviderId::Go);
    }
    if dir.join("Gemfile").exists() {
        markers.push("Gemfile".to_string());
        preferred.push(ProviderId::Gem);
    }
    if dir.join("composer.json").exists() {
        markers.push("composer.json".to_string());
        preferred.push(ProviderId::Composer);
    }
    if dir.join("pubspec.yaml").exists() {
        markers.push("pubspec.yaml".to_string());
        preferred.push(ProviderId::Dart);
    }
    if dir.join("dune-project").exists() {
        markers.push("dune-project".to_string());
        preferred.push(ProviderId::Opam);
    }
    if dir.join("vcpkg.json").exists() {
        markers.push("vcpkg.json".to_string());
        preferred.push(ProviderId::Vcpkg);
    }

    ProjectContext {
        markers,
        preferred_providers: preferred,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectSetupStep {
    pub provider: ProviderId,
    pub marker: String,
    pub command: String,
    pub args: Vec<String>,
    pub available: bool,
}

pub fn plan_project_setup(dir: &Path) -> Vec<ProjectSetupStep> {
    let ctx = detect_project_context(dir);
    let mut steps = Vec::new();
    for provider in ctx.preferred_providers {
        let (marker, bin, args): (&str, &str, Vec<&str>) = match provider {
            ProviderId::Bun => ("bun.lock", "bun", vec!["install"]),
            ProviderId::Pnpm => ("pnpm-lock.yaml", "pnpm", vec!["install"]),
            ProviderId::Yarn => ("yarn.lock", "yarn", vec!["install"]),
            ProviderId::Npm => ("package.json", "npm", vec!["install"]),
            ProviderId::Uv => ("pyproject.toml", "uv", vec!["sync"]),
            ProviderId::Pip => ("requirements.txt", "pip", vec!["install", "-r", "requirements.txt"]),
            ProviderId::Deno => ("deno.json", "deno", vec!["install"]),
            ProviderId::Cargo => ("Cargo.toml", "cargo", vec!["fetch"]),
            ProviderId::Go => ("go.mod", "go", vec!["mod", "download"]),
            ProviderId::Gem => ("Gemfile", "bundle", vec!["install"]),
            ProviderId::Composer => ("composer.json", "composer", vec!["install"]),
            ProviderId::Dart => ("pubspec.yaml", "dart", vec!["pub", "get"]),
            ProviderId::Opam => ("dune-project", "opam", vec!["install", ".", "--deps-only", "-y"]),
            ProviderId::Vcpkg => ("vcpkg.json", "vcpkg", vec!["install"]),
            _ => continue,
        };
        let exe = find_executable(&[bin]);
        steps.push(ProjectSetupStep {
            provider,
            marker: marker.to_string(),
            available: exe.is_some(),
            command: exe.unwrap_or_else(|| bin.to_string()),
            args: args.into_iter().map(ToString::to_string).collect(),
        });
    }
    steps
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedRun {
    pub runner: String,
    pub command: String,
    pub base_args: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunCache {
    pub entries: BTreeMap<String, CachedRun>,
}

impl RunCache {
    pub fn default_path() -> PathBuf {
        BlazyConfig::global_config_path()
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("run_cache.json")
    }

    pub fn load(path: &Path) -> Self {
        if !path.exists() {
            return Self::default();
        }
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<RunCache>(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let rendered = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, rendered)
            .map_err(|e| format!("failed to write run cache {}: {e}", path.display()))
    }
}

pub fn plan_ephemeral_run(
    raw_target: &str,
    tool_args: &[String],
    cwd: &Path,
) -> Result<EphemeralPlan, String> {
    let cache = RunCache::load(&RunCache::default_path());
    if let Some(cached) = cache.entries.get(raw_target) {
        let mut args = cached.base_args.clone();
        args.extend_from_slice(tool_args);
        return Ok(EphemeralPlan {
            runner: format!("cached:{}", cached.runner),
            command: cached.command.clone(),
            args,
            notes: vec![format!("Using cached alias '{raw_target}' from run_cache.json")],
        });
    }

    let target = PackageTarget::parse(raw_target)?;
    let ctx = detect_project_context(cwd);

    let chosen = if let Some(explicit) = target.explicit_provider {
        explicit
    } else if matches!(target.name.as_str(), "ruff" | "black" | "pytest" | "mypy" | "httpie") {
        ProviderId::Uv
    } else if let Some(proj_provider) = ctx.preferred_providers.first().copied() {
        proj_provider
    } else if find_executable(&["uvx"]).is_some() && target.name.starts_with("py") {
        ProviderId::Uv
    } else if find_executable(&["bunx"]).is_some() {
        ProviderId::Bun
    } else if find_executable(&["pnpm"]).is_some() {
        ProviderId::Pnpm
    } else if find_executable(&["npx"]).is_some() {
        ProviderId::Npm
    } else if find_executable(&["uvx"]).is_some() {
        ProviderId::Uv
    } else {
        return Err("no ephemeral runner found (tried uvx, bunx, pnpm, npx)".to_string());
    };

    let spec = match &target.version {
        Some(v) => format!("{}@{v}", target.name),
        None => target.name.clone(),
    };

    match chosen {
        ProviderId::Uv => {
            let bin = find_executable(&["uvx"]).ok_or_else(|| "uvx not found on PATH".to_string())?;
            let mut args = vec![spec];
            args.extend_from_slice(tool_args);
            Ok(EphemeralPlan {
                runner: "uvx".to_string(),
                command: bin,
                args,
                notes: vec!["Runs Python tool ephemerally via uvx".to_string()],
            })
        }
        ProviderId::Bun => {
            let bin = find_executable(&["bunx"]).ok_or_else(|| "bunx not found on PATH".to_string())?;
            let mut args = vec![spec];
            args.extend_from_slice(tool_args);
            Ok(EphemeralPlan {
                runner: "bunx".to_string(),
                command: bin,
                args,
                notes: vec!["Runs JS/TS package ephemerally via bunx".to_string()],
            })
        }
        ProviderId::Pnpm => {
            let bin = find_executable(&["pnpm"]).ok_or_else(|| "pnpm not found on PATH".to_string())?;
            let mut args = vec!["dlx".to_string(), spec];
            args.extend_from_slice(tool_args);
            Ok(EphemeralPlan {
                runner: "pnpm dlx".to_string(),
                command: bin,
                args,
                notes: vec!["Runs JS/TS package ephemerally via pnpm dlx".to_string()],
            })
        }
        ProviderId::Npm => {
            let bin = find_executable(&["npx"]).ok_or_else(|| "npx not found on PATH".to_string())?;
            let mut args = vec!["--yes".to_string(), spec];
            args.extend_from_slice(tool_args);
            Ok(EphemeralPlan {
                runner: "npx".to_string(),
                command: bin,
                args,
                notes: vec!["Runs JS/TS package ephemerally via npx".to_string()],
            })
        }
        ProviderId::Deno => {
            let bin = find_executable(&["deno"]).ok_or_else(|| "deno not found on PATH".to_string())?;
            let mut args = vec!["run".to_string(), target.name];
            args.extend_from_slice(tool_args);
            Ok(EphemeralPlan {
                runner: "deno run".to_string(),
                command: bin,
                args,
                notes: vec!["Runs script via deno run".to_string()],
            })
        }
        ProviderId::Go => {
            let bin = find_executable(&["go"]).ok_or_else(|| "go not found on PATH".to_string())?;
            let pkg = if target.name.contains('@') {
                target.name
            } else {
                format!("{}@latest", target.name)
            };
            let mut args = vec!["run".to_string(), pkg];
            args.extend_from_slice(tool_args);
            Ok(EphemeralPlan {
                runner: "go run".to_string(),
                command: bin,
                args,
                notes: vec!["Runs Go package ephemerally via go run".to_string()],
            })
        }
        other => Err(format!(
            "provider '{other}' does not have an ephemeral `run` adapter yet (try uv, bun, pnpm, npm, deno, or go)"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_project_markers() {
        let ctx = detect_project_context(Path::new("."));
        assert!(ctx.markers.contains(&"Cargo.toml".to_string()));
        assert!(ctx.preferred_providers.contains(&ProviderId::Cargo));
    }
}
