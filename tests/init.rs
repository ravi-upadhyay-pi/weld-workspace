mod common;

use common::*;

#[test]
fn init_creates_workspace_and_remote() {
  let base = unique_dir("init");
  let fake = FakeGh::new();
  let out = run_wsu(&base, &fake, &["init", "ws", "--user", "testuser"]);
  assert_success(&out);

  assert!(base.join("ws").join("README.md").exists());
  assert!(!base.join("ws").join("pnpm-workspace.yaml").exists());
  let log = fake.log();
  assert!(
    log.contains("repo create testuser/ws --private --source . --push"),
    "log: {}",
    log
  );
  assert!(fake.state().contains(&"testuser/ws".to_string()));
  assert!(git(&base.join("ws"), &["log", "--oneline"]).contains("Initial workspace commit"));
}

#[test]
fn init_requires_running_outside_git_repo() {
  let base = unique_dir("init-require-outside");
  let fake = FakeGh::new();
  let out = run_wsu(&base, &fake, &["init", "ws", "--user", "testuser"]);
  assert_success(&out);

  let ws = base.join("ws");
  let out = run_wsu(&ws, &fake, &["init", "ws2", "--user", "testuser"]);
  assert!(!out.status.success());
  let stderr = String::from_utf8_lossy(&out.stderr);
  assert!(
    stderr.contains("outside of a git repository"),
    "stderr: {}",
    stderr
  );
}
