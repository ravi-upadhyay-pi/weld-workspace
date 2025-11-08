# workspace-utils

A CLI tool for managing repositories in a workspace, automating GitHub operations and updating package configurations (Cargo.toml for Rust, package.json for Node.js/Bun).

```
wsu
Workspace utilities for managing repositories and automatically updating package.json or Cargo.toml based on package type

Usage: wsu <COMMAND>

Commands:
  add     Clone an existing repository and update workspace
  create  Create a new repository from template path and update workspace
  delete  Delete a repository and remove from workspace
  rename  Rename a repository and update workspace
  remove  Remove a repository from workspace (rm -rf only)
  status  Show status of all git repos in workspace
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

## Package overrides

When wsu adds (or removes a package) from workspace, it will detect the package type and try to
handle the pacakge overrides in relevant workspace files (like Cargo.toml or package.json). The
overrides will ensure that all packages in workspace used locally added packages instead of remote
ones.

### bun caveat

For nodejs, we can run `npm install` from workspace root directory. This ensures that local
packages get symlinked in workspace's node_modules and all packages use the workspace root's
node_modules.

With `bun` there is an issue. Even if you run `bun install` from workspace root directory, it will initialize all the package's `node_modules` directory too. The issue is that the package's `node_modules` directory does not symlink to local packages, and instead use the remote ones from
the package's dependency configuration.

`bun` expects the overrides to be defined in each package's json file to use the local package
using `workspace:*'` package version. But this is too cumbersome as it will require updaing
all packages. Even if we do that, the bigger issue is that before pushing the changes (merging)
we have to revert the dependency back to the original version.

Ideally we should just edit workspace root's file to make the local package overrides.
