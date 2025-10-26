use std::fs;

use anyhow::Result;
use xshell::{cmd, Shell};

pub fn create_repo(repo: &str, user: &str) -> Result<()> {
  let sh = Shell::new()?;
  sh.change_dir(repo);
  cmd!(sh, "git init -b main").run()?;
  cmd!(sh, "git add .").run()?;
  cmd!(sh, "git commit -m 'Initial commit'").run()?;
  cmd!(
    sh,
    "gh repo create {user}/{repo} --private --source . --push"
  )
  .run()?;
  cmd!(sh, "git remote set-head origin main").run()?;
  Ok(())
}

pub fn delete_repo(repo_name: &str, github_user: &str) -> Result<()> {
  let sh = Shell::new()?;
  fs::remove_dir_all(repo_name).unwrap_or(());
  cmd!(sh, "gh repo delete {github_user}/{repo_name} --yes").run()?;
  Ok(())
}

pub fn rename_repo(old_name: &str, new_name: &str) -> Result<()> {
  let sh = Shell::new()?;
  fs::rename(old_name, new_name)?;
  sh.change_dir(new_name);
  cmd!(sh, "gh repo rename {new_name} --yes").run()?;
  Ok(())
}

pub fn clone_repo(repo_name: &str, github_user: &str) -> Result<()> {
  let sh = Shell::new()?;
  let url = format!("https://github.com/{}/{}", github_user, repo_name);
  cmd!(sh, "git clone {url} {repo_name}").run()?;
  Ok(())
}
