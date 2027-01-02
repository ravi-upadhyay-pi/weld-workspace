# weld-workspace

`ww` manages multi-repository **Weld** workspaces as a plain directory marked by `weld-workspace.toml` with standalone Git clones.

## Why this exists

Weld supports overriding any repository dependency with a local checkout in `WELD`: add a repository to your workspace and dependents resolve it locally immediately; remove it and they fall back cleanly to the remote pin in each repo's `WELD`.

`ww` automates cloning repositories, wiring `WELD`, and removing them cleanly. The goal is simple: initialize a ready-to-build workspace, add or remove packages in it, and inspect a single `git status`-like view across every repository—showing active branches, uncommitted files, and whether each repo is synced, ahead, behind, or diverged relative to its remote.

## Building & Testing

`ww` requires `git` and `weld` on `PATH` at runtime (plus `but` when using `--but`).

```sh
weld build //...
weld test //...
```

## Usage

Run `ww` with no arguments for `ww status`, and `ww help <command>` (or `ww <command> --help`) for every option. Commands walk upward to find `weld-workspace.toml`, so they work from any directory inside the workspace (including inside member repositories).

| Command | What it does |
|---|---|
| `ww init <name> [--but] [--owner <user>] [--visibility private\|public\|internal] [--protocol ssh\|https] [--main-branch <branch>] [--ws-branch <branch>] [--license <id>] [--template <spec>] [--host <host>]` | Verify `weld` is on `PATH` and create a ready-to-build Weld workspace: a plain directory with `weld-workspace.toml`, `WELD`, and `README.md`. With `--but`, writes `vcs = "but"` so `ww add` clones with file-backed refs and initializes GitButler. Any GitHub or branch flags are persisted in `weld-workspace.toml`. |
| `ww add <repo> [-u <user>] [--https]` | Clone `github.com/<user>/<repo>` (defaulting owner, protocol, and host from `[gh]` in `weld-workspace.toml`) into the workspace, check out `ws_branch` if configured, and wire `WELD` if it contains `WELD`. |
| `ww add <url>` | The same for any Git URL or local path. |
| `ww remove <repo> [-f]` | Remove a repository and its `WELD` override from the workspace. Refuses if the checkout has uncommitted changes, stashes, unpushed commits, or unpushed GitButler virtual branches unless `--force` is given. |
| `ww status [-r <remote>]` | Show uncommitted files and branch state for every repository in the workspace. |
| `ww gh add <name> [-u\|--owner <owner>] [--private\|--public\|--internal] [--https\|--ssh] [--desc <text>] [--license <id>] [--template <spec>] [--no-template] [--main-branch <branch>] [--weld]` | Create a new GitHub repository via `gh`, populate it from a local workspace template directory, a GitHub `owner/repo` template, or a minimal `WELD` manifest (`--weld`), push `main_branch`, check out `ws_branch` if configured, and wire workspace `WELD`. |
| `ww gh remove <repo> [-u\|--owner <owner>] [-f\|--force] [--yes]` | Run unsaved-work and linked-worktree safety checks (unless `--force`), require `--yes`, delete the remote GitHub repository via `gh`, then remove the local checkout and `WELD` override. |
| `ww gh rename <old> <new> [-u\|--owner <owner>]` | Refuse if `<old>` is attached in a registered worktree, rename the GitHub repository via `gh`, rename the local directory, update `origin` preserving protocol and host, recompute workspace `WELD`, and warn on sibling `WELD` files referencing the old URL or slug. |
| `ww worktree new <name> [--path <dir>] [--repos <r1,r2>]` | Create a linked multi-repo Weld workspace worktree at `../<name>` (or `--path`), checking out all or selected repos detached at `origin/HEAD`, `origin/<main_branch>`, `origin/main`, `origin/master`, or `HEAD` (and checking out `ws_branch` when configured and not held by another worktree). |
| `ww worktree add <repo>` | Attach another repository from the primary workspace into an existing sparse workspace worktree and wire it into `WELD`. |
| `ww worktree list` | List registered workspace worktrees with paths, attached repo counts, and per-repo branch/detached state. |
| `ww worktree remove <name> [-f]` | Guard against unsaved work (unless `--force`), remove linked Git worktrees, and clean up the directory and registry entry. |
| `ww help [command]` | Show help for `ww` or a subcommand. |

In `ww status`, `A` is ahead, `B` behind, `D` diverged, `S` synced, `N` not on the remote, and `*` marks the active branch. `[weld:<repo>]` shows what each repository overrides, and `missing` marks a `ww`-managed Weld override whose directory is not checked out. When a repository is on `gitbutler/workspace`, `ww status` hides the synthetic `gitbutler/workspace` branch and displays active virtual branches instead.

### `weld-workspace.toml` Configuration

Core `ww` commands never require `gh`; `gh` is only checked when running `ww gh ...`. Optional workspace defaults live in `weld-workspace.toml`:

```toml
vcs = "git"
main_branch = "main"
ws_branch = "dev"

[gh]
owner = "alice"
visibility = "private"
protocol = "ssh"
license = "Apache-2.0"
template = "repo-template"
host = "github.com"
```

- `main_branch`: primary branch created by `ww gh add` (default `"main"`) and fallback remote branch in `ww worktree new` when `origin/HEAD` is unset.
- `ws_branch`: when set, `ww add`, `ww gh add`, and worktree attach check out `ws_branch` automatically (tracking `origin/<ws_branch>` if it exists, or branching from `main_branch`/`HEAD`). In linked worktrees, if `ws_branch` is already checked out elsewhere, the repo stays detached with a note.
- `[gh]`: defaults for `ww gh ...` and for bare `ww add <repo>` (owner, protocol, and host). Omitted automatically from `weld-workspace.toml` when all fields are unset.

### Local Workspace Templates (`ww gh add`)

When `--template <spec>` (or `[gh] template`) resolves to a directory inside the workspace (`<ws>/<spec>`) or an explicit local directory path, `ww gh add` copies its files recursively into the new repository, skipping `.git`, `weld-out`, `buck-out`, `.weld.local`, `.weld-ci`, and `.blood`, and preserving executable bits. In UTF-8 text files, these exact tokens are substituted:

- `{{REPO_NAME}}` -> new repository name
- `{{OWNER}}` -> resolved GitHub owner
- `{{MAIN_BRANCH}}` -> resolved `main_branch`

Binary files are copied verbatim. When the template already contains `LICENSE`, `gh repo create` is invoked without `--license`. If `template` instead has `owner/repo` form and does not exist locally, `ww gh add` passes `--template <owner/repo>` straight to `gh repo create`. Pass `--no-template` to ignore `[gh] template` for a single repo.

### GitButler (`--but`) Workflow

Initialize a workspace with `--but` to set `vcs = "but"` in `weld-workspace.toml` and use GitButler stacked branches inside each added repository:

```sh
ww init my-ws --but
cd my-ws
ww add my-lib -u alice          # clones with files ref format and runs `but setup` inside my-lib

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
ww worktree new feat-auth                         # all repos at ../feat-auth (detached at origin/main)
ww worktree new bugfix --repos api --path /tmp/bf # sparse worktree at a custom path

cd /tmp/bf
ww worktree add ui                                # attach another repo on demand and wire it into WELD
ww status                                         # inspect branch/dirty status inside the worktree

cd /path/to/my-ws
ww worktree list                                  # show registered worktrees and per-repo heads
ww worktree remove feat-auth                      # guard unsaved work and clean up
```

Worktree repos start detached at their default remote branch (falling back to `HEAD` when no remote branch exists) to avoid branch clutter until you edit them—promote any edited repo on demand with `git switch -c <branch>` or `but commit -b <branch>`.

## Workspace Integration

- `ww init <name>` verifies `weld` is available on `PATH` and creates `weld-workspace.toml`, a starter `WELD`, and `README.md`.
- `ww add` wires any added Weld repository (containing `WELD`) into `WELD` as `local_repo(name = "<repo_name>", path = "<dir>")`, marked with `# ww:local:<repo_name>` (and preserving any overwritten hand-written line with `# ww:original:<line>`).
- Non-Weld repositories are cloned cleanly as plain Git repositories without changing `WELD`.
- `ww remove` removes the repository's override from `WELD` and restores any overwritten hand-written line so builds fall back cleanly.
