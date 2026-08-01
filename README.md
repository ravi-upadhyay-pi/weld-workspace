# workspace-utils

A CLI tool for managing repositories in a workspace, automating GitHub operations and updating package configurations (Cargo.toml for Rust, pnpm-workspace.yaml for Node.js).

```
wsu
Workspace utilities for managing repositories and automatically updating pnpm-workspace.yaml or Cargo.toml based on package type

Usage: wsu <COMMAND>

Commands:
  add     Clone an existing repository and update workspace
  create  Create a new repository from template path and update workspace
  delete  Delete a repository from remote (and from workspace if it's added)
  rename  Rename a repository (from workspace and remote, or just remote)
  remove  Remove a repository from workspace (rm -rf only)
  status  Show status of all git repos in workspace
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

## Package overrides

When wsu adds (or removes a package) from workspace, it will detect the package type and try to handle the pacakge overrides in relevant workspace files (like Cargo.toml or pnpm-workspace.yaml). The overrides will ensure that all packages in workspace used locally added packages instead of remote ones.

### pnpm

For nodejs, we can run `pnpm install` from workspace root directory. This ensures that local packages get linked in workspace's node_modules and all packages use the workspace root's node_modules.

The root `pnpm-workspace.yaml` is created automatically the first time a Node.js package is added to the workspace, and `add`/`create` register local packages in its `packages` list so pnpm links the local versions instead of remote ones.
