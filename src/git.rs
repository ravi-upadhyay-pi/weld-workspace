use anyhow::Result;
use git2::{BranchType, Repository, StatusOptions};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

const LINE_SEPARATOR: &str = "-----------------------------------------------";
const UNCOMMITTED_SECTION_SYMBOL: &str = "🚨";
const OUT_OF_SYNC_SECTION_SYMBOL: &str = "⚠️";
const CLEAN_SECTION_SYMBOL: &str = "✅";
pub const REPO_SYMBOL: &str = "📁";
const EMOJI_AHEAD: &str = "⬆️";
const EMOJI_BEHIND: &str = "⬇️";
const EMOJI_DIVERGED: &str = "🔄";
const EMOJI_NO_REMOTE: &str = "❓";

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RepoStatus {
  pub name: String,
  pub branch_state: HashMap<String, PushState>,
  pub uncommitted_count: usize,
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
  let statuses = statuses;
  let mut uncommitted_changes: Vec<&RepoStatus> = Vec::new();
  let mut branch_out_of_sync: Vec<&RepoStatus> = Vec::new();
  let mut clean: Vec<&RepoStatus> = Vec::new();
  for status in &statuses {
    let has_uncommitted_changes = status.uncommitted_count > 0;
    let has_branch_out_of_sync = has_out_of_sync_branch(status);
    let is_clean = !has_uncommitted_changes && !has_branch_out_of_sync;
    if has_uncommitted_changes {
      uncommitted_changes.push(status);
    }
    if has_branch_out_of_sync {
      branch_out_of_sync.push(status);
    }
    if is_clean {
      clean.push(status);
    }
  }
  print_uncommitted_changes(&uncommitted_changes);
  print_branch_out_of_sync(&branch_out_of_sync);
  print_clean(&clean);
  println!(
    "Legend: {} ahead, {} behind, {} diverged, {} no-remote",
    EMOJI_AHEAD, EMOJI_BEHIND, EMOJI_DIVERGED, EMOJI_NO_REMOTE
  );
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
    let push_state = get_branch_status(&repo, branch_name, remote)?;
    branch_state.insert(branch_name.to_string(), push_state);
  }
  let mut status_opts = StatusOptions::new();
  status_opts.include_untracked(true);
  let statuses = repo.statuses(Some(&mut status_opts))?;
  let uncommitted_count = statuses.len();
  let name = repo_path
    .file_name()
    .map(|n| n.to_string_lossy().to_string())
    .unwrap_or_else(|| repo_path.to_string_lossy().to_string());
  Ok(RepoStatus {
    name,
    branch_state,
    uncommitted_count,
  })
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

fn print_uncommitted_changes(repos: &[&RepoStatus]) {
  if repos.is_empty() {
    return;
  }
  println!(
    "{} Action Required: Uncommitted Changes ({})",
    UNCOMMITTED_SECTION_SYMBOL,
    repos.len()
  );
  println!("{}", LINE_SEPARATOR);
  for status in repos {
    println!(
      " {} {} ({} files)",
      REPO_SYMBOL, status.name, status.uncommitted_count
    );
  }
  println!();
}

fn print_branch_out_of_sync(repos: &[&RepoStatus]) {
  if repos.is_empty() {
    return;
  }
  println!(
    "{} Branch out of sync ({})",
    OUT_OF_SYNC_SECTION_SYMBOL,
    repos.len()
  );
  println!("{}", LINE_SEPARATOR);
  for status in repos {
    let branch_indicators = format_branch_indicators(&status.branch_state);
    println!(" {} {}    {}", REPO_SYMBOL, status.name, branch_indicators);
  }
  println!();
}

fn print_clean(repos: &[&RepoStatus]) {
  if repos.is_empty() {
    return;
  }
  println!(
    "{} Clean & Up-to-Date ({})",
    CLEAN_SECTION_SYMBOL,
    repos.len()
  );
  println!("{}", LINE_SEPARATOR);
  for status in repos {
    println!(" {} {}", REPO_SYMBOL, status.name);
  }
  println!();
}

fn format_branch_indicators(branch_state: &HashMap<String, PushState>) -> String {
  let mut indicators = Vec::new();
  let mut branches: Vec<_> = branch_state.iter().collect();
  branches.sort_by_key(|(name, _)| *name);
  for (branch, state) in branches {
    let indicator = match state {
      PushState::UpToDate => continue, // Skip up-to-date branches
      PushState::Ahead => EMOJI_AHEAD,
      PushState::Behind => EMOJI_BEHIND,
      PushState::Diverged => EMOJI_DIVERGED,
      PushState::NoRemote => EMOJI_NO_REMOTE,
    };
    indicators.push(format!("{} {}", indicator, branch));
  }
  if indicators.is_empty() {
    String::new()
  } else {
    format!("({})", indicators.join(", "))
  }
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
