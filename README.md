# workspace-utils

`wsu` manages multi-repository **Buck2** workspaces on top of Git submodules.

## Why this exists

Buck2 already has first-class support for seamlessly switching a dependency between a remote repository (`[external_cells]`) and a local checkout (`[cells]`): add a package to your workspace and dependents resolve it locally immediately; remove it and they fall back cleanly to the remote pin.

`wsu` automates the manual Git submodule, `.buckconfig`, and `toolchains/BUCK` wiring around that workflow. The goal is simple: initialize a ready-to-build workspace, add or remove packages in it, and inspect a single `git status`-like view across every repository—showing active branches, uncommitted files, and whether each repo is synced, ahead, behind, or diverged relative to its remote.

## Building & Testing

`wsu` needs only `git` at runtime (plus `but` when using `--but`).

```sh
buck2 build //...
buck2 test //...
```

## Usage

Run `wsu` with no arguments for `wsu status`, and `wsu help <command>` (or `wsu <command> --help`) for every option. Commands work from any directory inside the workspace.

| Command | What it does |
|---|---|
| `wsu init <name> [--but]` | Create a ready-to-build Buck2 workspace: a Git repository with `.buckconfig`, `toolchains/BUCK`, `.gitignore`, and a first commit. With `--but`, stores `wsu.vcs = but` in the workspace root's Git config so `wsu add` sets up GitButler in each added repository while keeping the root plain Git. |
| `wsu add <repo> -u <user> [--https]` | Add `github.com/<user>/<repo>` as a Git submodule and wire it into the workspace Buck2 build. Uses SSH unless `--https` is given. |
| `wsu add <url>` | The same for any Git URL or local path. |
| `wsu remove <repo> [-f]` | Remove a repository's submodule and Buck2 wiring from the workspace. Refuses if the checkout has uncommitted changes, stashes, unpushed commits, or unpushed GitButler virtual branches unless `--force` is given. |
| `wsu status [-r <remote>]` | Show uncommitted files and branch state for the workspace and every repository in it. |
| `wsu help [command]` | Show help for `wsu` or a subcommand. |

Creating, renaming, and deleting remote repositories is done separately via GitHub or `gh`.

In `wsu status`, `A` is ahead, `B` behind, `D` diverged, `S` synced, `N` not on the remote, and `*` marks the active branch. `[buck2:<cell>]` shows what each repository overrides, and `missing` marks one that is not checked out. When a repository is on `gitbutler/workspace`, `wsu status` hides the synthetic `gitbutler/workspace` branch and displays active virtual branches instead.

### GitButler (`--but`) Workflow

Initialize a workspace with `--but` to use GitButler stacked branches inside each added repository while keeping the workspace root on plain Git for submodule tracking:

```sh
wsu init my-ws --but
cd my-ws
wsu add my-lib -u alice          # runs `but setup` inside my-lib

cd my-lib
but branch new feat-api
but commit -m "Add API"
but branch new feat-ui -a feat-api
but commit -m "Wire UI"
but pr new                        # open stacked PRs for the stack
```

## Workspace Integration

- `wsu init <name>` creates a starter `.buckconfig` (`[cells]`, `[external_cells]`, `[cell_aliases]`, `[parser]`, `[build]`, `[project]`), an empty `toolchains/BUCK`, `.gitignore`, `.buckroot`, and `README.md`.
- `wsu add` wires any added Buck2 repository (containing `.buckconfig`, `.buckroot`, `BUCK`, or `BUCK.v2`):
  - Adds `[cells] <cell> = <repo>` (replacing any remote `[external_cells]` pin for that cell).
  - Imports missing `[external_cells]` and `[external_cell_*]` pins from `<repo>/.buckconfig`, keeping existing local cells local and warning if an existing remote pin differs.
  - Updates `[parser] target_platform_detector_spec` and `[project] ignore`.
  - Merges top-level `load(...)` imports (rewriting relative `:...` and `//...` paths) and named rule calls from `<repo>`'s `toolchains/BUCK` into `# wsu:start` .. `# wsu:end` in the workspace `toolchains/BUCK`.
- Non-Buck2 repositories are added cleanly as plain Git submodules without changing Buck2 config.
- `wsu remove` removes the repository's local cell and recomputes `external_cells`, `target_platform_detector_spec`, `ignore`, and `toolchains/BUCK` from the remaining repositories so builds fall back cleanly.
