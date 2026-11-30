use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, OutdatedPackage, PackageCandidate,
    PackageTarget, ProviderCapabilities, ProviderId, ProviderStatus,
};
use crate::providers::exec::{find_executable, first_non_empty_line, run_command};
use crate::providers::{score_match, Provider};
use async_trait::async_trait;

#[derive(Clone, Copy)]
pub enum LangKind {
    Yarn,
    Bun,
    Deno,
    Go,
    Dotnet,
    Gem,
    Composer,
    Luarocks,
    Dart,
}

pub struct LangProvider {
    pub kind: LangKind,
}

impl LangKind {
    fn bin(self) -> &'static str {
        match self {
            LangKind::Yarn => "yarn",
            LangKind::Bun => "bun",
            LangKind::Deno => "deno",
            LangKind::Go => "go",
            LangKind::Dotnet => "dotnet",
            LangKind::Gem => "gem",
            LangKind::Composer => "composer",
            LangKind::Luarocks => "luarocks",
            LangKind::Dart => "dart",
        }
    }

    fn id(self) -> ProviderId {
        match self {
            LangKind::Yarn => ProviderId::Yarn,
            LangKind::Bun => ProviderId::Bun,
            LangKind::Deno => ProviderId::Deno,
            LangKind::Go => ProviderId::Go,
            LangKind::Dotnet => ProviderId::Dotnet,
            LangKind::Gem => ProviderId::Gem,
            LangKind::Composer => ProviderId::Composer,
            LangKind::Luarocks => ProviderId::Luarocks,
            LangKind::Dart => ProviderId::Dart,
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            LangKind::Yarn => "Yarn (global)",
            LangKind::Bun => "Bun (global)",
            LangKind::Deno => "Deno (global)",
            LangKind::Go => "Go (go install)",
            LangKind::Dotnet => ".NET (dotnet tool)",
            LangKind::Gem => "RubyGems (gem)",
            LangKind::Composer => "Composer (PHP global)",
            LangKind::Luarocks => "LuaRocks (Lua)",
            LangKind::Dart => "Dart Pub (global)",
        }
    }
}

#[async_trait]
impl Provider for LangProvider {
    fn id(&self) -> ProviderId {
        self.kind.id()
    }

    fn display_name(&self) -> &'static str {
        self.kind.display_name()
    }

    fn bin_candidates(&self) -> &'static [&'static str] {
        match self.kind {
            LangKind::Yarn => &["yarn"],
            LangKind::Bun => &["bun"],
            LangKind::Deno => &["deno"],
            LangKind::Go => &["go"],
            LangKind::Dotnet => &["dotnet"],
            LangKind::Gem => &["gem"],
            LangKind::Composer => &["composer"],
            LangKind::Luarocks => &["luarocks"],
            LangKind::Dart => &["dart"],
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_search: matches!(
                self.kind,
                LangKind::Dotnet | LangKind::Gem | LangKind::Composer | LangKind::Luarocks
            ),
            supports_list: !matches!(self.kind, LangKind::Go | LangKind::Deno),
            supports_update_all: matches!(
                self.kind,
                LangKind::Bun | LangKind::Gem | LangKind::Composer
            ),
            supports_json: false,
            may_require_elevation: false,
        }
    }

    async fn detect(&self) -> ProviderStatus {
        let bin_name = self.kind.bin();
        let exe = find_executable(&[bin_name]);
        let version_arg = match self.kind {
            LangKind::Go => "version",
            _ => "--version",
        };
        let mut notes = Vec::new();
        let version = if let Some(ref bin) = exe {
            match run_command(bin, &[version_arg.to_string()], 10).await {
                Ok(out) if out.success() => first_non_empty_line(&out.stdout),
                Ok(out) => {
                    notes.push(format!("{bin_name} {version_arg} exited with {:?}", out.exit_code));
                    None
                }
                Err(err) => {
                    notes.push(err);
                    None
                }
            }
        } else {
            None
        };

        ProviderStatus {
            id: self.id(),
            display_name: self.display_name().to_string(),
            category: self.id().category(),
            available: exe.is_some(),
            version,
            executable: exe,
            capabilities: self.capabilities(),
            notes,
        }
    }

    async fn search(&self, query: &str, timeout_secs: u64) -> Result<Vec<PackageCandidate>, String> {
        let bin = find_executable(&[self.kind.bin()])
            .ok_or_else(|| format!("{} not found", self.kind.bin()))?;

        match self.kind {
            LangKind::Dotnet => {
                let out = run_command(&bin, &["tool".into(), "search".into(), query.into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .skip(2)
                    .filter_map(|line| {
                        let cols: Vec<&str> = line.split_whitespace().collect();
                        if cols.len() >= 2 {
                            let id = cols[0].to_string();
                            let (exact_match, score) = score_match(&id, &id, query, 70);
                            Some(PackageCandidate {
                                provider: ProviderId::Dotnet,
                                id: id.clone(),
                                name: id,
                                version: Some(cols[1].to_string()),
                                description: None,
                                exact_match,
                                score,
                            })
                        } else {
                            None
                        }
                    })
                    .collect())
            }
            LangKind::Gem => {
                let out = run_command(&bin, &["search".into(), query.into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_gem_lines(&out.stdout, Some(query))
                    .into_iter()
                    .map(|(name, ver)| {
                        let (exact_match, score) = score_match(&name, &name, query, 70);
                        PackageCandidate {
                            provider: ProviderId::Gem,
                            id: name.clone(),
                            name,
                            version: ver,
                            description: None,
                            exact_match,
                            score,
                        }
                    })
                    .collect())
            }
            LangKind::Composer => {
                let out = run_command(&bin, &["search".into(), query.into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let (pkg, desc) = line.split_once(' ')?;
                        if !pkg.contains('/') {
                            return None;
                        }
                        let (exact_match, score) = score_match(pkg, pkg, query, 70);
                        Some(PackageCandidate {
                            provider: ProviderId::Composer,
                            id: pkg.to_string(),
                            name: pkg.to_string(),
                            version: None,
                            description: Some(desc.trim().to_string()),
                            exact_match,
                            score,
                        })
                    })
                    .collect())
            }
            LangKind::Luarocks => {
                let out = run_command(&bin, &["search".into(), query.into(), "--porcelain".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                let mut seen = std::collections::HashSet::new();
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let mut cols = line.split('\t');
                        let name = cols.next()?.trim();
                        if name.is_empty() || !seen.insert(name.to_string()) {
                            return None;
                        }
                        let ver = cols.next().map(|v| v.trim().to_string());
                        let (exact_match, score) = score_match(name, name, query, 68);
                        Some(PackageCandidate {
                            provider: ProviderId::Luarocks,
                            id: name.to_string(),
                            name: name.to_string(),
                            version: ver,
                            description: None,
                            exact_match,
                            score,
                        })
                    })
                    .collect())
            }
            _ => Ok(Vec::new()),
        }
    }

    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String> {
        let bin = find_executable(&[self.kind.bin()])
            .ok_or_else(|| format!("{} not found", self.kind.bin()))?;

        match self.kind {
            LangKind::Yarn => {
                let out = run_command(&bin, &["global".into(), "list".into(), "--depth=0".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let trimmed = line.trim();
                        let spec = trimmed.strip_prefix("info \"")?.trim_end_matches('"');
                        let (name, ver) = spec.rsplit_once('@')?;
                        Some(InstalledPackage {
                            provider: ProviderId::Yarn,
                            id: name.to_string(),
                            name: name.to_string(),
                            version: Some(ver.to_string()),
                        })
                    })
                    .collect())
            }
            LangKind::Bun => {
                let out = run_command(&bin, &["pm".into(), "ls".into(), "-g".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let cleaned = line.trim().trim_start_matches("├── ").trim_start_matches("└── ");
                        let (name, ver) = cleaned.rsplit_once('@')?;
                        if name.is_empty() {
                            return None;
                        }
                        Some(InstalledPackage {
                            provider: ProviderId::Bun,
                            id: name.to_string(),
                            name: name.to_string(),
                            version: Some(ver.to_string()),
                        })
                    })
                    .collect())
            }
            LangKind::Deno | LangKind::Go => Ok(Vec::new()),
            LangKind::Dotnet => {
                let out = run_command(&bin, &["tool".into(), "list".into(), "-g".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .skip(2)
                    .filter_map(|line| {
                        let cols: Vec<&str> = line.split_whitespace().collect();
                        if cols.len() >= 2 {
                            Some(InstalledPackage {
                                provider: ProviderId::Dotnet,
                                id: cols[0].to_string(),
                                name: cols[0].to_string(),
                                version: Some(cols[1].to_string()),
                            })
                        } else {
                            None
                        }
                    })
                    .collect())
            }
            LangKind::Gem => {
                let out = run_command(&bin, &["list".into(), "--local".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_gem_lines(&out.stdout, None)
                    .into_iter()
                    .map(|(name, ver)| InstalledPackage {
                        provider: ProviderId::Gem,
                        id: name.clone(),
                        name,
                        version: ver,
                    })
                    .collect())
            }
            LangKind::Composer => {
                let out = run_command(&bin, &["global".into(), "show".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let cols: Vec<&str> = line.split_whitespace().collect();
                        if cols.len() >= 2 && cols[0].contains('/') {
                            Some(InstalledPackage {
                                provider: ProviderId::Composer,
                                id: cols[0].to_string(),
                                name: cols[0].to_string(),
                                version: Some(cols[1].to_string()),
                            })
                        } else {
                            None
                        }
                    })
                    .collect())
            }
            LangKind::Luarocks => {
                let out = run_command(&bin, &["list".into(), "--porcelain".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let mut cols = line.split('\t');
                        let name = cols.next()?.trim();
                        if name.is_empty() {
                            return None;
                        }
                        let ver = cols.next().map(|v| v.trim().to_string());
                        Some(InstalledPackage {
                            provider: ProviderId::Luarocks,
                            id: name.to_string(),
                            name: name.to_string(),
                            version: ver,
                        })
                    })
                    .collect())
            }
            LangKind::Dart => {
                let out = run_command(&bin, &["pub".into(), "global".into(), "list".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_dart_pub_list(&out.stdout))
            }
        }
    }

    async fn outdated(&self, timeout_secs: u64) -> Result<Vec<OutdatedPackage>, String> {
        let bin = find_executable(&[self.kind.bin()])
            .ok_or_else(|| format!("{} not found", self.kind.bin()))?;

        match self.kind {
            LangKind::Gem => {
                let out = run_command(&bin, &["outdated".into()], timeout_secs).await?;
                if !out.success() && out.stdout.trim().is_empty() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        // Format: `rake (13.0.6 < 13.2.1)`
                        let (name, rest) = line.trim().split_once(" (")?;
                        let inner = rest.trim_end_matches(')');
                        let (cur, lat) = inner.split_once(" < ")?;
                        Some(OutdatedPackage {
                            provider: ProviderId::Gem,
                            id: name.trim().to_string(),
                            name: name.trim().to_string(),
                            current_version: Some(cur.trim().to_string()),
                            latest_version: Some(lat.trim().to_string()),
                        })
                    })
                    .collect())
            }
            LangKind::Composer => {
                let out = run_command(
                    &bin,
                    &["global".into(), "outdated".into(), "--format=json".into()],
                    timeout_secs,
                )
                .await?;
                if out.stdout.trim().is_empty() {
                    return Ok(Vec::new());
                }
                let Ok(val) = serde_json::from_str::<serde_json::Value>(&out.stdout) else {
                    return Ok(Vec::new());
                };
                let Some(arr) = val.get("installed").and_then(|v| v.as_array()) else {
                    return Ok(Vec::new());
                };
                Ok(arr
                    .iter()
                    .filter_map(|item| {
                        let name = item.get("name")?.as_str()?.to_string();
                        Some(OutdatedPackage {
                            provider: ProviderId::Composer,
                            id: name.clone(),
                            name,
                            current_version: item.get("version").and_then(|v| v.as_str()).map(ToString::to_string),
                            latest_version: item.get("latest").and_then(|v| v.as_str()).map(ToString::to_string),
                        })
                    })
                    .collect())
            }
            _ => Ok(Vec::new()),
        }
    }

    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String> {
        let bin_name = self.kind.bin();
        let bin = find_executable(&[bin_name]).unwrap_or_else(|| bin_name.to_string());
        let spec = match (&target.version, action) {
            (Some(ver), ActionKind::Add) => format!("{}@{ver}", target.name),
            _ => target.name.clone(),
        };

        let args = match (self.kind, action) {
            (LangKind::Yarn, ActionKind::Add) => vec!["global".into(), "add".into(), spec.clone()],
            (LangKind::Yarn, ActionKind::Remove) => vec!["global".into(), "remove".into(), target.name.clone()],
            (LangKind::Yarn, ActionKind::Update) => {
                if target.name == "*" {
                    vec!["global".into(), "upgrade".into()]
                } else {
                    vec!["global".into(), "upgrade".into(), target.name.clone()]
                }
            }
            (LangKind::Bun, ActionKind::Add) => vec!["add".into(), "-g".into(), spec.clone()],
            (LangKind::Bun, ActionKind::Remove) => vec!["remove".into(), "-g".into(), target.name.clone()],
            (LangKind::Bun, ActionKind::Update) => {
                if target.name == "*" {
                    vec!["update".into(), "-g".into()]
                } else {
                    vec!["update".into(), "-g".into(), target.name.clone()]
                }
            }
            (LangKind::Deno, ActionKind::Add) => vec!["install".into(), "-g".into(), target.name.clone()],
            (LangKind::Deno, ActionKind::Remove) => vec!["uninstall".into(), "-g".into(), target.name.clone()],
            (LangKind::Deno, ActionKind::Update) => {
                return Err("deno global scripts do not support `update`; re-install with `blazy install deno:<pkg>`".to_string());
            }
            (LangKind::Go, ActionKind::Add) | (LangKind::Go, ActionKind::Update) => {
                if target.name == "*" {
                    return Err("go does not support updating all binaries at once; specify a module path".to_string());
                }
                let pkg = if target.name.contains('@') {
                    target.name.clone()
                } else if let Some(ver) = &target.version {
                    format!("{}@{ver}", target.name)
                } else {
                    format!("{}@latest", target.name)
                };
                vec!["install".into(), pkg]
            }
            (LangKind::Go, ActionKind::Remove) => {
                return Err("go does not have a built-in `go uninstall` command".to_string());
            }
            (LangKind::Dotnet, ActionKind::Add) => vec!["tool".into(), "install".into(), "-g".into(), target.name.clone()],
            (LangKind::Dotnet, ActionKind::Remove) => vec!["tool".into(), "uninstall".into(), "-g".into(), target.name.clone()],
            (LangKind::Dotnet, ActionKind::Update) => {
                if target.name == "*" {
                    return Err("dotnet tool does not support updating all tools in one command".to_string());
                }
                vec!["tool".into(), "update".into(), "-g".into(), target.name.clone()]
            }
            (LangKind::Gem, ActionKind::Add) => {
                let mut a = vec!["install".into(), target.name.clone()];
                if let Some(ver) = &target.version {
                    a.push("-v".into());
                    a.push(ver.clone());
                }
                a
            }
            (LangKind::Gem, ActionKind::Remove) => vec!["uninstall".into(), target.name.clone(), "-x".into()],
            (LangKind::Gem, ActionKind::Update) => {
                if target.name == "*" {
                    vec!["update".into()]
                } else {
                    vec!["update".into(), target.name.clone()]
                }
            }
            (LangKind::Composer, ActionKind::Add) => vec!["global".into(), "require".into(), target.name.clone()],
            (LangKind::Composer, ActionKind::Remove) => vec!["global".into(), "remove".into(), target.name.clone()],
            (LangKind::Composer, ActionKind::Update) => {
                if target.name == "*" {
                    vec!["global".into(), "update".into()]
                } else {
                    vec!["global".into(), "update".into(), target.name.clone()]
                }
            }
            (LangKind::Luarocks, ActionKind::Add) => vec!["install".into(), target.name.clone()],
            (LangKind::Luarocks, ActionKind::Remove) => vec!["remove".into(), target.name.clone()],
            (LangKind::Luarocks, ActionKind::Update) => {
                return Err("luarocks does not support `update`; re-install with `blazy install luarocks:<pkg>`".to_string());
            }
            (LangKind::Dart, ActionKind::Add) => vec!["pub".into(), "global".into(), "activate".into(), target.name.clone()],
            (LangKind::Dart, ActionKind::Remove) => vec!["pub".into(), "global".into(), "deactivate".into(), target.name.clone()],
            (LangKind::Dart, ActionKind::Update) => {
                if target.name == "*" {
                    return Err("dart pub global does not support updating all packages at once".to_string());
                }
                vec!["pub".into(), "global".into(), "activate".into(), target.name.clone()]
            }
        };

        Ok(ExecutionPlan {
            action,
            target: spec,
            provider: self.id(),
            command: bin,
            args,
            requires_elevation: false,
            reversible: true,
            notes: vec![format!("Language toolchain provider ({})", self.display_name())],
        })
    }
}

pub fn parse_gem_lines(stdout: &str, filter_prefix: Option<&str>) -> Vec<(String, Option<String>)> {
    stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("***") {
                return None;
            }
            let (name, rest) = trimmed.split_once(" (")?;
            if let Some(q) = filter_prefix {
                if !name.to_ascii_lowercase().contains(&q.to_ascii_lowercase()) {
                    return None;
                }
            }
            let ver = rest
                .trim_end_matches(')')
                .split(',')
                .next()
                .map(|v| v.trim().to_string());
            Some((name.trim().to_string(), ver))
        })
        .collect()
}

pub fn parse_dart_pub_list(stdout: &str) -> Vec<InstalledPackage> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut cols = line.split_whitespace();
            let name = cols.next()?;
            let ver = cols.next().map(ToString::to_string);
            Some(InstalledPackage {
                provider: ProviderId::Dart,
                id: name.to_string(),
                name: name.to_string(),
                version: ver,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gem_and_dart_outputs() {
        let gems = parse_gem_lines("rake (13.2.1, 13.0.6)\nbundler (2.5.10)\n", None);
        assert_eq!(gems.len(), 2);
        assert_eq!(gems[0].0, "rake");
        assert_eq!(gems[0].1.as_deref(), Some("13.2.1"));

        let darts = parse_dart_pub_list("fvm 3.2.1\nmelos 6.1.0\n");
        assert_eq!(darts.len(), 2);
        assert_eq!(darts[0].name, "fvm");
        assert_eq!(darts[0].version.as_deref(), Some("3.2.1"));
    }
}
