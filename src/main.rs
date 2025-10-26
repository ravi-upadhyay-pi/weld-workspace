use anyhow::{anyhow, Result};
use clap::Parser;
use log::info;
use std::env;
use std::io::{self, Write};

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
    Commands::Add { repo_name, user } => handle_add(repo_name, get_user(user)?),
    Commands::Create {
      repo_name,
      template,
      user,
      yes,
    } => handle_create(repo_name, template, get_user(user)?, yes),
    Commands::Delete {
      repo_name,
      user,
      yes,
    } => handle_delete(repo_name, get_user(user)?, yes),
    Commands::Rename {
      old_name,
      new_name,
      user,
      yes,
    } => handle_rename(old_name, new_name, get_user(user)?, yes),
    Commands::Remove { repo_name } => handle_remove(repo_name),
  }
}

fn handle_add(repo_name: String, user: String) -> Result<()> {
   info!(
     "🔄 Cloning repository '{}' from user '{}'...",
     repo_name, user
   );
   git::clone_repo(&repo_name, &user)?;
   let package = get_package_handler(&repo_name);
   package.add_to_workspace(&repo_name, &user)?;
   info!("✅ Success.");
   Ok(())
}

fn handle_create(repo_name: String, template: String, user: String, yes: bool) -> Result<()> {
  let message = format!(
    "This will create a new repository '{}' from template '{}' for user '{}'",
    repo_name, template, user
  );
  if !yes && !confirm_action(&message)? {
    return Ok(());
  }
  info!(
    "🏗️ Creating repository '{}' from template '{}' for user '{}'...",
    repo_name, template, user
  );
  git::create_repo(&repo_name, &template, &user)?;
  let package = get_package_handler(&repo_name);
  package.set_package_name(&repo_name)?;
  package.add_to_workspace(&repo_name, &user)?;
  info!("✅ Success.");
  Ok(())
}

fn handle_delete(repo_name: String, user: String, yes: bool) -> Result<()> {
  let message = format!(
    "This will delete the repository '{}' and its remote for user '{}'",
    repo_name, user
  );
  if !yes && !confirm_action(&message)? {
    return Ok(());
  }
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
