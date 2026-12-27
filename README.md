# workspace-utils

`wsu` manages multi-repository **Buck2** workspaces on top of Git submodules.

## Why this exists

Buck2 and Bazel already have first-class support for seamlessly switching a dependency between a remote repository and a local checkout (Buck2 `[cells]` / `[external_cells]`, Bazel `local_path_override`): add a package to your workspace and dependents resolve it locally immediately; remove it and they fall back cleanly to the remote version.

`wsu` automates the manual Git submodule and `.buckconfig` / `MODULE.bazel` wiring around that workflow. The goal is simple: add or remove packages in a workspace, and inspect a single `git status`-like view across every repository—showing active branches, uncommitted files, and whether each repo is synced, ahead, behind, or diverged relative to its remote.

## Building & Testing

`wsu` needs only `git` at runtime (plus `but` when using `--but`).

```sh
buck2 build //:wsu
buck2 test //:test //:lint
```

## Usage

Run `wsu` with no arguments for `wsu status`, and `wsu help <command>` for every option. Commands work from any directory inside the workspace.

| Command | What it does |
|---|---|
| `wsu init <name> [--but]` | Create a local workspace: a Git repository with a `README.md` and a first commit. With `--but`, stores `wsu.vcs = but` in the workspace root's Git config so `wsu add` sets up GitButler in each added repository while keeping the root plain Git. |
| `wsu add <repo> -u <user> [--https]` | Add `github.com/<user>/<repo>` as a Git submodule and wire it into the workspace build. Uses SSH unless `--https` is given. |
| `wsu add <url>` | The same for any Git URL or local path. |
| `wsu remove <repo> [-f]` | Remove a repository's submodule and build override from the workspace. Refuses if the checkout has uncommitted changes, stashes, unpushed commits, or unpushed GitButler virtual branches unless `--force` is given. |
| `wsu status [-r <remote>]` | Show uncommitted files and branch state for the workspace and every repository in it. |
| `wsu help [command]` | Show help for `wsu` or a subcommand. |

Creating, renaming, and deleting remote repositories is done separately via GitHub or `gh`.

In `wsu status`, `A` is ahead, `B` behind, `D` diverged, `S` synced, `N` not on the remote, and `*` marks the active branch. `[buck2:<cell>]` and `[bazel:<module>]` show what each repository overrides, and `missing` marks one that is not checked out. When a repository is on `gitbutler/workspace`, `wsu status` hides the synthetic `gitbutler/workspace` branch and displays active virtual branches instead.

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

- **Buck2:** a repository with a `.buckconfig`, `.buckroot`, `BUCK` or `BUCK.v2` gets a cell in the workspace `.buckconfig`. Existing cells or `[external_cells]` entries of that name are commented out.
- **Bazel:** a repository with a `MODULE.bazel` gets a `local_path_override` (and a `bazel_dep` if missing) in the workspace `MODULE.bazel` between `# wsu:start` and `# wsu:end`. Other overrides for that module are commented out.

Removing a repository deletes these entries and restores whatever was commented out, so builds fall back to the remote version.

---

*Note: `workspace-utils` also works with **Bazel** workspaces (`MODULE.bazel` / `local_path_override`).*
