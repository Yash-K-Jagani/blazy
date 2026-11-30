use crate::config::BlazyConfig;
use crate::model::{PackageCandidate, ProviderId};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DynamicCatalogMapping {
    pub provider: ProviderId,
    pub package_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DynamicCatalogEntry {
    pub canonical: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub binary: String,
    pub summary: String,
    pub mappings: Vec<DynamicCatalogMapping>,
}

static USER_CATALOG: OnceLock<Vec<DynamicCatalogEntry>> = OnceLock::new();

fn user_catalog() -> &'static [DynamicCatalogEntry] {
    USER_CATALOG.get_or_init(|| {
        let path = BlazyConfig::global_config_path()
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("catalog.json");
        if !path.exists() {
            return Vec::new();
        }
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|raw| serde_json::from_str::<Vec<DynamicCatalogEntry>>(&raw).ok())
            .unwrap_or_default()
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ToolKind {
    Cli,
    Gui,
    Runtime,
}

#[derive(Debug, Clone, Copy)]
pub struct CatalogMapping {
    pub provider: ProviderId,
    pub package_id: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct CatalogEntry {
    pub canonical: &'static str,
    pub aliases: &'static [&'static str],
    #[allow(dead_code)]
    pub kind: ToolKind,
    pub binary: &'static str,
    pub summary: &'static str,
    pub mappings: &'static [CatalogMapping],
}

pub static CATALOG: &[CatalogEntry] = &[
    CatalogEntry {
        canonical: "ripgrep",
        aliases: &["rg"],
        kind: ToolKind::Cli,
        binary: "rg",
        summary: "Fast recursive regex line search tool",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "ripgrep" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "ripgrep" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "BurntSushi.ripgrep.MSVC" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "ripgrep" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "ripgrep" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "ripgrep" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "ripgrep" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "ripgrep" },
        ],
    },
    CatalogEntry {
        canonical: "fd",
        aliases: &["fd-find"],
        kind: ToolKind::Cli,
        binary: "fd",
        summary: "Fast, user-friendly alternative to find",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "fd" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "fd" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "sharkdp.fd" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "fd" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "fd-find" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "fd" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "fd-find" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "fd-find" },
        ],
    },
    CatalogEntry {
        canonical: "bat",
        aliases: &["batcat"],
        kind: ToolKind::Cli,
        binary: "bat",
        summary: "Cat clone with syntax highlighting and Git integration",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "bat" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "bat" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "sharkdp.bat" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "bat" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "bat" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "bat" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "bat" },
        ],
    },
    CatalogEntry {
        canonical: "jq",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "jq",
        summary: "Lightweight command-line JSON processor",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "jq" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "jq" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "jqlang.jq" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "jq" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "jq" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "jq" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "jq" },
        ],
    },
    CatalogEntry {
        canonical: "fzf",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "fzf",
        summary: "General-purpose command-line fuzzy finder",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "fzf" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "fzf" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "junegunn.fzf" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "fzf" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "fzf" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "fzf" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "fzf" },
        ],
    },
    CatalogEntry {
        canonical: "gh",
        aliases: &["github-cli"],
        kind: ToolKind::Cli,
        binary: "gh",
        summary: "GitHub official command-line tool",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "gh" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "gh" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "GitHub.cli" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "gh" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "gh" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "github-cli" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "gh" },
        ],
    },
    CatalogEntry {
        canonical: "neovim",
        aliases: &["nvim"],
        kind: ToolKind::Cli,
        binary: "nvim",
        summary: "Hyperextensible Vim-based text editor",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "neovim" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "neovim" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Neovim.Neovim" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "neovim" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "neovim" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "neovim" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "neovim" },
        ],
    },
    CatalogEntry {
        canonical: "vscode",
        aliases: &["code", "visual-studio-code"],
        kind: ToolKind::Gui,
        binary: "code",
        summary: "Visual Studio Code editor",
        mappings: &[
            CatalogMapping { provider: ProviderId::Winget, package_id: "Microsoft.VisualStudioCode" },
            CatalogMapping { provider: ProviderId::Scoop, package_id: "vscode" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "visual-studio-code" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "vscode" },
        ],
    },
    CatalogEntry {
        canonical: "git",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "git",
        summary: "Distributed version control system",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "git" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Git.Git" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "git" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "git" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "git" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "git" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "git" },
        ],
    },
    CatalogEntry {
        canonical: "nodejs",
        aliases: &["node"],
        kind: ToolKind::Runtime,
        binary: "node",
        summary: "Node.js JavaScript runtime",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "nodejs" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "OpenJS.NodeJS.LTS" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "node" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "nodejs-lts" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "nodejs" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "nodejs" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "nodejs" },
        ],
    },
    CatalogEntry {
        canonical: "uv",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "uv",
        summary: "Fast Python package and project manager",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "uv" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "astral-sh.uv" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "uv" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "uv" },
            CatalogMapping { provider: ProviderId::Pip, package_id: "uv" },
        ],
    },
    CatalogEntry {
        canonical: "ruff",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "ruff",
        summary: "Extremely fast Python linter and formatter",
        mappings: &[
            CatalogMapping { provider: ProviderId::Uv, package_id: "ruff" },
            CatalogMapping { provider: ProviderId::Scoop, package_id: "ruff" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "ruff" },
            CatalogMapping { provider: ProviderId::Pip, package_id: "ruff" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "ruff" },
        ],
    },
    CatalogEntry {
        canonical: "pnpm",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "pnpm",
        summary: "Fast, disk space efficient Node.js package manager",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "pnpm" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "pnpm.pnpm" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "pnpm" },
            CatalogMapping { provider: ProviderId::Npm, package_id: "pnpm" },
        ],
    },
    CatalogEntry {
        canonical: "typescript",
        aliases: &["tsc"],
        kind: ToolKind::Cli,
        binary: "tsc",
        summary: "TypeScript language compiler",
        mappings: &[
            CatalogMapping { provider: ProviderId::Pnpm, package_id: "typescript" },
            CatalogMapping { provider: ProviderId::Npm, package_id: "typescript" },
        ],
    },
    CatalogEntry {
        canonical: "ffmpeg",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "ffmpeg",
        summary: "Complete multimedia framework",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "ffmpeg" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Gyan.FFmpeg" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "ffmpeg" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "ffmpeg" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "ffmpeg" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "ffmpeg" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "ffmpeg" },
        ],
    },
    CatalogEntry {
        canonical: "python",
        aliases: &["python3", "py"],
        kind: ToolKind::Runtime,
        binary: "python",
        summary: "Python programming language runtime",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "python" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "python" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Python.Python.3.12" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "python" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "python3" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "python" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "python3" },
        ],
    },
    CatalogEntry {
        canonical: "go",
        aliases: &["golang"],
        kind: ToolKind::Runtime,
        binary: "go",
        summary: "Go programming language toolchain",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "go" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "go" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "GoLang.Go" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "golang" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "golang" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "go" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "golang" },
        ],
    },
    CatalogEntry {
        canonical: "rust",
        aliases: &["rustup"],
        kind: ToolKind::Runtime,
        binary: "rustc",
        summary: "Rust programming language toolchain (rustup)",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "rustup" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "rustup" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Rustlang.Rustup" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "rustup.install" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "rustup" },
        ],
    },
    CatalogEntry {
        canonical: "bun",
        aliases: &[],
        kind: ToolKind::Runtime,
        binary: "bun",
        summary: "Fast all-in-one JavaScript runtime and package manager",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "bun" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Oven-sh.Bun" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "oven-sh/bun/bun" },
            CatalogMapping { provider: ProviderId::Npm, package_id: "bun" },
        ],
    },
    CatalogEntry {
        canonical: "deno",
        aliases: &[],
        kind: ToolKind::Runtime,
        binary: "deno",
        summary: "Modern TypeScript and JavaScript runtime",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "deno" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "DenoLand.Deno" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "deno" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "deno" },
        ],
    },
    CatalogEntry {
        canonical: "docker",
        aliases: &["docker-desktop"],
        kind: ToolKind::Gui,
        binary: "docker",
        summary: "Container platform and CLI",
        mappings: &[
            CatalogMapping { provider: ProviderId::Winget, package_id: "Docker.DockerDesktop" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "docker" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "docker-desktop" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "docker.io" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "docker" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "docker" },
        ],
    },
    CatalogEntry {
        canonical: "lazygit",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "lazygit",
        summary: "Simple terminal UI for git commands",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "lazygit" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "lazygit" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "JesseDuffield.lazygit" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "lazygit" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "lazygit" },
        ],
    },
    CatalogEntry {
        canonical: "just",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "just",
        summary: "Handy command runner",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "just" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "just" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Casey.Just" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "just" },
        ],
    },
    CatalogEntry {
        canonical: "starship",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "starship",
        summary: "Minimal, blazing-fast customizable shell prompt",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "starship" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "starship" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Starship.Starship" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "starship" },
        ],
    },
    CatalogEntry {
        canonical: "zoxide",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "zoxide",
        summary: "Smarter cd command inspired by z and autojump",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "zoxide" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "zoxide" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "ajeetdsouza.zoxide" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "zoxide" },
        ],
    },
    CatalogEntry {
        canonical: "cmake",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "cmake",
        summary: "Cross-platform build system generator",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "cmake" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "cmake" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Kitware.CMake" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "cmake" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "cmake" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "cmake" },
            CatalogMapping { provider: ProviderId::Dnf, package_id: "cmake" },
        ],
    },
];

pub fn lookup_dynamic(query: &str) -> Option<DynamicCatalogEntry> {
    let q = query.trim().to_ascii_lowercase();
    if let Some(hit) = user_catalog().iter().find(|entry| {
        entry.canonical.eq_ignore_ascii_case(&q)
            || entry.aliases.iter().any(|a| a.eq_ignore_ascii_case(&q))
    }) {
        return Some(hit.clone());
    }
    lookup(&q).map(|e| DynamicCatalogEntry {
        canonical: e.canonical.to_string(),
        aliases: e.aliases.iter().map(|s| (*s).to_string()).collect(),
        binary: e.binary.to_string(),
        summary: e.summary.to_string(),
        mappings: e
            .mappings
            .iter()
            .map(|m| DynamicCatalogMapping {
                provider: m.provider,
                package_id: m.package_id.to_string(),
            })
            .collect(),
    })
}

pub fn lookup(query: &str) -> Option<&'static CatalogEntry> {
    let q = query.trim().to_ascii_lowercase();
    CATALOG.iter().find(|entry| {
        entry.canonical == q || entry.aliases.iter().any(|alias| *alias == q)
    })
}

#[allow(dead_code)]
pub fn candidates_from_catalog(
    entry: &CatalogEntry,
    available: &[ProviderId],
) -> Vec<PackageCandidate> {
    entry
        .mappings
        .iter()
        .filter(|m| available.contains(&m.provider))
        .enumerate()
        .map(|(idx, m)| PackageCandidate {
            provider: m.provider,
            id: m.package_id.to_string(),
            name: entry.canonical.to_string(),
            version: None,
            description: Some(format!("[catalog] {}", entry.summary)),
            exact_match: true,
            score: 250u32.saturating_sub(idx as u32 * 5),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_aliases_across_ecosystems() {
        let entry = lookup("rg").unwrap();
        assert_eq!(entry.canonical, "ripgrep");
        let winget = entry
            .mappings
            .iter()
            .find(|m| m.provider == ProviderId::Winget)
            .unwrap();
        assert_eq!(winget.package_id, "BurntSushi.ripgrep.MSVC");

        let fd = lookup("fd-find").unwrap();
        assert_eq!(fd.canonical, "fd");
        let apt = fd
            .mappings
            .iter()
            .find(|m| m.provider == ProviderId::Apt)
            .unwrap();
        assert_eq!(apt.package_id, "fd-find");
    }
}
