use crate::model::{ActionKind, ProviderId};
use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "blazy",
    version,
    about = "A unified meta-package manager for humans and AI"
)]
pub struct Cli {
    /// Emit machine-readable JSON output
    #[arg(long, global = true)]
    pub json: bool,

    /// Skip interactive confirmation prompts
    #[arg(short = 'y', long, global = true)]
    pub yes: bool,

    /// Allow operations that may require administrator elevation
    #[arg(long, global = true)]
    pub allow_elevation: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Inspect installed package managers, versions, and environment health
    Doctor,

    /// Search for a package across available providers
    Search {
        /// Package name or query
        query: String,

        /// Restrict search to specific comma-separated providers (e.g. scoop,winget,uv)
        #[arg(long, value_delimiter = ',')]
        r#in: Vec<ProviderId>,
    },

    /// Build a deterministic execution plan without modifying the system
    Plan {
        /// Action to plan
        #[arg(value_enum)]
        action: PlanAction,

        /// Package target (e.g. ripgrep, scoop:ripgrep, uv:ruff@0.9.0)
        target: String,

        /// Force a specific provider
        #[arg(long)]
        provider: Option<ProviderId>,
    },

    /// Install a package via the best matching or explicit provider
    Add {
        /// Package target (e.g. ripgrep, scoop:ripgrep, npm:typescript)
        target: String,

        /// Force a specific provider
        #[arg(long)]
        provider: Option<ProviderId>,

        /// Show the execution plan without running it
        #[arg(long)]
        dry_run: bool,
    },

    /// Remove an installed package
    Remove {
        /// Package target (e.g. ripgrep, scoop:ripgrep)
        target: String,

        /// Force a specific provider
        #[arg(long)]
        provider: Option<ProviderId>,

        /// Show the execution plan without running it
        #[arg(long)]
        dry_run: bool,
    },

    /// Update a specific package or all packages for a provider
    Update {
        /// Optional package target; omit to update all available providers
        target: Option<String>,

        /// Force a specific provider
        #[arg(long)]
        provider: Option<ProviderId>,

        /// Show the execution plan without running it
        #[arg(long)]
        dry_run: bool,
    },

    /// List installed packages across providers
    List {
        /// Restrict listing to specific comma-separated providers
        #[arg(long, value_delimiter = ',')]
        r#in: Vec<ProviderId>,
    },

    /// Start the Model Context Protocol (MCP) stdio server for AI agents
    Mcp,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum PlanAction {
    Add,
    Remove,
    Update,
}

impl From<PlanAction> for ActionKind {
    fn from(value: PlanAction) -> Self {
        match value {
            PlanAction::Add => ActionKind::Add,
            PlanAction::Remove => ActionKind::Remove,
            PlanAction::Update => ActionKind::Update,
        }
    }
}
