mod common;

use common::*;

#[test]
fn status_lists_workspace_and_submodules() {
  let base = unique_dir("status-ws");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  let tpl = write_node_template(&base);
  let tpl = tpl.to_str().unwrap();
  assert_success(&run_wsu(
    &ws,
    &fake,
    &["create", "pkg", tpl, "--user", "testuser", "--yes"],
  ));

  let log_before = fake.log();
  let out = run_wsu(&ws, &fake, &["status"]);
  assert_success(&out);
  let stdout = String::from_utf8_lossy(&out.stdout);
  assert!(stdout.contains("ws"), "stdout: {}", stdout);
  assert!(stdout.contains("pkg"), "stdout: {}", stdout);
  assert!(!stdout.contains("Action Required"), "stdout: {}", stdout);
  assert!(!stdout.contains("Branch out of sync"), "stdout: {}", stdout);
  assert!(!stdout.contains("Clean & Up-to-Date"), "stdout: {}", stdout);
  assert!(stdout.contains("N main"), "stdout: {}", stdout);
  assert!(!stdout.contains("A: ahead"), "legend must not print: {}", stdout);
  assert_eq!(fake.log(), log_before, "status must not call gh");
}

#[test]
fn status_ignores_gitbutler_branches() {
  let base = unique_dir("status-gitbutler");
  let fake = FakeGh::new();
  assert_success(&run_wsu(
    &base,
    &fake,
    &["init", "ws", "--user", "testuser"],
  ));
  let ws = base.join("ws");
  git(&ws, &["branch", "gitbutler/target"]);
  git(&ws, &["branch", "gitbutler/workspace"]);
  git(&ws, &["branch", "feature/foo"]);

  let out = run_wsu(&ws, &fake, &["status"]);
  assert_success(&out);
  let stdout = String::from_utf8_lossy(&out.stdout);
  assert!(!stdout.contains("gitbutler"), "stdout: {}", stdout);
  assert!(
    stdout.contains("feature/foo"),
    "non-ignored branches must still be reported: {}",
    stdout
  );
  assert!(
    stdout.contains("N feature/foo"),
    "no-remote branches must use 'N': {}",
    stdout
  );
}
