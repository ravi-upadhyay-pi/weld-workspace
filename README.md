# workspace-utils

`wsu` manages multi-repository **Buck2** workspaces as a plain directory marked by `.wsu.toml` with standalone Git clones.

## Why this exists

Buck2 already has first-class support for seamlessly switching a dependency between a remote repository (`[external_cells]`) and a local checkout (`[cells]`): add a package to your workspace and dependents resolve it locally immediately; remove it and they fall back cleanly to the remote pin.

`wsu` automates cloning repositories, wiring `.buckconfig` and `toolchains/BUCK`, and removing them cleanly. The goal is simple: initialize a ready-to-build workspace, add or remove packages in it, and inspect a single `git status`-like view across every repository—showing active branches, uncommitted files, and whether each repo is synced, ahead, behind, or diverged relative to its remote.

## Building & Testing

`wsu` needs only `git` at runtime (plus `but` when using `--but`).

```sh
buck2 build //...
buck2 test //...
```

## Usage

Run `wsu` with no arguments for `wsu status`, and `wsu help <command>` (or `wsu <command> --help`) for every option. Commands walk upward to find `.wsu.toml`, so they work from any directory inside the workspace (including inside member repositories).

| Command | What it does |
|---|---|
| `wsu init <name> [--but]` | Create a ready-to-build Buck2 workspace: a plain directory with `.wsu.toml`, `.buckconfig`, `.buckroot`, `toolchains/BUCK`, and `README.md`. With `--but`, writes `vcs = "but"` in `.wsu.toml` so `wsu add` clones with file-backed refs and initializes GitButler in each added repository. |
| `wsu add <repo> -u <user> [--https]` | Clone `github.com/<user>/<repo>` into the workspace and wire it into the workspace Buck2 build. Uses SSH unless `--https` is given. |
| `wsu add <url>` | The same for any Git URL or local path. |
| `wsu remove <repo> [-f]` | Remove a repository and its Buck2 wiring from the workspace. Refuses if the checkout has uncommitted changes, stashes, unpushed commits, or unpushed GitButler virtual branches unless `--force` is given. |
| `wsu status [-r <remote>]` | Show uncommitted files and branch state for every repository in the workspace. |
| `wsu worktree new <name> [--path <dir>] [--repos <r1,r2>]` | Create a linked multi-repo Buck2 workspace worktree at `../<name>` (or `--path`), checking out all or selected repos detached at their default remote branch (or `HEAD`). |
| `wsu worktree add <repo>` | Attach another repository from the primary workspace into an existing sparse workspace worktree and wire its Buck2 cell. |
| `wsu worktree list` | List registered workspace worktrees with paths, attached repo counts, and per-repo branch/detached state. |
| `wsu worktree remove <name> [-f]` | Guard against unsaved work (unless `--force`), stop any Buck2 daemon inside the worktree, remove linked Git worktrees, and clean up the directory and registry entry. |
| `wsu help [command]` | Show help for `wsu` or a subcommand. |

Creating, renaming, and deleting remote repositories is done separately via GitHub or `gh`.

In `wsu status`, `A` is ahead, `B` behind, `D` diverged, `S` synced, `N` not on the remote, and `*` marks the active branch. `[buck2:<cell>]` shows what each repository overrides, and `missing` marks a `wsu`-managed Buck2 override whose directory is not checked out. When a repository is on `gitbutler/workspace`, `wsu status` hides the synthetic `gitbutler/workspace` branch and displays active virtual branches instead.

### GitButler (`--but`) Workflow

Initialize a workspace with `--but` to set `vcs = "but"` in `.wsu.toml` and use GitButler stacked branches inside each added repository:

```sh
wsu init my-ws --but
cd my-ws
wsu add my-lib -u alice          # clones with files ref format and runs `but setup` inside my-lib

cd my-lib
but branch new feat-api
but commit -m "Add API"
but branch new feat-ui -a feat-api
but commit -m "Wire UI"
but pr new                        # open stacked PRs for the stack
```

### Workspace Worktrees

Create isolated multi-repo Buck2 worktrees that share Git object storage with the primary workspace, materialize real member directories for Buck2 cell resolution, preserve the primary workspace's `vcs` setting (`"git"` or `"but"`), and run with their own Buck2 daemon and `buck-out/`:

```sh
cd my-ws
wsu worktree new feat-auth                         # all repos at ../feat-auth (detached at origin/main)
wsu worktree new bugfix --repos api --path /tmp/bf # sparse worktree at a custom path

cd /tmp/bf
wsu worktree add ui                                # attach another repo on demand and wire its Buck2 cell
wsu status                                         # inspect branch/dirty status inside the worktree

cd /path/to/my-ws
wsu worktree list                                  # show registered worktrees and per-repo heads
wsu worktree remove feat-auth                      # guard unsaved work, run `buck2 kill`, and clean up
```

Worktree repos start detached at their default remote branch (falling back to `HEAD` when no remote branch exists) to avoid branch clutter until you edit them—promote any edited repo on demand with `git switch -c <branch>` or `but commit -b <branch>`.

## Workspace Integration

- `wsu init <name>` creates `.wsu.toml`, a starter `.buckconfig` (`[cells]`, `[external_cells]`, `[cell_aliases]`, `[parser]`, `[build]`, `[project]`), an empty `toolchains/BUCK`, `.buckroot`, and `README.md`.
- `wsu add` wires any added Buck2 repository (containing `.buckconfig`, `.buckroot`, `BUCK`, or `BUCK.v2`):
  - Adds `[cells] <cell> = <repo>` (replacing any remote `[external_cells]` pin for that cell).
  - Imports missing `[external_cells]` and `[external_cell_*]` pins from `<repo>/.buckconfig`, keeping existing local cells local and warning if an existing remote pin differs.
  - Updates `[parser] target_platform_detector_spec` and `[project] ignore`.
  - Merges top-level `load(...)` imports (rewriting relative `:...` and `//...` paths) and named rule calls from `<repo>`'s `toolchains/BUCK` into `# wsu:start` .. `# wsu:end` in the workspace `toolchains/BUCK`.
- Non-Buck2 repositories are cloned cleanly as plain Git repositories without changing Buck2 config.
- `wsu remove` removes the repository's local cell and recomputes `external_cells`, `target_platform_detector_spec`, `ignore`, and `toolchains/BUCK` from the remaining repositories so builds fall back cleanly.
