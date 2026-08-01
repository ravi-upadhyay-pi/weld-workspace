use anyhow::Result;
use log::info;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;

use crate::package::Package;

const PNPM_WORKSPACE_YAML: &str = "pnpm-workspace.yaml";

pub struct Pnpm;

impl Package for Pnpm {
  fn add_to_workspace(&self, repo_name: &str, _github_user: &str) -> Result<()> {
    add_to_pnpm_workspace(repo_name)
  }

  fn remove_from_workspace(&self, repo_name: &str) -> Result<()> {
    remove_from_pnpm_workspace(repo_name)
  }

  fn set_package_name(&self, package_name: &str) -> Result<()> {
    set_package_json_name(package_name)
  }

  fn is(&self, repo_name: &str) -> bool {
    std::path::Path::new(&format!("{}/package.json", repo_name)).exists()
  }
}

fn add_to_pnpm_workspace(package_name: &str) -> Result<()> {
  let package_json_path = format!("{}/package.json", package_name);
  if !std::path::Path::new(&package_json_path).exists() {
    anyhow::bail!(
      "Package '{}' does not have a package.json file",
      package_name
    );
  }
  let workspace_missing = !std::path::Path::new(PNPM_WORKSPACE_YAML).exists();
  info!(
    "📦 Adding package '{}' to workspace pnpm-workspace.yaml...",
    package_name
  );
  let mut data = read_workspace()?;
  if !data.packages.contains(&package_name.to_string()) {
    data.packages.push(package_name.to_string());
  }
  write_workspace(&data)?;
  if workspace_missing {
    info!("🌱 Created workspace pnpm-workspace.yaml (did not exist before).");
  }
  Ok(())
}

fn remove_from_pnpm_workspace(package_name: &str) -> Result<()> {
  let package_json_path = format!("{}/package.json", package_name);
  if !std::path::Path::new(&package_json_path).exists() {
    anyhow::bail!(
      "Package '{}' does not have a package.json file",
      package_name
    );
  }
  info!(
    "📦 Removing package '{}' from workspace pnpm-workspace.yaml...",
    package_name
  );
  let mut data = read_workspace()?;
  data.packages.retain(|p| p != package_name);
  write_workspace(&data)?;
  Ok(())
}

fn read_workspace() -> Result<PnpmWorkspaceYaml> {
  let content = match fs::read_to_string(PNPM_WORKSPACE_YAML) {
    Ok(c) => c,
    Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
    Err(e) => return Err(e.into()),
  };
  if content.trim().is_empty() {
    return Ok(PnpmWorkspaceYaml::default());
  }
  Ok(serde_yaml_ng::from_str(&content)?)
}

fn write_workspace(data: &PnpmWorkspaceYaml) -> Result<()> {
  let content = serde_yaml_ng::to_string(data)?;
  fs::write(PNPM_WORKSPACE_YAML, content)?;
  Ok(())
}

fn set_package_json_name(package_name: &str) -> Result<()> {
  let path = format!("{}/package.json", package_name);
  let content = fs::read_to_string(&path)?;
  let mut data: PackageJson = serde_json::from_str(&content)?;
  data.name = package_name.to_string();
  let new_content = serde_json::to_string_pretty(&data)?;
  fs::write(&path, new_content)?;
  Ok(())
}

#[derive(Deserialize, Serialize, Debug, Default)]
struct PnpmWorkspaceYaml {
  #[serde(default)]
  packages: Vec<String>,
  #[serde(flatten)]
  extra: HashMap<String, serde_yaml_ng::Value>,
}

#[derive(Deserialize, Serialize, Debug)]
struct PackageJson {
  name: String,
  #[serde(flatten)]
  extra: HashMap<String, serde_json::Value>,
}
