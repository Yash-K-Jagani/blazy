use crate::config::BlazyConfig;
use crate::model::ProviderId;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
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
    CatalogEntry {
        canonical: "kubectl",
        aliases: &["k8s"],
        kind: ToolKind::Cli,
        binary: "kubectl",
        summary: "Kubernetes command-line client",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "kubectl" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "kubectl" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Kubernetes.kubectl" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "kubernetes-cli" },
        ],
    },
    CatalogEntry {
        canonical: "terraform",
        aliases: &["tf"],
        kind: ToolKind::Cli,
        binary: "terraform",
        summary: "Infrastructure as Code CLI by HashiCorp",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "terraform" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "terraform" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Hashicorp.Terraform" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "terraform" },
        ],
    },
    CatalogEntry {
        canonical: "helm",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "helm",
        summary: "The Kubernetes package manager",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "helm" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "helm" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "Helm.Helm" },
            CatalogMapping { provider: ProviderId::Choco, package_id: "kubernetes-helm" },
        ],
    },
    CatalogEntry {
        canonical: "eza",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "eza",
        summary: "Modern replacement for ls with git and icon support",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "eza" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "eza" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "eza-community.eza" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "eza" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "eza" },
        ],
    },
    CatalogEntry {
        canonical: "btop",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "btop",
        summary: "Interactive resource monitor for CPU, memory, disks, and network",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "btop" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "btop" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "aristocratos.btop4win" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "btop" },
            CatalogMapping { provider: ProviderId::Pacman, package_id: "btop" },
        ],
    },
    CatalogEntry {
        canonical: "delta",
        aliases: &["git-delta"],
        kind: ToolKind::Cli,
        binary: "delta",
        summary: "Syntax-highlighting pager for git, diff, and grep output",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "delta" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "git-delta" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "dandavison.delta" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "git-delta" },
        ],
    },
    CatalogEntry {
        canonical: "hyperfine",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "hyperfine",
        summary: "Command-line benchmarking tool",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "hyperfine" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "hyperfine" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "sharkdp.hyperfine" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "hyperfine" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "hyperfine" },
        ],
    },
    CatalogEntry {
        canonical: "tokei",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "tokei",
        summary: "Fast code statistics and line counter",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "tokei" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "tokei" },
            CatalogMapping { provider: ProviderId::Cargo, package_id: "tokei" },
        ],
    },
    CatalogEntry {
        canonical: "sqlite",
        aliases: &["sqlite3"],
        kind: ToolKind::Cli,
        binary: "sqlite3",
        summary: "Self-contained SQL database engine CLI",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "sqlite" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "sqlite" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "SQLite.SQLite" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "sqlite3" },
        ],
    },
    CatalogEntry {
        canonical: "yt-dlp",
        aliases: &["ytdlp"],
        kind: ToolKind::Cli,
        binary: "yt-dlp",
        summary: "Feature-rich command-line audio/video downloader",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "yt-dlp" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "yt-dlp" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "yt-dlp.yt-dlp" },
            CatalogMapping { provider: ProviderId::Uv, package_id: "yt-dlp" },
            CatalogMapping { provider: ProviderId::Pip, package_id: "yt-dlp" },
        ],
    },
    CatalogEntry {
        canonical: "pandoc",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "pandoc",
        summary: "Universal document converter",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "pandoc" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "pandoc" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "JohnMacFarlane.Pandoc" },
            CatalogMapping { provider: ProviderId::Apt, package_id: "pandoc" },
        ],
    },
    CatalogEntry {
        canonical: "yq",
        aliases: &[],
        kind: ToolKind::Cli,
        binary: "yq",
        summary: "Portable command-line YAML, JSON, and XML processor",
        mappings: &[
            CatalogMapping { provider: ProviderId::Scoop, package_id: "yq" },
            CatalogMapping { provider: ProviderId::Brew, package_id: "yq" },
            CatalogMapping { provider: ProviderId::Winget, package_id: "MikeFarah.yq" },
            CatalogMapping { provider: ProviderId::Go, package_id: "github.com/mikefarah/yq/v4" },
        ],
    },
];

static ALL_DYNAMIC_CATALOG: OnceLock<(Vec<DynamicCatalogEntry>, HashMap<String, usize>)> = OnceLock::new();
const EMBEDDED_CATALOG_JSON: &str = include_str!("../catalog.json");

fn all_dynamic_catalog() -> &'static (Vec<DynamicCatalogEntry>, HashMap<String, usize>) {
    ALL_DYNAMIC_CATALOG.get_or_init(|| {
        let user = user_catalog();
        let embedded: Vec<DynamicCatalogEntry> =
            serde_json::from_str(EMBEDDED_CATALOG_JSON).unwrap_or_default();
        let cap = user.len() + CATALOG.len() + embedded.len();
        let mut entries = Vec::with_capacity(cap);
        let mut index = HashMap::with_capacity(cap * 2);

        // 1. User catalog entries take highest precedence.
        for entry in user {
            let idx = entries.len();
            index.entry(entry.canonical.to_ascii_lowercase()).or_insert(idx);
            for alias in &entry.aliases {
                index.entry(alias.to_ascii_lowercase()).or_insert(idx);
            }
            entries.push(entry.clone());
        }

        // 2. Curated cross-OS entries take precedence over single-provider entries.
        for e in CATALOG {
            let key = e.canonical.to_ascii_lowercase();
            if index.contains_key(&key) {
                continue;
            }
            let idx = entries.len();
            index.entry(key).or_insert(idx);
            for alias in e.aliases {
                index.entry(alias.to_ascii_lowercase()).or_insert(idx);
            }
            entries.push(DynamicCatalogEntry {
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
            });
        }

        // 3. Embedded 4,000+ tool catalog fills in everything else.
        for entry in embedded {
            let key = entry.canonical.to_ascii_lowercase();
            if index.contains_key(&key) {
                continue;
            }
            let idx = entries.len();
            index.entry(key).or_insert(idx);
            for alias in &entry.aliases {
                index.entry(alias.to_ascii_lowercase()).or_insert(idx);
            }
            entries.push(entry);
        }

        (entries, index)
    })
}

pub fn all_entries() -> &'static [DynamicCatalogEntry] {
    &all_dynamic_catalog().0
}

pub fn lookup_dynamic(query: &str) -> Option<&'static DynamicCatalogEntry> {
    let q = query.trim().to_ascii_lowercase();
    let (entries, index) = all_dynamic_catalog();
    index.get(&q).map(|&idx| &entries[idx])
}

static CATALOG_INDEX: OnceLock<HashMap<&'static str, &'static CatalogEntry>> = OnceLock::new();

fn catalog_index() -> &'static HashMap<&'static str, &'static CatalogEntry> {
    CATALOG_INDEX.get_or_init(|| {
        let mut map = HashMap::with_capacity(CATALOG.len() * 2);
        for entry in CATALOG {
            map.insert(entry.canonical, entry);
            for alias in entry.aliases {
                map.insert(*alias, entry);
            }
        }
        map
    })
}

pub fn lookup(query: &str) -> Option<&'static CatalogEntry> {
    let q = query.trim().to_ascii_lowercase();
    catalog_index().get(q.as_str()).copied()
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
