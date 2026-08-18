use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
  name = "wsu",
  about = "Workspace utilities for managing repositories and automatically updating pnpm-workspace.yaml or Cargo.toml based on package type."
)]
pub struct Cli {
  #[command(subcommand)]
  pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
  /// Clone an existing repository and update workspace
  Add {
    #[arg()]
    repo_name: String,
    /// GitHub username
    #[arg(short, long)]
    user: String,
  },
  /// Create a new repository from template path and update workspace
  Create {
    #[arg()]
    repo_name: String,
    #[arg()]
    template: String,
    /// GitHub username
    #[arg(short, long)]
    user: String,
    /// Skip confirmation prompt
    #[arg(short, long)]
    yes: bool,
  },
  /// Delete a repository from remote (and from workspace if it's added)
  Delete {
    #[arg()]
    repo_name: String,
    /// GitHub username
    #[arg(short, long)]
    user: String,
    /// Skip confirmation prompt
    #[arg(short, long)]
    yes: bool,
  },
  /// Rename a repository (from workspace and remote, or just remote)
  Rename {
    #[arg()]
    old_name: String,
    #[arg()]
    new_name: String,
    /// GitHub username
    #[arg(short, long)]
    user: String,
    /// Skip confirmation prompt
    #[arg(short, long)]
    yes: bool,
  },
  /// Remove a repository from workspace (rm -rf only)
  Remove {
    #[arg()]
    repo_name: String,
  },
  /// Show status of all git repos in workspace
  #[command(
    after_help = "Legend: A: ahead, B: behind, D: diverged, S: synced, N: new, *: active branch"
  )]
  Status {
    #[arg(short, long, default_value = "origin")]
    remote: String,
  },
  /// Initialize a new workspace
  Init {
    #[arg()]
    name: String,
    /// GitHub username
    #[arg(short, long)]
    user: String,
  },
}
