use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

pub const WSU_BIN: &str = env!("CARGO_BIN_EXE_wsu");

static COUNTER: AtomicU64 = AtomicU64::new(0);

#[allow(dead_code)]
const FAKE_GH_SCRIPT: &str = r#"#!/usr/bin/env sh
set -u
LOG="${FAKE_GH_LOG:-}"
STATE="${FAKE_GH_STATE:-}"

if [ -n "$LOG" ]; then
  printf '%s\n' "$*" >> "$LOG"
fi

case "${1:-}" in
  repo)
    case "${2:-}" in
      create)
        REPO="${3:-}"
        if [ -n "$REPO" ]; then
          if [ -f "$STATE" ] && grep -q -x "$REPO" "$STATE"; then
            echo "GraphQL: Name already exists on this account" >&2
            exit 1
          fi
          printf '%s\n' "$REPO" >> "$STATE"
          STASH_DIR="$(dirname "$STATE")/stash"
          if [ -d .git ] && command -v git >/dev/null 2>&1; then
            mkdir -p "$STASH_DIR"
            git clone -q . "$STASH_DIR/$REPO" 2>/dev/null || true
          fi
        fi
        ;;
      clone)
        REPO="${3:-}"
        DIR="${4:-}"
        if [ -n "$REPO" ]; then
          if [ ! -f "$STATE" ] || ! grep -q -x "$REPO" "$STATE"; then
            echo "GraphQL: Could not resolve to a Repository" >&2
            exit 1
          fi
          [ -n "$DIR" ] || DIR="$(basename "$REPO")"
          STASH_DIR="$(dirname "$STATE")/stash"
          if [ -d "$STASH_DIR/$REPO" ]; then
            git clone -q "$STASH_DIR/$REPO" "$DIR"
          else
            git init -q -b main "$DIR"
            (cd "$DIR" && git commit -q --allow-empty -m init)
          fi
        fi
        ;;
      delete)
        REPO="${3:-}"
        if [ -n "$REPO" ]; then
          if [ ! -f "$STATE" ] || ! grep -q -x "$REPO" "$STATE"; then
            echo "GraphQL: Could not resolve to a Repository" >&2
            exit 1
          fi
          grep -v -x "$REPO" "$STATE" > "$STATE.tmp" 2>/dev/null || true
          mv "$STATE.tmp" "$STATE"
        fi
        ;;
      rename)
        OLD=""
        NEW=""
        if [ "${3:-}" = "-R" ]; then
          OLD="${4:-}"
          NEW="${5:-}"
          if [ -n "$OLD" ]; then
            if [ ! -f "$STATE" ] || ! grep -q -x "$OLD" "$STATE"; then
              echo "GraphQL: Could not resolve to a Repository" >&2
              exit 1
            fi
            OWNER="${OLD%/*}"
            FULL="${OWNER}/${NEW}"
            grep -v -x "$OLD" "$STATE" > "$STATE.tmp" 2>/dev/null || true
            printf '%s\n' "$FULL" >> "$STATE.tmp"
            mv "$STATE.tmp" "$STATE"
          fi
        fi
        ;;
    esac
    ;;
esac
exit 0
"#;

#[allow(dead_code)]
pub struct FakeGh {
  pub bin_dir: PathBuf,
  pub log_file: PathBuf,
  pub state_file: PathBuf,
}

impl FakeGh {
  pub fn new() -> Self {
    let dir = unique_dir("fakegh");
    let bin_dir = dir.join("bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let log_file = dir.join("gh.log");
    let state_file = dir.join("gh-state");
    let gh_script = bin_dir.join("gh");
    fs::write(&gh_script, FAKE_GH_SCRIPT).unwrap();
    fs::set_permissions(&gh_script, fs::Permissions::from_mode(0o755)).unwrap();
    FakeGh {
      bin_dir,
      log_file,
      state_file,
    }
  }

  #[allow(dead_code)]
  pub fn log(&self) -> String {
    fs::read_to_string(&self.log_file).unwrap_or_default()
  }

  #[allow(dead_code)]
  pub fn state(&self) -> Vec<String> {
    fs::read_to_string(&self.state_file)
      .map(|s| s.lines().map(|l| l.to_string()).collect())
      .unwrap_or_default()
  }
}

#[allow(dead_code)]
pub fn unique_dir(tag: &str) -> PathBuf {
  let dir = std::env::temp_dir().join("wsu-tests").join(format!(
    "{}-{}-{}",
    tag,
    std::process::id(),
    COUNTER.fetch_add(1, Ordering::SeqCst)
  ));
  fs::create_dir_all(&dir).unwrap();
  dir
}

#[allow(dead_code)]
pub fn set_git_identity(cmd: &mut Command) -> &mut Command {
  cmd
    .env("GIT_CONFIG_NOSYSTEM", "1")
    .env("GIT_CONFIG_GLOBAL", "/dev/null")
    .env("GIT_AUTHOR_NAME", "wsu-test")
    .env("GIT_AUTHOR_EMAIL", "wsu-test@example.com")
    .env("GIT_COMMITTER_NAME", "wsu-test")
    .env("GIT_COMMITTER_EMAIL", "wsu-test@example.com")
}

#[allow(dead_code)]
pub fn run_wsu(workdir: &Path, fake: &FakeGh, args: &[&str]) -> Output {
  let path = format!(
    "{}:{}",
    fake.bin_dir.display(),
    std::env::var("PATH").unwrap_or_default()
  );
  let mut cmd = Command::new(WSU_BIN);
  cmd
    .args(args)
    .current_dir(workdir)
    .env("PATH", path)
    .env("FAKE_GH_LOG", &fake.log_file)
    .env("FAKE_GH_STATE", &fake.state_file);
  set_git_identity(&mut cmd);
  cmd.output().expect("failed to run wsu")
}

#[allow(dead_code)]
pub fn assert_success(output: &Output) {
  assert!(
    output.status.success(),
    "wsu failed: status={:?}\nstdout:\n{}\nstderr:\n{}",
    output.status.code(),
    String::from_utf8_lossy(&output.stdout),
    String::from_utf8_lossy(&output.stderr)
  );
}

#[allow(dead_code)]
pub fn write_node_template(dir: &Path) -> PathBuf {
  let tpl = dir.join("template");
  fs::create_dir_all(&tpl).unwrap();
  fs::write(
    tpl.join("package.json"),
    r#"{"name":"template","version":"0.1.0","main":"index.js"}"#,
  )
  .unwrap();
  fs::write(tpl.join("index.js"), "console.log('hi')\n").unwrap();
  tpl
}

#[allow(dead_code)]
pub fn write_rust_template(dir: &Path) -> PathBuf {
  let tpl = dir.join("rust-template");
  fs::create_dir_all(tpl.join("src")).unwrap();
  fs::write(
    tpl.join("Cargo.toml"),
    "[package]\nname = \"template\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
  )
  .unwrap();
  fs::write(tpl.join("src").join("lib.rs"), "pub fn hi() {}\n").unwrap();
  tpl
}

#[allow(dead_code)]
pub fn write_bazel_template(dir: &Path, module_name: &str) -> PathBuf {
  let tpl = dir.join(format!("bazel-template-{}", module_name));
  fs::create_dir_all(&tpl).unwrap();
  fs::write(
    tpl.join("MODULE.bazel"),
    format!(
      "module(\n    name = \"{}\",\n    version = \"0.1.0\",\n)\n",
      module_name
    ),
  )
  .unwrap();
  fs::write(
    tpl.join("BUILD.bazel"),
    "filegroup(name = \"all\", srcs = glob([\"**\"])\n)\n",
  )
  .unwrap();
  tpl
}

#[allow(dead_code)]
pub fn write_buck2_template(dir: &Path, cell_name: Option<&str>) -> PathBuf {
  let tag = cell_name.unwrap_or("plain");
  let tpl = dir.join(format!("buck2-template-{}", tag));
  fs::create_dir_all(&tpl).unwrap();
  let mut buckconfig = String::from("[repositories]\nroot = .\n");
  if let Some(cell) = cell_name {
    buckconfig.push_str(&format!("{} = .\n", cell));
  }
  fs::write(tpl.join(".buckconfig"), buckconfig).unwrap();
  fs::write(tpl.join(".buckroot"), "").unwrap();
  fs::write(tpl.join("BUCK"), "filegroup(name = \"all\", srcs = [])\n").unwrap();
  tpl
}

#[allow(dead_code)]
pub fn read_manifest(ws: &Path) -> String {
  fs::read_to_string(ws.join("pnpm-workspace.yaml")).unwrap_or_default()
}

#[allow(dead_code)]
pub fn manifest_packages(ws: &Path) -> Vec<String> {
  read_manifest(ws)
    .lines()
    .filter(|l| l.trim_start().starts_with("- "))
    .map(|l| l.trim_start()[2..].trim().to_string())
    .collect()
}

#[allow(dead_code)]
pub fn git(workdir: &Path, args: &[&str]) -> String {
  let mut cmd = Command::new("git");
  cmd.arg("-C").arg(workdir);
  set_git_identity(&mut cmd);
  let out = cmd.args(args).output().expect("failed to run git");
  assert!(
    out.status.success(),
    "git {:?} failed: {}",
    args,
    String::from_utf8_lossy(&out.stderr)
  );
  String::from_utf8_lossy(&out.stdout).to_string()
}
