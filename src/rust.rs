use anyhow::Result;
use log::info;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;

use crate::package::Package;

pub struct Rust;

impl Package for Rust {
  fn add_to_workspace(&self, repo_name: &str, github_user: &str) -> Result<()> {
    add_to_cargo_toml(repo_name, github_user)
  }

  fn remove_from_workspace(&self, repo_name: &str) -> Result<()> {
    remove_from_cargo_toml(repo_name)
  }

  fn set_package_name(&self, package_name: &str) -> Result<()> {
    set_crate_name(package_name)
  }

  fn is(&self, repo_name: &str) -> bool {
    std::path::Path::new(&format!("{}/Cargo.toml", repo_name)).exists()
  }
}

fn add_to_cargo_toml(crate_name: &str, github_user: &str) -> Result<()> {
  let crate_cargo_path = format!("{}/Cargo.toml", crate_name);
  if !std::path::Path::new(&crate_cargo_path).exists() {
    anyhow::bail!("Crate '{}' does not have a Cargo.toml file", crate_name);
  }
  set_crate_name(crate_name)?;
  info!(
    "📦 Adding crate '{}' to workspace Cargo.toml...",
    crate_name
  );
  let workspace_missing = !std::path::Path::new("Cargo.toml").exists();
  let mut data = read_workspace_cargo_toml()?;
  let crate_str = crate_name.to_string();
  if !data.workspace.members.contains(&crate_str) {
    data.workspace.members.push(crate_str);
  }
  let patch_key = format!("https://github.com/{}/{}", github_user, crate_name);
  let mut patch_entry = HashMap::new();
  patch_entry.insert(
    crate_name.to_string(),
    Patch {
      path: crate_name.to_string(),
    },
  );
  data.patch.insert(patch_key, patch_entry);
  let new_content = toml::to_string(&data)?;
  fs::write("Cargo.toml", new_content)?;
  if workspace_missing {
    info!("🌱 Created workspace Cargo.toml (did not exist before).");
  }
  Ok(())
}

fn remove_from_cargo_toml(crate_name: &str) -> Result<()> {
  let crate_cargo_path = format!("{}/Cargo.toml", crate_name);
  if !std::path::Path::new(&crate_cargo_path).exists() {
    anyhow::bail!("Crate '{}' does not have a Cargo.toml file", crate_name);
  }
  info!(
    "📦 Removing crate '{}' from workspace Cargo.toml...",
    crate_name
  );
  let mut data = read_workspace_cargo_toml()?;
  data.workspace.members.retain(|m| m != crate_name);
  // Remove the crate from patch entries
  let mut keys_to_remove = Vec::new();
  for (patch_key, inner_map) in &mut data.patch {
    if inner_map.contains_key(crate_name) {
      inner_map.remove(crate_name);
      if inner_map.is_empty() {
        keys_to_remove.push(patch_key.clone());
      }
    }
  }
  for key in keys_to_remove {
    data.patch.remove(&key);
  }
  let new_content = toml::to_string(&data)?;
  fs::write("Cargo.toml", new_content)?;
  Ok(())
}

fn read_workspace_cargo_toml() -> Result<WorkspaceCargoToml> {
  let content = match fs::read_to_string("Cargo.toml") {
    Ok(c) => c,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
    Err(e) => return Err(e.into()),
  };
  if content.trim().is_empty() {
    return Ok(WorkspaceCargoToml::default());
  }
  Ok(toml::from_str(&content)?)
}

fn set_crate_name(crate_name: &str) -> Result<()> {
  let path = format!("{}/Cargo.toml", crate_name);
  let content = fs::read_to_string(&path)?;
  let mut data: CrateCargoToml = toml::from_str(&content)?;
  data.package.name = crate_name.to_string();
  let new_content = toml::to_string(&data)?;
  fs::write(&path, new_content)?;
  Ok(())
}

#[derive(Deserialize, Serialize, Debug, Default)]
struct WorkspaceCargoToml {
  #[serde(default)]
  workspace: Workspace,
  #[serde(default)]
  patch: HashMap<String, HashMap<String, Patch>>,
  #[serde(flatten)]
  extra: HashMap<String, toml::Value>,
}

#[derive(Deserialize, Serialize, Debug, Default)]
struct Workspace {
  #[serde(default)]
  members: Vec<String>,
  #[serde(flatten)]
  extra: HashMap<String, toml::Value>,
}

#[derive(Deserialize, Serialize, Debug)]
struct Patch {
  path: String,
}

#[derive(Deserialize, Serialize, Debug)]
struct CrateCargoToml {
  package: CratePackage,
  #[serde(flatten)]
  extra: HashMap<String, toml::Value>,
}

#[derive(Deserialize, Serialize, Debug)]
struct CratePackage {
  name: String,
  #[serde(flatten)]
  extra: HashMap<String, toml::Value>,
}
