use anyhow::Result;
use cmd_lib::run_cmd;
use std::path::Path;

pub fn create_repo(repo_name: &str, template: &str, github_user: &str) -> Result<()> {
  if Path::new(repo_name).exists() {
    anyhow::bail!("Directory '{}' already exists.", repo_name);
  }
  let template_path = Path::new(template);
  if !template_path.is_dir() {
    anyhow::bail!("Template '{}' is not a directory.", template);
  }
  let template_path_absolute = template_path.canonicalize()?;
  run_cmd!(
    mkdir $repo_name; cd $repo_name; cp -r $template_path_absolute/. .;
    git init -b main; git add .; git commit -m "Initial commit";
    gh repo create $github_user/$repo_name --private --source . --push;
    git remote set-head origin main
  )?;
  Ok(())
}

pub fn delete_repo(repo_name: &str, github_user: &str) -> Result<()> {
  run_cmd!(
    rm -rf $repo_name;
    gh repo delete $github_user/$repo_name --yes
  )?;
  Ok(())
}

pub fn remove_repo(repo_name: &str) -> Result<()> {
  run_cmd!(rm -rf $repo_name)?;
  Ok(())
}

pub fn rename_repo(old_name: &str, new_name: &str) -> Result<()> {
  run_cmd!(
    mv $old_name $new_name; cd $new_name;
    gh repo rename $new_name --yes
  )?;
  Ok(())
}

pub fn clone_repo(repo_name: &str, github_user: &str) -> Result<()> {
  let url = format!("https://github.com/{}/{}", github_user, repo_name);
  run_cmd!(git clone $url $repo_name)?;
  Ok(())
}
