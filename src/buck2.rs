use anyhow::Result;
use log::info;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::bazel::normalize_rel_path;
use crate::package::Package;

const BUCKCONFIG: &str = ".buckconfig";
const BUCKROOT: &str = ".buckroot";
const BUCK_MARKERS: &[&str] = &[BUCKCONFIG, BUCKROOT, "BUCK", "BUCK.v2"];
const REPOSITORIES_SECTION: &str = "repositories";
const CELLS_SECTION: &str = "cells";
const EXTERNAL_CELLS_SECTION: &str = "external_cells";
const WSU_LOCAL_PREFIX: &str = "# wsu:local:";
const WSU_ORIGINAL_PREFIX: &str = "# wsu:original:";
const WSU_REMOTE_CELL_PREFIX: &str = "# wsu:remote-cell:";

pub struct Buck2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Buck2Override {
  pub cell_name: String,
  pub path: String,
  pub managed: bool,
}

impl Package for Buck2 {
  fn add_to_workspace(&self, repo_name: &str, _github_user: &str) -> Result<()> {
    add_to_buckconfig(repo_name)
  }

  fn remove_from_workspace(&self, repo_name: &str) -> Result<()> {
    remove_from_buckconfig(repo_name)
  }

  fn set_package_name(&self, package_name: &str) -> Result<()> {
    set_buck_cell_name(package_name)
  }

  fn is(&self, repo_name: &str) -> bool {
    let base = Path::new(repo_name);
    BUCK_MARKERS.iter().any(|marker| base.join(marker).exists())
  }

  fn has_workspace_entry(&self, repo_name: &str) -> bool {
    let target = normalize_rel_path(repo_name);
    workspace_overrides()
      .into_iter()
      .any(|entry| normalize_rel_path(&entry.path) == target)
  }

  fn rename_package(&self, old_name: &str, new_name: &str) -> Result<()> {
    let config_path = Path::new(new_name).join(BUCKCONFIG);
    if !config_path.exists() {
      return Ok(());
    }
    let content = fs::read_to_string(&config_path)?;
    if parse_self_cell_name(&content).as_deref() == Some(old_name) {
      set_buck_cell_name(new_name)?;
    }
    Ok(())
  }
}

/// Returns local cell overrides configured in the workspace root `.buckconfig`.
pub fn workspace_overrides() -> Vec<Buck2Override> {
  let Ok(content) = fs::read_to_string(BUCKCONFIG) else {
    return Vec::new();
  };
  parse_workspace_overrides(&content)
}

fn add_to_buckconfig(repo_name: &str) -> Result<()> {
  if !Buck2.is(repo_name) {
    anyhow::bail!(
      "Package '{}' does not have Buck2 configuration files",
      repo_name
    );
  }
  let cell_name = read_package_cell_name(repo_name);
  let workspace_missing = !Path::new(BUCKCONFIG).exists();
  info!(
    "📦 Adding Buck2 cell '{}' ({}) to workspace .buckconfig...",
    cell_name, repo_name
  );
  let content = read_or_init_workspace_buckconfig()?;
  let updated = add_override_to_content(&content, &cell_name, repo_name);
  fs::write(BUCKCONFIG, updated)?;
  if workspace_missing {
    if !Path::new(BUCKROOT).exists() {
      fs::write(BUCKROOT, "")?;
    }
    info!("🌱 Created workspace .buckconfig (did not exist before).");
  }
  Ok(())
}

fn remove_from_buckconfig(repo_name: &str) -> Result<()> {
  if !Path::new(BUCKCONFIG).exists() {
    return Ok(());
  }
  let mut target_cells = HashSet::new();
  if let Ok(pkg_content) = fs::read_to_string(Path::new(repo_name).join(BUCKCONFIG)) {
    if let Some(cell) = parse_self_cell_name(&pkg_content) {
      target_cells.insert(cell);
    }
  }
  info!(
    "📦 Removing Buck2 cell override for '{}' from workspace .buckconfig...",
    repo_name
  );
  let content = fs::read_to_string(BUCKCONFIG)?;
  let updated = remove_override_from_content(&content, repo_name, &target_cells);
  fs::write(BUCKCONFIG, updated)?;
  Ok(())
}

fn set_buck_cell_name(package_name: &str) -> Result<()> {
  let config_path = Path::new(package_name).join(BUCKCONFIG);
  if !config_path.exists() {
    return Ok(());
  }
  let content = fs::read_to_string(&config_path)?;
  let updated = rename_self_cell_in_content(&content, package_name);
  fs::write(&config_path, updated)?;
  Ok(())
}

fn read_or_init_workspace_buckconfig() -> Result<String> {
  match fs::read_to_string(BUCKCONFIG) {
    Ok(content) if !content.trim().is_empty() => Ok(content),
    Ok(_) => Ok(default_workspace_buckconfig()),
    Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(default_workspace_buckconfig()),
    Err(err) => Err(err.into()),
  }
}

fn default_workspace_buckconfig() -> String {
  format!("[{}]\nroot = .\n", REPOSITORIES_SECTION)
}

fn read_package_cell_name(repo_name: &str) -> String {
  let config_path = Path::new(repo_name).join(BUCKCONFIG);
  fs::read_to_string(config_path)
    .ok()
    .and_then(|content| parse_self_cell_name(&content))
    .unwrap_or_else(|| repo_name.to_string())
}

fn parse_self_cell_name(content: &str) -> Option<String> {
  let mut section = String::new();
  for line in content.lines() {
    if let Some(header) = parse_section_header(line) {
      section = header.to_string();
      continue;
    }
    if !is_repo_section(&section) {
      continue;
    }
    if let Some((key, value)) = parse_key_value(line) {
      if key != "root" && normalize_rel_path(value) == "." {
        return Some(key.to_string());
      }
    }
  }
  None
}

fn rename_self_cell_in_content(content: &str, new_cell: &str) -> String {
  let mut section = String::new();
  let mut out = Vec::new();
  for line in content.lines() {
    if let Some(header) = parse_section_header(line) {
      section = header.to_string();
      out.push(line.to_string());
      continue;
    }
    if is_repo_section(&section) {
      if let Some((key, value)) = parse_key_value(line) {
        if key != "root" && normalize_rel_path(value) == "." {
          out.push(format!("{} = .", new_cell));
          continue;
        }
      }
    }
    out.push(line.to_string());
  }
  format_lines(&out)
}

fn parse_workspace_overrides(content: &str) -> Vec<Buck2Override> {
  let external_cells = collect_active_external_cells(content);
  let mut overrides = Vec::new();
  let mut section = String::new();
  let mut pending_managed_cell: Option<String> = None;
  for line in content.lines() {
    if let Some(header) = parse_section_header(line) {
      section = header.to_string();
      pending_managed_cell = None;
      continue;
    }
    if !is_repo_section(&section) {
      continue;
    }
    if let Some(managed_cell) = parse_local_marker(line) {
      pending_managed_cell = Some(managed_cell.to_string());
      continue;
    }
    if let Some((key, value)) = parse_key_value(line) {
      let managed = pending_managed_cell.take().as_deref() == Some(key);
      if key == "root" || normalize_rel_path(value) == "." || external_cells.contains(key) {
        continue;
      }
      overrides.push(Buck2Override {
        cell_name: key.to_string(),
        path: value.to_string(),
        managed,
      });
      continue;
    }
    if !line.trim().is_empty() && !is_comment_line(line) {
      pending_managed_cell = None;
    }
  }
  overrides
}

fn collect_active_external_cells(content: &str) -> HashSet<String> {
  let mut cells = HashSet::new();
  let mut section = String::new();
  for line in content.lines() {
    if let Some(header) = parse_section_header(line) {
      section = header.to_string();
      continue;
    }
    if section == EXTERNAL_CELLS_SECTION {
      if let Some((key, _)) = parse_key_value(line) {
        cells.insert(key.to_string());
      }
    }
  }
  cells
}

fn add_override_to_content(content: &str, cell_name: &str, repo_name: &str) -> String {
  let target_section = pick_repo_section(content);
  let normalized = ensure_repo_section(content, target_section);
  let with_repo = upsert_repo_entry(&normalized, target_section, cell_name, repo_name);
  disable_external_cell(&with_repo, cell_name)
}

fn remove_override_from_content(
  content: &str,
  repo_name: &str,
  known_cells: &HashSet<String>,
) -> String {
  let norm_repo = normalize_rel_path(repo_name);
  let mut target_cells = known_cells.clone();
  for entry in parse_workspace_overrides(content) {
    if normalize_rel_path(&entry.path) == norm_repo {
      target_cells.insert(entry.cell_name);
    }
  }
  let without_repo = restore_or_remove_repo_entry(content, norm_repo, &target_cells);
  restore_external_cells(&without_repo, &target_cells)
}

fn pick_repo_section(content: &str) -> &'static str {
  let mut has_repositories = false;
  let mut has_cells = false;
  for line in content.lines() {
    match parse_section_header(line) {
      Some(REPOSITORIES_SECTION) => has_repositories = true,
      Some(CELLS_SECTION) => has_cells = true,
      _ => {}
    }
  }
  if has_repositories || !has_cells {
    REPOSITORIES_SECTION
  } else {
    CELLS_SECTION
  }
}

fn ensure_repo_section(content: &str, target_section: &str) -> String {
  let has_section = content
    .lines()
    .any(|line| parse_section_header(line) == Some(target_section));
  if has_section {
    return content.to_string();
  }
  let trimmed = content.trim_end();
  if trimmed.is_empty() {
    format!("[{}]\nroot = .\n", target_section)
  } else {
    format!("{}\n\n[{}]\nroot = .\n", trimmed, target_section)
  }
}

fn upsert_repo_entry(
  content: &str,
  target_section: &str,
  cell_name: &str,
  repo_name: &str,
) -> String {
  let lines: Vec<&str> = content.lines().collect();
  let mut out: Vec<String> = Vec::new();
  let mut section = String::new();
  let mut replaced = false;
  let mut idx = 0;
  while idx < lines.len() {
    let line = lines[idx];
    if let Some(header) = parse_section_header(line) {
      if section == target_section && !replaced {
        insert_managed_entry_before_trailing_blanks(&mut out, cell_name, repo_name);
        replaced = true;
      }
      section = header.to_string();
      out.push(line.to_string());
      idx += 1;
      continue;
    }
    if section == target_section {
      if let Some((key, value)) = parse_key_value(line) {
        if key == cell_name {
          let has_original = has_preceding_original(&out, cell_name);
          let has_local = out
            .last()
            .and_then(|prev| parse_local_marker(prev))
            .is_some_and(|c| c == cell_name);
          if !has_original && normalize_rel_path(value) != normalize_rel_path(repo_name) {
            out.push(format!("{}{} = {}", WSU_ORIGINAL_PREFIX, cell_name, value));
          }
          if !has_local {
            out.push(format!("{}{}", WSU_LOCAL_PREFIX, cell_name));
          }
          out.push(format!("{} = {}", cell_name, repo_name));
          replaced = true;
          idx += 1;
          continue;
        }
      }
    }
    out.push(line.to_string());
    idx += 1;
  }
  if section == target_section && !replaced {
    insert_managed_entry_before_trailing_blanks(&mut out, cell_name, repo_name);
  }
  format_lines(&out)
}

fn has_preceding_original(out: &[String], cell_name: &str) -> bool {
  for line in out.iter().rev() {
    if parse_local_marker(line) == Some(cell_name) {
      continue;
    }
    return parse_original_marker(line).is_some_and(|(cell, _)| cell == cell_name);
  }
  false
}

fn insert_managed_entry_before_trailing_blanks(
  out: &mut Vec<String>,
  cell_name: &str,
  repo_name: &str,
) {
  let mut trailing_blanks = 0;
  while out.last().is_some_and(|line| line.trim().is_empty()) {
    out.pop();
    trailing_blanks += 1;
  }
  out.push(format!("{}{}", WSU_LOCAL_PREFIX, cell_name));
  out.push(format!("{} = {}", cell_name, repo_name));
  for _ in 0..trailing_blanks {
    out.push(String::new());
  }
}

fn disable_external_cell(content: &str, cell_name: &str) -> String {
  let mut out = Vec::new();
  let mut section = String::new();
  for line in content.lines() {
    if let Some(header) = parse_section_header(line) {
      section = header.to_string();
      out.push(line.to_string());
      continue;
    }
    if section == EXTERNAL_CELLS_SECTION {
      if let Some((key, value)) = parse_key_value(line) {
        if key == cell_name {
          out.push(format!("{}{} = {}", WSU_REMOTE_CELL_PREFIX, key, value));
          continue;
        }
      }
    }
    out.push(line.to_string());
  }
  format_lines(&out)
}

fn restore_or_remove_repo_entry(
  content: &str,
  norm_repo: &str,
  target_cells: &HashSet<String>,
) -> String {
  let mut out = Vec::new();
  let mut section = String::new();
  for line in content.lines() {
    if let Some(header) = parse_section_header(line) {
      section = header.to_string();
      out.push(line.to_string());
      continue;
    }
    if is_repo_section(&section) {
      if let Some((cell, orig_val)) = parse_original_marker(line) {
        if target_cells.contains(cell) {
          out.push(format!("{} = {}", cell, orig_val));
          continue;
        }
      }
      if let Some(cell) = parse_local_marker(line) {
        if target_cells.contains(cell) {
          continue;
        }
      }
      if let Some((key, value)) = parse_key_value(line) {
        if target_cells.contains(key) || normalize_rel_path(value) == norm_repo {
          continue;
        }
      }
    }
    out.push(line.to_string());
  }
  format_lines(&out)
}

fn restore_external_cells(content: &str, target_cells: &HashSet<String>) -> String {
  let mut out = Vec::new();
  let mut section = String::new();
  for line in content.lines() {
    if let Some(header) = parse_section_header(line) {
      section = header.to_string();
      out.push(line.to_string());
      continue;
    }
    if section == EXTERNAL_CELLS_SECTION {
      if let Some((cell, orig_val)) = parse_remote_cell_marker(line) {
        if target_cells.contains(cell) {
          out.push(format!("{} = {}", cell, orig_val));
          continue;
        }
      }
    }
    out.push(line.to_string());
  }
  format_lines(&out)
}

fn is_repo_section(section: &str) -> bool {
  section == REPOSITORIES_SECTION || section == CELLS_SECTION
}

fn is_comment_line(line: &str) -> bool {
  let trimmed = line.trim_start();
  trimmed.starts_with('#') || trimmed.starts_with(';')
}

fn parse_section_header(line: &str) -> Option<&str> {
  let trimmed = line.trim();
  let inner = trimmed.strip_prefix('[')?.strip_suffix(']')?;
  Some(inner.trim())
}

fn parse_key_value(line: &str) -> Option<(&str, &str)> {
  let trimmed = line.trim();
  if trimmed.is_empty() || is_comment_line(trimmed) || trimmed.starts_with('[') {
    return None;
  }
  let (key, value) = trimmed.split_once('=')?;
  Some((key.trim(), value.trim()))
}

fn parse_local_marker(line: &str) -> Option<&str> {
  line.trim().strip_prefix(WSU_LOCAL_PREFIX).map(str::trim)
}

fn parse_original_marker(line: &str) -> Option<(&str, &str)> {
  let rest = line.trim().strip_prefix(WSU_ORIGINAL_PREFIX)?;
  let (cell, value) = rest.split_once('=')?;
  Some((cell.trim(), value.trim()))
}

fn parse_remote_cell_marker(line: &str) -> Option<(&str, &str)> {
  let rest = line.trim().strip_prefix(WSU_REMOTE_CELL_PREFIX)?;
  let (cell, value) = rest.split_once('=')?;
  Some((cell.trim(), value.trim()))
}

fn format_lines(lines: &[String]) -> String {
  if lines.is_empty() {
    String::new()
  } else {
    format!("{}\n", lines.join("\n"))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn add_and_remove_preserves_remote_cell_and_external_cells_fallback() {
    let initial = concat!(
      "[repositories]\n",
      "root = .\n",
      "prelude = prelude\n",
      "my_lib = external/my_lib\n\n",
      "[external_cells]\n",
      "my_lib = git\n\n",
      "[external_cell_my_lib]\n",
      "git_origin = https://github.com/org/my-lib.git\n",
      "commit_hash = deadbeef\n"
    );

    let added = add_override_to_content(initial, "my_lib", "my-lib");
    assert!(added.contains("my_lib = my-lib\n"));
    assert!(added.contains("# wsu:original:my_lib = external/my_lib\n"));
    assert!(added.contains("# wsu:remote-cell:my_lib = git\n"));
    assert!(collect_active_external_cells(&added).is_empty());

    let removed = remove_override_from_content(&added, "my-lib", &HashSet::new());
    assert_eq!(removed, initial);
  }

  #[test]
  fn add_and_remove_without_prior_entry_restores_clean_repositories_section() {
    let initial = "[repositories]\nroot = .\n";

    let added = add_override_to_content(initial, "pkg", "pkg");
    assert!(added.contains("# wsu:local:pkg\npkg = pkg\n"));

    let removed = remove_override_from_content(&added, "pkg", &HashSet::new());
    assert_eq!(removed, initial);
  }

  #[test]
  fn add_override_is_idempotent() {
    let initial = "[repositories]\nroot = .\nmy_lib = vendor/my_lib\n";

    let once = add_override_to_content(initial, "my_lib", "my-lib");
    let twice = add_override_to_content(&once, "my_lib", "my-lib");

    assert_eq!(once, twice);
  }

  #[test]
  fn parse_self_cell_and_rename_updates_non_root_entry() {
    let content = "[repositories]\nroot = .\ntemplate = .\nprelude = prelude\n";

    assert_eq!(parse_self_cell_name(content).as_deref(), Some("template"));
    let renamed = rename_self_cell_in_content(content, "my_pkg");
    assert_eq!(
      renamed,
      "[repositories]\nroot = .\nmy_pkg = .\nprelude = prelude\n"
    );
  }

  #[test]
  fn existing_cells_section_is_reused_instead_of_adding_repositories() {
    let initial = "[cells]\nroot = .\n";

    let added = add_override_to_content(initial, "lib_a", "lib-a");
    assert!(!added.contains("[repositories]"));
    assert!(added.contains("lib_a = lib-a\n"));

    let removed = remove_override_from_content(&added, "lib-a", &HashSet::new());
    assert_eq!(removed, initial);
  }
}
