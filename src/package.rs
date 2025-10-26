use anyhow::Result;

use crate::bun::Bun;
use crate::rust::Rust;

pub trait Package {
  fn add_to_workspace(&self, repo_name: &str, github_user: &str) -> Result<()>;
  fn remove_from_workspace(&self, repo_name: &str) -> Result<()>;
  fn set_package_name(&self, package_name: &str) -> Result<()>;
  fn is(&self, repo_name: &str) -> bool;
}

pub fn get_package_handler(repo_name: &str) -> &'static dyn Package {
  if Rust.is(repo_name) {
    &Rust
  } else if Bun.is(repo_name) {
    &Bun
  } else {
    &Plain
  }
}

pub struct Plain;

impl Package for Plain {
  fn add_to_workspace(&self, _repo_name: &str, _github_user: &str) -> Result<()> {
    Ok(())
  }

  fn remove_from_workspace(&self, _repo_name: &str) -> Result<()> {
    Ok(())
  }

  fn set_package_name(&self, _package_name: &str) -> Result<()> {
    Ok(())
  }

  fn is(&self, _repo_name: &str) -> bool {
    false
  }
}
