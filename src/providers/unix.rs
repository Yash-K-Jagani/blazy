use crate::model::{
    ActionKind, ExecutionPlan, InstalledPackage, PackageCandidate, PackageTarget,
    ProviderCapabilities, ProviderId,
};
use crate::providers::exec::{find_executable, run_command, strip_ansi};
use crate::providers::{score_match, Provider};
use async_trait::async_trait;

#[derive(Clone, Copy)]
pub enum UnixKind {
    Brew,
    Apt,
    Pacman,
    Dnf,
    Apk,
    Zypper,
    Nix,
    Mise,
    Flatpak,
    Snap,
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
            UnixKind::Apk => ProviderId::Apk,
            UnixKind::Zypper => ProviderId::Zypper,
            UnixKind::Nix => ProviderId::Nix,
            UnixKind::Mise => ProviderId::Mise,
            UnixKind::Flatpak => ProviderId::Flatpak,
            UnixKind::Snap => ProviderId::Snap,
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            UnixKind::Brew => "Homebrew",
            UnixKind::Apt => "APT (Debian/Ubuntu)",
            UnixKind::Pacman => "Pacman (Arch)",
            UnixKind::Dnf => "DNF (Fedora/RHEL)",
            UnixKind::Apk => "APK (Alpine Linux)",
            UnixKind::Zypper => "Zypper (openSUSE)",
            UnixKind::Nix => "Nix (profiles)",
            UnixKind::Mise => "mise (polyglot runtime manager)",
            UnixKind::Flatpak => "Flatpak",
            UnixKind::Snap => "Snapcraft",
        }
    }

    fn detect_bin(self) -> &'static str {
        match self {
            UnixKind::Brew => "brew",
            UnixKind::Apt => "apt-get",
            UnixKind::Pacman => "pacman",
            UnixKind::Dnf => "dnf",
            UnixKind::Apk => "apk",
            UnixKind::Zypper => "zypper",
            UnixKind::Nix => "nix",
            UnixKind::Mise => "mise",
            UnixKind::Flatpak => "flatpak",
            UnixKind::Snap => "snap",
        }
    }

    fn needs_elevation(self) -> bool {
        matches!(
            self,
            UnixKind::Apt
                | UnixKind::Pacman
                | UnixKind::Dnf
                | UnixKind::Apk
                | UnixKind::Zypper
                | UnixKind::Snap
        )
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
            UnixKind::Apk => &["apk"],
            UnixKind::Zypper => &["zypper"],
            UnixKind::Nix => &["nix"],
            UnixKind::Mise => &["mise"],
            UnixKind::Flatpak => &["flatpak"],
            UnixKind::Snap => &["snap"],
        }
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            supports_search: !matches!(self.kind, UnixKind::Mise),
            supports_list: true,
            supports_update_all: true,
            supports_json: false,
            may_require_elevation: self.kind.needs_elevation(),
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
            UnixKind::Apk => {
                let bin = find_executable(&["apk"]).ok_or_else(|| "apk not found".to_string())?;
                let out = run_command(&bin, &["search".into(), query.into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_apk_search(&out.stdout, query))
            }
            UnixKind::Zypper => {
                let bin = find_executable(&["zypper"]).ok_or_else(|| "zypper not found".to_string())?;
                let out = run_command(&bin, &["search".into(), query.into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_zypper_search(&out.stdout, query))
            }
            UnixKind::Nix => {
                let bin = find_executable(&["nix"]).ok_or_else(|| "nix not found".to_string())?;
                let out = run_command(
                    &bin,
                    &["search".into(), "nixpkgs".into(), query.into(), "--json".into()],
                    timeout_secs,
                )
                .await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_nix_search(&out.stdout, query))
            }
            UnixKind::Mise => Ok(Vec::new()),
            UnixKind::Flatpak => {
                let bin = find_executable(&["flatpak"]).ok_or_else(|| "flatpak not found".to_string())?;
                let out = run_command(&bin, &["search".into(), query.into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_flatpak_search(&out.stdout, query))
            }
            UnixKind::Snap => {
                let bin = find_executable(&["snap"]).ok_or_else(|| "snap not found".to_string())?;
                let out = run_command(&bin, &["find".into(), query.into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_snap_find(&out.stdout, query))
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
            UnixKind::Apk => {
                let bin = find_executable(&["apk"]).ok_or_else(|| "apk not found".to_string())?;
                let out = run_command(&bin, &["info".into(), "-v".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_apk_info(&out.stdout))
            }
            UnixKind::Zypper => {
                let bin = find_executable(&["zypper"]).ok_or_else(|| "zypper not found".to_string())?;
                let out = run_command(&bin, &["packages".into(), "--installed-only".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_zypper_search(&out.stdout, "")
                    .into_iter()
                    .map(|c| InstalledPackage {
                        provider: ProviderId::Zypper,
                        id: c.id,
                        name: c.name,
                        version: c.version,
                    })
                    .collect())
            }
            UnixKind::Nix => {
                let bin = find_executable(&["nix"]).ok_or_else(|| "nix not found".to_string())?;
                let out = run_command(&bin, &["profile".into(), "list".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_nix_profile_list(&out.stdout))
            }
            UnixKind::Mise => {
                let bin = find_executable(&["mise"]).ok_or_else(|| "mise not found".to_string())?;
                let out = run_command(&bin, &["ls".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(parse_mise_ls(&out.stdout))
            }
            UnixKind::Flatpak => {
                let bin = find_executable(&["flatpak"]).ok_or_else(|| "flatpak not found".to_string())?;
                let out = run_command(&bin, &["list".into(), "--app".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
                }
                Ok(out
                    .stdout
                    .lines()
                    .filter_map(|line| {
                        let cols: Vec<&str> = line.split('\t').collect();
                        if cols.len() >= 2 {
                            Some(InstalledPackage {
                                provider: ProviderId::Flatpak,
                                id: cols[1].trim().to_string(),
                                name: cols[0].trim().to_string(),
                                version: cols.get(2).map(|v| v.trim().to_string()),
                            })
                        } else {
                            None
                        }
                    })
                    .collect())
            }
            UnixKind::Snap => {
                let bin = find_executable(&["snap"]).ok_or_else(|| "snap not found".to_string())?;
                let out = run_command(&bin, &["list".into()], timeout_secs).await?;
                if !out.success() {
                    return Ok(Vec::new());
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
                            provider: ProviderId::Snap,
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
            UnixKind::Apk => {
                let mut args = vec![bin.to_string()];
                match action {
                    ActionKind::Add => args.extend(["add".into(), target.name.clone()]),
                    ActionKind::Remove => args.extend(["del".into(), target.name.clone()]),
                    ActionKind::Update => {
                        if target.name == "*" {
                            args.push("upgrade".into());
                        } else {
                            args.extend(["upgrade".into(), target.name.clone()]);
                        }
                    }
                }
                ("sudo".to_string(), args)
            }
            UnixKind::Zypper => {
                let mut args = vec![bin.to_string()];
                match action {
                    ActionKind::Add => args.extend(["install".into(), "-y".into(), target.name.clone()]),
                    ActionKind::Remove => args.extend(["remove".into(), "-y".into(), target.name.clone()]),
                    ActionKind::Update => {
                        if target.name == "*" {
                            args.extend(["update".into(), "-y".into()]);
                        } else {
                            args.extend(["update".into(), "-y".into(), target.name.clone()]);
                        }
                    }
                }
                ("sudo".to_string(), args)
            }
            UnixKind::Nix => {
                let cmd = find_executable(&["nix"]).unwrap_or_else(|| "nix".to_string());
                let args = match action {
                    ActionKind::Add => vec!["profile".into(), "install".into(), format!("nixpkgs#{}", target.name)],
                    ActionKind::Remove => vec!["profile".into(), "remove".into(), target.name.clone()],
                    ActionKind::Update => {
                        if target.name == "*" {
                            vec!["profile".into(), "upgrade".into(), "--all".into()]
                        } else {
                            vec!["profile".into(), "upgrade".into(), target.name.clone()]
                        }
                    }
                };
                (cmd, args)
            }
            UnixKind::Mise => {
                let cmd = find_executable(&["mise"]).unwrap_or_else(|| "mise".to_string());
                let spec = match &target.version {
                    Some(v) => format!("{}@{v}", target.name),
                    None => target.name.clone(),
                };
                let args = match action {
                    ActionKind::Add => vec!["use".into(), "-g".into(), spec],
                    ActionKind::Remove => vec!["uninstall".into(), target.name.clone()],
                    ActionKind::Update => {
                        if target.name == "*" {
                            vec!["upgrade".into()]
                        } else {
                            vec!["upgrade".into(), target.name.clone()]
                        }
                    }
                };
                (cmd, args)
            }
            UnixKind::Flatpak => {
                let cmd = find_executable(&["flatpak"]).unwrap_or_else(|| "flatpak".to_string());
                let args = match action {
                    ActionKind::Add => vec!["install".into(), "-y".into(), target.name.clone()],
                    ActionKind::Remove => vec!["uninstall".into(), "-y".into(), target.name.clone()],
                    ActionKind::Update => {
                        if target.name == "*" {
                            vec!["update".into(), "-y".into()]
                        } else {
                            vec!["update".into(), "-y".into(), target.name.clone()]
                        }
                    }
                };
                (cmd, args)
            }
            UnixKind::Snap => {
                let mut args = vec![bin.to_string()];
                match action {
                    ActionKind::Add => args.extend(["install".into(), target.name.clone()]),
                    ActionKind::Remove => args.extend(["remove".into(), target.name.clone()]),
                    ActionKind::Update => {
                        if target.name == "*" {
                            args.push("refresh".into());
                        } else {
                            args.extend(["refresh".into(), target.name.clone()]);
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
            custom_provider: None,
            reversible: true,
            notes: vec![format!("{} provider", self.display_name())],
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

pub fn parse_flatpak_search(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    stdout
        .lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 3 {
                return None;
            }
            let name = cols[0].trim();
            let desc = cols[1].trim();
            let id = cols[2].trim();
            let (exact_match, score) = score_match(id, name, query, 76);
            Some(PackageCandidate {
                provider: ProviderId::Flatpak,
                id: id.to_string(),
                name: name.to_string(),
                version: cols.get(3).map(|v| v.trim().to_string()),
                description: Some(desc.to_string()),
                exact_match,
                score,
            })
        })
        .collect()
}

pub fn parse_snap_find(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    stdout
        .lines()
        .skip(1)
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() < 2 {
                return None;
            }
            let name = cols[0];
            let version = cols[1];
            let (exact_match, score) = score_match(name, name, query, 76);
            Some(PackageCandidate {
                provider: ProviderId::Snap,
                id: name.to_string(),
                name: name.to_string(),
                version: Some(version.to_string()),
                description: None,
                exact_match,
                score,
            })
        })
        .collect()
}

fn parse_nix_search(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    let clean = strip_ansi(stdout);
    let Ok(map) =
        serde_json::from_str::<std::collections::HashMap<String, serde_json::Value>>(&clean)
    else {
        return Vec::new();
    };
    map.into_iter()
        .take(15)
        .map(|(attr, val)| {
            let name = val
                .get("pname")
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| attr.rsplit('.').next().unwrap_or(&attr))
                .to_string();
            let version = val
                .get("version")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let description = val
                .get("description")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let (exact_match, score) = score_match(&name, &name, query, 82);
            PackageCandidate {
                provider: ProviderId::Nix,
                id: name.clone(),
                name,
                version,
                description,
                exact_match,
                score,
            }
        })
        .collect()
}

fn parse_nix_profile_list(stdout: &str) -> Vec<InstalledPackage> {
    let clean = strip_ansi(stdout);
    let named = clean
        .lines()
        .any(|line| line.trim_start().starts_with("Name:"));
    clean
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let name = if named {
                line.strip_prefix("Name:")?.split_whitespace().next()?
            } else {
                // Older profiles list a flake attribute or an indexed flake reference.
                let attr = if let Some(attr) = line.strip_prefix("Flake attribute:") {
                    attr.trim()
                } else {
                    let mut fields = line.split_whitespace();
                    fields.next()?.parse::<usize>().ok()?;
                    fields.next()?.split_once('#')?.1
                };
                attr.rsplit('.').next().filter(|name| !name.is_empty())?
            };
            Some(InstalledPackage {
                provider: ProviderId::Nix,
                id: name.to_string(),
                name: name.to_string(),
                version: None,
            })
        })
        .collect()
}

pub fn parse_mise_ls(stdout: &str) -> Vec<InstalledPackage> {
    strip_ansi(stdout)
        .lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            if cols.len() >= 2 && cols[0] != "Tool" {
                Some(InstalledPackage {
                    provider: ProviderId::Mise,
                    id: cols[0].to_string(),
                    name: cols[0].to_string(),
                    version: Some(cols[1].to_string()),
                })
            } else {
                None
            }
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

    #[test]
    fn parses_flatpak_snap_and_mise_outputs() {
        let fp = "GIMP\tCreate images\torg.gimp.GIMP\t2.10\n";
        let f = parse_flatpak_search(fp, "gimp");
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].id, "org.gimp.GIMP");

        let sn = "Name   Version   Publisher  Notes  Summary\nripgrep 14.1.1   user       -      Search tool\n";
        let s = parse_snap_find(sn, "ripgrep");
        assert_eq!(s.len(), 1);
        assert!(s[0].exact_match);

        let ms = "node  22.11.0  ~/.config/mise/config.toml\npython  3.12.7\n";
        let m = parse_mise_ls(ms);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].name, "node");
        assert_eq!(m[0].version.as_deref(), Some("22.11.0"));
    }

    #[test]
    fn empty_or_invalid_nix_and_mise_output_has_no_packages() {
        for text in ["", "  \n", "{}", "not-json"] {
            assert!(parse_nix_search(text, "fd").is_empty());
        }
        assert!(parse_nix_profile_list("").is_empty());
        assert!(parse_mise_ls("").is_empty());
    }

    #[test]
    fn nix_search_handles_missing_fields_and_highlighting() {
        let text = r#"{
            "legacyPackages.x86_64-linux.fd": {"pname":"fd", "version":"10.2.0", "description":"Find files"},
            "legacyPackages.x86_64-linux.ripgrep": {}
        }"#;
        let results = parse_nix_search(&format!("\x1b[1m{text}\x1b[0m"), "fd");
        assert_eq!(results.len(), 2);
        let fd = results.iter().find(|item| item.id == "fd").unwrap();
        assert_eq!(fd.provider, ProviderId::Nix);
        assert!(fd.exact_match);
        assert_eq!(fd.version.as_deref(), Some("10.2.0"));
        assert_eq!(fd.description.as_deref(), Some("Find files"));
        let rg = results.iter().find(|item| item.id == "ripgrep").unwrap();
        assert!(!rg.exact_match);
        assert_eq!(rg.version, None);
        assert_eq!(rg.description, None);
    }

    #[test]
    fn nix_profile_list_ignores_metadata_and_missing_names() {
        let text = "\x1b[1mName:\x1b[0m  \x1b[32mfd\x1b[0m\n\
                    Flake attribute: legacyPackages.x86_64-linux.fd\n\
                    Original flake URL: flake:nixpkgs\n\
                    Store paths: /nix/store/abc-fd-10.2.0\n\n\
                    Name:  \n\
                    Store paths: /nix/store/missing-name\n\n\
                    Name: ripgrep\n";
        let packages = parse_nix_profile_list(text);
        assert_eq!(packages.len(), 2);
        assert_eq!(packages[0].provider, ProviderId::Nix);
        assert_eq!(packages[0].id, "fd");
        assert_eq!(packages[0].version, None);
        assert_eq!(packages[1].name, "ripgrep");
    }

    #[test]
    fn nix_profile_list_reads_older_flake_references() {
        for text in [
            "Index: 0\nFlake attribute: legacyPackages.x86_64-linux.fd\n",
            "0 flake:nixpkgs#legacyPackages.x86_64-linux.fd github:NixOS/nixpkgs/rev#legacyPackages.x86_64-linux.fd /nix/store/abc-fd\n",
        ] {
            let packages = parse_nix_profile_list(text);
            assert_eq!(packages.len(), 1);
            assert_eq!(packages[0].name, "fd");
        }
    }

    #[test]
    fn mise_ls_skips_colored_headers_and_rows_without_versions() {
        let text = "\x1b[1mTool  Version  Source\x1b[0m\n\
                    \x1b[36mnode\x1b[0m  \x1b[32m22.11.0\x1b[0m  ~/mise.toml\n\
                    python\n";
        let packages = parse_mise_ls(text);
        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].provider, ProviderId::Mise);
        assert_eq!(packages[0].id, "node");
        assert_eq!(packages[0].version.as_deref(), Some("22.11.0"));
    }

    #[test]
    fn parses_apk_and_zypper_outputs() {
        let apk_s = "ripgrep-14.1.1-r0\nfd-10.2.0-r1\n";
        let res = parse_apk_search(apk_s, "ripgrep");
        assert_eq!(res.len(), 2);
        assert_eq!(res[0].name, "ripgrep");
        assert_eq!(res[0].version.as_deref(), Some("14.1.1-r0"));

        let zyp = "S | Name | Summary | Type\n--+------+---------+-----\ni | ripgrep | Search tool | package\n";
        let z = parse_zypper_search(zyp, "ripgrep");
        assert_eq!(z.len(), 1);
        assert_eq!(z[0].name, "ripgrep");
    }
}

pub fn parse_apk_search(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                return None;
            }
            let parts: Vec<&str> = trimmed.rsplitn(3, '-').collect();
            let (name, ver) = if parts.len() == 3 {
                (parts[2], Some(format!("{}-{}", parts[1], parts[0])))
            } else {
                (trimmed, None)
            };
            let (exact_match, score) = score_match(name, name, query, 82);
            Some(PackageCandidate {
                provider: ProviderId::Apk,
                id: name.to_string(),
                name: name.to_string(),
                version: ver,
                description: None,
                exact_match,
                score,
            })
        })
        .collect()
}

pub fn parse_apk_info(stdout: &str) -> Vec<InstalledPackage> {
    parse_apk_search(stdout, "")
        .into_iter()
        .map(|c| InstalledPackage {
            provider: ProviderId::Apk,
            id: c.id,
            name: c.name,
            version: c.version,
        })
        .collect()
}

pub fn parse_zypper_search(stdout: &str, query: &str) -> Vec<PackageCandidate> {
    stdout
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("S ") || trimmed.starts_with("--") || !trimmed.contains('|') {
                return None;
            }
            let cols: Vec<&str> = trimmed.split('|').map(str::trim).collect();
            if cols.len() < 3 {
                return None;
            }
            let name = cols[1];
            let desc = cols[2];
            let (exact_match, score) = score_match(name, name, query, 80);
            Some(PackageCandidate {
                provider: ProviderId::Zypper,
                id: name.to_string(),
                name: name.to_string(),
                version: None,
                description: if desc.is_empty() { None } else { Some(desc.to_string()) },
                exact_match,
                score,
            })
        })
        .collect()
}
