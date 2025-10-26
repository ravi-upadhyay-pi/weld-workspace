use anyhow::{anyhow, Result};
use clap::Parser;
use log::info;
use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use xshell::cmd;
use xshell::Shell;

mod bun;
mod commands;
mod git;
mod github;
mod package;
mod rust;

use crate::commands::Commands;
use crate::git::find_git_repos;
use crate::git::REPO_SYMBOL;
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
    Commands::Status { remote } => handle_status(&remote),
    Commands::All { command } => handle_all(command),
  }
}

fn handle_add(repo_name: String, user: String) -> Result<()> {
  info!(
    "🔄 Cloning repository '{}' from user '{}'...",
    repo_name, user
  );
  github::clone_repo(&repo_name, &user)?;
  let package = get_package_handler(&repo_name);
  package.add_to_workspace(&repo_name, &user)?;
  info!("✅ Success.");
  Ok(())
}

fn handle_create(repo_name: String, template: String, user: String, yes: bool) -> Result<()> {
  let confirmation_message = format!(
    "This will create a new repository '{}' from template '{}' for user '{}'",
    repo_name, template, user
  );
  if !yes && !confirm_action(&confirmation_message)? {
    return Ok(());
  }
  info!(
    "🏗️ Creating repository '{}' from template '{}' for user '{}'...",
    repo_name, template, user
  );
  if Path::new(&repo_name).exists() {
    anyhow::bail!("Directory '{}' already exists.", repo_name);
  }
  let template_path = Path::new(&template);
  if !template_path.is_dir() {
    anyhow::bail!("Template '{}' is not a directory.", template);
  }
  let template_path_absolute = template_path.canonicalize()?;
  fs::create_dir(&repo_name)?;
  let sh = Shell::new()?;
  cmd!(sh, "cp -r {template_path_absolute}/. {repo_name}/").run()?;
  let package = get_package_handler(&repo_name);
  package.set_package_name(&repo_name)?;
  package.add_to_workspace(&repo_name, &user)?;
  github::create_repo(&repo_name, &user)?;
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
  github::delete_repo(&repo_name, &user)?;
  info!("✅ Success.");
  Ok(())
}

fn handle_rename(old_name: String, new_name: String, user: String, yes: bool) -> Result<()> {
  let message = format!(
    "This will rename the repository from '{}' to '{}' for user '{}'",
    old_name, new_name, user
  );
  if !yes && !confirm_action(&message)? {
    return Ok(());
  }
  let package = get_package_handler(&old_name);
  package.remove_from_workspace(&old_name)?;
  package.add_to_workspace(&new_name, &user)?;
  info!(
    "🔄 Renaming repository from '{}' to '{}'...",
    old_name, new_name
  );
  github::rename_repo(&old_name, &new_name)?;
  info!("✅ Success.");
  Ok(())
}

fn handle_remove(repo_name: String) -> Result<()> {
  info!("🗑️ Removing repository '{}' locally...", repo_name);
  fs::remove_dir_all(repo_name)?;
  info!("✅ Success.");
  Ok(())
}

fn handle_status(remote: &str) -> Result<()> {
  git::status(remote)?;
  Ok(())
}

fn handle_all(command: String) -> Result<()> {
  let repos = find_git_repos(".")?;
  for repo_path in repos {
    let repo_name = repo_path
      .file_name()
      .map(|n| n.to_string_lossy().to_string())
      .unwrap_or_else(|| repo_path.to_string_lossy().to_string());
    info!("{} {}", REPO_SYMBOL, repo_name);
    let sh = Shell::new()?;
    sh.change_dir(&repo_path);
    cmd!(sh, "sh -c {command}").quiet().run()?;
    println!();
  }
  Ok(())
}

fn confirm_action(message: &str) -> Result<bool> {
  print!("{} Continue? (Y/n): ", message);
  io::stdout().flush()?;
  let mut input = String::new();
  io::stdin().read_line(&mut input)?;
  let input = input.trim();
  Ok(input.is_empty() || input.eq_ignore_ascii_case("y"))
}

fn get_user(user: Option<String>) -> Result<String> {
  if let Some(u) = user {
    Ok(u)
  } else {
    env::var("GITHUB_USER").map_err(|_| {
      anyhow!("User must be set via --user option or GITHUB_USER environment variable")
    })
  }
}
