use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, OutdatedPackage, PackageCandidate, PackageTarget,
    ProviderCapabilities, ProviderId,
};
use crate::providers::exec::{find_executable, run_command, strip_ansi};
use crate::providers::{score_match, Provider};
use async_trait::async_trait;

pub struct ScoopProvider;

#[async_trait]
impl Provider for ScoopProvider {
    fn id(&self) -> ProviderId {
        ProviderId::Scoop
    }

    fn display_name(&self) -> &'static str {
        "Scoop"
    }

    fn bin_candidates(&self) -> &'static [&'static str] {
        &["scoop"]
    }

    fn parse_version(&self, stdout: &str) -> Option<String> {
        stdout
            .lines()
            .map(str::trim)
            .find(|line| {
                !line.is_empty() && !line.to_ascii_lowercase().starts_with("current scoop version")
            })
            .map(ToString::to_string)
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_search: true,
            supports_list: true,
            supports_update_all: true,
            supports_json: false,
            may_require_elevation: false,
        }
    }

    async fn search(&self, query: &str, timeout_secs: u64) -> Result<Vec<PackageCandidate>, String> {
        let bin = find_executable(&["scoop"]).ok_or_else(|| "scoop not found".to_string())?;
        let out = run_command(&bin, &["search".to_string(), query.to_string()], timeout_secs).await?;
        if !out.success() && out.stdout.trim().is_empty() {
            return Err(format!("scoop search failed: {}", out.stderr.trim()));
        }
        Ok(parse_scoop_search(&out.stdout, query))
    }

    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String> {
        let bin = find_executable(&["scoop"]).ok_or_else(|| "scoop not found".to_string())?;
        let out = run_command(&bin, &["list".to_string()], timeout_secs).await?;
        if !out.success() {
            return Err(format!("scoop list failed: {}", out.stderr.trim()));
        }
        Ok(parse_scoop_list(&out.stdout))
    }

    async fn outdated(&self, timeout_secs: u64) -> Result<Vec<OutdatedPackage>, String> {
        let bin = find_executable(&["scoop"]).ok_or_else(|| "scoop not found".to_string())?;
        let out = run_command(&bin, &["status".to_string()], timeout_secs).await?;
        if !out.success() && out.stdout.trim().is_empty() {
            return Ok(Vec::new());
        }
        Ok(parse_scoop_status(&out.stdout))
    }

    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String> {
        let bin = find_executable(&["scoop"]).unwrap_or_else(|| "scoop".to_string());
        let pkg_spec = match (&target.version, action) {
            (Some(ver), ActionKind::Add) => format!("{}@{}", target.name, ver),
            _ => target.name.clone(),
        };

        let args = match action {
            ActionKind::Add => vec!["install".to_string(), pkg_spec.clone()],
            ActionKind::Remove => vec!["uninstall".to_string(), pkg_spec.clone()],
            ActionKind::Update => {
                if pkg_spec == "*" {
                    vec!["update".to_string(), "*".to_string()]
                } else {
                    vec!["update".to_string(), pkg_spec.clone()]
                }
            }
        };

        Ok(ExecutionPlan {
            action,
            target: pkg_spec,
            provider: self.id(),
            command: bin,
            args,
            requires_elevation: false,
            custom_provider: None,
            reversible: true,
            notes: vec!["Scoop installs into user-space without admin elevation".to_string()],
        })
    }
}

pub fn parse_scoop_search(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    let clean = strip_ansi(stdout);
    let mut results = Vec::new();
    for line in clean.lines() {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        if trimmed.is_empty()
            || trimmed.starts_with("Results from")
            || trimmed.starts_with("Name")
            || trimmed.starts_with("---")
            || trimmed.starts_with('\'')
            || trimmed.starts_with("WARN")
            || trimmed.starts_with("ERROR")
            || lower.contains("no matches found")
        {
            continue;
        }
        let cols: Vec<&str> = trimmed.split_whitespace().collect();
        if cols.is_empty() {
            continue;
        }
        let name = cols[0].to_string();
        let version = cols.get(1).map(|v| (*v).to_string());
        let source = cols.get(2).map(|s| format!("bucket: {s}"));
        let (exact_match, score) = score_match(&name, &name, query, 95);
        results.push(PackageCandidate {
            provider: ProviderId::Scoop,
            id: name.clone(),
            name,
            version,
            description: source,
            exact_match,
            score,
        });
    }
    results
}

pub fn parse_scoop_list(stdout: &str) -> Vec<InstalledPackage> {
    let clean = strip_ansi(stdout);
    let mut results = Vec::new();
    for line in clean.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Installed apps")
            || trimmed.starts_with("Name")
            || trimmed.starts_with("---")
        {
            continue;
        }
        let cols: Vec<&str> = trimmed.split_whitespace().collect();
        if cols.len() >= 2 {
            results.push(InstalledPackage {
                provider: ProviderId::Scoop,
                id: cols[0].to_string(),
                name: cols[0].to_string(),
                version: Some(cols[1].to_string()),
            });
        }
    }
    results
}

pub fn parse_scoop_status(stdout: &str) -> Vec<OutdatedPackage> {
    let clean = strip_ansi(stdout);
    let mut results = Vec::new();
    for line in clean.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("WARN")
            || trimmed.starts_with("Scoop is up to date")
            || trimmed.starts_with("Updates are available")
            || trimmed.starts_with("Name")
            || trimmed.starts_with("---")
            || trimmed.chars().all(|c| c == '-')
        {
            continue;
        }
        let cols: Vec<&str> = trimmed.split_whitespace().collect();
        if cols.len() >= 3 && cols[1] != "Install" && !cols[2].starts_with("failed") {
            results.push(OutdatedPackage {
                provider: ProviderId::Scoop,
                id: cols[0].to_string(),
                name: cols[0].to_string(),
                current_version: Some(cols[1].to_string()),
                latest_version: Some(cols[2].to_string()),
            });
        }
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_scoop_search_output() {
        let sample = "\
Results from local buckets...

Name      Version   Source
----      -------   ------
ripgrep   14.1.1    main
fd        10.2.0    main
";
        let items = parse_scoop_search(sample, "ripgrep");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "ripgrep");
        assert_eq!(items[0].version.as_deref(), Some("14.1.1"));
        assert!(items[0].exact_match);
        assert!(!items[1].exact_match);
    }

    #[test]
    fn parses_scoop_list_output() {
        let sample = "\
Installed apps:

Name   Version   Source   Updated
----   -------   ------   -------
git    2.47.1    main     2026-01-01
";
        let items = parse_scoop_list(sample);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "git");
        assert_eq!(items[0].version.as_deref(), Some("2.47.1"));
    }

    #[test]
    fn strips_ansi_and_ignores_broken_scoop_status_rows() {
        let sample = "\
\x1b[32mName\x1b[0m      \x1b[32mInstalled\x1b[0m   \x1b[32mLatest\x1b[0m\n\
\x1b[32m----\x1b[0m      \x1b[32m---------\x1b[0m   \x1b[32m------\x1b[0m\n\
delta     0.22.0      0.23.0\n\
openssl   Install     failed, re-run\n";
        let items = parse_scoop_status(sample);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "delta");
        assert_eq!(items[0].current_version.as_deref(), Some("0.22.0"));
        assert_eq!(items[0].latest_version.as_deref(), Some("0.23.0"));
    }

    #[test]
    fn ignores_scoop_warn_no_matches_found() {
        let sample = "WARN  No matches found.\nERROR  Something else\n";
        let items = parse_scoop_search(sample, "zzzqqq-no-such-pkg-12345");
        assert!(items.is_empty());
    }
}

