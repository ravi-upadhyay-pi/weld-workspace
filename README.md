# workspace-utils

`wsu` manages multi-repository **Buck2** workspaces as a plain directory marked by `.wsu.toml` with standalone Git clones.

## Why this exists

Buck2 already has first-class support for seamlessly switching a dependency between a remote repository (`[external_cells]`) and a local checkout (`[cells]`): add a package to your workspace and dependents resolve it locally immediately; remove it and they fall back cleanly to the remote pin.

`wsu` automates cloning repositories, wiring `.buckconfig` and `toolchains/BUCK`, and removing them cleanly. The goal is simple: initialize a ready-to-build workspace, add or remove packages in it, and inspect a single `git status`-like view across every repository—showing active branches, uncommitted files, and whether each repo is synced, ahead, behind, or diverged relative to its remote.

## Building & Testing

`wsu` needs only `git` at runtime.

```sh
buck2 build //...
buck2 test //...
```

## Usage

Run `wsu` with no arguments for `wsu status`, and `wsu help <command>` (or `wsu <command> --help`) for every option. Commands walk upward to find `.wsu.toml`, so they work from any directory inside the workspace (including inside member repositories).

| Command | What it does |
|---|---|
| `wsu init <name>` | Create a ready-to-build Buck2 workspace: a plain directory with `.wsu.toml`, `.buckconfig`, `.buckroot`, `toolchains/BUCK`, and `README.md`. |
| `wsu add <repo> -u <user> [--https]` | Clone `github.com/<user>/<repo>` into the workspace and wire it into the workspace Buck2 build. Uses SSH unless `--https` is given. |
| `wsu add <url>` | The same for any Git URL or local path. |
| `wsu remove <repo> [-f]` | Remove a repository and its Buck2 wiring from the workspace. Refuses if the checkout has uncommitted changes, stashes, or unpushed commits unless `--force` is given. |
| `wsu status [-r <remote>]` | Show uncommitted files and branch state for every repository in the workspace. |
| `wsu help [command]` | Show help for `wsu` or a subcommand. |

Creating, renaming, and deleting remote repositories is done separately via GitHub or `gh`.

In `wsu status`, `A` is ahead, `B` behind, `D` diverged, `S` synced, `N` not on the remote, and `*` marks the active branch. `[buck2:<cell>]` shows what each repository overrides, and `missing` marks a `wsu`-managed Buck2 override whose directory is not checked out.

## Workspace Integration

- `wsu init <name>` creates `.wsu.toml`, a starter `.buckconfig` (`[cells]`, `[external_cells]`, `[cell_aliases]`, `[parser]`, `[build]`, `[project]`), an empty `toolchains/BUCK`, `.buckroot`, and `README.md`.
- `wsu add` wires any added Buck2 repository (containing `.buckconfig`, `.buckroot`, `BUCK`, or `BUCK.v2`):
  - Adds `[cells] <cell> = <repo>` (replacing any remote `[external_cells]` pin for that cell).
  - Imports missing `[external_cells]` and `[external_cell_*]` pins from `<repo>/.buckconfig`, keeping existing local cells local and warning if an existing remote pin differs.
  - Updates `[parser] target_platform_detector_spec` and `[project] ignore`.
  - Merges top-level `load(...)` imports (rewriting relative `:...` and `//...` paths) and named rule calls from `<repo>`'s `toolchains/BUCK` into `# wsu:start` .. `# wsu:end` in the workspace `toolchains/BUCK`.
- Non-Buck2 repositories are cloned cleanly as plain Git repositories without changing Buck2 config.
- `wsu remove` removes the repository's local cell and recomputes `external_cells`, `target_platform_detector_spec`, `ignore`, and `toolchains/BUCK` from the remaining repositories so builds fall back cleanly.
