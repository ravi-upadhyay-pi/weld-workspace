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

## Building & Testing

`wsu` is written in pure [Blood](https://github.com/anomalyco/blood) (`0.0.22`) and needs only `git` at run time, plus `gh` for the commands that change GitHub repositories.

### With Blood CLI

```sh
blood check
blood lint
blood test
blood build -o wsu
```

### With Bazel (`rules_blood`)

```sh
bazel test //...
bazel build //:wsu
```

### With Buck2 (`rules_blood`)

Run from a workspace root whose `.buckconfig` has a `rules_blood` cell and a `toolchains//:blood` target:

```sh
buck2 test //workspace-utils/...
buck2 build //workspace-utils:wsu
```

## Usage

Run `wsu` with no arguments for `wsu status`, and `wsu help <command>` for every option. Commands work from any directory inside the workspace.

| Command | What it does |
|---|---|
| `wsu init <name>` | Create a local workspace: a Git repository with a `README.md` and a first commit. |
| `wsu add <repo> -u <user> [--https]` | Add `github.com/<user>/<repo>` as a Git submodule and point the workspace's builds at it. Uses SSH unless `--https` is given. |
| `wsu add <url>` | The same for any Git URL or local path. |
| `wsu create <repo> <template> -u <user> [-y]` | Copy a template directory into a new repository, create it as a private GitHub repository, and add it if run inside a workspace. |
| `wsu remove <repo> [-f]` | Take a repository out of the workspace. The GitHub repository is not touched. Refuses if the checkout has uncommitted changes, stashes or unpushed commits, unless `--force` is given. Files that Git ignores are deleted without a check. |
| `wsu delete <repo> -u <user> [-y]` | Delete the GitHub repository, then remove it from the workspace if it is there. |
| `wsu rename <old> <new> -u <user> [-y]` | Rename the GitHub repository, then its checkout, module and cell in the workspace. |
| `wsu status [-r <remote>]` | Show uncommitted files and branch state for the workspace and every repository in it. |

Only `create`, `delete` and `rename` use `gh`. If GitHub refuses a `delete` or `rename`, nothing changes locally.

In `wsu status`, `A` is ahead, `B` behind, `D` diverged, `S` synced, `N` not on the remote, and `*` marks the checked-out branch. `[bazel:<module>]` and `[buck2:<cell>]` show what each repository overrides, and `missing` marks one that is not checked out.

## Workspace Integration

`wsu` looks at the build files in each repository, which can use Bazel, Buck2 or both.

- **Bazel:** a repository with a `MODULE.bazel` gets a `local_path_override` in the workspace `MODULE.bazel`, between `# wsu:start` and `# wsu:end`. It also gets a `bazel_dep` if the workspace has none. Any other override of that module, such as `git_override`, is commented out.
- **Buck2:** a repository with a `.buckconfig`, `.buckroot`, `BUCK` or `BUCK.v2` gets a cell in the workspace `.buckconfig`. The cell name comes from the repository's own `.buckconfig`, then its `MODULE.bazel`, then its directory name (`rules-blood` becomes `rules_blood`). An existing cell or `[external_cells]` entry of that name is commented out.

Removing a repository deletes these entries and restores whatever was commented out, so builds go back to the remote version. If other `.buckconfig` settings still mention the repository, `wsu` lists them for you to update.
