use anyhow::Result;
use clap::Parser;
use log::info;
use std::env;
use std::io::Write;

mod bun;
mod commands;
mod git;
mod package;
mod rust;

use crate::commands::Commands;
use crate::package::get_package_handler;

#[tokio::main]
async fn main() -> Result<()> {
  env_logger::builder()
    .filter_level(log::LevelFilter::Info)
    .format(|buf, record| writeln!(buf, "{}", record.args()))
    .init();
  let args = Commands::parse();
  handle(args)?;
  Ok(())
}

fn handle(command: Commands) -> Result<()> {
  match command {
    Commands::Add { repo_name, user } => {
      let user = user.unwrap_or_else(get_default_user);
      handle_add(repo_name, user)
    }
    Commands::Create {
      repo_name,
      template,
      user,
    } => {
      let user = user.unwrap_or_else(get_default_user);
      handle_create(repo_name, template, user)
    }
    Commands::Delete { repo_name, user } => {
      let user = user.unwrap_or_else(get_default_user);
      handle_delete(repo_name, user)
    }
    Commands::Rename {
      old_name,
      new_name,
      user,
    } => {
      let user = user.unwrap_or_else(get_default_user);
      handle_rename(old_name, new_name, user)
    }
    Commands::Remove { repo_name } => handle_remove(repo_name),
  }
}

fn get_default_user() -> String {
  env::var("GITHUB_USER").unwrap_or("rmnrp".into())
}

fn handle_add(repo_name: String, user: String) -> Result<()> {
  info!(
    "🔄 Cloning repository '{}' from user '{}'...",
    repo_name, user
  );
  git::clone_repo(&repo_name, &user)?;
  info!("✅ Repository '{}' cloned successfully.", repo_name);
  let package = get_package_handler(&repo_name);
  package.add_to_workspace(&repo_name, &user)?;
  Ok(())
}

fn handle_create(repo_name: String, template: String, user: String) -> Result<()> {
  info!(
    "🏗️ Creating repository '{}' from template '{}' for user '{}'...",
    repo_name, template, user
  );
  git::create_repo(&repo_name, &template, &user)?;
  info!(
    "✅ Repository '{}' created and pushed to GitHub.",
    repo_name
  );
  let package = get_package_handler(&repo_name);
  package.set_package_name(&repo_name)?;
  package.add_to_workspace(&repo_name, &user)?;
  Ok(())
}

fn handle_delete(repo_name: String, user: String) -> Result<()> {
  let package = get_package_handler(&repo_name);
  package.remove_from_workspace(&repo_name)?;
  info!(
    "🗑️ Deleting repository '{}' and remote for user '{}'...",
    repo_name, user
  );
  git::delete_repo(&repo_name, &user)?;
  info!("✅ Repository '{}' deleted successfully.", repo_name);
  Ok(())
}

fn handle_rename(old_name: String, new_name: String, user: String) -> Result<()> {
  let package = get_package_handler(&old_name);
  package.remove_from_workspace(&old_name)?;
  package.add_to_workspace(&new_name, &user)?;
  info!(
    "🔄 Renaming repository from '{}' to '{}'...",
    old_name, new_name
  );
  git::rename_repo(&old_name, &new_name)?;
  info!("✅ Repository renamed to '{}'.", new_name);
  Ok(())
}

fn handle_remove(repo_name: String) -> Result<()> {
  info!("🗑️ Removing repository '{}' locally...", repo_name);
  git::remove_repo(&repo_name)?;
  info!("✅ Repository '{}' removed successfully.", repo_name);
  Ok(())
}
