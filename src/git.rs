use anyhow::Result;
use git2::{BranchType, Repository, StatusOptions};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::gitbutler;

const SYMBOL_AHEAD: &str = "A";
const SYMBOL_BEHIND: &str = "B";
const SYMBOL_DIVERGED: &str = "D";
const SYMBOL_IN_SYNC: &str = "S";
const SYMBOL_NEW_BRANCH: &str = "N";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RepoStatus {
  pub name: String,
  pub branch_state: HashMap<String, PushState>,
  pub active_branches: Vec<String>,
  pub uncommitted_count: usize,
  pub last_fetch_unix: Option<u64>,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum PushState {
  UpToDate,
  Ahead,
  Behind,
  Diverged,
  NoRemote,
}

pub fn status(remote: &str) -> Result<()> {
  let repos = find_git_repos(".")?;
  let statuses: Vec<_> = repos
    .into_iter()
    .map(|repo_path| get_repo_status(&repo_path, remote))
    .collect::<Result<_>>()?;
  let max_name_len = statuses
    .iter()
    .map(|status| status.name.len())
    .max()
    .unwrap_or(0);
  for status in &statuses {
    if status.uncommitted_count > 0 {
      println!("{}", format_repo_line(status, max_name_len));
    }
  }
  for status in &statuses {
    if status.uncommitted_count == 0 && has_out_of_sync_branch(status) {
      println!("{}", format_repo_line(status, max_name_len));
    }
  }
  for status in &statuses {
    if status.uncommitted_count == 0 && !has_out_of_sync_branch(status) {
      println!("{}", format_repo_line(status, max_name_len));
    }
  }
  Ok(())
}

pub fn find_git_repos(dir: &str) -> Result<Vec<std::path::PathBuf>> {
  let mut repos = Vec::new();
  let root_path = Path::new(dir).canonicalize()?;
  repos.push(root_path.clone());
  let repo = Repository::open(&root_path)?;
  let submodules = repo.submodules()?;
  for submodule in submodules {
    let full_path = repo.workdir().unwrap().join(submodule.path());
    if full_path.exists() {
      repos.push(full_path);
    }
  }
  Ok(repos)
}

pub fn is_in_git_repo() -> bool {
  Repository::discover(".").is_ok()
}

fn get_repo_status(repo_path: &Path, remote: &str) -> Result<RepoStatus> {
  let repo = Repository::open(repo_path)?;
  let mut branch_state = HashMap::new();
  let branches = repo.branches(Some(BranchType::Local))?;
  for branch_result in branches {
    let (branch, _) = branch_result?;
    let branch_name = branch.name()?.unwrap_or("unknown");
    if gitbutler::IGNORED_BRANCHES.contains(&branch_name) {
      continue;
    }
    let push_state = get_branch_status(&repo, branch_name, remote)?;
    branch_state.insert(branch_name.to_string(), push_state);
  }
  let active_branches = get_active_branches(&repo);
  for active in &active_branches {
    if !branch_state.contains_key(active) && !gitbutler::IGNORED_BRANCHES.contains(&active.as_str())
    {
      if let Ok(state) = get_branch_status(&repo, active, remote) {
        branch_state.insert(active.clone(), state);
      }
    }
  }
  let mut status_opts = StatusOptions::new();
  status_opts.include_untracked(true);
  let statuses = repo.statuses(Some(&mut status_opts))?;
  let uncommitted_count = statuses.len();
  let name = repo_path
    .file_name()
    .map(|n| n.to_string_lossy().to_string())
    .unwrap_or_else(|| repo_path.to_string_lossy().to_string());
  let last_fetch_unix = last_fetch_time(&repo);
  Ok(RepoStatus {
    name,
    branch_state,
    active_branches,
    uncommitted_count,
    last_fetch_unix,
  })
}

fn get_active_branches(repo: &Repository) -> Vec<String> {
  let head = match repo.head() {
    Ok(head) => head,
    Err(_) => return Vec::new(),
  };

  let head_name = head.shorthand().unwrap_or("");
  if head_name == "gitbutler/workspace" {
    let gb_branches = gitbutler::get_active_branches(repo);
    if !gb_branches.is_empty() {
      return gb_branches;
    }
    if let Some(target) = gitbutler::get_target_branch(repo) {
      return vec![target];
    }
    return vec!["main".to_string()];
  }

  if head.is_branch() {
    if let Some(name) = head.shorthand() {
      return vec![name.to_string()];
    }
  } else if let Ok(commit) = head.peel_to_commit() {
    let id_str = commit.id().to_string();
    return vec![format!("HEAD({})", &id_str[..7.min(id_str.len())])];
  }

  Vec::new()
}

fn last_fetch_time(repo: &Repository) -> Option<u64> {
  let fetch_head = repo.path().join("FETCH_HEAD");
  let modified = fetch_head.metadata().ok()?.modified().ok()?;
  modified
    .duration_since(std::time::UNIX_EPOCH)
    .ok()?
    .as_secs()
    .into()
}

fn get_branch_status(repo: &Repository, branch_name: &str, remote: &str) -> Result<PushState> {
  let local_branch = repo.find_branch(branch_name, BranchType::Local)?;
  let local_commit = local_branch.get().peel_to_commit()?;
  let remote_name = format!("{}/{}", remote, branch_name);
  let remote_branch_result = repo.find_branch(&remote_name, BranchType::Remote);
  let remote_branch = if let Ok(remote_branch) = remote_branch_result {
    remote_branch
  } else {
    return Ok(PushState::NoRemote);
  };
  let remote_commit = remote_branch.get().peel_to_commit()?;
  let local_oid = local_commit.id();
  let remote_oid = remote_commit.id();
  if local_oid == remote_oid {
    return Ok(PushState::UpToDate);
  }
  let (ahead, behind) = repo.graph_ahead_behind(local_oid, remote_oid)?;
  let state = if ahead > 0 && behind > 0 {
    PushState::Diverged
  } else if ahead > 0 {
    PushState::Ahead
  } else if behind > 0 {
    PushState::Behind
  } else {
    PushState::UpToDate
  };
  Ok(state)
}

fn has_out_of_sync_branch(status: &RepoStatus) -> bool {
  for (_, state) in &status.branch_state {
    if !matches!(state, PushState::UpToDate) {
      return true;
    }
  }
  false
}

fn format_repo_line(status: &RepoStatus, max_name_len: usize) -> String {
  let mut details = Vec::new();
  if status.uncommitted_count > 0 {
    details.push(format!("{} files", status.uncommitted_count));
  }
  let branch_indicators = format_branch_indicators(&status.branch_state, &status.active_branches);
  if !branch_indicators.is_empty() {
    details.push(branch_indicators);
  }
  if status.uncommitted_count == 0 && !has_out_of_sync_branch(status) {
    let mut clean_detail = SYMBOL_IN_SYNC.to_string();
    if let Some(fetch_unix) = status.last_fetch_unix {
      clean_detail.push_str(&format!(" {}", format_fetch_age(fetch_unix)));
    }
    details.push(clean_detail);
  }
  format!(
    "{:<width$}  {}",
    status.name,
    details.join(", "),
    width = max_name_len
  )
}

fn format_fetch_age(fetch_unix: u64) -> String {
  let now = std::time::SystemTime::now()
    .duration_since(std::time::UNIX_EPOCH)
    .unwrap_or_default()
    .as_secs();
  let secs = now.saturating_sub(fetch_unix);
  let days = secs / 86_400;
  if days >= 1 {
    return format!("{}d", days);
  }
  let hours = secs / 3_600;
  if hours >= 1 {
    return format!("{}h", hours);
  }
  let minutes = secs / 60;
  if minutes >= 1 {
    format!("{}m", minutes)
  } else {
    "now".to_string()
  }
}

fn format_branch_indicators(
  branch_state: &HashMap<String, PushState>,
  active_branches: &[String],
) -> String {
  let mut indicators = Vec::new();
  let mut branches: Vec<_> = branch_state.iter().collect();
  branches.sort_by_key(|(name, _)| *name);
  for (branch, state) in branches {
    let is_active = active_branches.contains(branch);
    let branch_display = if is_active {
      format!("*{}", branch)
    } else {
      branch.to_string()
    };
    let indicator = match state {
      PushState::UpToDate => {
        if is_active {
          indicators.push(branch_display);
        }
        continue;
      }
      PushState::Ahead => SYMBOL_AHEAD,
      PushState::Behind => SYMBOL_BEHIND,
      PushState::Diverged => SYMBOL_DIVERGED,
      PushState::NoRemote => SYMBOL_NEW_BRANCH,
    };
    indicators.push(format!("{} {}", indicator, branch_display));
  }
  for active in active_branches {
    if !branch_state.contains_key(active) {
      indicators.push(format!("*{}", active));
    }
  }
  indicators.join(", ")
}

pub fn get_submodule_name(path: &str) -> Result<String> {
  let repo = Repository::open(".")?;
  let submodules = repo.submodules()?;
  for submodule in submodules {
    if submodule.path().to_string_lossy() == path {
      return Ok(submodule.name().unwrap().to_string());
    }
  }
  Err(anyhow::anyhow!("Submodule not found for path: {}", path))
}
