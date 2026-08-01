use anyhow::Result;
use xshell::{cmd, Shell};

pub fn delete_repo(repo_name: &str, github_user: &str) -> Result<()> {
  let sh = Shell::new()?;
  cmd!(sh, "gh repo delete {github_user}/{repo_name} --yes").run()?;
  Ok(())
}

pub fn rename_repo(new_name: &str) -> Result<()> {
  let sh = Shell::new()?;
  sh.change_dir(new_name);
  cmd!(sh, "gh repo rename {new_name} --yes").run()?;
  Ok(())
}

pub fn rename_repo_remote(old_name: &str, new_name: &str, github_user: &str) -> Result<()> {
  let sh = Shell::new()?;
  cmd!(
    sh,
    "gh repo rename -R {github_user}/{old_name} {new_name} --yes"
  )
  .run()?;
  Ok(())
}
