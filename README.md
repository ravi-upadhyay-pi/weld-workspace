# workspace-utils

A CLI tool (`wsu`) for composing independent Git repositories into seamless Bazel and Buck2 workspaces.

## North Star

`workspace-utils` (`wsu`) bridges the gap between single-package repositories and monorepos so developers get the best of both worlds without the compromises of either. It manages workspaces with native **Bazel** and **Buck2** integration: whenever a remote dependency is added to your local workspace, `wsu` wires it up using native Bazel (`local_path_override` / Bzlmod) or Buck2 cell overrides so the local checkout is used automatically; when that dependency is removed or not checked out locally, the build falls back cleanly to the remote dependency. Beyond dependency wiring, `wsu` handles the full day-to-day lifecycle of a multi-package workspace—bootstrapping workspaces, creating new packages from templates, adding or removing packages, and inspecting unified status across every repository in the workspace—with **Git** as the first-class supported VCS.

### Why Neither Pure Multi-Repo Nor Pure Monorepo Is Enough

- **Issues with not having a monorepo (pure multi-repo):**
  - Cross-package refactors are slow and painful—testing a change in a shared library often requires publishing pre-releases, bumping lockfiles, or manually hacking local path overrides.
  - No unified view of workspace health: checking branch state, uncommitted changes, or sync status across several related repos requires repetitive manual Git commands.
  - Bootstrapping new packages and keeping build wiring consistent across independent repositories introduces constant boilerplate and drift.

- **Issues with only having a monorepo (single monolithic repo):**
  - Repository bloat: cloning, indexing, and navigating a single giant history grows slower over time, even when you only care about one or two packages.
  - Coupled boundaries: fine-grained access control, independent release lifecycles, and open-sourcing or reusing a single package across unrelated projects become awkward.
  - Tooling friction: noisy commit history across unrelated domains and VCS tools that struggle with giant trees or nested submodule setups.

### Bridging the Gap

With `wsu`, every package stays a clean, focused, standalone Git repository with its own history, visibility, and release cadence, while any subset of packages can be composed on demand into a local Bazel or Buck2 workspace. You get monorepo-grade local cross-package editing, instant rebuilds, and unified workspace status—without giving up the modularity and independence of single-package repositories.

---

## CLI Usage

```
wsu
Workspace utilities for managing repositories and workspaces (Bazel, Buck2, Cargo, pnpm)

Usage: wsu [COMMAND]

Commands:
  add     Clone an existing repository and update workspace
  create  Create a new repository from template path and update workspace
  delete  Delete a repository from remote (and from workspace if it's added)
  rename  Rename a repository (from workspace and remote, or just remote)
  remove  Remove a repository from workspace (rm -rf only)
  status  Show status of all git repos in workspace
  init    Initialize a new workspace
  help    Print this message or the help of the given subcommand(s)

Options:
  -h, --help  Print help
```

Running `wsu` with no subcommand defaults to `wsu status`.

## Workspace Integration

When a repository is added, created, renamed, or removed, `wsu` detects its build/package files (including polyglot repos with multiple manifests) and updates the workspace root configuration automatically:

- **Bazel (`MODULE.bazel` / Bzlmod):** Detects `<repo>/MODULE.bazel`, wires `local_path_override(module_name = ..., path = ...)` into the workspace root `MODULE.bazel` (creating it if absent, and adding `bazel_dep` only if not already declared), and reversibly disables any conflicting remote override (`git_override`, `archive_override`, `single_version_override`, `multiple_version_override`). Removing the local checkout deletes the local override and restores the original remote dependency.
- **Buck2 (`.buckconfig` `[repositories]`):** Detects `<repo>/.buckconfig`, `.buckroot`, `BUCK`, or `BUCK.v2`, wires `<cell> = <repo>` under `[repositories]` (or `[cells]`) in the workspace root `.buckconfig` (creating `.buckconfig` and `.buckroot` if absent), and reversibly preserves any prior remote cell path and `[external_cells]` entry so removing the local checkout falls back cleanly to the remote cell.
- **Cargo (`Cargo.toml`) & pnpm (`pnpm-workspace.yaml`):** Continues supporting Rust workspace members/patches and pnpm workspaces alongside Bazel and Buck2.
- **Unified Status (`wsu status`):** Reports Git branch/dirty/sync state for the workspace root and every checked-out repository, annotated with active `[bazel:<module>]` / `[buck2:<cell>]` overrides and flagging missing local checkouts.
