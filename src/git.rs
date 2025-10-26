use anyhow::Result;
use colored::Colorize;
use git2::{BranchType, Repository, StatusOptions};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Serialize, Deserialize, Debug)]
pub enum PushState {
  UpToDate,
  Ahead,
  Behind,
  Diverged,
  NoRemote,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct RepoStatus {
  pub name: String,
  pub branch_state: HashMap<String, PushState>,
  pub uncommitted_changes: bool,
}

fn find_git_repos(dir: &str) -> Result<Vec<std::path::PathBuf>> {
  let mut repos = Vec::new();
  let current_dir = Path::new(dir);
  if current_dir.join(".git").is_dir() {
    repos.push(current_dir.to_path_buf());
  }
  for entry in fs::read_dir(dir)? {
    let entry = entry?;
    let path = entry.path();
    if path.is_dir() && path.join(".git").is_dir() {
      repos.push(path);
    }
  }
  Ok(repos)
}

fn check_repo_status(repo_path: &Path) -> Result<RepoStatus> {
  let repo = Repository::open(repo_path)?;
  let mut branch_state = HashMap::new();
  let branches = repo.branches(Some(BranchType::Local))?;
  for branch_result in branches {
    let (branch, _) = branch_result?;
    let branch_name = branch.name()?.unwrap_or("unknown");
    let push_state = get_branch_push_state(&repo, branch_name)?;
    branch_state.insert(branch_name.to_string(), push_state);
  }
  let mut status_opts = StatusOptions::new();
  status_opts.include_untracked(true);
  let statuses = repo.statuses(Some(&mut status_opts))?;
  let uncommitted_changes = !statuses.is_empty();
  let name = repo_path
    .file_name()
    .map(|n| n.to_string_lossy().to_string())
    .unwrap_or_else(|| repo_path.to_string_lossy().to_string());
  Ok(RepoStatus {
    name,
    branch_state,
    uncommitted_changes,
  })
}

fn get_branch_push_state(repo: &Repository, branch_name: &str) -> Result<PushState> {
  let local_branch = repo.find_branch(branch_name, BranchType::Local)?;
  let local_commit = local_branch.get().peel_to_commit()?;
  let remote_name = format!("origin/{}", branch_name);
  match repo.find_branch(&remote_name, BranchType::Remote) {
    Ok(remote_branch) => {
      let remote_commit = remote_branch.get().peel_to_commit()?;
      let local_oid = local_commit.id();
      let remote_oid = remote_commit.id();

      if local_oid == remote_oid {
        Ok(PushState::UpToDate)
      } else {
        let (ahead, behind) = repo.graph_ahead_behind(local_oid, remote_oid)?;
        if ahead > 0 && behind > 0 {
          Ok(PushState::Diverged)
        } else if ahead > 0 {
          Ok(PushState::Ahead)
        } else if behind > 0 {
          Ok(PushState::Behind)
        } else {
          Ok(PushState::UpToDate)
        }
      }
    }
    Err(_) => Ok(PushState::NoRemote),
  }
}

pub fn status() -> Result<()> {
  let repos = find_git_repos(".")?;
  let mut statuses = Vec::new();
  for repo_path in repos {
    let repo_name = repo_path
      .file_name()
      .map(|n| n.to_string_lossy().to_string())
      .unwrap_or_else(|| repo_path.to_string_lossy().to_string());
    match check_repo_status(&repo_path) {
      Ok(status) => statuses.push(status),
      Err(e) => eprintln!("Error checking {}: {}", repo_name, e),
    }
  }
  for status in statuses {
    let uncommited_changes_marker = if status.uncommitted_changes {
      format!("{}", uncommitted_symbol())
    } else {
      " ".to_string()
    };
    let all_branches_synced = status
      .branch_state
      .iter()
      .filter(|(branch, _)| !branch.starts_with("gitbutler/"))
      .all(|(_, state)| matches!(state, PushState::UpToDate));
    let repo_sync_symbol = if all_branches_synced {
      format!("{}", repo_synced_symbol())
    } else {
      format!("{}", repo_unsynced_symbol())
    };
    let repo_name = truncate_repo_name(&status.name, 20);
    let branch_info = format_branches_inline(&status.branch_state);
    println!(
      "{} {} {}: {}",
      repo_sync_symbol, uncommited_changes_marker, repo_name, branch_info
    );
  }
  Ok(())
}

fn truncate_repo_name(name: &str, max_len: usize) -> String {
  if name.len() <= max_len {
    format!("{:<width$}", name, width = max_len)
  } else {
    let start_len = (max_len - 3) / 2;
    let end_len = max_len - 3 - start_len;
    format!("{}...{}", &name[..start_len], &name[name.len() - end_len..])
  }
}

fn format_branches_inline(branch_state: &HashMap<String, PushState>) -> String {
  let mut branches: Vec<_> = branch_state
    .iter()
    .filter(|(branch, _)| !branch.starts_with("gitbutler/"))
    .collect();
  branches.sort_by_key(|(name, _)| *name);
  branches
    .iter()
    .map(|(branch, state)| {
      let symbol = match state {
        PushState::UpToDate => format!("{}", sync_symbol()),
        PushState::Ahead => format!("{}", ahead_symbol()),
        PushState::Behind => format!("{}", behind_symbol()),
        PushState::Diverged => format!("{}", diverged_symbol()),
        PushState::NoRemote => format!("{}", no_remote_symbol()),
      };
      format!("{} {}", symbol, branch)
    })
    .collect::<Vec<_>>()
    .join(", ")
}

fn sync_symbol() -> colored::ColoredString {
  "✓".green()
}

fn ahead_symbol() -> colored::ColoredString {
  "↑".red()
}

fn behind_symbol() -> colored::ColoredString {
  "↓".red()
}

fn diverged_symbol() -> colored::ColoredString {
  "↗".red()
}

fn no_remote_symbol() -> colored::ColoredString {
  "◦".dimmed()
}

fn repo_synced_symbol() -> colored::ColoredString {
  "✓".green()
}

fn repo_unsynced_symbol() -> colored::ColoredString {
  "✗".red()
}

fn uncommitted_symbol() -> colored::ColoredString {
  "★".yellow()
}
