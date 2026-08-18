mod common;

use common::*;
use std::process::Command;

fn has_but_cli() -> bool {
  Command::new("but")
    .arg("--version")
    .output()
    .map(|o| o.status.success())
    .unwrap_or(false)
}

#[test]
fn gitbutler_smoke_test_with_but_cli() {
  if !has_but_cli() {
    eprintln!("skipping gitbutler_smoke_test_with_but_cli because `but` CLI is not found");
    return;
  }

  let base = unique_dir("gb-smoke");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");

  // Run but setup inside workspace
  let status = Command::new("but")
    .arg("setup")
    .current_dir(&ws)
    .status()
    .expect("failed to execute but setup");
  assert!(status.success(), "but setup failed");

  // Verify wsu status on fresh gitbutler setup (no virtual branches created yet)
  let out = run_wsu(&ws, &fake, &[]);
  assert_success(&out);
  let stdout = String::from_utf8_lossy(&out.stdout);
  assert!(stdout.contains("ws"), "stdout: {}", stdout);
  assert!(!stdout.contains("gitbutler"), "stdout: {}", stdout);

  // Create a new virtual branch with but CLI
  let status = Command::new("but")
    .args(["branch", "new", "feat-login"])
    .current_dir(&ws)
    .status()
    .expect("failed to execute but branch new");
  assert!(status.success(), "but branch new failed");

  // Verify wsu status shows the new virtual branch
  let out = run_wsu(&ws, &fake, &[]);
  assert_success(&out);
  let stdout = String::from_utf8_lossy(&out.stdout);
  assert!(
    stdout.contains("*feat-login"),
    "must display active virtual branch *feat-login: {}",
    stdout
  );
  assert!(
    !stdout.contains("main"),
    "must not display dormant main branch: {}",
    stdout
  );
  assert!(!stdout.contains("gitbutler"), "stdout: {}", stdout);
}
