# workspace-utils

`wsu` manages multi-repository **Weld** workspaces as a plain directory marked by `.wsu.toml` with standalone Git clones.

## Why this exists

Weld supports overriding any repository dependency with a local checkout in `WELD`: add a repository to your workspace and dependents resolve it locally immediately; remove it and they fall back cleanly to the remote pin in each repo's `WELD`.

`wsu` automates cloning repositories, wiring `WELD`, and removing them cleanly. The goal is simple: initialize a ready-to-build workspace, add or remove packages in it, and inspect a single `git status`-like view across every repository—showing active branches, uncommitted files, and whether each repo is synced, ahead, behind, or diverged relative to its remote.

## Building & Testing

`wsu` requires `git` and `weld` on `PATH` at runtime (plus `but` when using `--but`).

```sh
weld build //...
weld test //...
```

## Usage

Run `wsu` with no arguments for `wsu status`, and `wsu help <command>` (or `wsu <command> --help`) for every option. Commands walk upward to find `.wsu.toml`, so they work from any directory inside the workspace (including inside member repositories).

| Command | What it does |
|---|---|
| `wsu init <name> [--but]` | Verify `weld` is on `PATH` and create a ready-to-build Weld workspace: a plain directory with `.wsu.toml`, `WELD`, and `README.md`. With `--but`, writes `vcs = "but"` in `.wsu.toml` so `wsu add` clones with file-backed refs and initializes GitButler in each added repository. |
| `wsu add <repo> -u <user> [--https]` | Clone `github.com/<user>/<repo>` into the workspace and wire it into `WELD` if it contains `WELD`. Uses SSH unless `--https` is given. |
| `wsu add <url>` | The same for any Git URL or local path. |
| `wsu remove <repo> [-f]` | Remove a repository and its `WELD` override from the workspace. Refuses if the checkout has uncommitted changes, stashes, unpushed commits, or unpushed GitButler virtual branches unless `--force` is given. |
| `wsu status [-r <remote>]` | Show uncommitted files and branch state for every repository in the workspace. |
| `wsu worktree new <name> [--path <dir>] [--repos <r1,r2>]` | Create a linked multi-repo Weld workspace worktree at `../<name>` (or `--path`), checking out all or selected repos detached at their default remote branch (or `HEAD`). |
| `wsu worktree add <repo>` | Attach another repository from the primary workspace into an existing sparse workspace worktree and wire it into `WELD`. |
| `wsu worktree list` | List registered workspace worktrees with paths, attached repo counts, and per-repo branch/detached state. |
| `wsu worktree remove <name> [-f]` | Guard against unsaved work (unless `--force`), remove linked Git worktrees, and clean up the directory and registry entry. |
| `wsu help [command]` | Show help for `wsu` or a subcommand. |

Creating, renaming, and deleting remote repositories is done separately via GitHub or `gh`.

In `wsu status`, `A` is ahead, `B` behind, `D` diverged, `S` synced, `N` not on the remote, and `*` marks the active branch. `[weld:<repo>]` shows what each repository overrides, and `missing` marks a `wsu`-managed Weld override whose directory is not checked out. When a repository is on `gitbutler/workspace`, `wsu status` hides the synthetic `gitbutler/workspace` branch and displays active virtual branches instead.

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

Create isolated multi-repo Weld worktrees that share Git object storage with the primary workspace, materialize real member directories for `WELD` path resolution, and preserve the primary workspace's `vcs` setting (`"git"` or `"but"`):

```sh
cd my-ws
wsu worktree new feat-auth                         # all repos at ../feat-auth (detached at origin/main)
wsu worktree new bugfix --repos api --path /tmp/bf # sparse worktree at a custom path

cd /tmp/bf
wsu worktree add ui                                # attach another repo on demand and wire it into WELD
wsu status                                         # inspect branch/dirty status inside the worktree

cd /path/to/my-ws
wsu worktree list                                  # show registered worktrees and per-repo heads
wsu worktree remove feat-auth                      # guard unsaved work and clean up
```

Worktree repos start detached at their default remote branch (falling back to `HEAD` when no remote branch exists) to avoid branch clutter until you edit them—promote any edited repo on demand with `git switch -c <branch>` or `but commit -b <branch>`.

## Workspace Integration

- `wsu init <name>` verifies `weld` is available on `PATH` and creates `.wsu.toml`, a starter `WELD`, and `README.md`.
- `wsu add` wires any added Weld repository (containing `WELD`) into `WELD` as `local_repo(name = "<repo_name>", path = "<dir>")`, marked with `# wsu:local:<repo_name>` (and preserving any overwritten hand-written line with `# wsu:original:<line>`).
- Non-Weld repositories are cloned cleanly as plain Git repositories without changing `WELD`.
- `wsu remove` removes the repository's override from `WELD` and restores any overwritten hand-written line so builds fall back cleanly.
