use clap::Parser;

#[derive(Parser, Debug)]
#[command()]
/// Workspace utilities for managing repositories and automatically
/// updating package.json or Cargo.toml based on package type.
/// The --user option or GITHUB_USER environment variable must be set
/// for GitHub operations.
pub enum Commands {
  /// Clone an existing repository and update workspace
  Add {
    #[arg()]
    repo_name: String,
    /// GitHub username (defaults to GITHUB_USER env var)
    #[arg(short, long)]
    user: Option<String>,
  },
  /// Create a new repository from template path and update workspace
  Create {
    #[arg()]
    repo_name: String,
    #[arg()]
    template: String,
    /// GitHub username (defaults to GITHUB_USER env var)
    #[arg(short, long)]
    user: Option<String>,
  },
  /// Delete a repository and remove from workspace
  Delete {
    #[arg()]
    repo_name: String,
    /// GitHub username (defaults to GITHUB_USER env var)
    #[arg(short, long)]
    user: Option<String>,
  },
  /// Rename a repository and update workspace
  Rename {
    #[arg()]
    old_name: String,
    #[arg()]
    new_name: String,
    /// GitHub username (defaults to GITHUB_USER env var)
    #[arg(short, long)]
    user: Option<String>,
  },
  /// Remove a repository from workspace (rm -rf only)
  Remove {
    #[arg()]
    repo_name: String,
  },
}
