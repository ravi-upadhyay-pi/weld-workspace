use crate::git::{get_branch_status, PushState};
use git2::{BranchType, Repository};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;

#[derive(Deserialize, Debug)]
struct VirtualBranchesFile {
  #[serde(default)]
  branches: HashMap<String, VirtualBranch>,
}

#[derive(Deserialize, Debug)]
struct VirtualBranch {
  #[serde(default)]
  in_workspace: Option<bool>,
  #[serde(default)]
  applied: Option<bool>,
  #[serde(default)]
  name: Option<String>,
  #[serde(default)]
  heads: Option<Vec<VirtualBranchHead>>,
}

#[derive(Deserialize, Debug)]
struct VirtualBranchHead {
  #[serde(default)]
  name: Option<String>,
  #[serde(default)]
  archived: Option<bool>,
}

/// Returns whether the repository is currently in GitButler workspace mode.
pub fn is_gitbutler_workspace(repo: &Repository) -> bool {
  repo
    .head()
    .ok()
    .and_then(|h| h.shorthand().map(|s| s.to_string()))
    .map(|s| s == "gitbutler/workspace")
    .unwrap_or(false)
}

/// Retrieves active virtual branches and their push states for a GitButler repository.
pub fn get_repo_status_details(
  repo: &Repository,
  remote: &str,
) -> (Vec<String>, HashMap<String, PushState>) {
  let active_branches = get_active_branches(repo);
  let mut branch_state = HashMap::new();

  for active in &active_branches {
    if let Ok(state) = get_branch_status(repo, active, remote) {
      branch_state.insert(active.clone(), state);
    }
  }

  let reported_active = if !active_branches.is_empty() {
    active_branches
  } else if let Some(target) = get_target_branch(repo) {
    vec![target]
  } else {
    vec!["main".to_string()]
  };

  (reported_active, branch_state)
}

/// Returns the list of active virtual branches applied in the GitButler workspace.
pub fn get_active_branches(repo: &Repository) -> Vec<String> {
  let mut active = Vec::new();

  // virtual_branches.toml is the authoritative source of truth for GitButler virtual branches
  let vb_path = repo.path().join("gitbutler/virtual_branches.toml");
  if let Ok(content) = fs::read_to_string(&vb_path) {
    if let Ok(vb_file) = toml::from_str::<VirtualBranchesFile>(&content) {
      for branch in vb_file.branches.into_values() {
        if branch.in_workspace == Some(true) || branch.applied == Some(true) {
          if let Some(heads) = branch.heads {
            for head in heads {
              if head.archived != Some(true) {
                if let Some(name) = head.name {
                  if !name.is_empty() && !active.contains(&name) {
                    active.push(name);
                  }
                }
              }
            }
          }
          if active.is_empty() {
            if let Some(name) = branch.name {
              if !name.is_empty() && !active.contains(&name) {
                active.push(name);
              }
            }
          }
        }
      }
    }
  }

  active.sort();
  active
}

/// Resolves the integration/target branch configured for GitButler.
pub fn get_target_branch(repo: &Repository) -> Option<String> {
  if let Ok(config) = repo.config() {
    if let Ok(target_ref) = config.get_string("gitbutler.project.targetref") {
      let cleaned = clean_ref_name(&target_ref);
      if !cleaned.is_empty() {
        return Some(cleaned);
      }
    }
  }

  if let Ok(head_ref) = repo.find_reference("refs/remotes/origin/HEAD") {
    if let Some(target) = head_ref.symbolic_target() {
      let cleaned = clean_ref_name(target);
      if !cleaned.is_empty() {
        return Some(cleaned);
      }
    }
  }

  if repo.find_branch("main", BranchType::Local).is_ok() {
    return Some("main".to_string());
  }
  if repo.find_branch("master", BranchType::Local).is_ok() {
    return Some("master".to_string());
  }

  None
}

fn clean_ref_name(r: &str) -> String {
  if let Some(s) = r.strip_prefix("refs/remotes/") {
    if let Some((_remote, branch)) = s.split_once('/') {
      return branch.to_string();
    }
    return s.to_string();
  }
  if let Some(s) = r.strip_prefix("refs/heads/") {
    return s.to_string();
  }
  r.to_string()
}
