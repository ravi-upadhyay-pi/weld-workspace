use anyhow::Result;
use clap::Subcommand;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;

use crate::git::{add_repo, create_repo, delete_repo};

const PACKAGE_JSON: &str = "package.json";
const TYPESCRIPT_TEMPLATE: &str = "typescript";

#[derive(Subcommand, Debug)]
pub enum BunCommands {
  Create {
    #[arg(value_name = "name")]
    package_name: String,
  },
  Add {
    #[arg(value_name = "name")]
    package_name: String,
  },
  Remove {
    #[arg(value_name = "name")]
    package_name: String,
  },
  Delete {
    #[arg(value_name = "name")]
    package_name: String,
  },
  AddToPackage {
    #[arg(value_name = "name")]
    package_name: String,
  },
  RemoveFromPackage {
    #[arg(value_name = "name")]
    package_name: String,
  },
}

pub fn handle_bun(command: BunCommands, github_user: &str) -> Result<()> {
  match command {
    BunCommands::Create { package_name } => {
      create_repo(&package_name, TYPESCRIPT_TEMPLATE, github_user)?;
      update_package_name(&package_name)?;
      add_to_package_json(&package_name)?;
    }
    BunCommands::Add { package_name } => {
      add_repo(&package_name, github_user)?;
      add_to_package_json(&package_name)?;
    }
    BunCommands::Remove { package_name } => {
      remove_from_package_json(&package_name)?;
      fs::remove_dir_all(&package_name)?;
    }
    BunCommands::Delete { package_name } => {
      remove_from_package_json(&package_name)?;
      delete_repo(&package_name, github_user)?;
    }
    BunCommands::AddToPackage { package_name } => {
      add_to_package_json(&package_name)?;
    }
    BunCommands::RemoveFromPackage { package_name } => {
      remove_from_package_json(&package_name)?;
    }
  }
  Ok(())
}

pub fn add_to_package_json(package_name: &str) -> Result<()> {
  let package_json_path = format!("{}/{}", package_name, PACKAGE_JSON);
  if !std::path::Path::new(&package_json_path).exists() {
    anyhow::bail!(
      "Package '{}' does not have a package.json file",
      package_name
    );
  }
  let content = fs::read_to_string(PACKAGE_JSON)?;
  let mut data: PackageJson = serde_json::from_str(&content)?;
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
  Ok(())
}

pub fn remove_from_package_json(package_name: &str) -> Result<()> {
  let package_json_path = format!("{}/{}", package_name, PACKAGE_JSON);
  if !std::path::Path::new(&package_json_path).exists() {
    anyhow::bail!(
      "Package '{}' does not have a package.json file",
      package_name
    );
  }
  let content = fs::read_to_string(PACKAGE_JSON)?;
  let mut data: PackageJson = serde_json::from_str(&content)?;
  data.workspaces.retain(|w| w != package_name);
  data.overrides.remove(package_name);
  let new_content = serde_json::to_string_pretty(&data)?;
  fs::write(PACKAGE_JSON, new_content)?;
  Ok(())
}

pub fn update_package_name(package_name: &str) -> Result<()> {
  let path = format!("{}/{}", package_name, PACKAGE_JSON);
  let content = fs::read_to_string(&path)?;
  let mut data: CratePackageJson = serde_json::from_str(&content)?;
  data.name = package_name.to_string();
  let new_content = serde_json::to_string_pretty(&data)?;
  fs::write(&path, new_content)?;
  Ok(())
}

#[derive(Deserialize, Serialize, Debug)]
struct PackageJson {
  #[serde(default)]
  workspaces: Vec<String>,
  #[serde(default)]
  overrides: HashMap<String, Value>,
  #[serde(flatten)]
  extra: HashMap<String, Value>,
}

#[derive(Deserialize, Serialize, Debug)]
struct CratePackageJson {
  name: String,
  #[serde(flatten)]
  extra: HashMap<String, Value>,
}
