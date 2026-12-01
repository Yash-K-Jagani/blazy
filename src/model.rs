use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

pub const SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderId {
    Scoop,
    Winget,
    Choco,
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
    Npm,
    Pnpm,
    Yarn,
    Bun,
    Deno,
    Uv,
    Pip,
    Pipx,
    Cargo,
    Go,
    Dotnet,
    Gem,
    Composer,
    Luarocks,
    Dart,
    Cabal,
    Opam,
    Nimble,
    Cpanm,
    Vcpkg,
    Github,
}

impl ProviderId {
    pub const ALL: [ProviderId; 34] = [
        ProviderId::Scoop,
        ProviderId::Winget,
        ProviderId::Choco,
        ProviderId::Brew,
        ProviderId::Apt,
        ProviderId::Pacman,
        ProviderId::Dnf,
        ProviderId::Apk,
        ProviderId::Zypper,
        ProviderId::Nix,
        ProviderId::Mise,
        ProviderId::Flatpak,
        ProviderId::Snap,
        ProviderId::Pnpm,
        ProviderId::Npm,
        ProviderId::Yarn,
        ProviderId::Bun,
        ProviderId::Deno,
        ProviderId::Uv,
        ProviderId::Pip,
        ProviderId::Pipx,
        ProviderId::Cargo,
        ProviderId::Go,
        ProviderId::Dotnet,
        ProviderId::Gem,
        ProviderId::Composer,
        ProviderId::Luarocks,
        ProviderId::Dart,
        ProviderId::Cabal,
        ProviderId::Opam,
        ProviderId::Nimble,
        ProviderId::Cpanm,
        ProviderId::Vcpkg,
        ProviderId::Github,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ProviderId::Scoop => "scoop",
            ProviderId::Winget => "winget",
            ProviderId::Choco => "choco",
            ProviderId::Brew => "brew",
            ProviderId::Apt => "apt",
            ProviderId::Pacman => "pacman",
            ProviderId::Dnf => "dnf",
            ProviderId::Apk => "apk",
            ProviderId::Zypper => "zypper",
            ProviderId::Nix => "nix",
            ProviderId::Mise => "mise",
            ProviderId::Flatpak => "flatpak",
            ProviderId::Snap => "snap",
            ProviderId::Npm => "npm",
            ProviderId::Pnpm => "pnpm",
            ProviderId::Yarn => "yarn",
            ProviderId::Bun => "bun",
            ProviderId::Deno => "deno",
            ProviderId::Uv => "uv",
            ProviderId::Pip => "pip",
            ProviderId::Pipx => "pipx",
            ProviderId::Cargo => "cargo",
            ProviderId::Go => "go",
            ProviderId::Dotnet => "dotnet",
            ProviderId::Gem => "gem",
            ProviderId::Composer => "composer",
            ProviderId::Luarocks => "luarocks",
            ProviderId::Dart => "dart",
            ProviderId::Cabal => "cabal",
            ProviderId::Opam => "opam",
            ProviderId::Nimble => "nimble",
            ProviderId::Cpanm => "cpanm",
            ProviderId::Vcpkg => "vcpkg",
            ProviderId::Github => "github",
        }
    }

    pub fn category(&self) -> ProviderCategory {
        match self {
            ProviderId::Scoop
            | ProviderId::Winget
            | ProviderId::Choco
            | ProviderId::Brew
            | ProviderId::Apt
            | ProviderId::Pacman
            | ProviderId::Dnf
            | ProviderId::Apk
            | ProviderId::Zypper
            | ProviderId::Nix
            | ProviderId::Mise
            | ProviderId::Flatpak
            | ProviderId::Snap
            | ProviderId::Vcpkg
            | ProviderId::Github => ProviderCategory::System,
            ProviderId::Npm | ProviderId::Pnpm | ProviderId::Yarn | ProviderId::Bun | ProviderId::Deno => {
                ProviderCategory::Node
            }
            ProviderId::Uv | ProviderId::Pip | ProviderId::Pipx => ProviderCategory::Python,
            ProviderId::Cargo => ProviderCategory::Rust,
            ProviderId::Go => ProviderCategory::Go,
            ProviderId::Dotnet => ProviderCategory::Dotnet,
            ProviderId::Gem => ProviderCategory::Ruby,
            ProviderId::Composer => ProviderCategory::Php,
            ProviderId::Luarocks => ProviderCategory::Lua,
            ProviderId::Dart => ProviderCategory::Dart,
            ProviderId::Cabal => ProviderCategory::Haskell,
            ProviderId::Opam => ProviderCategory::Ocaml,
            ProviderId::Nimble => ProviderCategory::Nim,
            ProviderId::Cpanm => ProviderCategory::Perl,
        }
    }
}

impl fmt::Display for ProviderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ProviderId {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "scoop" => Ok(ProviderId::Scoop),
            "winget" => Ok(ProviderId::Winget),
            "choco" | "chocolatey" => Ok(ProviderId::Choco),
            "brew" | "homebrew" => Ok(ProviderId::Brew),
            "apt" | "apt-get" => Ok(ProviderId::Apt),
            "pacman" => Ok(ProviderId::Pacman),
            "dnf" => Ok(ProviderId::Dnf),
            "apk" => Ok(ProviderId::Apk),
            "zypper" => Ok(ProviderId::Zypper),
            "nix" => Ok(ProviderId::Nix),
            "mise" | "rtx" => Ok(ProviderId::Mise),
            "flatpak" => Ok(ProviderId::Flatpak),
            "snap" => Ok(ProviderId::Snap),
            "npm" => Ok(ProviderId::Npm),
            "pnpm" => Ok(ProviderId::Pnpm),
            "yarn" => Ok(ProviderId::Yarn),
            "bun" => Ok(ProviderId::Bun),
            "deno" => Ok(ProviderId::Deno),
            "uv" => Ok(ProviderId::Uv),
            "pip" | "pip3" => Ok(ProviderId::Pip),
            "pipx" => Ok(ProviderId::Pipx),
            "cargo" => Ok(ProviderId::Cargo),
            "go" | "golang" => Ok(ProviderId::Go),
            "dotnet" => Ok(ProviderId::Dotnet),
            "gem" | "rubygems" => Ok(ProviderId::Gem),
            "composer" => Ok(ProviderId::Composer),
            "luarocks" => Ok(ProviderId::Luarocks),
            "dart" | "pub" => Ok(ProviderId::Dart),
            "cabal" | "haskell" => Ok(ProviderId::Cabal),
            "opam" | "ocaml" => Ok(ProviderId::Opam),
            "nimble" | "nim" => Ok(ProviderId::Nimble),
            "cpanm" | "cpan" | "perl" => Ok(ProviderId::Cpanm),
            "vcpkg" => Ok(ProviderId::Vcpkg),
            "github" | "gh-release" => Ok(ProviderId::Github),
            other => Err(format!("unknown provider '{other}'")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderCategory {
    System,
    Node,
    Python,
    Rust,
    Go,
    Dotnet,
    Ruby,
    Php,
    Lua,
    Dart,
    Haskell,
    Ocaml,
    Nim,
    Perl,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub supports_search: bool,
    pub supports_list: bool,
    pub supports_update_all: bool,
    pub supports_json: bool,
    pub may_require_elevation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderStatus {
    pub id: ProviderId,
    pub display_name: String,
    pub category: ProviderCategory,
    pub available: bool,
    pub version: Option<String>,
    pub executable: Option<String>,
    pub capabilities: ProviderCapabilities,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageCandidate {
    pub provider: ProviderId,
    pub id: String,
    pub name: String,
    pub version: Option<String>,
    pub description: Option<String>,
    pub exact_match: bool,
    pub score: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPackage {
    pub provider: ProviderId,
    pub id: String,
    pub name: String,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutdatedPackage {
    pub provider: ProviderId,
    pub id: String,
    pub name: String,
    pub current_version: Option<String>,
    pub latest_version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionKind {
    Add,
    Remove,
    Update,
}

impl fmt::Display for ActionKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ActionKind::Add => f.write_str("add"),
            ActionKind::Remove => f.write_str("remove"),
            ActionKind::Update => f.write_str("update"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionPlan {
    pub action: ActionKind,
    pub target: String,
    pub provider: ProviderId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_provider: Option<String>,
    pub command: String,
    pub args: Vec<String>,
    pub requires_elevation: bool,
    pub reversible: bool,
    pub notes: Vec<String>,
}

impl ExecutionPlan {
    pub fn provider_label(&self) -> &str {
        self.custom_provider
            .as_deref()
            .unwrap_or_else(|| self.provider.as_str())
    }

    pub fn command_line(&self) -> String {
        if self.args.is_empty() {
            self.command.clone()
        } else {
            format!("{} {}", self.command, self.args.join(" "))
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionResult {
    pub plan: ExecutionPlan,
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub duration_ms: u128,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_binary: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageTarget {
    pub explicit_provider: Option<ProviderId>,
    pub name: String,
    pub version: Option<String>,
}

impl PackageTarget {
    /// Parses targets like `ripgrep`, `scoop:ripgrep`, `npm:typescript@5.8.0`.
    pub fn parse(raw: &str) -> Result<Self, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("package target cannot be empty".to_string());
        }

        let (explicit_provider, rest) = if let Some((prefix, after)) = trimmed.split_once(':') {
            if prefix.is_empty() || after.is_empty() {
                return Err(format!("invalid target syntax '{trimmed}'"));
            }
            (Some(ProviderId::from_str(prefix)?), after)
        } else {
            (None, trimmed)
        };

        // Preserve scoped npm packages like `@biomejs/biome` or `@biomejs/biome@1.9.4`
        let (name, version) = if let Some(stripped) = rest.strip_prefix('@') {
            if let Some((pkg, ver)) = stripped.split_once('@') {
                if ver.is_empty() {
                    return Err(format!("empty version in target '{trimmed}'"));
                }
                (format!("@{pkg}"), Some(ver.to_string()))
            } else {
                (rest.to_string(), None)
            }
        } else if let Some((pkg, ver)) = rest.split_once('@') {
            if pkg.is_empty() || ver.is_empty() {
                return Err(format!("invalid versioned target '{trimmed}'"));
            }
            (pkg.to_string(), Some(ver.to_string()))
        } else {
            (rest.to_string(), None)
        };

        Ok(Self {
            explicit_provider,
            name,
            version,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructuredError {
    pub code: String,
    pub message: String,
    pub remediation: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiEnvelope<T: Serialize> {
    pub schema_version: &'static str,
    pub ok: bool,
    pub data: Option<T>,
    pub warnings: Vec<String>,
    pub error: Option<StructuredError>,
}

impl<T: Serialize> ApiEnvelope<T> {
    pub fn success(data: T, warnings: Vec<String>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            ok: true,
            data: Some(data),
            warnings,
            error: None,
        }
    }

    pub fn failure(
        code: impl Into<String>,
        message: impl Into<String>,
        remediation: Option<String>,
    ) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            ok: false,
            data: None,
            warnings: Vec::new(),
            error: Some(StructuredError {
                code: code.into(),
                message: message.into(),
                remediation,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_plain_and_explicit_targets() {
        let t = PackageTarget::parse("ripgrep").unwrap();
        assert_eq!(t.explicit_provider, None);
        assert_eq!(t.name, "ripgrep");
        assert_eq!(t.version, None);

        let t = PackageTarget::parse("scoop:fd@10.2.0").unwrap();
        assert_eq!(t.explicit_provider, Some(ProviderId::Scoop));
        assert_eq!(t.name, "fd");
        assert_eq!(t.version.as_deref(), Some("10.2.0"));
    }

    #[test]
    fn parse_scoped_npm_targets() {
        let t = PackageTarget::parse("npm:@biomejs/biome").unwrap();
        assert_eq!(t.explicit_provider, Some(ProviderId::Npm));
        assert_eq!(t.name, "@biomejs/biome");
        assert_eq!(t.version, None);

        let t = PackageTarget::parse("pnpm:@biomejs/biome@1.9.4").unwrap();
        assert_eq!(t.explicit_provider, Some(ProviderId::Pnpm));
        assert_eq!(t.name, "@biomejs/biome");
        assert_eq!(t.version.as_deref(), Some("1.9.4"));
    }

    #[test]
    fn reject_invalid_targets() {
        assert!(PackageTarget::parse("").is_err());
        assert!(PackageTarget::parse("unknown:pkg").is_err());
        assert!(PackageTarget::parse("scoop:").is_err());
        assert!(PackageTarget::parse("npm:pkg@").is_err());
    }
}

