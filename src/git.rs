use anyhow::Result;
use git2::{BranchType, Repository, StatusOptions};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::bazel::{self, normalize_rel_path};
use crate::buck2;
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
  #[serde(default)]
  pub workspace_tags: Vec<String>,
  #[serde(default)]
  pub missing: bool,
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
  let root_path = Path::new(".").canonicalize()?;
  let override_index = collect_workspace_overrides();
  let repos = find_git_repos_with_overrides(&root_path, &override_index)?;
  let mut statuses: Vec<RepoStatus> = repos
    .into_iter()
    .map(|repo_path| {
      let mut status = get_repo_status(&repo_path, remote)?;
      if let Ok(rel) = repo_path.strip_prefix(&root_path) {
        let key = normalize_rel_path(&rel.to_string_lossy()).to_string();
        if let Some(info) = override_index.get(&key) {
          status.workspace_tags = info.tags.clone();
        }
      }
      Ok(status)
    })
    .collect::<Result<_>>()?;
  for (rel_path, info) in &override_index {
    if info.warn_if_missing && !root_path.join(rel_path).exists() {
      statuses.push(RepoStatus {
        name: rel_path.clone(),
        branch_state: HashMap::new(),
        active_branches: Vec::new(),
        uncommitted_count: 0,
        last_fetch_unix: None,
        workspace_tags: info.tags.clone(),
        missing: true,
      });
    }
  }
  let max_name_len = statuses
    .iter()
    .map(|status| status.name.len())
    .max()
    .unwrap_or(0);
  for status in &statuses {
    if status.missing || status.uncommitted_count > 0 {
      println!("{}", format_repo_line(status, max_name_len));
    }
  }
  for status in &statuses {
    if !status.missing && status.uncommitted_count == 0 && has_out_of_sync_branch(status) {
      println!("{}", format_repo_line(status, max_name_len));
    }
  }
  for status in &statuses {
    if !status.missing && status.uncommitted_count == 0 && !has_out_of_sync_branch(status) {
      println!("{}", format_repo_line(status, max_name_len));
    }
  }
  Ok(())
}

struct OverrideInfo {
  tags: Vec<String>,
  warn_if_missing: bool,
}

fn collect_workspace_overrides() -> BTreeMap<String, OverrideInfo> {
  let mut index: BTreeMap<String, OverrideInfo> = BTreeMap::new();
  for entry in bazel::workspace_overrides() {
    let key = normalize_rel_path(&entry.path).to_string();
    let info = index.entry(key).or_insert_with(|| OverrideInfo {
      tags: Vec::new(),
      warn_if_missing: false,
    });
    info.tags.push(format!("bazel:{}", entry.module_name));
    info.warn_if_missing = true;
  }
  for entry in buck2::workspace_overrides() {
    let key = normalize_rel_path(&entry.path).to_string();
    let info = index.entry(key).or_insert_with(|| OverrideInfo {
      tags: Vec::new(),
      warn_if_missing: false,
    });
    info.tags.push(format!("buck2:{}", entry.cell_name));
    if entry.managed {
      info.warn_if_missing = true;
    }
  }
  index
}

fn find_git_repos_with_overrides(
  root_path: &Path,
  override_index: &BTreeMap<String, OverrideInfo>,
) -> Result<Vec<PathBuf>> {
  let mut repos = Vec::new();
  let mut seen = HashSet::new();
  seen.insert(root_path.to_path_buf());
  repos.push(root_path.to_path_buf());
  let repo = Repository::open(root_path)?;
  for submodule in repo.submodules()? {
    let full_path = repo.workdir().unwrap().join(submodule.path());
    if full_path.join(".git").exists() {
      let canonical = full_path.canonicalize().unwrap_or(full_path);
      if seen.insert(canonical.clone()) {
        repos.push(canonical);
      }
    }
  }
  for rel_path in override_index.keys() {
    let full_path = root_path.join(rel_path);
    if full_path.join(".git").exists() {
      let canonical = full_path.canonicalize().unwrap_or(full_path);
      if seen.insert(canonical.clone()) {
        repos.push(canonical);
      }
    }
  }
  Ok(repos)
}

pub fn is_in_git_repo() -> bool {
  Repository::discover(".").is_ok()
}

fn get_repo_status(repo_path: &Path, remote: &str) -> Result<RepoStatus> {
  let repo = Repository::open(repo_path)?;
  let (active_branches, branch_state) = if gitbutler::is_gitbutler_workspace(&repo) {
    gitbutler::get_repo_status_details(&repo, remote)
  } else {
    let mut branch_state = HashMap::new();
    let branches = repo.branches(Some(BranchType::Local))?;
    for branch_result in branches {
      let (branch, _) = branch_result?;
      let branch_name = branch.name()?.unwrap_or("unknown");
      let push_state = get_branch_status(&repo, branch_name, remote)?;
      branch_state.insert(branch_name.to_string(), push_state);
    }
    let active_branches = get_active_branches(&repo);
    for active in &active_branches {
      if !branch_state.contains_key(active) {
        if let Ok(state) = get_branch_status(&repo, active, remote) {
          branch_state.insert(active.clone(), state);
        }
      }
    }
    (active_branches, branch_state)
  };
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
    workspace_tags: Vec::new(),
    missing: false,
  })
}

fn get_active_branches(repo: &Repository) -> Vec<String> {
  let head = match repo.head() {
    Ok(head) => head,
    Err(_) => return Vec::new(),
  };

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

pub(crate) fn get_branch_status(
  repo: &Repository,
  branch_name: &str,
  remote: &str,
) -> Result<PushState> {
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
  status
    .branch_state
    .values()
    .any(|state| !matches!(state, PushState::UpToDate))
}

fn format_repo_line(status: &RepoStatus, max_name_len: usize) -> String {
  let mut details = Vec::new();
  if status.missing {
    details.push("missing".to_string());
  } else {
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
  }
  let mut line = format!(
    "{:<width$}  {}",
    status.name,
    details.join(", "),
    width = max_name_len
  );
  if !status.workspace_tags.is_empty() {
    line.push_str(&format!("  [{}]", status.workspace_tags.join(", ")));
  }
  line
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
