use anyhow::Result;
use clap::Parser;
use log::info;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use xshell::cmd;
use xshell::Shell;

mod bazel;
mod buck2;
mod commands;
mod git;
mod gitbutler;
mod github;
mod package;
mod pnpm;
mod rust;

use crate::commands::{Cli, Commands};
use crate::git::{get_submodule_name, is_in_git_repo};
use crate::package::{get_package_handlers, get_removable_handlers};

#[tokio::main]
async fn main() -> Result<()> {
  env_logger::builder()
    .filter_level(log::LevelFilter::Info)
    .format(|buf, record| writeln!(buf, "{}", record.args()))
    .init();
  let args = Cli::parse();
  let command = args.command.unwrap_or_else(|| Commands::Status {
    remote: "origin".to_string(),
  });
  handle(command)?;
  Ok(())
}

fn handle(command: Commands) -> Result<()> {
  match command {
    Commands::Add { repo_name, user } => handle_add(repo_name, user),
    Commands::Create {
      repo_name,
      template,
      user,
      yes,
    } => handle_create(repo_name, template, user, yes),
    Commands::Delete {
      repo_name,
      user,
      yes,
    } => handle_delete(repo_name, user, yes),
    Commands::Rename {
      old_name,
      new_name,
      user,
      yes,
    } => handle_rename(old_name, new_name, user, yes),
    Commands::Remove { repo_name } => handle_remove(repo_name),
    Commands::Status { remote } => handle_status(&remote),
    Commands::Init { name, user } => handle_init(name, user),
  }
}

fn handle_add(repo_name: String, user: String) -> Result<()> {
  anyhow::ensure!(
    is_in_git_repo(),
    "This command must be run inside a git repository (workspace)."
  );
  if Path::new(&repo_name).exists() {
    anyhow::bail!("Directory '{}' already exists.", repo_name);
  }
  info!("➕ Adding submodule '{}'...", repo_name);
  let sh = git_shell()?;
  cmd!(sh, "gh repo clone {user}/{repo_name} {repo_name}").run()?;
  let url = format!("https://github.com/{}/{}", user, repo_name);
  cmd!(sh, "git submodule add {url} {repo_name}").run()?;
  cmd!(sh, "git submodule absorbgitdirs {repo_name}").run()?;
  cmd!(sh, "git submodule sync").run()?;
  for package in get_package_handlers(&repo_name) {
    package.add_to_workspace(&repo_name, &user)?;
  }
  info!("✅ Success.");
  Ok(())
}

fn handle_create(repo_name: String, template: String, user: String, yes: bool) -> Result<()> {
  let is_workspace = is_in_git_repo();
  let confirmation_message = if is_workspace {
    format!(
      "This will create a new repository '{}' from template '{}' for user '{}' as a submodule.",
      repo_name, template, user
    )
  } else {
    format!(
      "This will create a new standalone repository '{}' from template '{}' for user '{}'.",
      repo_name, template, user
    )
  };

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
  let ws_sh = git_shell()?;
  cmd!(ws_sh, "cp -r {template_path_absolute}/. {repo_name}/").run()?;
  let packages = get_package_handlers(&repo_name);
  for package in &packages {
    package.set_package_name(&repo_name)?;
  }
  info!("📦 Initializing local git repository...");
  let repo_sh = git_shell()?;
  repo_sh.change_dir(&repo_name);
  cmd!(repo_sh, "git init -b main").run()?;
  cmd!(repo_sh, "git add .").run()?;
  cmd!(repo_sh, "git commit -m 'Initial commit'").run()?;
  info!("☁️ Creating remote repository...");
  cmd!(
    repo_sh,
    "gh repo create {user}/{repo_name} --private --source . --push"
  )
  .run()?;

  if is_workspace {
    info!("🔗 Adding as submodule...");
    cmd!(ws_sh, "git submodule add ./{repo_name} {repo_name}").run()?;
    cmd!(ws_sh, "git submodule absorbgitdirs {repo_name}").run()?;
    info!("🔧 Updating submodule remote URL...");
    let remote_url = format!("https://github.com/{}/{}", user, repo_name);
    cmd!(
      ws_sh,
      "git config -f .gitmodules submodule.{repo_name}.url {remote_url}"
    )
    .run()?;
    cmd!(ws_sh, "git submodule sync").run()?;
    for package in &packages {
      package.add_to_workspace(&repo_name, &user)?;
    }
  }

  info!("✅ Success.");
  Ok(())
}

fn handle_delete(repo_name: String, user: String, yes: bool) -> Result<()> {
  let submodule_name = if is_in_git_repo() {
    get_submodule_name(&repo_name).ok()
  } else {
    None
  };
  let message = if submodule_name.is_some() {
    format!(
      "This will delete the repository '{}' and its remote for user '{}'",
      repo_name, user
    )
  } else {
    format!(
      "This will delete the remote repository '{}/{}'",
      user, repo_name
    )
  };
  if !yes && !confirm_action(&message)? {
    return Ok(());
  }
  if let Some(submodule_name) = submodule_name {
    remove_submodule_from_workspace(&repo_name, &submodule_name)?;
  }
  info!(
    "🗑️ Deleting remote repository '{}' for user '{}'...",
    repo_name, user
  );
  github::delete_repo(&repo_name, &user)?;
  info!("✅ Success.");
  Ok(())
}

fn remove_submodule_from_workspace(repo_name: &str, submodule_name: &str) -> Result<()> {
  for package in get_removable_handlers(repo_name) {
    package.remove_from_workspace(repo_name)?;
  }
  info!("🗑️ Removing submodule '{}'...", repo_name);
  let sh = Shell::new()?;
  // Deinit and remove submodule
  cmd!(sh, "git submodule deinit -f {repo_name}").run()?;
  cmd!(sh, "git add .gitmodules").run()?;
  cmd!(sh, "git rm -f {repo_name}").run()?;
  let git_modules_path = format!(".git/modules/{}", submodule_name);
  if Path::new(&git_modules_path).exists() {
    fs::remove_dir_all(git_modules_path)?;
  }
  Ok(())
}

fn handle_rename(old_name: String, new_name: String, user: String, yes: bool) -> Result<()> {
  let submodule_name = if is_in_git_repo() {
    get_submodule_name(&old_name).ok()
  } else {
    None
  };
  let message = format!(
    "This will rename the repository from '{}' to '{}' for user '{}'",
    old_name, new_name, user
  );
  if !yes && !confirm_action(&message)? {
    return Ok(());
  }
  if let Some(old_submodule) = submodule_name {
    for package in get_removable_handlers(&old_name) {
      package.remove_from_workspace(&old_name)?;
    }
    info!(
      "🔄 Moving submodule from '{}' to '{}'...",
      old_name, new_name
    );
    let sh = git_shell()?;
    cmd!(sh, "git add .gitmodules").run()?;
    cmd!(sh, "git mv {old_name} {new_name}").run()?;
    info!("🔧 Renaming internal submodule config...");
    cmd!(
      sh,
      "git config -f .gitmodules --rename-section submodule.{old_submodule} submodule.{new_name}"
    )
    .run()?;
    let old_git_modules_path = format!(".git/modules/{}", old_submodule);
    let new_git_modules_path = format!(".git/modules/{}", new_name);
    fs::rename(&old_git_modules_path, &new_git_modules_path).ok();
    let sub_git_file = Path::new(&new_name).join(".git");
    if sub_git_file.exists() && sub_git_file.is_file() {
      let new_gitdir_ref = format!("gitdir: ../.git/modules/{}\n", new_name);
      fs::write(sub_git_file, new_gitdir_ref)?;
    }
    info!("☁️ Renaming remote repository...");
    github::rename_repo(&new_name)?;
    info!("🔧 Updating submodule remote URL...");
    let new_remote_url = format!("https://github.com/{}/{}", user, new_name);
    cmd!(sh, "git submodule set-url {new_name} {new_remote_url}").run()?;
    cmd!(
      sh,
      "git -C {new_name} remote set-url origin {new_remote_url}"
    )
    .run()?;
    for package in get_package_handlers(&new_name) {
      package.rename_package(&old_name, &new_name)?;
      package.add_to_workspace(&new_name, &user)?;
    }
  } else {
    info!("☁️ Renaming remote repository...");
    github::rename_repo_remote(&old_name, &new_name, &user)?;
  }
  info!("✅ Success.");
  Ok(())
}

fn handle_remove(repo_name: String) -> Result<()> {
  anyhow::ensure!(
    is_in_git_repo(),
    "This command must be run inside a git repository (workspace)."
  );
  let submodule_name = get_submodule_name(&repo_name)?;
  remove_submodule_from_workspace(&repo_name, &submodule_name)?;
  info!("✅ Success.");
  Ok(())
}

fn handle_status(remote: &str) -> Result<()> {
  anyhow::ensure!(
    is_in_git_repo(),
    "This command must be run inside a git repository (workspace)."
  );
  git::status(remote)?;
  Ok(())
}

fn handle_init(name: String, user: String) -> Result<()> {
  anyhow::ensure!(
    !is_in_git_repo(),
    "This command must be run outside of a git repository."
  );
  if Path::new(&name).exists() {
    anyhow::bail!("Directory '{}' already exists.", name);
  }
  info!("🚀 Initializing workspace '{}'...", name);
  fs::create_dir(&name)?;
  let sh = git_shell()?;
  sh.change_dir(&name);
  cmd!(sh, "git init -b main").run()?;
  fs::write(format!("{}/README.md", name), format!("# {}\n", name))?;
  cmd!(sh, "git add README.md").run()?;
  cmd!(sh, "git commit -m 'Initial workspace commit'").run()?;
  info!("☁️ Creating remote repository on GitHub...");
  cmd!(
    sh,
    "gh repo create {user}/{name} --private --source . --push"
  )
  .run()?;
  info!("✅ Success.");
  Ok(())
}

/// Returns a shell configured to create Git repositories using the `files` ref backend,
/// keeping initialized repositories compatible with `libgit2`.
fn git_shell() -> Result<Shell> {
  let sh = Shell::new()?;
  sh.set_var("GIT_DEFAULT_REF_FORMAT", "files");
  Ok(sh)
}

fn confirm_action(message: &str) -> Result<bool> {
  print!("{} Continue? (Y/n): ", message);
  io::stdout().flush()?;
  let mut input = String::new();
  io::stdin().read_line(&mut input)?;
  let input = input.trim();
  Ok(input.is_empty() || input.eq_ignore_ascii_case("y"))
}
