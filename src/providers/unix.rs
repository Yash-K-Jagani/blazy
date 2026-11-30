use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, PackageCandidate, PackageTarget,
    ProviderCapabilities, ProviderId, ProviderStatus,
};
use crate::providers::exec::{find_executable, first_non_empty_line, run_command};
use crate::providers::{score_match, Provider};
use async_trait::async_trait;

#[derive(Clone, Copy)]
pub enum UnixKind {
    Brew,
    Apt,
    Pacman,
    Dnf,
}

pub struct UnixProvider {
    pub kind: UnixKind,
}

impl UnixKind {
    fn id(self) -> ProviderId {
        match self {
            UnixKind::Brew => ProviderId::Brew,
            UnixKind::Apt => ProviderId::Apt,
            UnixKind::Pacman => ProviderId::Pacman,
            UnixKind::Dnf => ProviderId::Dnf,
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            UnixKind::Brew => "Homebrew",
            UnixKind::Apt => "APT (Debian/Ubuntu)",
            UnixKind::Pacman => "Pacman (Arch)",
            UnixKind::Dnf => "DNF (Fedora/RHEL)",
        }
    }

    fn detect_bin(self) -> &'static str {
        match self {
            UnixKind::Brew => "brew",
            UnixKind::Apt => "apt-get",
            UnixKind::Pacman => "pacman",
            UnixKind::Dnf => "dnf",
        }
    }

    fn needs_elevation(self) -> bool {
        !matches!(self, UnixKind::Brew)
    }
}

#[async_trait]
impl Provider for UnixProvider {
    fn id(&self) -> ProviderId {
        self.kind.id()
    }

    fn display_name(&self) -> &'static str {
        self.kind.display_name()
    }

    fn bin_candidates(&self) -> &'static [&'static str] {
        match self.kind {
            UnixKind::Brew => &["brew"],
            UnixKind::Apt => &["apt-get"],
            UnixKind::Pacman => &["pacman"],
            UnixKind::Dnf => &["dnf"],
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_search: true,
            supports_list: true,
            supports_update_all: true,
            supports_json: false,
            may_require_elevation: self.kind.needs_elevation(),
        }
    }

    async fn detect(&self) -> ProviderStatus {
        let exe = find_executable(&[self.kind.detect_bin()]);
        let mut notes = Vec::new();
        let version = if let Some(ref bin) = exe {
            match run_command(bin, &["--version".to_string()], 10).await {
                Ok(out) if out.success() => first_non_empty_line(&out.stdout),
                Ok(out) => {
                    notes.push(format!("--version exited with {:?}", out.exit_code));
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
        match self.kind {
            UnixKind::Brew => {
                let bin = find_executable(&["brew"]).ok_or_else(|| "brew not found".to_string())?;
                let out = run_command(&bin, &["search".to_string(), query.to_string()], timeout_secs).await?;
                if !out.success() && out.stdout.trim().is_empty() {
                    return Err(format!("brew search failed: {}", out.stderr.trim()));
                }
                Ok(parse_brew_search(&out.stdout, query))
            }
            UnixKind::Apt => {
                let bin = find_executable(&["apt-cache"]).ok_or_else(|| "apt-cache not found".to_string())?;
                let out = run_command(&bin, &["search".to_string(), query.to_string()], timeout_secs).await?;
                if !out.success() {
                    return Err(format!("apt-cache search failed: {}", out.stderr.trim()));
                }
                Ok(parse_apt_search(&out.stdout, query))
            }
            UnixKind::Pacman => {
                let bin = find_executable(&["pacman"]).ok_or_else(|| "pacman not found".to_string())?;
                let out = run_command(&bin, &["-Ss".to_string(), query.to_string()], timeout_secs).await?;
                if !out.success() && out.stdout.trim().is_empty() {
                    return Ok(Vec::new());
                }
                Ok(parse_pacman_search(&out.stdout, query))
            }
            UnixKind::Dnf => {
                let bin = find_executable(&["dnf"]).ok_or_else(|| "dnf not found".to_string())?;
                let out = run_command(&bin, &["search".to_string(), query.to_string()], timeout_secs).await?;
                if !out.success() && out.stdout.trim().is_empty() {
                    return Ok(Vec::new());
                }
                Ok(parse_dnf_search(&out.stdout, query))
            }
        }
    }

    async fn list(&self, timeout_secs: u64) -> Result<Vec<InstalledPackage>, String> {
        match self.kind {
            UnixKind::Brew => {
                let bin = find_executable(&["brew"]).ok_or_else(|| "brew not found".to_string())?;
                let out = run_command(&bin, &["list".to_string(), "--versions".to_string()], timeout_secs).await?;
                if !out.success() {
                    return Err(format!("brew list failed: {}", out.stderr.trim()));
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let mut cols = line.split_whitespace();
                        let name = cols.next()?;
                        let ver = cols.next().map(ToString::to_string);
                        Some(InstalledPackage {
                            provider: ProviderId::Brew,
                            id: name.to_string(),
                            name: name.to_string(),
                            version: ver,
                        })
                    })
                    .collect())
            }
            UnixKind::Apt => {
                let bin = find_executable(&["dpkg-query"]).ok_or_else(|| "dpkg-query not found".to_string())?;
                let out = run_command(
                    &bin,
                    &["-W".to_string(), "-f=${Package}\t${Version}\n".to_string()],
                    timeout_secs,
                )
                .await?;
                if !out.success() {
                    return Err(format!("dpkg-query failed: {}", out.stderr.trim()));
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let (name, ver) = line.split_once('\t')?;
                        Some(InstalledPackage {
                            provider: ProviderId::Apt,
                            id: name.to_string(),
                            name: name.to_string(),
                            version: Some(ver.to_string()),
                        })
                    })
                    .collect())
            }
            UnixKind::Pacman => {
                let bin = find_executable(&["pacman"]).ok_or_else(|| "pacman not found".to_string())?;
                let out = run_command(&bin, &["-Q".to_string()], timeout_secs).await?;
                if !out.success() {
                    return Err(format!("pacman -Q failed: {}", out.stderr.trim()));
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let mut cols = line.split_whitespace();
                        let name = cols.next()?;
                        let ver = cols.next().map(ToString::to_string);
                        Some(InstalledPackage {
                            provider: ProviderId::Pacman,
                            id: name.to_string(),
                            name: name.to_string(),
                            version: ver,
                        })
                    })
                    .collect())
            }
            UnixKind::Dnf => {
                let bin = find_executable(&["dnf"]).ok_or_else(|| "dnf not found".to_string())?;
                let out = run_command(&bin, &["list".to_string(), "--installed".to_string()], timeout_secs).await?;
                if !out.success() {
                    return Err(format!("dnf list failed: {}", out.stderr.trim()));
                }
                Ok(out
                    .stdout
                    .lines()
                    .skip(1)
                    .filter_map(|line| {
                        let mut cols = line.split_whitespace();
                        let name = cols.next()?;
                        let ver = cols.next().map(ToString::to_string);
                        Some(InstalledPackage {
                            provider: ProviderId::Dnf,
                            id: name.to_string(),
                            name: name.to_string(),
                            version: ver,
                        })
                    })
                    .collect())
            }
        }
    }

    fn plan(&self, action: ActionKind, target: &PackageTarget) -> Result<ExecutionPlan, String> {
        let bin = self.kind.detect_bin();
        let (command, args) = match self.kind {
            UnixKind::Brew => {
                let cmd = find_executable(&["brew"]).unwrap_or_else(|| "brew".to_string());
                let args = match action {
                    ActionKind::Add => vec!["install".to_string(), target.name.clone()],
                    ActionKind::Remove => vec!["uninstall".to_string(), target.name.clone()],
                    ActionKind::Update => {
                        if target.name == "*" {
                            vec!["upgrade".to_string()]
                        } else {
                            vec!["upgrade".to_string(), target.name.clone()]
                        }
                    }
                };
                (cmd, args)
            }
            UnixKind::Apt => {
                let mut args = vec![bin.to_string()];
                match action {
                    ActionKind::Add => args.extend(["install".into(), "-y".into(), target.name.clone()]),
                    ActionKind::Remove => args.extend(["remove".into(), "-y".into(), target.name.clone()]),
                    ActionKind::Update => {
                        if target.name == "*" {
                            args.extend(["upgrade".into(), "-y".into()]);
                        } else {
                            args.extend(["install".into(), "--only-upgrade".into(), "-y".into(), target.name.clone()]);
                        }
                    }
                }
                ("sudo".to_string(), args)
            }
            UnixKind::Pacman => {
                let mut args = vec![bin.to_string()];
                match action {
                    ActionKind::Add => args.extend(["-S".into(), "--noconfirm".into(), target.name.clone()]),
                    ActionKind::Remove => args.extend(["-R".into(), "--noconfirm".into(), target.name.clone()]),
                    ActionKind::Update => {
                        if target.name == "*" {
                            args.extend(["-Syu".into(), "--noconfirm".into()]);
                        } else {
                            args.extend(["-S".into(), "--noconfirm".into(), target.name.clone()]);
                        }
                    }
                }
                ("sudo".to_string(), args)
            }
            UnixKind::Dnf => {
                let mut args = vec![bin.to_string()];
                match action {
                    ActionKind::Add => args.extend(["install".into(), "-y".into(), target.name.clone()]),
                    ActionKind::Remove => args.extend(["remove".into(), "-y".into(), target.name.clone()]),
                    ActionKind::Update => {
                        if target.name == "*" {
                            args.extend(["upgrade".into(), "-y".into()]);
                        } else {
                            args.extend(["upgrade".into(), "-y".into(), target.name.clone()]);
                        }
                    }
                }
                ("sudo".to_string(), args)
            }
        };

        Ok(ExecutionPlan {
            action,
            target: target.name.clone(),
            provider: self.id(),
            command,
            args,
            requires_elevation: self.kind.needs_elevation(),
            reversible: true,
            notes: vec![format!("Cross-platform {} provider", self.display_name())],
        })
    }
}

pub fn parse_brew_search(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("==>"))
        .flat_map(|line| line.split_whitespace())
        .map(|name| {
            let (exact_match, score) = score_match(name, name, query, 90);
            PackageCandidate {
                provider: ProviderId::Brew,
                id: name.to_string(),
                name: name.to_string(),
                version: None,
                description: None,
                exact_match,
                score,
            }
        })
        .collect()
}

pub fn parse_apt_search(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    stdout
        .lines()
        .filter_map(|line| {
            let (name, desc) = line.split_once(" - ")?;
            let name = name.trim();
            let (exact_match, score) = score_match(name, name, query, 82);
            Some(PackageCandidate {
                provider: ProviderId::Apt,
                id: name.to_string(),
                name: name.to_string(),
                version: None,
                description: Some(desc.trim().to_string()),
                exact_match,
                score,
            })
        })
        .collect()
}

pub fn parse_pacman_search(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    let mut results = Vec::new();
    for line in stdout.lines() {
        if line.starts_with(' ') || line.trim().is_empty() {
            continue;
        }
        // Format: `extra/ripgrep 14.1.1-1`
        let mut cols = line.split_whitespace();
        let Some(repo_name) = cols.next() else { continue };
        let name = repo_name.split('/').nth(1).unwrap_or(repo_name);
        let version = cols.next().map(ToString::to_string);
        let (exact_match, score) = score_match(name, name, query, 84);
        results.push(PackageCandidate {
            provider: ProviderId::Pacman,
            id: name.to_string(),
            name: name.to_string(),
            version,
            description: None,
            exact_match,
            score,
        });
    }
    results
}

fn parse_dnf_search(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('=') || trimmed.starts_with("Last metadata") {
                return None;
            }
            let (pkg_arch, desc) = trimmed.split_once(" : ")?;
            let name = pkg_arch.split('.').next().unwrap_or(pkg_arch).trim();
            let (exact_match, score) = score_match(name, name, query, 80);
            Some(PackageCandidate {
                provider: ProviderId::Dnf,
                id: name.to_string(),
                name: name.to_string(),
                version: None,
                description: Some(desc.trim().to_string()),
                exact_match,
                score,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_brew_apt_pacman_search() {
        let brew = "==> Formulae\nripgrep   ripgrep-all\n";
        let b = parse_brew_search(brew, "ripgrep");
        assert_eq!(b.len(), 2);
        assert!(b[0].exact_match);

        let apt = "ripgrep - Recursively searches directories for a regex pattern\n";
        let a = parse_apt_search(apt, "ripgrep");
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].name, "ripgrep");

        let pac = "extra/ripgrep 14.1.1-1\n    A search tool\n";
        let p = parse_pacman_search(pac, "ripgrep");
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].version.as_deref(), Some("14.1.1-1"));
    }
}
