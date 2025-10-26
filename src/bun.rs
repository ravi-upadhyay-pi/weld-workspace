use anyhow::Result;
use log::info;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;

use crate::package::Package;

const PACKAGE_JSON: &str = "package.json";

pub struct Bun;

impl Package for Bun {
  fn add_to_workspace(&self, repo_name: &str, _github_user: &str) -> Result<()> {
    add_to_package_json(repo_name)
  }

  fn remove_from_workspace(&self, repo_name: &str) -> Result<()> {
    remove_from_package_json(repo_name)
  }

  fn set_package_name(&self, package_name: &str) -> Result<()> {
    set_package_json_name(package_name)
  }

  fn is(&self, repo_name: &str) -> bool {
    std::path::Path::new(&format!("{}/package.json", repo_name)).exists()
  }
}

fn add_to_package_json(package_name: &str) -> Result<()> {
  let package_json_path = format!("{}/{}", package_name, PACKAGE_JSON);
  if !std::path::Path::new(&package_json_path).exists() {
    anyhow::bail!(
      "Package '{}' does not have a package.json file",
      package_name
    );
  }
  info!(
    "📦 Adding package '{}' to workspace package.json...",
    package_name
  );
  let content = fs::read_to_string(PACKAGE_JSON)?;
  let mut data: WorkspacePackageJson = serde_json::from_str(&content)?;
  let pkg_str = package_name.to_string();
  if !data.workspaces.contains(&pkg_str) {
    data.workspaces.push(pkg_str);
  }
  data.overrides.insert(
    package_name.to_string(),
    json!(format!("./{}", package_name)),
  );
  let new_content = serde_json::to_string_pretty(&data)?;
  fs::write(PACKAGE_JSON, new_content)?;
  info!("✅ Package '{}' added to workspace.", package_name);
  Ok(())
}

fn remove_from_package_json(package_name: &str) -> Result<()> {
  let package_json_path = format!("{}/{}", package_name, PACKAGE_JSON);
  if !std::path::Path::new(&package_json_path).exists() {
    anyhow::bail!(
      "Package '{}' does not have a package.json file",
      package_name
    );
  }
  info!(
    "📦 Removing package '{}' from workspace package.json...",
    package_name
  );
  let content = fs::read_to_string(PACKAGE_JSON)?;
  let mut data: WorkspacePackageJson = serde_json::from_str(&content)?;
  data.workspaces.retain(|w| w != package_name);
  data.overrides.remove(package_name);
  let new_content = serde_json::to_string_pretty(&data)?;
  fs::write(PACKAGE_JSON, new_content)?;
  info!("✅ Package '{}' removed from workspace.", package_name);
  Ok(())
}

fn set_package_json_name(package_name: &str) -> Result<()> {
  let path = format!("{}/{}", package_name, PACKAGE_JSON);
  let content = fs::read_to_string(&path)?;
  let mut data: PackageJson = serde_json::from_str(&content)?;
  data.name = package_name.to_string();
  let new_content = serde_json::to_string_pretty(&data)?;
  fs::write(&path, new_content)?;
  Ok(())
}

#[derive(Deserialize, Serialize, Debug)]
struct WorkspacePackageJson {
  #[serde(default)]
  workspaces: Vec<String>,
  #[serde(default)]
  overrides: HashMap<String, Value>,
  #[serde(flatten)]
  extra: HashMap<String, Value>,
}

#[derive(Deserialize, Serialize, Debug)]
struct PackageJson {
  name: String,
  #[serde(flatten)]
  extra: HashMap<String, Value>,
}
