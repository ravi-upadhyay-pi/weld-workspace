use anyhow::Result;
use clap::Subcommand;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use toml::Value;

use crate::git::{add_repo, create_repo, delete_repo};

#[derive(Subcommand, Debug)]
pub enum RustCommands {
  Create {
    #[arg(value_name = "name")]
    crate_name: String,
  },
  Add {
    #[arg(value_name = "name")]
    crate_name: String,
  },
  Remove {
    #[arg(value_name = "name")]
    crate_name: String,
  },
  Delete {
    #[arg(value_name = "name")]
    crate_name: String,
  },
  AddToCargo {
    #[arg(value_name = "name")]
    crate_name: String,
  },
  RemoveFromCargo {
    #[arg(value_name = "name")]
    crate_name: String,
  },
}

pub fn handle_rust_command(command: RustCommands, github_user: &str) -> Result<()> {
  match command {
    RustCommands::Create { crate_name } => {
      create_repo(&crate_name, "rust", github_user)?;
      update_package_name(&crate_name)?;
      add_to_cargo_toml(&crate_name, github_user)?;
    }
    RustCommands::Add { crate_name } => {
      add_repo(&crate_name, github_user)?;
      add_to_cargo_toml(&crate_name, github_user)?;
    }
    RustCommands::Remove { crate_name } => {
      remove_from_cargo_toml(&crate_name, github_user)?;
      fs::remove_dir_all(&crate_name)?;
    }
    RustCommands::Delete { crate_name } => {
      remove_from_cargo_toml(&crate_name, github_user)?;
      delete_repo(&crate_name, github_user)?;
    }
    RustCommands::AddToCargo { crate_name } => {
      add_to_cargo_toml(&crate_name, github_user)?;
    }
    RustCommands::RemoveFromCargo { crate_name } => {
      remove_from_cargo_toml(&crate_name, github_user)?;
    }
  }
  Ok(())
}

pub fn add_to_cargo_toml(crate_name: &str, github_user: &str) -> Result<()> {
  let crate_cargo_path = format!("{}/Cargo.toml", crate_name);
  if !std::path::Path::new(&crate_cargo_path).exists() {
    anyhow::bail!("Crate '{}' does not have a Cargo.toml file", crate_name);
  }
  update_package_name(crate_name)?;
  let content = fs::read_to_string("Cargo.toml")?;
  let mut data: CargoToml = toml::from_str(&content)?;
  let crate_str = crate_name.to_string();
  if !data.workspace.members.contains(&crate_str) {
    data.workspace.members.push(crate_str);
  }
  let patch_key = format!("https://github.com/{}/{}", github_user, crate_name);
  let mut patch_entry = HashMap::new();
  patch_entry.insert(
    crate_name.to_string(),
    PatchEntry {
      path: crate_name.to_string(),
    },
  );
  data.patch.insert(patch_key, patch_entry);
  let new_content = toml::to_string(&data)?;
  fs::write("Cargo.toml", new_content)?;
  Ok(())
}

pub fn remove_from_cargo_toml(crate_name: &str, github_user: &str) -> Result<()> {
  let crate_cargo_path = format!("{}/Cargo.toml", crate_name);
  if !std::path::Path::new(&crate_cargo_path).exists() {
    anyhow::bail!("Crate '{}' does not have a Cargo.toml file", crate_name);
  }
  let content = fs::read_to_string("Cargo.toml")?;
  let mut data: CargoToml = toml::from_str(&content)?;
  data.workspace.members.retain(|m| m != crate_name);
  let patch_key = format!("https://github.com/{}/{}", github_user, crate_name);
  data.patch.remove(&patch_key);
  let new_content = toml::to_string(&data)?;
  fs::write("Cargo.toml", new_content)?;
  Ok(())
}

pub fn update_package_name(crate_name: &str) -> Result<()> {
  let path = format!("{}/Cargo.toml", crate_name);
  let content = fs::read_to_string(&path)?;
  let mut data: CrateCargoToml = toml::from_str(&content)?;
  data.package.name = crate_name.to_string();
  let new_content = toml::to_string(&data)?;
  fs::write(&path, new_content)?;
  Ok(())
}

#[derive(Deserialize, Serialize, Debug)]
struct CargoToml {
  #[serde(default)]
  workspace: Workspace,
  #[serde(default)]
  patch: HashMap<String, HashMap<String, PatchEntry>>,
  #[serde(flatten)]
  extra: HashMap<String, Value>,
}

#[derive(Deserialize, Serialize, Debug, Default)]
struct Workspace {
  #[serde(default)]
  members: Vec<String>,
  #[serde(flatten)]
  extra: HashMap<String, Value>,
}

#[derive(Deserialize, Serialize, Debug)]
struct PatchEntry {
  path: String,
}

#[derive(Deserialize, Serialize, Debug)]
struct CrateCargoToml {
  package: Package,
  #[serde(flatten)]
  extra: HashMap<String, Value>,
}

#[derive(Deserialize, Serialize, Debug)]
struct Package {
  name: String,
  version: String,
  edition: String,
  #[serde(flatten)]
  extra: HashMap<String, Value>,
}
