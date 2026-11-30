use crate::model::ProviderId;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BlazyConfig {
    /// Ordered preference when resolving an unqualified package name.
    pub provider_priority: Vec<ProviderId>,
    /// Providers explicitly blocked by policy.
    pub denied_providers: Vec<ProviderId>,
    /// Whether plans that may trigger UAC / admin elevation are permitted.
    pub allow_elevation: bool,
    /// Timeout in seconds for search/list subprocesses.
    pub query_timeout_secs: u64,
    /// Timeout in seconds for install/remove/update subprocesses.
    pub action_timeout_secs: u64,
}

impl Default for BlazyConfig {
    fn default() -> Self {
        Self {
            provider_priority: vec![
                ProviderId::Scoop,
                ProviderId::Brew,
                ProviderId::Winget,
                ProviderId::Choco,
                ProviderId::Apt,
                ProviderId::Pacman,
                ProviderId::Dnf,
                ProviderId::Uv,
                ProviderId::Pip,
                ProviderId::Pnpm,
                ProviderId::Npm,
                ProviderId::Yarn,
                ProviderId::Bun,
                ProviderId::Deno,
                ProviderId::Cargo,
                ProviderId::Go,
                ProviderId::Dotnet,
                ProviderId::Gem,
                ProviderId::Composer,
                ProviderId::Luarocks,
                ProviderId::Dart,
            ],
            denied_providers: Vec::new(),
            allow_elevation: false,
            query_timeout_secs: 25,
            action_timeout_secs: 300,
        }
    }
}

impl BlazyConfig {
    pub fn load() -> (Self, Vec<String>) {
        let mut warnings = Vec::new();
        for path in Self::candidate_paths() {
            if path.exists() {
                match std::fs::read_to_string(&path) {
                    Ok(raw) => match toml::from_str::<BlazyConfig>(&raw) {
                        Ok(cfg) => return (cfg, warnings),
                        Err(err) => warnings.push(format!(
                            "Failed to parse config at {}: {err}; using defaults",
                            path.display()
                        )),
                    },
                    Err(err) => warnings.push(format!(
                        "Failed to read config at {}: {err}; using defaults",
                        path.display()
                    )),
                }
            }
        }
        (Self::default(), warnings)
    }

    fn candidate_paths() -> Vec<PathBuf> {
        let mut paths = vec![PathBuf::from("blazy.toml")];
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let home_path = PathBuf::from(home);
            paths.push(home_path.join(".config").join("blazy").join("config.toml"));
            paths.push(home_path.join(".blazy.toml"));
        }
        paths
    }

    pub fn is_denied(&self, id: ProviderId) -> bool {
        self.denied_providers.contains(&id)
    }
}
