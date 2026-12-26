use anyhow::Result;

use crate::bazel::Bazel;
use crate::buck2::Buck2;
use crate::pnpm::Pnpm;
use crate::rust::Rust;

pub trait Package: Sync {
  fn add_to_workspace(&self, repo_name: &str, github_user: &str) -> Result<()>;
  fn remove_from_workspace(&self, repo_name: &str) -> Result<()>;
  fn set_package_name(&self, package_name: &str) -> Result<()>;
  fn is(&self, repo_name: &str) -> bool;

  /// Returns true when the workspace manifest references `repo_name`, allowing cleanup even if
  /// the local checkout directory is already absent.
  fn has_workspace_entry(&self, _repo_name: &str) -> bool {
    false
  }

  /// Updates package metadata when a repository is renamed from `old_name` to `new_name`.
  fn rename_package(&self, _old_name: &str, _new_name: &str) -> Result<()> {
    Ok(())
  }
}

const HANDLERS: &[&dyn Package] = &[&Bazel, &Buck2, &Rust, &Pnpm];

pub fn get_package_handlers(repo_name: &str) -> Vec<&'static dyn Package> {
  HANDLERS
    .iter()
    .copied()
    .filter(|handler| handler.is(repo_name))
    .collect()
}

pub fn get_removable_handlers(repo_name: &str) -> Vec<&'static dyn Package> {
  HANDLERS
    .iter()
    .copied()
    .filter(|handler| handler.is(repo_name) || handler.has_workspace_entry(repo_name))
    .collect()
}
