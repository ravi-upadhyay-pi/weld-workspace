use std::fs;

use anyhow::Result;
use xshell::{cmd, Shell};

pub fn delete_repo(repo_name: &str, github_user: &str) -> Result<()> {
  let sh = Shell::new()?;
  fs::remove_dir_all(repo_name).unwrap_or(());
  cmd!(sh, "gh repo delete {github_user}/{repo_name} --yes").run()?;
  Ok(())
}

pub fn rename_repo(new_name: &str) -> Result<()> {
  let sh = Shell::new()?;
  sh.change_dir(new_name);
  cmd!(sh, "gh repo rename {new_name} --yes").run()?;
  Ok(())
}
