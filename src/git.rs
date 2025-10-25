use anyhow::Result;
use clap::Subcommand;
use cmd_lib::run_cmd;
use std::path::Path;

const TEMPLATES_DIR: &str = "templates";

#[derive(Subcommand, Debug)]
pub enum GitCommands {
  Add {
    #[arg(value_name = "repo-name")]
    repo_name: String,
  },
  Create {
    #[arg(value_name = "repo-name")]
    repo_name: String,
    #[arg(value_name = "template")]
    template: String,
  },
  Delete {
    #[arg(value_name = "repo-name")]
    repo_name: String,
  },
  Rename {
    #[arg(value_name = "old-name")]
    old_name: String,
    #[arg(value_name = "new-name")]
    new_name: String,
  },
}

pub fn handle_git(command: GitCommands, github_user: &str) -> Result<()> {
  match command {
    GitCommands::Add { repo_name } => {
      add_repo(&repo_name, github_user)?;
    }
    GitCommands::Create {
      repo_name,
      template,
    } => {
      create_repo(&repo_name, &template, github_user)?;
    }
    GitCommands::Delete { repo_name } => {
      delete_repo(&repo_name, github_user)?;
    }
    GitCommands::Rename { old_name, new_name } => {
      rename_repo(&old_name, &new_name)?;
    }
  }
  Ok(())
}

pub fn create_repo(repo_name: &str, template: &str, github_user: &str) -> Result<()> {
  if Path::new(repo_name).exists() {
    anyhow::bail!("Directory '{}' already exists.", repo_name);
  }
  let template_path = format!("../{}/{}/.", TEMPLATES_DIR, template);
  run_cmd!(
    mkdir $repo_name; cd $repo_name; cp -r $template_path .;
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

pub fn rename_repo(old_name: &str, new_name: &str) -> Result<()> {
  run_cmd!(
    mv $old_name $new_name; cd $new_name;
    gh repo rename $new_name --yes
  )?;
  Ok(())
}

pub fn add_repo(repo_name: &str, github_user: &str) -> Result<()> {
  let url = format!("https://github.com/{}/{}", github_user, repo_name);
  run_cmd!(git clone $url $repo_name)?;
  Ok(())
}
